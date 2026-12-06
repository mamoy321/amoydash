use std::collections::HashSet;
use std::path::Path;

use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Utc};
use serde::{Deserialize, Serialize};

use crate::db::{BackupRunRecord, Database};
use crate::error::AppError;

pub const CLOUD_TELEGRAM_LIMIT_BYTES: u64 = 50 * 1024 * 1024;
pub const LOCAL_TELEGRAM_LIMIT_BYTES: u64 = 2000 * 1024 * 1024;
pub const SETTINGS_TELEGRAM_KEY: &str = "backup_telegram";
pub const SETTINGS_POLICY_KEY: &str = "backup_policy";

const VALID_TARGET_KINDS: &[&str] = &[
    "amoydash_core",
    "docker_stack",
    "docker_volume",
    "host_path",
    "cli_hook",
];

const VALID_WEEKDAYS: &[&str] = &["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

fn default_api_base_url() -> String {
    "http://127.0.0.1:8081".to_string()
}

fn default_frequency() -> String {
    "daily".to_string()
}

fn default_interval_hours() -> u32 {
    24
}

fn default_run_hour() -> u8 {
    2
}

fn default_weekly_anchor_day() -> String {
    "sun".to_string()
}

fn default_keep_daily_min() -> usize {
    3
}

fn default_keep_weekly_count() -> usize {
    4
}

fn default_keep_local_count() -> usize {
    1
}

fn default_operator_user() -> String {
    if let Ok(user) = std::env::var("AMOYDASH_OPERATOR_USER") {
        if let Ok(valid) = validate_operator_user(&user) {
            return valid;
        }
    }
    "ubuntu".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TelegramBackupConfig {
    pub bot_token: String,
    pub chat_id: String,
    #[serde(default = "default_api_base_url")]
    pub api_base_url: String,
}

impl Default for TelegramBackupConfig {
    fn default() -> Self {
        Self {
            bot_token: String::new(),
            chat_id: String::new(),
            api_base_url: default_api_base_url(),
        }
    }
}

impl TelegramBackupConfig {
    pub fn to_view(&self) -> TelegramBackupConfigView {
        let preview = mask_bot_token(&self.bot_token);
        TelegramBackupConfigView {
            bot_token_configured: preview.is_some(),
            bot_token_preview: preview,
            chat_id: self.chat_id.clone(),
            api_base_url: self.api_base_url.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TelegramBackupConfigView {
    pub bot_token_configured: bool,
    pub bot_token_preview: Option<String>,
    pub chat_id: String,
    pub api_base_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateTelegramBackupConfig {
    pub bot_token: Option<String>,
    pub chat_id: Option<String>,
    pub api_base_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct BackupPolicy {
    pub enabled: bool,
    #[serde(default = "default_frequency")]
    pub frequency: String,
    #[serde(default = "default_interval_hours")]
    pub interval_hours: u32,
    #[serde(default = "default_run_hour")]
    pub run_hour: u8,
    pub run_minute: u8,
    #[serde(default = "default_weekly_anchor_day")]
    pub weekly_anchor_day: String,
    #[serde(default = "default_keep_daily_min")]
    pub keep_daily_min: usize,
    #[serde(default = "default_keep_weekly_count")]
    pub keep_weekly_count: usize,
    #[serde(default = "default_keep_local_count")]
    pub keep_local_count: usize,
    #[serde(default = "default_operator_user")]
    pub operator_user: String,
}

impl Default for BackupPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            frequency: default_frequency(),
            interval_hours: default_interval_hours(),
            run_hour: default_run_hour(),
            run_minute: 0,
            weekly_anchor_day: default_weekly_anchor_day(),
            keep_daily_min: default_keep_daily_min(),
            keep_weekly_count: default_keep_weekly_count(),
            keep_local_count: default_keep_local_count(),
            operator_user: default_operator_user(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateBackupConfigRequest {
    pub telegram: Option<UpdateTelegramBackupConfig>,
    pub policy: Option<BackupPolicy>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct BackupConfigResponse {
    pub telegram: TelegramBackupConfigView,
    pub policy: BackupPolicy,
    pub endpoint_upload_limit_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TargetRunOutcome {
    pub target_id: i64,
    pub name: String,
    pub kind: String,
    pub status: String,
    pub size_bytes: u64,
    pub error: Option<String>,
}

pub fn mask_bot_token(token: &str) -> Option<String> {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return Some("***".to_string());
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    Some(format!("{prefix}...{suffix}"))
}

fn extract_url_host(url: &str) -> Option<String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let host_port = authority.rsplit('@').next().unwrap_or(authority);
    if host_port.starts_with('[') {
        let end = host_port.find(']')?;
        let host = &host_port[1..end];
        if host.is_empty() {
            return None;
        }
        return Some(host.to_string());
    }
    let host = host_port.split(':').next().unwrap_or(host_port);
    if host.is_empty() {
        None
    } else {
        Some(host.to_string())
    }
}

pub fn validate_telegram_api_url(url: &str) -> Result<String, AppError> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err(AppError::bad_request("telegram api_base_url cannot be empty"));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad_request(
            "telegram api_base_url cannot contain whitespace or control characters",
        ));
    }
    let lower = trimmed.to_ascii_lowercase();
    let normalized = if lower.starts_with("https://") {
        format!("https://{}", &trimmed[8..])
    } else if lower.starts_with("http://") {
        format!("http://{}", &trimmed[7..])
    } else {
        return Err(AppError::bad_request(
            "telegram api_base_url must start with http:// or https://",
        ));
    };
    let clean = normalized.trim_end_matches('/').to_string();
    if extract_url_host(&clean).is_none() {
        return Err(AppError::bad_request(
            "telegram api_base_url must include a valid host",
        ));
    }
    Ok(clean)
}

pub fn endpoint_upload_limit_bytes(api_base_url: &str) -> u64 {
    match extract_url_host(api_base_url).as_deref() {
        Some("api.telegram.org") => CLOUD_TELEGRAM_LIMIT_BYTES,
        _ => LOCAL_TELEGRAM_LIMIT_BYTES,
    }
}

pub fn merge_telegram_config(
    existing: &TelegramBackupConfig,
    update: UpdateTelegramBackupConfig,
) -> Result<TelegramBackupConfig, AppError> {
    let current_masked = mask_bot_token(&existing.bot_token);
    let bot_token = match update.bot_token {
        None => existing.bot_token.clone(),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty()
                || trimmed == "***"
                || current_masked.as_deref() == Some(trimmed)
            {
                existing.bot_token.clone()
            } else {
                if raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
                    return Err(AppError::bad_request(
                        "telegram bot_token cannot contain whitespace or control characters",
                    ));
                }
                trimmed.to_string()
            }
        }
    };

    let chat_id = match update.chat_id {
        None => existing.chat_id.clone(),
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
                return Err(AppError::bad_request(
                    "telegram chat_id cannot contain whitespace or control characters",
                ));
            }
            trimmed.to_string()
        }
    };

    let api_base_url = match update.api_base_url {
        None => {
            if existing.api_base_url.trim().is_empty() {
                default_api_base_url()
            } else {
                validate_telegram_api_url(&existing.api_base_url)?
            }
        }
        Some(raw) => validate_telegram_api_url(&raw)?,
    };

    Ok(TelegramBackupConfig {
        bot_token,
        chat_id,
        api_base_url,
    })
}

pub fn validate_operator_user(user: &str) -> Result<String, AppError> {
    if user.is_empty() {
        return Err(AppError::bad_request("operator_user cannot be empty"));
    }
    if user.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad_request(
            "operator_user cannot contain whitespace or control characters",
        ));
    }
    if user == "root" {
        return Err(AppError::bad_request("operator_user cannot be root"));
    }
    if user.len() > 32 {
        return Err(AppError::bad_request(
            "operator_user cannot exceed 32 characters",
        ));
    }
    let bytes = user.as_bytes();
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first == b'_') {
        return Err(AppError::bad_request(
            "operator_user must start with a lowercase letter or underscore",
        ));
    }
    let body = if bytes.last() == Some(&b'$') {
        &bytes[1..bytes.len() - 1]
    } else {
        &bytes[1..]
    };
    if !body
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_' || *b == b'-')
    {
        return Err(AppError::bad_request(
            "operator_user contains invalid characters",
        ));
    }
    Ok(user.to_string())
}

pub fn validate_backup_policy(mut policy: BackupPolicy) -> Result<BackupPolicy, AppError> {
    let freq = policy.frequency.trim().to_ascii_lowercase();
    if freq != "daily" && freq != "interval_hours" {
        return Err(AppError::bad_request(
            "backup policy frequency must be daily or interval_hours",
        ));
    }
    policy.frequency = freq;

    if policy.interval_hours == 0 || policy.interval_hours > 720 {
        return Err(AppError::bad_request(
            "backup policy interval_hours must be between 1 and 720",
        ));
    }
    if policy.run_hour > 23 {
        return Err(AppError::bad_request(
            "backup policy run_hour must be between 0 and 23",
        ));
    }
    if policy.run_minute > 59 {
        return Err(AppError::bad_request(
            "backup policy run_minute must be between 0 and 59",
        ));
    }

    let anchor_day = policy.weekly_anchor_day.trim().to_ascii_lowercase();
    if !VALID_WEEKDAYS.contains(&anchor_day.as_str()) {
        return Err(AppError::bad_request(
            "backup policy weekly_anchor_day must be one of mon, tue, wed, thu, fri, sat, sun",
        ));
    }
    policy.weekly_anchor_day = anchor_day;

    if policy.keep_daily_min > 365 {
        return Err(AppError::bad_request(
            "backup policy keep_daily_min cannot exceed 365",
        ));
    }
    if policy.keep_weekly_count > 104 {
        return Err(AppError::bad_request(
            "backup policy keep_weekly_count cannot exceed 104",
        ));
    }
    if policy.keep_local_count > 100 {
        return Err(AppError::bad_request(
            "backup policy keep_local_count cannot exceed 100",
        ));
    }

    policy.operator_user = validate_operator_user(policy.operator_user.trim())?;
    Ok(policy)
}

fn has_control_or_newline(value: &str) -> bool {
    value.chars().any(|c| c == '\0' || c == '\r' || c == '\n' || c.is_control())
}

fn validate_absolute_source_path(path_str: &str) -> Result<(), AppError> {
    let trimmed = path_str.trim();
    if trimmed.is_empty() || has_control_or_newline(trimmed) {
        return Err(AppError::bad_request("source_ref cannot be empty or contain control characters"));
    }
    if !(trimmed.starts_with('/') || Path::new(trimmed).is_absolute()) {
        return Err(AppError::bad_request("source_ref must be an absolute path"));
    }
    if trimmed.split(['/', '\\']).any(|seg| seg == "..") {
        return Err(AppError::bad_request("source_ref cannot contain '..' segments"));
    }
    Ok(())
}

fn validate_docker_volume_name(name: &str) -> Result<(), AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || has_control_or_newline(trimmed) {
        return Err(AppError::bad_request("docker volume name cannot be empty"));
    }
    if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..") {
        return Err(AppError::bad_request("docker volume name contains invalid path characters"));
    }
    let bytes = trimmed.as_bytes();
    if !bytes[0].is_ascii_alphanumeric() {
        return Err(AppError::bad_request(
            "docker volume name must start with an alphanumeric character",
        ));
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'.' || *b == b'-')
    {
        return Err(AppError::bad_request(
            "docker volume name contains invalid characters",
        ));
    }
    Ok(())
}

pub fn validate_target_input(
    kind: &str,
    source_ref: &str,
    pre_command: Option<&str>,
) -> Result<(), AppError> {
    if !VALID_TARGET_KINDS.contains(&kind) {
        return Err(AppError::bad_request("invalid backup target kind"));
    }

    match kind {
        "docker_volume" => validate_docker_volume_name(source_ref)?,
        _ => validate_absolute_source_path(source_ref)?,
    }

    match kind {
        "cli_hook" => {
            let cmd = pre_command
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .ok_or_else(|| AppError::bad_request("cli_hook target requires pre_command"))?;
            if has_control_or_newline(cmd) {
                return Err(AppError::bad_request(
                    "pre_command cannot contain newlines or control characters",
                ));
            }
        }
        _ => {
            if let Some(cmd) = pre_command {
                if !cmd.trim().is_empty() {
                    return Err(AppError::bad_request(
                        "pre_command is only supported for cli_hook targets",
                    ));
                }
            }
        }
    }

    Ok(())
}

pub fn iso_week_bounds(timestamp: i64) -> (i64, i64) {
    let utc_dt = DateTime::from_timestamp(timestamp, 0).unwrap_or_else(Utc::now);
    let local_dt = utc_dt.with_timezone(&Local);
    let date = local_dt.date_naive();
    let days_from_monday = i64::from(date.weekday().num_days_from_monday());
    let monday = date - Duration::days(days_from_monday);
    let sunday = monday + Duration::days(6);

    let start_naive = monday.and_hms_opt(0, 0, 0).unwrap();
    let end_naive = sunday.and_hms_opt(23, 59, 59).unwrap();

    let start_ts = Local
        .from_local_datetime(&start_naive)
        .earliest()
        .map(|dt| dt.timestamp())
        .unwrap_or_else(|| start_naive.and_utc().timestamp());
    let end_ts = Local
        .from_local_datetime(&end_naive)
        .latest()
        .map(|dt| dt.timestamp())
        .unwrap_or_else(|| end_naive.and_utc().timestamp());

    (start_ts, end_ts)
}

pub fn is_weekly_anchor_day(timestamp: i64, weekly_anchor_day: &str) -> bool {
    let utc_dt = match DateTime::from_timestamp(timestamp, 0) {
        Some(dt) => dt,
        None => return false,
    };
    let weekday = utc_dt.with_timezone(&Local).weekday();
    let expected = match weekly_anchor_day.trim().to_ascii_lowercase().as_str() {
        "mon" => chrono::Weekday::Mon,
        "tue" => chrono::Weekday::Tue,
        "wed" => chrono::Weekday::Wed,
        "thu" => chrono::Weekday::Thu,
        "fri" => chrono::Weekday::Fri,
        "sat" => chrono::Weekday::Sat,
        "sun" => chrono::Weekday::Sun,
        _ => return false,
    };
    weekday == expected
}

pub fn should_mark_weekly_anchor(has_anchor_this_week: bool, is_anchor_day: bool) -> bool {
    !has_anchor_this_week || is_anchor_day
}

pub fn compute_telegram_prune_targets(
    runs: &[BackupRunRecord],
    keep_daily_min: usize,
    keep_weekly_count: usize,
) -> Vec<(i64, i64)> {
    let mut candidates: Vec<&BackupRunRecord> = runs
        .iter()
        .filter(|run| {
            run.pruned_at.is_none()
                && run.telegram_message_id.is_some()
                && (run.status == "success" || run.status == "warning")
        })
        .collect();

    candidates.sort_by(|a, b| b.started_at.cmp(&a.started_at).then_with(|| b.id.cmp(&a.id)));

    let mut protected: HashSet<i64> = HashSet::new();

    for run in candidates
        .iter()
        .filter(|r| r.is_weekly_anchor)
        .take(keep_weekly_count)
    {
        protected.insert(run.id);
    }

    for run in candidates
        .iter()
        .filter(|r| r.status == "success")
        .take(keep_daily_min)
    {
        protected.insert(run.id);
    }

    candidates
        .into_iter()
        .filter(|run| !protected.contains(&run.id))
        .filter_map(|run| run.telegram_message_id.map(|msg_id| (run.id, msg_id)))
        .collect()
}

pub fn extract_telegram_message_id(body: &str) -> Result<i64, AppError> {
    let val: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| AppError::service_unavailable(format!("invalid telegram response: {e}")))?;

    if val.get("ok").and_then(|v| v.as_bool()) != Some(true) {
        let description = val
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown telegram api error");
        return Err(AppError::service_unavailable(format!(
            "telegram api error: {description}"
        )));
    }

    val.get("result")
        .and_then(|r| r.get("message_id"))
        .and_then(|id| id.as_i64())
        .ok_or_else(|| AppError::service_unavailable("telegram response missing result.message_id"))
}

pub fn load_telegram_config(db: &Database) -> Result<TelegramBackupConfig, AppError> {
    match db.get_setting(SETTINGS_TELEGRAM_KEY)? {
        Some(raw) => serde_json::from_str(&raw)
            .map_err(|e| AppError::internal(format!("parse telegram backup config: {e}"))),
        None => Ok(TelegramBackupConfig::default()),
    }
}

pub fn save_telegram_config(
    db: &Database,
    config: &TelegramBackupConfig,
) -> Result<(), AppError> {
    let json = serde_json::to_string(config)
        .map_err(|e| AppError::internal(format!("serialize telegram backup config: {e}")))?;
    db.set_setting(SETTINGS_TELEGRAM_KEY, &json)
}

pub fn load_backup_policy(db: &Database) -> Result<BackupPolicy, AppError> {
    match db.get_setting(SETTINGS_POLICY_KEY)? {
        Some(raw) => serde_json::from_str(&raw)
            .map_err(|e| AppError::internal(format!("parse backup policy: {e}"))),
        None => Ok(BackupPolicy::default()),
    }
}

pub fn save_backup_policy(db: &Database, policy: &BackupPolicy) -> Result<(), AppError> {
    let json = serde_json::to_string(policy)
        .map_err(|e| AppError::internal(format!("serialize backup policy: {e}")))?;
    db.set_setting(SETTINGS_POLICY_KEY, &json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{BackupRunRecord, Database};

    fn make_run(
        id: i64,
        started_at: i64,
        status: &str,
        msg_id: Option<i64>,
        is_weekly_anchor: bool,
        pruned_at: Option<i64>,
    ) -> BackupRunRecord {
        BackupRunRecord {
            id,
            trigger: "scheduled".to_string(),
            status: status.to_string(),
            started_at,
            finished_at: Some(started_at + 10),
            archive_name: Some(format!("backup-{id}.tar.gz")),
            archive_size_bytes: Some(1024),
            targets_json: "[]".to_string(),
            log_text: String::new(),
            telegram_message_id: msg_id,
            telegram_chat_id: Some("-100123456".to_string()),
            is_weekly_anchor,
            pruned_at,
            warning_text: None,
            error_text: None,
        }
    }

    #[test]
    fn telegram_config_preserves_existing_token_when_masked_or_blank() {
        let token = "123456789:ABCDEF123456";
        assert_eq!(mask_bot_token(token).as_deref(), Some("1234...3456"));
        assert_eq!(mask_bot_token(""), None);
        assert_eq!(mask_bot_token("   "), None);
        assert_eq!(mask_bot_token("short"), Some("***".to_string()));

        let existing = TelegramBackupConfig {
            bot_token: token.to_string(),
            chat_id: "-100123456".to_string(),
            api_base_url: "http://127.0.0.1:8081".to_string(),
        };

        let merged_empty = merge_telegram_config(
            &existing,
            UpdateTelegramBackupConfig {
                bot_token: Some(String::new()),
                chat_id: None,
                api_base_url: None,
            },
        )
        .unwrap();
        assert_eq!(merged_empty.bot_token, token);

        let merged_none = merge_telegram_config(
            &existing,
            UpdateTelegramBackupConfig {
                bot_token: None,
                chat_id: Some("-100999".to_string()),
                api_base_url: None,
            },
        )
        .unwrap();
        assert_eq!(merged_none.bot_token, token);
        assert_eq!(merged_none.chat_id, "-100999");

        let merged_masked = merge_telegram_config(
            &existing,
            UpdateTelegramBackupConfig {
                bot_token: Some("1234...3456".to_string()),
                chat_id: None,
                api_base_url: None,
            },
        )
        .unwrap();
        assert_eq!(merged_masked.bot_token, token);

        let merged_stars = merge_telegram_config(
            &existing,
            UpdateTelegramBackupConfig {
                bot_token: Some("***".to_string()),
                chat_id: None,
                api_base_url: None,
            },
        )
        .unwrap();
        assert_eq!(merged_stars.bot_token, token);

        let merged_new = merge_telegram_config(
            &existing,
            UpdateTelegramBackupConfig {
                bot_token: Some("999888:NewSecretToken".to_string()),
                chat_id: None,
                api_base_url: Some("https://api.telegram.org/".to_string()),
            },
        )
        .unwrap();
        assert_eq!(merged_new.bot_token, "999888:NewSecretToken");
        assert_eq!(merged_new.api_base_url, "https://api.telegram.org");

        assert!(merge_telegram_config(
            &existing,
            UpdateTelegramBackupConfig {
                bot_token: Some("bad\ntoken".to_string()),
                chat_id: None,
                api_base_url: None,
            },
        )
        .is_err());

        let view = merged_new.to_view();
        assert!(view.bot_token_configured);
        assert_eq!(view.bot_token_preview.as_deref(), Some("9998...oken"));
    }

    #[test]
    fn telegram_retention_protects_daily_floor_and_weekly_anchors() {
        let base_ts = 1_700_000_000;
        let day = 86_400;
        let mut runs = Vec::new();
        for i in 0..10_i64 {
            let id = i + 1;
            let is_sunday_week1 = id == 7;
            runs.push(make_run(
                id,
                base_ts + i * day,
                "success",
                Some(1000 + id),
                is_sunday_week1,
                None,
            ));
        }

        let prune = compute_telegram_prune_targets(&runs, 3, 4);
        let pruned_ids: Vec<i64> = prune.iter().map(|(run_id, _)| *run_id).collect();
        assert_eq!(pruned_ids.len(), 6);
        for expected_pruned in 1..=6_i64 {
            assert!(
                prune.contains(&(expected_pruned, 1000 + expected_pruned)),
                "expected run {expected_pruned} to be pruned"
            );
        }
        assert!(!pruned_ids.contains(&7));
        assert!(!pruned_ids.contains(&8));
        assert!(!pruned_ids.contains(&9));
        assert!(!pruned_ids.contains(&10));

        runs.push(make_run(11, base_ts + 10 * day, "warning", Some(1011), false, None));
        runs.push(make_run(12, base_ts - day, "success", Some(999), false, Some(base_ts)));
        runs.push(make_run(13, base_ts - 2 * day, "failed", None, false, None));
        let prune_with_extra = compute_telegram_prune_targets(&runs, 3, 4);
        let extra_ids: Vec<i64> = prune_with_extra.iter().map(|(id, _)| *id).collect();
        assert!(extra_ids.contains(&11));
        assert!(!extra_ids.contains(&12));
        assert!(!extra_ids.contains(&13));
    }

    #[test]
    fn validation_rejects_root_operator_invalid_urls_and_oversized_archives() {
        assert!(validate_operator_user("root").is_err());
        assert!(validate_operator_user("").is_err());
        assert!(validate_operator_user("bad user").is_err());
        assert!(validate_operator_user(" ubuntu").is_err());
        assert!(validate_operator_user("1bad").is_err());
        assert_eq!(validate_operator_user("ubuntu").unwrap(), "ubuntu");
        assert_eq!(validate_operator_user("_svc-1$").unwrap(), "_svc-1$");

        assert!(validate_telegram_api_url("ftp://bad").is_err());
        assert!(validate_telegram_api_url("http://127.0.0.1:8081\nbad").is_err());
        assert_eq!(
            validate_telegram_api_url("http://127.0.0.1:8081///").unwrap(),
            "http://127.0.0.1:8081"
        );

        assert_eq!(
            endpoint_upload_limit_bytes("https://api.telegram.org"),
            50 * 1024 * 1024
        );
        assert_eq!(
            endpoint_upload_limit_bytes("http://127.0.0.1:8081"),
            2000 * 1024 * 1024
        );

        assert!(validate_target_input("cli_hook", "/home/ubuntu", Some("hermes backup")).is_ok());
        assert!(validate_target_input("cli_hook", "relative/path", Some("hermes backup")).is_err());
        assert!(validate_target_input("cli_hook", "/home/ubuntu", None).is_err());
        assert!(validate_target_input("docker_volume", "nextcloud_data", None).is_ok());
        assert!(validate_target_input("docker_volume", "../evil", None).is_err());
        assert!(validate_target_input("host_path", "/etc/../shadow", None).is_err());

        assert_eq!(
            extract_telegram_message_id(r#"{"ok":true,"result":{"message_id":777}}"#).unwrap(),
            777
        );
        assert!(extract_telegram_message_id(
            r#"{"ok":false,"error_code":400,"description":"Bad Request: chat not found"}"#
        )
        .is_err());

        assert!(should_mark_weekly_anchor(false, false));
        assert!(should_mark_weekly_anchor(true, true));
        assert!(!should_mark_weekly_anchor(true, false));

        let (start, end) = iso_week_bounds(1_700_000_000);
        assert!(start <= 1_700_000_000 && 1_700_000_000 <= end);
        let local_day = DateTime::from_timestamp(1_700_000_000, 0)
            .unwrap()
            .with_timezone(&Local)
            .weekday();
        let day_str = match local_day {
            chrono::Weekday::Mon => "mon",
            chrono::Weekday::Tue => "tue",
            chrono::Weekday::Wed => "wed",
            chrono::Weekday::Thu => "thu",
            chrono::Weekday::Fri => "fri",
            chrono::Weekday::Sat => "sat",
            chrono::Weekday::Sun => "sun",
        };
        assert!(is_weekly_anchor_day(1_700_000_000, day_str));

        let mut bad_policy = BackupPolicy::default();
        bad_policy.operator_user = "root".to_string();
        assert!(validate_backup_policy(bad_policy).is_err());

        let db = Database::open_in_memory().unwrap();
        let cfg = TelegramBackupConfig {
            bot_token: "123456:Secret".to_string(),
            chat_id: "-1001".to_string(),
            api_base_url: "http://127.0.0.1:8081".to_string(),
        };
        save_telegram_config(&db, &cfg).unwrap();
        assert_eq!(load_telegram_config(&db).unwrap(), cfg);
        let policy = validate_backup_policy(BackupPolicy::default()).unwrap();
        save_backup_policy(&db, &policy).unwrap();
        assert_eq!(load_backup_policy(&db).unwrap(), policy);
    }
}
