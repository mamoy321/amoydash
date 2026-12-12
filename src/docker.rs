use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use bollard::{
    container::{
        InspectContainerOptions, ListContainersOptions, LogOutput, LogsOptions,
        RemoveContainerOptions, RestartContainerOptions, StartContainerOptions,
        StopContainerOptions,
    },
    errors::Error as BollardError,
    network::ListNetworksOptions,
    volume::ListVolumesOptions,
    Docker,
};
use tokio::process::Command;
use futures_util::{stream, Stream, StreamExt};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::state::AppState;

pub const DEFAULT_LOG_TAIL: u32 = 200;
pub const MAX_LOG_TAIL: u32 = 2000;
pub const LOG_IDLE_TIMEOUT: Duration = Duration::from_secs(300);

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type LogByteStream = Pin<Box<dyn Stream<Item = Result<Bytes, std::io::Error>> + Send>>;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    #[serde(default)]
    pub ip_addresses: Vec<String>,
    pub ports: Vec<String>,
    pub created: i64,
}

#[derive(Debug, Serialize)]
pub struct ActionResponse {
    pub status: &'static str,
    pub id: String,
}

#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    pub tail: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct RemoveQuery {
    pub force: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ContainerExecRequest {
    pub command: String,
    pub shell: Option<String>,
    pub workdir: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ContainerExecResponse {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerNetworkInfo {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub scope: String,
    pub subnet: Option<String>,
    pub containers: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerVolumeInfo {
    pub name: String,
    pub driver: String,
    pub mountpoint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerDiskEntry {
    pub kind: String,
    pub total: String,
    pub active: String,
    pub size: String,
    pub reclaimable: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockerResourcesResponse {
    pub networks: Vec<DockerNetworkInfo>,
    pub volumes: Vec<DockerVolumeInfo>,
    pub disk: Vec<DockerDiskEntry>,
}

#[derive(Debug, Deserialize)]
pub struct DockerPruneRequest {
    pub target: String,
}

#[derive(Debug, Serialize)]
pub struct DockerPruneResponse {
    pub target: String,
    pub output: String,
}

pub trait DockerService: Send + Sync {
    fn list_containers(&self) -> BoxFuture<'_, Result<Vec<ContainerInfo>, AppError>>;
    fn ensure_exists<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>>;
    fn start_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>>;
    fn stop_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>>;
    fn restart_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>>;
    fn remove_container<'a>(
        &'a self,
        id: &'a str,
        force: bool,
    ) -> BoxFuture<'a, Result<(), AppError>>;
    fn stream_logs<'a>(&'a self, id: &'a str, tail: u32) -> BoxFuture<'a, Result<LogByteStream, AppError>>;
}

pub struct BollardDockerClient {
    client: Result<Docker, String>,
}

impl BollardDockerClient {
    pub fn connect_local() -> Arc<dyn DockerService> {
        let client = Docker::connect_with_local_defaults().map_err(|e| e.to_string());
        if let Err(ref err) = client {
            tracing::warn!("docker client initialization deferred: {}", err);
        }
        Arc::new(Self { client })
    }

    fn docker(&self) -> Result<&Docker, AppError> {
        self.client
            .as_ref()
            .map_err(|e| AppError::service_unavailable(format!("docker unavailable: {e}")))
    }
}

fn map_bollard_error(err: BollardError) -> AppError {
    match err {
        BollardError::DockerResponseServerError {
            status_code: 404, ..
        } => AppError::not_found("container not found"),
        BollardError::DockerResponseServerError {
            status_code: 304, ..
        } => AppError::bad_request("container already in requested state"),
        BollardError::DockerResponseServerError {
            status_code,
            message,
        } if (400..500).contains(&status_code) => AppError::bad_request(message),
        BollardError::IOError { err } => {
            AppError::service_unavailable(format!("docker daemon unreachable: {err}"))
        }
        BollardError::HyperResponseError { err } => {
            AppError::service_unavailable(format!("docker daemon unreachable: {err}"))
        }
        other => AppError::internal(format!("docker error: {other}")),
    }
}

fn extract_ip_addresses(
    network_settings: Option<bollard::secret::ContainerSummaryNetworkSettings>,
    host_config: Option<bollard::secret::ContainerSummaryHostConfig>,
) -> Vec<String> {
    let mut ips = Vec::new();
    if let Some(ns) = network_settings {
        if let Some(networks) = ns.networks {
            for endpoint in networks.values() {
                if let Some(ip) = endpoint.ip_address.as_deref() {
                    let trimmed = ip.trim();
                    if !trimmed.is_empty() && !ips.iter().any(|existing| existing == trimmed) {
                        ips.push(trimmed.to_string());
                    }
                }
            }
        }
    }
    ips.sort();
    if ips.is_empty() {
        if let Some(mode) = host_config.and_then(|h| h.network_mode) {
            if mode.eq_ignore_ascii_case("host") {
                ips.push("host".to_string());
            }
        }
    }
    ips
}

fn format_ports(ports: Option<Vec<bollard::secret::Port>>) -> Vec<String> {
    let Some(ports) = ports else {
        return Vec::new();
    };

    let mut formatted = Vec::new();
    for port in ports {
        let entry = match port.public_port {
            Some(public) => format!("{public}:{}", port.private_port),
            None => port.private_port.to_string(),
        };
        if !formatted.contains(&entry) {
            formatted.push(entry);
        }
    }
    formatted
}

impl DockerService for BollardDockerClient {
    fn list_containers(&self) -> BoxFuture<'_, Result<Vec<ContainerInfo>, AppError>> {
        Box::pin(async move {
            let docker = self.docker()?;
            let options = ListContainersOptions::<String> {
                all: true,
                ..Default::default()
            };
            let containers = docker
                .list_containers(Some(options))
                .await
                .map_err(map_bollard_error)?;

            let result = containers
                .into_iter()
                .map(|c| {
                    let id = c
                        .id
                        .unwrap_or_default()
                        .chars()
                        .take(12)
                        .collect::<String>();
                    let name = c
                        .names
                        .and_then(|mut names| names.drain(..).next())
                        .unwrap_or_default()
                        .trim_start_matches('/')
                        .to_string();
                    let image = c.image.unwrap_or_default();
                    let state = c.state.unwrap_or_else(|| "unknown".to_string());
                    let ip_addresses = extract_ip_addresses(c.network_settings, c.host_config);
                    let ports = format_ports(c.ports);
                    let created = c.created.unwrap_or(0);

                    ContainerInfo {
                        id,
                        name,
                        image,
                        state,
                        ip_addresses,
                        ports,
                        created,
                    }
                })
                .collect();

            Ok(result)
        })
    }

    fn ensure_exists<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let docker = self.docker()?;
            docker
                .inspect_container(id, None::<InspectContainerOptions>)
                .await
                .map_err(map_bollard_error)?;
            Ok(())
        })
    }

    fn start_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let docker = self.docker()?;
            docker
                .start_container(id, None::<StartContainerOptions<String>>)
                .await
                .map_err(map_bollard_error)?;
            Ok(())
        })
    }

    fn stop_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let docker = self.docker()?;
            docker
                .stop_container(id, Some(StopContainerOptions { t: 10 }))
                .await
                .map_err(map_bollard_error)?;
            Ok(())
        })
    }

    fn restart_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let docker = self.docker()?;
            docker
                .restart_container(id, Some(RestartContainerOptions { t: 10 }))
                .await
                .map_err(map_bollard_error)?;
            Ok(())
        })
    }

    fn remove_container<'a>(
        &'a self,
        id: &'a str,
        force: bool,
    ) -> BoxFuture<'a, Result<(), AppError>> {
        Box::pin(async move {
            let docker = self.docker()?;
            let options = RemoveContainerOptions {
                force,
                ..Default::default()
            };
            docker
                .remove_container(id, Some(options))
                .await
                .map_err(map_bollard_error)?;
            Ok(())
        })
    }

    fn stream_logs<'a>(
        &'a self,
        id: &'a str,
        tail: u32,
    ) -> BoxFuture<'a, Result<LogByteStream, AppError>> {
        Box::pin(async move {
            let docker = self.docker()?.clone();
            let options = LogsOptions::<String> {
                stdout: true,
                stderr: true,
                follow: true,
                tail: tail.to_string(),
                ..Default::default()
            };

            let raw_stream = docker.logs(id, Some(options)).map(|item| match item {
                Ok(output) => {
                    let bytes = match output {
                        LogOutput::StdOut { message }
                        | LogOutput::StdErr { message }
                        | LogOutput::Console { message }
                        | LogOutput::StdIn { message } => message,
                    };
                    Ok(bytes)
                }
                Err(err) => Err(std::io::Error::other(err.to_string())),
            });

            Ok(Box::pin(raw_stream) as LogByteStream)
        })
    }
}

pub fn validate_container_id(id: &str) -> Result<&str, AppError> {
    let trimmed = id.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(AppError::bad_request("invalid container id"));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    {
        return Err(AppError::bad_request("invalid container id characters"));
    }
    Ok(trimmed)
}

pub fn validate_tail(tail: Option<u32>) -> Result<u32, AppError> {
    let value = tail.unwrap_or(DEFAULT_LOG_TAIL);
    if value == 0 || value > MAX_LOG_TAIL {
        return Err(AppError::bad_request(format!(
            "tail must be between 1 and {MAX_LOG_TAIL}"
        )));
    }
    Ok(value)
}

pub fn with_idle_timeout(input: LogByteStream, idle_timeout: Duration) -> LogByteStream {
    let bounded = stream::unfold(input, move |mut inner| async move {
        match tokio::time::timeout(idle_timeout, inner.next()).await {
            Ok(Some(item)) => Some((item, inner)),
            Ok(None) | Err(_) => None,
        }
    });
    Box::pin(bounded)
}

pub async fn list_containers_handler(
    State(state): State<AppState>,
) -> Result<Json<Vec<ContainerInfo>>, AppError> {
    let containers = state.docker.list_containers().await?;
    Ok(Json(containers))
}

pub async fn start_container_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ActionResponse>, AppError> {
    let id = validate_container_id(&id)?;
    state.docker.ensure_exists(id).await?;
    state.docker.start_container(id).await?;
    Ok(Json(ActionResponse {
        status: "started",
        id: id.to_string(),
    }))
}

pub async fn stop_container_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ActionResponse>, AppError> {
    let id = validate_container_id(&id)?;
    state.docker.ensure_exists(id).await?;
    state.docker.stop_container(id).await?;
    state.alerts.mark_intentional_stop(id);
    Ok(Json(ActionResponse {
        status: "stopped",
        id: id.to_string(),
    }))
}

pub async fn restart_container_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<ActionResponse>, AppError> {
    let id = validate_container_id(&id)?;
    state.docker.ensure_exists(id).await?;
    state.docker.restart_container(id).await?;
    Ok(Json(ActionResponse {
        status: "restarted",
        id: id.to_string(),
    }))
}

pub async fn remove_container_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<RemoveQuery>,
) -> Result<Json<ActionResponse>, AppError> {
    let id = validate_container_id(&id)?;
    state.docker.ensure_exists(id).await?;
    state
        .docker
        .remove_container(id, query.force.unwrap_or(false))
        .await?;
    state.alerts.mark_intentional_stop(id);
    Ok(Json(ActionResponse {
        status: "removed",
        id: id.to_string(),
    }))
}

pub async fn container_logs_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<LogsQuery>,
) -> Result<Response, AppError> {
    let id = validate_container_id(&id)?;
    let tail = validate_tail(query.tail)?;
    state.docker.ensure_exists(id).await?;
    let raw_stream = state.docker.stream_logs(id, tail).await?;
    let bounded_stream = with_idle_timeout(raw_stream, LOG_IDLE_TIMEOUT);

    let mut response = (StatusCode::OK, Body::from_stream(bounded_stream)).into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    Ok(response)
}

async fn find_docker_cli() -> Option<&'static str> {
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

fn validate_shell_name(raw: Option<&str>) -> Result<&'static str, AppError> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None | Some("sh") | Some("/bin/sh") => Ok("sh"),
        Some("bash") | Some("/bin/bash") => Ok("bash"),
        Some("ash") | Some("/bin/ash") => Ok("ash"),
        Some(_) => Err(AppError::bad_request("shell must be sh, bash, or ash")),
    }
}

pub async fn exec_container_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(payload): Json<ContainerExecRequest>,
) -> Result<Json<ContainerExecResponse>, AppError> {
    let clean_id = validate_container_id(&id)?;
    let cmd_str = payload.command.trim();
    if cmd_str.is_empty() || cmd_str.len() > 4096 || cmd_str.contains('\0') {
        return Err(AppError::bad_request("command must be 1 to 4096 valid characters"));
    }
    let shell = validate_shell_name(payload.shell.as_deref())?;
    let workdir = match payload.workdir.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(w) if w.len() <= 512 && !w.contains('\0') && !w.contains('\n') && !w.contains('\r') => {
            Some(w.to_string())
        }
        Some(_) => return Err(AppError::bad_request("invalid workdir")),
        None => None,
    };

    state.docker.ensure_exists(clean_id).await?;
    let bin = find_docker_cli()
        .await
        .ok_or_else(|| AppError::service_unavailable("docker CLI not found on host"))?;

    let mut args = vec!["exec".to_string()];
    if let Some(ref w) = workdir {
        args.push("-w".to_string());
        args.push(w.clone());
    }
    args.push(clean_id.to_string());
    args.push(shell.to_string());
    args.push("-c".to_string());
    args.push(cmd_str.to_string());

    let output = tokio::time::timeout(
        Duration::from_secs(30),
        Command::new(bin).args(&args).output(),
    )
    .await
    .map_err(|_| AppError::bad_request("container command timed out after 30s"))?
    .map_err(|e| AppError::service_unavailable(format!("failed to run docker exec: {e}")))?;

    let cap_text = |bytes: &[u8]| -> String {
        let s = String::from_utf8_lossy(bytes);
        if s.len() > 65_536 {
            let mut out: String = s.chars().take(65_000).collect();
            out.push_str("\n...[output truncated]...");
            out
        } else {
            s.to_string()
        }
    };

    Ok(Json(ContainerExecResponse {
        exit_code: output.status.code().unwrap_or(-1),
        stdout: cap_text(&output.stdout),
        stderr: cap_text(&output.stderr),
    }))
}

pub async fn docker_resources_handler() -> Result<Json<DockerResourcesResponse>, AppError> {
    let mut networks = Vec::new();
    let mut volumes = Vec::new();
    let mut disk = Vec::new();

    if let Ok(docker) = Docker::connect_with_local_defaults() {
        if let Ok(nets) = docker
            .list_networks(None::<ListNetworksOptions<String>>)
            .await
        {
            for n in nets {
                let id = n
                    .id
                    .unwrap_or_default()
                    .chars()
                    .take(12)
                    .collect::<String>();
                let name = n.name.unwrap_or_default();
                let driver = n.driver.unwrap_or_default();
                let scope = n.scope.unwrap_or_default();
                let subnet = n
                    .ipam
                    .and_then(|ipam| ipam.config)
                    .and_then(|cfgs| cfgs.into_iter().find_map(|c| c.subnet));
                let containers = n.containers.map(|m| m.len()).unwrap_or(0);
                networks.push(DockerNetworkInfo {
                    id,
                    name,
                    driver,
                    scope,
                    subnet,
                    containers,
                });
            }
            networks.sort_by(|a, b| a.name.cmp(&b.name));
        }

        if let Ok(vols) = docker
            .list_volumes(None::<ListVolumesOptions<String>>)
            .await
        {
            if let Some(list) = vols.volumes {
                for v in list {
                    volumes.push(DockerVolumeInfo {
                        name: v.name,
                        driver: v.driver,
                        mountpoint: v.mountpoint,
                    });
                }
                volumes.sort_by(|a, b| a.name.cmp(&b.name));
            }
        }
    }

    if let Some(bin) = find_docker_cli().await {
        if let Ok(Ok(out)) = tokio::time::timeout(
            Duration::from_secs(10),
            Command::new(bin)
                .args(["system", "df", "--format", "{{json .}}"])
                .output(),
        )
        .await
        {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(line.trim()) {
                        let kind = val
                            .get("Type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        if kind.is_empty() {
                            continue;
                        }
                        disk.push(DockerDiskEntry {
                            kind,
                            total: val
                                .get("TotalCount")
                                .and_then(|v| v.as_str())
                                .unwrap_or("0")
                                .to_string(),
                            active: val
                                .get("Active")
                                .and_then(|v| v.as_str())
                                .unwrap_or("0")
                                .to_string(),
                            size: val
                                .get("Size")
                                .and_then(|v| v.as_str())
                                .unwrap_or("0B")
                                .to_string(),
                            reclaimable: val
                                .get("Reclaimable")
                                .and_then(|v| v.as_str())
                                .unwrap_or("0B")
                                .to_string(),
                        });
                    }
                }
            }
        }
    }

    Ok(Json(DockerResourcesResponse {
        networks,
        volumes,
        disk,
    }))
}

pub async fn docker_prune_handler(
    Json(payload): Json<DockerPruneRequest>,
) -> Result<Json<DockerPruneResponse>, AppError> {
    let target = payload.target.trim().to_ascii_lowercase();
    let args: Vec<&str> = match target.as_str() {
        "images" => vec!["image", "prune", "-a", "-f"],
        "volumes" => vec!["volume", "prune", "-f"],
        "networks" => vec!["network", "prune", "-f"],
        "all" => vec!["system", "prune", "-f"],
        _ => {
            return Err(AppError::bad_request(
                "target must be images, volumes, networks, or all",
            ));
        }
    };

    let bin = find_docker_cli()
        .await
        .ok_or_else(|| AppError::service_unavailable("docker CLI not found on host"))?;

    let out = tokio::time::timeout(
        Duration::from_secs(60),
        Command::new(bin).args(&args).output(),
    )
    .await
    .map_err(|_| AppError::service_unavailable("docker prune timed out"))?
    .map_err(|e| AppError::service_unavailable(format!("docker prune failed: {e}")))?;

    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(AppError::bad_request(if err.is_empty() {
            "docker prune failed".to_string()
        } else {
            err
        }));
    }

    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(Json(DockerPruneResponse {
        target,
        output: if stdout.is_empty() {
            "Nothing to reclaim.".to_string()
        } else {
            stdout
        },
    }))
}
