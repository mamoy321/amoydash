use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use axum::{
    extract::{Path as AxumPath, State},
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::process::Command;

use crate::db::{Database, MountRecord};
use crate::error::AppError;
use crate::state::AppState;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

const ALLOWED_PROVIDERS: &[&str] = &["drive", "onedrive", "dropbox", "s3", "webdav", "sftp"];

#[derive(Debug, Clone, Serialize)]
pub struct MountItem {
    pub name: String,
    pub provider: String,
    pub remote_path: String,
    pub mount_point: String,
    pub mounted: bool,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct MountListResponse {
    pub rclone_available: bool,
    pub fuse_available: bool,
    pub mounts_root: String,
    pub items: Vec<MountItem>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMountRequest {
    pub name: String,
    pub provider: String,
    #[serde(default)]
    pub remote_path: String,
    pub config: HashMap<String, String>,
    #[serde(default = "default_true")]
    pub auto_mount: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Serialize)]
pub struct MountActionResponse {
    pub status: &'static str,
    pub name: String,
    pub mount_point: String,
    pub mounted: bool,
}

pub trait MountRunner: Send + Sync {
    fn rclone_available(&self) -> BoxFuture<'_, bool>;
    fn fuse_available(&self) -> BoxFuture<'_, bool>;
    fn obscure_password<'a>(&'a self, raw: &'a str) -> BoxFuture<'a, Result<String, AppError>>;
    fn mount_remote<'a>(
        &'a self,
        config_path: &'a Path,
        remote_spec: &'a str,
        mount_point: &'a Path,
    ) -> BoxFuture<'a, Result<(), AppError>>;
    fn unmount_path<'a>(&'a self, mount_point: &'a Path) -> BoxFuture<'a, Result<(), AppError>>;
    fn active_mount_points(&self) -> BoxFuture<'_, HashSet<String>>;
}

pub struct RcloneMountRunner;

impl RcloneMountRunner {
    pub fn new() -> Arc<dyn MountRunner> {
        Arc::new(Self)
    }
}

impl MountRunner for RcloneMountRunner {
    fn rclone_available(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            Command::new("rclone")
                .arg("version")
                .output()
                .await
                .map(|o| o.status.success())
                .unwrap_or(false)
        })
    }

    fn fuse_available(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            if Path::new("/dev/fuse").exists() {
                return true;
            }
            Command::new("fusermount3")
                .arg("-V")
                .output()
                .await
                .map(|o| o.status.success())
                .unwrap_or(false)
        })
    }

    fn obscure_password<'a>(&'a self, raw: &'a str) -> BoxFuture<'a, Result<String, AppError>> {
        Box::pin(async move {
            let output = Command::new("rclone")
                .arg("obscure")
                .arg(raw)
                .output()
                .await
                .map_err(|e| {
                    AppError::service_unavailable(format!("rclone not installed or failed: {e}"))
                })?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                return Err(AppError::internal(format!("rclone obscure failed: {stderr}")));
            }

            Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
        })
    }

    fn mount_remote<'a>(
        &'a self,
        config_path: &'a Path,
        remote_spec: &'a str,
        mount_point: &'a Path,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let output = Command::new("rclone")
                .arg("mount")
                .arg(remote_spec)
                .arg(mount_point)
                .args([
                    "--config",
                    &config_path.to_string_lossy(),
                    "--vfs-cache-mode",
                    "writes",
                    "--daemon",
                ])
                .output()
                .await
                .map_err(|e| {
                    AppError::service_unavailable(format!(
                        "failed to start rclone mount (install rclone and fuse3): {e}"
                    ))
                })?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let msg = if stderr.is_empty() {
                    "rclone mount failed".to_string()
                } else {
                    format!("rclone mount failed: {stderr}")
                };
                return Err(AppError::bad_request(msg));
            }

            Ok(())
        })
    }

    fn unmount_path<'a>(&'a self, mount_point: &'a Path) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            for bin in ["fusermount3", "fusermount"] {
                if let Ok(out) = Command::new(bin).arg("-u").arg(mount_point).output().await {
                    if out.status.success() {
                        return Ok(());
                    }
                }
            }

            let out = Command::new("umount")
                .arg(mount_point)
                .output()
                .await
                .map_err(|e| AppError::internal(format!("unmount command failed: {e}")))?;

            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                return Err(AppError::bad_request(format!("unmount failed: {stderr}")));
            }

            Ok(())
        })
    }

    fn active_mount_points(&self) -> BoxFuture<'_, HashSet<String>> {
        Box::pin(async move {
            std::fs::read_to_string("/proc/mounts")
                .map(|c| parse_proc_mounts(&c))
                .unwrap_or_default()
        })
    }
}

pub fn parse_proc_mounts(content: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let _device = parts.next();
        if let Some(mount_point) = parts.next() {
            set.insert(mount_point.replace("\\040", " "));
        }
    }
    set
}

pub fn validate_mount_name(name: &str) -> Result<&str, AppError> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 48 {
        return Err(AppError::bad_request("invalid mount name"));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(AppError::bad_request(
            "mount name may only contain lowercase letters, numbers, hyphens, and underscores",
        ));
    }
    Ok(trimmed)
}

pub fn validate_provider(provider: &str) -> Result<&'static str, AppError> {
    let normalized = provider.trim().to_ascii_lowercase();
    ALLOWED_PROVIDERS
        .iter()
        .copied()
        .find(|p| *p == normalized)
        .ok_or_else(|| AppError::bad_request("unsupported cloud provider"))
}

pub fn validate_remote_subpath(subpath: &str) -> Result<String, AppError> {
    let trimmed = subpath.trim().trim_start_matches('/');
    if trimmed.len() > 512 {
        return Err(AppError::bad_request("remote_path is too long"));
    }
    if trimmed.contains("..")
        || trimmed.contains('\0')
        || trimmed.contains('\n')
        || trimmed.contains('\r')
    {
        return Err(AppError::bad_request("unsafe remote_path"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_config_entries(config: &HashMap<String, String>) -> Result<(), AppError> {
    if config.is_empty() || config.len() > 32 {
        return Err(AppError::bad_request("invalid mount configuration fields"));
    }

    for (k, v) in config {
        if k.is_empty()
            || k.len() > 64
            || !k
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(AppError::bad_request(format!("invalid config key: {k}")));
        }
        if v.len() > 8192 || v.contains('\n') || v.contains('\r') || v.contains('\0') {
            return Err(AppError::bad_request(format!(
                "invalid value for config key: {k}"
            )));
        }
    }
    Ok(())
}

pub fn build_rclone_conf(records: &[MountRecord]) -> Result<String, AppError> {
    let mut conf = String::new();
    for rec in records {
        let map: HashMap<String, String> = serde_json::from_str(&rec.config_json)
            .map_err(|e| AppError::internal(format!("parse stored mount config: {e}")))?;

        conf.push_str(&format!("[{}]\n", rec.name));
        conf.push_str(&format!("type = {}\n", rec.provider));

        let mut pairs: Vec<(&String, &String)> = map.iter().collect();
        pairs.sort_by(|a, b| a.0.cmp(b.0));
        for (k, v) in pairs {
            if !v.is_empty() {
                conf.push_str(&format!("{k} = {v}\n"));
            }
        }
        conf.push('\n');
    }
    Ok(conf)
}

#[derive(Clone)]
pub struct MountManager {
    mounts_root: PathBuf,
    config_path: PathBuf,
    runner: Arc<dyn MountRunner>,
}

impl MountManager {
    pub fn from_env(runner: Arc<dyn MountRunner>) -> Self {
        let mounts_root = std::env::var("AMOYDASH_MOUNTS_DIR")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                #[cfg(unix)]
                {
                    PathBuf::from("/mnt/amoydash")
                }
                #[cfg(not(unix))]
                {
                    std::env::temp_dir().join("amoydash-mounts")
                }
            });

        let config_path = Database::default_db_path()
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("rclone.conf");

        Self::new(mounts_root, config_path, runner)
    }

    pub fn new(mounts_root: PathBuf, config_path: PathBuf, runner: Arc<dyn MountRunner>) -> Self {
        Self {
            mounts_root,
            config_path,
            runner,
        }
    }

    pub fn mounts_root(&self) -> &Path {
        &self.mounts_root
    }

    fn sync_rclone_conf(&self, db: &Database) -> Result<(), AppError> {
        let records = db.list_mounts()?;
        let content = build_rclone_conf(&records)?;
        if let Some(parent) = self.config_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| AppError::internal(format!("create rclone config dir: {e}")))?;
            }
        }
        std::fs::write(&self.config_path, content)
            .map_err(|e| AppError::internal(format!("write rclone.conf: {e}")))?;
        enforce_strict_conf_permissions(&self.config_path);
        Ok(())
    }

    pub async fn list(&self, db: &Database) -> Result<MountListResponse, AppError> {
        let (rclone_available, fuse_available, active) = tokio::join!(
            self.runner.rclone_available(),
            self.runner.fuse_available(),
            self.runner.active_mount_points()
        );

        let records = db.list_mounts()?;
        let items = records
            .into_iter()
            .map(|r| {
                let normalized = r.mount_point.replace('\\', "/");
                let mounted = active.contains(&r.mount_point) || active.contains(&normalized);
                MountItem {
                    name: r.name,
                    provider: r.provider,
                    remote_path: r.remote_path,
                    mount_point: r.mount_point,
                    mounted,
                    created_at: r.created_at,
                }
            })
            .collect();

        Ok(MountListResponse {
            rclone_available,
            fuse_available,
            mounts_root: self.mounts_root.to_string_lossy().to_string(),
            items,
        })
    }

    pub async fn create(
        &self,
        db: &Database,
        req: CreateMountRequest,
    ) -> Result<MountActionResponse, AppError> {
        let name = validate_mount_name(&req.name)?.to_string();
        let provider = validate_provider(&req.provider)?.to_string();
        let remote_path = validate_remote_subpath(&req.remote_path)?;
        validate_config_entries(&req.config)?;

        let mut prepared = req.config.clone();
        if matches!(provider.as_str(), "webdav" | "sftp") {
            if let Some(raw_pass) = prepared.get("pass").cloned() {
                if !raw_pass.is_empty() {
                    let obscured = self.runner.obscure_password(&raw_pass).await?;
                    prepared.insert("pass".to_string(), obscured);
                }
            }
        }

        let mount_dir = self.mounts_root.join(&name);
        std::fs::create_dir_all(&mount_dir)
            .map_err(|e| AppError::internal(format!("create mount directory: {e}")))?;

        let config_json = serde_json::to_string(&prepared)
            .map_err(|e| AppError::internal(format!("serialize mount config: {e}")))?;

        let record = MountRecord {
            name: name.clone(),
            provider,
            remote_path: remote_path.clone(),
            mount_point: mount_dir.to_string_lossy().to_string(),
            config_json,
            created_at: Utc::now().timestamp(),
        };

        db.upsert_mount(&record)?;
        self.sync_rclone_conf(db)?;

        let mut mounted = false;
        if req.auto_mount {
            let spec = format!("{name}:{remote_path}");
            self.runner
                .mount_remote(&self.config_path, &spec, &mount_dir)
                .await?;
            mounted = true;
        }

        Ok(MountActionResponse {
            status: if mounted { "mounted" } else { "created" },
            name,
            mount_point: record.mount_point,
            mounted,
        })
    }

    pub async fn mount_existing(
        &self,
        db: &Database,
        name: &str,
    ) -> Result<MountActionResponse, AppError> {
        let clean_name = validate_mount_name(name)?;
        let record = db
            .get_mount(clean_name)?
            .ok_or_else(|| AppError::not_found("mount configuration not found"))?;

        self.sync_rclone_conf(db)?;
        let mount_dir = PathBuf::from(&record.mount_point);
        std::fs::create_dir_all(&mount_dir)
            .map_err(|e| AppError::internal(format!("create mount directory: {e}")))?;

        let spec = format!("{}:{}", record.name, record.remote_path);
        self.runner
            .mount_remote(&self.config_path, &spec, &mount_dir)
            .await?;

        Ok(MountActionResponse {
            status: "mounted",
            name: record.name,
            mount_point: record.mount_point,
            mounted: true,
        })
    }

    pub async fn unmount_existing(
        &self,
        db: &Database,
        name: &str,
    ) -> Result<MountActionResponse, AppError> {
        let clean_name = validate_mount_name(name)?;
        let record = db
            .get_mount(clean_name)?
            .ok_or_else(|| AppError::not_found("mount configuration not found"))?;

        let mount_dir = PathBuf::from(&record.mount_point);
        self.runner.unmount_path(&mount_dir).await?;

        Ok(MountActionResponse {
            status: "unmounted",
            name: record.name,
            mount_point: record.mount_point,
            mounted: false,
        })
    }

    pub async fn remove(&self, db: &Database, name: &str) -> Result<MountActionResponse, AppError> {
        let clean_name = validate_mount_name(name)?;
        let record = db
            .get_mount(clean_name)?
            .ok_or_else(|| AppError::not_found("mount configuration not found"))?;

        let active = self.runner.active_mount_points().await;
        let normalized = record.mount_point.replace('\\', "/");
        if active.contains(&record.mount_point) || active.contains(&normalized) {
            let _ = self.runner.unmount_path(Path::new(&record.mount_point)).await;
        }

        db.delete_mount(clean_name)?;
        self.sync_rclone_conf(db)?;
        let _ = std::fs::remove_dir(&record.mount_point);

        Ok(MountActionResponse {
            status: "removed",
            name: record.name,
            mount_point: record.mount_point,
            mounted: false,
        })
    }
}

#[cfg(unix)]
fn enforce_strict_conf_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(metadata) = std::fs::metadata(path) {
        let mut perms = metadata.permissions();
        perms.set_mode(0o600);
        let _ = std::fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn enforce_strict_conf_permissions(_path: &Path) {}

pub async fn list_mounts_handler(
    State(state): State<AppState>,
) -> Result<Json<MountListResponse>, AppError> {
    let res = state.mounts.list(&state.db).await?;
    Ok(Json(res))
}

pub async fn create_mount_handler(
    State(state): State<AppState>,
    Json(payload): Json<CreateMountRequest>,
) -> Result<Json<MountActionResponse>, AppError> {
    let res = state.mounts.create(&state.db, payload).await?;
    Ok(Json(res))
}

pub async fn mount_existing_handler(
    State(state): State<AppState>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<MountActionResponse>, AppError> {
    let res = state.mounts.mount_existing(&state.db, &name).await?;
    Ok(Json(res))
}

pub async fn unmount_existing_handler(
    State(state): State<AppState>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<MountActionResponse>, AppError> {
    let res = state.mounts.unmount_existing(&state.db, &name).await?;
    Ok(Json(res))
}

pub async fn delete_mount_handler(
    State(state): State<AppState>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<MountActionResponse>, AppError> {
    let res = state.mounts.remove(&state.db, &name).await?;
    Ok(Json(res))
}
