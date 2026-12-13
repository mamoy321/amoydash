use std::net::SocketAddr;
use std::process::{Command, ExitCode};

use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use amoydash::{auth::ensure_default_admin, build_router, db::Database, state::AppState};

#[cfg(any(unix, test))]
const CLI_HOOK_SCRIPT: &str = include_str!("../deploy/amoydash-cli-hook");
#[cfg(any(unix, test))]
const BACKUP_DIR_PATH: &str = "/var/backups/amoydash";
#[cfg(unix)]
const CONFIG_DIR_PATH: &str = "/etc/amoydash";
#[cfg(unix)]
const ENV_FILE_PATH: &str = "/etc/amoydash/amoydash.env";
#[cfg(unix)]
const CLI_HOOK_INSTALL_PATH: &str = "/usr/local/bin/amoydash-cli-hook";
#[cfg(unix)]
const SUDOERS_BACKUP_PATH: &str = "/etc/sudoers.d/amoydash-backup";
#[cfg(unix)]
const SYSTEMD_SERVICE_PATH: &str = "/etc/systemd/system/amoydash.service";

#[cfg(any(unix, test))]
fn patch_systemd_unit_for_backup(content: &str) -> (String, bool) {
    let has_backup_env = content.lines().any(|line| {
        let trimmed = line.trim();
        trimmed.starts_with("Environment=AMOYDASH_BACKUP_DIR=")
    });

    let mut out_lines: Vec<String> = Vec::new();
    let mut changed = false;
    let mut in_service = false;
    let mut inserted_env = has_backup_env;
    let mut saw_rw_paths = false;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if in_service {
                if !inserted_env {
                    out_lines.push(format!("Environment=AMOYDASH_BACKUP_DIR={BACKUP_DIR_PATH}"));
                    inserted_env = true;
                    changed = true;
                }
                if !saw_rw_paths {
                    out_lines.push(format!("ReadWritePaths={BACKUP_DIR_PATH}"));
                    saw_rw_paths = true;
                    changed = true;
                }
            }
            in_service = trimmed == "[Service]";
            out_lines.push(raw_line.to_string());
            continue;
        }

        if in_service {
            if trimmed
                .split('=')
                .next()
                .map(|k| k.trim() == "NoNewPrivileges")
                .unwrap_or(false)
            {
                changed = true;
                continue;
            }

            if !inserted_env
                && (trimmed.starts_with("EnvironmentFile=") || trimmed.starts_with("ExecStart="))
            {
                out_lines.push(format!("Environment=AMOYDASH_BACKUP_DIR={BACKUP_DIR_PATH}"));
                inserted_env = true;
                changed = true;
            }

            if let Some(rest) = trimmed.strip_prefix("ReadWritePaths=") {
                saw_rw_paths = true;
                let has_backup_path = rest.split_whitespace().any(|tok| {
                    tok == BACKUP_DIR_PATH || tok == format!("-{BACKUP_DIR_PATH}")
                });
                if !has_backup_path {
                    let updated = if rest.trim().is_empty() {
                        format!("ReadWritePaths={BACKUP_DIR_PATH}")
                    } else {
                        format!("{raw_line} {BACKUP_DIR_PATH}")
                    };
                    out_lines.push(updated);
                    changed = true;
                    continue;
                }
            }
        }

        out_lines.push(raw_line.to_string());
    }

    if in_service {
        if !inserted_env {
            out_lines.push(format!("Environment=AMOYDASH_BACKUP_DIR={BACKUP_DIR_PATH}"));
            changed = true;
        }
        if !saw_rw_paths {
            out_lines.push(format!("ReadWritePaths={BACKUP_DIR_PATH}"));
            changed = true;
        }
    }

    let mut result = out_lines.join("\n");
    if !result.is_empty() {
        result.push('\n');
    }
    (result, changed)
}

#[cfg(unix)]
fn is_root_user() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
        .unwrap_or(false)
}

#[cfg(unix)]
fn write_file_atomic_with_mode(
    target: &std::path::Path,
    content: &str,
    mode: u32,
    validate_visudo: bool,
) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let parent = target
        .parent()
        .ok_or_else(|| format!("missing parent directory for {}", target.display()))?;
    std::fs::create_dir_all(parent)
        .map_err(|e| format!("create directory {}: {e}", parent.display()))?;

    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("invalid file name for {}", target.display()))?;
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}", std::process::id()));

    std::fs::write(&tmp_path, content.as_bytes())
        .map_err(|e| format!("write {}: {e}", tmp_path.display()))?;

    if let Err(e) = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(mode)) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(format!("chmod {}: {e}", tmp_path.display()));
    }

    let _ = Command::new("chown")
        .args(["root:root", &tmp_path.to_string_lossy()])
        .status();

    if validate_visudo {
        if let Ok(status) = Command::new("visudo")
            .args(["-cf", &tmp_path.to_string_lossy()])
            .status()
        {
            if !status.success() {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(format!(
                    "visudo validation failed for {}",
                    target.display()
                ));
            }
        }
    }

    std::fs::rename(&tmp_path, target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!("install {}: {e}", target.display())
    })?;

    Ok(())
}

#[cfg(unix)]
fn chown_amoydash(path: &str, recursive: bool) -> bool {
    let mut cmd = Command::new("chown");
    if recursive {
        cmd.arg("-R");
    }
    match cmd.args(["amoydash:amoydash", path]).status() {
        Ok(status) if status.success() => true,
        Ok(_) => {
            eprintln!("Warning: failed to chown {path} to amoydash:amoydash");
            false
        }
        Err(e) => {
            eprintln!("Warning: failed to run chown on {path}: {e}");
            false
        }
    }
}

#[cfg(unix)]
fn ensure_owned_dir(
    path: &std::path::Path,
    mode: u32,
    recursive_chown: bool,
    has_amoydash: bool,
) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let display = path.to_string_lossy();
    if let Err(e) = std::fs::create_dir_all(path) {
        eprintln!("Warning: failed to create {display}: {e}");
        return false;
    }
    let mut ok = true;
    if has_amoydash && !chown_amoydash(&display, recursive_chown) {
        ok = false;
    }
    if let Err(e) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)) {
        eprintln!("Warning: failed to chmod {display}: {e}");
        ok = false;
    }
    ok
}

#[cfg(unix)]
fn ensure_backup_ready() -> (bool, bool) {
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    let mut ok = true;
    let mut unit_changed = false;

    let has_amoydash = Command::new("id")
        .args(["-u", "amoydash"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if has_amoydash {
        for group in ["systemd-journal", "adm"] {
            let group_exists = Command::new("getent")
                .args(["group", group])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if group_exists {
                let _ = Command::new("usermod")
                    .args(["-aG", group, "amoydash"])
                    .status();
            }
        }
    }

    if !ensure_owned_dir(Path::new(BACKUP_DIR_PATH), 0o750, false, has_amoydash) {
        ok = false;
    }

    if !ensure_owned_dir(Path::new(CONFIG_DIR_PATH), 0o750, true, has_amoydash) {
        ok = false;
    } else {
        let env_file = Path::new(ENV_FILE_PATH);
        if std::fs::symlink_metadata(env_file)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
        {
            if let Err(e) =
                std::fs::set_permissions(env_file, std::fs::Permissions::from_mode(0o600))
            {
                eprintln!("Warning: failed to chmod {ENV_FILE_PATH}: {e}");
                ok = false;
            }
        }
    }

    let hook_content = CLI_HOOK_SCRIPT.replace("\r\n", "\n");
    if let Err(e) =
        write_file_atomic_with_mode(Path::new(CLI_HOOK_INSTALL_PATH), &hook_content, 0o755, false)
    {
        eprintln!("Warning: failed to install {CLI_HOOK_INSTALL_PATH}: {e}");
        ok = false;
    }

    let sudoers_content = format!("amoydash ALL=(root) NOPASSWD: {CLI_HOOK_INSTALL_PATH}\n");
    if let Err(e) = write_file_atomic_with_mode(
        Path::new(SUDOERS_BACKUP_PATH),
        &sudoers_content,
        0o440,
        true,
    ) {
        eprintln!("Warning: failed to install {SUDOERS_BACKUP_PATH}: {e}");
        ok = false;
    }

    let service_path = Path::new(SYSTEMD_SERVICE_PATH);
    if service_path.is_file() {
        match std::fs::read_to_string(service_path) {
            Ok(existing) => {
                let (patched, changed) = patch_systemd_unit_for_backup(&existing);
                if changed {
                    match write_file_atomic_with_mode(service_path, &patched, 0o644, false) {
                        Ok(()) => {
                            unit_changed = true;
                            let _ = Command::new("systemctl").arg("daemon-reload").status();
                        }
                        Err(e) => {
                            eprintln!("Warning: failed to update {SYSTEMD_SERVICE_PATH}: {e}");
                            ok = false;
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("Warning: failed to read {SYSTEMD_SERVICE_PATH}: {e}");
                ok = false;
            }
        }
    }

    (ok, unit_changed)
}

#[cfg(not(unix))]
fn ensure_backup_ready() -> (bool, bool) {
    (true, false)
}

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
        #[cfg(unix)]
        if is_root_user() {
            let (_, unit_changed) = ensure_backup_ready();
            if unit_changed {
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
            }
        }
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
    let ran_new_ensure = std::fs::read(&target_exe)
        .map(|bytes| bytes.windows(13).any(|w| w == b"ensure-backup"))
        .unwrap_or(false)
        && Command::new(&target_exe)
            .arg("ensure-backup")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    if !ran_new_ensure {
        let _ = ensure_backup_ready();
    }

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
            "ensure-backup" => {
                let (ok, _) = ensure_backup_ready();
                return if ok {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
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
    state.backup.reconcile_stale_runs(&state.db);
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

    let alert_state = state.clone();
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        ticker.tick().await;
        loop {
            ticker.tick().await;
            if let Err(err) = alert_state.alerts.evaluate_once(&alert_state).await {
                tracing::warn!("alert monitor evaluation failed: {:?}", err);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_cli_hook_rejects_root_uses_runuser_and_has_no_comments() {
        let normalized = CLI_HOOK_SCRIPT.replace("\r\n", "\n");
        let mut lines = normalized.lines();
        assert_eq!(lines.next(), Some("#!/usr/bin/env bash"));
        for (idx, line) in lines.enumerate() {
            let trimmed = line.trim_start();
            assert!(
                !trimmed.starts_with('#'),
                "unexpected comment line at {}: {}",
                idx + 2,
                line
            );
        }
        assert!(normalized.contains("OP_USER\" = \"root\""));
        assert!(normalized.contains("id -u"));
        assert!(normalized.contains("runuser -u \"$OP_USER\""));
        assert!(normalized.contains("chmod 0700 \"$TMP_STAGE_DIR\""));
        assert!(normalized.contains("-type l"));
        assert!(normalized.contains("chown -R \"${SERVICE_USER}:${SERVICE_USER}\" \"$TMP_STAGE_DIR\""));
        assert!(normalized.contains("chmod -R u+rwX,go+rX \"$TMP_STAGE_DIR\""));
        assert!(normalized.contains("runuser -u \"$SERVICE_USER\""));
        for line in normalized.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("chown ") || trimmed.starts_with("chmod ") || trimmed.starts_with("mkdir ") {
                assert!(
                    !trimmed.contains("DEST_DIR") && !trimmed.contains("CANON_DEST"),
                    "privileged filesystem mutation must not target destination dir directly: {trimmed}"
                );
            }
        }
    }

    #[test]
    fn patch_systemd_unit_removes_no_new_privileges_and_adds_backup_dir() {
        let legacy_unit = "\
[Unit]
Description=AmoyDash Lightweight Docker Dashboard
After=network-online.target docker.service
Wants=network-online.target

[Service]
Type=simple
User=amoydash
Group=amoydash
EnvironmentFile=/etc/amoydash/amoydash.env
Environment=PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/snap/bin
ExecStart=/usr/local/bin/amoydash
Restart=on-failure
RestartSec=5
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=full
ReadWritePaths=/var/lib/amoydash -/etc/amoydash -/opt -/home -/var/lib/docker/volumes -/mnt/amoydash

[Install]
WantedBy=multi-user.target
";

        let (patched, changed) = patch_systemd_unit_for_backup(legacy_unit);
        assert!(changed);
        assert!(!patched.contains("NoNewPrivileges"));
        assert!(patched.contains("Environment=AMOYDASH_BACKUP_DIR=/var/backups/amoydash"));
        assert!(patched.contains("ReadWritePaths=/var/lib/amoydash -/etc/amoydash -/opt -/home -/var/lib/docker/volumes -/mnt/amoydash /var/backups/amoydash"));
        assert!(patched.contains("PrivateTmp=true"));
        assert!(patched.contains("ProtectSystem=full"));

        let (patched_again, changed_again) = patch_systemd_unit_for_backup(&patched);
        assert!(!changed_again);
        assert_eq!(patched_again, patched);
    }
}
