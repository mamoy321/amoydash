use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use axum::{
    extract::{Multipart, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::state::AppState;

pub const MAX_UPLOAD_BYTES: usize = 100 * 1024 * 1024;
pub const MAX_TEXT_FILE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    #[serde(rename = "type")]
    pub entry_type: String,
    pub size: u64,
    pub modified: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FileContentResponse {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct SaveFileContentRequest {
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct RenameFileRequest {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Deserialize)]
pub struct PathQuery {
    pub path: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RequiredPathQuery {
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct FileActionResponse {
    pub status: &'static str,
    pub path: String,
}

#[derive(Debug, Serialize)]
pub struct UploadResponse {
    pub status: &'static str,
    pub uploaded: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct FileRootsResponse {
    pub roots: Vec<String>,
}

#[derive(Clone)]
pub struct FileManager {
    allowed_roots: Vec<PathBuf>,
}

impl FileManager {
    pub fn from_env() -> Self {
        if let Ok(raw) = std::env::var("AMOYDASH_FILE_ROOTS") {
            let roots: Vec<PathBuf> = raw
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from)
                .collect();
            if !roots.is_empty() {
                return Self::new(roots);
            }
        }

        #[cfg(unix)]
        let defaults = vec![
            PathBuf::from("/opt"),
            PathBuf::from("/home"),
            PathBuf::from("/var/lib/docker/volumes"),
            PathBuf::from("/mnt/amoydash"),
        ];

        #[cfg(not(unix))]
        let defaults = vec![std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))];

        Self::new(defaults)
    }

    pub fn new(roots: Vec<PathBuf>) -> Self {
        Self {
            allowed_roots: roots,
        }
    }

    pub fn default_root(&self) -> Option<PathBuf> {
        self.allowed_roots
            .iter()
            .find(|p| p.exists())
            .cloned()
            .or_else(|| self.allowed_roots.first().cloned())
    }

    pub fn roots_display(&self) -> Vec<String> {
        self.allowed_roots
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect()
    }

    fn canonical_roots(&self) -> Vec<PathBuf> {
        self.allowed_roots
            .iter()
            .filter_map(|root| std::fs::canonicalize(root).ok())
            .collect()
    }

    pub fn sanitize_existing(&self, raw_path: &str) -> Result<PathBuf, AppError> {
        validate_raw_path(raw_path)?;
        let candidate = PathBuf::from(raw_path.trim());
        let canonical = std::fs::canonicalize(&candidate)
            .map_err(|_| AppError::not_found("path not found"))?;

        let roots = self.canonical_roots();
        if !roots.iter().any(|root| canonical.starts_with(root)) {
            return Err(AppError::bad_request("path outside allowed directories"));
        }

        Ok(canonical)
    }

    pub fn sanitize_new_target(&self, raw_path: &str) -> Result<PathBuf, AppError> {
        validate_raw_path(raw_path)?;
        let candidate = PathBuf::from(raw_path.trim());
        let file_name = candidate
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AppError::bad_request("invalid target name"))?;
        validate_entry_name(file_name)?;

        let parent = candidate
            .parent()
            .ok_or_else(|| AppError::bad_request("invalid parent directory"))?;
        let canonical_parent = std::fs::canonicalize(parent)
            .map_err(|_| AppError::not_found("parent directory not found"))?;

        let roots = self.canonical_roots();
        if !roots.iter().any(|root| canonical_parent.starts_with(root)) {
            return Err(AppError::bad_request("path outside allowed directories"));
        }

        let target = canonical_parent.join(file_name);
        if let Ok(meta) = std::fs::symlink_metadata(&target) {
            if meta.file_type().is_symlink() {
                return Err(AppError::bad_request("symlink target is not allowed"));
            }
        }

        Ok(target)
    }

    pub fn is_allowed_root(&self, canonical_path: &Path) -> bool {
        self.canonical_roots()
            .iter()
            .any(|root| root == canonical_path)
    }
}

pub fn validate_raw_path(raw: &str) -> Result<(), AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 4096 {
        return Err(AppError::bad_request("invalid path"));
    }
    if trimmed.contains('\0') {
        return Err(AppError::bad_request("null byte in path is not allowed"));
    }

    let path = Path::new(trimmed);
    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(AppError::bad_request("path traversal is not allowed"));
        }
    }

    Ok(())
}

pub fn validate_entry_name(name: &str) -> Result<&str, AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 255 {
        return Err(AppError::bad_request("invalid file name"));
    }
    if trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains('\0')
    {
        return Err(AppError::bad_request("unsafe file name"));
    }
    Ok(trimmed)
}

pub async fn list_file_roots_handler(State(state): State<AppState>) -> Json<FileRootsResponse> {
    Json(FileRootsResponse {
        roots: state.files.roots_display(),
    })
}

pub async fn list_files_handler(
    State(state): State<AppState>,
    Query(query): Query<PathQuery>,
) -> Result<Json<Vec<FileEntry>>, AppError> {
    let raw_path = match query.path {
        Some(p) if !p.trim().is_empty() => p,
        _ => state
            .files
            .default_root()
            .ok_or_else(|| AppError::bad_request("no allowed root configured"))?
            .to_string_lossy()
            .to_string(),
    };

    let dir_path = state.files.sanitize_existing(&raw_path)?;
    if !dir_path.is_dir() {
        return Err(AppError::bad_request("path is not a directory"));
    }

    let read_dir = std::fs::read_dir(&dir_path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::forbidden(format!(
                "permission denied reading {} (check folder group permissions for user amoydash)",
                dir_path.display()
            ))
        } else {
            AppError::internal(format!("read directory: {e}"))
        }
    })?;

    let mut entries = Vec::new();
    for item in read_dir {
        let Ok(entry) = item else {
            continue;
        };
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let name = entry.file_name().to_string_lossy().to_string();
        let entry_type = if metadata.is_dir() {
            "directory".to_string()
        } else {
            "file".to_string()
        };
        let size = metadata.len();
        let modified = metadata
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        entries.push(FileEntry {
            name,
            entry_type,
            size,
            modified,
        });
    }

    entries.sort_by(|a, b| {
        b.entry_type
            .cmp(&a.entry_type)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(Json(entries))
}

pub async fn download_file_handler(
    State(state): State<AppState>,
    Query(query): Query<RequiredPathQuery>,
) -> Result<Response, AppError> {
    let file_path = state.files.sanitize_existing(&query.path)?;
    if !file_path.is_file() {
        return Err(AppError::bad_request("path is not a regular file"));
    }

    let bytes = tokio::fs::read(&file_path).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::forbidden("permission denied reading file")
        } else {
            AppError::internal(format!("read file: {e}"))
        }
    })?;

    let filename = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("download")
        .replace('"', "_");

    let disposition = format!("attachment; filename=\"{filename}\"");
    let mut response = (StatusCode::OK, bytes).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    if let Ok(val) = HeaderValue::from_str(&disposition) {
        response.headers_mut().insert(header::CONTENT_DISPOSITION, val);
    }

    Ok(response)
}

pub async fn upload_file_handler(
    State(state): State<AppState>,
    Query(query): Query<RequiredPathQuery>,
    mut multipart: Multipart,
) -> Result<Json<UploadResponse>, AppError> {
    let target_dir = state.files.sanitize_existing(&query.path)?;
    if !target_dir.is_dir() {
        return Err(AppError::bad_request("upload destination is not a directory"));
    }

    let mut uploaded = Vec::new();
    let mut total_bytes: usize = 0;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request(format!("invalid multipart payload: {e}")))?
    {
        let Some(raw_name) = field.file_name().map(str::to_string) else {
            continue;
        };
        let safe_name = validate_entry_name(&raw_name)?;
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::bad_request(format!("read upload field: {e}")))?;

        total_bytes = total_bytes.saturating_add(data.len());
        if total_bytes > MAX_UPLOAD_BYTES {
            return Err(AppError::bad_request("upload exceeds 100 MB limit"));
        }

        let dest_path = target_dir.join(safe_name);
        if let Ok(meta) = std::fs::symlink_metadata(&dest_path) {
            if meta.file_type().is_symlink() {
                return Err(AppError::bad_request("cannot overwrite symlink"));
            }
        }

        tokio::fs::write(&dest_path, &data)
            .await
            .map_err(|e| AppError::internal(format!("write uploaded file: {e}")))?;

        uploaded.push(safe_name.to_string());
    }

    if uploaded.is_empty() {
        return Err(AppError::bad_request("no files provided in upload"));
    }

    Ok(Json(UploadResponse {
        status: "uploaded",
        uploaded,
    }))
}

pub async fn delete_file_handler(
    State(state): State<AppState>,
    Query(query): Query<RequiredPathQuery>,
) -> Result<Json<FileActionResponse>, AppError> {
    let target_path = state.files.sanitize_existing(&query.path)?;
    if state.files.is_allowed_root(&target_path) {
        return Err(AppError::bad_request("cannot delete root directory"));
    }

    if target_path.is_dir() {
        tokio::fs::remove_dir_all(&target_path)
            .await
            .map_err(|e| AppError::internal(format!("remove directory: {e}")))?;
    } else {
        tokio::fs::remove_file(&target_path)
            .await
            .map_err(|e| AppError::internal(format!("remove file: {e}")))?;
    }

    Ok(Json(FileActionResponse {
        status: "deleted",
        path: target_path.to_string_lossy().to_string(),
    }))
}

pub async fn mkdir_handler(
    State(state): State<AppState>,
    Query(query): Query<RequiredPathQuery>,
) -> Result<Json<FileActionResponse>, AppError> {
    let target_path = state.files.sanitize_new_target(&query.path)?;
    if target_path.exists() {
        return Err(AppError::bad_request("path already exists"));
    }

    tokio::fs::create_dir(&target_path)
        .await
        .map_err(|e| AppError::internal(format!("create directory: {e}")))?;

    Ok(Json(FileActionResponse {
        status: "created",
        path: target_path.to_string_lossy().to_string(),
    }))
}

pub async fn read_file_content_handler(
    State(state): State<AppState>,
    Query(query): Query<RequiredPathQuery>,
) -> Result<Json<FileContentResponse>, AppError> {
    let file_path = state.files.sanitize_existing(&query.path)?;
    if !file_path.is_file() {
        return Err(AppError::bad_request("path is not a regular file"));
    }

    let meta = tokio::fs::metadata(&file_path)
        .await
        .map_err(|e| AppError::internal(format!("read file metadata: {e}")))?;
    if meta.len() as usize > MAX_TEXT_FILE_BYTES {
        return Err(AppError::bad_request("file exceeds 2 MB preview limit"));
    }

    let bytes = tokio::fs::read(&file_path).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            AppError::forbidden("permission denied reading file")
        } else {
            AppError::internal(format!("read file: {e}"))
        }
    })?;
    let content = String::from_utf8(bytes)
        .map_err(|_| AppError::bad_request("file is not valid UTF-8 text"))?;

    Ok(Json(FileContentResponse {
        path: file_path.to_string_lossy().to_string(),
        content,
    }))
}

pub async fn save_file_content_handler(
    State(state): State<AppState>,
    Query(query): Query<RequiredPathQuery>,
    Json(payload): Json<SaveFileContentRequest>,
) -> Result<Json<FileActionResponse>, AppError> {
    if payload.content.len() > MAX_TEXT_FILE_BYTES {
        return Err(AppError::bad_request("content exceeds 2 MB limit"));
    }

    let target_path = state.files.sanitize_new_target(&query.path)?;
    if target_path.is_dir() {
        return Err(AppError::bad_request("cannot overwrite a directory"));
    }

    tokio::fs::write(&target_path, payload.content.as_bytes())
        .await
        .map_err(|e| AppError::internal(format!("write file: {e}")))?;

    Ok(Json(FileActionResponse {
        status: "saved",
        path: target_path.to_string_lossy().to_string(),
    }))
}

pub async fn rename_file_handler(
    State(state): State<AppState>,
    Json(payload): Json<RenameFileRequest>,
) -> Result<Json<FileActionResponse>, AppError> {
    let source = state.files.sanitize_existing(&payload.from)?;
    if state.files.is_allowed_root(&source) {
        return Err(AppError::bad_request("cannot move or rename root directory"));
    }

    let destination = state.files.sanitize_new_target(&payload.to)?;
    if destination.exists() {
        return Err(AppError::bad_request("destination already exists"));
    }

    tokio::fs::rename(&source, &destination)
        .await
        .map_err(|e| AppError::internal(format!("rename path: {e}")))?;

    Ok(Json(FileActionResponse {
        status: "renamed",
        path: destination.to_string_lossy().to_string(),
    }))
}
