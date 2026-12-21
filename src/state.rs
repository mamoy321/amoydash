use std::sync::Arc;

use crate::alerts::AlertMonitor;
use crate::apps::{AppStore, DockerComposeRunner};
use crate::auth::LoginRateLimiter;
use crate::backup::{BackupManager, SystemBackupRunner};
use crate::db::Database;
use crate::docker::{BollardDockerClient, DockerService};
use crate::files::FileManager;
use crate::mounts::{MountManager, RcloneMountRunner};
use crate::nodes::NodeManager;
use crate::settings::WallpaperStore;
use crate::speedtest::SpeedtestManager;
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
    pub backup: BackupManager,
    pub alerts: AlertMonitor,
    pub nodes: NodeManager,
    pub speedtest: SpeedtestManager,
}

impl AppState {
    pub fn new(db: Database) -> Self {
        let mounts = MountManager::from_env(RcloneMountRunner::new());
        let backup = BackupManager::from_env(SystemBackupRunner);
        Self {
            db,
            rate_limiter: LoginRateLimiter::new(),
            docker: BollardDockerClient::connect_local(),
            stats: StatsCollector::new(),
            apps: AppStore::new(DockerComposeRunner::new()),
            files: FileManager::from_env(),
            wallpapers: WallpaperStore::from_env(),
            mounts,
            backup,
            alerts: AlertMonitor::new(),
            nodes: NodeManager::new(),
            speedtest: SpeedtestManager::new(),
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
            backup: BackupManager::from_env(SystemBackupRunner),
            alerts: AlertMonitor::new(),
            nodes: NodeManager::new(),
            speedtest: SpeedtestManager::new(),
        }
    }

    pub fn with_backup(mut self, backup: BackupManager) -> Self {
        self.backup = backup;
        self
    }
}
