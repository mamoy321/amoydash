use std::time::Duration;

use axum::{
    extract::{Path as AxumPath, Query},
    Json,
};
use serde::{Deserialize, Serialize};
use tokio::process::Command;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SystemdServiceInfo {
    pub unit: String,
    pub load: String,
    pub active: String,
    pub sub: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct ServiceLogsQuery {
    pub lines: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct ServiceLogsResponse {
    pub unit: String,
    pub logs: String,
}

#[derive(Debug, Serialize)]
pub struct ServiceActionResponse {
    pub unit: String,
    pub status: &'static str,
}

pub fn validate_unit_name(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(AppError::bad_request("invalid systemd unit name"));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@'))
    {
        return Err(AppError::bad_request(
            "systemd unit name contains invalid characters",
        ));
    }
    if trimmed.starts_with('-') || trimmed.contains("..") {
        return Err(AppError::bad_request("invalid systemd unit name"));
    }
    let normalized = if trimmed.ends_with(".service") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.service")
    };
    Ok(normalized)
}

pub fn parse_systemctl_units_output(output: &str) -> Vec<SystemdServiceInfo> {
    let mut services = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let cleaned = line.trim_start_matches(['●', '*', ' ']);
        let mut parts = cleaned.split_whitespace();
        let Some(unit) = parts.next() else {
            continue;
        };
        if !unit.ends_with(".service") {
            continue;
        }
        let load = parts.next().unwrap_or("loaded").to_string();
        let active = parts.next().unwrap_or("unknown").to_string();
        let sub = parts.next().unwrap_or("unknown").to_string();
        let description = parts.collect::<Vec<_>>().join(" ");
        services.push(SystemdServiceInfo {
            unit: unit.to_string(),
            load,
            active,
            sub,
            description,
        });
    }
    services.sort_by(|a, b| {
        let a_prio = unit_priority(&a.unit, &a.active);
        let b_prio = unit_priority(&b.unit, &b.active);
        a_prio.cmp(&b_prio).then_with(|| a.unit.cmp(&b.unit))
    });
    services
}

fn unit_priority(unit: &str, active: &str) -> u8 {
    const FEATURED: &[&str] = &[
        "amoydash.service",
        "docker.service",
        "cloudflared.service",
        "tailscaled.service",
        "nginx.service",
        "caddy.service",
        "ssh.service",
        "sshd.service",
        "postgresql.service",
        "redis-server.service",
    ];
    if active == "failed" {
        return 0;
    }
    if FEATURED.iter().any(|f| unit.eq_ignore_ascii_case(f)) {
        return 1;
    }
    if active == "active" {
        return 2;
    }
    3
}

pub async fn list_systemd_services_handler() -> Result<Json<Vec<SystemdServiceInfo>>, AppError> {
    let out = tokio::time::timeout(
        Duration::from_secs(10),
        Command::new("systemctl")
            .args([
                "list-units",
                "--type=service",
                "--all",
                "--no-pager",
                "--no-legend",
                "--plain",
            ])
            .output(),
    )
    .await;

    match out {
        Ok(Ok(output)) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            Ok(Json(parse_systemctl_units_output(&text)))
        }
        _ => Ok(Json(Vec::new())),
    }
}

pub async fn systemd_service_logs_handler(
    AxumPath(unit): AxumPath<String>,
    Query(query): Query<ServiceLogsQuery>,
) -> Result<Json<ServiceLogsResponse>, AppError> {
    let clean_unit = validate_unit_name(&unit)?;
    let lines = query.lines.unwrap_or(100).clamp(10, 500);

    let out = tokio::time::timeout(
        Duration::from_secs(10),
        Command::new("journalctl")
            .args([
                "-u",
                &clean_unit,
                "-n",
                &lines.to_string(),
                "--no-pager",
            ])
            .output(),
    )
    .await
    .map_err(|_| AppError::service_unavailable("journalctl timed out"))?
    .map_err(|e| AppError::service_unavailable(format!("journalctl unavailable: {e}")))?;

    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let logs = if !stdout.trim().is_empty() {
        stdout
    } else if !stderr.is_empty() {
        stderr
    } else {
        "No journal logs available for this service.".to_string()
    };

    Ok(Json(ServiceLogsResponse {
        unit: clean_unit,
        logs,
    }))
}

pub async fn restart_systemd_service_handler(
    AxumPath(unit): AxumPath<String>,
) -> Result<Json<ServiceActionResponse>, AppError> {
    let clean_unit = validate_unit_name(&unit)?;

    let out = tokio::time::timeout(
        Duration::from_secs(20),
        Command::new("sudo")
            .args(["-n", "systemctl", "restart", &clean_unit])
            .output(),
    )
    .await
    .map_err(|_| AppError::service_unavailable("systemctl restart timed out"))?
    .map_err(|e| AppError::service_unavailable(format!("failed to execute systemctl: {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::forbidden(if err.is_empty() {
            format!("permission denied restarting {clean_unit} (configure passwordless sudo for systemctl restart if needed)")
        } else {
            err
        }));
    }

    Ok(Json(ServiceActionResponse {
        unit: clean_unit,
        status: "restarted",
    }))
}
