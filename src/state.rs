use std::sync::Arc;

use crate::apps::{AppStore, DockerComposeRunner};
use crate::auth::LoginRateLimiter;
use crate::db::Database;
use crate::docker::{BollardDockerClient, DockerService};
use crate::files::FileManager;
use crate::mounts::{MountManager, RcloneMountRunner};
use crate::settings::WallpaperStore;
use crate::stats::StatsCollector;

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub rate_limiter: LoginRateLimiter,
    pub docker: Arc<dyn DockerService>,
    pub stats: StatsCollector,
    pub apps: AppStore,
    pub files: FileManager,
    pub wallpapers: WallpaperStore,
    pub mounts: MountManager,
}

impl AppState {
    pub fn new(db: Database) -> Self {
        let mounts = MountManager::from_env(RcloneMountRunner::new());
        Self {
            db,
            rate_limiter: LoginRateLimiter::new(),
            docker: BollardDockerClient::connect_local(),
            stats: StatsCollector::new(),
            apps: AppStore::new(DockerComposeRunner::new()),
            files: FileManager::from_env(),
            wallpapers: WallpaperStore::from_env(),
            mounts,
        }
    }

    pub fn with_services(
        db: Database,
        docker: Arc<dyn DockerService>,
        apps: AppStore,
        files: FileManager,
        wallpapers: WallpaperStore,
        mounts: MountManager,
    ) -> Self {
        Self {
            db,
            rate_limiter: LoginRateLimiter::new(),
            docker,
            stats: StatsCollector::new(),
            apps,
            files,
            wallpapers,
            mounts,
        }
    }
}
