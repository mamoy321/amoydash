use std::collections::HashSet;
use std::future::Future;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration as StdDuration, UNIX_EPOCH};

use axum::{
    body::Bytes,
    extract::{Path as AxumPath, Query, State},
    Json,
};
use chrono::{DateTime, Datelike, Duration, Local, TimeZone, Timelike, Utc};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::db::{BackupRunRecord, BackupTargetRecord, Database, NewBackupTarget};
use crate::error::AppError;
use crate::state::AppState;

pub const CLOUD_TELEGRAM_LIMIT_BYTES: u64 = 50 * 1024 * 1024;
pub const LOCAL_TELEGRAM_LIMIT_BYTES: u64 = 2000 * 1024 * 1024;
pub const SETTINGS_TELEGRAM_KEY: &str = "backup_telegram";
pub const SETTINGS_POLICY_KEY: &str = "backup_policy";
pub const SETTINGS_LAST_SCHEDULED_KEY: &str = "backup_last_scheduled_at";
pub const SETTINGS_TARGET_EXCLUDES_KEY: &str = "backup_target_excludes";

const CLI_HOOK_TIMEOUT_SECS: u64 = 600;
const DOCKER_VOLUME_TIMEOUT_SECS: u64 = 600;
const TELEGRAM_MSG_TIMEOUT_SECS: u64 = 30;
const TELEGRAM_UPLOAD_TIMEOUT_SECS: u64 = 1800;
const TAR_ARCHIVE_TIMEOUT_SECS: u64 = 1800;
const MAX_LOG_TAIL_BYTES: usize = 4096;
const MAX_RUN_LOG_BYTES: usize = 65_536;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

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

fn default_prune_telegram_enabled() -> bool {
    true
}

fn default_operator_user() -> String {
    if let Ok(user) = std::env::var("AMOYDASH_OPERATOR_USER") {
        if let Ok(valid) = validate_operator_user(&user) {
            return valid;
        }
    }
    "ubuntu".to_string()
}

fn default_exclude_patterns() -> Vec<String> {
    vec![
        "node_modules".to_string(),
        ".git".to_string(),
        "target".to_string(),
        "__pycache__".to_string(),
        ".cache".to_string(),
        "*.log".to_string(),
        "*.tmp".to_string(),
    ]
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
    #[serde(default = "default_prune_telegram_enabled")]
    pub prune_telegram_enabled: bool,
    #[serde(default = "default_operator_user")]
    pub operator_user: String,
    #[serde(default = "default_exclude_patterns")]
    pub exclude_patterns: Vec<String>,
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
            prune_telegram_enabled: default_prune_telegram_enabled(),
            operator_user: default_operator_user(),
            exclude_patterns: default_exclude_patterns(),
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
    if trimmed.contains(['?', '#', '@']) {
        return Err(AppError::bad_request(
            "telegram api_base_url cannot contain query, fragment, or userinfo",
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
                if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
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
    let mut cleaned_excludes = Vec::new();
    for raw in &policy.exclude_patterns {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.len() > 128 || has_control_or_newline(trimmed) || trimmed.contains("..") {
            return Err(AppError::bad_request(format!(
                "invalid exclude pattern: {trimmed}"
            )));
        }
        if !cleaned_excludes.iter().any(|existing| existing == trimmed) {
            cleaned_excludes.push(trimmed.to_string());
        }
    }
    if cleaned_excludes.len() > 200 {
        return Err(AppError::bad_request(
            "backup policy cannot exceed 200 exclude patterns",
        ));
    }
    policy.exclude_patterns = cleaned_excludes;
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

pub fn verify_archive_size_for_endpoint(
    archive_size_bytes: u64,
    api_base_url: &str,
) -> Result<(), AppError> {
    let limit = endpoint_upload_limit_bytes(api_base_url);
    if archive_size_bytes > limit {
        let limit_mb = limit / (1024 * 1024);
        let actual_mb = archive_size_bytes as f64 / (1024.0 * 1024.0);
        return Err(AppError::bad_request(format!(
            "archive size ({actual_mb:.1} MB) exceeds Telegram endpoint upload limit ({limit_mb} MB); exclude large paths/volumes or switch to Local Bot API"
        )));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliHookOutput {
    pub exit_code: i32,
    pub stdout_tail: String,
    pub stderr_tail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedCliHint {
    pub name: String,
    pub source_ref: String,
    pub pre_command: String,
    pub output_pattern: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupManifest {
    pub run_id: i64,
    pub trigger: String,
    pub started_at: i64,
    pub hostname: String,
    pub status: String,
    pub targets: Vec<ManifestTargetEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestTargetEntry {
    pub target_id: i64,
    pub name: String,
    pub kind: String,
    pub source_ref: String,
    pub status: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    pub error: Option<String>,
}

pub trait BackupRunner: Send + Sync {
    fn run_cli_hook<'a>(
        &'a self,
        operator_user: &'a str,
        command: &'a str,
        source_ref: &'a str,
        output_pattern: Option<&'a str>,
        dest_dir: &'a Path,
    ) -> BoxFuture<'a, Result<CliHookOutput, AppError>>;

    fn backup_docker_volume<'a>(
        &'a self,
        volume_name: &'a str,
        dest_tar_gz: &'a Path,
    ) -> BoxFuture<'a, Result<(), AppError>>;

    fn list_docker_volumes(&self) -> BoxFuture<'_, Result<Vec<String>, AppError>>;

    fn detect_hermes_user_dir(
        &self,
        operator_user: &str,
    ) -> BoxFuture<'_, Option<DetectedCliHint>>;

    fn send_telegram_message<'a>(
        &'a self,
        api_base_url: &'a str,
        bot_token: &'a str,
        chat_id: &'a str,
        text: &'a str,
    ) -> BoxFuture<'a, Result<(), AppError>>;

    fn send_telegram_document<'a>(
        &'a self,
        api_base_url: &'a str,
        bot_token: &'a str,
        chat_id: &'a str,
        archive_path: &'a Path,
        caption: &'a str,
    ) -> BoxFuture<'a, Result<i64, AppError>>;

    fn delete_telegram_message<'a>(
        &'a self,
        api_base_url: &'a str,
        bot_token: &'a str,
        chat_id: &'a str,
        message_id: i64,
    ) -> BoxFuture<'a, Result<(), AppError>>;
}

pub struct SystemBackupRunner;

async fn probe_docker_binary() -> Option<&'static str> {
    for bin in [
        "docker",
        "/usr/bin/docker",
        "/usr/local/bin/docker",
        "/snap/bin/docker",
    ] {
        if let Ok(out) = Command::new(bin).arg("--version").output().await {
            if out.status.success() {
                return Some(bin);
            }
        }
    }
    None
}

fn tail_utf8(bytes: &[u8], max_bytes: usize) -> String {
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim();
    if trimmed.len() <= max_bytes {
        return trimmed.to_string();
    }
    let mut start = trimmed.len() - max_bytes;
    while start < trimmed.len() && !trimmed.is_char_boundary(start) {
        start += 1;
    }
    trimmed[start..].to_string()
}

fn combine_tails(stderr_tail: &str, stdout_tail: &str) -> String {
    match (stderr_tail.is_empty(), stdout_tail.is_empty()) {
        (false, false) => format!("{stderr_tail} | {stdout_tail}"),
        (false, true) => stderr_tail.to_string(),
        (true, false) => stdout_tail.to_string(),
        (true, true) => "no output".to_string(),
    }
}

fn redact_token(input: &str, token: &str) -> String {
    if token.is_empty() {
        input.to_string()
    } else {
        input.replace(token, "[REDACTED]")
    }
}

fn validate_bot_credentials(bot_token: &str, chat_id: &str) -> Result<(String, String), AppError> {
    let token = bot_token.trim();
    if token.is_empty() {
        return Err(AppError::bad_request("telegram bot_token is not configured"));
    }
    if token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad_request(
            "telegram bot_token contains invalid whitespace or control characters",
        ));
    }
    let chat = chat_id.trim();
    if chat.is_empty() {
        return Err(AppError::bad_request("telegram chat_id is not configured"));
    }
    if chat.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad_request(
            "telegram chat_id contains invalid whitespace or control characters",
        ));
    }
    Ok((token.to_string(), chat.to_string()))
}

fn format_curl_url_config(url: &str) -> String {
    let sanitized: String = url.chars().filter(|c| !c.is_control()).collect();
    let escaped = sanitized.replace('\\', "\\\\").replace('"', "\\\"");
    format!("url = \"{escaped}\"\n")
}

async fn execute_telegram_curl(
    api_base_url: &str,
    bot_token: &str,
    method: &str,
    extra_args: Vec<String>,
    timeout_secs: u64,
) -> Result<String, AppError> {
    let base = validate_telegram_api_url(api_base_url)?;
    let token = bot_token.trim();
    if token.is_empty() || token.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad_request("telegram bot_token is invalid"));
    }

    let url = format!("{base}/bot{token}/{method}");
    let config_payload = format_curl_url_config(&url);
    let mut cmd = Command::new("curl");
    cmd.args(["-K", "-", "-sS", "-X", "POST", "-w", "\n%{http_code}"])
        .args(&extra_args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);

    let mut child = cmd.spawn().map_err(|e| {
        AppError::service_unavailable(format!(
            "failed to execute curl for telegram {method}: {}",
            redact_token(&e.to_string(), token)
        ))
    })?;

    let output = tokio::time::timeout(StdDuration::from_secs(timeout_secs), async {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(config_payload.as_bytes()).await?;
            stdin.shutdown().await?;
        }
        child.wait_with_output().await
    })
    .await
    .map_err(|_| {
        AppError::service_unavailable(format!(
            "telegram {method} timed out after {timeout_secs}s"
        ))
    })?
    .map_err(|e| {
        AppError::service_unavailable(format!(
            "failed to execute curl for telegram {method}: {}",
            redact_token(&e.to_string(), token)
        ))
    })?;

    if !output.status.success() {
        let stderr = redact_token(&tail_utf8(&output.stderr, MAX_LOG_TAIL_BYTES), token);
        let msg = if stderr.is_empty() {
            format!(
                "curl exited with status {}",
                output.status.code().unwrap_or(-1)
            )
        } else {
            stderr
        };
        return Err(AppError::service_unavailable(format!(
            "telegram {method} request failed: {msg}"
        )));
    }

    let raw_stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let trimmed = raw_stdout.trim_end_matches(['\r', '\n']);
    let (body, status_code) = match trimmed.rsplit_once('\n') {
        Some((b, code)) => (b.trim(), code.trim().parse::<u16>().unwrap_or(0)),
        None => (trimmed.trim(), 0),
    };

    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        if val.get("ok").and_then(|v| v.as_bool()) == Some(true) {
            return Ok(body.to_string());
        }
        let description = val
            .get("description")
            .and_then(|v| v.as_str())
            .map(|s| redact_token(s, token))
            .unwrap_or_else(|| format!("HTTP {status_code}"));
        return Err(AppError::service_unavailable(format!(
            "telegram api error: {description}"
        )));
    }

    if !(200..300).contains(&status_code) {
        let snippet = redact_token(&tail_utf8(body.as_bytes(), 512), token);
        let detail = if snippet.is_empty() {
            format!("HTTP {status_code}")
        } else {
            format!("HTTP {status_code}: {snippet}")
        };
        return Err(AppError::service_unavailable(format!(
            "telegram {method} failed: {detail}"
        )));
    }

    Err(AppError::service_unavailable(format!(
        "invalid telegram {method} response"
    )))
}

fn resolve_operator_home_dir(operator_user: &str) -> PathBuf {
    if let Ok(passwd) = std::fs::read_to_string("/etc/passwd") {
        for line in passwd.lines() {
            let mut parts = line.split(':');
            let user = parts.next().unwrap_or("");
            if user == operator_user {
                if let Some(home) = parts.nth(4) {
                    let trimmed = home.trim();
                    if !trimmed.is_empty() {
                        return PathBuf::from(trimmed);
                    }
                }
            }
        }
    }
    PathBuf::from(format!("/home/{operator_user}"))
}

fn binary_in_path(name: &str) -> bool {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return true;
            }
        }
    }
    false
}

impl BackupRunner for SystemBackupRunner {
    fn run_cli_hook<'a>(
        &'a self,
        operator_user: &'a str,
        command: &'a str,
        source_ref: &'a str,
        output_pattern: Option<&'a str>,
        dest_dir: &'a Path,
    ) -> BoxFuture<'a, Result<CliHookOutput, AppError>> {
        Box::pin(async move {
            let clean_user = validate_operator_user(operator_user.trim())?;
            validate_absolute_source_path(source_ref)?;
            let clean_source = source_ref.trim();
            if has_control_or_newline(command) {
                return Err(AppError::bad_request(
                    "cli_hook command cannot contain newlines or control characters",
                ));
            }
            let validated_pat = validate_output_pattern(output_pattern)?;
            let pattern_arg = validated_pat.as_deref().unwrap_or("-");
            let cmd_trimmed = command.trim();
            let cmd_arg = if cmd_trimmed.is_empty() {
                "-"
            } else {
                cmd_trimmed
            };

            std::fs::create_dir_all(dest_dir)
                .map_err(|e| AppError::internal(format!("create hook staging dir: {e}")))?;

            let sudo_bin = if Path::new("/usr/bin/sudo").is_file() {
                "/usr/bin/sudo"
            } else {
                "sudo"
            };

            let mut cmd = Command::new(sudo_bin);
            cmd.args([
                "-n",
                "/usr/local/bin/amoydash-cli-hook",
                &clean_user,
                clean_source,
                &dest_dir.to_string_lossy(),
                pattern_arg,
                cmd_arg,
            ])
            .kill_on_drop(true);

            let output = tokio::time::timeout(
                StdDuration::from_secs(CLI_HOOK_TIMEOUT_SECS),
                cmd.output(),
            )
            .await
            .map_err(|_| {
                AppError::service_unavailable(format!(
                    "cli hook timed out after {CLI_HOOK_TIMEOUT_SECS}s"
                ))
            })?
            .map_err(|e| {
                AppError::service_unavailable(format!("failed to execute amoydash-cli-hook: {e}"))
            })?;

            let stdout_tail = tail_utf8(&output.stdout, MAX_LOG_TAIL_BYTES);
            let stderr_tail = tail_utf8(&output.stderr, MAX_LOG_TAIL_BYTES);
            let exit_code = output.status.code().unwrap_or(-1);

            if !output.status.success() {
                return Err(AppError::bad_request(format!(
                    "cli hook exited with code {exit_code}: {}",
                    combine_tails(&stderr_tail, &stdout_tail)
                )));
            }

            Ok(CliHookOutput {
                exit_code,
                stdout_tail,
                stderr_tail,
            })
        })
    }

    fn backup_docker_volume<'a>(
        &'a self,
        volume_name: &'a str,
        dest_tar_gz: &'a Path,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            validate_docker_volume_name(volume_name)?;
            let clean_vol = volume_name.trim();
            let parent = dest_tar_gz
                .parent()
                .ok_or_else(|| AppError::internal("volume archive missing parent directory"))?;
            let file_name = dest_tar_gz
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| AppError::internal("volume archive missing file name"))?;

            std::fs::create_dir_all(parent)
                .map_err(|e| AppError::internal(format!("create volume staging dir: {e}")))?;

            let docker_bin = probe_docker_binary().await.ok_or_else(|| {
                AppError::service_unavailable("docker CLI not found for volume snapshot")
            })?;

            let volume_mount = format!("{clean_vol}:/source:ro");
            let out_mount = format!("{}:/out", parent.to_string_lossy());
            let container_tar_path = format!("/out/{file_name}");

            let mut cmd = Command::new(docker_bin);
            cmd.args([
                "run",
                "--rm",
                "-v",
                &volume_mount,
                "-v",
                &out_mount,
                "alpine",
                "tar",
                "-czf",
                &container_tar_path,
                "-C",
                "/source",
                ".",
            ])
            .kill_on_drop(true);

            let output = tokio::time::timeout(
                StdDuration::from_secs(DOCKER_VOLUME_TIMEOUT_SECS),
                cmd.output(),
            )
            .await
            .map_err(|_| {
                AppError::service_unavailable(format!(
                    "docker volume backup for {clean_vol} timed out after {DOCKER_VOLUME_TIMEOUT_SECS}s"
                ))
            })?
            .map_err(|e| {
                AppError::service_unavailable(format!(
                    "failed to run docker volume snapshot for {clean_vol}: {e}"
                ))
            })?;

            if !output.status.success() {
                let stderr_tail = tail_utf8(&output.stderr, MAX_LOG_TAIL_BYTES);
                let stdout_tail = tail_utf8(&output.stdout, MAX_LOG_TAIL_BYTES);
                return Err(AppError::service_unavailable(format!(
                    "docker volume snapshot failed for {clean_vol}: {}",
                    combine_tails(&stderr_tail, &stdout_tail)
                )));
            }

            if !dest_tar_gz.is_file() {
                return Err(AppError::internal(format!(
                    "volume archive was not created for {clean_vol}"
                )));
            }

            Ok(())
        })
    }

    fn list_docker_volumes(&self) -> BoxFuture<'_, Result<Vec<String>, AppError>> {
        Box::pin(async move {
            let docker = bollard::Docker::connect_with_local_defaults().map_err(|e| {
                AppError::service_unavailable(format!("docker unavailable: {e}"))
            })?;
            let response = docker
                .list_volumes(None::<bollard::volume::ListVolumesOptions<String>>)
                .await
                .map_err(|e| {
                    AppError::service_unavailable(format!("list docker volumes failed: {e}"))
                })?;

            let volumes = response
                .volumes
                .unwrap_or_default()
                .into_iter()
                .map(|v| v.name)
                .collect();
            Ok(volumes)
        })
    }

    fn detect_hermes_user_dir(
        &self,
        operator_user: &str,
    ) -> BoxFuture<'_, Option<DetectedCliHint>> {
        let user = operator_user.trim().to_string();
        Box::pin(async move {
            if validate_operator_user(&user).is_err() {
                return None;
            }
            let home_dir = resolve_operator_home_dir(&user);
            let detected = home_dir.join(".local/bin/hermes").is_file()
                || home_dir.join(".hermes").exists()
                || Path::new("/usr/local/bin/hermes").is_file()
                || Path::new("/usr/bin/hermes").is_file()
                || binary_in_path("hermes");

            if detected {
                Some(DetectedCliHint {
                    name: "hermes".to_string(),
                    source_ref: home_dir.to_string_lossy().to_string(),
                    pre_command: "hermes backup".to_string(),
                    output_pattern: None,
                })
            } else {
                None
            }
        })
    }

    fn send_telegram_message<'a>(
        &'a self,
        api_base_url: &'a str,
        bot_token: &'a str,
        chat_id: &'a str,
        text: &'a str,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let (token, chat) = validate_bot_credentials(bot_token, chat_id)?;
            let args = vec![
                "--max-time".to_string(),
                TELEGRAM_MSG_TIMEOUT_SECS.to_string(),
                "--data-urlencode".to_string(),
                format!("chat_id={chat}"),
                "--data-urlencode".to_string(),
                format!("text={text}"),
            ];
            execute_telegram_curl(
                api_base_url,
                &token,
                "sendMessage",
                args,
                TELEGRAM_MSG_TIMEOUT_SECS + 5,
            )
            .await
            .map(|_| ())
        })
    }

    fn send_telegram_document<'a>(
        &'a self,
        api_base_url: &'a str,
        bot_token: &'a str,
        chat_id: &'a str,
        archive_path: &'a Path,
        caption: &'a str,
    ) -> BoxFuture<'a, Result<i64, AppError>> {
        Box::pin(async move {
            if !archive_path.is_file() {
                return Err(AppError::internal(format!(
                    "backup archive missing before upload: {}",
                    archive_path.display()
                )));
            }
            let (token, chat) = validate_bot_credentials(bot_token, chat_id)?;
            let args = vec![
                "--connect-timeout".to_string(),
                "30".to_string(),
                "--max-time".to_string(),
                TELEGRAM_UPLOAD_TIMEOUT_SECS.to_string(),
                "--form-string".to_string(),
                format!("chat_id={chat}"),
                "--form-string".to_string(),
                "parse_mode=HTML".to_string(),
                "--form-string".to_string(),
                format!("caption={caption}"),
                "-F".to_string(),
                format!("document=@{}", archive_path.to_string_lossy()),
            ];
            let body = execute_telegram_curl(
                api_base_url,
                &token,
                "sendDocument",
                args,
                TELEGRAM_UPLOAD_TIMEOUT_SECS + 30,
            )
            .await?;
            extract_telegram_message_id(&body)
        })
    }

    fn delete_telegram_message<'a>(
        &'a self,
        api_base_url: &'a str,
        bot_token: &'a str,
        chat_id: &'a str,
        message_id: i64,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let (token, chat) = validate_bot_credentials(bot_token, chat_id)?;
            let args = vec![
                "--max-time".to_string(),
                TELEGRAM_MSG_TIMEOUT_SECS.to_string(),
                "--data-urlencode".to_string(),
                format!("chat_id={chat}"),
                "--data-urlencode".to_string(),
                format!("message_id={message_id}"),
            ];
            execute_telegram_curl(
                api_base_url,
                &token,
                "deleteMessage",
                args,
                TELEGRAM_MSG_TIMEOUT_SECS + 5,
            )
            .await
            .map(|_| ())
        })
    }
}

pub struct RunLockGuard {
    flag: Arc<AtomicBool>,
}

impl Drop for RunLockGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

struct StagingCleanupGuard {
    path: PathBuf,
}

impl Drop for StagingCleanupGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_bits: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            state: [
                0x6a09_e667,
                0xbb67_ae85,
                0x3c6e_f372,
                0xa54f_f53a,
                0x510e_527f,
                0x9b05_688c,
                0x1f83_d9ab,
                0x5be0_cd19,
            ],
            buffer: [0u8; 64],
            buffer_len: 0,
            total_bits: 0,
        }
    }

    fn compress(state: &mut [u32; 8], block: &[u8; 64]) {
        const K: [u32; 64] = [
            0x428a_2f98, 0x7137_4491, 0xb5c0_fbcf, 0xe9b5_dba5, 0x3956_c25b, 0x59f1_11f1,
            0x923f_82a4, 0xab1c_5ed5, 0xd807_aa98, 0x1283_5b01, 0x2431_85be, 0x550c_7dc3,
            0x72be_5d74, 0x80de_b1fe, 0x9bdc_06a7, 0xc19b_f174, 0xe49b_69c1, 0xefbe_4786,
            0x0fc1_9dc6, 0x240c_a1cc, 0x2de9_2c6f, 0x4a74_84aa, 0x5cb0_a9dc, 0x76f9_88da,
            0x983e_5152, 0xa831_c66d, 0xb003_27c8, 0xbf59_7fc7, 0xc6e0_0bf3, 0xd5a7_9147,
            0x06ca_6351, 0x1429_2967, 0x27b7_0a85, 0x2e1b_2138, 0x4d2c_6dfc, 0x5338_0d13,
            0x650a_7354, 0x766a_0abb, 0x81c2_c92e, 0x9272_2c85, 0xa2bf_e8a1, 0xa81a_664b,
            0xc24b_8b70, 0xc76c_51a3, 0xd192_e819, 0xd699_0624, 0xf40e_3585, 0x106a_a070,
            0x19a4_c116, 0x1e37_6c08, 0x2748_774c, 0x34b0_bcb5, 0x391c_0cb3, 0x4ed8_aa4a,
            0x5b9c_ca4f, 0x682e_6ff3, 0x748f_82ee, 0x78a5_636f, 0x84c8_7814, 0x8cc7_0208,
            0x90be_fffa, 0xa450_6ceb, 0xbef9_a3f7, 0xc671_78f2,
        ];

        let mut w = [0u32; 64];
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64) * 8);
        if self.buffer_len > 0 {
            let take = (64 - self.buffer_len).min(data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            data = &data[take..];
            if self.buffer_len == 64 {
                let block = self.buffer;
                Self::compress(&mut self.state, &block);
                self.buffer_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            Self::compress(&mut self.state, &block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffer_len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        self.buffer[self.buffer_len] = 0x80;
        self.buffer_len += 1;
        if self.buffer_len > 56 {
            for b in &mut self.buffer[self.buffer_len..] {
                *b = 0;
            }
            let block = self.buffer;
            Self::compress(&mut self.state, &block);
            self.buffer_len = 0;
        }
        for b in &mut self.buffer[self.buffer_len..56] {
            *b = 0;
        }
        self.buffer[56..64].copy_from_slice(&self.total_bits.to_be_bytes());
        let block = self.buffer;
        Self::compress(&mut self.state, &block);

        let mut out = String::with_capacity(64);
        for word in self.state {
            out.push_str(&format!("{word:08x}"));
        }
        out
    }
}

fn collect_sorted_files(current: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(current)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            collect_sorted_files(&path, out)?;
        } else if ft.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn compute_dir_size_and_sha256(dir: &Path) -> std::io::Result<(u64, String, usize)> {
    let mut files = Vec::new();
    collect_sorted_files(dir, &mut files)?;
    let file_count = files.len();
    let mut hasher = Sha256::new();
    let mut total_size = 0u64;
    let mut buf = vec![0u8; 65_536];

    for path in files {
        let rel = path.strip_prefix(dir).unwrap_or(&path);
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        hasher.update(rel_str.as_bytes());
        hasher.update(&[0]);

        let mut file = std::fs::File::open(&path)?;
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            total_size += n as u64;
            hasher.update(&buf[..n]);
        }
    }

    Ok((total_size, hasher.finalize_hex(), file_count))
}

fn sanitize_slug(input: &str, fallback: &str) -> String {
    let slug: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(32).collect()
    }
}

fn host_label() -> String {
    let raw = std::env::var("AMOYDASH_HOSTNAME")
        .ok()
        .or_else(|| std::env::var("HOSTNAME").ok())
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .unwrap_or_else(|| "host".to_string());
    sanitize_slug(raw.trim(), "host")
}

fn format_size_human(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn append_run_log(log: &mut String, line: &str) {
    if !log.is_empty() && !log.ends_with('\n') {
        log.push('\n');
    }
    log.push_str(line);
    if !line.ends_with('\n') {
        log.push('\n');
    }
    if log.len() > MAX_RUN_LOG_BYTES {
        let mut cut = log.len() - (MAX_RUN_LOG_BYTES * 3 / 4);
        while cut < log.len() && !log.is_char_boundary(cut) {
            cut += 1;
        }
        if let Some(nl) = log[cut..].find('\n') {
            log.drain(..cut + nl + 1);
        } else {
            log.drain(..cut);
        }
    }
}

fn normalize_source_ref(kind: &str, source_ref: &str) -> String {
    let trimmed = source_ref.trim();
    if kind == "docker_volume" {
        trimmed.to_string()
    } else if trimmed == "/" {
        "/".to_string()
    } else {
        trimmed.trim_end_matches(['/', '\\']).to_string()
    }
}

fn is_excluded_auto_volume(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("tg_bot_api")
        || lower.contains("tg-bot-api")
        || lower.contains("telegram_bot_api")
        || lower.contains("telegram-bot-api")
}

fn is_excluded_tg_cache_name(name: &std::ffi::OsStr) -> bool {
    let lower = name.to_string_lossy().to_ascii_lowercase();
    lower == "tg-bot-api-data" || lower == "tg_bot_api_data"
}

fn is_readable_dir_recursive(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry_res in entries {
        let Ok(entry) = entry_res else {
            return false;
        };
        if is_excluded_tg_cache_name(&entry.file_name()) {
            continue;
        }
        let child = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&child) else {
            return false;
        };
        let ft = meta.file_type();
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            if !is_readable_dir_recursive(&child) {
                return false;
            }
        } else if ft.is_file() {
            if std::fs::File::open(&child).is_err() {
                return false;
            }
        }
    }
    true
}

fn is_readable_path(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    let ft = meta.file_type();
    if ft.is_symlink() {
        return false;
    }
    if ft.is_dir() {
        is_readable_dir_recursive(path)
    } else if ft.is_file() {
        std::fs::File::open(path).is_ok()
    } else {
        false
    }
}

fn classify_extra_detect_path(path: &Path) -> (&'static str, String) {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("host-path");
    let lower = file_name.to_ascii_lowercase();
    if lower == "amoydash.db" {
        ("amoydash_core", "amoydash-db".to_string())
    } else if lower == "amoydash" || lower == "amoydash_core" {
        ("amoydash_core", "amoydash-config".to_string())
    } else {
        ("host_path", sanitize_slug(file_name, "host-path"))
    }
}

fn same_file_path(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

fn is_sqlite_candidate_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| matches!(ext.to_ascii_lowercase().as_str(), "db" | "sqlite" | "sqlite3"))
        .unwrap_or(false)
}

fn has_sqlite_magic(path: &Path) -> std::io::Result<bool> {
    let mut file = std::fs::File::open(path)?;
    let mut header = [0u8; 16];
    let mut read_len = 0usize;
    while read_len < 16 {
        let n = file.read(&mut header[read_len..])?;
        if n == 0 {
            break;
        }
        read_len += n;
    }
    Ok(read_len == 16 && &header == b"SQLite format 3\0")
}

fn is_sqlite_sidecar_of_existing_db(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    let base_len = if lower.ends_with("-wal") || lower.ends_with("-shm") {
        name.len() - 4
    } else {
        return false;
    };
    let base_name = &name[..base_len];
    let base_path = path.with_file_name(base_name);
    is_sqlite_candidate_path(&base_path)
        && base_path.is_file()
        && has_sqlite_magic(&base_path).unwrap_or(false)
}

fn vacuum_sqlite_with_flags(
    src: &Path,
    dst: &Path,
    flags: rusqlite::OpenFlags,
) -> Result<(), rusqlite::Error> {
    let conn = rusqlite::Connection::open_with_flags(src, flags)?;
    conn.busy_timeout(StdDuration::from_millis(5000))?;
    let dst_str = dst.to_string_lossy().to_string();
    conn.execute("VACUUM INTO ?1", rusqlite::params![dst_str])?;
    Ok(())
}

fn backup_sqlite_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    if !has_sqlite_magic(src)? {
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(src, dst)?;
        return Ok(());
    }

    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if dst.exists() {
        std::fs::remove_file(dst)?;
    }

    let ro_flags =
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if let Err(ro_err) = vacuum_sqlite_with_flags(src, dst, ro_flags) {
        if dst.exists() {
            let _ = std::fs::remove_file(dst);
        }
        let rw_flags =
            rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        if let Err(rw_err) = vacuum_sqlite_with_flags(src, dst, rw_flags) {
            if dst.exists() {
                let _ = std::fs::remove_file(dst);
            }
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                format!("sqlite backup failed for {}: {ro_err}; fallback: {rw_err}", src.display()),
            ));
        }
    }

    Ok(())
}

fn copy_file_respecting_sqlite(
    src: &Path,
    dst: &Path,
    active_db: Option<&Database>,
) -> std::io::Result<()> {
    if let Some(db) = active_db {
        if db
            .db_path()
            .as_deref()
            .is_some_and(|p| same_file_path(p, src))
        {
            return db
                .backup_to(dst)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, app_error_message(e)));
        }
    }
    if is_sqlite_candidate_path(src) {
        return backup_sqlite_file(src, dst);
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::copy(src, dst)?;
    Ok(())
}

pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx: usize = 0;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub fn should_exclude_entry(
    rel_path: &str,
    name: &str,
    is_dir: bool,
    patterns: &[String],
) -> bool {
    let norm_rel = rel_path.trim_start_matches('/');
    for raw in patterns {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let dir_only = trimmed.ends_with('/');
        if dir_only && !is_dir {
            continue;
        }
        let pat = trimmed.trim_start_matches('/').trim_end_matches('/');
        if pat.is_empty() {
            continue;
        }
        if pat.contains('/') {
            if wildcard_match(pat, norm_rel) {
                return true;
            }
        } else if wildcard_match(pat, name) || wildcard_match(pat, norm_rel) {
            return true;
        }
    }
    false
}

fn load_local_ignore_patterns(dir: &Path) -> Vec<String> {
    let ignore_path = dir.join(".amoydashignore");
    let Ok(content) = std::fs::read_to_string(&ignore_path) else {
        return Vec::new();
    };
    content
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && line.len() <= 128)
        .map(|s| s.to_string())
        .collect()
}

fn copy_dir_recursive(
    src: &Path,
    dst: &Path,
    rel_prefix: &str,
    skip_tg_cache: bool,
    active_db: Option<&Database>,
    exclude_patterns: &[String],
) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    let local_ignores = load_local_ignore_patterns(src);
    let merged_owned: Vec<String>;
    let active_patterns: &[String] = if local_ignores.is_empty() {
        exclude_patterns
    } else {
        merged_owned = exclude_patterns
            .iter()
            .cloned()
            .chain(local_ignores)
            .collect();
        &merged_owned
    };

    for entry_res in std::fs::read_dir(src)? {
        let entry = entry_res?;
        let file_name = entry.file_name();
        if skip_tg_cache && is_excluded_tg_cache_name(&file_name) {
            continue;
        }
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let name_str = file_name.to_string_lossy();
        let rel_path = if rel_prefix.is_empty() {
            name_str.to_string()
        } else {
            format!("{rel_prefix}/{name_str}")
        };
        if should_exclude_entry(&rel_path, &name_str, ft.is_dir(), active_patterns) {
            continue;
        }
        let src_child = entry.path();
        let dst_child = dst.join(&file_name);
        if ft.is_dir() {
            copy_dir_recursive(
                &src_child,
                &dst_child,
                &rel_path,
                skip_tg_cache,
                active_db,
                active_patterns,
            )?;
        } else if ft.is_file() {
            if is_sqlite_sidecar_of_existing_db(&src_child) {
                continue;
            }
            copy_file_respecting_sqlite(&src_child, &dst_child, active_db)?;
        }
    }
    Ok(())
}

fn prune_excluded_in_dir(dir: &Path, rel_prefix: &str, exclude_patterns: &[String]) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let local_ignores = load_local_ignore_patterns(dir);
    let merged_owned: Vec<String>;
    let active_patterns: &[String] = if local_ignores.is_empty() {
        exclude_patterns
    } else {
        merged_owned = exclude_patterns
            .iter()
            .cloned()
            .chain(local_ignores)
            .collect();
        &merged_owned
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        let name_str = entry.file_name().to_string_lossy().to_string();
        let rel_path = if rel_prefix.is_empty() {
            name_str.clone()
        } else {
            format!("{rel_prefix}/{name_str}")
        };
        if should_exclude_entry(&rel_path, &name_str, ft.is_dir(), active_patterns) {
            if ft.is_dir() {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                let _ = std::fs::remove_file(&path);
            }
        } else if ft.is_dir() {
            prune_excluded_in_dir(&path, &rel_path, active_patterns);
        }
    }
}

fn copy_path_into_staging(
    src: &Path,
    dst_dir: &Path,
    skip_tg_cache: bool,
    active_db: Option<&Database>,
    exclude_patterns: &[String],
) -> std::io::Result<()> {
    let meta = std::fs::metadata(src)?;
    if meta.is_dir() {
        copy_dir_recursive(src, dst_dir, "", skip_tg_cache, active_db, exclude_patterns)?;
    } else if meta.is_file() {
        std::fs::create_dir_all(dst_dir)?;
        let file_name = src.file_name().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, "missing file name")
        })?;
        copy_file_respecting_sqlite(src, &dst_dir.join(file_name), active_db)?;
    } else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "unsupported source file type",
        ));
    }
    Ok(())
}

fn escape_telegram_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
}

fn format_caption_code_list(items: &[String], max_items: usize) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut parts: Vec<String> = items
        .iter()
        .take(max_items)
        .map(|item| {
            let truncated: String = item.chars().take(60).collect();
            format!("<code>{}</code>", escape_telegram_html(&truncated))
        })
        .collect();
    if items.len() > max_items {
        parts.push(format!("+{} more", items.len() - max_items));
    }
    parts.join(", ")
}

fn build_backup_caption(
    ok_count: usize,
    total_count: usize,
    archive_size_bytes: u64,
    succeeded_names: &[String],
    failed_names: &[String],
) -> String {
    let size_str = format_size_human(archive_size_bytes);
    let title = if failed_names.is_empty() {
        "<b>AmoyDash Backup</b>"
    } else {
        "<b>[PARTIAL] AmoyDash Backup</b>"
    };
    let mut lines = vec![
        title.to_string(),
        format!("Status: <code>{ok_count}/{total_count} OK</code> (<code>{size_str}</code>)"),
    ];
    if !succeeded_names.is_empty() {
        lines.push(format!("Targets: {}", format_caption_code_list(succeeded_names, 10)));
    }
    if !failed_names.is_empty() {
        lines.push(format!("Failed: {}", format_caption_code_list(failed_names, 6)));
    }
    let joined = lines.join("\n");
    if joined.chars().count() <= 1000 {
        return joined;
    }
    let mut compact = vec![
        title.to_string(),
        format!("Status: <code>{ok_count}/{total_count} OK</code> (<code>{size_str}</code>)"),
    ];
    if !succeeded_names.is_empty() {
        compact.push(format!("Targets: {}", format_caption_code_list(succeeded_names, 3)));
    }
    if !failed_names.is_empty() {
        compact.push(format!("Failed: {}", format_caption_code_list(failed_names, 2)));
    }
    compact.join("\n")
}

fn prune_local_archives(
    backup_dir: &Path,
    keep_local_count: usize,
    current_archive_name: &str,
) -> Vec<String> {
    let mut warnings = Vec::new();
    let entries = match std::fs::read_dir(backup_dir) {
        Ok(rd) => rd,
        Err(e) => {
            warnings.push(format!("local archive prune read_dir failed: {e}"));
            return warnings;
        }
    };

    let mut archives: Vec<(bool, u64, String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("amoydash-backup-") || !name.ends_with(".tar.gz") {
            continue;
        }
        let mtime = entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let is_current = name == current_archive_name;
        archives.push((is_current, mtime, name, path));
    }

    archives.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.0.cmp(&a.0))
            .then_with(|| b.2.cmp(&a.2))
    });

    for (_, _, name, path) in archives.into_iter().skip(keep_local_count) {
        if let Err(e) = std::fs::remove_file(&path) {
            warnings.push(format!("failed to prune local archive {name}: {e}"));
        }
    }

    warnings
}

#[derive(Clone)]
pub struct BackupManager {
    runner: Arc<dyn BackupRunner>,
    backup_dir: PathBuf,
    stacks_dir: PathBuf,
    extra_detect_paths: Vec<PathBuf>,
    running: Arc<AtomicBool>,
}

impl BackupManager {
    pub fn new(
        runner: Arc<dyn BackupRunner>,
        backup_dir: PathBuf,
        stacks_dir: PathBuf,
        extra_detect_paths: Vec<PathBuf>,
    ) -> Self {
        Self {
            runner,
            backup_dir,
            stacks_dir,
            extra_detect_paths,
            running: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn from_env(runner: SystemBackupRunner) -> Self {
        let backup_dir = std::env::var("AMOYDASH_BACKUP_DIR")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                #[cfg(unix)]
                {
                    PathBuf::from("/var/backups/amoydash")
                }
                #[cfg(not(unix))]
                {
                    Database::default_db_path()
                        .parent()
                        .map(|p| p.join("backups"))
                        .unwrap_or_else(|| PathBuf::from("backups"))
                }
            });

        let stacks_dir = std::env::var("AMOYDASH_STACKS_DIR")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/opt/amoydash/stacks"));

        let mut extra_detect_paths = Vec::new();
        let default_db = Database::default_db_path();
        extra_detect_paths.push(default_db);

        #[cfg(unix)]
        {
            for p in [
                "/var/lib/amoydash/amoydash.db",
                "/etc/amoydash",
                "/etc/nginx",
                "/etc/caddy",
            ] {
                let candidate = PathBuf::from(p);
                if !extra_detect_paths.contains(&candidate) {
                    extra_detect_paths.push(candidate);
                }
            }
        }

        if let Ok(raw) = std::env::var("AMOYDASH_BACKUP_DETECT_PATHS") {
            for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                let candidate = PathBuf::from(part);
                if !extra_detect_paths.contains(&candidate) {
                    extra_detect_paths.push(candidate);
                }
            }
        }

        Self::new(Arc::new(runner), backup_dir, stacks_dir, extra_detect_paths)
    }

    pub fn backup_dir(&self) -> &Path {
        &self.backup_dir
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn try_acquire_run(&self) -> Result<RunLockGuard, AppError> {
        if self
            .running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err(AppError::conflict("a backup run is already in progress"));
        }
        Ok(RunLockGuard {
            flag: Arc::clone(&self.running),
        })
    }

    pub fn reconcile_stale_runs(&self, db: &Database) {
        let Ok(_guard) = self.try_acquire_run() else {
            return;
        };

        match db.fail_stale_running_backup_runs(
            Utc::now().timestamp(),
            "Interrupted by server restart or crash",
        ) {
            Ok(count) if count > 0 => {
                tracing::warn!("reconciled {count} stale running backup run(s) to failed");
            }
            Ok(_) => {}
            Err(err) => {
                tracing::warn!("failed to reconcile stale backup runs: {:?}", err);
            }
        }

        if let Ok(entries) = std::fs::read_dir(&self.backup_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                if !name.to_string_lossy().starts_with(".staging-") {
                    continue;
                }
                let path = entry.path();
                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    continue;
                };
                if meta.file_type().is_dir() {
                    if let Err(e) = std::fs::remove_dir_all(&path) {
                        tracing::warn!(
                            "failed to remove stale staging directory {}: {}",
                            path.display(),
                            e
                        );
                    } else {
                        tracing::info!("removed stale staging directory {}", path.display());
                    }
                }
            }
        }
    }

    pub async fn test_telegram(&self, db: &Database) -> Result<(), AppError> {
        let cfg = load_telegram_config(db)?;
        self.test_telegram_with_config(&cfg).await
    }

    pub async fn test_telegram_with_config(
        &self,
        cfg: &TelegramBackupConfig,
    ) -> Result<(), AppError> {
        let (token, chat_id) = validate_bot_credentials(&cfg.bot_token, &cfg.chat_id)?;
        let api_base = validate_telegram_api_url(&cfg.api_base_url)?;
        let text = format!(
            "AmoyDash backup connection test on {} ({})",
            host_label(),
            Utc::now().format("%Y-%m-%d %H:%M:%S UTC")
        );
        self.runner
            .send_telegram_message(&api_base, &token, &chat_id, &text)
            .await
    }

    pub async fn send_telegram_alert(
        &self,
        db: &Database,
        chat_id_override: Option<&str>,
        text: &str,
    ) -> Result<(), AppError> {
        let cfg = load_telegram_config(db)?;
        let target_chat = chat_id_override
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .unwrap_or(&cfg.chat_id);
        let (token, chat_id) = validate_bot_credentials(&cfg.bot_token, target_chat)?;
        let api_base = validate_telegram_api_url(&cfg.api_base_url)?;
        self.runner
            .send_telegram_message(&api_base, &token, &chat_id, text)
            .await
    }

    pub async fn detect_targets(&self, db: &Database) -> Result<Vec<BackupTargetRecord>, AppError> {
        let existing = db.list_backup_targets()?;
        let mut seen_non_cli: HashSet<(String, String)> = HashSet::new();
        let mut seen_cli: HashSet<(String, String, Option<String>)> = HashSet::new();

        for target in &existing {
            let norm = normalize_source_ref(&target.kind, &target.source_ref);
            if target.kind == "cli_hook" {
                let cmd = target.pre_command.as_deref().map(|s| s.trim().to_string());
                seen_cli.insert((target.kind.clone(), norm, cmd));
            } else {
                seen_non_cli.insert((target.kind.clone(), norm));
            }
        }

        for path in &self.extra_detect_paths {
            if !is_readable_path(path) {
                continue;
            }
            let raw_str = path.to_string_lossy().to_string();
            let (kind, name) = classify_extra_detect_path(path);
            if validate_target_input(kind, &raw_str, None).is_err() {
                continue;
            }
            let norm = normalize_source_ref(kind, &raw_str);
            if seen_non_cli.insert((kind.to_string(), norm)) {
                db.insert_backup_target(&NewBackupTarget {
                    name,
                    kind: kind.to_string(),
                    source_ref: raw_str,
                    pre_command: None,
                    output_pattern: None,
                    enabled: true,
                    auto_detected: true,
                })?;
            }
        }

        if self.stacks_dir.is_dir() {
            if let Ok(read_dir) = std::fs::read_dir(&self.stacks_dir) {
                let mut stack_paths: Vec<(String, PathBuf)> = read_dir
                    .flatten()
                    .filter_map(|entry| {
                        let path = entry.path();
                        if !path.is_dir() {
                            return None;
                        }
                        let name = entry.file_name().to_string_lossy().to_string();
                        if name.starts_with('.') {
                            return None;
                        }
                        Some((name, path))
                    })
                    .collect();
                stack_paths.sort_by(|a, b| a.0.cmp(&b.0));

                for (name, path) in stack_paths {
                    let raw_str = path.to_string_lossy().to_string();
                    if validate_target_input("docker_stack", &raw_str, None).is_err() {
                        continue;
                    }
                    let norm = normalize_source_ref("docker_stack", &raw_str);
                    if seen_non_cli.insert(("docker_stack".to_string(), norm)) {
                        db.insert_backup_target(&NewBackupTarget {
                            name,
                            kind: "docker_stack".to_string(),
                            source_ref: raw_str,
                            pre_command: None,
                            output_pattern: None,
                            enabled: true,
                            auto_detected: true,
                        })?;
                    }
                }
            }
        }

        match self.runner.list_docker_volumes().await {
            Ok(mut volumes) => {
                volumes.sort();
                for vol in volumes {
                    if is_excluded_auto_volume(&vol) {
                        continue;
                    }
                    if validate_target_input("docker_volume", &vol, None).is_err() {
                        continue;
                    }
                    let norm = normalize_source_ref("docker_volume", &vol);
                    if seen_non_cli.insert(("docker_volume".to_string(), norm)) {
                        db.insert_backup_target(&NewBackupTarget {
                            name: vol.clone(),
                            kind: "docker_volume".to_string(),
                            source_ref: vol,
                            pre_command: None,
                            output_pattern: None,
                            enabled: true,
                            auto_detected: true,
                        })?;
                    }
                }
            }
            Err(err) => {
                tracing::warn!("skipping docker volume auto-detect: {:?}", err);
            }
        }

        let policy = load_backup_policy(db)?;
        if let Some(hint) = self
            .runner
            .detect_hermes_user_dir(&policy.operator_user)
            .await
        {
            if validate_target_input("cli_hook", &hint.source_ref, Some(&hint.pre_command)).is_ok()
            {
                let norm = normalize_source_ref("cli_hook", &hint.source_ref);
                let cmd = Some(hint.pre_command.trim().to_string());
                if seen_cli.insert(("cli_hook".to_string(), norm, cmd.clone())) {
                    db.insert_backup_target(&NewBackupTarget {
                        name: hint.name,
                        kind: "cli_hook".to_string(),
                        source_ref: hint.source_ref,
                        pre_command: cmd,
                        output_pattern: hint.output_pattern,
                        enabled: true,
                        auto_detected: true,
                    })?;
                }
            }
        }

        db.list_backup_targets()
    }

    fn create_backup_run_record(
        db: &Database,
        trigger: &str,
    ) -> Result<BackupRunRecord, AppError> {
        let started_at = Utc::now().timestamp();
        let run_id = db.insert_backup_run(trigger, "[]", started_at)?;
        if trigger == "scheduled" {
            db.set_setting(SETTINGS_LAST_SCHEDULED_KEY, &started_at.to_string())?;
        }
        db.get_backup_run(run_id)?
            .ok_or_else(|| AppError::internal("inserted backup run missing"))
    }

    pub async fn start_backup_run(
        &self,
        db: &Database,
        trigger: &str,
    ) -> Result<BackupRunRecord, AppError> {
        let guard = self.try_acquire_run()?;
        let initial = Self::create_backup_run_record(db, trigger)?;

        let manager = self.clone();
        let db_clone = db.clone();
        let run_clone = initial.clone();
        tokio::spawn(async move {
            let _guard = guard;
            let _ = manager.execute_run(&db_clone, run_clone).await;
        });

        Ok(initial)
    }

    pub async fn run_backup_blocking(
        &self,
        db: &Database,
        trigger: &str,
    ) -> Result<BackupRunRecord, AppError> {
        let _guard = self.try_acquire_run()?;
        let initial = Self::create_backup_run_record(db, trigger)?;
        Ok(self.execute_run(db, initial).await)
    }

    pub fn scheduler_due(&self, db: &Database, now_ts: i64) -> Result<bool, AppError> {
        if self.is_running() {
            return Ok(false);
        }
        let policy = load_backup_policy(db)?;
        if !policy.enabled {
            return Ok(false);
        }
        let Some(now_utc) = DateTime::from_timestamp(now_ts, 0) else {
            return Ok(false);
        };
        let now_local = now_utc.with_timezone(&Local);

        let last_scheduled_at = db
            .get_setting(SETTINGS_LAST_SCHEDULED_KEY)?
            .and_then(|v| v.trim().parse::<i64>().ok());

        match policy.frequency.as_str() {
            "daily" => {
                let scheduled_minute =
                    u32::from(policy.run_hour) * 60 + u32::from(policy.run_minute);
                let current_minute = now_local.hour() * 60 + now_local.minute();
                if current_minute < scheduled_minute {
                    return Ok(false);
                }
                if let Some(last_ts) = last_scheduled_at {
                    if let Some(last_utc) = DateTime::from_timestamp(last_ts, 0) {
                        let last_local = last_utc.with_timezone(&Local);
                        if last_local.date_naive() >= now_local.date_naive() {
                            return Ok(false);
                        }
                    }
                }
                Ok(true)
            }
            "interval_hours" => {
                let interval_secs = i64::from(policy.interval_hours.max(1)) * 3600;
                match last_scheduled_at {
                    None => Ok(true),
                    Some(last_ts) => Ok(now_ts - last_ts >= interval_secs),
                }
            }
            _ => Ok(false),
        }
    }

    async fn collect_single_target(
        &self,
        db: &Database,
        target: &BackupTargetRecord,
        policy: &BackupPolicy,
        target_stage_dir: &Path,
        log: &mut String,
    ) -> Result<(u64, String), String> {
        std::fs::create_dir_all(target_stage_dir)
            .map_err(|e| format!("create target staging dir: {e}"))?;

        match target.kind.as_str() {
            "amoydash_core" | "host_path" | "docker_stack" => {
                validate_target_input(&target.kind, &target.source_ref, None)
                    .map_err(app_error_message)?;
                let src = PathBuf::from(target.source_ref.trim());
                let stage_dir = target_stage_dir.to_path_buf();
                let db_owned = db.clone();
                let skip_tg_cache = target.kind == "docker_stack";
                let mut excludes = policy.exclude_patterns.clone();
                if let Some(target_ex) = load_target_excludes_map(db).remove(&target.id) {
                    excludes.extend(target_ex);
                }
                let excludes_for_prune = excludes.clone();
                let direct_err = tokio::task::spawn_blocking(move || {
                    copy_path_into_staging(
                        &src,
                        &stage_dir,
                        skip_tg_cache,
                        Some(&db_owned),
                        &excludes,
                    )
                })
                .await
                .map_err(|e| format!("copy task failed for {}: {e}", target.source_ref))?
                .err();

                if let Some(err) = direct_err {
                    if target.kind != "docker_stack"
                        && err.kind() == std::io::ErrorKind::PermissionDenied
                        && validate_operator_user(&policy.operator_user).is_ok()
                    {
                        let _ = std::fs::remove_dir_all(target_stage_dir);
                        std::fs::create_dir_all(target_stage_dir)
                            .map_err(|e| format!("recreate staging dir: {e}"))?;
                        append_run_log(
                            log,
                            &format!(
                                "Direct read permission denied for {}; using amoydash-cli-hook read-only copy as {}",
                                target.source_ref, policy.operator_user
                            ),
                        );
                        let hook_out = self
                            .runner
                            .run_cli_hook(
                                &policy.operator_user,
                                "-",
                                target.source_ref.trim(),
                                None,
                                target_stage_dir,
                            )
                            .await
                            .map_err(app_error_message)?;
                        if !hook_out.stdout_tail.is_empty() {
                            append_run_log(log, &hook_out.stdout_tail);
                        }
                        if !hook_out.stderr_tail.is_empty() {
                            append_run_log(log, &hook_out.stderr_tail);
                        }
                        if !excludes_for_prune.is_empty() {
                            let prune_dir = target_stage_dir.to_path_buf();
                            let prune_pats = excludes_for_prune;
                            let _ = tokio::task::spawn_blocking(move || {
                                prune_excluded_in_dir(&prune_dir, "", &prune_pats);
                            })
                            .await;
                        }
                    } else {
                        return Err(format!("copy {} failed: {err}", target.source_ref));
                    }
                }
            }
            "docker_volume" => {
                validate_target_input(&target.kind, &target.source_ref, None)
                    .map_err(app_error_message)?;
                let vol_name = target.source_ref.trim();
                let vol_archive = target_stage_dir.join(format!("{vol_name}.tar.gz"));
                self.runner
                    .backup_docker_volume(vol_name, &vol_archive)
                    .await
                    .map_err(app_error_message)?;
            }
            "cli_hook" => {
                validate_target_input(
                    &target.kind,
                    &target.source_ref,
                    target.pre_command.as_deref(),
                )
                .map_err(app_error_message)?;
                let op_user = validate_operator_user(&policy.operator_user)
                    .map_err(app_error_message)?;
                let command = target.pre_command.as_deref().unwrap_or("").trim();
                let hook_out = self
                    .runner
                    .run_cli_hook(
                        &op_user,
                        command,
                        target.source_ref.trim(),
                        target.output_pattern.as_deref(),
                        target_stage_dir,
                    )
                    .await
                    .map_err(app_error_message)?;
                append_run_log(
                    log,
                    &format!(
                        "CLI hook '{}' exited with code {}",
                        target.name, hook_out.exit_code
                    ),
                );
                if !hook_out.stdout_tail.is_empty() {
                    append_run_log(log, &hook_out.stdout_tail);
                }
                if !hook_out.stderr_tail.is_empty() {
                    append_run_log(log, &hook_out.stderr_tail);
                }
            }
            other => return Err(format!("unsupported target kind: {other}")),
        }

        let stage_dir = target_stage_dir.to_path_buf();
        let (size_bytes, sha256, file_count) =
            tokio::task::spawn_blocking(move || compute_dir_size_and_sha256(&stage_dir))
                .await
                .map_err(|e| format!("checksum task failed for {}: {e}", target.name))?
                .map_err(|e| format!("checksum staged payload for {}: {e}", target.name))?;

        if target.kind == "cli_hook" && file_count == 0 {
            return Err("cli_hook produced no backup files in staging".to_string());
        }

        Ok((size_bytes, sha256))
    }

    async fn execute_run(&self, db: &Database, mut run: BackupRunRecord) -> BackupRunRecord {
        let mut log = String::new();
        append_run_log(
            &mut log,
            &format!("Backup run #{} started (trigger: {})", run.id, run.trigger),
        );
        persist_run_progress(db, &mut run, None, &log);

        let policy = match load_backup_policy(db) {
            Ok(p) => p,
            Err(e) => {
                return self.fail_run(db, run, log, app_error_message(e));
            }
        };
        let tg_cfg = match load_telegram_config(db) {
            Ok(c) => c,
            Err(e) => {
                return self.fail_run(db, run, log, app_error_message(e));
            }
        };
        let all_targets = match db.list_backup_targets() {
            Ok(t) => t,
            Err(e) => {
                return self.fail_run(db, run, log, app_error_message(e));
            }
        };

        let enabled_targets: Vec<BackupTargetRecord> =
            all_targets.into_iter().filter(|t| t.enabled).collect();
        if enabled_targets.is_empty() {
            return self.fail_run(db, run, log, "no enabled backup targets configured".to_string());
        }

        if let Err(e) = std::fs::create_dir_all(&self.backup_dir) {
            return self.fail_run(
                db,
                run,
                log,
                format!("failed to create backup directory: {e}"),
            );
        }

        let staging_rel_name = format!(".staging-{}", run.id);
        let staging_dir = self.backup_dir.join(&staging_rel_name);
        let _ = std::fs::remove_dir_all(&staging_dir);
        if let Err(e) = std::fs::create_dir_all(&staging_dir) {
            return self.fail_run(
                db,
                run,
                log,
                format!("failed to create staging directory: {e}"),
            );
        }
        let _staging_guard = StagingCleanupGuard {
            path: staging_dir.clone(),
        };

        let mut outcomes: Vec<TargetRunOutcome> = Vec::with_capacity(enabled_targets.len());
        let mut manifest_targets: Vec<ManifestTargetEntry> =
            Vec::with_capacity(enabled_targets.len());
        let mut ok_count = 0usize;
        let mut succeeded_names: Vec<String> = Vec::new();
        let mut failed_names: Vec<String> = Vec::new();
        let mut failure_details: Vec<String> = Vec::new();

        for target in &enabled_targets {
            let folder_name = format!(
                "{}-{}",
                target.id,
                sanitize_slug(&target.name, "target")
            );
            let target_stage_dir = staging_dir.join("targets").join(&folder_name);
            append_run_log(
                &mut log,
                &format!("Collecting target '{}' ({})", target.name, target.kind),
            );
            persist_run_progress(db, &mut run, Some(&outcomes), &log);

            match self
                .collect_single_target(db, target, &policy, &target_stage_dir, &mut log)
                .await
            {
                Ok((size_bytes, sha256)) => {
                    ok_count += 1;
                    succeeded_names.push(target.name.clone());
                    append_run_log(
                        &mut log,
                        &format!(
                            "Target '{}' collected ({}, sha256:{})",
                            target.name,
                            format_size_human(size_bytes),
                            &sha256[..12]
                        ),
                    );
                    outcomes.push(TargetRunOutcome {
                        target_id: target.id,
                        name: target.name.clone(),
                        kind: target.kind.clone(),
                        status: "ok".to_string(),
                        size_bytes,
                        error: None,
                    });
                    manifest_targets.push(ManifestTargetEntry {
                        target_id: target.id,
                        name: target.name.clone(),
                        kind: target.kind.clone(),
                        source_ref: target.source_ref.clone(),
                        status: "ok".to_string(),
                        size_bytes,
                        sha256: Some(sha256),
                        error: None,
                    });
                }
                Err(err_msg) => {
                    let _ = std::fs::remove_dir_all(&target_stage_dir);
                    append_run_log(
                        &mut log,
                        &format!("Target '{}' FAILED: {err_msg}", target.name),
                    );
                    failed_names.push(target.name.clone());
                    failure_details.push(format!("{}: {err_msg}", target.name));
                    outcomes.push(TargetRunOutcome {
                        target_id: target.id,
                        name: target.name.clone(),
                        kind: target.kind.clone(),
                        status: "failed".to_string(),
                        size_bytes: 0,
                        error: Some(err_msg.clone()),
                    });
                    manifest_targets.push(ManifestTargetEntry {
                        target_id: target.id,
                        name: target.name.clone(),
                        kind: target.kind.clone(),
                        source_ref: target.source_ref.clone(),
                        status: "failed".to_string(),
                        size_bytes: 0,
                        sha256: None,
                        error: Some(err_msg),
                    });
                }
            }
            persist_run_progress(db, &mut run, Some(&outcomes), &log);
        }

        if ok_count == 0 {
            return self.fail_run(
                db,
                run,
                log,
                format!(
                    "all {} backup target(s) failed: {}",
                    enabled_targets.len(),
                    failure_details.join("; ")
                ),
            );
        }

        let had_partial_failure = !failed_names.is_empty();
        let host = host_label();
        let manifest_status = if had_partial_failure {
            "warning"
        } else {
            "success"
        };
        let manifest = BackupManifest {
            run_id: run.id,
            trigger: run.trigger.clone(),
            started_at: run.started_at,
            hostname: host.clone(),
            status: manifest_status.to_string(),
            targets: manifest_targets,
        };

        let manifest_bytes = match serde_json::to_vec_pretty(&manifest) {
            Ok(bytes) => bytes,
            Err(e) => {
                return self.fail_run(db, run, log, format!("serialize manifest.json: {e}"));
            }
        };
        if let Err(e) = std::fs::write(staging_dir.join("manifest.json"), manifest_bytes) {
            return self.fail_run(db, run, log, format!("write manifest.json: {e}"));
        }

        let local_dt = DateTime::from_timestamp(run.started_at, 0)
            .unwrap_or_else(Utc::now)
            .with_timezone(&Local);
        let ts_label = local_dt.format("%Y%m%d-%H%M%S");
        let base_archive_name = format!("amoydash-backup-{host}-{ts_label}.tar.gz");
        let archive_name = if self.backup_dir.join(&base_archive_name).exists() {
            format!("amoydash-backup-{host}-{ts_label}-r{}.tar.gz", run.id)
        } else {
            base_archive_name
        };
        let archive_path = self.backup_dir.join(&archive_name);

        append_run_log(&mut log, &format!("Creating archive {archive_name}"));
        persist_run_progress(db, &mut run, None, &log);
        let mut tar_cmd = Command::new("tar");
        tar_cmd
            .current_dir(&self.backup_dir)
            .args(["-czf", &archive_name, "-C", &staging_rel_name, "."])
            .kill_on_drop(true);

        let tar_output = match tokio::time::timeout(
            StdDuration::from_secs(TAR_ARCHIVE_TIMEOUT_SECS),
            tar_cmd.output(),
        )
        .await
        {
            Ok(Ok(out)) => out,
            Ok(Err(e)) => {
                remove_archive_file(
                    &archive_path,
                    &archive_name,
                    &mut log,
                    "Removed partial archive",
                );
                return self.fail_run(db, run, log, format!("execute tar failed: {e}"));
            }
            Err(_) => {
                remove_archive_file(
                    &archive_path,
                    &archive_name,
                    &mut log,
                    "Removed partial archive",
                );
                return self.fail_run(
                    db,
                    run,
                    log,
                    format!("tar archive creation timed out after {TAR_ARCHIVE_TIMEOUT_SECS}s"),
                );
            }
        };

        if !tar_output.status.success() {
            let stderr_tail = tail_utf8(&tar_output.stderr, MAX_LOG_TAIL_BYTES);
            let stdout_tail = tail_utf8(&tar_output.stdout, MAX_LOG_TAIL_BYTES);
            remove_archive_file(
                &archive_path,
                &archive_name,
                &mut log,
                "Removed partial archive",
            );
            return self.fail_run(
                db,
                run,
                log,
                format!(
                    "tar archive creation failed: {}",
                    combine_tails(&stderr_tail, &stdout_tail)
                ),
            );
        }

        run.archive_name = Some(archive_name.clone());
        let archive_size_bytes = match std::fs::metadata(&archive_path) {
            Ok(m) => m.len(),
            Err(e) => {
                return self.fail_run(db, run, log, format!("read archive size failed: {e}"));
            }
        };

        run.archive_size_bytes = Some(archive_size_bytes.min(i64::MAX as u64) as i64);
        append_run_log(
            &mut log,
            &format!(
                "Archive ready: {archive_name} ({})",
                format_size_human(archive_size_bytes)
            ),
        );

        let api_base = match validate_telegram_api_url(&tg_cfg.api_base_url) {
            Ok(url) => url,
            Err(e) => return self.fail_run(db, run, log, app_error_message(e)),
        };

        if let Err(e) = verify_archive_size_for_endpoint(archive_size_bytes, &api_base) {
            return self.fail_run(db, run, log, app_error_message(e));
        }

        let (bot_token, chat_id) = match validate_bot_credentials(&tg_cfg.bot_token, &tg_cfg.chat_id) {
            Ok(pair) => pair,
            Err(e) => return self.fail_run(db, run, log, app_error_message(e)),
        };

        let caption = build_backup_caption(
            ok_count,
            enabled_targets.len(),
            archive_size_bytes,
            &succeeded_names,
            &failed_names,
        );

        append_run_log(&mut log, "Uploading archive to Telegram");
        persist_run_progress(db, &mut run, None, &log);
        let message_id = match self
            .runner
            .send_telegram_document(&api_base, &bot_token, &chat_id, &archive_path, &caption)
            .await
        {
            Ok(id) => id,
            Err(e) => return self.fail_run(db, run, log, app_error_message(e)),
        };

        run.telegram_message_id = Some(message_id);
        run.telegram_chat_id = Some(chat_id.clone());
        run.finished_at = Some(Utc::now().timestamp());
        append_run_log(
            &mut log,
            &format!("Telegram upload verified (message_id: {message_id})"),
        );

        if had_partial_failure {
            run.status = "warning".to_string();
            run.is_weekly_anchor = false;
            run.warning_text = Some(format!(
                "partial backup: {} target(s) failed ({}); Telegram and local pruning skipped",
                failed_names.len(),
                failed_names.join(", ")
            ));
            append_run_log(
                &mut log,
                "Partial failure detected: skipping Telegram and local pruning",
            );
            run.log_text = log;
            let _ = db.update_backup_run(&run);
            return run;
        }

        let (week_start, week_end) = iso_week_bounds(run.started_at);
        let has_anchor = db
            .has_weekly_anchor_in_range(week_start, week_end)
            .unwrap_or(false);
        let is_anchor_day = is_weekly_anchor_day(run.started_at, &policy.weekly_anchor_day);
        run.is_weekly_anchor = should_mark_weekly_anchor(has_anchor, is_anchor_day);
        run.status = "success".to_string();
        run.log_text = log.clone();
        if let Err(e) = db.update_backup_run(&run) {
            tracing::error!("failed to save completed backup run #{}: {:?}", run.id, e);
        }

        let mut warnings: Vec<String> = Vec::new();
        if policy.prune_telegram_enabled {
            if let Ok(unpruned) = db.list_unpruned_telegram_runs() {
                let prune_pairs: Vec<(i64, i64)> = compute_telegram_prune_targets(
                    &unpruned,
                    policy.keep_daily_min,
                    policy.keep_weekly_count,
                )
                .into_iter()
                .filter(|(id, _)| *id != run.id)
                .collect();

                let mut pruned_ids = Vec::new();
                for (prune_run_id, prune_msg_id) in prune_pairs {
                    match self
                        .runner
                        .delete_telegram_message(&api_base, &bot_token, &chat_id, prune_msg_id)
                        .await
                    {
                        Ok(()) => {
                            pruned_ids.push(prune_run_id);
                            append_run_log(
                                &mut log,
                                &format!(
                                    "Pruned Telegram message {prune_msg_id} (run #{prune_run_id})"
                                ),
                            );
                        }
                        Err(err) => {
                            let msg = app_error_message(err);
                            let notice = format!(
                                "Telegram deleteMessage rejected for message {prune_msg_id} (run #{prune_run_id}): {msg}"
                            );
                            append_run_log(&mut log, &notice);
                            warnings.push(notice);
                        }
                    }
                }

                if !pruned_ids.is_empty() {
                    if let Err(e) = db.mark_backup_runs_pruned(&pruned_ids, Utc::now().timestamp()) {
                        warnings.push(format!("failed to mark pruned runs: {}", app_error_message(e)));
                    }
                }
            }
        } else {
            append_run_log(
                &mut log,
                "Telegram auto-delete is disabled; keeping all prior Telegram backups.",
            );
        }

        let local_warnings =
            prune_local_archives(&self.backup_dir, policy.keep_local_count, &archive_name);
        for w in local_warnings {
            append_run_log(&mut log, &w);
            warnings.push(w);
        }

        if !warnings.is_empty() {
            run.warning_text = Some(warnings.join(" | "));
        }
        run.log_text = log;
        let _ = db.update_backup_run(&run);
        run
    }

    fn fail_run(
        &self,
        db: &Database,
        mut run: BackupRunRecord,
        mut log: String,
        error_message: String,
    ) -> BackupRunRecord {
        if let Some(ref archive_name) = run.archive_name {
            let archive_path = self.backup_dir.join(archive_name);
            remove_archive_file(
                &archive_path,
                archive_name,
                &mut log,
                "Removed archive from failed run",
            );
        }
        append_run_log(&mut log, &format!("Run FAILED: {error_message}"));
        run.status = "failed".to_string();
        run.finished_at = Some(Utc::now().timestamp());
        run.error_text = Some(error_message);
        run.log_text = log;
        if let Err(e) = db.update_backup_run(&run) {
            tracing::warn!("failed to save failed backup run #{}: {:?}", run.id, e);
        }
        run
    }
}

fn persist_run_progress(
    db: &Database,
    run: &mut BackupRunRecord,
    outcomes: Option<&[TargetRunOutcome]>,
    log: &str,
) {
    if let Some(items) = outcomes {
        run.targets_json = serde_json::to_string(items).unwrap_or_else(|_| "[]".to_string());
    }
    run.log_text = log.to_string();
    if let Err(e) = db.update_backup_run(run) {
        tracing::warn!("failed to persist backup run #{} progress: {:?}", run.id, e);
    }
}

fn remove_archive_file(archive_path: &Path, archive_label: &str, log: &mut String, prefix: &str) {
    match std::fs::remove_file(archive_path) {
        Ok(()) => append_run_log(log, &format!("{prefix}: {archive_label}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => append_run_log(
            log,
            &format!("Failed to remove archive {archive_label}: {e}"),
        ),
    }
}

fn app_error_message(err: AppError) -> String {
    match err {
        AppError::BadRequest(m)
        | AppError::Unauthorized(m)
        | AppError::Forbidden(m)
        | AppError::NotFound(m)
        | AppError::Conflict(m)
        | AppError::TooManyRequests(m)
        | AppError::ServiceUnavailable(m)
        | AppError::Internal(m) => m,
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpsertBackupTargetRequest {
    pub name: String,
    pub kind: String,
    pub source_ref: String,
    pub pre_command: Option<String>,
    pub output_pattern: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub auto_detected: Option<bool>,
    #[serde(default)]
    pub exclude_patterns: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupTargetView {
    #[serde(flatten)]
    pub target: BackupTargetRecord,
    pub exclude_patterns: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BackupBrowseQuery {
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BackupBrowseEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

pub fn load_target_excludes_map(db: &Database) -> std::collections::HashMap<i64, Vec<String>> {
    let Ok(Some(raw)) = db.get_setting(SETTINGS_TARGET_EXCLUDES_KEY) else {
        return std::collections::HashMap::new();
    };
    let parsed: std::collections::HashMap<String, Vec<String>> =
        serde_json::from_str(&raw).unwrap_or_default();
    parsed
        .into_iter()
        .filter_map(|(k, v)| k.parse::<i64>().ok().map(|id| (id, v)))
        .collect()
}

fn clean_exclude_list(patterns: &[String]) -> Result<Vec<String>, AppError> {
    let mut out = Vec::new();
    for raw in patterns {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.len() > 128 || has_control_or_newline(trimmed) || trimmed.contains("..") {
            return Err(AppError::bad_request(format!(
                "invalid exclude pattern: {trimmed}"
            )));
        }
        if !out.iter().any(|existing| existing == trimmed) {
            out.push(trimmed.to_string());
        }
    }
    if out.len() > 200 {
        return Err(AppError::bad_request("cannot exceed 200 exclude patterns"));
    }
    Ok(out)
}

fn save_target_excludes_for_id(
    db: &Database,
    target_id: i64,
    patterns: &[String],
) -> Result<Vec<String>, AppError> {
    let cleaned = clean_exclude_list(patterns)?;
    let mut map = load_target_excludes_map(db);
    if cleaned.is_empty() {
        map.remove(&target_id);
    } else {
        map.insert(target_id, cleaned.clone());
    }
    let string_map: std::collections::HashMap<String, Vec<String>> = map
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    let encoded = serde_json::to_string(&string_map)
        .map_err(|e| AppError::internal(format!("serialize target excludes: {e}")))?;
    db.set_setting(SETTINGS_TARGET_EXCLUDES_KEY, &encoded)?;
    Ok(cleaned)
}

fn delete_target_excludes_for_id(db: &Database, target_id: i64) {
    let mut map = load_target_excludes_map(db);
    if map.remove(&target_id).is_some() {
        let string_map: std::collections::HashMap<String, Vec<String>> = map
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect();
        if let Ok(encoded) = serde_json::to_string(&string_map) {
            let _ = db.set_setting(SETTINGS_TARGET_EXCLUDES_KEY, &encoded);
        }
    }
}

fn to_target_views(db: &Database, targets: Vec<BackupTargetRecord>) -> Vec<BackupTargetView> {
    let mut map = load_target_excludes_map(db);
    targets
        .into_iter()
        .map(|target| {
            let exclude_patterns = map.remove(&target.id).unwrap_or_default();
            BackupTargetView {
                target,
                exclude_patterns,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Deserialize)]
pub struct BackupRunsQuery {
    pub limit: Option<usize>,
}

pub fn validate_output_pattern(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(value) = raw else {
        return Ok(None);
    };
    if has_control_or_newline(value) {
        return Err(AppError::bad_request(
            "output_pattern cannot contain newlines or control characters",
        ));
    }
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > 256 {
        return Err(AppError::bad_request(
            "output_pattern cannot exceed 256 characters",
        ));
    }
    if trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
        return Err(AppError::bad_request(
            "output_pattern cannot contain '..' or path separators",
        ));
    }
    if trimmed.starts_with('-') {
        return Err(AppError::bad_request(
            "output_pattern cannot start with '-'",
        ));
    }
    Ok(Some(trimmed.to_string()))
}

fn normalize_and_validate_target_request(
    req: UpsertBackupTargetRequest,
    default_auto_detected: bool,
) -> Result<NewBackupTarget, AppError> {
    if has_control_or_newline(&req.name) {
        return Err(AppError::bad_request(
            "backup target name cannot contain newlines or control characters",
        ));
    }
    let name = req.name.trim().to_string();
    if name.is_empty() || name.len() > 128 {
        return Err(AppError::bad_request(
            "backup target name must be between 1 and 128 characters",
        ));
    }

    let kind = req.kind.trim().to_string();
    if has_control_or_newline(&req.source_ref) {
        return Err(AppError::bad_request(
            "source_ref cannot contain newlines or control characters",
        ));
    }
    let source_ref = req.source_ref.trim().to_string();

    let pre_command = match req.pre_command {
        Some(raw) => {
            if has_control_or_newline(&raw) {
                return Err(AppError::bad_request(
                    "pre_command cannot contain newlines or control characters",
                ));
            }
            let trimmed = raw.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            }
        }
        None => None,
    };

    let output_pattern = validate_output_pattern(req.output_pattern.as_deref())?;
    validate_target_input(&kind, &source_ref, pre_command.as_deref())?;

    Ok(NewBackupTarget {
        name,
        kind,
        source_ref,
        pre_command,
        output_pattern,
        enabled: req.enabled,
        auto_detected: req.auto_detected.unwrap_or(default_auto_detected),
    })
}

pub async fn get_backup_config_handler(
    State(state): State<AppState>,
) -> Result<Json<BackupConfigResponse>, AppError> {
    let tg = load_telegram_config(&state.db)?;
    let policy = load_backup_policy(&state.db)?;
    let limit = endpoint_upload_limit_bytes(&tg.api_base_url);
    Ok(Json(BackupConfigResponse {
        telegram: tg.to_view(),
        policy,
        endpoint_upload_limit_bytes: limit,
    }))
}

pub async fn update_backup_config_handler(
    State(state): State<AppState>,
    Json(payload): Json<UpdateBackupConfigRequest>,
) -> Result<Json<BackupConfigResponse>, AppError> {
    let existing_tg = load_telegram_config(&state.db)?;
    let existing_policy = load_backup_policy(&state.db)?;

    let next_tg = match payload.telegram {
        Some(update) => Some(merge_telegram_config(&existing_tg, update)?),
        None => None,
    };
    let next_policy = match payload.policy {
        Some(policy_input) => Some(validate_backup_policy(policy_input)?),
        None => None,
    };

    if let Some(ref tg) = next_tg {
        save_telegram_config(&state.db, tg)?;
    }
    if let Some(ref policy) = next_policy {
        save_backup_policy(&state.db, policy)?;
    }

    let final_tg = next_tg.unwrap_or(existing_tg);
    let final_policy = next_policy.unwrap_or(existing_policy);
    let limit = endpoint_upload_limit_bytes(&final_tg.api_base_url);

    Ok(Json(BackupConfigResponse {
        telegram: final_tg.to_view(),
        policy: final_policy,
        endpoint_upload_limit_bytes: limit,
    }))
}

pub async fn test_telegram_handler(
    State(state): State<AppState>,
    body: Bytes,
) -> Result<Json<serde_json::Value>, AppError> {
    if body.iter().all(|b| b.is_ascii_whitespace()) {
        state.backup.test_telegram(&state.db).await?;
    } else {
        let update: UpdateTelegramBackupConfig = serde_json::from_slice(&body)
            .map_err(|e| AppError::bad_request(format!("invalid telegram test payload: {e}")))?;
        let existing = load_telegram_config(&state.db)?;
        let merged = merge_telegram_config(&existing, update)?;
        state.backup.test_telegram_with_config(&merged).await?;
    }
    Ok(Json(serde_json::json!({
        "ok": true,
        "message": "Test message sent"
    })))
}

pub async fn detect_backup_targets_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<BackupTargetView>>, AppError> {
    let targets = state.backup.detect_targets(&state.db).await?;
    Ok(Json(to_target_views(&state.db, targets)))
}

pub async fn list_backup_targets_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<BackupTargetView>>, AppError> {
    let targets = state.db.list_backup_targets()?;
    Ok(Json(to_target_views(&state.db, targets)))
}

pub async fn create_backup_target_handler(
    State(state): State<AppState>,
    Json(payload): Json<UpsertBackupTargetRequest>,
) -> Result<Json<BackupTargetView>, AppError> {
    let excludes_in = payload.exclude_patterns.clone().unwrap_or_default();
    let input = normalize_and_validate_target_request(payload, false)?;
    let created = state.db.insert_backup_target(&input)?;
    let exclude_patterns = save_target_excludes_for_id(&state.db, created.id, &excludes_in)?;
    Ok(Json(BackupTargetView {
        target: created,
        exclude_patterns,
    }))
}

pub async fn update_backup_target_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
    Json(payload): Json<UpsertBackupTargetRequest>,
) -> Result<Json<BackupTargetView>, AppError> {
    let existing = state
        .db
        .get_backup_target(id)?
        .ok_or_else(|| AppError::not_found("backup target not found"))?;
    let excludes_opt = payload.exclude_patterns.clone();
    let input = normalize_and_validate_target_request(payload, existing.auto_detected)?;
    let updated = state
        .db
        .update_backup_target(id, &input)?
        .ok_or_else(|| AppError::not_found("backup target not found"))?;
    let exclude_patterns = match excludes_opt {
        Some(list) => save_target_excludes_for_id(&state.db, id, &list)?,
        None => load_target_excludes_map(&state.db).remove(&id).unwrap_or_default(),
    };
    Ok(Json(BackupTargetView {
        target: updated,
        exclude_patterns,
    }))
}

pub async fn delete_backup_target_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<serde_json::Value>, AppError> {
    let deleted = state.db.delete_backup_target(id)?;
    if !deleted {
        return Err(AppError::not_found("backup target not found"));
    }
    delete_target_excludes_for_id(&state.db, id);
    Ok(Json(serde_json::json!({
        "status": "deleted",
        "id": id
    })))
}

pub async fn browse_backup_path_handler(
    Query(query): Query<BackupBrowseQuery>,
) -> Result<Json<Vec<BackupBrowseEntry>>, AppError> {
    validate_absolute_source_path(&query.path)?;
    let dir_path = PathBuf::from(query.path.trim());
    let entries = tokio::task::spawn_blocking(move || -> Result<Vec<BackupBrowseEntry>, AppError> {
        let meta = std::fs::metadata(&dir_path).map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => AppError::not_found("path not found on host"),
            std::io::ErrorKind::PermissionDenied => {
                AppError::forbidden("permission denied reading this path (grant ACL read access to amoydash)")
            }
            _ => AppError::bad_request(format!("cannot read path: {e}")),
        })?;
        if !meta.is_dir() {
            return Ok(Vec::new());
        }
        let rd = std::fs::read_dir(&dir_path).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied => {
                AppError::forbidden("permission denied listing directory (grant ACL read access to amoydash)")
            }
            _ => AppError::bad_request(format!("cannot list directory: {e}")),
        })?;
        let mut items = Vec::new();
        for entry in rd.flatten().take(300) {
            let name = entry.file_name().to_string_lossy().to_string();
            let is_dir = entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
            let size = if is_dir {
                0
            } else {
                entry.metadata().map(|m| m.len()).unwrap_or(0)
            };
            items.push(BackupBrowseEntry { name, is_dir, size });
        }
        items.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(items)
    })
    .await
    .map_err(|e| AppError::internal(format!("browse task failed: {e}")))??;
    Ok(Json(entries))
}

pub async fn run_backup_handler(
    State(state): State<AppState>,
) -> Result<Json<BackupRunRecord>, AppError> {
    let run = state.backup.start_backup_run(&state.db, "manual").await?;
    Ok(Json(run))
}

pub async fn list_backup_runs_handler(
    State(state): State<AppState>,
    Query(query): Query<BackupRunsQuery>,
) -> Result<Json<Vec<BackupRunRecord>>, AppError> {
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let runs = state.db.list_backup_runs(limit)?;
    Ok(Json(runs))
}

#[derive(Debug, Clone, Serialize)]
pub struct RestoreBackupResponse {
    pub run_id: i64,
    pub restored_path: String,
    pub items: Vec<String>,
}

pub async fn restore_backup_run_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<RestoreBackupResponse>, AppError> {
    let run = state
        .db
        .get_backup_run(id)?
        .ok_or_else(|| AppError::not_found("backup run not found"))?;
    let archive_name = run
        .archive_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::bad_request("this backup run has no archive recorded"))?;
    if archive_name.contains('/') || archive_name.contains('\\') || archive_name.contains("..") {
        return Err(AppError::bad_request("invalid archive filename"));
    }

    let archive_path = state.backup.backup_dir.join(archive_name);
    if !archive_path.is_file() {
        let hint = match run.telegram_message_id {
            Some(msg_id) => format!(
                "Local archive was pruned (Keep Local = 0). Download it from Telegram message #{msg_id} or set Keep Local >= 1 for 1-click restore."
            ),
            None => "Local archive file no longer exists on disk.".to_string(),
        };
        return Err(AppError::not_found(hint));
    }

    let preferred_base = state
        .backup
        .stacks_dir
        .parent()
        .map(|p| p.join("restored"))
        .unwrap_or_else(|| state.backup.backup_dir.join("restored"));
    let dest_dir = if std::fs::create_dir_all(&preferred_base).is_ok() {
        preferred_base.join(format!("run-{id}"))
    } else {
        state
            .backup
            .backup_dir
            .join("restored")
            .join(format!("run-{id}"))
    };

    if dest_dir.exists() {
        let _ = std::fs::remove_dir_all(&dest_dir);
    }
    std::fs::create_dir_all(&dest_dir)
        .map_err(|e| AppError::internal(format!("create restore dir: {e}")))?;

    let out = tokio::time::timeout(
        StdDuration::from_secs(300),
        Command::new("tar")
            .args([
                "-xzf",
                &archive_path.to_string_lossy(),
                "-C",
                &dest_dir.to_string_lossy(),
                "--no-same-owner",
            ])
            .output(),
    )
    .await
    .map_err(|_| AppError::service_unavailable("backup extraction timed out"))?
    .map_err(|e| AppError::service_unavailable(format!("failed to run tar: {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::internal(format!("restore extract failed: {err}")));
    }

    let mut items = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&dest_dir) {
        for entry in rd.flatten().take(100) {
            items.push(entry.file_name().to_string_lossy().to_string());
        }
    }
    items.sort();

    Ok(Json(RestoreBackupResponse {
        run_id: id,
        restored_path: dest_dir.to_string_lossy().to_string(),
        items,
    }))
}

pub async fn delete_backup_run_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<serde_json::Value>, AppError> {
    let run = state
        .db
        .get_backup_run(id)?
        .ok_or_else(|| AppError::not_found("backup run not found"))?;
    if run.status == "running" && state.backup.is_running() {
        return Err(AppError::conflict("cannot delete an active running backup"));
    }
    let deleted = state.db.delete_backup_run(id)?;
    if !deleted {
        return Err(AppError::not_found("backup run not found"));
    }
    if let Some(ref archive_name) = run.archive_name {
        if !archive_name.is_empty()
            && !archive_name.contains("..")
            && !archive_name.contains('/')
            && !archive_name.contains('\\')
        {
            let _ = std::fs::remove_file(state.backup.backup_dir().join(archive_name));
        }
    }
    Ok(Json(serde_json::json!({
        "status": "deleted",
        "id": id
    })))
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
        assert!(validate_telegram_api_url("https://api.telegram.org?x=1").is_err());
        assert!(validate_telegram_api_url("https://user@api.telegram.org").is_err());
        assert_eq!(
            validate_telegram_api_url("http://127.0.0.1:8081///").unwrap(),
            "http://127.0.0.1:8081"
        );

        let mut sha = Sha256::new();
        sha.update(b"abc");
        assert_eq!(
            sha.finalize_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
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

    struct TempDirGuard {
        path: PathBuf,
    }

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let unique = format!(
                "amoydash-backup-test-{}-{}-{}",
                label,
                std::process::id(),
                Utc::now().timestamp_nanos_opt().unwrap_or(0)
            );
            let path = std::env::temp_dir().join(unique);
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    struct MockBackupRunner {
        fail_cli_hook: bool,
        empty_cli_hook: bool,
        fail_delete_48h: bool,
        fail_upload: bool,
        oversize_archive: bool,
        volumes: Vec<String>,
        hermes_hint: Option<DetectedCliHint>,
        observe_db: Option<Database>,
        observed_snapshots: std::sync::Mutex<Vec<BackupRunRecord>>,
        next_msg_id: std::sync::Mutex<i64>,
        uploaded_captions: std::sync::Mutex<Vec<String>>,
        uploaded_archives: std::sync::Mutex<Vec<PathBuf>>,
        deleted_message_ids: std::sync::Mutex<Vec<i64>>,
        delete_attempts: std::sync::Mutex<Vec<i64>>,
        sent_messages: std::sync::Mutex<Vec<String>>,
    }

    impl MockBackupRunner {
        fn new() -> Self {
            Self {
                fail_cli_hook: false,
                empty_cli_hook: false,
                fail_delete_48h: false,
                fail_upload: false,
                oversize_archive: false,
                volumes: Vec::new(),
                hermes_hint: None,
                observe_db: None,
                observed_snapshots: std::sync::Mutex::new(Vec::new()),
                next_msg_id: std::sync::Mutex::new(5000),
                uploaded_captions: std::sync::Mutex::new(Vec::new()),
                uploaded_archives: std::sync::Mutex::new(Vec::new()),
                deleted_message_ids: std::sync::Mutex::new(Vec::new()),
                delete_attempts: std::sync::Mutex::new(Vec::new()),
                sent_messages: std::sync::Mutex::new(Vec::new()),
            }
        }

        fn capture_latest_run(&self) {
            if let Some(ref db) = self.observe_db {
                if let Ok(mut runs) = db.list_backup_runs(1) {
                    if let Some(run) = runs.pop() {
                        self.observed_snapshots.lock().unwrap().push(run);
                    }
                }
            }
        }
    }

    impl BackupRunner for MockBackupRunner {
        fn run_cli_hook<'a>(
            &'a self,
            _operator_user: &'a str,
            _command: &'a str,
            _source_ref: &'a str,
            _output_pattern: Option<&'a str>,
            dest_dir: &'a Path,
        ) -> BoxFuture<'a, Result<CliHookOutput, AppError>> {
            Box::pin(async move {
                self.capture_latest_run();
                if self.fail_cli_hook {
                    return Err(AppError::bad_request(
                        "cli hook failed with exit code 1: hermes backup error",
                    ));
                }
                std::fs::create_dir_all(dest_dir).unwrap();
                if !self.empty_cli_hook {
                    std::fs::write(dest_dir.join("hermes-snapshot.tar.gz"), b"hermes-data")
                        .unwrap();
                }
                Ok(CliHookOutput {
                    exit_code: 0,
                    stdout_tail: "hermes backup ok".to_string(),
                    stderr_tail: String::new(),
                })
            })
        }

        fn backup_docker_volume<'a>(
            &'a self,
            _volume_name: &'a str,
            dest_tar_gz: &'a Path,
        ) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                if let Some(parent) = dest_tar_gz.parent() {
                    std::fs::create_dir_all(parent).unwrap();
                }
                if self.oversize_archive {
                    use std::io::Write;
                    let mut file = std::fs::File::create(dest_tar_gz).unwrap();
                    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
                    let mut chunk = vec![0u8; 65_536];
                    let total_bytes = 53 * 1024 * 1024;
                    let mut written = 0;
                    while written < total_bytes {
                        for b in chunk.chunks_exact_mut(8) {
                            state ^= state << 13;
                            state ^= state >> 7;
                            state ^= state << 17;
                            b.copy_from_slice(&state.to_le_bytes());
                        }
                        let to_write = (total_bytes - written).min(chunk.len());
                        file.write_all(&chunk[..to_write]).unwrap();
                        written += to_write;
                    }
                    file.flush().unwrap();
                } else {
                    std::fs::write(dest_tar_gz, b"mock-docker-volume-archive").unwrap();
                }
                Ok(())
            })
        }

        fn list_docker_volumes(&self) -> BoxFuture<'_, Result<Vec<String>, AppError>> {
            Box::pin(async move { Ok(self.volumes.clone()) })
        }

        fn detect_hermes_user_dir(
            &self,
            _operator_user: &str,
        ) -> BoxFuture<'_, Option<DetectedCliHint>> {
            Box::pin(async move { self.hermes_hint.clone() })
        }

        fn send_telegram_message<'a>(
            &'a self,
            _api_base_url: &'a str,
            _bot_token: &'a str,
            _chat_id: &'a str,
            text: &'a str,
        ) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                self.sent_messages.lock().unwrap().push(text.to_string());
                Ok(())
            })
        }

        fn send_telegram_document<'a>(
            &'a self,
            _api_base_url: &'a str,
            _bot_token: &'a str,
            _chat_id: &'a str,
            archive_path: &'a Path,
            caption: &'a str,
        ) -> BoxFuture<'a, Result<i64, AppError>> {
            Box::pin(async move {
                self.capture_latest_run();
                if self.fail_upload {
                    return Err(AppError::service_unavailable(
                        "telegram api error: Gateway Timeout",
                    ));
                }
                self.uploaded_captions
                    .lock()
                    .unwrap()
                    .push(caption.to_string());
                self.uploaded_archives
                    .lock()
                    .unwrap()
                    .push(archive_path.to_path_buf());
                let mut guard = self.next_msg_id.lock().unwrap();
                *guard += 1;
                Ok(*guard)
            })
        }

        fn delete_telegram_message<'a>(
            &'a self,
            _api_base_url: &'a str,
            _bot_token: &'a str,
            _chat_id: &'a str,
            message_id: i64,
        ) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                self.delete_attempts.lock().unwrap().push(message_id);
                if self.fail_delete_48h {
                    return Err(AppError::service_unavailable(
                        "telegram api error: Bad Request: message can't be deleted",
                    ));
                }
                self.deleted_message_ids.lock().unwrap().push(message_id);
                Ok(())
            })
        }
    }

    fn seed_valid_telegram_and_policy(db: &Database, api_base_url: &str) {
        save_telegram_config(
            db,
            &TelegramBackupConfig {
                bot_token: "123456:TestBotToken".to_string(),
                chat_id: "-100123456789".to_string(),
                api_base_url: api_base_url.to_string(),
            },
        )
        .unwrap();
        let policy = validate_backup_policy(BackupPolicy::default()).unwrap();
        save_backup_policy(db, &policy).unwrap();
    }

    fn seed_prior_success_run(db: &Database, started_at: i64, msg_id: i64, anchor: bool) -> i64 {
        let id = db.insert_backup_run("scheduled", "[]", started_at).unwrap();
        let mut run = db.get_backup_run(id).unwrap().unwrap();
        run.status = "success".to_string();
        run.finished_at = Some(started_at + 15);
        run.archive_name = Some(format!("amoydash-backup-test-{id}.tar.gz"));
        run.archive_size_bytes = Some(2048);
        run.telegram_message_id = Some(msg_id);
        run.telegram_chat_id = Some("-100123456789".to_string());
        run.is_weekly_anchor = anchor;
        db.update_backup_run(&run).unwrap();
        id
    }

    fn read_manifest_from_archive(archive_path: &Path) -> serde_json::Value {
        let dir = archive_path.parent().unwrap();
        let file = archive_path.file_name().unwrap().to_str().unwrap();
        let list_out = std::process::Command::new("tar")
            .current_dir(dir)
            .args(["-tzf", file])
            .output()
            .unwrap();
        assert!(list_out.status.success(), "tar -tzf failed");
        let listing = String::from_utf8_lossy(&list_out.stdout);
        let manifest_entry = listing
            .lines()
            .find(|line| line.trim_end_matches('\r').ends_with("manifest.json"))
            .expect("manifest.json entry in archive")
            .trim()
            .to_string();
        let extract_out = std::process::Command::new("tar")
            .current_dir(dir)
            .args(["-xOf", file, &manifest_entry])
            .output()
            .unwrap();
        assert!(extract_out.status.success(), "tar -xOf manifest.json failed");
        serde_json::from_slice(&extract_out.stdout).expect("valid manifest.json")
    }

    #[tokio::test]
    async fn partial_target_failure_uploads_with_warning_and_skips_pruning() {
        let tmp = TempDirGuard::new("partial");
        let backup_dir = tmp.path.join("backups");
        let stacks_dir = tmp.path.join("stacks");
        let host_src = tmp.path.join("app-config");
        std::fs::create_dir_all(&host_src).unwrap();
        std::fs::write(host_src.join("config.toml"), "port = 8080\n").unwrap();

        let db = Database::open_in_memory().unwrap();
        seed_valid_telegram_and_policy(&db, "http://127.0.0.1:8081");

        let base_ts = Utc::now().timestamp() - 10 * 86_400;
        let mut prior_ids = Vec::new();
        for i in 0..5_i64 {
            prior_ids.push(seed_prior_success_run(&db, base_ts + i * 86_400, 100 + i, false));
        }

        db.insert_backup_target(&crate::db::NewBackupTarget {
            name: "app-config".to_string(),
            kind: "host_path".to_string(),
            source_ref: host_src.to_string_lossy().to_string(),
            pre_command: None,
            output_pattern: None,
            enabled: true,
            auto_detected: false,
        })
        .unwrap();
        db.insert_backup_target(&crate::db::NewBackupTarget {
            name: "hermes".to_string(),
            kind: "cli_hook".to_string(),
            source_ref: tmp.path.to_string_lossy().to_string(),
            pre_command: Some("hermes backup".to_string()),
            output_pattern: None,
            enabled: true,
            auto_detected: true,
        })
        .unwrap();

        let mut mock = MockBackupRunner::new();
        mock.fail_cli_hook = true;
        let runner = std::sync::Arc::new(mock);
        let manager = BackupManager::new(
            runner.clone(),
            backup_dir.clone(),
            stacks_dir,
            Vec::new(),
        );

        let run = manager.run_backup_blocking(&db, "manual").await.unwrap();
        assert_eq!(run.status, "warning");
        assert!(!run.is_weekly_anchor);
        assert!(run.telegram_message_id.is_some());
        assert!(run.warning_text.is_some());
        assert!(run.error_text.is_none());

        let captions = runner.uploaded_captions.lock().unwrap().clone();
        assert_eq!(captions.len(), 1);
        assert!(captions[0].contains("[PARTIAL]"));
        assert!(captions[0].contains("Targets: <code>app-config</code>"));
        assert!(captions[0].contains("Failed: <code>hermes</code>"));

        let uploaded = runner.uploaded_archives.lock().unwrap().clone();
        assert_eq!(uploaded.len(), 1);
        let manifest = read_manifest_from_archive(&uploaded[0]);
        let targets = manifest["targets"].as_array().unwrap();
        assert_eq!(targets.len(), 2);
        assert!(targets.iter().any(|t| t["status"] == "ok"));
        assert!(targets.iter().any(|t| t["status"] == "failed"));

        assert!(runner.deleted_message_ids.lock().unwrap().is_empty());
        for pid in prior_ids {
            assert!(db.get_backup_run(pid).unwrap().unwrap().pruned_at.is_none());
        }
    }

    #[tokio::test]
    async fn oversize_archive_aborts_before_telegram_upload() {
        assert!(verify_archive_size_for_endpoint(
            CLOUD_TELEGRAM_LIMIT_BYTES + 1,
            "https://api.telegram.org"
        )
        .is_err());
        assert!(verify_archive_size_for_endpoint(
            CLOUD_TELEGRAM_LIMIT_BYTES + 1,
            "http://127.0.0.1:8081"
        )
        .is_ok());

        let tmp = TempDirGuard::new("oversize");
        let backup_dir = tmp.path.join("backups");
        let stacks_dir = tmp.path.join("stacks");
        let db = Database::open_in_memory().unwrap();
        seed_valid_telegram_and_policy(&db, "https://api.telegram.org");

        db.insert_backup_target(&crate::db::NewBackupTarget {
            name: "huge_vol".to_string(),
            kind: "docker_volume".to_string(),
            source_ref: "huge_vol".to_string(),
            pre_command: None,
            output_pattern: None,
            enabled: true,
            auto_detected: false,
        })
        .unwrap();

        let mut mock = MockBackupRunner::new();
        mock.oversize_archive = true;
        let runner = std::sync::Arc::new(mock);
        let manager =
            BackupManager::new(runner.clone(), backup_dir.clone(), stacks_dir, Vec::new());

        let run = manager.run_backup_blocking(&db, "manual").await.unwrap();
        assert_eq!(run.status, "failed");
        assert!(run.archive_name.is_some());
        assert!(run.archive_size_bytes.unwrap_or(0) > CLOUD_TELEGRAM_LIMIT_BYTES as i64);
        assert!(runner.uploaded_archives.lock().unwrap().is_empty());
        let remaining: Vec<_> = std::fs::read_dir(&backup_dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tar.gz"))
            .collect();
        assert!(
            remaining.is_empty(),
            "oversize archive should be removed after failure"
        );
        let err = run.error_text.unwrap_or_default();
        assert!(
            err.to_lowercase().contains("limit") || err.contains("50"),
            "unexpected error_text: {err}"
        );
    }

    #[tokio::test]
    async fn concurrent_backup_run_returns_conflict() {
        let tmp = TempDirGuard::new("conflict");
        let db = Database::open_in_memory().unwrap();
        let runner = std::sync::Arc::new(MockBackupRunner::new());
        let manager = BackupManager::new(
            runner,
            tmp.path.join("backups"),
            tmp.path.join("stacks"),
            Vec::new(),
        );

        let guard = manager.try_acquire_run().unwrap();
        let err = manager.start_backup_run(&db, "manual").await.unwrap_err();
        assert!(matches!(err, AppError::Conflict(_)));
        drop(guard);
        assert!(!manager.is_running());
    }

    #[tokio::test]
    async fn delete_message_48h_failure_records_warning_without_failing_run() {
        let tmp = TempDirGuard::new("delete48h");
        let backup_dir = tmp.path.join("backups");
        let stacks_dir = tmp.path.join("stacks");
        let host_src = tmp.path.join("site-data");
        std::fs::create_dir_all(&host_src).unwrap();
        std::fs::write(host_src.join("index.html"), "<h1>ok</h1>").unwrap();

        let db = Database::open_in_memory().unwrap();
        seed_valid_telegram_and_policy(&db, "http://127.0.0.1:8081");

        let base_ts = Utc::now().timestamp() - 20 * 86_400;
        for i in 0..6_i64 {
            seed_prior_success_run(&db, base_ts + i * 86_400, 200 + i, false);
        }

        db.insert_backup_target(&crate::db::NewBackupTarget {
            name: "site-data".to_string(),
            kind: "host_path".to_string(),
            source_ref: host_src.to_string_lossy().to_string(),
            pre_command: None,
            output_pattern: None,
            enabled: true,
            auto_detected: false,
        })
        .unwrap();

        let mut mock = MockBackupRunner::new();
        mock.fail_delete_48h = true;
        let runner = std::sync::Arc::new(mock);
        let manager = BackupManager::new(runner.clone(), backup_dir, stacks_dir, Vec::new());

        let run = manager.run_backup_blocking(&db, "manual").await.unwrap();
        assert_eq!(run.status, "success");
        assert!(run.telegram_message_id.is_some());
        let warning = run.warning_text.expect("expected warning_text");
        assert!(warning.contains("Bad Request: message can't be deleted"));
        assert!(!runner.delete_attempts.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn auto_detect_discovers_core_stacks_volumes_hermes_without_duplicates() {
        let tmp = TempDirGuard::new("detect");
        let backup_dir = tmp.path.join("backups");
        let stacks_dir = tmp.path.join("stacks");
        let stack_vault = stacks_dir.join("vaultwarden");
        std::fs::create_dir_all(&stack_vault).unwrap();
        std::fs::write(
            stack_vault.join("docker-compose.yml"),
            "services:\n  vw:\n    image: vaultwarden/server:latest\n",
        )
        .unwrap();

        let core_db = tmp.path.join("amoydash.db");
        std::fs::write(&core_db, b"sqlite").unwrap();
        let nginx_dir = tmp.path.join("nginx");
        std::fs::create_dir_all(&nginx_dir).unwrap();
        std::fs::write(nginx_dir.join("nginx.conf"), "events {}\n").unwrap();

        let db = Database::open_in_memory().unwrap();
        seed_valid_telegram_and_policy(&db, "http://127.0.0.1:8081");

        let mut mock = MockBackupRunner::new();
        mock.volumes = vec!["nextcloud_data".to_string(), "tg_bot_api_data".to_string()];
        mock.hermes_hint = Some(DetectedCliHint {
            name: "hermes".to_string(),
            source_ref: tmp.path.to_string_lossy().to_string(),
            pre_command: "hermes backup".to_string(),
            output_pattern: None,
        });

        let manager = BackupManager::new(
            std::sync::Arc::new(mock),
            backup_dir,
            stacks_dir,
            vec![core_db, nginx_dir],
        );

        let first = manager.detect_targets(&db).await.unwrap();
        let second = manager.detect_targets(&db).await.unwrap();
        assert_eq!(first.len(), second.len());
        assert!(first.iter().any(|t| t.kind == "amoydash_core"));
        assert!(first
            .iter()
            .any(|t| t.kind == "docker_stack" && t.name == "vaultwarden"));
        assert!(first
            .iter()
            .any(|t| t.kind == "docker_volume" && t.source_ref == "nextcloud_data"));
        assert!(!first
            .iter()
            .any(|t| t.source_ref.contains("tg_bot_api_data")));
        assert!(first
            .iter()
            .any(|t| t.kind == "cli_hook" && t.pre_command.as_deref() == Some("hermes backup")));
    }

    #[test]
    fn scheduler_due_respects_policy_clock_and_running_flag() {
        let tmp = TempDirGuard::new("sched");
        let db = Database::open_in_memory().unwrap();
        let runner = std::sync::Arc::new(MockBackupRunner::new());
        let manager = BackupManager::new(
            runner,
            tmp.path.join("backups"),
            tmp.path.join("stacks"),
            Vec::new(),
        );

        assert!(!manager.scheduler_due(&db, 1_700_000_000).unwrap());

        let today = Local::now().date_naive();
        let dt_before = Local
            .from_local_datetime(&today.and_hms_opt(11, 59, 0).unwrap())
            .earliest()
            .unwrap();
        let dt_due = Local
            .from_local_datetime(&today.and_hms_opt(12, 5, 0).unwrap())
            .earliest()
            .unwrap();

        let mut policy = BackupPolicy::default();
        policy.enabled = true;
        policy.frequency = "daily".to_string();
        policy.run_hour = 12;
        policy.run_minute = 0;
        save_backup_policy(&db, &policy).unwrap();

        assert!(!manager.scheduler_due(&db, dt_before.timestamp()).unwrap());
        assert!(manager.scheduler_due(&db, dt_due.timestamp()).unwrap());

        db.set_setting(
            SETTINGS_LAST_SCHEDULED_KEY,
            &dt_due.timestamp().to_string(),
        )
        .unwrap();
        assert!(!manager.scheduler_due(&db, dt_due.timestamp() + 60).unwrap());

        policy.frequency = "interval_hours".to_string();
        policy.interval_hours = 6;
        save_backup_policy(&db, &policy).unwrap();
        assert!(!manager
            .scheduler_due(&db, dt_due.timestamp() + 5 * 3600)
            .unwrap());
        assert!(manager
            .scheduler_due(&db, dt_due.timestamp() + 6 * 3600)
            .unwrap());

        let guard = manager.try_acquire_run().unwrap();
        assert!(!manager
            .scheduler_due(&db, dt_due.timestamp() + 6 * 3600)
            .unwrap());
        drop(guard);
    }

    #[tokio::test]
    async fn sqlite_wal_backup_produces_consistent_snapshot_under_active_writes() {
        let tmp = TempDirGuard::new("sqlite-wal");
        let backup_dir = tmp.path.join("backups");
        let stacks_dir = tmp.path.join("stacks");
        let db_path = tmp.path.join("amoydash.db");
        let extra_dir = tmp.path.join("extra-data");
        std::fs::create_dir_all(&extra_dir).unwrap();
        let extra_db_path = extra_dir.join("notes.sqlite3");

        let db = Database::open(&db_path).unwrap();
        seed_valid_telegram_and_policy(&db, "http://127.0.0.1:8081");
        db.set_setting("wal_active_key", "wal_value_before_checkpoint")
            .unwrap();

        let extra_conn = rusqlite::Connection::open(&extra_db_path).unwrap();
        extra_conn
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE entries (id INTEGER PRIMARY KEY, val TEXT NOT NULL);
                 INSERT INTO entries (val) VALUES ('uncheckpointed-row');",
            )
            .unwrap();

        db.insert_backup_target(&NewBackupTarget {
            name: "amoydash-db".to_string(),
            kind: "amoydash_core".to_string(),
            source_ref: db_path.to_string_lossy().to_string(),
            pre_command: None,
            output_pattern: None,
            enabled: true,
            auto_detected: true,
        })
        .unwrap();
        db.insert_backup_target(&NewBackupTarget {
            name: "extra-data".to_string(),
            kind: "host_path".to_string(),
            source_ref: extra_dir.to_string_lossy().to_string(),
            pre_command: None,
            output_pattern: None,
            enabled: true,
            auto_detected: false,
        })
        .unwrap();

        let runner = std::sync::Arc::new(MockBackupRunner::new());
        let manager = BackupManager::new(
            runner.clone(),
            backup_dir.clone(),
            stacks_dir,
            Vec::new(),
        );

        let run = manager.run_backup_blocking(&db, "manual").await.unwrap();
        assert_eq!(run.status, "success");

        let archive_path = runner.uploaded_archives.lock().unwrap()[0].clone();
        let restore_dir = tmp.path.join("restored");
        std::fs::create_dir_all(&restore_dir).unwrap();
        let archive_rel = archive_path.file_name().unwrap().to_str().unwrap();
        let list_out = std::process::Command::new("tar")
            .current_dir(&backup_dir)
            .args(["-tzf", archive_rel])
            .output()
            .unwrap();
        assert!(list_out.status.success());
        let listing = String::from_utf8_lossy(&list_out.stdout);
        assert!(
            !listing.contains("-wal") && !listing.contains("-shm"),
            "archive should not include raw WAL/SHM sidecars: {listing}"
        );

        let extract_status = std::process::Command::new("tar")
            .current_dir(&restore_dir)
            .args([
                "-xzf",
                &format!("../backups/{archive_rel}"),
            ])
            .status()
            .unwrap();
        assert!(extract_status.success());

        let mut restored_amoydash = None;
        let mut restored_extra = None;
        let mut all_files = Vec::new();
        collect_sorted_files(&restore_dir, &mut all_files).unwrap();
        for f in all_files {
            if f.file_name().and_then(|n| n.to_str()) == Some("amoydash.db") {
                restored_amoydash = Some(f);
            } else if f.file_name().and_then(|n| n.to_str()) == Some("notes.sqlite3") {
                restored_extra = Some(f);
            }
        }

        let restored_amoydash = restored_amoydash.expect("restored amoydash.db");
        let restored_db = Database::open(&restored_amoydash).unwrap();
        assert_eq!(
            restored_db.get_setting("wal_active_key").unwrap().as_deref(),
            Some("wal_value_before_checkpoint")
        );

        let restored_extra = restored_extra.expect("restored notes.sqlite3");
        let check_conn = rusqlite::Connection::open(&restored_extra).unwrap();
        let integrity: String = check_conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
            .unwrap();
        assert_eq!(integrity, "ok");
        let val: String = check_conn
            .query_row("SELECT val FROM entries WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(val, "uncheckpointed-row");
    }

    #[tokio::test]
    async fn failed_telegram_upload_removes_archive_and_preserves_prior_local_archive() {
        let tmp = TempDirGuard::new("upload-fail");
        let backup_dir = tmp.path.join("backups");
        let stacks_dir = tmp.path.join("stacks");
        let host_src = tmp.path.join("data");
        std::fs::create_dir_all(&backup_dir).unwrap();
        std::fs::create_dir_all(&host_src).unwrap();
        std::fs::write(host_src.join("item.txt"), "hello").unwrap();

        let prior_archive = backup_dir.join("amoydash-backup-prior-20261205-020000.tar.gz");
        std::fs::write(&prior_archive, b"prior-valid-backup").unwrap();

        let db = Database::open_in_memory().unwrap();
        seed_valid_telegram_and_policy(&db, "http://127.0.0.1:8081");
        db.insert_backup_target(&NewBackupTarget {
            name: "data".to_string(),
            kind: "host_path".to_string(),
            source_ref: host_src.to_string_lossy().to_string(),
            pre_command: None,
            output_pattern: None,
            enabled: true,
            auto_detected: false,
        })
        .unwrap();

        let mut mock = MockBackupRunner::new();
        mock.fail_upload = true;
        let runner = std::sync::Arc::new(mock);
        let manager = BackupManager::new(runner, backup_dir.clone(), stacks_dir, Vec::new());

        let run = manager.run_backup_blocking(&db, "manual").await.unwrap();
        assert_eq!(run.status, "failed");
        let failed_archive_name = run.archive_name.expect("diagnostic archive_name recorded");
        assert!(run.archive_size_bytes.unwrap_or(0) > 0);
        assert!(!backup_dir.join(&failed_archive_name).exists());
        assert!(prior_archive.exists());
    }

    #[tokio::test]
    async fn system_runner_curl_stdin_config_sends_and_surfaces_telegram_errors() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        assert_eq!(
            format_curl_url_config(r#"http://127.0.0.1/a"b\c"#),
            "url = \"http://127.0.0.1/a\\\"b\\\\c\"\n"
        );

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let captured_paths = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let captured_clone = captured_paths.clone();

        let server = tokio::spawn(async move {
            for idx in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap();
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let first_line = req.lines().next().unwrap_or("").to_string();
                captured_clone.lock().unwrap().push(first_line);

                let resp = if idx == 0 {
                    let body = r#"{"ok":true,"result":{"message_id":1}}"#;
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                } else {
                    let body = r#"{"ok":false,"error_code":400,"description":"Bad Request: message can't be deleted"}"#;
                    format!(
                        "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                };
                stream.write_all(resp.as_bytes()).await.unwrap();
            }
        });

        let base_url = format!("http://{addr}");
        let secret_token = "999:SecretToken";
        let runner = SystemBackupRunner;
        runner
            .send_telegram_message(&base_url, secret_token, "-1001", "hello backup")
            .await
            .unwrap();

        let err = runner
            .delete_telegram_message(&base_url, secret_token, "-1001", 42)
            .await
            .unwrap_err();
        let msg = app_error_message(err);
        assert!(msg.contains("Bad Request: message can't be deleted"));
        assert!(!msg.contains(secret_token));

        server.await.unwrap();
        let paths = captured_paths.lock().unwrap().clone();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].starts_with("POST /bot999:SecretToken/sendMessage "));
        assert!(paths[1].starts_with("POST /bot999:SecretToken/deleteMessage "));
    }

    #[test]
    fn is_readable_path_checks_recursively_ignores_symlinks_and_skips_tg_cache() {
        let tmp = TempDirGuard::new("readable-recursive");
        assert!(!is_readable_path(&tmp.path.join("missing")));

        let root_dir = tmp.path.join("nginx");
        let nested_dir = root_dir.join("conf.d");
        std::fs::create_dir_all(&nested_dir).unwrap();
        let ok_file = nested_dir.join("site.conf");
        std::fs::write(&ok_file, "server {}\n").unwrap();
        assert!(is_readable_path(&root_dir));

        #[cfg(unix)]
        {
            use std::os::unix::fs::{symlink, PermissionsExt};

            let symlinks_dir = root_dir.join("sites-enabled");
            std::fs::create_dir_all(&symlinks_dir).unwrap();
            symlink(&ok_file, symlinks_dir.join("site.conf")).unwrap();
            symlink(root_dir.join("does-not-exist"), symlinks_dir.join("broken")).unwrap();
            assert!(is_readable_path(&root_dir));

            let tg_cache = root_dir.join("tg-bot-api-data");
            std::fs::create_dir_all(&tg_cache).unwrap();
            let tg_secret = tg_cache.join("secret.bin");
            std::fs::write(&tg_secret, b"cache").unwrap();
            std::fs::set_permissions(&tg_secret, std::fs::Permissions::from_mode(0o000)).unwrap();
            assert!(is_readable_path(&root_dir));
            let _ = std::fs::set_permissions(&tg_secret, std::fs::Permissions::from_mode(0o644));

            let ssl_dir = root_dir.join("ssl");
            std::fs::create_dir_all(&ssl_dir).unwrap();
            let privkey = ssl_dir.join("privkey.pem");
            std::fs::write(&privkey, b"secret-key").unwrap();
            std::fs::set_permissions(&privkey, std::fs::Permissions::from_mode(0o000)).unwrap();
            if std::fs::File::open(&privkey).is_err() {
                assert!(!is_readable_path(&root_dir));
            }
            let _ = std::fs::set_permissions(&privkey, std::fs::Permissions::from_mode(0o644));
        }

        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;

            let tg_cache = root_dir.join("tg-bot-api-data");
            std::fs::create_dir_all(&tg_cache).unwrap();
            let tg_locked = tg_cache.join("locked.bin");
            let _tg_guard = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .share_mode(0)
                .open(&tg_locked)
                .unwrap();
            assert!(is_readable_path(&root_dir));
            drop(_tg_guard);

            let ssl_dir = root_dir.join("ssl");
            std::fs::create_dir_all(&ssl_dir).unwrap();
            let locked_key = ssl_dir.join("privkey.pem");
            let lock_guard = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .share_mode(0)
                .open(&locked_key)
                .unwrap();
            assert!(!is_readable_path(&root_dir));
            drop(lock_guard);
            assert!(is_readable_path(&root_dir));
        }
    }

    #[test]
    fn reconcile_stale_runs_fails_orphaned_rows_and_cleans_staging_dirs() {
        let tmp = TempDirGuard::new("reconcile-stale");
        let backup_dir = tmp.path.join("backups");
        std::fs::create_dir_all(&backup_dir).unwrap();

        let staging_1 = backup_dir.join(".staging-101");
        let staging_2 = backup_dir.join(".staging-102");
        std::fs::create_dir_all(staging_1.join("targets")).unwrap();
        std::fs::create_dir_all(staging_2.join("targets")).unwrap();
        let keep_archive = backup_dir.join("amoydash-backup-keep.tar.gz");
        std::fs::write(&keep_archive, b"archive").unwrap();

        let db = Database::open_in_memory().unwrap();
        let stale_id = db
            .insert_backup_run("manual", "[]", 1_700_000_100)
            .unwrap();
        let ok_id = seed_prior_success_run(&db, 1_700_000_000, 77, false);

        let manager = BackupManager::new(
            std::sync::Arc::new(MockBackupRunner::new()),
            backup_dir.clone(),
            tmp.path.join("stacks"),
            Vec::new(),
        );

        let active_guard = manager.try_acquire_run().unwrap();
        manager.reconcile_stale_runs(&db);
        assert_eq!(db.get_backup_run(stale_id).unwrap().unwrap().status, "running");
        assert!(staging_1.exists());
        drop(active_guard);

        manager.reconcile_stale_runs(&db);
        let reconciled = db.get_backup_run(stale_id).unwrap().unwrap();
        assert_eq!(reconciled.status, "failed");
        assert!(reconciled.finished_at.is_some());
        assert_eq!(
            reconciled.error_text.as_deref(),
            Some("Interrupted by server restart or crash")
        );
        assert_eq!(db.get_backup_run(ok_id).unwrap().unwrap().status, "success");
        assert!(!staging_1.exists());
        assert!(!staging_2.exists());
        assert!(keep_archive.is_file());
    }

    #[tokio::test]
    async fn empty_cli_hook_staging_output_marks_target_failed_and_skips_pruning() {
        let tmp = TempDirGuard::new("empty-cli-hook");
        let backup_dir = tmp.path.join("backups");
        let stacks_dir = tmp.path.join("stacks");
        let host_src = tmp.path.join("app-config");
        std::fs::create_dir_all(&host_src).unwrap();
        std::fs::write(host_src.join("config.toml"), "port = 8080\n").unwrap();

        let db = Database::open_in_memory().unwrap();
        seed_valid_telegram_and_policy(&db, "http://127.0.0.1:8081");

        let base_ts = Utc::now().timestamp() - 10 * 86_400;
        let prior_id = seed_prior_success_run(&db, base_ts, 301, false);
        for i in 1..5_i64 {
            seed_prior_success_run(&db, base_ts + i * 86_400, 301 + i, false);
        }

        let host_target = db
            .insert_backup_target(&NewBackupTarget {
                name: "app-config".to_string(),
                kind: "host_path".to_string(),
                source_ref: host_src.to_string_lossy().to_string(),
                pre_command: None,
                output_pattern: None,
                enabled: true,
                auto_detected: false,
            })
            .unwrap();
        db.insert_backup_target(&NewBackupTarget {
            name: "hermes".to_string(),
            kind: "cli_hook".to_string(),
            source_ref: tmp.path.to_string_lossy().to_string(),
            pre_command: Some("hermes backup".to_string()),
            output_pattern: None,
            enabled: true,
            auto_detected: true,
        })
        .unwrap();

        let mut mock = MockBackupRunner::new();
        mock.empty_cli_hook = true;
        let runner = std::sync::Arc::new(mock);
        let manager = BackupManager::new(runner.clone(), backup_dir, stacks_dir, Vec::new());

        let partial_run = manager.run_backup_blocking(&db, "manual").await.unwrap();
        assert_eq!(partial_run.status, "warning");
        let outcomes: Vec<TargetRunOutcome> =
            serde_json::from_str(&partial_run.targets_json).unwrap();
        let cli_outcome = outcomes.iter().find(|o| o.kind == "cli_hook").unwrap();
        assert_eq!(cli_outcome.status, "failed");
        assert!(cli_outcome
            .error
            .as_deref()
            .unwrap_or("")
            .contains("cli_hook produced no backup files in staging"));
        assert!(runner.deleted_message_ids.lock().unwrap().is_empty());
        assert!(db.get_backup_run(prior_id).unwrap().unwrap().pruned_at.is_none());

        db.delete_backup_target(host_target.id).unwrap();
        let failed_only = manager.run_backup_blocking(&db, "manual").await.unwrap();
        assert_eq!(failed_only.status, "failed");
        assert!(failed_only
            .error_text
            .as_deref()
            .unwrap_or("")
            .contains("cli_hook produced no backup files in staging"));
    }

    #[tokio::test]
    async fn execute_run_persists_incremental_progress_to_db_mid_run() {
        let tmp = TempDirGuard::new("live-progress");
        let backup_dir = tmp.path.join("backups");
        let stacks_dir = tmp.path.join("stacks");
        let host_src = tmp.path.join("app-config");
        std::fs::create_dir_all(&host_src).unwrap();
        std::fs::write(host_src.join("config.toml"), "port = 8080\n").unwrap();

        let db = Database::open_in_memory().unwrap();
        seed_valid_telegram_and_policy(&db, "http://127.0.0.1:8081");
        db.insert_backup_target(&NewBackupTarget {
            name: "app-config".to_string(),
            kind: "host_path".to_string(),
            source_ref: host_src.to_string_lossy().to_string(),
            pre_command: None,
            output_pattern: None,
            enabled: true,
            auto_detected: false,
        })
        .unwrap();
        db.insert_backup_target(&NewBackupTarget {
            name: "hermes".to_string(),
            kind: "cli_hook".to_string(),
            source_ref: tmp.path.to_string_lossy().to_string(),
            pre_command: Some("hermes backup".to_string()),
            output_pattern: None,
            enabled: true,
            auto_detected: true,
        })
        .unwrap();

        let mut mock = MockBackupRunner::new();
        mock.observe_db = Some(db.clone());
        let runner = std::sync::Arc::new(mock);
        let manager = BackupManager::new(runner.clone(), backup_dir, stacks_dir, Vec::new());

        let run = manager.run_backup_blocking(&db, "manual").await.unwrap();
        assert_eq!(run.status, "success");

        let snapshots = runner.observed_snapshots.lock().unwrap().clone();
        assert_eq!(snapshots.len(), 2);

        let during_cli = &snapshots[0];
        assert_eq!(during_cli.status, "running");
        assert!(during_cli.log_text.contains("Backup run #"));
        assert!(during_cli.log_text.contains("Collecting target 'hermes'"));
        let mid_outcomes: Vec<TargetRunOutcome> =
            serde_json::from_str(&during_cli.targets_json).unwrap();
        assert_eq!(mid_outcomes.len(), 1);
        assert_eq!(mid_outcomes[0].name, "app-config");
        assert_eq!(mid_outcomes[0].status, "ok");

        let during_upload = &snapshots[1];
        assert_eq!(during_upload.status, "running");
        assert!(during_upload.archive_name.is_some());
        assert!(during_upload.log_text.contains("Creating archive "));
        assert!(during_upload.log_text.contains("Uploading archive to Telegram"));
        let upload_outcomes: Vec<TargetRunOutcome> =
            serde_json::from_str(&during_upload.targets_json).unwrap();
        assert_eq!(upload_outcomes.len(), 2);
    }

    #[test]
    fn remove_archive_file_cleans_partial_archive_and_ignores_missing() {
        let tmp = TempDirGuard::new("partial-archive");
        let archive_name = "amoydash-backup-partial.tar.gz";
        let archive_path = tmp.path.join(archive_name);
        std::fs::write(&archive_path, b"partial-tar-bytes").unwrap();
        assert!(archive_path.exists());

        let mut log = String::new();
        remove_archive_file(&archive_path, archive_name, &mut log, "Removed partial archive");
        assert!(!archive_path.exists());
        assert!(log.contains("Removed partial archive: amoydash-backup-partial.tar.gz"));

        let prev_len = log.len();
        remove_archive_file(
            &tmp.path.join("missing.tar.gz"),
            "missing.tar.gz",
            &mut log,
            "Removed partial archive",
        );
        assert_eq!(log.len(), prev_len);
    }

    #[test]
    fn build_backup_caption_lists_succeeded_and_failed_targets() {
        let ok_caption = build_backup_caption(
            1,
            1,
            90 * 1024 * 1024,
            &["hermes".to_string()],
            &[],
        );
        assert_eq!(
            ok_caption,
            "<b>AmoyDash Backup</b>\nStatus: <code>1/1 OK</code> (<code>90.0 MB</code>)\nTargets: <code>hermes</code>"
        );

        let partial = build_backup_caption(
            2,
            3,
            12 * 1024 * 1024,
            &["hermes".to_string(), "amoydash<db>".to_string()],
            &["nginx&conf".to_string()],
        );
        assert_eq!(
            partial,
            "<b>[PARTIAL] AmoyDash Backup</b>\nStatus: <code>2/3 OK</code> (<code>12.0 MB</code>)\nTargets: <code>hermes</code>, <code>amoydash&lt;db&gt;</code>\nFailed: <code>nginx&amp;conf</code>"
        );
    }

    #[test]
    fn backup_exclude_patterns_and_amoydashignore_skip_matching_entries() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-ignore-test-{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let src = root.join("src");
        let dst = root.join("dst");
        std::fs::create_dir_all(src.join("node_modules/pkg")).unwrap();
        std::fs::create_dir_all(src.join("app/secret_cache")).unwrap();
        std::fs::create_dir_all(src.join("app/keep")).unwrap();

        std::fs::write(src.join("index.js"), "console.log('ok');").unwrap();
        std::fs::write(src.join("debug.log"), "noise").unwrap();
        std::fs::write(src.join("node_modules/pkg/index.js"), "heavy").unwrap();
        std::fs::write(src.join(".amoydashignore"), "# local ignore\nsecret_cache/\n*.bak\n").unwrap();
        std::fs::write(src.join("app/secret_cache/a.bin"), "skip").unwrap();
        std::fs::write(src.join("app/keep/data.txt"), "keep").unwrap();
        std::fs::write(src.join("app/keep/old.bak"), "skip").unwrap();

        let globals = vec!["node_modules".to_string(), "*.log".to_string()];
        copy_path_into_staging(&src, &dst, false, None, &globals).unwrap();

        assert!(dst.join("index.js").is_file());
        assert!(dst.join("app/keep/data.txt").is_file());
        assert!(!dst.join("debug.log").exists());
        assert!(!dst.join("node_modules").exists());
        assert!(!dst.join("app/secret_cache").exists());
        assert!(!dst.join("app/keep/old.bak").exists());

        let _ = std::fs::remove_dir_all(&root);
    }
}
