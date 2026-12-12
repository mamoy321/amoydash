use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use axum::{extract::State, Json};
use chrono::Utc;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use crate::backup::load_telegram_config;
use crate::db::Database;
use crate::docker::ContainerInfo;
use crate::error::AppError;
use crate::state::AppState;
use crate::stats::SystemStats;

pub const SETTINGS_ALERT_CONFIG_KEY: &str = "alert_config";
pub const SETTINGS_ALERT_HISTORY_KEY: &str = "alert_history";
const MAX_ALERT_HISTORY: usize = 30;
const BREACH_STREAK_REQUIRED: u8 = 2;
const INTENTIONAL_STOP_WINDOW_SECS: i64 = 180;

fn default_true() -> bool {
    true
}

fn default_threshold() -> u8 {
    85
}

fn default_cooldown_minutes() -> u32 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AlertConfig {
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub cpu_enabled: bool,
    #[serde(default = "default_threshold")]
    pub cpu_threshold: u8,
    #[serde(default = "default_true")]
    pub ram_enabled: bool,
    #[serde(default = "default_threshold")]
    pub ram_threshold: u8,
    #[serde(default = "default_true")]
    pub disk_enabled: bool,
    #[serde(default = "default_threshold")]
    pub disk_threshold: u8,
    #[serde(default = "default_true")]
    pub container_crash_enabled: bool,
    #[serde(default = "default_true")]
    pub node_offline_enabled: bool,
    #[serde(default = "default_cooldown_minutes")]
    pub cooldown_minutes: u32,
    #[serde(default)]
    pub chat_id_override: String,
}

impl Default for AlertConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            cpu_enabled: true,
            cpu_threshold: 85,
            ram_enabled: true,
            ram_threshold: 85,
            disk_enabled: true,
            disk_threshold: 85,
            container_crash_enabled: true,
            node_offline_enabled: true,
            cooldown_minutes: 30,
            chat_id_override: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertEvent {
    pub timestamp: i64,
    pub kind: String,
    pub severity: String,
    pub title: String,
    pub message: String,
    pub delivered: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AlertConfigResponse {
    pub config: AlertConfig,
    pub telegram_ready: bool,
    pub effective_chat_id: String,
    pub history: Vec<AlertEvent>,
}

#[derive(Debug, Default)]
struct AlertRuntimeState {
    cpu_breach_streak: u8,
    ram_breach_streak: u8,
    disk_breach_streak: u8,
    active_alerts: HashSet<String>,
    last_sent: HashMap<String, i64>,
    prev_container_states: HashMap<String, String>,
    intentionally_stopped: HashMap<String, i64>,
    node_offline_streaks: HashMap<i64, u8>,
}

#[derive(Clone, Default)]
pub struct AlertMonitor {
    runtime: Arc<Mutex<AlertRuntimeState>>,
}

#[derive(Debug, Clone)]
struct PendingAlert {
    kind: &'static str,
    severity: &'static str,
    title: String,
    message: String,
    container_id_for_logs: Option<String>,
}

pub fn load_alert_config(db: &Database) -> Result<AlertConfig, AppError> {
    let raw = db.get_setting(SETTINGS_ALERT_CONFIG_KEY)?;
    match raw {
        Some(val) if !val.trim().is_empty() => Ok(serde_json::from_str(&val).unwrap_or_default()),
        _ => Ok(AlertConfig::default()),
    }
}

pub fn save_alert_config(db: &Database, cfg: &AlertConfig) -> Result<(), AppError> {
    validate_alert_config(cfg)?;
    let encoded = serde_json::to_string(cfg)
        .map_err(|e| AppError::internal(format!("serialize alert config: {e}")))?;
    db.set_setting(SETTINGS_ALERT_CONFIG_KEY, &encoded)
}

pub fn validate_alert_config(cfg: &AlertConfig) -> Result<(), AppError> {
    for (label, value) in [
        ("cpu_threshold", cfg.cpu_threshold),
        ("ram_threshold", cfg.ram_threshold),
        ("disk_threshold", cfg.disk_threshold),
    ] {
        if !(50..=99).contains(&value) {
            return Err(AppError::bad_request(format!(
                "{label} must be between 50 and 99"
            )));
        }
    }
    if !(1..=1440).contains(&cfg.cooldown_minutes) {
        return Err(AppError::bad_request(
            "cooldown_minutes must be between 1 and 1440",
        ));
    }
    let chat = cfg.chat_id_override.trim();
    if !chat.is_empty()
        && (chat.len() > 64
            || !chat
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '@')))
    {
        return Err(AppError::bad_request("invalid chat_id_override"));
    }
    Ok(())
}

pub fn load_alert_history(db: &Database) -> Result<Vec<AlertEvent>, AppError> {
    let raw = db.get_setting(SETTINGS_ALERT_HISTORY_KEY)?;
    match raw {
        Some(val) if !val.trim().is_empty() => Ok(serde_json::from_str(&val).unwrap_or_default()),
        _ => Ok(Vec::new()),
    }
}

pub fn append_alert_history(db: &Database, event: AlertEvent) -> Result<Vec<AlertEvent>, AppError> {
    let mut history = load_alert_history(db)?;
    history.insert(0, event);
    history.truncate(MAX_ALERT_HISTORY);
    let encoded = serde_json::to_string(&history)
        .map_err(|e| AppError::internal(format!("serialize alert history: {e}")))?;
    db.set_setting(SETTINGS_ALERT_HISTORY_KEY, &encoded)?;
    Ok(history)
}

pub fn clear_alert_history(db: &Database) -> Result<(), AppError> {
    db.set_setting(SETTINGS_ALERT_HISTORY_KEY, "[]")
}

fn is_crashed_state(state: &str) -> bool {
    let lower = state.to_ascii_lowercase();
    matches!(lower.as_str(), "exited" | "dead" | "restarting" | "oomkilled")
}

impl AlertMonitor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark_intentional_stop(&self, id_or_name: &str) {
        let key = id_or_name.trim().trim_start_matches('/').to_string();
        if key.is_empty() {
            return;
        }
        let now = Utc::now().timestamp();
        let mut rt_guard = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        let rt = &mut *rt_guard;
        rt.intentionally_stopped.insert(key, now);
    }

    fn evaluate_snapshot(
        &self,
        cfg: &AlertConfig,
        stats: &SystemStats,
        containers: &[ContainerInfo],
        now: i64,
    ) -> Vec<PendingAlert> {
        let mut rt_guard = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        let rt = &mut *rt_guard;
        rt.intentionally_stopped
            .retain(|_, ts| now - *ts <= INTENTIONAL_STOP_WINDOW_SECS);

        let cooldown_secs = (cfg.cooldown_minutes as i64) * 60;
        let mut alerts = Vec::new();

        Self::check_resource(
            &mut rt.cpu_breach_streak,
            &mut rt.active_alerts,
            &mut rt.last_sent,
            "cpu",
            "CPU",
            cfg.cpu_enabled,
            stats.cpu_percent,
            cfg.cpu_threshold,
            cooldown_secs,
            now,
            &mut alerts,
        );

        Self::check_resource(
            &mut rt.ram_breach_streak,
            &mut rt.active_alerts,
            &mut rt.last_sent,
            "ram",
            "RAM",
            cfg.ram_enabled,
            stats.memory.percent,
            cfg.ram_threshold,
            cooldown_secs,
            now,
            &mut alerts,
        );

        Self::check_resource(
            &mut rt.disk_breach_streak,
            &mut rt.active_alerts,
            &mut rt.last_sent,
            "disk",
            "Disk",
            cfg.disk_enabled,
            stats.disk.percent,
            cfg.disk_threshold,
            cooldown_secs,
            now,
            &mut alerts,
        );

        if cfg.container_crash_enabled {
            let mut current_states = HashMap::with_capacity(containers.len());
            for c in containers {
                let cname = c.name.trim_start_matches('/').to_string();
                let cstate = c.state.to_ascii_lowercase();
                let key = format!("container:{cname}");
                let prev = rt.prev_container_states.get(&cname).cloned();
                current_states.insert(cname.clone(), cstate.clone());

                let was_intentional = rt.intentionally_stopped.contains_key(&cname)
                    || rt.intentionally_stopped.contains_key(&c.id)
                    || rt
                        .intentionally_stopped
                        .keys()
                        .any(|k| c.id.starts_with(k) || k.starts_with(&c.id));

                if let Some(prev_state) = prev {
                    if prev_state == "running" && is_crashed_state(&cstate) && !was_intentional {
                        let can_send = rt
                            .last_sent
                            .get(&key)
                            .map(|last| now - *last >= cooldown_secs)
                            .unwrap_or(true);
                        if can_send {
                            rt.active_alerts.insert(key.clone());
                            rt.last_sent.insert(key.clone(), now);
                            alerts.push(PendingAlert {
                                kind: "container",
                                severity: "critical",
                                title: format!("Container Stopped: {cname}"),
                                message: format!(
                                    "Container {cname} ({}) changed from running to {cstate}.",
                                    c.image
                                ),
                                container_id_for_logs: Some(c.id.clone()),
                            });
                        }
                    } else if cstate == "running" && rt.active_alerts.remove(&key) {
                        alerts.push(PendingAlert {
                            kind: "container",
                            severity: "recovered",
                            title: format!("Container Recovered: {cname}"),
                            message: format!("Container {cname} is running again."),
                            container_id_for_logs: None,
                        });
                    }
                }
            }
            rt.prev_container_states = current_states;
        }

        alerts
    }

    #[allow(clippy::too_many_arguments)]
    fn check_resource(
        streak: &mut u8,
        active_alerts: &mut HashSet<String>,
        last_sent: &mut HashMap<String, i64>,
        kind: &'static str,
        label: &str,
        enabled: bool,
        value: f64,
        threshold: u8,
        cooldown_secs: i64,
        now: i64,
        out: &mut Vec<PendingAlert>,
    ) {
        if !enabled {
            *streak = 0;
            active_alerts.remove(kind);
            return;
        }

        let thresh_f = threshold as f64;
        if value >= thresh_f {
            *streak = streak.saturating_add(1);
            if *streak >= BREACH_STREAK_REQUIRED {
                let can_send = last_sent
                    .get(kind)
                    .map(|last| now - *last >= cooldown_secs)
                    .unwrap_or(true);
                if can_send {
                    active_alerts.insert(kind.to_string());
                    last_sent.insert(kind.to_string(), now);
                    out.push(PendingAlert {
                        kind,
                        severity: if value >= 95.0 { "critical" } else { "warning" },
                        title: format!("High {label} Usage: {value:.1}%"),
                        message: format!(
                            "{label} utilization reached {value:.1}% (threshold {threshold}%)."
                        ),
                        container_id_for_logs: None,
                    });
                }
            }
        } else {
            *streak = 0;
            if value <= (thresh_f - 5.0).max(0.0) && active_alerts.remove(kind) {
                out.push(PendingAlert {
                    kind,
                    severity: "recovered",
                    title: format!("{label} Recovered: {value:.1}%"),
                    message: format!(
                        "{label} utilization returned to normal ({value:.1}%, threshold {threshold}%)."
                    ),
                    container_id_for_logs: None,
                });
            }
        }
    }

    async fn fetch_container_log_tail(state: &AppState, id: &str) -> Option<String> {
        let stream = state.docker.stream_logs(id, 15).await.ok()?;
        let mut collected = String::new();
        let fut = async {
            let mut s = stream;
            while let Some(Ok(chunk)) = s.next().await {
                if let Ok(text) = std::str::from_utf8(&chunk) {
                    collected.push_str(text);
                    if collected.len() >= 1500 {
                        break;
                    }
                }
            }
        };
        let _ = tokio::time::timeout(std::time::Duration::from_secs(3), fut).await;
        let trimmed = collected.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.chars().take(1200).collect())
        }
    }

    pub async fn evaluate_once(&self, state: &AppState) -> Result<Vec<AlertEvent>, AppError> {
        let cfg = load_alert_config(&state.db)?;
        if !cfg.enabled {
            return Ok(Vec::new());
        }

        let stats = state.stats.collect().await?;
        let containers = state.docker.list_containers().await.unwrap_or_default();
        let now = Utc::now().timestamp();
        let mut pending = self.evaluate_snapshot(&cfg, &stats, &containers, now);

        if cfg.node_offline_enabled {
            if let Ok(node_results) = state.nodes.probe_all_enabled(&state.db).await {
                let cooldown_secs = (cfg.cooldown_minutes as i64) * 60;
                let mut rt_guard = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
                let rt = &mut *rt_guard;
                for (node, snap) in node_results {
                    let key = format!("node:{}", node.id);
                    if !snap.online {
                        let streak = rt.node_offline_streaks.entry(node.id).or_insert(0);
                        *streak = streak.saturating_add(1);
                        if *streak >= BREACH_STREAK_REQUIRED {
                            let can_send = rt
                                .last_sent
                                .get(&key)
                                .map(|last| now - *last >= cooldown_secs)
                                .unwrap_or(true);
                            if can_send {
                                rt.active_alerts.insert(key.clone());
                                rt.last_sent.insert(key, now);
                                let err_detail = snap
                                    .last_error
                                    .unwrap_or_else(|| "unreachable".to_string());
                                pending.push(PendingAlert {
                                    kind: "node",
                                    severity: "critical",
                                    title: format!("VPS Node Offline: {}", node.name),
                                    message: format!(
                                        "Node {} ({}) failed health check: {err_detail}",
                                        node.name, node.url
                                    ),
                                    container_id_for_logs: None,
                                });
                            }
                        }
                    } else {
                        rt.node_offline_streaks.insert(node.id, 0);
                        if rt.active_alerts.remove(&key) {
                            pending.push(PendingAlert {
                                kind: "node",
                                severity: "recovered",
                                title: format!("VPS Node Recovered: {}", node.name),
                                message: format!("Node {} ({}) is back online.", node.name, node.url),
                                container_id_for_logs: None,
                            });
                        }
                    }
                }
            }
        }

        let mut events = Vec::new();
        for item in pending {
            let mut body = format!(
                "[AmoyDash Alert] {}\n{}",
                item.title, item.message
            );
            if let Some(ref cid) = item.container_id_for_logs {
                if let Some(tail) = Self::fetch_container_log_tail(state, cid).await {
                    body.push_str("\n\nLast logs:\n");
                    body.push_str(&tail);
                }
            }

            let override_chat = if cfg.chat_id_override.trim().is_empty() {
                None
            } else {
                Some(cfg.chat_id_override.as_str())
            };

            let send_res = state
                .backup
                .send_telegram_alert(&state.db, override_chat, &body)
                .await;

            let (delivered, error) = match send_res {
                Ok(()) => (true, None),
                Err(err) => (false, Some(format!("{err:?}"))),
            };

            let event = AlertEvent {
                timestamp: now,
                kind: item.kind.to_string(),
                severity: item.severity.to_string(),
                title: item.title,
                message: item.message,
                delivered,
                error,
            };
            let _ = append_alert_history(&state.db, event.clone());
            events.push(event);
        }

        Ok(events)
    }

    pub async fn send_test_alert(&self, state: &AppState) -> Result<AlertEvent, AppError> {
        let cfg = load_alert_config(&state.db)?;
        let now = Utc::now().timestamp();
        let override_chat = if cfg.chat_id_override.trim().is_empty() {
            None
        } else {
            Some(cfg.chat_id_override.as_str())
        };
        let text = format!(
            "[AmoyDash Alert] Test Notification\nTelegram health & crash alerts are active ({}).",
            Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
        );

        state
            .backup
            .send_telegram_alert(&state.db, override_chat, &text)
            .await?;

        let event = AlertEvent {
            timestamp: now,
            kind: "test".to_string(),
            severity: "info".to_string(),
            title: "Test Alert".to_string(),
            message: "Telegram alert test delivered successfully.".to_string(),
            delivered: true,
            error: None,
        };
        let _ = append_alert_history(&state.db, event.clone());
        Ok(event)
    }
}

fn build_alert_config_response(db: &Database) -> Result<AlertConfigResponse, AppError> {
    let config = load_alert_config(db)?;
    let tg = load_telegram_config(db)?;
    let effective_chat_id = if !config.chat_id_override.trim().is_empty() {
        config.chat_id_override.trim().to_string()
    } else {
        tg.chat_id.trim().to_string()
    };
    let telegram_ready = !tg.bot_token.trim().is_empty() && !effective_chat_id.is_empty();
    let history = load_alert_history(db)?;
    Ok(AlertConfigResponse {
        config,
        telegram_ready,
        effective_chat_id,
        history,
    })
}

pub async fn get_alert_config_handler(
    State(state): State<AppState>,
) -> Result<Json<AlertConfigResponse>, AppError> {
    Ok(Json(build_alert_config_response(&state.db)?))
}

pub async fn update_alert_config_handler(
    State(state): State<AppState>,
    Json(mut payload): Json<AlertConfig>,
) -> Result<Json<AlertConfigResponse>, AppError> {
    payload.chat_id_override = payload.chat_id_override.trim().to_string();
    save_alert_config(&state.db, &payload)?;
    Ok(Json(build_alert_config_response(&state.db)?))
}

pub async fn test_alert_handler(
    State(state): State<AppState>,
) -> Result<Json<AlertEvent>, AppError> {
    let event = state.alerts.send_test_alert(&state).await?;
    Ok(Json(event))
}

pub async fn clear_alert_history_handler(
    State(state): State<AppState>,
) -> Result<Json<AlertConfigResponse>, AppError> {
    clear_alert_history(&state.db)?;
    Ok(Json(build_alert_config_response(&state.db)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::{DiskStats, MemoryStats, NetworkStats};

    fn sample_stats(cpu: f64, ram: f64, disk: f64) -> SystemStats {
        SystemStats {
            cpu_percent: cpu,
            cpu_cores: 2,
            load_avg: [0.5, 0.4, 0.3],
            uptime_seconds: 3600,
            hostname: "vps".to_string(),
            memory: MemoryStats {
                total: 1000,
                used: (ram * 10.0) as u64,
                free: 1000 - (ram * 10.0) as u64,
                percent: ram,
            },
            disk: DiskStats {
                total: 1000,
                used: (disk * 10.0) as u64,
                free: 1000 - (disk * 10.0) as u64,
                percent: disk,
            },
            network: NetworkStats {
                rx_bytes: 0,
                tx_bytes: 0,
            },
        }
    }

    fn sample_container(id: &str, name: &str, state: &str) -> ContainerInfo {
        ContainerInfo {
            id: id.to_string(),
            name: name.to_string(),
            image: "nginx:alpine".to_string(),
            state: state.to_string(),
            ip_addresses: vec!["172.17.0.2".to_string()],
            ports: vec![],
            created: 1,
        }
    }

    #[test]
    fn resource_alert_requires_two_consecutive_breaches_respects_cooldown_and_recovers() {
        let monitor = AlertMonitor::new();
        let cfg = AlertConfig {
            enabled: true,
            cpu_threshold: 85,
            cooldown_minutes: 30,
            ..AlertConfig::default()
        };

        let first = monitor.evaluate_snapshot(&cfg, &sample_stats(90.0, 40.0, 30.0), &[], 1000);
        assert!(first.is_empty());

        let second = monitor.evaluate_snapshot(&cfg, &sample_stats(91.0, 40.0, 30.0), &[], 1060);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].kind, "cpu");
        assert_eq!(second[0].severity, "warning");

        let during_cooldown =
            monitor.evaluate_snapshot(&cfg, &sample_stats(92.0, 40.0, 30.0), &[], 1120);
        assert!(during_cooldown.is_empty());

        let recovered =
            monitor.evaluate_snapshot(&cfg, &sample_stats(70.0, 40.0, 30.0), &[], 1200);
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].kind, "cpu");
        assert_eq!(recovered[0].severity, "recovered");
    }

    #[test]
    fn container_crash_alert_ignores_intentional_stop_and_fires_on_unexpected_exit() {
        let monitor = AlertMonitor::new();
        let cfg = AlertConfig {
            enabled: true,
            cooldown_minutes: 10,
            ..AlertConfig::default()
        };

        let baseline = monitor.evaluate_snapshot(
            &cfg,
            &sample_stats(10.0, 20.0, 30.0),
            &[
                sample_container("cid111", "/app-one", "running"),
                sample_container("cid222", "/app-two", "running"),
            ],
            1000,
        );
        assert!(baseline.is_empty());

        monitor.mark_intentional_stop("cid111");

        let after_stop = monitor.evaluate_snapshot(
            &cfg,
            &sample_stats(10.0, 20.0, 30.0),
            &[
                sample_container("cid111", "/app-one", "exited"),
                sample_container("cid222", "/app-two", "exited"),
            ],
            1060,
        );
        assert_eq!(after_stop.len(), 1);
        assert_eq!(after_stop[0].kind, "container");
        assert!(after_stop[0].title.contains("app-two"));

        let after_restart = monitor.evaluate_snapshot(
            &cfg,
            &sample_stats(10.0, 20.0, 30.0),
            &[
                sample_container("cid111", "/app-one", "exited"),
                sample_container("cid222", "/app-two", "running"),
            ],
            1120,
        );
        assert_eq!(after_restart.len(), 1);
        assert_eq!(after_restart[0].severity, "recovered");
    }
}
