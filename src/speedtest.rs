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

    let server_name = "Cloudflare Edge".to_string();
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
