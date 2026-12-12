use std::path::PathBuf;

use axum::{
    extract::{Multipart, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::AppError;
use crate::state::AppState;

pub const MAX_WALLPAPER_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_AVATAR_BYTES: usize = 5 * 1024 * 1024;
const APPEARANCE_KEY: &str = "appearance";
const WALLPAPER_FILE_KEY: &str = "wallpaper_file";
const AVATAR_FILE_KEY: &str = "avatar_file";

fn default_wallpaper_dim() -> u8 {
    20
}

fn default_ui_style() -> String {
    "glass".to_string()
}

fn default_language() -> String {
    "en".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppearanceSettings {
    pub theme: String,
    #[serde(default = "default_ui_style")]
    pub ui_style: String,
    #[serde(default = "default_language")]
    pub language: String,
    pub wallpaper_mode: String,
    pub wallpaper_preset: String,
    pub wallpaper_url: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    pub accent_color: String,
    pub blur: u8,
    #[serde(default = "default_wallpaper_dim")]
    pub wallpaper_dim: u8,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            ui_style: default_ui_style(),
            language: default_language(),
            wallpaper_mode: "preset".to_string(),
            wallpaper_preset: "cosmic".to_string(),
            wallpaper_url: None,
            avatar_url: None,
            accent_color: "#2f81f7".to_string(),
            blur: 8,
            wallpaper_dim: default_wallpaper_dim(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdateAppearanceRequest {
    pub theme: Option<String>,
    pub ui_style: Option<String>,
    pub language: Option<String>,
    pub wallpaper_mode: Option<String>,
    pub wallpaper_preset: Option<String>,
    pub accent_color: Option<String>,
    pub blur: Option<u8>,
    pub wallpaper_dim: Option<u8>,
}

#[derive(Debug, Serialize)]
pub struct WallpaperUploadResponse {
    pub status: &'static str,
    pub wallpaper_url: &'static str,
    pub content_type: &'static str,
}

#[derive(Clone)]
pub struct WallpaperStore {
    dir: PathBuf,
}

impl WallpaperStore {
    pub fn from_env() -> Self {
        if let Ok(path) = std::env::var("AMOYDASH_WALLPAPER_DIR") {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                return Self {
                    dir: PathBuf::from(trimmed),
                };
            }
        }

        let base = Database::default_db_path()
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            dir: base.join("wallpapers"),
        }
    }

    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub fn dir(&self) -> &PathBuf {
        &self.dir
    }
}

pub fn detect_image_format(bytes: &[u8]) -> Option<(&'static str, &'static str)> {
    if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        return Some(("png", "image/png"));
    }
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Some(("jpg", "image/jpeg"));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some(("webp", "image/webp"));
    }
    None
}

fn validate_hex_color(color: &str) -> Result<String, AppError> {
    let trimmed = color.trim();
    if trimmed.len() != 7
        || !trimmed.starts_with('#')
        || !trimmed[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        return Err(AppError::bad_request("accent_color must be a #RRGGBB hex color"));
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn load_appearance(db: &Database) -> Result<AppearanceSettings, AppError> {
    match db.get_setting(APPEARANCE_KEY)? {
        Some(raw) => serde_json::from_str(&raw)
            .map_err(|e| AppError::internal(format!("parse appearance settings: {e}"))),
        None => Ok(AppearanceSettings::default()),
    }
}

fn save_appearance(db: &Database, settings: &AppearanceSettings) -> Result<(), AppError> {
    let json = serde_json::to_string(settings)
        .map_err(|e| AppError::internal(format!("serialize appearance settings: {e}")))?;
    db.set_setting(APPEARANCE_KEY, &json)
}

pub async fn get_appearance_handler(
    State(state): State<AppState>,
) -> Result<Json<AppearanceSettings>, AppError> {
    let settings = load_appearance(&state.db)?;
    Ok(Json(settings))
}

pub async fn update_appearance_handler(
    State(state): State<AppState>,
    Json(payload): Json<UpdateAppearanceRequest>,
) -> Result<Json<AppearanceSettings>, AppError> {
    let mut current = load_appearance(&state.db)?;

    if let Some(theme) = payload.theme {
        let t = theme.trim().to_ascii_lowercase();
        if t != "dark" && t != "light" {
            return Err(AppError::bad_request("theme must be dark or light"));
        }
        current.theme = t;
    }

    if let Some(style) = payload.ui_style {
        let s = style.trim().to_ascii_lowercase();
        if s != "glass" && s != "soft" {
            return Err(AppError::bad_request("ui_style must be glass or soft"));
        }
        current.ui_style = s;
    }

    if let Some(lang) = payload.language {
        let l = lang.trim().to_ascii_lowercase();
        if l != "en" && l != "id" {
            return Err(AppError::bad_request("language must be en or id"));
        }
        current.language = l;
    }

    if let Some(mode) = payload.wallpaper_mode {
        let m = mode.trim().to_ascii_lowercase();
        if m != "none" && m != "preset" && m != "custom" {
            return Err(AppError::bad_request(
                "wallpaper_mode must be none, preset, or custom",
            ));
        }
        current.wallpaper_mode = m;
    }

    if let Some(preset) = payload.wallpaper_preset {
        let p = preset.trim().to_ascii_lowercase();
        if p.is_empty()
            || p.len() > 32
            || !p
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return Err(AppError::bad_request("invalid wallpaper_preset"));
        }
        current.wallpaper_preset = p;
    }

    if let Some(color) = payload.accent_color {
        current.accent_color = validate_hex_color(&color)?;
    }

    if let Some(blur) = payload.blur {
        if blur > 32 {
            return Err(AppError::bad_request("blur must be between 0 and 32"));
        }
        current.blur = blur;
    }

    if let Some(dim) = payload.wallpaper_dim {
        if dim > 90 {
            return Err(AppError::bad_request(
                "wallpaper_dim must be between 0 and 90",
            ));
        }
        current.wallpaper_dim = dim;
    }

    save_appearance(&state.db, &current)?;
    Ok(Json(current))
}

pub async fn upload_wallpaper_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<WallpaperUploadResponse>, AppError> {
    let mut image_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request(format!("invalid multipart payload: {e}")))?
    {
        if field.file_name().is_none() {
            continue;
        }
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::bad_request(format!("read wallpaper field: {e}")))?;
        if data.is_empty() || data.len() > MAX_WALLPAPER_BYTES {
            return Err(AppError::bad_request(
                "wallpaper size must be between 1 byte and 10 MB",
            ));
        }
        image_bytes = Some(data.to_vec());
        break;
    }

    let bytes = image_bytes.ok_or_else(|| AppError::bad_request("no wallpaper image provided"))?;
    let (ext, content_type) = detect_image_format(&bytes)
        .ok_or_else(|| AppError::bad_request("wallpaper must be a valid PNG, JPEG, or WebP image"))?;

    let dir = state.wallpapers.dir();
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(|e| AppError::internal(format!("create wallpaper dir: {e}")))?;

    let filename = format!("current.{ext}");
    let dest = dir.join(&filename);
    tokio::fs::write(&dest, &bytes)
        .await
        .map_err(|e| AppError::internal(format!("write wallpaper: {e}")))?;

    state.db.set_setting(WALLPAPER_FILE_KEY, &filename)?;

    let mut appearance = load_appearance(&state.db)?;
    appearance.wallpaper_mode = "custom".to_string();
    appearance.wallpaper_url = Some("/api/settings/wallpaper".to_string());
    save_appearance(&state.db, &appearance)?;

    Ok(Json(WallpaperUploadResponse {
        status: "uploaded",
        wallpaper_url: "/api/settings/wallpaper",
        content_type,
    }))
}

pub async fn get_wallpaper_handler(State(state): State<AppState>) -> Result<Response, AppError> {
    let filename = state
        .db
        .get_setting(WALLPAPER_FILE_KEY)?
        .ok_or_else(|| AppError::not_found("no custom wallpaper uploaded"))?;

    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err(AppError::internal("corrupted wallpaper filename"));
    }

    let file_path = state.wallpapers.dir().join(&filename);
    let bytes = tokio::fs::read(&file_path)
        .await
        .map_err(|_| AppError::not_found("wallpaper file not found"))?;

    let (_, content_type) = detect_image_format(&bytes)
        .ok_or_else(|| AppError::internal("invalid stored wallpaper format"))?;

    let mut response = (StatusCode::OK, bytes).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, must-revalidate"),
    );
    Ok(response)
}

#[derive(Debug, Serialize)]
pub struct AvatarUploadResponse {
    pub status: &'static str,
    pub avatar_url: &'static str,
    pub content_type: &'static str,
}

pub async fn upload_avatar_handler(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Json<AvatarUploadResponse>, AppError> {
    let mut image_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request(format!("invalid multipart payload: {e}")))?
    {
        if field.file_name().is_none() {
            continue;
        }
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::bad_request(format!("read avatar field: {e}")))?;
        if data.is_empty() || data.len() > MAX_AVATAR_BYTES {
            return Err(AppError::bad_request(
                "avatar size must be between 1 byte and 5 MB",
            ));
        }
        image_bytes = Some(data.to_vec());
        break;
    }

    let bytes = image_bytes.ok_or_else(|| AppError::bad_request("no avatar image provided"))?;
    let (ext, content_type) = detect_image_format(&bytes)
        .ok_or_else(|| AppError::bad_request("avatar must be a valid PNG, JPEG, or WebP image"))?;

    let dir = state.wallpapers.dir();
    tokio::fs::create_dir_all(dir)
        .await
        .map_err(|e| AppError::internal(format!("create media dir: {e}")))?;

    let filename = format!("avatar.{ext}");
    tokio::fs::write(dir.join(&filename), &bytes)
        .await
        .map_err(|e| AppError::internal(format!("write avatar: {e}")))?;

    state.db.set_setting(AVATAR_FILE_KEY, &filename)?;

    let mut appearance = load_appearance(&state.db)?;
    appearance.avatar_url = Some("/api/settings/avatar".to_string());
    save_appearance(&state.db, &appearance)?;

    Ok(Json(AvatarUploadResponse {
        status: "uploaded",
        avatar_url: "/api/settings/avatar",
        content_type,
    }))
}

pub async fn get_avatar_handler(State(state): State<AppState>) -> Result<Response, AppError> {
    let filename = state
        .db
        .get_setting(AVATAR_FILE_KEY)?
        .ok_or_else(|| AppError::not_found("no custom avatar uploaded"))?;

    if filename.contains("..") || filename.contains('/') || filename.contains('\\') {
        return Err(AppError::internal("corrupted avatar filename"));
    }

    let bytes = tokio::fs::read(state.wallpapers.dir().join(&filename))
        .await
        .map_err(|_| AppError::not_found("avatar file not found"))?;

    let (_, content_type) = detect_image_format(&bytes)
        .ok_or_else(|| AppError::internal("invalid stored avatar format"))?;

    let mut response = (StatusCode::OK, bytes).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, must-revalidate"),
    );
    Ok(response)
}
