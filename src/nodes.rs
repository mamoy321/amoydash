use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use axum::{
    body::{to_bytes, Body},
    extract::{Path as AxumPath, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::auth::generate_session_token;
use crate::db::{Database, ManagedNodeRecord, NewManagedNode};
use crate::error::AppError;
use crate::state::AppState;

pub const SETTINGS_SELF_NODE_TOKEN_KEY: &str = "node_self_api_token";
pub const NODE_TOKEN_HEADER: &str = "x-amoydash-node-token";
pub const TARGET_NODE_HEADER: &str = "x-amoydash-node";
const MAX_PROXY_BODY_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NodeHealthSnapshot {
    pub online: bool,
    pub latency_ms: Option<u64>,
    pub version: Option<String>,
    pub hostname: Option<String>,
    pub cpu_percent: Option<f64>,
    pub ram_percent: Option<f64>,
    pub disk_percent: Option<f64>,
    pub containers_running: Option<usize>,
    pub containers_total: Option<usize>,
    pub last_checked_at: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ManagedNodeView {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub token_configured: bool,
    pub token_preview: Option<String>,
    pub cf_access_configured: bool,
    pub cf_access_client_id: Option<String>,
    pub enabled: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub health: Option<NodeHealthSnapshot>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateManagedNodeRequest {
    pub name: String,
    pub url: String,
    pub token: String,
    pub cf_access_client_id: Option<String>,
    pub cf_access_client_secret: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateManagedNodeRequest {
    pub name: Option<String>,
    pub url: Option<String>,
    pub token: Option<String>,
    pub cf_access_client_id: Option<String>,
    pub cf_access_client_secret: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelfNodeTokenResponse {
    pub enabled: bool,
    pub from_env: bool,
    pub token: Option<String>,
    pub token_preview: Option<String>,
    pub join_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct TailscalePeerInfo {
    pub hostname: String,
    pub ip: String,
    pub dns_name: String,
    pub online: bool,
    pub os: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TailscalePeersResponse {
    pub available: bool,
    pub self_ip: Option<String>,
    pub self_hostname: Option<String>,
    pub peers: Vec<TailscalePeerInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuickJoinNodeRequest {
    pub join_code: String,
    pub name: Option<String>,
}

#[derive(Clone, Default)]
pub struct NodeManager {
    health_cache: Arc<Mutex<HashMap<i64, NodeHealthSnapshot>>>,
}

struct TempFileCleanup {
    path: PathBuf,
}

impl Drop for TempFileCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn mask_secret(secret: &str) -> Option<String> {
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.len() <= 8 {
        return Some("********".to_string());
    }
    let head: String = trimmed.chars().take(4).collect();
    let tail: String = trimmed
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Some(format!("{head}...{tail}"))
}

pub fn load_self_node_token(db: &Database) -> Result<(Option<String>, bool), AppError> {
    if let Ok(env_token) = std::env::var("AMOYDASH_NODE_TOKEN") {
        let trimmed = env_token.trim().to_string();
        if !trimmed.is_empty() {
            return Ok((Some(trimmed), true));
        }
    }
    let stored = db
        .get_setting(SETTINGS_SELF_NODE_TOKEN_KEY)?
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());
    Ok((stored, false))
}

pub fn verify_self_node_token(db: &Database, provided: &str) -> bool {
    let provided = provided.trim();
    if provided.len() < 16 {
        return false;
    }
    let Ok((Some(expected), _)) = load_self_node_token(db) else {
        return false;
    };
    constant_time_eq(provided.as_bytes(), expected.as_bytes())
}

pub fn is_proxyable_path(path: &str) -> bool {
    const ALLOWED_PREFIXES: &[&str] = &[
        "/api/stats",
        "/api/processes",
        "/api/containers",
        "/api/docker",
        "/api/systemd",
        "/api/apps",
        "/api/stacks",
        "/api/files",
        "/api/mounts",
        "/api/backup",
        "/api/alerts",
    ];
    ALLOWED_PREFIXES
        .iter()
        .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}/")))
}

pub fn validate_node_name(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(AppError::bad_request(
            "node name must be 1 to 64 characters",
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::bad_request("invalid node name characters"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_node_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err(AppError::bad_request("invalid node url"));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad_request("node url contains invalid characters"));
    }
    let rest = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .ok_or_else(|| AppError::bad_request("node url must start with https:// or http://"))?;
    if rest.is_empty() || rest.starts_with('/') {
        return Err(AppError::bad_request("node url must include a valid host"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_node_token_input(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.len() < 16 || trimmed.len() > 256 {
        return Err(AppError::bad_request(
            "node API token must be 16 to 256 characters",
        ));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad_request("node API token contains invalid characters"));
    }
    Ok(trimmed.to_string())
}

fn validate_optional_header_secret(raw: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(val) = raw else {
        return Ok(None);
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.len() > 256 || trimmed.chars().any(|c| c.is_control() || c == '\r' || c == '\n') {
        return Err(AppError::bad_request("invalid Cloudflare Access header value"));
    }
    Ok(Some(trimmed.to_string()))
}

fn escape_curl_config_value(val: &str) -> String {
    val.replace('\\', "\\\\").replace('"', "\\\"")
}

fn build_curl_header_lines(node: &ManagedNodeRecord, extra_headers: &[(&str, &str)]) -> String {
    let mut cfg = String::new();
    cfg.push_str(&format!(
        "header = \"X-AmoyDash-Node-Token: {}\"\n",
        escape_curl_config_value(&node.token)
    ));
    if let (Some(ref id), Some(ref secret)) = (&node.cf_access_client_id, &node.cf_access_client_secret)
    {
        if !id.is_empty() && !secret.is_empty() {
            cfg.push_str(&format!(
                "header = \"CF-Access-Client-Id: {}\"\n",
                escape_curl_config_value(id)
            ));
            cfg.push_str(&format!(
                "header = \"CF-Access-Client-Secret: {}\"\n",
                escape_curl_config_value(secret)
            ));
        }
    }
    for (k, v) in extra_headers {
        cfg.push_str(&format!(
            "header = \"{k}: {}\"\n",
            escape_curl_config_value(v)
        ));
    }
    cfg
}

async fn curl_node_get_json(
    node: &ManagedNodeRecord,
    path: &str,
    timeout_secs: u64,
) -> Result<(u16, serde_json::Value), String> {
    let full_url = format!("{}{}", node.url.trim_end_matches('/'), path);
    let mut cfg = format!("url = \"{}\"\n", escape_curl_config_value(&full_url));
    cfg.push_str(&build_curl_header_lines(node, &[]));

    let mut child = Command::new("curl")
        .args([
            "-sS",
            "--connect-timeout",
            "5",
            "--max-time",
            &timeout_secs.to_string(),
            "-w",
            "\n%{http_code}",
            "-K",
            "-",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn curl: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes()).await;
    }

    let output = tokio::time::timeout(
        std::time::Duration::from_secs(timeout_secs + 3),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| "request timed out".to_string())?
    .map_err(|e| format!("curl wait: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "connection failed".to_string()
        } else {
            err.chars().take(160).collect()
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let (body_part, code_part) = stdout
        .rsplit_once('\n')
        .unwrap_or(("", stdout.trim()));
    let status: u16 = code_part.trim().parse().unwrap_or(0);
    let json: serde_json::Value =
        serde_json::from_str(body_part).unwrap_or(serde_json::Value::Null);
    Ok((status, json))
}

impl NodeManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_cached_health(&self, node_id: i64) -> Option<NodeHealthSnapshot> {
        self.health_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&node_id)
            .cloned()
    }

    pub fn remove_cached_health(&self, node_id: i64) {
        self.health_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&node_id);
    }

    pub async fn probe_node(&self, node: &ManagedNodeRecord) -> NodeHealthSnapshot {
        let started = Instant::now();
        let now = Utc::now().timestamp();
        let mut snap = NodeHealthSnapshot {
            last_checked_at: now,
            ..NodeHealthSnapshot::default()
        };

        match curl_node_get_json(node, "/api/health", 8).await {
            Ok((200, val)) => {
                snap.latency_ms = Some(started.elapsed().as_millis() as u64);
                snap.version = val
                    .get("version")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
            }
            Ok((code, _)) => {
                snap.last_error = Some(format!("health check returned HTTP {code}"));
                self.store_health(node.id, snap.clone());
                return snap;
            }
            Err(err) => {
                snap.last_error = Some(err);
                self.store_health(node.id, snap.clone());
                return snap;
            }
        }

        match curl_node_get_json(node, "/api/stats", 8).await {
            Ok((200, val)) => {
                snap.online = true;
                snap.hostname = val
                    .get("hostname")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                snap.cpu_percent = val.get("cpu_percent").and_then(|v| v.as_f64());
                snap.ram_percent = val
                    .get("memory")
                    .and_then(|m| m.get("percent"))
                    .and_then(|v| v.as_f64());
                snap.disk_percent = val
                    .get("disk")
                    .and_then(|d| d.get("percent"))
                    .and_then(|v| v.as_f64());
            }
            Ok((401, _)) | Ok((403, _)) => {
                snap.online = false;
                snap.last_error = Some("invalid node API token or unauthorized".to_string());
                self.store_health(node.id, snap.clone());
                return snap;
            }
            Ok((code, _)) => {
                snap.online = false;
                snap.last_error = Some(format!("stats endpoint returned HTTP {code}"));
                self.store_health(node.id, snap.clone());
                return snap;
            }
            Err(err) => {
                snap.online = false;
                snap.last_error = Some(err);
                self.store_health(node.id, snap.clone());
                return snap;
            }
        }

        if let Ok((200, serde_json::Value::Array(items))) =
            curl_node_get_json(node, "/api/containers", 8).await
        {
            let running = items
                .iter()
                .filter(|c| {
                    c.get("state")
                        .and_then(|s| s.as_str())
                        .map(|s| s.eq_ignore_ascii_case("running"))
                        .unwrap_or(false)
                })
                .count();
            snap.containers_total = Some(items.len());
            snap.containers_running = Some(running);
        }

        self.store_health(node.id, snap.clone());
        snap
    }

    fn store_health(&self, node_id: i64, snap: NodeHealthSnapshot) {
        self.health_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(node_id, snap);
    }

    pub async fn probe_all_enabled(
        &self,
        db: &Database,
    ) -> Result<Vec<(ManagedNodeRecord, NodeHealthSnapshot)>, AppError> {
        let nodes = db.list_managed_nodes()?;
        let mut results = Vec::new();
        for node in nodes {
            if !node.enabled {
                continue;
            }
            let snap = self.probe_node(&node).await;
            results.push((node, snap));
        }
        Ok(results)
    }

    pub fn to_view(&self, record: &ManagedNodeRecord) -> ManagedNodeView {
        ManagedNodeView {
            id: record.id,
            name: record.name.clone(),
            url: record.url.clone(),
            token_configured: !record.token.trim().is_empty(),
            token_preview: mask_secret(&record.token),
            cf_access_configured: record
                .cf_access_client_id
                .as_deref()
                .map(|s| !s.is_empty())
                .unwrap_or(false)
                && record
                    .cf_access_client_secret
                    .as_deref()
                    .map(|s| !s.is_empty())
                    .unwrap_or(false),
            cf_access_client_id: record.cf_access_client_id.clone(),
            enabled: record.enabled,
            created_at: record.created_at,
            updated_at: record.updated_at,
            health: self.get_cached_health(record.id),
        }
    }
}

fn extract_target_node_id(request: &Request) -> Result<Option<i64>, AppError> {
    let header_val = request
        .headers()
        .get(TARGET_NODE_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty());

    let query_val = if header_val.is_none() {
        request.uri().query().and_then(|q| {
            q.split('&').find_map(|pair| {
                let (k, v) = pair.split_once('=')?;
                if k == "_node" && !v.trim().is_empty() {
                    Some(v.trim())
                } else {
                    None
                }
            })
        })
    } else {
        None
    };

    let Some(raw) = header_val.or(query_val) else {
        return Ok(None);
    };
    if raw.eq_ignore_ascii_case("local") {
        return Ok(None);
    }
    let id = raw
        .parse::<i64>()
        .map_err(|_| AppError::bad_request("invalid target node id"))?;
    if id <= 0 {
        return Err(AppError::bad_request("invalid target node id"));
    }
    Ok(Some(id))
}

fn strip_node_query_param(path_and_query: &str) -> String {
    let Some((path, query)) = path_and_query.split_once('?') else {
        return path_and_query.to_string();
    };
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| !pair.starts_with("_node="))
        .collect();
    if kept.is_empty() {
        path.to_string()
    } else {
        format!("{path}?{}", kept.join("&"))
    }
}

fn parse_curl_response_headers(raw_headers: &str) -> (StatusCode, Option<String>, Option<String>) {
    let mut status = StatusCode::BAD_GATEWAY;
    let mut content_type: Option<String> = None;
    let mut content_disposition: Option<String> = None;

    for block in raw_headers.split("\r\n\r\n") {
        let trimmed = block.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut lines = trimmed.lines();
        if let Some(status_line) = lines.next() {
            if let Some(code_str) = status_line.split_whitespace().nth(1) {
                if let Ok(code) = code_str.parse::<u16>() {
                    if let Ok(parsed) = StatusCode::from_u16(code) {
                        status = parsed;
                        content_type = None;
                        content_disposition = None;
                    }
                }
            }
        }
        for line in lines {
            if let Some((k, v)) = line.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim().to_string();
                if key == "content-type" {
                    content_type = Some(val);
                } else if key == "content-disposition" {
                    content_disposition = Some(val);
                }
            }
        }
    }

    (status, content_type, content_disposition)
}

pub async fn node_proxy_middleware(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let Some(node_id) = extract_target_node_id(&request)? else {
        return Ok(next.run(request).await);
    };

    if request.headers().contains_key(NODE_TOKEN_HEADER) {
        return Err(AppError::bad_request(
            "nested node proxying is not allowed",
        ));
    }

    let path = request.uri().path().to_string();
    if !is_proxyable_path(&path) {
        return Err(AppError::forbidden(
            "this endpoint cannot be proxied to a remote node",
        ));
    }

    let node = state
        .db
        .get_managed_node(node_id)?
        .ok_or_else(|| AppError::not_found("managed node not found"))?;
    if !node.enabled {
        return Err(AppError::bad_request("target node is disabled"));
    }

    let method = request.method().as_str().to_string();
    let content_type_in = request
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let path_and_query = request
        .uri()
        .path_and_query()
        .map(|pq| strip_node_query_param(pq.as_str()))
        .unwrap_or_else(|| path.clone());
    let target_url = format!("{}{}", node.url.trim_end_matches('/'), path_and_query);

    let body_bytes = to_bytes(request.into_body(), MAX_PROXY_BODY_BYTES)
        .await
        .map_err(|_| AppError::bad_request("request body too large for node proxy"))?;

    let stamp = format!("{}-{}", node.id, Utc::now().timestamp_nanos_opt().unwrap_or(0));
    let header_dump_path = std::env::temp_dir().join(format!("amoydash-proxy-hdr-{stamp}.txt"));
    let _hdr_cleanup = TempFileCleanup {
        path: header_dump_path.clone(),
    };

    let req_body_path = if !body_bytes.is_empty() {
        let p = std::env::temp_dir().join(format!("amoydash-proxy-req-{stamp}.bin"));
        std::fs::write(&p, &body_bytes)
            .map_err(|e| AppError::internal(format!("stage proxy request body: {e}")))?;
        Some(TempFileCleanup { path: p })
    } else {
        None
    };

    let mut extra_headers: Vec<(&str, &str)> = Vec::new();
    if let Some(ref ct) = content_type_in {
        extra_headers.push(("Content-Type", ct.as_str()));
    }

    let mut cfg = format!("url = \"{}\"\n", escape_curl_config_value(&target_url));
    cfg.push_str(&build_curl_header_lines(&node, &extra_headers));

    let max_time_secs: u64 = if path.ends_with("/logs") {
        6
    } else if path.contains("/apps/stores/sync") || path.contains("/backup/run") {
        90
    } else {
        45
    };

    let mut args = vec![
        "-sS".to_string(),
        "--connect-timeout".to_string(),
        "6".to_string(),
        "--max-time".to_string(),
        max_time_secs.to_string(),
        "-X".to_string(),
        method,
        "-D".to_string(),
        header_dump_path.to_string_lossy().to_string(),
    ];
    if let Some(ref body_file) = req_body_path {
        args.push("--data-binary".to_string());
        args.push(format!("@{}", body_file.path.to_string_lossy()));
    }
    args.push("-K".to_string());
    args.push("-".to_string());

    let mut child = Command::new("curl")
        .args(&args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| AppError::service_unavailable(format!("proxy curl spawn failed: {e}")))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes()).await;
    }

    let output = tokio::time::timeout(
        std::time::Duration::from_secs(max_time_secs + 5),
        child.wait_with_output(),
    )
    .await
    .map_err(|_| AppError::service_unavailable(format!("node {} timed out", node.name)))?
    .map_err(|e| AppError::service_unavailable(format!("proxy curl wait failed: {e}")))?;

    let raw_headers = std::fs::read_to_string(&header_dump_path).unwrap_or_default();
    if raw_headers.trim().is_empty() && !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::service_unavailable(format!(
            "failed to reach node {}: {}",
            node.name,
            if err.is_empty() { "connection error" } else { &err }
        )));
    }

    let (status, resp_ct, resp_disp) = parse_curl_response_headers(&raw_headers);
    let mut response = (status, Body::from(output.stdout)).into_response();
    if let Some(ct) = resp_ct {
        if let Ok(val) = HeaderValue::from_str(&ct) {
            response.headers_mut().insert(header::CONTENT_TYPE, val);
        }
    }
    if let Some(disp) = resp_disp {
        if let Ok(val) = HeaderValue::from_str(&disp) {
            response
                .headers_mut()
                .insert(header::CONTENT_DISPOSITION, val);
        }
    }
    Ok(response)
}

pub async fn get_self_node_token_handler(
    State(state): State<AppState>,
) -> Result<Json<SelfNodeTokenResponse>, AppError> {
    let (token, from_env) = load_self_node_token(&state.db)?;
    let preview = token.as_deref().and_then(mask_secret);
    let join_code = build_self_join_code(token.as_deref()).await;
    Ok(Json(SelfNodeTokenResponse {
        enabled: token.is_some(),
        from_env,
        token,
        token_preview: preview,
        join_code,
    }))
}

pub async fn rotate_self_node_token_handler(
    State(state): State<AppState>,
) -> Result<Json<SelfNodeTokenResponse>, AppError> {
    let (_, from_env) = load_self_node_token(&state.db)?;
    if from_env {
        return Err(AppError::bad_request(
            "AMOYDASH_NODE_TOKEN is controlled by environment variable",
        ));
    }
    let fresh = generate_session_token();
    state.db.set_setting(SETTINGS_SELF_NODE_TOKEN_KEY, &fresh)?;
    let preview = mask_secret(&fresh);
    let join_code = build_self_join_code(Some(&fresh)).await;
    Ok(Json(SelfNodeTokenResponse {
        enabled: true,
        from_env: false,
        token: Some(fresh),
        token_preview: preview,
        join_code,
    }))
}

pub async fn disable_self_node_token_handler(
    State(state): State<AppState>,
) -> Result<Json<SelfNodeTokenResponse>, AppError> {
    let (_, from_env) = load_self_node_token(&state.db)?;
    if from_env {
        return Err(AppError::bad_request(
            "AMOYDASH_NODE_TOKEN is controlled by environment variable",
        ));
    }
    state.db.set_setting(SETTINGS_SELF_NODE_TOKEN_KEY, "")?;
    Ok(Json(SelfNodeTokenResponse {
        enabled: false,
        from_env: false,
        token: None,
        token_preview: None,
        join_code: None,
    }))
}

pub async fn list_nodes_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<ManagedNodeView>>, AppError> {
    let nodes = state.db.list_managed_nodes()?;
    let views = nodes.iter().map(|n| state.nodes.to_view(n)).collect();
    Ok(Json(views))
}

pub async fn refresh_nodes_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<ManagedNodeView>>, AppError> {
    let _ = state.nodes.probe_all_enabled(&state.db).await?;
    list_nodes_handler(State(state)).await
}

pub async fn create_node_handler(
    State(state): State<AppState>,
    Json(payload): Json<CreateManagedNodeRequest>,
) -> Result<Json<ManagedNodeView>, AppError> {
    let name = validate_node_name(&payload.name)?;
    let url = validate_node_url(&payload.url)?;
    let token = validate_node_token_input(&payload.token)?;
    let cf_id = validate_optional_header_secret(payload.cf_access_client_id.as_deref())?;
    let cf_secret = validate_optional_header_secret(payload.cf_access_client_secret.as_deref())?;
    let enabled = payload.enabled.unwrap_or(true);

    let created = state.db.insert_managed_node(&NewManagedNode {
        name,
        url,
        token,
        cf_access_client_id: cf_id,
        cf_access_client_secret: cf_secret,
        enabled,
    })?;
    Ok(Json(state.nodes.to_view(&created)))
}

pub async fn update_node_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
    Json(payload): Json<UpdateManagedNodeRequest>,
) -> Result<Json<ManagedNodeView>, AppError> {
    let mut existing = state
        .db
        .get_managed_node(id)?
        .ok_or_else(|| AppError::not_found("managed node not found"))?;

    if let Some(ref name) = payload.name {
        existing.name = validate_node_name(name)?;
    }
    if let Some(ref url) = payload.url {
        existing.url = validate_node_url(url)?;
    }
    if let Some(ref token) = payload.token {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            existing.token = validate_node_token_input(trimmed)?;
        }
    }
    if let Some(ref cf_id) = payload.cf_access_client_id {
        existing.cf_access_client_id = validate_optional_header_secret(Some(cf_id))?;
    }
    if let Some(ref cf_secret) = payload.cf_access_client_secret {
        let trimmed = cf_secret.trim();
        if !trimmed.is_empty() {
            existing.cf_access_client_secret = validate_optional_header_secret(Some(trimmed))?;
        }
    }
    if let Some(enabled) = payload.enabled {
        existing.enabled = enabled;
    }

    state.db.update_managed_node(&existing)?;
    let refreshed = state
        .db
        .get_managed_node(id)?
        .ok_or_else(|| AppError::not_found("managed node not found"))?;
    Ok(Json(state.nodes.to_view(&refreshed)))
}

pub async fn delete_node_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<serde_json::Value>, AppError> {
    let deleted = state.db.delete_managed_node(id)?;
    if !deleted {
        return Err(AppError::not_found("managed node not found"));
    }
    state.nodes.remove_cached_health(id);
    Ok(Json(serde_json::json!({ "status": "deleted", "id": id })))
}

pub async fn test_node_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<ManagedNodeView>, AppError> {
    let node = state
        .db
        .get_managed_node(id)?
        .ok_or_else(|| AppError::not_found("managed node not found"))?;
    let _ = state.nodes.probe_node(&node).await;
    Ok(Json(state.nodes.to_view(&node)))
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct SyncTelegramToNodesRequest {
    pub api_base_url_override: Option<String>,
    pub chat_id_override: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncTelegramNodeResult {
    pub id: i64,
    pub name: String,
    pub ok: bool,
    pub error: Option<String>,
}

async fn push_telegram_config_to_node(
    node: &ManagedNodeRecord,
    api_base_url: &str,
    bot_token: &str,
    chat_id: &str,
) -> Result<(), String> {
    let target_url = format!("{}/api/backup/config", node.url.trim_end_matches('/'));
    let payload = serde_json::json!({
        "telegram": {
            "api_base_url": api_base_url,
            "bot_token": bot_token,
            "chat_id": chat_id
        }
    })
    .to_string();

    let stamp = format!("sync-tg-{}-{}", node.id, Utc::now().timestamp_nanos_opt().unwrap_or(0));
    let body_path = std::env::temp_dir().join(format!("amoydash-{stamp}.json"));
    std::fs::write(&body_path, payload.as_bytes()).map_err(|e| format!("stage payload: {e}"))?;
    let _cleanup = TempFileCleanup {
        path: body_path.clone(),
    };

    let mut cfg = format!("url = \"{}\"\n", escape_curl_config_value(&target_url));
    cfg.push_str(&build_curl_header_lines(
        node,
        &[("Content-Type", "application/json")],
    ));

    let mut child = Command::new("curl")
        .args([
            "-sS",
            "--connect-timeout",
            "6",
            "--max-time",
            "20",
            "-X",
            "PUT",
            "--data-binary",
            &format!("@{}", body_path.to_string_lossy()),
            "-w",
            "\n%{http_code}",
            "-K",
            "-",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn curl: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(cfg.as_bytes()).await;
    }

    let output = tokio::time::timeout(std::time::Duration::from_secs(25), child.wait_with_output())
        .await
        .map_err(|_| "sync timed out".to_string())?
        .map_err(|e| format!("curl wait: {e}"))?;

    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "connection failed".to_string()
        } else {
            err.chars().take(160).collect()
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let (body_part, code_part) = stdout.rsplit_once('\n').unwrap_or(("", stdout.trim()));
    let status: u16 = code_part.trim().parse().unwrap_or(0);
    if (200..300).contains(&status) {
        Ok(())
    } else {
        let detail = serde_json::from_str::<serde_json::Value>(body_part)
            .ok()
            .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| format!("HTTP {status}"));
        Err(detail)
    }
}

fn is_loopback_telegram_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("http://127.0.0.1")
        || lower.starts_with("http://localhost")
        || lower.starts_with("https://127.0.0.1")
        || lower.starts_with("https://localhost")
}

async fn resolve_remote_telegram_api_url(hub_api_base: &str) -> String {
    if !is_loopback_telegram_url(hub_api_base) {
        return hub_api_base.to_string();
    }
    let port = hub_api_base
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .and_then(|hp| hp.rsplit_once(':').map(|(_, p)| p))
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(8081);
    if let Some(ts_ip) = detect_self_tailscale_ip().await {
        let addr = format!("{ts_ip}:{port}");
        if let Ok(Ok(_)) = tokio::time::timeout(
            std::time::Duration::from_millis(700),
            tokio::net::TcpStream::connect(&addr),
        )
        .await
        {
            return format!("http://{addr}");
        }
    }
    "https://api.telegram.org".to_string()
}

pub async fn sync_telegram_to_all_nodes_handler(
    State(state): State<AppState>,
    payload: Option<Json<SyncTelegramToNodesRequest>>,
) -> Result<Json<Vec<SyncTelegramNodeResult>>, AppError> {
    let tg = crate::backup::load_telegram_config(&state.db)?;
    if tg.bot_token.trim().is_empty() || tg.chat_id.trim().is_empty() {
        return Err(AppError::bad_request(
            "configure Hub Telegram Bot Token and Chat ID first",
        ));
    }

    let req = payload.map(|Json(p)| p).unwrap_or_default();
    let resolved_base = match req
        .api_base_url_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(custom) => custom.to_string(),
        None => resolve_remote_telegram_api_url(&tg.api_base_url).await,
    };
    let clean_api = crate::backup::validate_telegram_api_url(&resolved_base)?;
    let chat_id = req
        .chat_id_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&tg.chat_id);

    let nodes = state.db.list_managed_nodes()?;
    let mut results = Vec::new();
    for node in nodes {
        if !node.enabled {
            continue;
        }
        match push_telegram_config_to_node(&node, &clean_api, &tg.bot_token, chat_id).await {
            Ok(()) => results.push(SyncTelegramNodeResult {
                id: node.id,
                name: node.name,
                ok: true,
                error: None,
            }),
            Err(err) => results.push(SyncTelegramNodeResult {
                id: node.id,
                name: node.name,
                ok: false,
                error: Some(err),
            }),
        }
    }

    Ok(Json(results))
}

fn current_bind_port() -> u16 {
    std::env::var("AMOYDASH_BIND")
        .ok()
        .and_then(|v| v.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()))
        .unwrap_or(8080)
}

async fn detect_self_tailscale_ip() -> Option<String> {
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        Command::new("tailscale").args(["ip", "-4"]).output(),
    )
    .await
    .ok()?
    .ok()?;
    if !out.status.success() {
        return None;
    }
    let ip = String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;
    Some(ip)
}

pub async fn build_self_join_code(token: Option<&str>) -> Option<String> {
    let tok = token.map(str::trim).filter(|s| !s.is_empty())?;
    let port = current_bind_port();
    let host = detect_self_tailscale_ip()
        .await
        .unwrap_or_else(|| "127.0.0.1".to_string());
    Some(format!("amoydash-node://{host}:{port}#{tok}"))
}

pub fn parse_tailscale_status_json(raw: &str) -> TailscalePeersResponse {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return TailscalePeersResponse {
            available: false,
            self_ip: None,
            self_hostname: None,
            peers: Vec::new(),
        };
    };
    let self_obj = val.get("Self");
    let self_ip = self_obj
        .and_then(|s| s.get("TailscaleIPs"))
        .and_then(|ips| ips.as_array())
        .and_then(|arr| arr.iter().filter_map(|v| v.as_str()).find(|ip| ip.contains('.')))
        .map(|s| s.to_string());
    let self_hostname = self_obj
        .and_then(|s| s.get("HostName"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let mut peers = Vec::new();
    if let Some(peer_map) = val.get("Peer").and_then(|p| p.as_object()) {
        for peer in peer_map.values() {
            let ip = peer
                .get("TailscaleIPs")
                .and_then(|ips| ips.as_array())
                .and_then(|arr| arr.iter().filter_map(|v| v.as_str()).find(|ip| ip.contains('.')))
                .unwrap_or("")
                .to_string();
            if ip.is_empty() {
                continue;
            }
            let hostname = peer
                .get("HostName")
                .and_then(|v| v.as_str())
                .unwrap_or(&ip)
                .trim()
                .to_string();
            let dns_name = peer
                .get("DNSName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim_end_matches('.')
                .to_string();
            let online = peer
                .get("Online")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let os = peer
                .get("OS")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            peers.push(TailscalePeerInfo {
                hostname,
                ip,
                dns_name,
                online,
                os,
            });
        }
    }
    peers.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| a.hostname.cmp(&b.hostname)));
    TailscalePeersResponse {
        available: true,
        self_ip,
        self_hostname,
        peers,
    }
}

pub async fn list_tailscale_peers_handler() -> Json<TailscalePeersResponse> {
    let out = tokio::time::timeout(
        std::time::Duration::from_secs(3),
        Command::new("tailscale").args(["status", "--json"]).output(),
    )
    .await;

    match out {
        Ok(Ok(output)) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            Json(parse_tailscale_status_json(&text))
        }
        _ => Json(TailscalePeersResponse {
            available: false,
            self_ip: None,
            self_hostname: None,
            peers: Vec::new(),
        }),
    }
}

pub fn parse_quick_join_code(raw: &str) -> Result<(String, String, String), AppError> {
    let trimmed = raw.trim();
    let Some((left, tok_part)) = trimmed.split_once('#') else {
        return Err(AppError::bad_request(
            "join code must be formatted as amoydash-node://host:port#token",
        ));
    };
    let token = validate_node_token_input(tok_part)?;
    let url_raw = if let Some(rest) = left.strip_prefix("amoydash-node://") {
        format!("http://{rest}")
    } else {
        left.to_string()
    };
    let url = validate_node_url(&url_raw)?;
    let host_part = url
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("vps-node");
    let default_name = host_part
        .split(':')
        .next()
        .unwrap_or("vps-node")
        .replace('.', "-");
    Ok((url, token, default_name))
}

pub async fn quick_join_node_handler(
    State(state): State<AppState>,
    Json(payload): Json<QuickJoinNodeRequest>,
) -> Result<Json<ManagedNodeView>, AppError> {
    let (url, token, default_name) = parse_quick_join_code(&payload.join_code)?;
    let raw_name = payload
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&default_name);
    let name = validate_node_name(raw_name)?;

    let created = state.db.insert_managed_node(&NewManagedNode {
        name,
        url,
        token,
        cf_access_client_id: None,
        cf_access_client_secret: None,
        enabled: true,
    })?;

    let _ = state.nodes.probe_node(&created).await;
    Ok(Json(state.nodes.to_view(&created)))
}
