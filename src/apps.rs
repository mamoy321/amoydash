use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use axum::{
    extract::{Path as AxumPath, Query, State},
    Json,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

use crate::db::{Database, ExternalAppTemplateRecord};
use crate::error::AppError;
use crate::state::AppState;

const EMBEDDED_TEMPLATES_JSON: &str = include_str!("../assets/templates.json");
const MAX_COMPOSE_YAML_BYTES: usize = 256 * 1024;
const APP_STORES_SETTING_KEY: &str = "app_store_sources";
const MAX_EXTERNAL_STORES: usize = 12;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PortMapping {
    pub host: u16,
    pub container: u16,
    #[serde(default = "default_tcp")]
    pub protocol: String,
}

fn default_tcp() -> String {
    "tcp".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VolumeMapping {
    pub source: String,
    pub target: String,
}

fn default_builtin_source() -> String {
    "Built-in".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppTemplate {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    pub description: String,
    pub compose_url: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default = "default_builtin_source")]
    pub source: String,
    #[serde(default)]
    pub default_vars: HashMap<String, String>,
    #[serde(skip_serializing)]
    pub compose_yaml: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppTemplateDetail {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub compose_url: String,
    pub icon_url: Option<String>,
    pub source: String,
    pub default_vars: HashMap<String, String>,
    pub image: String,
    pub ports: Vec<String>,
    pub volumes: Vec<String>,
    pub restart_policy: String,
    pub compose_yaml: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppStoreSource {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default = "default_true_flag")]
    pub enabled: bool,
    #[serde(default)]
    pub builtin: bool,
    #[serde(default)]
    pub last_synced_at: Option<i64>,
    #[serde(default)]
    pub app_count: usize,
}

fn default_true_flag() -> bool {
    true
}

#[derive(Debug, Deserialize)]
pub struct AddAppStoreRequest {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Serialize)]
pub struct SyncAppStoresResponse {
    pub synced_stores: usize,
    pub total_external_apps: usize,
    pub warnings: Vec<String>,
    pub stores: Vec<AppStoreSource>,
}

#[derive(Debug, Deserialize)]
pub struct InstallAppRequest {
    pub id: String,
    #[serde(default)]
    pub stack_name: Option<String>,
    #[serde(default)]
    pub variables: HashMap<String, String>,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub ports: Option<Vec<PortMapping>>,
    #[serde(default)]
    pub volumes: Option<Vec<VolumeMapping>>,
    #[serde(default)]
    pub network: Option<String>,
    #[serde(default)]
    pub restart_policy: Option<String>,
    #[serde(default)]
    pub compose_yaml: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CustomAppRequest {
    pub name: String,
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default)]
    pub ports: Vec<PortMapping>,
    #[serde(default)]
    pub volumes: Vec<VolumeMapping>,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default)]
    pub network: Option<String>,
    #[serde(default)]
    pub restart_policy: Option<String>,
    #[serde(default)]
    pub compose_yaml: Option<String>,
    #[serde(default)]
    pub variables: HashMap<String, String>,
}

#[derive(Debug, Serialize)]
pub struct InstallAppResponse {
    pub success: bool,
    pub name: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InstallQuery {
    #[serde(rename = "async")]
    pub is_async: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallJob {
    pub id: String,
    pub name: String,
    pub path: String,
    pub status: String,
    pub log: String,
    pub error: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct StackInfo {
    pub name: String,
    pub path: String,
    pub modified: i64,
    pub compose_yaml: String,
}

#[derive(Debug, Serialize)]
pub struct StackRemoveResponse {
    pub status: &'static str,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StackImageStatus {
    pub image: String,
    pub status: String,
    pub local_digest: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StackUpdateCheckResult {
    pub name: String,
    pub status: String,
    pub images: Vec<StackImageStatus>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct UpdateStackRequest {
    #[serde(default)]
    pub prune: bool,
}

pub type LogLineCallback = Box<dyn FnMut(String) + Send>;

pub trait ComposeRunner: Send + Sync {
    fn compose_up<'a>(&'a self, stack_dir: &'a Path) -> BoxFuture<'a, Result<(), AppError>>;
    fn compose_up_streaming<'a>(
        &'a self,
        stack_dir: &'a Path,
        mut on_line: LogLineCallback,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            on_line("Starting docker compose up -d...".to_string());
            self.compose_up(stack_dir).await?;
            on_line("Container started.".to_string());
            Ok(())
        })
    }
    fn compose_update_streaming<'a>(
        &'a self,
        stack_dir: &'a Path,
        prune: bool,
        mut on_line: LogLineCallback,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            on_line("Pulling latest images...".to_string());
            self.compose_up(stack_dir).await?;
            if prune {
                on_line("Pruning unused images...".to_string());
            }
            on_line("Stack updated.".to_string());
            Ok(())
        })
    }
    fn compose_down<'a>(&'a self, stack_dir: &'a Path) -> BoxFuture<'a, Result<(), AppError>>;
}

pub struct DockerComposeRunner;

impl DockerComposeRunner {
    pub fn new() -> Arc<dyn ComposeRunner> {
        Arc::new(Self)
    }
}

async fn probe_compose_binary() -> Option<(&'static str, bool)> {
    for bin in [
        "docker",
        "/usr/bin/docker",
        "/usr/local/bin/docker",
        "/snap/bin/docker",
    ] {
        if let Ok(out) = Command::new(bin).args(["compose", "version"]).output().await {
            if out.status.success() {
                return Some((bin, true));
            }
        }
    }

    for bin in [
        "docker-compose",
        "/usr/bin/docker-compose",
        "/usr/local/bin/docker-compose",
        "/snap/bin/docker-compose",
    ] {
        if let Ok(out) = Command::new(bin).arg("--version").output().await {
            if out.status.success() {
                return Some((bin, false));
            }
        }
    }

    None
}

async fn run_compose(stack_dir: &Path, args: &[&str]) -> Result<(), AppError> {
    let (bin, is_v2_plugin) = probe_compose_binary().await.ok_or_else(|| {
        AppError::service_unavailable(
            "docker compose not found on VPS (run: sudo apt install -y docker.io docker-compose-v2)",
        )
    })?;

    let mut cmd = Command::new(bin);
    if is_v2_plugin {
        cmd.arg("compose");
    }
    let output = cmd
        .args(args)
        .current_dir(stack_dir)
        .output()
        .await
        .map_err(|e| AppError::service_unavailable(format!("failed to execute {bin}: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let msg = if stderr.is_empty() {
            format!("docker compose {} failed", args.join(" "))
        } else {
            stderr
        };
        return Err(AppError::bad_request(msg));
    }

    Ok(())
}

impl ComposeRunner for DockerComposeRunner {
    fn compose_up<'a>(&'a self, stack_dir: &'a Path) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move { run_compose(stack_dir, &["up", "-d"]).await })
    }

    fn compose_up_streaming<'a>(
        &'a self,
        stack_dir: &'a Path,
        mut on_line: LogLineCallback,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let (bin, is_v2_plugin) = probe_compose_binary().await.ok_or_else(|| {
                AppError::service_unavailable(
                    "docker compose not found on VPS (run: sudo apt install -y docker.io docker-compose-v2)",
                )
            })?;

            let mut cmd = Command::new(bin);
            if is_v2_plugin {
                cmd.args(["compose", "--progress=plain", "up", "-d"]);
            } else {
                cmd.args(["up", "-d"]);
            }
            cmd.current_dir(stack_dir)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());

            let mut child = cmd.spawn().map_err(|e| {
                AppError::service_unavailable(format!("failed to execute {bin}: {e}"))
            })?;

            let stdout = child.stdout.take();
            let stderr = child.stderr.take();
            let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(64);

            if let Some(out) = stdout {
                let tx_out = tx.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(out).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        if tx_out.send(line).await.is_err() {
                            break;
                        }
                    }
                });
            }
            if let Some(err) = stderr {
                let tx_err = tx.clone();
                tokio::spawn(async move {
                    let mut lines = BufReader::new(err).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        if tx_err.send(line).await.is_err() {
                            break;
                        }
                    }
                });
            }
            drop(tx);

            let mut last_lines: Vec<String> = Vec::new();
            while let Some(line) = rx.recv().await {
                if !line.trim().is_empty() {
                    if last_lines.len() >= 10 {
                        last_lines.remove(0);
                    }
                    last_lines.push(line.clone());
                }
                on_line(line);
            }

            let status = child
                .wait()
                .await
                .map_err(|e| AppError::internal(format!("wait docker compose: {e}")))?;
            if !status.success() {
                let msg = if last_lines.is_empty() {
                    "docker compose up failed".to_string()
                } else {
                    last_lines.join(" | ")
                };
                return Err(AppError::bad_request(msg));
            }
            Ok(())
        })
    }

    fn compose_update_streaming<'a>(
        &'a self,
        stack_dir: &'a Path,
        prune: bool,
        mut on_line: LogLineCallback,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let (bin, is_v2_plugin) = probe_compose_binary().await.ok_or_else(|| {
                AppError::service_unavailable(
                    "docker compose not found on VPS (run: sudo apt install -y docker.io docker-compose-v2)",
                )
            })?;

            on_line("Pulling latest container images...".to_string());
            let pull_args: Vec<&str> = if is_v2_plugin {
                vec!["compose", "--progress=plain", "pull"]
            } else {
                vec!["pull"]
            };
            run_streaming_process(bin, &pull_args, stack_dir, &mut on_line, "docker compose pull failed").await?;

            on_line("Recreating stack containers...".to_string());
            let up_args: Vec<&str> = if is_v2_plugin {
                vec!["compose", "--progress=plain", "up", "-d", "--remove-orphans"]
            } else {
                vec!["up", "-d", "--remove-orphans"]
            };
            run_streaming_process(bin, &up_args, stack_dir, &mut on_line, "docker compose up failed").await?;

            if prune {
                on_line("Pruning unused Docker images...".to_string());
                if let Some(docker_bin) = probe_docker_binary().await {
                    let _ = run_streaming_process(
                        docker_bin,
                        &["image", "prune", "-f"],
                        stack_dir,
                        &mut on_line,
                        "docker image prune failed",
                    )
                    .await;
                }
            }

            Ok(())
        })
    }

    fn compose_down<'a>(&'a self, stack_dir: &'a Path) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move { run_compose(stack_dir, &["down"]).await })
    }
}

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

async fn run_streaming_process(
    bin: &str,
    args: &[&str],
    cwd: &Path,
    on_line: &mut LogLineCallback,
    fallback_err: &str,
) -> Result<(), AppError> {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .current_dir(cwd)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| AppError::service_unavailable(format!("failed to execute {bin}: {e}")))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(64);

    if let Some(out) = stdout {
        let tx_out = tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if tx_out.send(line).await.is_err() {
                    break;
                }
            }
        });
    }
    if let Some(err) = stderr {
        let tx_err = tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(err).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if tx_err.send(line).await.is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);

    let mut last_lines: Vec<String> = Vec::new();
    while let Some(line) = rx.recv().await {
        if !line.trim().is_empty() {
            if last_lines.len() >= 10 {
                last_lines.remove(0);
            }
            last_lines.push(line.clone());
        }
        on_line(line);
    }

    let status = child
        .wait()
        .await
        .map_err(|e| AppError::internal(format!("wait {bin}: {e}")))?;
    if !status.success() {
        let msg = if last_lines.is_empty() {
            fallback_err.to_string()
        } else {
            last_lines.join(" | ")
        };
        return Err(AppError::bad_request(msg));
    }
    Ok(())
}

#[derive(Clone)]
pub struct AppStore {
    templates: Arc<Vec<AppTemplate>>,
    stacks_dir: PathBuf,
    runner: Arc<dyn ComposeRunner>,
    jobs: Arc<Mutex<Vec<InstallJob>>>,
}

impl AppStore {
    pub fn new(runner: Arc<dyn ComposeRunner>) -> Self {
        let stacks_dir = std::env::var("AMOYDASH_STACKS_DIR")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/opt/amoydash/stacks"));

        Self::with_stacks_dir(stacks_dir, runner)
    }

    pub fn with_stacks_dir(stacks_dir: PathBuf, runner: Arc<dyn ComposeRunner>) -> Self {
        let templates: Vec<AppTemplate> =
            serde_json::from_str(EMBEDDED_TEMPLATES_JSON).expect("valid embedded templates.json");
        Self {
            templates: Arc::new(templates),
            stacks_dir,
            runner,
            jobs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn list(&self) -> Vec<AppTemplate> {
        (*self.templates).clone()
    }

    pub fn list_with_db(&self, db: &Database) -> Vec<AppTemplate> {
        let mut out = self.list();
        let mut seen: std::collections::HashSet<String> =
            out.iter().map(|t| t.id.clone()).collect();
        if let Ok(external) = db.list_external_app_templates() {
            for rec in external {
                if seen.insert(rec.id.clone()) {
                    out.push(external_record_to_template(rec));
                }
            }
        }
        out
    }

    pub fn find(&self, id: &str) -> Option<&AppTemplate> {
        self.templates.iter().find(|t| t.id == id)
    }

    pub fn find_with_db(&self, db: &Database, id: &str) -> Option<AppTemplate> {
        if let Some(found) = self.find(id) {
            return Some(found.clone());
        }
        db.get_external_app_template(id)
            .ok()
            .flatten()
            .map(external_record_to_template)
    }

    pub fn detail(&self, id: &str) -> Result<AppTemplateDetail, AppError> {
        let clean_id = validate_template_id(id)?;
        let template = self
            .find(clean_id)
            .ok_or_else(|| AppError::not_found("app template not found"))?;
        Ok(extract_template_detail(template))
    }

    pub fn detail_with_db(&self, db: &Database, id: &str) -> Result<AppTemplateDetail, AppError> {
        let clean_id = validate_template_id(id)?;
        let template = self
            .find_with_db(db, clean_id)
            .ok_or_else(|| AppError::not_found("app template not found"))?;
        Ok(extract_template_detail(&template))
    }

    fn prepare_install_for_template(
        &self,
        template: &AppTemplate,
        payload: &InstallAppRequest,
    ) -> Result<(String, String, String), AppError> {
        let stack_name = match payload.stack_name.as_deref() {
            Some(name) if !name.trim().is_empty() => validate_template_id(name)?.to_string(),
            _ => template.id.clone(),
        };

        let compose_yaml = if let Some(ref custom_yaml) = payload.compose_yaml {
            let normalized = normalize_compose_yaml(custom_yaml);
            validate_compose_yaml(&normalized)?;
            normalized
        } else if payload.image.is_some()
            || payload.ports.is_some()
            || payload.volumes.is_some()
            || payload.network.is_some()
            || payload.restart_policy.is_some()
        {
            let detail = extract_template_detail(template);
            let image = payload
                .image
                .as_deref()
                .filter(|v| !v.trim().is_empty())
                .unwrap_or(&detail.image);
            let ports = payload.ports.clone().unwrap_or_default();
            let volumes = payload.volumes.clone().unwrap_or_default();
            generate_compose_yaml(
                &stack_name,
                image,
                &ports,
                &volumes,
                &payload.variables,
                payload.network.as_deref(),
                payload
                    .restart_policy
                    .as_deref()
                    .or(Some(&detail.restart_policy)),
            )?
        } else {
            template.compose_yaml.clone()
        };

        let env_content = build_env_file(&payload.variables)?;
        Ok((stack_name, compose_yaml, env_content))
    }

    fn prepare_install(
        &self,
        payload: &InstallAppRequest,
    ) -> Result<(String, String, String), AppError> {
        let clean_id = validate_template_id(&payload.id)?;
        let template = self
            .find(clean_id)
            .ok_or_else(|| AppError::not_found("app template not found"))?;
        self.prepare_install_for_template(template, payload)
    }

    fn prepare_install_with_db(
        &self,
        db: &Database,
        payload: &InstallAppRequest,
    ) -> Result<(String, String, String), AppError> {
        let clean_id = validate_template_id(&payload.id)?;
        let template = self
            .find_with_db(db, clean_id)
            .ok_or_else(|| AppError::not_found("app template not found"))?;
        self.prepare_install_for_template(&template, payload)
    }

    fn prepare_custom(
        &self,
        payload: &CustomAppRequest,
    ) -> Result<(String, String, String), AppError> {
        let stack_name = validate_template_id(&payload.name)?.to_string();

        let (compose_yaml, env_map) = if let Some(ref raw_yaml) = payload.compose_yaml {
            let normalized = normalize_compose_yaml(raw_yaml);
            validate_compose_yaml(&normalized)?;
            (normalized, &payload.variables)
        } else {
            let image = payload
                .image
                .as_deref()
                .ok_or_else(|| AppError::bad_request("either image or compose_yaml is required"))?;
            let yaml = generate_compose_yaml(
                &stack_name,
                image,
                &payload.ports,
                &payload.volumes,
                &payload.env,
                payload.network.as_deref(),
                payload.restart_policy.as_deref(),
            )?;
            (yaml, &payload.variables)
        };

        let env_content = build_env_file(env_map)?;
        Ok((stack_name, compose_yaml, env_content))
    }

    pub async fn install(&self, payload: &InstallAppRequest) -> Result<(String, PathBuf), AppError> {
        let (stack_name, compose_yaml, env_content) = self.prepare_install(payload)?;
        let stack_dir = self
            .write_and_deploy_stack(&stack_name, &compose_yaml, &env_content)
            .await?;

        Ok((stack_name, stack_dir))
    }

    pub async fn install_with_db(
        &self,
        db: &Database,
        payload: &InstallAppRequest,
    ) -> Result<(String, PathBuf), AppError> {
        let (stack_name, compose_yaml, env_content) = self.prepare_install_with_db(db, payload)?;
        let stack_dir = self
            .write_and_deploy_stack(&stack_name, &compose_yaml, &env_content)
            .await?;

        Ok((stack_name, stack_dir))
    }

    pub async fn install_custom(
        &self,
        payload: &CustomAppRequest,
    ) -> Result<(String, PathBuf), AppError> {
        let (stack_name, compose_yaml, env_content) = self.prepare_custom(payload)?;
        let stack_dir = self
            .write_and_deploy_stack(&stack_name, &compose_yaml, &env_content)
            .await?;

        Ok((stack_name, stack_dir))
    }

    pub fn start_install_job(&self, payload: &InstallAppRequest) -> Result<(String, PathBuf, String), AppError> {
        let (stack_name, compose_yaml, env_content) = self.prepare_install(payload)?;
        self.spawn_deploy_job(stack_name, compose_yaml, env_content)
    }

    pub fn start_install_job_with_db(
        &self,
        db: &Database,
        payload: &InstallAppRequest,
    ) -> Result<(String, PathBuf, String), AppError> {
        let (stack_name, compose_yaml, env_content) = self.prepare_install_with_db(db, payload)?;
        self.spawn_deploy_job(stack_name, compose_yaml, env_content)
    }

    pub fn start_custom_job(&self, payload: &CustomAppRequest) -> Result<(String, PathBuf, String), AppError> {
        let (stack_name, compose_yaml, env_content) = self.prepare_custom(payload)?;
        self.spawn_deploy_job(stack_name, compose_yaml, env_content)
    }

    fn write_stack_files(
        &self,
        stack_name: &str,
        compose_yaml: &str,
        env_content: &str,
    ) -> Result<PathBuf, AppError> {
        let stack_dir = self.stacks_dir.join(stack_name);

        std::fs::create_dir_all(&stack_dir)
            .map_err(|e| AppError::internal(format!("create stack directory: {e}")))?;

        let compose_path = stack_dir.join("docker-compose.yml");
        std::fs::write(&compose_path, compose_yaml)
            .map_err(|e| AppError::internal(format!("write docker-compose.yml: {e}")))?;

        let env_path = stack_dir.join(".env");
        std::fs::write(&env_path, env_content)
            .map_err(|e| AppError::internal(format!("write .env: {e}")))?;
        enforce_env_permissions(&env_path);

        Ok(stack_dir)
    }

    async fn write_and_deploy_stack(
        &self,
        stack_name: &str,
        compose_yaml: &str,
        env_content: &str,
    ) -> Result<PathBuf, AppError> {
        let stack_dir = self.write_stack_files(stack_name, compose_yaml, env_content)?;
        self.runner.compose_up(&stack_dir).await?;
        Ok(stack_dir)
    }

    fn spawn_deploy_job(
        &self,
        stack_name: String,
        compose_yaml: String,
        env_content: String,
    ) -> Result<(String, PathBuf, String), AppError> {
        let stack_dir = self.write_stack_files(&stack_name, &compose_yaml, &env_content)?;
        let job_id = format!("{stack_name}-{}", Utc::now().timestamp_millis());
        let job_path = stack_dir.to_string_lossy().to_string();

        {
            let mut guard = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
            guard.insert(
                0,
                InstallJob {
                    id: job_id.clone(),
                    name: stack_name.clone(),
                    path: job_path,
                    status: "running".to_string(),
                    log: format!("Preparing stack {stack_name}...\n"),
                    error: None,
                    updated_at: Utc::now().timestamp(),
                },
            );
            guard.truncate(10);
        }

        let jobs_ref = self.jobs.clone();
        let runner = self.runner.clone();
        let job_id_bg = job_id.clone();
        let dir_bg = stack_dir.clone();

        tokio::spawn(async move {
            let jobs_for_line = jobs_ref.clone();
            let id_for_line = job_id_bg.clone();
            let on_line: LogLineCallback = Box::new(move |line| {
                let mut guard = jobs_for_line.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(job) = guard.iter_mut().find(|j| j.id == id_for_line) {
                    job.log.push_str(&line);
                    job.log.push('\n');
                    if job.log.len() > 32_768 {
                        let cut = job.log.len() - 24_576;
                        if let Some(idx) = job.log[cut..].find('\n') {
                            job.log.drain(..cut + idx + 1);
                        }
                    }
                    job.updated_at = Utc::now().timestamp();
                }
            });

            let result = runner.compose_up_streaming(&dir_bg, on_line).await;
            let mut guard = jobs_ref.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(job) = guard.iter_mut().find(|j| j.id == job_id_bg) {
                match result {
                    Ok(()) => {
                        job.status = "success".to_string();
                        job.log.push_str("Deployment complete.\n");
                    }
                    Err(err) => {
                        let msg = match err {
                            AppError::BadRequest(m)
                            | AppError::ServiceUnavailable(m)
                            | AppError::NotFound(m)
                            | AppError::Conflict(m)
                            | AppError::Unauthorized(m)
                            | AppError::Forbidden(m)
                            | AppError::TooManyRequests(m)
                            | AppError::Internal(m) => m,
                        };
                        job.status = "failed".to_string();
                        job.error = Some(msg.clone());
                        job.log.push_str(&format!("Error: {msg}\n"));
                    }
                }
                job.updated_at = Utc::now().timestamp();
            }
        });

        Ok((stack_name, stack_dir, job_id))
    }

    pub fn list_jobs(&self) -> Vec<InstallJob> {
        self.jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn clear_finished_jobs(&self) {
        let mut guard = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        guard.retain(|j| j.status == "running");
    }

    pub fn list_stacks(&self) -> Result<Vec<StackInfo>, AppError> {
        if !self.stacks_dir.exists() {
            return Ok(Vec::new());
        }

        let read_dir = std::fs::read_dir(&self.stacks_dir)
            .map_err(|e| AppError::internal(format!("read stacks dir: {e}")))?;

        let mut stacks = Vec::new();
        for entry in read_dir.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let compose_path = path.join("docker-compose.yml");
            if !compose_path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let compose_yaml = std::fs::read_to_string(&compose_path).unwrap_or_default();
            let modified = std::fs::metadata(&compose_path)
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            stacks.push(StackInfo {
                name,
                path: path.to_string_lossy().to_string(),
                modified,
                compose_yaml,
            });
        }

        stacks.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(stacks)
    }

    pub async fn remove_stack(&self, name: &str) -> Result<String, AppError> {
        let clean_name = validate_template_id(name)?.to_string();
        let stack_dir = self.stacks_dir.join(&clean_name);
        if !stack_dir.is_dir() {
            return Err(AppError::not_found("stack not found"));
        }

        self.runner.compose_down(&stack_dir).await?;
        tokio::fs::remove_dir_all(&stack_dir)
            .await
            .map_err(|e| AppError::internal(format!("remove stack directory: {e}")))?;

        Ok(clean_name)
    }

    pub fn start_stack_update_job(
        &self,
        name: &str,
        prune: bool,
    ) -> Result<(String, PathBuf, String), AppError> {
        let clean_name = validate_template_id(name)?.to_string();
        let stack_dir = self.stacks_dir.join(&clean_name);
        if !stack_dir.is_dir() || !stack_dir.join("docker-compose.yml").is_file() {
            return Err(AppError::not_found("stack not found"));
        }

        let job_id = format!("update-{clean_name}-{}", Utc::now().timestamp_millis());
        let job_path = stack_dir.to_string_lossy().to_string();

        {
            let mut guard = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
            guard.insert(
                0,
                InstallJob {
                    id: job_id.clone(),
                    name: format!("update:{clean_name}"),
                    path: job_path,
                    status: "running".to_string(),
                    log: format!("Updating stack {clean_name}...\n"),
                    error: None,
                    updated_at: Utc::now().timestamp(),
                },
            );
            guard.truncate(10);
        }

        let jobs_ref = self.jobs.clone();
        let runner = self.runner.clone();
        let job_id_bg = job_id.clone();
        let dir_bg = stack_dir.clone();

        tokio::spawn(async move {
            let jobs_for_line = jobs_ref.clone();
            let id_for_line = job_id_bg.clone();
            let on_line: LogLineCallback = Box::new(move |line| {
                let mut guard = jobs_for_line.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(job) = guard.iter_mut().find(|j| j.id == id_for_line) {
                    job.log.push_str(&line);
                    job.log.push('\n');
                    if job.log.len() > 32_768 {
                        let cut = job.log.len() - 24_576;
                        if let Some(idx) = job.log[cut..].find('\n') {
                            job.log.drain(..cut + idx + 1);
                        }
                    }
                    job.updated_at = Utc::now().timestamp();
                }
            });

            let result = runner
                .compose_update_streaming(&dir_bg, prune, on_line)
                .await;
            let mut guard = jobs_ref.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(job) = guard.iter_mut().find(|j| j.id == job_id_bg) {
                match result {
                    Ok(()) => {
                        job.status = "success".to_string();
                        job.log.push_str("Stack update complete.\n");
                    }
                    Err(err) => {
                        let msg = match err {
                            AppError::BadRequest(m)
                            | AppError::ServiceUnavailable(m)
                            | AppError::NotFound(m)
                            | AppError::Conflict(m)
                            | AppError::Unauthorized(m)
                            | AppError::Forbidden(m)
                            | AppError::TooManyRequests(m)
                            | AppError::Internal(m) => m,
                        };
                        job.status = "failed".to_string();
                        job.error = Some(msg.clone());
                        job.log.push_str(&format!("Error: {msg}\n"));
                    }
                }
                job.updated_at = Utc::now().timestamp();
            }
        });

        Ok((clean_name, stack_dir, job_id))
    }

    pub async fn check_stacks_updates(&self) -> Result<Vec<StackUpdateCheckResult>, AppError> {
        let stacks = self.list_stacks()?;
        let docker_bin = probe_docker_binary().await;
        let mut results = Vec::with_capacity(stacks.len());

        for stack in stacks {
            let images = extract_compose_images(&stack.compose_yaml);
            let mut statuses = Vec::with_capacity(images.len());
            for img in images {
                let st = if let Some(bin) = docker_bin {
                    check_single_image_update(bin, &img).await
                } else {
                    StackImageStatus {
                        image: img,
                        status: "unknown".to_string(),
                        local_digest: None,
                        detail: Some("docker binary not found".to_string()),
                    }
                };
                statuses.push(st);
            }

            let aggregate = if statuses.iter().any(|s| s.status == "update_available") {
                "update_available"
            } else if statuses.is_empty() {
                "unknown"
            } else if statuses.iter().all(|s| s.status == "up_to_date") {
                "up_to_date"
            } else if statuses.iter().any(|s| s.status == "not_pulled") {
                "not_pulled"
            } else {
                "unknown"
            };

            results.push(StackUpdateCheckResult {
                name: stack.name,
                status: aggregate.to_string(),
                images: statuses,
            });
        }

        Ok(results)
    }
}

pub fn extract_compose_images(compose_yaml: &str) -> Vec<String> {
    let mut images = Vec::new();
    for raw_line in compose_yaml.lines() {
        let trimmed = raw_line.trim();
        if let Some(rest) = trimmed.strip_prefix("image:") {
            let candidate = rest
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .split_whitespace()
                .next()
                .unwrap_or("");
            if candidate.is_empty() || candidate.contains('$') {
                continue;
            }
            if validate_image_name(candidate).is_ok()
                && !images.iter().any(|existing| existing == candidate)
            {
                images.push(candidate.to_string());
            }
        }
    }
    images
}

pub fn compare_local_and_remote_digests(
    local_repo_digests_json: &str,
    remote_manifest_output: &str,
) -> (&'static str, Option<String>) {
    let local_digests: Vec<String> = serde_json::from_str::<Vec<String>>(local_repo_digests_json)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|entry| entry.split('@').nth(1).map(|d| d.trim().to_string()))
        .filter(|d| d.starts_with("sha256:") && d.len() >= 19)
        .collect();

    let first_short = local_digests
        .first()
        .map(|d| d.chars().take(19).collect::<String>());

    if local_digests.is_empty() {
        return ("unknown", None);
    }

    if local_digests
        .iter()
        .any(|digest| remote_manifest_output.contains(digest.as_str()))
    {
        ("up_to_date", first_short)
    } else if remote_manifest_output.contains("sha256:") {
        ("update_available", first_short)
    } else {
        ("unknown", first_short)
    }
}

async fn check_single_image_update(docker_bin: &str, image: &str) -> StackImageStatus {
    let local_out = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        Command::new(docker_bin)
            .args(["image", "inspect", "--format", "{{json .RepoDigests}}", image])
            .output(),
    )
    .await;

    let local_json = match local_out {
        Ok(Ok(out)) if out.status.success() => {
            String::from_utf8_lossy(&out.stdout).trim().to_string()
        }
        Ok(Ok(_)) => {
            return StackImageStatus {
                image: image.to_string(),
                status: "not_pulled".to_string(),
                local_digest: None,
                detail: Some("image not found locally".to_string()),
            };
        }
        _ => {
            return StackImageStatus {
                image: image.to_string(),
                status: "unknown".to_string(),
                local_digest: None,
                detail: Some("failed to inspect local image".to_string()),
            };
        }
    };

    let remote_out = tokio::time::timeout(
        std::time::Duration::from_secs(20),
        Command::new(docker_bin)
            .args(["manifest", "inspect", "-v", image])
            .output(),
    )
    .await;

    let remote_text = match remote_out {
        Ok(Ok(out)) if out.status.success() => {
            String::from_utf8_lossy(&out.stdout).to_string()
        }
        Ok(Ok(out)) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return StackImageStatus {
                image: image.to_string(),
                status: "unknown".to_string(),
                local_digest: None,
                detail: Some(if err.is_empty() {
                    "registry manifest unavailable".to_string()
                } else {
                    err.chars().take(120).collect()
                }),
            };
        }
        _ => {
            return StackImageStatus {
                image: image.to_string(),
                status: "unknown".to_string(),
                local_digest: None,
                detail: Some("registry check timed out".to_string()),
            };
        }
    };

    let (status, local_digest) = compare_local_and_remote_digests(&local_json, &remote_text);
    StackImageStatus {
        image: image.to_string(),
        status: status.to_string(),
        local_digest,
        detail: None,
    }
}

fn extract_template_detail(template: &AppTemplate) -> AppTemplateDetail {
    let mut image = String::new();
    let mut restart_policy = "unless-stopped".to_string();
    let mut ports = Vec::new();
    let mut volumes = Vec::new();
    let mut section = "";

    for line in template.compose_yaml.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("image:") {
            if image.is_empty() {
                image = val.trim().trim_matches('"').to_string();
            }
            section = "";
        } else if let Some(val) = trimmed.strip_prefix("restart:") {
            restart_policy = val.trim().trim_matches('"').to_string();
            section = "";
        } else if trimmed == "ports:" {
            section = "ports";
        } else if trimmed == "volumes:" && line.starts_with("    ") {
            section = "volumes";
        } else if trimmed.starts_with("- ") {
            let item = trimmed
                .trim_start_matches("- ")
                .trim()
                .trim_matches('"')
                .to_string();
            if section == "ports" {
                ports.push(item);
            } else if section == "volumes" {
                volumes.push(item);
            }
        } else if !trimmed.is_empty() && !trimmed.starts_with('#') && trimmed.ends_with(':') {
            section = "";
        }
    }

    AppTemplateDetail {
        id: template.id.clone(),
        name: template.name.clone(),
        category: template.category.clone(),
        description: template.description.clone(),
        compose_url: template.compose_url.clone(),
        icon_url: template.icon_url.clone(),
        source: template.source.clone(),
        default_vars: template.default_vars.clone(),
        image,
        ports,
        volumes,
        restart_policy,
        compose_yaml: template.compose_yaml.clone(),
    }
}

pub fn validate_template_id(id: &str) -> Result<&str, AppError> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return Err(AppError::bad_request("invalid app id"));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(AppError::bad_request("invalid app id characters"));
    }
    Ok(trimmed)
}

pub fn validate_image_name(image: &str) -> Result<&str, AppError> {
    let trimmed = image.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err(AppError::bad_request("invalid docker image name"));
    }
    if !trimmed.chars().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, '/' | ':' | '.' | '_' | '-' | '@')
    }) {
        return Err(AppError::bad_request("invalid docker image characters"));
    }
    Ok(trimmed)
}

pub fn normalize_compose_yaml(yaml: &str) -> String {
    let mut out = String::with_capacity(yaml.len());
    for line in yaml.lines() {
        let indent_len = line.len() - line.trim_start_matches(' ').len();
        let rest = &line[indent_len..];
        let replaced = rest
            .strip_prefix("• ")
            .or_else(|| rest.strip_prefix("◦ "))
            .or_else(|| rest.strip_prefix("▪ "));
        if let Some(item) = replaced {
            out.push_str(&line[..indent_len]);
            out.push_str("- ");
            out.push_str(item);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

pub fn validate_compose_yaml(yaml: &str) -> Result<(), AppError> {
    let trimmed = yaml.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_COMPOSE_YAML_BYTES {
        return Err(AppError::bad_request("invalid compose_yaml size"));
    }
    if trimmed.contains('\0') {
        return Err(AppError::bad_request("null byte in compose_yaml"));
    }
    if !trimmed.contains("services:") {
        return Err(AppError::bad_request(
            "compose_yaml must contain a services section",
        ));
    }
    Ok(())
}

fn validate_restart_policy(policy: Option<&str>) -> Result<&'static str, AppError> {
    match policy.map(str::trim).filter(|v| !v.is_empty()) {
        None | Some("unless-stopped") => Ok("unless-stopped"),
        Some("always") => Ok("always"),
        Some("on-failure") => Ok("on-failure"),
        Some("no") => Ok("no"),
        Some(_) => Err(AppError::bad_request("unsupported restart policy")),
    }
}

fn validate_network_mode(network: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(raw) = network.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    if raw.len() > 64
        || !raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::bad_request("invalid network mode"));
    }
    Ok(Some(raw.to_string()))
}

fn validate_volume_entry(entry: &VolumeMapping) -> Result<String, AppError> {
    let src = entry.source.trim();
    let dst = entry.target.trim();
    if src.is_empty() || dst.is_empty() || src.len() > 512 || dst.len() > 512 {
        return Err(AppError::bad_request("invalid volume mapping"));
    }
    if src.contains("..")
        || dst.contains("..")
        || src.contains('\0')
        || dst.contains('\0')
        || src.contains('\n')
        || dst.contains('\n')
        || !dst.starts_with('/')
    {
        return Err(AppError::bad_request("unsafe volume mapping"));
    }
    Ok(format!("{src}:{dst}"))
}

pub fn generate_compose_yaml(
    stack_name: &str,
    image: &str,
    ports: &[PortMapping],
    volumes: &[VolumeMapping],
    env: &HashMap<String, String>,
    network: Option<&str>,
    restart_policy: Option<&str>,
) -> Result<String, AppError> {
    let clean_name = validate_template_id(stack_name)?;
    let clean_image = validate_image_name(image)?;
    let clean_restart = validate_restart_policy(restart_policy)?;
    let clean_network = validate_network_mode(network)?;

    let mut yaml = String::new();
    yaml.push_str("services:\n");
    yaml.push_str(&format!("  {clean_name}:\n"));
    yaml.push_str(&format!("    image: {clean_image}\n"));
    yaml.push_str(&format!("    container_name: amoydash-{clean_name}\n"));
    yaml.push_str(&format!("    restart: {clean_restart}\n"));

    if let Some(ref net) = clean_network {
        yaml.push_str(&format!("    network_mode: {net}\n"));
    }

    if !ports.is_empty() {
        yaml.push_str("    ports:\n");
        for p in ports {
            if p.host == 0 || p.container == 0 {
                return Err(AppError::bad_request("port must be between 1 and 65535"));
            }
            let proto = p.protocol.trim().to_ascii_lowercase();
            if proto != "tcp" && proto != "udp" {
                return Err(AppError::bad_request("port protocol must be tcp or udp"));
            }
            if proto == "udp" {
                yaml.push_str(&format!("      - \"{}:{}/udp\"\n", p.host, p.container));
            } else {
                yaml.push_str(&format!("      - \"{}:{}\"\n", p.host, p.container));
            }
        }
    }

    if !env.is_empty() {
        let env_block = build_env_file(env)?;
        yaml.push_str("    environment:\n");
        for line in env_block.lines() {
            if let Some((k, v)) = line.split_once('=') {
                let escaped = v.replace('\\', "\\\\").replace('"', "\\\"");
                yaml.push_str(&format!("      {k}: \"{escaped}\"\n"));
            }
        }
    }

    if !volumes.is_empty() {
        yaml.push_str("    volumes:\n");
        for v in volumes {
            let formatted = validate_volume_entry(v)?;
            let escaped = formatted.replace('"', "\\\"");
            yaml.push_str(&format!("      - \"{escaped}\"\n"));
        }
    }

    Ok(yaml)
}

pub fn build_env_file(variables: &HashMap<String, String>) -> Result<String, AppError> {
    if variables.len() > 64 {
        return Err(AppError::bad_request("too many variables"));
    }

    let mut pairs: Vec<(&String, &String)> = variables.iter().collect();
    pairs.sort_by(|a, b| a.0.cmp(b.0));

    let mut content = String::new();
    for (key, value) in pairs {
        if key.is_empty()
            || key.len() > 64
            || !key
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        {
            return Err(AppError::bad_request(format!("invalid variable name: {key}")));
        }
        if value.len() > 512 || value.contains('\n') || value.contains('\r') || value.contains('\0')
        {
            return Err(AppError::bad_request(format!(
                "invalid value for variable: {key}"
            )));
        }
        content.push_str(key);
        content.push('=');
        content.push_str(value);
        content.push('\n');
    }

    Ok(content)
}

#[cfg(unix)]
fn enforce_env_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(metadata) = std::fs::metadata(path) {
        let mut perms = metadata.permissions();
        perms.set_mode(0o600);
        let _ = std::fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn enforce_env_permissions(_path: &Path) {}

pub async fn list_apps_handler(State(state): State<AppState>) -> Json<Vec<AppTemplate>> {
    Json(state.apps.list_with_db(&state.db))
}

pub async fn get_app_detail_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<AppTemplateDetail>, AppError> {
    let detail = state.apps.detail_with_db(&state.db, &id)?;
    Ok(Json(detail))
}

pub async fn install_app_handler(
    State(state): State<AppState>,
    Query(query): Query<InstallQuery>,
    Json(payload): Json<InstallAppRequest>,
) -> Result<Json<InstallAppResponse>, AppError> {
    if query.is_async.unwrap_or(false) {
        let (name, path, job_id) = state.apps.start_install_job_with_db(&state.db, &payload)?;
        return Ok(Json(InstallAppResponse {
            success: true,
            name,
            path: path.to_string_lossy().to_string(),
            job_id: Some(job_id),
        }));
    }
    let (name, path) = state.apps.install_with_db(&state.db, &payload).await?;
    Ok(Json(InstallAppResponse {
        success: true,
        name,
        path: path.to_string_lossy().to_string(),
        job_id: None,
    }))
}

pub async fn install_custom_app_handler(
    State(state): State<AppState>,
    Query(query): Query<InstallQuery>,
    Json(payload): Json<CustomAppRequest>,
) -> Result<Json<InstallAppResponse>, AppError> {
    if query.is_async.unwrap_or(false) {
        let (name, path, job_id) = state.apps.start_custom_job(&payload)?;
        return Ok(Json(InstallAppResponse {
            success: true,
            name,
            path: path.to_string_lossy().to_string(),
            job_id: Some(job_id),
        }));
    }
    let (name, path) = state.apps.install_custom(&payload).await?;
    Ok(Json(InstallAppResponse {
        success: true,
        name,
        path: path.to_string_lossy().to_string(),
        job_id: None,
    }))
}

pub async fn list_install_jobs_handler(State(state): State<AppState>) -> Json<Vec<InstallJob>> {
    Json(state.apps.list_jobs())
}

pub async fn clear_install_jobs_handler(State(state): State<AppState>) -> Json<Vec<InstallJob>> {
    state.apps.clear_finished_jobs();
    Json(state.apps.list_jobs())
}

pub async fn list_stacks_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<StackInfo>>, AppError> {
    let stacks = state.apps.list_stacks()?;
    Ok(Json(stacks))
}

pub async fn check_stack_updates_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<StackUpdateCheckResult>>, AppError> {
    let results = state.apps.check_stacks_updates().await?;
    Ok(Json(results))
}

pub async fn update_stack_handler(
    State(state): State<AppState>,
    AxumPath(name): AxumPath<String>,
    payload: Option<Json<UpdateStackRequest>>,
) -> Result<Json<InstallAppResponse>, AppError> {
    let prune = payload.map(|Json(p)| p.prune).unwrap_or(false);
    let (clean_name, path, job_id) = state.apps.start_stack_update_job(&name, prune)?;
    Ok(Json(InstallAppResponse {
        success: true,
        name: clean_name,
        path: path.to_string_lossy().to_string(),
        job_id: Some(job_id),
    }))
}

pub async fn remove_stack_handler(
    State(state): State<AppState>,
    AxumPath(name): AxumPath<String>,
) -> Result<Json<StackRemoveResponse>, AppError> {
    let removed = state.apps.remove_stack(&name).await?;
    Ok(Json(StackRemoveResponse {
        status: "removed",
        name: removed,
    }))
}

fn external_record_to_template(rec: ExternalAppTemplateRecord) -> AppTemplate {
    let default_vars: HashMap<String, String> =
        serde_json::from_str(&rec.default_vars_json).unwrap_or_default();
    AppTemplate {
        id: rec.id,
        name: rec.name,
        category: rec.category,
        description: rec.description,
        compose_url: rec.compose_url,
        icon_url: rec.icon_url,
        source: rec.store_name,
        default_vars,
        compose_yaml: rec.compose_yaml,
    }
}

pub fn default_app_store_sources() -> Vec<AppStoreSource> {
    vec![
        AppStoreSource {
            id: "casaos-official".to_string(),
            name: "CasaOS Official".to_string(),
            url: "https://github.com/IceWhaleTech/CasaOS-AppStore".to_string(),
            enabled: true,
            builtin: true,
            last_synced_at: None,
            app_count: 0,
        },
        AppStoreSource {
            id: "bigbear-casaos".to_string(),
            name: "BigBearCasaOS".to_string(),
            url: "https://github.com/bigbeartechworld/big-bear-casaos".to_string(),
            enabled: true,
            builtin: true,
            last_synced_at: None,
            app_count: 0,
        },
    ]
}

pub fn load_app_store_sources(db: &Database) -> Result<Vec<AppStoreSource>, AppError> {
    let mut stores = match db.get_setting(APP_STORES_SETTING_KEY)? {
        Some(raw) => serde_json::from_str::<Vec<AppStoreSource>>(&raw)
            .unwrap_or_else(|_| default_app_store_sources()),
        None => default_app_store_sources(),
    };
    let counts = db.count_external_app_templates_by_store().unwrap_or_default();
    for s in &mut stores {
        s.app_count = *counts.get(&s.id).unwrap_or(&0);
    }
    Ok(stores)
}

pub fn save_app_store_sources(db: &Database, stores: &[AppStoreSource]) -> Result<(), AppError> {
    let json = serde_json::to_string(stores)
        .map_err(|e| AppError::internal(format!("serialize app store sources: {e}")))?;
    db.set_setting(APP_STORES_SETTING_KEY, &json)
}

pub fn slugify_app_id(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').chars().take(60).collect::<String>();
    trimmed.trim_matches('-').to_string()
}

pub fn normalize_store_tarball_url(raw_url: &str) -> Result<String, AppError> {
    let trimmed = raw_url.trim().trim_end_matches('/');
    if trimmed.is_empty() || trimmed.len() > 512 {
        return Err(AppError::bad_request("invalid store url length"));
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(AppError::bad_request(
            "store url cannot contain whitespace or control characters",
        ));
    }
    if !trimmed.starts_with("https://") {
        return Err(AppError::bad_request("store url must start with https://"));
    }
    if let Some(rest) = trimmed.strip_prefix("https://github.com/") {
        let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() == 2 {
            let owner = parts[0];
            let repo = parts[1].trim_end_matches(".git");
            if owner
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                && repo
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            {
                return Ok(format!(
                    "https://codeload.github.com/{owner}/{repo}/tar.gz/HEAD"
                ));
            }
        }
        if parts.len() >= 4 && parts[2] == "tree" {
            let owner = parts[0];
            let repo = parts[1];
            let branch = parts[3];
            return Ok(format!(
                "https://codeload.github.com/{owner}/{repo}/tar.gz/refs/heads/{branch}"
            ));
        }
    }
    if trimmed.ends_with(".tar.gz")
        || trimmed.ends_with(".tgz")
        || trimmed.contains("/tar.gz/")
    {
        return Ok(trimmed.to_string());
    }
    Err(AppError::bad_request(
        "store url must be a GitHub repository URL or a direct https .tar.gz archive URL",
    ))
}

pub fn sanitize_casaos_icon_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'').trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return None;
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    if trimmed.starts_with("https://cdn.jsdelivr.net/")
        || trimmed.starts_with("https://raw.githubusercontent.com/")
    {
        return Some(trimmed.to_string());
    }
    None
}

fn unquote_yaml_scalar(raw: &str) -> String {
    let t = raw.trim();
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2)
        || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2)
    {
        t[1..t.len() - 1].trim().to_string()
    } else {
        t.to_string()
    }
}

pub fn parse_casaos_compose_yaml(
    folder_name: &str,
    raw_yaml: &str,
    store_id: &str,
    store_name: &str,
    source_url: &str,
    synced_at: i64,
) -> Option<ExternalAppTemplateRecord> {
    if raw_yaml.is_empty() || raw_yaml.len() > MAX_COMPOSE_YAML_BYTES {
        return None;
    }
    if !raw_yaml.contains("services:") {
        return None;
    }

    let id = slugify_app_id(folder_name);
    if validate_template_id(&id).is_err() {
        return None;
    }

    let mut in_root_casaos = false;
    let mut casaos_key = "";
    let mut title = String::new();
    let mut tagline = String::new();
    let mut description = String::new();
    let mut category = String::new();
    let mut icon_url: Option<String> = None;

    for line in raw_yaml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        if indent == 0 {
            in_root_casaos = trimmed == "x-casaos:" || trimmed.starts_with("x-casaos:");
            casaos_key = "";
            continue;
        }
        if !in_root_casaos {
            continue;
        }
        if indent <= 2 {
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim();
                let val = unquote_yaml_scalar(v);
                casaos_key = match key {
                    "title" => {
                        if !val.is_empty() && val != "|" && val != ">" {
                            title = val;
                        }
                        "title"
                    }
                    "tagline" => {
                        if !val.is_empty() && val != "|" && val != ">" {
                            tagline = val;
                        }
                        "tagline"
                    }
                    "description" => {
                        if !val.is_empty() && val != "|" && val != ">" {
                            description = val;
                        }
                        "description"
                    }
                    "category" => {
                        if !val.is_empty() {
                            category = val;
                        }
                        "category"
                    }
                    "icon" => {
                        if !val.is_empty() {
                            icon_url = sanitize_casaos_icon_url(&val);
                        }
                        "icon"
                    }
                    _ => "",
                };
            }
        } else if !casaos_key.is_empty() {
            if let Some((lang, v)) = trimmed.split_once(':') {
                let lang_key = lang.trim();
                let val = unquote_yaml_scalar(v);
                if val.is_empty() || val == "|" || val == ">" {
                    continue;
                }
                let is_en = lang_key.eq_ignore_ascii_case("en_us")
                    || lang_key.eq_ignore_ascii_case("en");
                match casaos_key {
                    "title" if is_en || title.is_empty() => title = val,
                    "tagline" if is_en || tagline.is_empty() => tagline = val,
                    "description" if is_en || description.is_empty() => description = val,
                    _ => {}
                }
            }
        }
    }

    let final_name = if title.is_empty() {
        folder_name.trim().to_string()
    } else {
        title.chars().take(80).collect()
    };
    let final_desc = if !tagline.is_empty() {
        tagline.chars().take(240).collect()
    } else if !description.is_empty() {
        description.chars().take(240).collect()
    } else {
        format!("Docker Compose stack from {store_name}")
    };
    let final_cat = if category.is_empty() {
        "Community".to_string()
    } else {
        category.chars().take(40).collect()
    };

    let normalized_yaml = raw_yaml
        .replace("/DATA/AppData/${AppID}", "./data")
        .replace("/DATA/AppData/$AppID", "./data")
        .replace(&format!("/DATA/AppData/{folder_name}"), "./data")
        .replace("${AppID}", &id)
        .replace("$AppID", &id);

    Some(ExternalAppTemplateRecord {
        id,
        store_id: store_id.to_string(),
        store_name: store_name.to_string(),
        name: final_name,
        category: final_cat,
        description: final_desc,
        icon_url,
        compose_url: format!("{source_url}#{folder_name}"),
        default_vars_json: "{}".to_string(),
        compose_yaml: normalized_yaml,
        synced_at,
    })
}

struct TempDirCleanup {
    path: PathBuf,
}

impl Drop for TempDirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn find_apps_root_dir(extract_dir: &Path) -> Option<PathBuf> {
    let direct = extract_dir.join("Apps");
    if direct.is_dir() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(extract_dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let nested = p.join("Apps");
            if nested.is_dir() {
                return Some(nested);
            }
            let nested_lower = p.join("apps");
            if nested_lower.is_dir() {
                return Some(nested_lower);
            }
        }
    }
    None
}

async fn download_and_parse_store(
    store: &AppStoreSource,
) -> Result<Vec<ExternalAppTemplateRecord>, String> {
    let tarball_url = normalize_store_tarball_url(&store.url).map_err(|e| match e {
        AppError::BadRequest(m) => m,
        _ => "invalid store url".to_string(),
    })?;

    let tmp_dir = std::env::temp_dir().join(format!(
        "amoydash-store-{}-{}",
        store.id,
        Utc::now().timestamp_millis()
    ));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("create temp dir: {e}"))?;
    let _cleanup = TempDirCleanup {
        path: tmp_dir.clone(),
    };

    let archive_path = tmp_dir.join("store.tar.gz");
    let extract_dir = tmp_dir.join("extracted");
    std::fs::create_dir_all(&extract_dir).map_err(|e| format!("create extract dir: {e}"))?;

    let dl = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "15",
            "--max-time",
            "60",
            &tarball_url,
            "-o",
            &archive_path.to_string_lossy(),
        ])
        .output()
        .await
        .map_err(|e| format!("failed to run curl: {e}"))?;
    if !dl.status.success() {
        let err = String::from_utf8_lossy(&dl.stderr).trim().to_string();
        return Err(format!("download failed: {err}"));
    }

    let untar = Command::new("tar")
        .args([
            "-xzf",
            &archive_path.to_string_lossy(),
            "-C",
            &extract_dir.to_string_lossy(),
        ])
        .output()
        .await
        .map_err(|e| format!("failed to run tar: {e}"))?;
    if !untar.status.success() {
        let err = String::from_utf8_lossy(&untar.stderr).trim().to_string();
        return Err(format!("extract failed: {err}"));
    }

    let Some(apps_root) = find_apps_root_dir(&extract_dir) else {
        return Err("no Apps/ directory found in store archive".to_string());
    };

    let now = Utc::now().timestamp();
    let mut records = Vec::new();
    let entries = std::fs::read_dir(&apps_root).map_err(|e| format!("read Apps dir: {e}"))?;
    for entry in entries.flatten() {
        let app_dir = entry.path();
        if !app_dir.is_dir() {
            continue;
        }
        let folder_name = entry.file_name().to_string_lossy().to_string();
        let compose_path = app_dir.join("docker-compose.yml");
        if !compose_path.is_file() {
            continue;
        }
        if let Ok(raw_yaml) = std::fs::read_to_string(&compose_path) {
            if let Some(rec) = parse_casaos_compose_yaml(
                &folder_name,
                &raw_yaml,
                &store.id,
                &store.name,
                &store.url,
                now,
            ) {
                records.push(rec);
            }
        }
    }

    Ok(records)
}

pub async fn list_app_stores_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<AppStoreSource>>, AppError> {
    let stores = load_app_store_sources(&state.db)?;
    Ok(Json(stores))
}

pub async fn add_app_store_handler(
    State(state): State<AppState>,
    Json(payload): Json<AddAppStoreRequest>,
) -> Result<Json<Vec<AppStoreSource>>, AppError> {
    let name = payload.name.trim().to_string();
    if name.is_empty() || name.len() > 64 {
        return Err(AppError::bad_request("store name must be 1 to 64 characters"));
    }
    let clean_url = payload.url.trim().trim_end_matches('/').to_string();
    let _ = normalize_store_tarball_url(&clean_url)?;

    let mut stores = load_app_store_sources(&state.db)?;
    if stores.len() >= MAX_EXTERNAL_STORES {
        return Err(AppError::bad_request("maximum number of app stores reached"));
    }

    let id = slugify_app_id(&name);
    if validate_template_id(&id).is_err() {
        return Err(AppError::bad_request("invalid store name"));
    }
    if stores.iter().any(|s| s.id == id || s.url.eq_ignore_ascii_case(&clean_url)) {
        return Err(AppError::conflict("app store already exists"));
    }

    stores.push(AppStoreSource {
        id,
        name,
        url: clean_url,
        enabled: true,
        builtin: false,
        last_synced_at: None,
        app_count: 0,
    });
    save_app_store_sources(&state.db, &stores)?;
    let refreshed = load_app_store_sources(&state.db)?;
    Ok(Json(refreshed))
}

pub async fn delete_app_store_handler(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<Vec<AppStoreSource>>, AppError> {
    let clean_id = validate_template_id(&id)?;
    let mut stores = load_app_store_sources(&state.db)?;
    let before = stores.len();
    stores.retain(|s| s.id != clean_id);
    if stores.len() == before {
        return Err(AppError::not_found("app store not found"));
    }
    let _ = state.db.delete_store_app_templates(clean_id)?;
    save_app_store_sources(&state.db, &stores)?;
    let refreshed = load_app_store_sources(&state.db)?;
    Ok(Json(refreshed))
}

pub async fn sync_app_stores_handler(
    State(state): State<AppState>,
) -> Result<Json<SyncAppStoresResponse>, AppError> {
    let mut stores = load_app_store_sources(&state.db)?;
    let mut synced_stores = 0usize;
    let mut warnings = Vec::new();
    let now = Utc::now().timestamp();

    for store in &mut stores {
        if !store.enabled {
            continue;
        }
        match download_and_parse_store(store).await {
            Ok(records) => {
                let inserted = state.db.replace_store_app_templates(&store.id, &records)?;
                store.app_count = inserted;
                store.last_synced_at = Some(now);
                synced_stores += 1;
            }
            Err(err) => {
                warnings.push(format!("{}: {err}", store.name));
            }
        }
    }

    save_app_store_sources(&state.db, &stores)?;
    let refreshed = load_app_store_sources(&state.db)?;
    let total_external_apps: usize = refreshed.iter().map(|s| s.app_count).sum();

    Ok(Json(SyncAppStoresResponse {
        synced_stores,
        total_external_apps,
        warnings,
        stores: refreshed,
    }))
}
