pub mod alerts;
pub mod apps;
pub mod auth;
pub mod backup;
pub mod db;
pub mod docker;
pub mod error;
pub mod files;
pub mod health;
pub mod mounts;
pub mod nodes;
pub mod settings;
pub mod speedtest;
pub mod state;
pub mod stats;
pub mod systemd;
pub mod web;

use axum::{
    extract::{DefaultBodyLimit, Request},
    http::{header, HeaderValue},
    middleware::{self, Next},
    response::Response,
    routing::{delete, get, post, put},
    Router,
};
use tower_http::trace::TraceLayer;

use crate::state::AppState;

async fn security_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data: blob: https://cdn.jsdelivr.net https://raw.githubusercontent.com; connect-src 'self'; frame-ancestors 'none'",
        ),
    );
    response
}

pub fn build_router(state: AppState) -> Router {
    let protected_routes = Router::new()
        .route("/api/auth/me", get(auth::me_handler))
        .route("/api/auth/password", post(auth::change_password_handler))
        .route("/api/auth/setup", post(auth::initial_setup_handler))
        .route("/api/stats", get(stats::stats_handler))
        .route("/api/processes", get(stats::processes_handler))
        .route("/api/containers", get(docker::list_containers_handler))
        .route(
            "/api/containers/{id}/logs",
            get(docker::container_logs_handler),
        )
        .route(
            "/api/containers/{id}/exec",
            post(docker::exec_container_handler),
        )
        .route("/api/docker/resources", get(docker::docker_resources_handler))
        .route("/api/docker/prune", post(docker::docker_prune_handler))
        .route(
            "/api/systemd/services",
            get(systemd::list_systemd_services_handler),
        )
        .route(
            "/api/systemd/services/{unit}/logs",
            get(systemd::systemd_service_logs_handler),
        )
        .route(
            "/api/systemd/services/{unit}/restart",
            post(systemd::restart_systemd_service_handler),
        )
        .route(
            "/api/net/speedtest",
            get(speedtest::get_speedtest_handler),
        )
        .route(
            "/api/net/speedtest/run",
            post(speedtest::run_speedtest_handler),
        )
        .route(
            "/api/containers/{id}/start",
            post(docker::start_container_handler),
        )
        .route(
            "/api/containers/{id}/stop",
            post(docker::stop_container_handler),
        )
        .route(
            "/api/containers/{id}/restart",
            post(docker::restart_container_handler),
        )
        .route("/api/containers/{id}", delete(docker::remove_container_handler))
        .route("/api/apps", get(apps::list_apps_handler))
        .route(
            "/api/apps/stores",
            get(apps::list_app_stores_handler).post(apps::add_app_store_handler),
        )
        .route("/api/apps/stores/sync", post(apps::sync_app_stores_handler))
        .route(
            "/api/apps/stores/{id}",
            delete(apps::delete_app_store_handler),
        )
        .route(
            "/api/apps/jobs",
            get(apps::list_install_jobs_handler).delete(apps::clear_install_jobs_handler),
        )
        .route("/api/apps/{id}", get(apps::get_app_detail_handler))
        .route("/api/apps/install", post(apps::install_app_handler))
        .route("/api/apps/custom", post(apps::install_custom_app_handler))
        .route("/api/stacks", get(apps::list_stacks_handler))
        .route(
            "/api/stacks/check-updates",
            post(apps::check_stack_updates_handler),
        )
        .route(
            "/api/stacks/{name}/update",
            post(apps::update_stack_handler),
        )
        .route("/api/stacks/{name}", delete(apps::remove_stack_handler))
        .route(
            "/api/alerts/config",
            get(alerts::get_alert_config_handler).put(alerts::update_alert_config_handler),
        )
        .route("/api/alerts/test", post(alerts::test_alert_handler))
        .route(
            "/api/alerts/history",
            delete(alerts::clear_alert_history_handler),
        )
        .route("/api/mounts", get(mounts::list_mounts_handler))
        .route("/api/mounts", post(mounts::create_mount_handler))
        .route(
            "/api/mounts/{name}/mount",
            post(mounts::mount_existing_handler),
        )
        .route(
            "/api/mounts/{name}/unmount",
            post(mounts::unmount_existing_handler),
        )
        .route("/api/mounts/{name}", delete(mounts::delete_mount_handler))
        .route("/api/files/roots", get(files::list_file_roots_handler))
        .route("/api/files", get(files::list_files_handler))
        .route("/api/files/download", get(files::download_file_handler))
        .route("/api/files/content", get(files::read_file_content_handler))
        .route(
            "/api/files/upload",
            post(files::upload_file_handler).layer(DefaultBodyLimit::max(files::MAX_UPLOAD_BYTES)),
        )
        .route("/api/files", delete(files::delete_file_handler))
        .route("/api/files/mkdir", post(files::mkdir_handler))
        .route("/api/files/content", put(files::save_file_content_handler))
        .route("/api/files/rename", post(files::rename_file_handler))
        .route(
            "/api/settings/appearance",
            put(settings::update_appearance_handler),
        )
        .route(
            "/api/settings/wallpaper",
            post(settings::upload_wallpaper_handler)
                .layer(DefaultBodyLimit::max(settings::MAX_WALLPAPER_BYTES)),
        )
        .route(
            "/api/settings/avatar",
            post(settings::upload_avatar_handler)
                .layer(DefaultBodyLimit::max(settings::MAX_AVATAR_BYTES)),
        )
        .route(
            "/api/backup/config",
            get(backup::get_backup_config_handler).put(backup::update_backup_config_handler),
        )
        .route(
            "/api/backup/telegram/test",
            post(backup::test_telegram_handler),
        )
        .route("/api/backup/detect", post(backup::detect_backup_targets_handler))
        .route("/api/backup/browse", get(backup::browse_backup_path_handler))
        .route(
            "/api/backup/targets",
            get(backup::list_backup_targets_handler).post(backup::create_backup_target_handler),
        )
        .route(
            "/api/backup/targets/{id}",
            put(backup::update_backup_target_handler).delete(backup::delete_backup_target_handler),
        )
        .route("/api/backup/run", post(backup::run_backup_handler))
        .route("/api/backup/runs", get(backup::list_backup_runs_handler))
        .route(
            "/api/backup/runs/{id}/restore",
            post(backup::restore_backup_run_handler),
        )
        .route(
            "/api/backup/runs/{id}",
            delete(backup::delete_backup_run_handler),
        )
        .route(
            "/api/nodes",
            get(nodes::list_nodes_handler).post(nodes::create_node_handler),
        )
        .route("/api/nodes/refresh", post(nodes::refresh_nodes_handler))
        .route(
            "/api/nodes/tailscale-peers",
            get(nodes::list_tailscale_peers_handler),
        )
        .route(
            "/api/nodes/quick-join",
            post(nodes::quick_join_node_handler),
        )
        .route(
            "/api/nodes/sync-telegram-all",
            post(nodes::sync_telegram_to_all_nodes_handler),
        )
        .route(
            "/api/nodes/self-token",
            get(nodes::get_self_node_token_handler).delete(nodes::disable_self_node_token_handler),
        )
        .route(
            "/api/nodes/self-token/rotate",
            post(nodes::rotate_self_node_token_handler),
        )
        .route(
            "/api/nodes/{id}",
            put(nodes::update_node_handler).delete(nodes::delete_node_handler),
        )
        .route("/api/nodes/{id}/test", post(nodes::test_node_handler))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            nodes::node_proxy_middleware,
        ))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_auth,
        ));

    Router::new()
        .route("/", get(web::index_handler))
        .route("/styles.css", get(web::styles_handler))
        .route("/app.js", get(web::app_js_handler))
        .route("/api/health", get(health::health_handler))
        .route("/api/login", post(auth::login_handler))
        .route("/api/logout", post(auth::logout_handler))
        .route(
            "/api/settings/appearance",
            get(settings::get_appearance_handler),
        )
        .route(
            "/api/settings/wallpaper",
            get(settings::get_wallpaper_handler),
        )
        .route(
            "/api/settings/avatar",
            get(settings::get_avatar_handler),
        )
        .merge(protected_routes)
        .with_state(state)
        .layer(middleware::from_fn(security_headers))
        .layer(TraceLayer::new_for_http())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use axum::{
        body::{Body, Bytes},
        http::{header, Request, StatusCode},
        middleware, Extension, Json,
    };
    use futures_util::{stream, StreamExt};
    use http_body_util::BodyExt;
    use serde_json::{json, Value};
    use tower::ServiceExt;

    use crate::apps::{build_env_file, validate_template_id, AppStore, ComposeRunner};
    use crate::auth::{hash_password, require_auth, verify_password, AuthUser};
    use crate::db::Database;
    use crate::docker::{
        validate_container_id, validate_tail, with_idle_timeout, BoxFuture, ContainerInfo,
        DockerService, LogByteStream,
    };
    use crate::error::AppError;
    use crate::files::{validate_entry_name, validate_raw_path, FileManager};
    use crate::mounts::{
        parse_proc_mounts, validate_config_entries, validate_mount_name, validate_provider,
        MountManager, MountRunner,
    };
    use crate::settings::WallpaperStore;

    struct MockDocker {
        containers: Mutex<Vec<ContainerInfo>>,
    }

    impl MockDocker {
        fn seeded() -> Arc<Self> {
            Arc::new(Self {
                containers: Mutex::new(vec![ContainerInfo {
                    id: "abc123def456".to_string(),
                    name: "nginx".to_string(),
                    image: "nginx:latest".to_string(),
                    state: "running".to_string(),
                    ip_addresses: vec!["172.17.0.2".to_string()],
                    ports: vec!["80:80".to_string()],
                    created: 1_700_000_000,
                }]),
            })
        }
    }

    impl DockerService for MockDocker {
        fn list_containers(&self) -> BoxFuture<'_, Result<Vec<ContainerInfo>, AppError>> {
            Box::pin(async move {
                let guard = self.containers.lock().unwrap();
                Ok(guard.clone())
            })
        }

        fn ensure_exists<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                let guard = self.containers.lock().unwrap();
                if guard.iter().any(|c| c.id == id || c.name == id) {
                    Ok(())
                } else {
                    Err(AppError::not_found("container not found"))
                }
            })
        }

        fn start_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                let mut guard = self.containers.lock().unwrap();
                if let Some(c) = guard.iter_mut().find(|c| c.id == id || c.name == id) {
                    c.state = "running".to_string();
                    Ok(())
                } else {
                    Err(AppError::not_found("container not found"))
                }
            })
        }

        fn stop_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                let mut guard = self.containers.lock().unwrap();
                if let Some(c) = guard.iter_mut().find(|c| c.id == id || c.name == id) {
                    c.state = "exited".to_string();
                    Ok(())
                } else {
                    Err(AppError::not_found("container not found"))
                }
            })
        }

        fn restart_container<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                let mut guard = self.containers.lock().unwrap();
                if let Some(c) = guard.iter_mut().find(|c| c.id == id || c.name == id) {
                    c.state = "running".to_string();
                    Ok(())
                } else {
                    Err(AppError::not_found("container not found"))
                }
            })
        }

        fn remove_container<'a>(
            &'a self,
            id: &'a str,
            _force: bool,
        ) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                let mut guard = self.containers.lock().unwrap();
                let before = guard.len();
                guard.retain(|c| c.id != id && c.name != id);
                if guard.len() < before {
                    Ok(())
                } else {
                    Err(AppError::not_found("container not found"))
                }
            })
        }

        fn stream_logs<'a>(
            &'a self,
            id: &'a str,
            tail: u32,
        ) -> BoxFuture<'a, Result<LogByteStream, AppError>> {
            Box::pin(async move {
                let line = format!("log:{id}:tail={tail}\n");
                let s = stream::iter(vec![Ok(Bytes::from(line))]);
                Ok(Box::pin(s) as LogByteStream)
            })
        }
    }

    struct MockComposeRunner {
        invocations: Mutex<Vec<std::path::PathBuf>>,
        down_invocations: Mutex<Vec<std::path::PathBuf>>,
    }

    impl MockComposeRunner {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                invocations: Mutex::new(Vec::new()),
                down_invocations: Mutex::new(Vec::new()),
            })
        }
    }

    impl ComposeRunner for MockComposeRunner {
        fn compose_up<'a>(&'a self, stack_dir: &'a std::path::Path) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                self.invocations
                    .lock()
                    .unwrap()
                    .push(stack_dir.to_path_buf());
                Ok(())
            })
        }

        fn compose_down<'a>(&'a self, stack_dir: &'a std::path::Path) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                self.down_invocations
                    .lock()
                    .unwrap()
                    .push(stack_dir.to_path_buf());
                Ok(())
            })
        }
    }

    struct MockMountRunner {
        mounted: Mutex<std::collections::HashSet<String>>,
    }

    impl MockMountRunner {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                mounted: Mutex::new(std::collections::HashSet::new()),
            })
        }
    }

    impl MountRunner for MockMountRunner {
        fn rclone_available(&self) -> BoxFuture<'_, bool> {
            Box::pin(async move { true })
        }

        fn fuse_available(&self) -> BoxFuture<'_, bool> {
            Box::pin(async move { true })
        }

        fn obscure_password<'a>(&'a self, raw: &'a str) -> BoxFuture<'a, Result<String, AppError>> {
            Box::pin(async move { Ok(format!("obscured_{raw}")) })
        }

        fn mount_remote<'a>(
            &'a self,
            _config_path: &'a std::path::Path,
            _remote_spec: &'a str,
            mount_point: &'a std::path::Path,
        ) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                self.mounted
                    .lock()
                    .unwrap()
                    .insert(mount_point.to_string_lossy().to_string());
                Ok(())
            })
        }

        fn unmount_path<'a>(
            &'a self,
            mount_point: &'a std::path::Path,
        ) -> BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                self.mounted
                    .lock()
                    .unwrap()
                    .remove(&mount_point.to_string_lossy().to_string());
                Ok(())
            })
        }

        fn active_mount_points(&self) -> BoxFuture<'_, std::collections::HashSet<String>> {
            Box::pin(async move { self.mounted.lock().unwrap().clone() })
        }
    }

    fn test_mounts(base: &std::path::Path) -> MountManager {
        MountManager::new(
            base.join("mounts"),
            base.join("rclone.conf"),
            MockMountRunner::new(),
        )
    }

    fn test_state_with_admin() -> AppState {
        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");
        let base = std::env::temp_dir().join(format!(
            "amoydash-test-{}",
            crate::auth::generate_session_token()
        ));
        let apps = AppStore::with_stacks_dir(base.join("stacks"), MockComposeRunner::new());
        let files = FileManager::new(vec![std::env::temp_dir()]);
        let wallpapers = WallpaperStore::new(base.join("wallpapers"));
        let mounts = test_mounts(&base);
        AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts)
    }

    fn seed_session(state: &AppState, token: &str) {
        let user = state.db.find_user_by_username("admin").unwrap().unwrap();
        state.db.create_session(token, user.id, 3600).unwrap();
    }

    async fn read_json_body(response: axum::response::Response) -> Value {
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("collect body")
            .to_bytes();
        serde_json::from_slice(&bytes).expect("parse json body")
    }

    async fn read_text_body(response: axum::response::Response) -> String {
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("collect body")
            .to_bytes();
        String::from_utf8(bytes.to_vec()).expect("utf8 body")
    }

    #[tokio::test]
    async fn health_endpoint_returns_ok_and_version() {
        let app = build_router(test_state_with_admin());
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = read_json_body(response).await;
        assert_eq!(body["status"], "ok");
        assert_eq!(body["version"], env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn argon2id_password_hashing_and_verification() {
        let hash = hash_password("correct-horse-battery").expect("hash");
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("correct-horse-battery", &hash));
        assert!(!verify_password("wrong-password", &hash));
    }

    #[test]
    fn sqlite_settings_crud_works() {
        let db = Database::open_in_memory().expect("in-memory db");
        assert_eq!(db.get_setting("theme").unwrap(), None);
        db.set_setting("theme", "dark").unwrap();
        assert_eq!(db.get_setting("theme").unwrap(), Some("dark".to_string()));
        db.set_setting("theme", "light").unwrap();
        assert_eq!(db.get_setting("theme").unwrap(), Some("light".to_string()));
    }

    #[tokio::test]
    async fn login_success_sets_secure_cookie_and_logout_revokes_session() {
        let state = test_state_with_admin();
        let app = build_router(state.clone());

        let login_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "username": "admin", "password": "supersecret" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(login_res.status(), StatusCode::OK);
        let set_cookie = login_res
            .headers()
            .get(header::SET_COOKIE)
            .expect("set-cookie header")
            .to_str()
            .unwrap()
            .to_string();

        assert!(set_cookie.starts_with("session="));
        assert!(set_cookie.contains("HttpOnly"));
        assert!(set_cookie.contains("SameSite=Strict"));
        assert!(set_cookie.contains("Secure"));
        assert!(set_cookie.contains("Max-Age=86400"));

        let cookie_pair = set_cookie.split(';').next().unwrap().to_string();
        let token = cookie_pair.strip_prefix("session=").unwrap().to_string();
        assert!(state.db.find_valid_session(&token).unwrap().is_some());

        let logout_res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/logout")
                    .header(header::COOKIE, cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(logout_res.status(), StatusCode::OK);
        let cleared_cookie = logout_res
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap();
        assert!(cleared_cookie.contains("Max-Age=0"));
        assert!(state.db.find_valid_session(&token).unwrap().is_none());
    }

    #[tokio::test]
    async fn login_rejects_invalid_credentials_and_empty_input() {
        let app = build_router(test_state_with_admin());

        let empty_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "username": "", "password": "supersecret" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(empty_res.status(), StatusCode::BAD_REQUEST);
        let empty_body = read_json_body(empty_res).await;
        assert!(empty_body["error"].is_string());

        let wrong_res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "username": "admin", "password": "wrong" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(wrong_res.status(), StatusCode::UNAUTHORIZED);
        let wrong_body = read_json_body(wrong_res).await;
        assert_eq!(wrong_body["error"], "invalid credentials");
    }

    #[tokio::test]
    async fn login_rate_limits_after_five_attempts() {
        let app = build_router(test_state_with_admin());

        for _ in 0..5 {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/login")
                        .header(header::CONTENT_TYPE, "application/json")
                        .header("x-real-ip", "10.0.0.1")
                        .body(Body::from(
                            json!({ "username": "admin", "password": "wrong" }).to_string(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        }

        let limited = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header("x-real-ip", "10.0.0.1")
                    .body(Body::from(
                        json!({ "username": "admin", "password": "supersecret" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn auth_middleware_blocks_unauthenticated_and_allows_valid_session() {
        let state = test_state_with_admin();
        let protected = Router::new()
            .route(
                "/api/protected",
                get(|Extension(user): Extension<AuthUser>| async move {
                    Json(json!({ "username": user.username }))
                }),
            )
            .route_layer(middleware::from_fn_with_state(state.clone(), require_auth))
            .with_state(state.clone());

        let unauth = protected
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/protected")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        seed_session(&state, "valid-test-token");

        let authed = protected
            .oneshot(
                Request::builder()
                    .uri("/api/protected")
                    .header(header::COOKIE, "session=valid-test-token")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(authed.status(), StatusCode::OK);
        let body = read_json_body(authed).await;
        assert_eq!(body["username"], "admin");
    }

    #[tokio::test]
    async fn containers_list_returns_expected_contract() {
        let state = test_state_with_admin();
        seed_session(&state, "list-session");
        let app = build_router(state);
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/api/containers")
                    .header(header::COOKIE, "session=list-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::OK);
        let body = read_json_body(res).await;
        assert_eq!(body[0]["id"], "abc123def456");
        assert_eq!(body[0]["name"], "nginx");
        assert_eq!(body[0]["image"], "nginx:latest");
        assert_eq!(body[0]["state"], "running");
        assert_eq!(body[0]["ports"][0], "80:80");
        assert_eq!(body[0]["created"], 1_700_000_000);
    }

    #[tokio::test]
    async fn container_mutations_require_auth_and_validate_existence() {
        let state = test_state_with_admin();
        seed_session(&state, "docker-session");
        let app = build_router(state);

        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/containers/abc123def456/stop")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/containers/nonexistent/stop")
                    .header(header::COOKIE, "session=docker-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);

        let stop_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/containers/abc123def456/stop")
                    .header(header::COOKIE, "session=docker-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stop_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(stop_res).await["status"], "stopped");

        let start_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/containers/abc123def456/start")
                    .header(header::COOKIE, "session=docker-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(start_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(start_res).await["status"], "started");

        let restart_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/containers/abc123def456/restart")
                    .header(header::COOKIE, "session=docker-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(restart_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(restart_res).await["status"], "restarted");

        let remove_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/containers/abc123def456")
                    .header(header::COOKIE, "session=docker-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(remove_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(remove_res).await["status"], "removed");

        let list_after = app
            .oneshot(
                Request::builder()
                    .uri("/api/containers")
                    .header(header::COOKIE, "session=docker-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(read_json_body(list_after).await.as_array().unwrap().len(), 0);
    }

    #[tokio::test]
    async fn container_logs_streams_text_and_enforces_tail_limit() {
        let state = test_state_with_admin();
        seed_session(&state, "logs-session");
        let app = build_router(state);

        let ok_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/containers/abc123def456/logs?tail=50")
                    .header(header::COOKIE, "session=logs-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_res.status(), StatusCode::OK);
        assert_eq!(
            ok_res.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/plain; charset=utf-8"
        );
        assert_eq!(read_text_body(ok_res).await, "log:abc123def456:tail=50\n");

        let too_large = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/containers/abc123def456/logs?tail=2001")
                    .header(header::COOKIE, "session=logs-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(too_large.status(), StatusCode::BAD_REQUEST);

        let missing = app
            .oneshot(
                Request::builder()
                    .uri("/api/containers/doesnotexist/logs?tail=10")
                    .header(header::COOKIE, "session=logs-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }

    #[test]
    fn docker_validators_reject_invalid_ids_and_tails() {
        assert!(validate_container_id("nginx_1.0-prod").is_ok());
        assert!(validate_container_id("../etc").is_err());
        assert!(validate_container_id("bad;id").is_err());
        assert!(validate_tail(None).is_ok());
        assert!(validate_tail(Some(2000)).is_ok());
        assert!(validate_tail(Some(0)).is_err());
        assert!(validate_tail(Some(2001)).is_err());
    }

    #[tokio::test]
    async fn log_stream_closes_after_idle_timeout() {
        let pending_stream = Box::pin(stream::pending::<Result<Bytes, std::io::Error>>())
            as LogByteStream;
        let mut bounded = with_idle_timeout(pending_stream, Duration::from_millis(30));
        assert!(bounded.next().await.is_none());
    }

    #[test]
    fn stats_parsers_handle_proc_formats_accurately() {
        let stat_1 = "cpu  100 0 50 850 0 0 0 0 0 0\ncpu0 100 0 50 850 0 0 0 0 0 0\n";
        let stat_2 = "cpu  120 0 55 925 0 0 0 0 0 0\ncpu0 120 0 55 925 0 0 0 0 0 0\n";
        let s1 = crate::stats::parse_proc_stat(stat_1).unwrap();
        let s2 = crate::stats::parse_proc_stat(stat_2).unwrap();
        assert_eq!(crate::stats::compute_cpu_percent(s1, s2), 25.0);

        let meminfo = "MemTotal:        4000000 kB\nMemFree:         1000000 kB\nMemAvailable:    2800000 kB\n";
        let mem = crate::stats::parse_proc_meminfo(meminfo).unwrap();
        assert_eq!(mem.total, 4_000_000 * 1024);
        assert_eq!(mem.free, 2_800_000 * 1024);
        assert_eq!(mem.used, 1_200_000 * 1024);
        assert_eq!(mem.percent, 30.0);

        let net_dev = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 999999 10 0 0 0 0 0 0 999999 10 0 0 0 0 0 0
  eth0: 123456 10 0 0 0 0 0 0 654321 10 0 0 0 0 0 0
  eth1: 100000 10 0 0 0 0 0 0 200000 10 0 0 0 0 0 0
";
        let net = crate::stats::parse_proc_net_dev(net_dev);
        assert_eq!(net.rx_bytes, 223_456);
        assert_eq!(net.tx_bytes, 854_321);

        assert_eq!(crate::stats::parse_proc_uptime("3661.42 7100.10\n"), 3661);
        assert_eq!(
            crate::stats::parse_proc_loadavg("0.45 0.30 0.15 1/120 500\n"),
            [0.45, 0.30, 0.15]
        );
        let proc_status = "Name:\tnginx\nState:\tS (sleeping)\nVmRSS:\t   24576 kB\n";
        let proc_info = crate::stats::parse_proc_status(42, proc_status).unwrap();
        assert_eq!(proc_info.name, "nginx");
        assert_eq!(proc_info.state, "sleeping");
        assert_eq!(proc_info.memory_kb, 24576);
    }

    #[tokio::test]
    async fn stats_endpoint_returns_expected_json_shape() {
        let state = test_state_with_admin();
        seed_session(&state, "stats-session");
        let app = build_router(state);

        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/stats")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let me_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/auth/me")
                    .header(header::COOKIE, "session=stats-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(me_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(me_res).await["username"], "admin");

        let res = app
            .oneshot(
                Request::builder()
                    .uri("/api/stats")
                    .header(header::COOKIE, "session=stats-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::OK);
        let body = read_json_body(res).await;
        assert!(body["cpu_percent"].is_number());
        assert!(body["memory"]["total"].is_u64());
        assert!(body["memory"]["used"].is_u64());
        assert!(body["memory"]["free"].is_u64());
        assert!(body["memory"]["percent"].is_number());
        assert!(body["disk"]["total"].is_u64());
        assert!(body["disk"]["used"].is_u64());
        assert!(body["disk"]["free"].is_u64());
        assert!(body["disk"]["percent"].is_number());
        assert!(body["network"]["rx_bytes"].is_u64());
        assert!(body["network"]["tx_bytes"].is_u64());
    }

    #[tokio::test]
    async fn apps_list_returns_embedded_templates() {
        let state = test_state_with_admin();
        seed_session(&state, "apps-list-session");
        let app = build_router(state);
        let res = app
            .oneshot(
                Request::builder()
                    .uri("/api/apps")
                    .header(header::COOKIE, "session=apps-list-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::OK);
        let body = read_json_body(res).await;
        let arr = body.as_array().unwrap();
        assert!(arr.len() >= 3);
        assert_eq!(arr[0]["id"], "nginx");
        assert!(arr[0]["name"].is_string());
        assert!(arr[0]["description"].is_string());
        assert!(arr[0]["compose_url"].is_string());
        assert!(arr[0].get("compose_yaml").is_none());
    }

    #[tokio::test]
    async fn apps_install_requires_auth_writes_stack_and_validates_input() {
        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");
        let stacks_dir = std::env::temp_dir().join(format!(
            "amoydash-install-test-{}",
            crate::auth::generate_session_token()
        ));
        let runner = MockComposeRunner::new();
        let apps = AppStore::with_stacks_dir(stacks_dir.clone(), runner.clone());
        let files = FileManager::new(vec![std::env::temp_dir()]);
        let wallpapers = WallpaperStore::new(stacks_dir.join("wallpapers"));
        let mounts = test_mounts(&stacks_dir);
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts);
        seed_session(&state, "apps-session");
        let app = build_router(state);

        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/apps/install")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(json!({ "id": "nginx" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        let bad_var = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/apps/install")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=apps-session")
                    .body(Body::from(
                        json!({ "id": "nginx", "variables": { "PORT": "8080\nINJECT=1" } })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_var.status(), StatusCode::BAD_REQUEST);

        let unknown = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/apps/install")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=apps-session")
                    .body(Body::from(json!({ "id": "unknown-app" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);

        let ok = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/apps/install")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=apps-session")
                    .body(Body::from(
                        json!({ "id": "nginx", "variables": { "PORT": "8088" } }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok.status(), StatusCode::OK);
        let body = read_json_body(ok).await;
        assert_eq!(body["success"], true);

        let expected_dir = stacks_dir.join("nginx");
        assert!(expected_dir.join("docker-compose.yml").exists());
        let env_text = std::fs::read_to_string(expected_dir.join(".env")).unwrap();
        assert_eq!(env_text, "PORT=8088\n");
        assert_eq!(runner.invocations.lock().unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&stacks_dir);
    }

    #[test]
    fn app_store_validators_block_unsafe_inputs() {
        assert!(validate_template_id("nginx").is_ok());
        assert!(validate_template_id("../etc").is_err());
        assert!(validate_template_id("NGINX").is_err());

        let mut bad_vars = std::collections::HashMap::new();
        bad_vars.insert("bad-key".to_string(), "1".to_string());
        assert!(build_env_file(&bad_vars).is_err());
    }

    #[test]
    fn file_path_sanitizer_blocks_traversal_and_outside_roots() {
        assert!(validate_raw_path("../etc/passwd").is_err());
        assert!(validate_raw_path("/opt/app/../../etc").is_err());
        assert!(validate_raw_path("/opt/bad\0path").is_err());
        assert!(validate_entry_name("..").is_err());
        assert!(validate_entry_name("a/b").is_err());
        assert!(validate_entry_name("report.txt").is_ok());

        let root = std::env::temp_dir().join(format!(
            "amoydash-fm-unit-{}",
            crate::auth::generate_session_token()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let fm = FileManager::new(vec![root.clone()]);

        assert!(fm.sanitize_existing(root.to_str().unwrap()).is_ok());
        assert!(fm
            .sanitize_existing(std::env::temp_dir().to_str().unwrap())
            .is_err());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn file_manager_endpoints_enforce_auth_and_crud_flow() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-fm-e2e-{}",
            crate::auth::generate_session_token()
        ));
        std::fs::create_dir_all(&root).unwrap();

        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");
        let apps = AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new());
        let files = FileManager::new(vec![root.clone()]);
        let wallpapers = WallpaperStore::new(root.join("wallpapers"));
        let mounts = test_mounts(&root);
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts);
        seed_session(&state, "files-session");
        let app = build_router(state);

        let root_str = root.to_string_lossy().replace('\\', "/");
        let subdir_str = format!("{root_str}/docs");

        let unauth_mkdir = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/files/mkdir?path={subdir_str}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_mkdir.status(), StatusCode::UNAUTHORIZED);

        let mkdir_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/files/mkdir?path={subdir_str}"))
                    .header(header::COOKIE, "session=files-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(mkdir_res.status(), StatusCode::OK);

        let boundary = "amoydashboundary";
        let multipart_body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"hello.txt\"\r\nContent-Type: text/plain\r\n\r\nhello amoydash\r\n--{boundary}--\r\n"
        );
        let upload_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/api/files/upload?path={subdir_str}"))
                    .header(header::COOKIE, "session=files-session")
                    .header(
                        header::CONTENT_TYPE,
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(multipart_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upload_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(upload_res).await["uploaded"][0], "hello.txt");

        let list_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/files?path={subdir_str}"))
                    .header(header::COOKIE, "session=files-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_body = read_json_body(list_res).await;
        assert_eq!(list_body[0]["name"], "hello.txt");
        assert_eq!(list_body[0]["type"], "file");

        let download_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/files/download?path={subdir_str}/hello.txt"))
                    .header(header::COOKIE, "session=files-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(download_res.status(), StatusCode::OK);
        assert_eq!(read_text_body(download_res).await, "hello amoydash");

        let traversal = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/files?path={subdir_str}/../../"))
                    .header(header::COOKIE, "session=files-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(traversal.status(), StatusCode::BAD_REQUEST);

        let delete_res = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/files?path={subdir_str}/hello.txt"))
                    .header(header::COOKIE, "session=files-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(delete_res.status(), StatusCode::OK);
        assert!(!root.join("docs").join("hello.txt").exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn embedded_frontend_assets_and_security_headers_are_served() {
        let app = build_router(test_state_with_admin());

        let index_res = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(index_res.status(), StatusCode::OK);
        assert_eq!(
            index_res.headers().get(header::X_FRAME_OPTIONS).unwrap(),
            "DENY"
        );
        assert_eq!(
            index_res
                .headers()
                .get(header::X_CONTENT_TYPE_OPTIONS)
                .unwrap(),
            "nosniff"
        );
        assert!(read_text_body(index_res).await.contains("AmoyDash"));

        let css_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/styles.css")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(css_res.status(), StatusCode::OK);
        assert_eq!(
            css_res.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/css; charset=utf-8"
        );

        let js_res = app
            .oneshot(
                Request::builder()
                    .uri("/app.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(js_res.status(), StatusCode::OK);
        assert_eq!(
            js_res.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/javascript; charset=utf-8"
        );
    }

    #[tokio::test]
    async fn app_detail_custom_install_and_stacks_lifecycle_work() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-custom-apps-{}",
            crate::auth::generate_session_token()
        ));
        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");
        let runner = MockComposeRunner::new();
        let apps = AppStore::with_stacks_dir(root.join("stacks"), runner.clone());
        let files = FileManager::new(vec![root.clone()]);
        let wallpapers = WallpaperStore::new(root.join("wallpapers"));
        let mounts = test_mounts(&root);
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts);
        seed_session(&state, "custom-session");
        let app = build_router(state);

        let detail_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/apps/nginx")
                    .header(header::COOKIE, "session=custom-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(detail_res.status(), StatusCode::OK);
        let detail = read_json_body(detail_res).await;
        assert_eq!(detail["image"], "nginx:alpine");
        assert!(detail["compose_yaml"].as_str().unwrap().contains("services:"));

        let custom_form = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/apps/custom")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=custom-session")
                    .body(Body::from(
                        json!({
                            "name": "my-api",
                            "image": "ghcr.io/example/api:1.2",
                            "ports": [{ "host": 9000, "container": 8080, "protocol": "tcp" }],
                            "volumes": [{ "source": "api_data", "target": "/data" }],
                            "env": { "NODE_ENV": "production" },
                            "restart_policy": "always"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(custom_form.status(), StatusCode::OK);

        let stacks_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/stacks")
                    .header(header::COOKIE, "session=custom-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stacks_res.status(), StatusCode::OK);
        let stacks = read_json_body(stacks_res).await;
        assert_eq!(stacks.as_array().unwrap().len(), 1);
        assert_eq!(stacks[0]["name"], "my-api");
        assert!(stacks[0]["compose_yaml"]
            .as_str()
            .unwrap()
            .contains("9000:8080"));

        let del_res = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/stacks/my-api")
                    .header(header::COOKIE, "session=custom-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);
        assert_eq!(runner.down_invocations.lock().unwrap().len(), 1);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn file_manager_content_edit_and_rename_work() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-fm-edit-{}",
            crate::auth::generate_session_token()
        ));
        std::fs::create_dir_all(&root).unwrap();

        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");
        let apps = AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new());
        let files = FileManager::new(vec![root.clone()]);
        let wallpapers = WallpaperStore::new(root.join("wallpapers"));
        let mounts = test_mounts(&root);
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts);
        seed_session(&state, "edit-session");
        let app = build_router(state);

        let root_str = root.to_string_lossy().replace('\\', "/");
        let save_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/files/content?path={root_str}/config.env"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=edit-session")
                    .body(Body::from(json!({ "content": "PORT=8080\n" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(save_res.status(), StatusCode::OK);

        let read_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!("/api/files/content?path={root_str}/config.env"))
                    .header(header::COOKIE, "session=edit-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(read_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(read_res).await["content"], "PORT=8080\n");

        let rename_res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/files/rename")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=edit-session")
                    .body(Body::from(
                        json!({
                            "from": format!("{root_str}/config.env"),
                            "to": format!("{root_str}/app.env")
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rename_res.status(), StatusCode::OK);
        assert!(root.join("app.env").exists());

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn appearance_settings_and_wallpaper_upload_work() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-wallpaper-{}",
            crate::auth::generate_session_token()
        ));
        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");
        let apps = AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new());
        let files = FileManager::new(vec![root.clone()]);
        let wallpapers = WallpaperStore::new(root.join("wallpapers"));
        let mounts = test_mounts(&root);
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts);
        seed_session(&state, "wp-session");
        let app = build_router(state);

        let upd = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/settings/appearance")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=wp-session")
                    .body(Body::from(
                        json!({ "theme": "light", "ui_style": "soft", "accent_color": "#0969da", "blur": 12, "wallpaper_dim": 45 })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd.status(), StatusCode::OK);
        let body = read_json_body(upd).await;
        assert_eq!(body["theme"], "light");
        assert_eq!(body["ui_style"], "soft");
        assert_eq!(body["blur"], 12);
        assert_eq!(body["wallpaper_dim"], 45);

        let bad_dim = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/settings/appearance")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=wp-session")
                    .body(Body::from(json!({ "wallpaper_dim": 95 }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_dim.status(), StatusCode::BAD_REQUEST);

        let boundary = "wpboundary";
        let bad_payload = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"evil.svg\"\r\nContent-Type: image/svg+xml\r\n\r\n<svg></svg>\r\n--{boundary}--\r\n"
        );
        let reject_svg = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/settings/wallpaper")
                    .header(header::COOKIE, "session=wp-session")
                    .header(
                        header::CONTENT_TYPE,
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(bad_payload))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(reject_svg.status(), StatusCode::BAD_REQUEST);

        let mut png_body = Vec::new();
        png_body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"bg.png\"\r\nContent-Type: image/png\r\n\r\n"
            )
            .as_bytes(),
        );
        png_body.extend_from_slice(b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR");
        png_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let ok_avatar = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/settings/avatar")
                    .header(header::COOKIE, "session=wp-session")
                    .header(
                        header::CONTENT_TYPE,
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(png_body.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_avatar.status(), StatusCode::OK);

        let get_avatar = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/settings/avatar")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_avatar.status(), StatusCode::OK);

        let ok_wp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/settings/wallpaper")
                    .header(header::COOKIE, "session=wp-session")
                    .header(
                        header::CONTENT_TYPE,
                        format!("multipart/form-data; boundary={boundary}"),
                    )
                    .body(Body::from(png_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_wp.status(), StatusCode::OK);

        let get_wp = app
            .oneshot(
                Request::builder()
                    .uri("/api/settings/wallpaper")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_wp.status(), StatusCode::OK);
        assert_eq!(
            get_wp.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/png"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mount_validators_and_proc_mounts_parser_work() {
        assert!(validate_mount_name("gdrive-main").is_ok());
        assert!(validate_mount_name("../evil").is_err());
        assert!(validate_mount_name("MyDrive").is_err());
        assert!(validate_provider("drive").is_ok());
        assert!(validate_provider("s3").is_ok());
        assert!(validate_provider("ftp-unknown").is_err());

        let mut bad_cfg = std::collections::HashMap::new();
        bad_cfg.insert("token".to_string(), "ok\n[injected]".to_string());
        assert!(validate_config_entries(&bad_cfg).is_err());

        let sample = "gdrive: /mnt/amoydash/gdrive fuse.rclone rw,nosuid 0 0\n";
        let active = parse_proc_mounts(sample);
        assert!(active.contains("/mnt/amoydash/gdrive"));
    }

    #[tokio::test]
    async fn cloud_mounts_create_list_unmount_and_delete_work() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-mounts-e2e-{}",
            crate::auth::generate_session_token()
        ));
        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");
        let apps = AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new());
        let mounts = MountManager::new(
            root.join("mounts"),
            root.join("rclone.conf"),
            MockMountRunner::new(),
        );
        let files = FileManager::new(vec![root.clone()]);
        let wallpapers = WallpaperStore::new(root.join("wallpapers"));
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts);
        seed_session(&state, "mount-session");
        let app = build_router(state);

        let create_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/mounts")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=mount-session")
                    .body(Body::from(
                        json!({
                            "name": "gdrive",
                            "provider": "drive",
                            "remote_path": "Backups",
                            "config": {
                                "scope": "drive",
                                "token": "{\"access_token\":\"secret-token\"}"
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::OK);
        let created = read_json_body(create_res).await;
        assert_eq!(created["mounted"], true);

        let conf_text = std::fs::read_to_string(root.join("rclone.conf")).unwrap();
        assert!(conf_text.contains("[gdrive]"));
        assert!(conf_text.contains("type = drive"));

        let list_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/mounts")
                    .header(header::COOKIE, "session=mount-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_body = read_json_body(list_res).await;
        assert_eq!(list_body["items"][0]["name"], "gdrive");
        assert_eq!(list_body["items"][0]["mounted"], true);
        assert!(list_body["items"][0].get("config_json").is_none());

        let unmount_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/mounts/gdrive/unmount")
                    .header(header::COOKIE, "session=mount-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unmount_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(unmount_res).await["mounted"], false);

        let del_res = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/mounts/gdrive")
                    .header(header::COOKIE, "session=mount-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn change_password_verifies_current_and_updates_credentials() {
        let state = test_state_with_admin();
        seed_session(&state, "pw-session-keep");
        seed_session(&state, "pw-session-other");
        let app = build_router(state.clone());

        let short_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/password")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=pw-session-keep")
                    .body(Body::from(
                        json!({ "current_password": "supersecret", "new_password": "short" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(short_res.status(), StatusCode::BAD_REQUEST);

        let wrong_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/password")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=pw-session-keep")
                    .body(Body::from(
                        json!({ "current_password": "wrong", "new_password": "newstrongpass123" })
                            .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong_res.status(), StatusCode::UNAUTHORIZED);

        let ok_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/password")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=pw-session-keep")
                    .body(Body::from(
                        json!({
                            "current_password": "supersecret",
                            "new_password": "newstrongpass123"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_res.status(), StatusCode::OK);
        assert!(state.db.find_valid_session("pw-session-keep").unwrap().is_some());
        assert!(state.db.find_valid_session("pw-session-other").unwrap().is_none());

        let login_new = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        json!({ "username": "admin", "password": "newstrongpass123" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_new.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn initial_setup_updates_username_password_and_detects_occupied_port() {
        let state = test_state_with_admin();
        seed_session(&state, "setup-session");
        let app = build_router(state);

        let occupied = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let busy_port = occupied.local_addr().unwrap().port();

        let conflict_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/setup")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=setup-session")
                    .body(Body::from(
                        json!({
                            "username": "mamoy",
                            "new_password": "strongpassword99",
                            "port": busy_port
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(conflict_res.status(), StatusCode::BAD_REQUEST);

        drop(occupied);

        let ok_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/auth/setup")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=setup-session")
                    .body(Body::from(
                        json!({
                            "username": "mamoy",
                            "new_password": "strongpassword99",
                            "port": 8080
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_res.status(), StatusCode::OK);

        let me_res = app
            .oneshot(
                Request::builder()
                    .uri("/api/auth/me")
                    .header(header::COOKIE, "session=setup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let me_body = read_json_body(me_res).await;
        assert_eq!(me_body["username"], "mamoy");
        assert_eq!(me_body["onboarding_done"], true);
    }

    #[tokio::test]
    async fn async_install_job_tracks_progress_and_normalizes_bullets() {
        let normalized = crate::apps::normalize_compose_yaml(
            "services:\n  bot:\n    image: alpine\n    ports:\n      • \"8081:8081\"\n",
        );
        assert!(normalized.contains("      - \"8081:8081\""));

        let root = std::env::temp_dir().join(format!(
            "amoydash-jobs-{}",
            crate::auth::generate_session_token()
        ));
        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");
        let apps = AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new());
        let files = FileManager::new(vec![root.clone()]);
        let wallpapers = WallpaperStore::new(root.join("wallpapers"));
        let mounts = test_mounts(&root);
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts);
        seed_session(&state, "jobs-session");
        let app = build_router(state);

        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/apps/install?async=true")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=jobs-session")
                    .body(Body::from(json!({ "id": "nginx" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = read_json_body(res).await;
        assert!(body["job_id"].is_string());

        tokio::time::sleep(Duration::from_millis(60)).await;

        let jobs_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/apps/jobs")
                    .header(header::COOKIE, "session=jobs-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(jobs_res.status(), StatusCode::OK);
        let jobs = read_json_body(jobs_res).await;
        assert_eq!(jobs[0]["name"], "nginx");
        assert_eq!(jobs[0]["status"], "success");

        let clear_res = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/apps/jobs")
                    .header(header::COOKIE, "session=jobs-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(clear_res.status(), StatusCode::OK);
        assert_eq!(read_json_body(clear_res).await.as_array().unwrap().len(), 0);

        let _ = std::fs::remove_dir_all(&root);
    }

    struct MockHttpBackupRunner {
        sent_tokens: Mutex<Vec<String>>,
        volumes: Vec<String>,
    }

    impl MockHttpBackupRunner {
        fn new(volumes: Vec<String>) -> Self {
            Self {
                sent_tokens: Mutex::new(Vec::new()),
                volumes,
            }
        }
    }

    impl crate::backup::BackupRunner for MockHttpBackupRunner {
        fn run_cli_hook<'a>(
            &'a self,
            _operator_user: &'a str,
            _command: &'a str,
            _source_ref: &'a str,
            _output_pattern: Option<&'a str>,
            dest_dir: &'a std::path::Path,
        ) -> crate::backup::BoxFuture<'a, Result<crate::backup::CliHookOutput, AppError>> {
            Box::pin(async move {
                std::fs::create_dir_all(dest_dir).unwrap();
                std::fs::write(dest_dir.join("hook.txt"), b"hook").unwrap();
                Ok(crate::backup::CliHookOutput {
                    exit_code: 0,
                    stdout_tail: "ok".to_string(),
                    stderr_tail: String::new(),
                })
            })
        }

        fn backup_docker_volume<'a>(
            &'a self,
            _volume_name: &'a str,
            dest_tar_gz: &'a std::path::Path,
        ) -> crate::backup::BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                if let Some(parent) = dest_tar_gz.parent() {
                    std::fs::create_dir_all(parent).unwrap();
                }
                std::fs::write(dest_tar_gz, b"mock-vol").unwrap();
                Ok(())
            })
        }

        fn list_docker_volumes(&self) -> crate::backup::BoxFuture<'_, Result<Vec<String>, AppError>> {
            Box::pin(async move { Ok(self.volumes.clone()) })
        }

        fn detect_hermes_user_dir(
            &self,
            _operator_user: &str,
        ) -> crate::backup::BoxFuture<'_, Option<crate::backup::DetectedCliHint>> {
            Box::pin(async move { None })
        }

        fn send_telegram_message<'a>(
            &'a self,
            _api_base_url: &'a str,
            bot_token: &'a str,
            _chat_id: &'a str,
            _text: &'a str,
        ) -> crate::backup::BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move {
                self.sent_tokens.lock().unwrap().push(bot_token.to_string());
                Ok(())
            })
        }

        fn send_telegram_document<'a>(
            &'a self,
            _api_base_url: &'a str,
            bot_token: &'a str,
            _chat_id: &'a str,
            _archive_path: &'a std::path::Path,
            _caption: &'a str,
        ) -> crate::backup::BoxFuture<'a, Result<i64, AppError>> {
            Box::pin(async move {
                self.sent_tokens.lock().unwrap().push(bot_token.to_string());
                Ok(9001)
            })
        }

        fn delete_telegram_message<'a>(
            &'a self,
            _api_base_url: &'a str,
            _bot_token: &'a str,
            _chat_id: &'a str,
            _message_id: i64,
        ) -> crate::backup::BoxFuture<'a, Result<(), AppError>> {
            Box::pin(async move { Ok(()) })
        }
    }

    #[tokio::test]
    async fn backup_routes_enforce_auth_mask_tokens_and_run_e2e() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-backup-e2e-{}",
            crate::auth::generate_session_token()
        ));
        let stacks_dir = root.join("stacks");
        let backup_dir = root.join("backups");
        let custom_dir = root.join("custom-data");
        std::fs::create_dir_all(stacks_dir.join("my-app")).unwrap();
        std::fs::write(stacks_dir.join("my-app").join("docker-compose.yml"), "services:\n").unwrap();
        std::fs::create_dir_all(&custom_dir).unwrap();
        std::fs::write(custom_dir.join("settings.json"), "{\"ok\":true}\n").unwrap();

        let db = Database::open_in_memory().expect("in-memory db");
        let hash = hash_password("supersecret").expect("hash password");
        db.create_user("admin", &hash).expect("seed admin");

        let apps = AppStore::with_stacks_dir(stacks_dir.clone(), MockComposeRunner::new());
        let files = FileManager::new(vec![root.clone()]);
        let wallpapers = WallpaperStore::new(root.join("wallpapers"));
        let mounts = test_mounts(&root);
        let runner = Arc::new(MockHttpBackupRunner::new(vec![
            "nextcloud_data".to_string(),
            "tg_bot_api_data".to_string(),
        ]));
        let backup = crate::backup::BackupManager::new(
            runner.clone(),
            backup_dir.clone(),
            stacks_dir,
            Vec::new(),
        );
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts)
            .with_backup(backup);
        seed_session(&state, "backup-session");
        let state_ref = state.clone();
        let app = build_router(state);

        let unauth_cfg = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/backup/config")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_cfg.status(), StatusCode::UNAUTHORIZED);

        let unauth_run = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/run")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth_run.status(), StatusCode::UNAUTHORIZED);

        let put_cfg_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/backup/config")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "telegram": {
                                "bot_token": "111222:SecretTokenXYZ",
                                "chat_id": "-100998877",
                                "api_base_url": "http://127.0.0.1:8081"
                            },
                            "policy": {
                                "enabled": true,
                                "frequency": "daily",
                                "interval_hours": 24,
                                "run_hour": 3,
                                "run_minute": 30,
                                "weekly_anchor_day": "sun",
                                "keep_daily_min": 3,
                                "keep_weekly_count": 4,
                                "keep_local_count": 1,
                                "operator_user": "ubuntu"
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(put_cfg_res.status(), StatusCode::OK);

        let get_cfg_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/backup/config")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_cfg_res.status(), StatusCode::OK);
        let cfg_body = read_json_body(get_cfg_res).await;
        assert!(cfg_body["telegram"].get("bot_token").is_none());
        assert_eq!(cfg_body["telegram"]["bot_token_configured"], true);
        assert_eq!(cfg_body["telegram"]["bot_token_preview"], "1112...nXYZ");
        assert_eq!(
            cfg_body["endpoint_upload_limit_bytes"],
            2000 * 1024 * 1024
        );

        let keep_tok_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/backup/config")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "telegram": {
                                "bot_token": "",
                                "chat_id": "-100998877"
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(keep_tok_res.status(), StatusCode::OK);

        let test_tg_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/telegram/test")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(test_tg_res.status(), StatusCode::OK);
        assert_eq!(
            runner.sent_tokens.lock().unwrap().last().map(String::as_str),
            Some("111222:SecretTokenXYZ")
        );

        let detect_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/detect")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(detect_res.status(), StatusCode::OK);
        let detected = read_json_body(detect_res).await;
        let detected_arr = detected.as_array().unwrap();
        assert!(detected_arr.iter().any(|t| t["name"] == "my-app" && t["kind"] == "docker_stack"));
        assert!(detected_arr.iter().any(|t| t["name"] == "nextcloud_data" && t["kind"] == "docker_volume"));
        assert!(!detected_arr.iter().any(|t| t["name"] == "tg_bot_api_data"));

        let bad_pat_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/targets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "name": "bad-hook",
                            "kind": "cli_hook",
                            "source_ref": custom_dir.to_string_lossy(),
                            "pre_command": "hermes backup",
                            "output_pattern": "../escape",
                            "enabled": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_pat_res.status(), StatusCode::BAD_REQUEST);

        let create_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/targets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "name": "  custom-data  ",
                            "kind": "host_path",
                            "source_ref": format!("  {}  ", custom_dir.to_string_lossy()),
                            "enabled": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(create_res.status(), StatusCode::OK);
        let created = read_json_body(create_res).await;
        assert_eq!(created["name"], "custom-data");
        assert_eq!(created["source_ref"], custom_dir.to_string_lossy().as_ref());
        let custom_id = created["id"].as_i64().unwrap();

        let bad_dash_pat = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/targets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "name": "bad-dash",
                            "kind": "cli_hook",
                            "source_ref": custom_dir.to_string_lossy(),
                            "pre_command": "hermes backup",
                            "output_pattern": "-flag",
                            "enabled": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_dash_pat.status(), StatusCode::BAD_REQUEST);

        let bad_slash_pat = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/targets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "name": "bad-slash",
                            "kind": "cli_hook",
                            "source_ref": custom_dir.to_string_lossy(),
                            "pre_command": "hermes backup",
                            "output_pattern": "sub/file.tar.gz",
                            "enabled": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_slash_pat.status(), StatusCode::BAD_REQUEST);

        let upd_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri(format!("/api/backup/targets/{custom_id}"))
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "name": "  custom-data-renamed  ",
                            "kind": "host_path",
                            "source_ref": format!(" {} ", custom_dir.to_string_lossy()),
                            "enabled": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd_res.status(), StatusCode::OK);
        let updated = read_json_body(upd_res).await;
        assert_eq!(updated["name"], "custom-data-renamed");
        assert_eq!(updated["source_ref"], custom_dir.to_string_lossy().as_ref());

        let del_target_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/backup/targets/{custom_id}"))
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_target_res.status(), StatusCode::OK);

        let re_create_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/targets")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "name": "  custom-data  ",
                            "kind": "host_path",
                            "source_ref": format!("  {}  ", custom_dir.to_string_lossy()),
                            "enabled": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(re_create_res.status(), StatusCode::OK);

        let missing_put = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/backup/targets/999999")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::from(
                        json!({
                            "name": "nope",
                            "kind": "host_path",
                            "source_ref": custom_dir.to_string_lossy(),
                            "enabled": true
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_put.status(), StatusCode::NOT_FOUND);

        let missing_del = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/backup/targets/999999")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(missing_del.status(), StatusCode::NOT_FOUND);

        let run_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/run")
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(run_res.status(), StatusCode::OK);
        let run_initial = read_json_body(run_res).await;
        let run_id = run_initial["id"].as_i64().unwrap();

        let mut finished_run = None;
        for _ in 0..80 {
            tokio::time::sleep(Duration::from_millis(25)).await;
            let runs_res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/backup/runs")
                        .header(header::COOKIE, "session=backup-session")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(runs_res.status(), StatusCode::OK);
            let runs = read_json_body(runs_res).await;
            if let Some(found) = runs
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"].as_i64() == Some(run_id))
            {
                if found["status"] != "running" {
                    finished_run = Some(found.clone());
                    break;
                }
            }
        }
        let finished = finished_run.expect("backup run should finish");
        assert_eq!(finished["status"], "success");
        assert!(finished["telegram_message_id"].as_i64().is_some());
        let archive_name = finished["archive_name"].as_str().unwrap();
        let archive_path = backup_dir.join(archive_name);
        assert!(archive_path.is_file(), "archive should exist on disk");

        let del_run_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/backup/runs/{run_id}"))
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_run_res.status(), StatusCode::OK);
        assert!(!archive_path.exists());

        let del_run_missing = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/backup/runs/{run_id}"))
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_run_missing.status(), StatusCode::NOT_FOUND);

        let active_run_id = state_ref
            .db
            .insert_backup_run("manual", "[]", 1_700_000_000)
            .unwrap();
        let active_guard = state_ref.backup.try_acquire_run().unwrap();
        let del_active_run = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/backup/runs/{active_run_id}"))
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_active_run.status(), StatusCode::CONFLICT);
        drop(active_guard);

        let stale_staging = backup_dir.join(format!(".staging-{active_run_id}"));
        std::fs::create_dir_all(&stale_staging).unwrap();
        state_ref.backup.reconcile_stale_runs(&state_ref.db);
        assert!(!stale_staging.exists());
        let reconciled = state_ref.db.get_backup_run(active_run_id).unwrap().unwrap();
        assert_eq!(reconciled.status, "failed");
        assert!(reconciled
            .error_text
            .as_deref()
            .unwrap_or("")
            .contains("Interrupted"));

        let del_reconciled_run = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/backup/runs/{active_run_id}"))
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_reconciled_run.status(), StatusCode::OK);

        let stale_unreconciled_id = state_ref
            .db
            .insert_backup_run("manual", "[]", 1_700_000_005)
            .unwrap();
        let del_stale_unreconciled = app
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/backup/runs/{stale_unreconciled_id}"))
                    .header(header::COOKIE, "session=backup-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_stale_unreconciled.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn telegram_bot_api_template_is_embedded_and_valid() {
        let base = std::env::temp_dir().join(format!(
            "amoydash-tg-template-{}",
            crate::auth::generate_session_token()
        ));
        let store = AppStore::with_stacks_dir(base.clone(), MockComposeRunner::new());
        let templates = store.list();
        let tpl = templates
            .iter()
            .find(|t| t.id == "telegram-bot-api")
            .expect("telegram-bot-api template should be embedded");

        assert!(tpl.default_vars.contains_key("TELEGRAM_API_ID"));
        assert!(tpl.default_vars.contains_key("TELEGRAM_API_HASH"));
        assert!(tpl
            .compose_yaml
            .contains("aiogram/telegram-bot-api:latest"));
        assert!(tpl.compose_yaml.contains("TELEGRAM_LOCAL: \"1\""));
        assert!(tpl.compose_yaml.contains("127.0.0.1:8081:8081"));
        assert!(tpl
            .compose_yaml
            .contains("/var/backups/amoydash:/var/backups/amoydash:ro"));

        let detail = store
            .detail("telegram-bot-api")
            .expect("template detail should parse");
        assert_eq!(detail.image, "aiogram/telegram-bot-api:latest");
        assert!(detail.ports.iter().any(|p| p == "127.0.0.1:8081:8081"));
        assert!(detail
            .volumes
            .iter()
            .any(|v| v == "/var/backups/amoydash:/var/backups/amoydash:ro"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn casaos_store_parser_db_and_routes_work() {
        assert_eq!(
            crate::apps::normalize_store_tarball_url(
                "https://github.com/IceWhaleTech/CasaOS-AppStore"
            )
            .unwrap(),
            "https://codeload.github.com/IceWhaleTech/CasaOS-AppStore/tar.gz/HEAD"
        );
        assert!(crate::apps::normalize_store_tarball_url("http://insecure.example/a.tar.gz").is_err());

        let sample_yaml = r#"name: immich
services:
  immich-server:
    image: ghcr.io/immich-app/immich-server:release
    restart: unless-stopped
    ports:
      - "2283:2283"
    volumes:
      - /DATA/AppData/$AppID/library:/usr/src/app/upload
x-casaos:
  category: Media
  icon: https://cdn.jsdelivr.net/gh/IceWhaleTech/CasaOS-AppStore@main/Apps/Immich/icon.png
  tagline:
    en_US: Self-hosted photo and video management
  title:
    en_US: Immich
"#;
        let rec = crate::apps::parse_casaos_compose_yaml(
            "Immich",
            sample_yaml,
            "casaos-official",
            "CasaOS Official",
            "https://github.com/IceWhaleTech/CasaOS-AppStore",
            1700000000,
        )
        .expect("should parse casaos compose");
        assert_eq!(rec.id, "immich");
        assert_eq!(rec.name, "Immich");
        assert_eq!(rec.category, "Media");
        assert_eq!(rec.description, "Self-hosted photo and video management");
        assert_eq!(
            rec.icon_url.as_deref(),
            Some("https://cdn.jsdelivr.net/gh/IceWhaleTech/CasaOS-AppStore@main/Apps/Immich/icon.png")
        );
        assert!(rec.compose_yaml.contains("./data/library:/usr/src/app/upload"));

        let root = std::env::temp_dir().join(format!(
            "amoydash-casaos-e2e-{}",
            crate::auth::generate_session_token()
        ));
        let db = Database::open_in_memory().unwrap();
        let hash = hash_password("supersecret").unwrap();
        db.create_user("admin", &hash).unwrap();
        db.replace_store_app_templates("casaos-official", &[rec])
            .unwrap();

        let apps = AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new());
        let files = FileManager::new(vec![root.clone()]);
        let wallpapers = WallpaperStore::new(root.join("wallpapers"));
        let mounts = test_mounts(&root);
        let state = AppState::with_services(db, MockDocker::seeded(), apps, files, wallpapers, mounts);
        seed_session(&state, "casa-session");
        let app = build_router(state);

        let list_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/apps")
                    .header(header::COOKIE, "session=casa-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(list_res.status(), StatusCode::OK);
        let list_json = read_json_body(list_res).await;
        let arr = list_json.as_array().unwrap();
        assert!(arr.iter().any(|item| item["id"] == "immich" && item["source"] == "CasaOS Official"));

        let detail_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/apps/immich")
                    .header(header::COOKIE, "session=casa-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(detail_res.status(), StatusCode::OK);
        let detail_json = read_json_body(detail_res).await;
        assert_eq!(detail_json["image"], "ghcr.io/immich-app/immich-server:release");

        let stores_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/apps/stores")
                    .header(header::COOKIE, "session=casa-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stores_res.status(), StatusCode::OK);
        let stores_json = read_json_body(stores_res).await;
        assert_eq!(stores_json.as_array().unwrap().len(), 2);

        let add_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/apps/stores")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=casa-session")
                    .body(Body::from(
                        json!({
                            "name": "LinuxServer Store",
                            "url": "https://github.com/WisdomSky/CasaOS-LinuxServer-AppStore"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(add_res.status(), StatusCode::OK);
        let added_json = read_json_body(add_res).await;
        assert_eq!(added_json.as_array().unwrap().len(), 3);

        let del_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/apps/stores/linuxserver-store")
                    .header(header::COOKIE, "session=casa-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);
        let del_json = read_json_body(del_res).await;
        assert_eq!(del_json.as_array().unwrap().len(), 2);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn stack_updates_and_telegram_alerts_routes_work() {
        let images = apps::extract_compose_images(
            "services:\n  web:\n    image: nginx:alpine\n  db:\n    image: 'postgres:16-alpine'\n  dup:\n    image: nginx:alpine\n",
        );
        assert_eq!(images, vec!["nginx:alpine", "postgres:16-alpine"]);

        let (up_to_date, short) = apps::compare_local_and_remote_digests(
            r#"["nginx@sha256:1111111111111111111111111111111111111111111111111111111111111111"]"#,
            r#"[{"Descriptor":{"digest":"sha256:1111111111111111111111111111111111111111111111111111111111111111"}}]"#,
        );
        assert_eq!(up_to_date, "up_to_date");
        assert!(short.is_some());

        let (has_update, _) = apps::compare_local_and_remote_digests(
            r#"["nginx@sha256:1111111111111111111111111111111111111111111111111111111111111111"]"#,
            r#"[{"Descriptor":{"digest":"sha256:2222222222222222222222222222222222222222222222222222222222222222"}}]"#,
        );
        assert_eq!(has_update, "update_available");

        let root = std::env::temp_dir().join(format!(
            "amoydash-updates-alerts-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let stacks_dir = root.join("stacks");
        let stack_dir = stacks_dir.join("demo-web");
        std::fs::create_dir_all(&stack_dir).unwrap();
        std::fs::write(
            stack_dir.join("docker-compose.yml"),
            "services:\n  web:\n    image: nginx:alpine\n",
        )
        .unwrap();

        let db = Database::open_in_memory().unwrap();
        let hash = hash_password("supersecret").unwrap();
        db.create_user("admin", &hash).unwrap();

        let state = AppState::with_services(
            db,
            MockDocker::seeded(),
            AppStore::with_stacks_dir(stacks_dir, MockComposeRunner::new()),
            FileManager::new(vec![root.clone()]),
            WallpaperStore::new(root.join("wallpapers")),
            test_mounts(&root),
        );
        seed_session(&state, "ua-session");
        let app = build_router(state);

        let upd_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/stacks/demo-web/update")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=ua-session")
                    .body(Body::from(json!({ "prune": true }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(upd_res.status(), StatusCode::OK);
        let upd_json = read_json_body(upd_res).await;
        assert_eq!(upd_json["success"], true);
        assert_eq!(upd_json["name"], "demo-web");
        assert!(upd_json["job_id"].as_str().unwrap().starts_with("update-demo-web-"));

        let alert_get = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/alerts/config")
                    .header(header::COOKIE, "session=ua-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(alert_get.status(), StatusCode::OK);
        let alert_json = read_json_body(alert_get).await;
        assert_eq!(alert_json["config"]["enabled"], false);
        assert_eq!(alert_json["config"]["cpu_threshold"], 85);

        let alert_put = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/alerts/config")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=ua-session")
                    .body(Body::from(
                        json!({
                            "enabled": true,
                            "cpu_enabled": true,
                            "cpu_threshold": 90,
                            "ram_enabled": true,
                            "ram_threshold": 88,
                            "disk_enabled": true,
                            "disk_threshold": 92,
                            "container_crash_enabled": true,
                            "cooldown_minutes": 15,
                            "chat_id_override": "-100999888"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(alert_put.status(), StatusCode::OK);
        let saved_json = read_json_body(alert_put).await;
        assert_eq!(saved_json["config"]["enabled"], true);
        assert_eq!(saved_json["config"]["cpu_threshold"], 90);
        assert_eq!(saved_json["effective_chat_id"], "-100999888");

        let bad_put = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/alerts/config")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=ua-session")
                    .body(Body::from(
                        json!({
                            "enabled": true,
                            "cpu_threshold": 10
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_put.status(), StatusCode::BAD_REQUEST);

        let clear_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/alerts/history")
                    .header(header::COOKIE, "session=ua-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(clear_res.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn multi_vps_node_crud_token_auth_and_proxy_guards_work() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-multivps-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let db = Database::open_in_memory().unwrap();
        let hash = hash_password("supersecret").unwrap();
        db.create_user("admin", &hash).unwrap();

        let state = AppState::with_services(
            db,
            MockDocker::seeded(),
            AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new()),
            FileManager::new(vec![root.clone()]),
            WallpaperStore::new(root.join("wallpapers")),
            test_mounts(&root),
        );
        seed_session(&state, "hub-session");
        let app = build_router(state);

        let rot_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/nodes/self-token/rotate")
                    .header(header::COOKIE, "session=hub-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rot_res.status(), StatusCode::OK);
        let rot_json = read_json_body(rot_res).await;
        assert_eq!(rot_json["enabled"], true);
        let self_token = rot_json["token"].as_str().unwrap().to_string();
        assert!(self_token.len() >= 32);

        let stats_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/stats")
                    .header("X-AmoyDash-Node-Token", &self_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(stats_ok.status(), StatusCode::OK);

        let bad_tok = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/stats")
                    .header("X-AmoyDash-Node-Token", "00000000000000000000000000000000")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_tok.status(), StatusCode::UNAUTHORIZED);

        let forbidden_nodes = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/nodes")
                    .header("X-AmoyDash-Node-Token", &self_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forbidden_nodes.status(), StatusCode::FORBIDDEN);

        let forbidden_auth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/auth/me")
                    .header("X-AmoyDash-Node-Token", &self_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forbidden_auth.status(), StatusCode::FORBIDDEN);

        let add_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/nodes")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=hub-session")
                    .body(Body::from(
                        json!({
                            "name": "VPS Singapore",
                            "url": "https://sg.example.com/",
                            "token": "abcdef0123456789abcdef0123456789",
                            "cf_access_client_id": "cf-id-123",
                            "cf_access_client_secret": "cf-secret-456"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(add_res.status(), StatusCode::OK);
        let added = read_json_body(add_res).await;
        let node_id = added["id"].as_i64().unwrap();
        assert_eq!(added["name"], "VPS Singapore");
        assert_eq!(added["url"], "https://sg.example.com");
        assert_eq!(added["token_configured"], true);
        assert_eq!(added["cf_access_configured"], true);

        let proxy_forbidden = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/nodes")
                    .header(header::COOKIE, "session=hub-session")
                    .header("X-AmoyDash-Node", node_id.to_string())
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(proxy_forbidden.status(), StatusCode::FORBIDDEN);

        let nested_blocked = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/stats")
                    .header("X-AmoyDash-Node-Token", &self_token)
                    .header("X-AmoyDash-Node", node_id.to_string())
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(nested_blocked.status(), StatusCode::BAD_REQUEST);

        let del_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri(format!("/api/nodes/{node_id}"))
                    .header(header::COOKIE, "session=hub-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(del_res.status(), StatusCode::OK);

        let dis_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/nodes/self-token")
                    .header(header::COOKIE, "session=hub-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dis_res.status(), StatusCode::OK);
        let dis_json = read_json_body(dis_res).await;
        assert_eq!(dis_json["enabled"], false);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn v0_4_0_shell_docker_resources_systemd_and_restore_work() {
        assert_eq!(
            systemd::validate_unit_name("cloudflared").unwrap(),
            "cloudflared.service"
        );
        assert_eq!(
            systemd::validate_unit_name("amoydash.service").unwrap(),
            "amoydash.service"
        );
        assert!(systemd::validate_unit_name("../evil").is_err());
        assert!(systemd::validate_unit_name("bad unit; rm -rf /").is_err());

        let parsed = systemd::parse_systemctl_units_output(
            "  cron.service loaded active running Regular background program\n\
             ● broken.service loaded failed failed Broken Service\n\
               amoydash.service loaded active running AmoyDash Panel\n",
        );
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].unit, "broken.service");
        assert_eq!(parsed[1].unit, "amoydash.service");
        assert_eq!(parsed[2].unit, "cron.service");

        let root = std::env::temp_dir().join(format!(
            "amoydash-v040-test-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let db = Database::open_in_memory().unwrap();
        let hash = hash_password("supersecret").unwrap();
        db.create_user("admin", &hash).unwrap();

        let state = AppState::with_services(
            db,
            MockDocker::seeded(),
            AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new()),
            FileManager::new(vec![root.clone()]),
            WallpaperStore::new(root.join("wallpapers")),
            test_mounts(&root),
        );
        seed_session(&state, "v040-session");
        let app = build_router(state);

        let bad_shell = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/containers/abc123def456/exec")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=v040-session")
                    .body(Body::from(
                        json!({ "command": "ls", "shell": "python3" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_shell.status(), StatusCode::BAD_REQUEST);

        let bad_prune = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/docker/prune")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=v040-session")
                    .body(Body::from(json!({ "target": "everything" }).to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_prune.status(), StatusCode::BAD_REQUEST);

        let sys_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/systemd/services")
                    .header(header::COOKIE, "session=v040-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sys_res.status(), StatusCode::OK);

        let sync_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/nodes/sync-telegram-all")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=v040-session")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sync_res.status(), StatusCode::BAD_REQUEST);

        let restore_404 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/backup/runs/99999/restore")
                    .header(header::COOKIE, "session=v040-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(restore_404.status(), StatusCode::NOT_FOUND);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn v0_5_0_speedtest_tailscale_peers_and_quick_join_work() {
        let root = std::env::temp_dir().join(format!(
            "amoydash-v050-{}",
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let db = Database::open_in_memory().unwrap();
        let hash = hash_password("supersecret").unwrap();
        db.create_user("admin", &hash).unwrap();
        let state = AppState::with_services(
            db,
            MockDocker::seeded(),
            AppStore::with_stacks_dir(root.join("stacks"), MockComposeRunner::new()),
            FileManager::new(vec![root.clone()]),
            WallpaperStore::new(root.join("wallpapers")),
            test_mounts(&root),
        );
        seed_session(&state, "v050-session");

        let ts_json = r#"{
            "Self": {"HostName": "hub-vps", "TailscaleIPs": ["100.64.0.1"]},
            "Peer": {
                "p1": {"HostName": "vps-sgp", "DNSName": "vps-sgp.ts.net.", "TailscaleIPs": ["100.64.0.2"], "Online": true, "OS": "linux"}
            }
        }"#;
        let parsed_ts = nodes::parse_tailscale_status_json(ts_json);
        assert!(parsed_ts.available);
        assert_eq!(parsed_ts.self_ip.as_deref(), Some("100.64.0.1"));
        assert_eq!(parsed_ts.peers.len(), 1);
        assert_eq!(parsed_ts.peers[0].hostname, "vps-sgp");

        let (url, token, def_name) =
            nodes::parse_quick_join_code("amoydash-node://100.64.0.2:2007#my-secret-node-token-123456")
                .unwrap();
        assert_eq!(url, "http://100.64.0.2:2007");
        assert_eq!(token, "my-secret-node-token-123456");
        assert_eq!(def_name, "100-64-0-2");

        state
            .db
            .insert_speedtest_run(1_700_000_000, 5.2, 812.4, 650.1, "Cloudflare (SIN)", "success", None)
            .unwrap();

        let app = build_router(state);

        let speed_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/net/speedtest")
                    .header(header::COOKIE, "session=v050-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(speed_res.status(), StatusCode::OK);
        let speed_json = read_json_body(speed_res).await;
        assert_eq!(speed_json["latest"]["server_name"], "Cloudflare (SIN)");

        let ts_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/nodes/tailscale-peers")
                    .header(header::COOKIE, "session=v050-session")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ts_res.status(), StatusCode::OK);

        let qj_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/nodes/quick-join")
                    .header(header::CONTENT_TYPE, "application/json")
                    .header(header::COOKIE, "session=v050-session")
                    .body(Body::from(
                        json!({
                            "join_code": "amoydash-node://100.64.0.2:2007#my-secret-node-token-123456",
                            "name": "vps-sgp"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(qj_res.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&root);
    }
}
