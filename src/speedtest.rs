use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use axum::{extract::State, Json};
use chrono::Utc;
use serde::Serialize;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::db::SpeedtestRunRecord;
use crate::error::AppError;
use crate::state::AppState;

#[derive(Clone, Default)]
pub struct SpeedtestManager {
    running: Arc<AtomicBool>,
}

pub struct RunningGuard(Arc<AtomicBool>);

impl Drop for RunningGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Serialize)]
pub struct SpeedtestOverviewResponse {
    pub running: bool,
    pub latest: Option<SpeedtestRunRecord>,
    pub history: Vec<SpeedtestRunRecord>,
}

impl SpeedtestManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn try_start(&self) -> Result<RunningGuard, AppError> {
        if self
            .running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::conflict("a speedtest is already running"));
        }
        Ok(RunningGuard(Arc::clone(&self.running)))
    }
}

pub fn round_two_decimals(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub fn parse_speedtest_cli_json(raw: &str) -> Option<(f64, f64, f64, String)> {
    let v: serde_json::Value = serde_json::from_str(raw.trim()).ok()?;
    let dl_bps = v.get("download")?.as_f64()?;
    let ul_bps = v.get("upload")?.as_f64()?;
    let ping_ms = v.get("ping")?.as_f64()?;
    let srv_sponsor = v
        .pointer("/server/sponsor")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .trim();
    let srv_name = v
        .pointer("/server/name")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .trim();
    let server_label = match (srv_sponsor.is_empty(), srv_name.is_empty()) {
        (false, false) => format!("{srv_sponsor} ({srv_name})"),
        (false, true) => srv_sponsor.to_string(),
        (true, false) => srv_name.to_string(),
        (true, true) => "speedtest-cli".to_string(),
    };
    Some((
        round_two_decimals(ping_ms),
        round_two_decimals(dl_bps / 1_000_000.0),
        round_two_decimals(ul_bps / 1_000_000.0),
        server_label,
    ))
}

pub fn parse_ookla_speedtest_json(raw: &str) -> Option<(f64, f64, f64, String)> {
    let v: serde_json::Value = serde_json::from_str(raw.trim()).ok()?;
    let ping_ms = v.pointer("/ping/latency")?.as_f64()?;
    let dl_bytes_per_sec = v.pointer("/download/bandwidth")?.as_f64()?;
    let ul_bytes_per_sec = v.pointer("/upload/bandwidth")?.as_f64()?;
    let srv_name = v
        .pointer("/server/name")
        .and_then(|s| s.as_str())
        .unwrap_or("Ookla")
        .trim();
    let srv_loc = v
        .pointer("/server/location")
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .trim();
    let server_label = if srv_loc.is_empty() {
        srv_name.to_string()
    } else {
        format!("{srv_name} ({srv_loc})")
    };
    Some((
        round_two_decimals(ping_ms),
        round_two_decimals((dl_bytes_per_sec * 8.0) / 1_000_000.0),
        round_two_decimals((ul_bytes_per_sec * 8.0) / 1_000_000.0),
        server_label,
    ))
}

async fn try_run_speedtest_cli() -> Option<(f64, f64, f64, String)> {
    let out = tokio::time::timeout(
        Duration::from_secs(75),
        Command::new("speedtest-cli")
            .args(["--json", "--secure"])
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_speedtest_cli_json(&text)
}

async fn try_run_ookla_speedtest() -> Option<(f64, f64, f64, String)> {
    let out = tokio::time::timeout(
        Duration::from_secs(75),
        Command::new("speedtest")
            .args(["--accept-license", "--accept-gdpr", "--format=json"])
            .output(),
    )
    .await
    .ok()?
    .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_ookla_speedtest_json(&text)
}

async fn run_curl_fallback_speedtest() -> Result<(f64, f64, f64, String), AppError> {
    let mut ping_samples = Vec::with_capacity(3);
    for _ in 0..3 {
        let t0 = Instant::now();
        let out = tokio::time::timeout(
            Duration::from_secs(10),
            Command::new("curl")
                .args([
                    "-sS",
                    "--connect-timeout",
                    "5",
                    "--max-time",
                    "8",
                    "-o",
                    "/dev/null",
                    "https://speed.cloudflare.com/__down?bytes=0",
                ])
                .output(),
        )
        .await
        .map_err(|_| AppError::bad_request("speedtest ping timed out"))?
        .map_err(|e| AppError::bad_request(format!("speedtest ping failed: {e}")))?;

        if !out.status.success() {
            return Err(AppError::bad_request("speedtest ping failed"));
        }
        ping_samples.push(t0.elapsed().as_secs_f64() * 1000.0);
    }

    let ping_ms = round_two_decimals(
        ping_samples
            .into_iter()
            .fold(f64::INFINITY, f64::min)
            .max(0.1),
    );

    let dl_bytes: usize = 10_000_000;
    let dl_out = tokio::time::timeout(
        Duration::from_secs(25),
        Command::new("curl")
            .args([
                "-sS",
                "--connect-timeout",
                "6",
                "--max-time",
                "20",
                "-o",
                "/dev/null",
                "-w",
                "%{speed_download}",
                &format!("https://speed.cloudflare.com/__down?bytes={dl_bytes}"),
            ])
            .output(),
    )
    .await
    .map_err(|_| AppError::bad_request("speedtest download timed out"))?
    .map_err(|e| AppError::bad_request(format!("speedtest download failed: {e}")))?;

    if !dl_out.status.success() {
        return Err(AppError::bad_request("speedtest download failed"));
    }
    let dl_bps: f64 = String::from_utf8_lossy(&dl_out.stdout)
        .trim()
        .parse()
        .unwrap_or(0.0);
    let download_mbps = round_two_decimals((dl_bps * 8.0) / 1_000_000.0);

    let ul_bytes: usize = 4_000_000;
    let ul_payload = vec![b'a'; ul_bytes];
    let mut ul_child = Command::new("curl")
        .args([
            "-sS",
            "--connect-timeout",
            "6",
            "--max-time",
            "20",
            "-o",
            "/dev/null",
            "-w",
            "%{speed_upload}",
            "-X",
            "POST",
            "--data-binary",
            "@-",
            "https://speed.cloudflare.com/__up",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| AppError::bad_request(format!("speedtest upload spawn failed: {e}")))?;

    if let Some(mut stdin) = ul_child.stdin.take() {
        let _ = stdin.write_all(&ul_payload).await;
    }
    let ul_out = tokio::time::timeout(Duration::from_secs(25), ul_child.wait_with_output())
        .await
        .map_err(|_| AppError::bad_request("speedtest upload timed out"))?
        .map_err(|e| AppError::bad_request(format!("speedtest upload failed: {e}")))?;

    if !ul_out.status.success() {
        return Err(AppError::bad_request("speedtest upload failed"));
    }
    let ul_bps: f64 = String::from_utf8_lossy(&ul_out.stdout)
        .trim()
        .parse()
        .unwrap_or(0.0);
    let upload_mbps = round_two_decimals((ul_bps * 8.0) / 1_000_000.0);

    Ok((ping_ms, download_mbps, upload_mbps, "Cloudflare Edge (fallback)".to_string()))
}

pub async fn get_speedtest_handler(
    State(state): State<AppState>,
) -> Result<Json<SpeedtestOverviewResponse>, AppError> {
    let history = state.db.list_speedtest_runs(10)?;
    let latest = history.first().cloned();
    Ok(Json(SpeedtestOverviewResponse {
        running: state.speedtest.is_running(),
        latest,
        history,
    }))
}

pub async fn run_speedtest_handler(
    State(state): State<AppState>,
) -> Result<Json<SpeedtestRunRecord>, AppError> {
    let _guard = state.speedtest.try_start()?;
    let started_at = Utc::now().timestamp();

    let (ping_ms, download_mbps, upload_mbps, server_name) =
        if let Some(res) = try_run_speedtest_cli().await {
            res
        } else if let Some(res) = try_run_ookla_speedtest().await {
            res
        } else {
            run_curl_fallback_speedtest().await?
        };

    let id = state.db.insert_speedtest_run(
        started_at,
        ping_ms,
        download_mbps,
        upload_mbps,
        &server_name,
        "success",
        None,
    )?;

    Ok(Json(SpeedtestRunRecord {
        id,
        started_at,
        ping_ms,
        download_mbps,
        upload_mbps,
        server_name,
        status: "success".to_string(),
        error_text: None,
    }))
}

#[cfg(test)]
mod tests {
    use super::{parse_ookla_speedtest_json, parse_speedtest_cli_json};

    #[test]
    fn parses_speedtest_cli_and_ookla_json() {
        let cli_raw = r#"{
            "download": 842600000.0,
            "upload": 715200000.0,
            "ping": 4.82,
            "server": {"sponsor": "Biznet", "name": "Jakarta"}
        }"#;
        let (ping, dl, ul, srv) = parse_speedtest_cli_json(cli_raw).unwrap();
        assert_eq!(ping, 4.82);
        assert_eq!(dl, 842.6);
        assert_eq!(ul, 715.2);
        assert_eq!(srv, "Biznet (Jakarta)");

        let ookla_raw = r#"{
            "ping": {"latency": 3.5},
            "download": {"bandwidth": 100000000},
            "upload": {"bandwidth": 50000000},
            "server": {"name": "Singtel", "location": "Singapore"}
        }"#;
        let (op, odl, oul, osrv) = parse_ookla_speedtest_json(ookla_raw).unwrap();
        assert_eq!(op, 3.5);
        assert_eq!(odl, 800.0);
        assert_eq!(oul, 400.0);
        assert_eq!(osrv, "Singtel (Singapore)");
    }
}
