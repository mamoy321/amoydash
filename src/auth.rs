use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use rand_core::{OsRng, RngCore};
use axum::{
    extract::{Request, State},
    http::{
        header::{COOKIE, SET_COOKIE},
        HeaderMap, HeaderValue, StatusCode,
    },
    middleware::Next,
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;
use crate::state::AppState;

pub const SESSION_COOKIE_NAME: &str = "session";
pub const SESSION_TTL_SECONDS: i64 = 86_400;
const LOGIN_RATE_LIMIT_MAX: usize = 5;
const LOGIN_RATE_LIMIT_WINDOW: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: i64,
    pub username: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Serialize)]
pub struct StatusResponse {
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub authenticated: bool,
    pub username: String,
    pub onboarding_done: bool,
    pub current_port: u16,
}

#[derive(Debug, Deserialize)]
pub struct InitialSetupRequest {
    pub username: String,
    #[serde(default)]
    pub new_password: String,
    pub port: Option<u16>,
}

#[derive(Debug, Serialize)]
pub struct InitialSetupResponse {
    pub status: &'static str,
    pub username: String,
    pub port: u16,
    pub restart_required: bool,
}

#[derive(Clone)]
pub struct LoginRateLimiter {
    attempts: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
    max_attempts: usize,
    window: Duration,
}

impl LoginRateLimiter {
    pub fn new() -> Self {
        Self {
            attempts: Arc::new(Mutex::new(HashMap::new())),
            max_attempts: LOGIN_RATE_LIMIT_MAX,
            window: LOGIN_RATE_LIMIT_WINDOW,
        }
    }

    pub fn check_and_record(&self, key: &str) -> Result<(), AppError> {
        let mut guard = self
            .attempts
            .lock()
            .map_err(|_| AppError::internal("rate limiter mutex poisoned"))?;

        let now = Instant::now();
        let timestamps = guard.entry(key.to_string()).or_default();
        timestamps.retain(|ts| now.duration_since(*ts) < self.window);

        if timestamps.len() >= self.max_attempts {
            return Err(AppError::too_many_requests(
                "too many login attempts, try again later",
            ));
        }

        timestamps.push(now);
        Ok(())
    }
}

impl Default for LoginRateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

fn argon2_instance() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    argon2_instance()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::internal(format!("hash password: {e}")))
}

pub fn verify_password(password: &str, password_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(password_hash) else {
        return false;
    };
    argon2_instance()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn ensure_default_admin(db: &Database) -> Result<(), AppError> {
    if db.count_users()? > 0 {
        return Ok(());
    }

    let username = std::env::var("AMOYDASH_ADMIN_USER")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "admin".to_string());

    let (password, is_default) = match std::env::var("AMOYDASH_ADMIN_PASSWORD") {
        Ok(val) if !val.is_empty() => (val, false),
        _ => ("admin".to_string(), true),
    };

    let password_hash = hash_password(&password)?;
    db.create_user(&username, &password_hash)?;

    if is_default {
        tracing::warn!(
            "seeded default admin account '{}' with default password; set AMOYDASH_ADMIN_PASSWORD in production",
            username
        );
    } else {
        tracing::info!("seeded admin account '{}'", username);
    }

    Ok(())
}

pub fn extract_session_cookie(headers: &HeaderMap) -> Option<String> {
    let cookie_header = headers.get(COOKIE)?.to_str().ok()?;
    for pair in cookie_header.split(';') {
        let trimmed = pair.trim();
        if let Some((name, value)) = trimmed.split_once('=') {
            if name.trim() == SESSION_COOKIE_NAME {
                let token = value.trim();
                if !token.is_empty() {
                    return Some(token.to_string());
                }
            }
        }
    }
    None
}

fn client_rate_limit_key(headers: &HeaderMap) -> String {
    if let Some(forwarded) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = forwarded.split(',').next().map(str::trim) {
            if !first.is_empty() {
                return first.to_string();
            }
        }
    }
    if let Some(real_ip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let trimmed = real_ip.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    "local".to_string()
}

fn build_session_cookie(token: &str, max_age: i64) -> Result<HeaderValue, AppError> {
    let secure_flag = match std::env::var("AMOYDASH_COOKIE_SECURE") {
        Ok(v) if v.trim().eq_ignore_ascii_case("false") || v.trim() == "0" => "",
        _ => "; Secure",
    };
    let value = format!(
        "{SESSION_COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Strict{secure_flag}; Max-Age={max_age}"
    );
    HeaderValue::from_str(&value)
        .map_err(|e| AppError::internal(format!("build session cookie: {e}")))
}

pub async fn login_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<LoginRequest>,
) -> Result<Response, AppError> {
    let rate_key = client_rate_limit_key(&headers);
    state.rate_limiter.check_and_record(&rate_key)?;

    let username = payload.username.trim();
    if username.is_empty() || username.len() > 128 {
        return Err(AppError::bad_request("invalid username"));
    }
    if payload.password.is_empty() || payload.password.len() > 256 {
        return Err(AppError::bad_request("invalid password"));
    }

    let user = state
        .db
        .find_user_by_username(username)?
        .ok_or_else(|| AppError::unauthorized("invalid credentials"))?;

    if !verify_password(&payload.password, &user.password_hash) {
        return Err(AppError::unauthorized("invalid credentials"));
    }

    let token = generate_session_token();
    state
        .db
        .create_session(&token, user.id, SESSION_TTL_SECONDS)?;

    let cookie = build_session_cookie(&token, SESSION_TTL_SECONDS)?;
    let mut response = (StatusCode::OK, Json(StatusResponse { status: "ok" })).into_response();
    response.headers_mut().insert(SET_COOKIE, cookie);
    Ok(response)
}

pub async fn logout_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    if let Some(token) = extract_session_cookie(&headers) {
        state.db.delete_session(&token)?;
    }

    let cookie = build_session_cookie("", 0)?;
    let mut response = (StatusCode::OK, Json(StatusResponse { status: "ok" })).into_response();
    response.headers_mut().insert(SET_COOKIE, cookie);
    Ok(response)
}

pub async fn require_auth(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    if let Some(node_token) = request
        .headers()
        .get(crate::nodes::NODE_TOKEN_HEADER)
        .and_then(|v| v.to_str().ok())
    {
        if !crate::nodes::is_proxyable_path(request.uri().path()) {
            return Err(AppError::forbidden(
                "node API token is not permitted on this endpoint",
            ));
        }
        if crate::nodes::verify_self_node_token(&state.db, node_token) {
            request.extensions_mut().insert(AuthUser {
                user_id: 0,
                username: "hub-node".to_string(),
            });
            return Ok(next.run(request).await);
        }
        return Err(AppError::unauthorized("invalid node API token"));
    }

    let token = extract_session_cookie(request.headers())
        .ok_or_else(|| AppError::unauthorized("authentication required"))?;

    let session = state
        .db
        .find_valid_session(&token)?
        .ok_or_else(|| AppError::unauthorized("invalid or expired session"))?;

    request.extensions_mut().insert(AuthUser {
        user_id: session.user_id,
        username: session.username,
    });

    Ok(next.run(request).await)
}

fn current_bound_port() -> u16 {
    std::env::var("AMOYDASH_BIND")
        .ok()
        .and_then(|b| b.rsplit_once(':').and_then(|(_, p)| p.parse::<u16>().ok()))
        .unwrap_or(8080)
}

pub async fn me_handler(
    State(state): State<AppState>,
    Extension(user): Extension<AuthUser>,
) -> Result<Json<MeResponse>, AppError> {
    let onboarding_done = state
        .db
        .get_setting("onboarding_done")?
        .map(|v| v == "true")
        .unwrap_or(false);
    let saved_port = state
        .db
        .get_setting("configured_port")?
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or_else(current_bound_port);

    Ok(Json(MeResponse {
        authenticated: true,
        username: user.username,
        onboarding_done,
        current_port: saved_port,
    }))
}

pub async fn initial_setup_handler(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    headers: HeaderMap,
    Json(payload): Json<InitialSetupRequest>,
) -> Result<Json<InitialSetupResponse>, AppError> {
    let username = payload.username.trim();
    if username.len() < 3
        || username.len() > 64
        || !username
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::bad_request(
            "username must be 3-64 characters (letters, numbers, _, -, .)",
        ));
    }

    let current_port = current_bound_port();
    let target_port = payload.port.unwrap_or(current_port);
    if target_port < 1024 {
        return Err(AppError::bad_request("port must be between 1024 and 65535"));
    }

    let mut restart_required = false;
    if target_port != current_port {
        std::net::TcpListener::bind(("127.0.0.1", target_port)).map_err(|_| {
            AppError::bad_request(format!(
                "port {target_port} is already in use by another application"
            ))
        })?;
        update_env_file_port(target_port);
        restart_required = true;
    }

    if username != auth_user.username {
        state.db.update_username(auth_user.user_id, username)?;
    }

    let trimmed_pw = payload.new_password.trim();
    if !trimmed_pw.is_empty() {
        if trimmed_pw.len() < 8 || trimmed_pw.len() > 256 {
            return Err(AppError::bad_request(
                "new password must be between 8 and 256 characters",
            ));
        }
        let new_hash = hash_password(trimmed_pw)?;
        let keep_token = extract_session_cookie(&headers);
        state.db.update_password_and_prune_sessions(
            auth_user.user_id,
            &new_hash,
            keep_token.as_deref(),
        )?;
    }

    state
        .db
        .set_setting("configured_port", &target_port.to_string())?;
    state.db.set_setting("onboarding_done", "true")?;

    Ok(Json(InitialSetupResponse {
        status: "ok",
        username: username.to_string(),
        port: target_port,
        restart_required,
    }))
}

fn update_env_file_port(new_port: u16) {
    let env_path = std::path::Path::new("/etc/amoydash/amoydash.env");
    let Ok(content) = std::fs::read_to_string(env_path) else {
        return;
    };
    let mut updated = String::new();
    let mut replaced = false;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("AMOYDASH_BIND=") {
            let host = rest
                .rsplit_once(':')
                .map(|(h, _)| h)
                .unwrap_or("127.0.0.1");
            updated.push_str(&format!("AMOYDASH_BIND={host}:{new_port}\n"));
            replaced = true;
        } else {
            updated.push_str(line);
            updated.push('\n');
        }
    }
    if !replaced {
        updated.push_str(&format!("AMOYDASH_BIND=127.0.0.1:{new_port}\n"));
    }
    let _ = std::fs::write(env_path, updated);
}

pub async fn change_password_handler(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    headers: HeaderMap,
    Json(payload): Json<ChangePasswordRequest>,
) -> Result<Json<StatusResponse>, AppError> {
    if payload.current_password.is_empty() || payload.current_password.len() > 256 {
        return Err(AppError::bad_request("invalid current password"));
    }
    if payload.new_password.len() < 8 || payload.new_password.len() > 256 {
        return Err(AppError::bad_request(
            "new password must be between 8 and 256 characters",
        ));
    }

    let user = state
        .db
        .find_user_by_id(auth_user.user_id)?
        .ok_or_else(|| AppError::unauthorized("user not found"))?;

    if !verify_password(&payload.current_password, &user.password_hash) {
        return Err(AppError::unauthorized("current password is incorrect"));
    }

    let new_hash = hash_password(&payload.new_password)?;
    let keep_token = extract_session_cookie(&headers);
    state.db.update_password_and_prune_sessions(
        user.id,
        &new_hash,
        keep_token.as_deref(),
    )?;

    Ok(Json(StatusResponse { status: "ok" }))
}
