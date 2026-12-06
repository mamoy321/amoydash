use std::net::SocketAddr;
use std::process::{Command, ExitCode};

use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use amoydash::{auth::ensure_default_admin, build_router, db::Database, state::AppState};

fn run_self_update() -> ExitCode {
    let repo = std::env::var("AMOYDASH_REPO").unwrap_or_else(|_| "mamoy321/amoydash".to_string());
    let current_ver = env!("CARGO_PKG_VERSION");

    let arch_asset = match std::env::consts::ARCH {
        "x86_64" => "amoydash-linux-x86_64",
        "aarch64" => "amoydash-linux-aarch64",
        other => {
            eprintln!("Unsupported architecture for self-update: {other}");
            return ExitCode::FAILURE;
        }
    };

    println!("AmoyDash v{current_ver}: checking latest release on {repo}...");

    let latest_url = format!("https://github.com/{repo}/releases/latest");
    let check_out = Command::new("curl")
        .args(["-fsSLI", "-o", "/dev/null", "-w", "%{url_effective}", &latest_url])
        .output();

    let latest_tag = match check_out {
        Ok(out) if out.status.success() => {
            let final_url = String::from_utf8_lossy(&out.stdout).trim().to_string();
            final_url
                .rsplit('/')
                .next()
                .unwrap_or("")
                .trim_start_matches('v')
                .to_string()
        }
        Ok(out) => {
            eprintln!(
                "Failed to check release: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
            return ExitCode::FAILURE;
        }
        Err(e) => {
            eprintln!("curl is required for self-update: {e}");
            return ExitCode::FAILURE;
        }
    };

    if !latest_tag.is_empty() && latest_tag == current_ver {
        println!("Already up to date (v{current_ver}).");
        return ExitCode::SUCCESS;
    }

    println!("Updating v{current_ver} -> v{latest_tag} ({arch_asset})...");

    let tmp_dir = std::env::temp_dir().join(format!("amoydash-update-{}", std::process::id()));
    if let Err(e) = std::fs::create_dir_all(&tmp_dir) {
        eprintln!("Failed to create temp dir: {e}");
        return ExitCode::FAILURE;
    }

    let bin_tmp = tmp_dir.join(arch_asset);
    let sums_tmp = tmp_dir.join("SHA256SUMS.txt");
    let dl_base = format!("https://github.com/{repo}/releases/latest/download");

    let dl_bin = Command::new("curl")
        .args([
            "-fsSL",
            &format!("{dl_base}/{arch_asset}"),
            "-o",
            &bin_tmp.to_string_lossy(),
        ])
        .status();
    let dl_sums = Command::new("curl")
        .args([
            "-fsSL",
            &format!("{dl_base}/SHA256SUMS.txt"),
            "-o",
            &sums_tmp.to_string_lossy(),
        ])
        .status();

    if !matches!(dl_bin, Ok(s) if s.success()) || !matches!(dl_sums, Ok(s) if s.success()) {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        eprintln!("Failed to download release assets from {dl_base}");
        return ExitCode::FAILURE;
    }

    let verify = Command::new("sh")
        .args([
            "-c",
            &format!("grep ' {arch_asset}$' SHA256SUMS.txt | sha256sum -c -"),
        ])
        .current_dir(&tmp_dir)
        .status();
    if !matches!(verify, Ok(s) if s.success()) {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        eprintln!("SHA256 checksum verification failed; update aborted.");
        return ExitCode::FAILURE;
    }

    let target_exe = std::env::current_exe().unwrap_or_else(|_| "/usr/local/bin/amoydash".into());
    let install_status = Command::new("install")
        .args([
            "-m",
            "0755",
            &bin_tmp.to_string_lossy(),
            &target_exe.to_string_lossy(),
        ])
        .status();

    let _ = std::fs::remove_dir_all(&tmp_dir);

    if !matches!(install_status, Ok(s) if s.success()) {
        eprintln!(
            "Failed to replace {}. Re-run with sudo: sudo amoydash update",
            target_exe.display()
        );
        return ExitCode::FAILURE;
    }

    ensure_docker_ready();

    if let Ok(active) = Command::new("systemctl")
        .args(["is-active", "--quiet", "amoydash"])
        .status()
    {
        if active.success() {
            let _ = Command::new("systemctl")
                .args(["restart", "amoydash"])
                .status();
            println!("Restarted amoydash systemd service.");
        }
    }

    println!("AmoyDash updated successfully to v{latest_tag}.");
    ExitCode::SUCCESS
}

fn ensure_docker_ready() {
    let has_docker = Command::new("docker")
        .arg("--version")
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let has_compose = Command::new("docker")
        .args(["compose", "version"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
        || Command::new("docker-compose")
            .arg("--version")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

    if has_docker && has_compose {
        return;
    }

    println!("Docker or Docker Compose missing, installing...");
    let _ = Command::new("sh")
        .args([
            "-c",
            "export DEBIAN_FRONTEND=noninteractive; \
             if command -v apt-get >/dev/null 2>&1; then \
               apt-get update -qq && apt-get install -y -qq docker.io >/dev/null 2>&1 || true; \
               apt-get install -y -qq docker-compose-v2 >/dev/null 2>&1 || apt-get install -y -qq docker-compose >/dev/null 2>&1 || true; \
             fi; \
             if ! command -v docker >/dev/null 2>&1 || (! docker compose version >/dev/null 2>&1 && ! command -v docker-compose >/dev/null 2>&1); then \
               curl -fsSL https://get.docker.com | sh >/dev/null; \
             fi; \
             systemctl enable --now docker >/dev/null 2>&1 || true; \
             if getent group docker >/dev/null 2>&1 && id -u amoydash >/dev/null 2>&1; then \
               usermod -aG docker amoydash; \
             fi",
        ])
        .status();
}

#[tokio::main]
async fn main() -> ExitCode {
    if let Some(arg) = std::env::args().nth(1) {
        match arg.as_str() {
            "update" => return run_self_update(),
            "ensure-docker" => {
                ensure_docker_ready();
                return ExitCode::SUCCESS;
            }
            "--version" | "-V" | "version" => {
                println!("amoydash {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            _ => {}
        }
    }

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "amoydash=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let db_path = Database::default_db_path();
    let db = Database::open(&db_path).expect("failed to initialize sqlite database");
    ensure_default_admin(&db).expect("failed to ensure default admin account");

    let state = AppState::new(db);
    let scheduler_state = state.clone();
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            let now_ts = chrono::Utc::now().timestamp();
            match scheduler_state
                .backup
                .scheduler_due(&scheduler_state.db, now_ts)
            {
                Ok(true) => {
                    tracing::info!("scheduled backup triggered");
                    match scheduler_state
                        .backup
                        .run_backup_blocking(&scheduler_state.db, "scheduled")
                        .await
                    {
                        Ok(run) => {
                            tracing::info!(
                                "scheduled backup run #{} finished with status {}",
                                run.id,
                                run.status
                            );
                        }
                        Err(err) => {
                            tracing::warn!(
                                "scheduled backup skipped or failed to start: {:?}",
                                err
                            );
                        }
                    }
                }
                Ok(false) => {}
                Err(err) => {
                    tracing::warn!("failed to evaluate backup scheduler: {:?}", err);
                }
            }
        }
    });
    let app = build_router(state);

    let bind_addr = std::env::var("AMOYDASH_BIND").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let addr: SocketAddr = bind_addr
        .parse()
        .expect("invalid AMOYDASH_BIND socket address");

    let listener = TcpListener::bind(addr)
        .await
        .expect("failed to bind TCP listener");

    tracing::info!("amoydash listening on http://{}", addr);

    axum::serve(listener, app)
        .await
        .expect("server exited with error");

    ExitCode::SUCCESS
}
