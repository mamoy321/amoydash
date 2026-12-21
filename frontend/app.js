const state = {
  view: "dashboard",
  signedIn: false,
  username: "admin",
  activeNodeId: "local",
  nodes: [],
  selfNodeToken: null,
  currentPath: "",
  fileHistory: [],
  fileRoots: [],
  logAbort: null,
  pollTimer: null,
  clockTimer: null,
  jobsTimer: null,
  knownJobStates: {},
  appsCatalog: [],
  appsCategory: "All",
  appsQuery: "",
  containers: [],
  stacks: [],
  processes: [],
  installMode: "form",
  customMode: "form",
  history: {
    cpu: [],
    ram: [],
    rx: [],
    tx: [],
    ts: [],
  },
  prevNet: null,
  appearance: {
    theme: "dark",
    ui_style: "glass",
    language: "en",
    wallpaper_mode: "preset",
    wallpaper_preset: "cosmic",
    wallpaper_url: null,
    blur: 18,
    wallpaper_dim: 20,
  },
  backupConfig: null,
  backupTargets: [],
  backupRuns: [],
  backupRunsEpoch: 0,
  backupPollTimer: null,
  backupRunsFetching: false,
  backupRunsPendingReload: false,
  backupStartingRun: false,
  backupTrackedRunningIds: new Set(),
  backupExpandedLogs: new Set(),
};

const els = {
  wallpaperLayer: document.getElementById("wallpaper-layer"),
  loginScreen: document.getElementById("login-screen"),
  loginAvatarImg: document.getElementById("login-avatar-img"),
  loginAvatarSvg: document.getElementById("login-avatar-svg"),
  loginHealthMeta: document.getElementById("login-health-meta"),
  loginForm: document.getElementById("login-form"),
  loginUsername: document.getElementById("login-username"),
  loginPassword: document.getElementById("login-password"),
  loginError: document.getElementById("login-error"),
  appShell: document.getElementById("app-shell"),
  sidebar: document.getElementById("sidebar"),
  sidebarToggle: document.getElementById("sidebar-toggle"),
  dockItems: document.querySelectorAll(".dock-item[data-view]"),
  jumpBtns: document.querySelectorAll("[data-jump]"),
  openAppearanceBtn: document.getElementById("open-appearance-btn"),
  logoutBtn: document.getElementById("logout-btn"),
  banner: document.getElementById("status-banner"),
  installJobsPanel: document.getElementById("install-jobs-panel"),
  installJobsList: document.getElementById("install-jobs-list"),
  clearJobsBtn: document.getElementById("clear-jobs-btn"),
  healthMeta: document.getElementById("health-meta"),
  views: {
    dashboard: document.getElementById("view-dashboard"),
    net: document.getElementById("view-net"),
    processes: document.getElementById("view-processes"),
    cpu: document.getElementById("view-cpu"),
    ram: document.getElementById("view-ram"),
    apps: document.getElementById("view-apps"),
    "installed-apps": document.getElementById("view-installed-apps"),
    files: document.getElementById("view-files"),
    backup: document.getElementById("view-backup"),
    nodes: document.getElementById("view-nodes"),
  },
  nodeSwitcher: document.getElementById("node-switcher"),
  nodeActiveBadge: document.getElementById("node-active-badge"),
  openNodesBtn: document.getElementById("open-nodes-btn"),
  nodesGrid: document.getElementById("nodes-grid"),
  nodesRefreshBtn: document.getElementById("nodes-refresh-btn"),
  nodesAddBtn: document.getElementById("nodes-add-btn"),
  nodeSelfStatusPill: document.getElementById("node-self-status-pill"),
  nodeSelfTokenInput: document.getElementById("node-self-token-input"),
  nodeSelfCopyBtn: document.getElementById("node-self-copy-btn"),
  nodeSelfCopyJoinBtn: document.getElementById("node-self-copy-join-btn"),
  nodeSelfRotateBtn: document.getElementById("node-self-rotate-btn"),
  nodeSelfDisableBtn: document.getElementById("node-self-disable-btn"),
  nodeQuickJoinForm: document.getElementById("node-quick-join-form"),
  nodeQuickJoinInput: document.getElementById("node-quick-join-input"),
  nodeQuickNameInput: document.getElementById("node-quick-name-input"),
  nodeQuickJoinBtn: document.getElementById("node-quick-join-btn"),
  nodeQuickJoinFeedback: document.getElementById("node-quick-join-feedback"),
  tailscalePeersRefreshBtn: document.getElementById("tailscale-peers-refresh-btn"),
  tailscalePeersList: document.getElementById("tailscale-peers-list"),
  speedtestRunBtn: document.getElementById("speedtest-run-btn"),
  speedtestDlVal: document.getElementById("speedtest-dl-val"),
  speedtestDlSub: document.getElementById("speedtest-dl-sub"),
  speedtestUlVal: document.getElementById("speedtest-ul-val"),
  speedtestUlSub: document.getElementById("speedtest-ul-sub"),
  speedtestPingVal: document.getElementById("speedtest-ping-val"),
  speedtestServerVal: document.getElementById("speedtest-server-val"),
  speedtestSub: document.getElementById("speedtest-sub"),
  speedtestHistoryToggle: document.getElementById("speedtest-history-toggle"),
  speedtestHistory: document.getElementById("speedtest-history"),
  nodeModal: document.getElementById("node-modal"),
  nodeModalHeading: document.getElementById("node-modal-heading"),
  nodeModalCloseBtn: document.getElementById("node-modal-close-btn"),
  nodeForm: document.getElementById("node-form"),
  nodeEditId: document.getElementById("node-edit-id"),
  nodeNameInput: document.getElementById("node-name-input"),
  nodeUrlInput: document.getElementById("node-url-input"),
  nodeTokenInput: document.getElementById("node-token-input"),
  nodeTokenHelp: document.getElementById("node-token-help"),
  nodeCfIdInput: document.getElementById("node-cf-id-input"),
  nodeCfSecretInput: document.getElementById("node-cf-secret-input"),
  nodeEnabledInput: document.getElementById("node-enabled-input"),
  nodeFormError: document.getElementById("node-form-error"),
  nodeSaveBtn: document.getElementById("node-save-btn"),
  clockTime: document.getElementById("clock-time"),
  clockSec: document.getElementById("clock-sec"),
  widgetDate: document.getElementById("widget-date"),
  widgetUptime: document.getElementById("widget-uptime"),
  widgetHost: document.getElementById("widget-host"),
  widgetUser: document.getElementById("widget-user"),
  widgetProfileBtn: document.getElementById("widget-profile-btn"),
  widgetProfileAvatar: document.getElementById("widget-profile-avatar"),
  widgetProfileName: document.getElementById("widget-profile-name"),
  widgetDisk: document.getElementById("widget-disk"),
  widgetDiskBar: document.getElementById("widget-disk-bar"),
  dashCpuVal: document.getElementById("dash-cpu-val"),
  dashCpuChart: document.getElementById("dash-cpu-chart"),
  dashCpuCores: document.getElementById("dash-cpu-cores"),
  dashCpuLoad: document.getElementById("dash-cpu-load"),
  dashProcCount: document.getElementById("dash-proc-count"),
  dashProcBars: document.getElementById("dash-proc-bars"),
  dashContainerRunning: document.getElementById("dash-container-running"),
  dashNetRxRate: document.getElementById("dash-net-rx-rate"),
  dashNetTxRate: document.getElementById("dash-net-tx-rate"),
  dashNetTotals: document.getElementById("dash-net-totals"),
  dashRamVal: document.getElementById("dash-ram-val"),
  dashRamRing: document.getElementById("dash-ram-ring"),
  dashRamChart: document.getElementById("dash-ram-chart"),
  dashNetChart: document.getElementById("dash-net-chart"),
  dashRamDetail: document.getElementById("dash-ram-detail"),
  launcherGrid: document.getElementById("launcher-grid"),
  netRxRate: document.getElementById("net-rx-rate"),
  netTxRate: document.getElementById("net-tx-rate"),
  netRxTotal: document.getElementById("net-rx-total"),
  netTxTotal: document.getElementById("net-tx-total"),
  netDetailChart: document.getElementById("net-detail-chart"),
  cpuDetailVal: document.getElementById("cpu-detail-val"),
  cpuDetailCores: document.getElementById("cpu-detail-cores"),
  cpuDetailLoad: document.getElementById("cpu-detail-load"),
  cpuDetailChart: document.getElementById("cpu-detail-chart"),
  ramDetailPct: document.getElementById("ram-detail-pct"),
  ramDetailBytes: document.getElementById("ram-detail-bytes"),
  ramDetailFree: document.getElementById("ram-detail-free"),
  diskDetailPct: document.getElementById("disk-detail-pct"),
  diskDetailBytes: document.getElementById("disk-detail-bytes"),
  ramDetailChart: document.getElementById("ram-detail-chart"),
  ramDetailRing: document.getElementById("ram-detail-ring"),
  diskDetailRing: document.getElementById("disk-detail-ring"),
  containersList: document.getElementById("containers-list"),
  containersCountBadge: document.getElementById("containers-count-badge"),
  processesList: document.getElementById("processes-list"),
  procSearch: document.getElementById("proc-search"),
  refreshContainersBtn: document.getElementById("refresh-containers-btn"),
  logPanel: document.getElementById("log-panel"),
  logTitle: document.getElementById("log-title"),
  logTailInput: document.getElementById("log-tail-input"),
  logCopyBtn: document.getElementById("log-copy-btn"),
  logClearBtn: document.getElementById("log-clear-btn"),
  logCloseBtn: document.getElementById("log-close-btn"),
  logOutput: document.getElementById("log-output"),
  dockerDiskStrip: document.getElementById("docker-disk-strip"),
  dockerNetworksList: document.getElementById("docker-networks-list"),
  dockerVolumesList: document.getElementById("docker-volumes-list"),
  dockerResRefreshBtn: document.getElementById("docker-res-refresh-btn"),
  dockerPruneImagesBtn: document.getElementById("docker-prune-images-btn"),
  dockerPruneNetworksBtn: document.getElementById("docker-prune-networks-btn"),
  systemdList: document.getElementById("systemd-list"),
  systemdSearch: document.getElementById("systemd-search"),
  systemdRefreshBtn: document.getElementById("systemd-refresh-btn"),
  shellModal: document.getElementById("shell-modal"),
  shellHeading: document.getElementById("shell-heading"),
  shellContainerMeta: document.getElementById("shell-container-meta"),
  shellBinSelect: document.getElementById("shell-bin-select"),
  shellCopyBtn: document.getElementById("shell-copy-btn"),
  shellClearBtn: document.getElementById("shell-clear-btn"),
  shellCloseBtn: document.getElementById("shell-close-btn"),
  shellOutput: document.getElementById("shell-output"),
  shellForm: document.getElementById("shell-form"),
  shellCmdInput: document.getElementById("shell-cmd-input"),
  shellRunBtn: document.getElementById("shell-run-btn"),
  nodeSyncApiUrl: document.getElementById("node-sync-api-url"),
  nodeSyncTgAllBtn: document.getElementById("node-sync-tg-all-btn"),
  nodeSyncTgFeedback: document.getElementById("node-sync-tg-feedback"),
  appsSearch: document.getElementById("apps-search"),
  appsCategories: document.getElementById("apps-categories"),
  appsList: document.getElementById("apps-list"),
  stacksList: document.getElementById("stacks-list"),
  checkStackUpdatesBtn: document.getElementById("check-stack-updates-btn"),
  stackUpdatePruneCheck: document.getElementById("stack-update-prune-check"),
  alertsStatusPill: document.getElementById("alerts-status-pill"),
  alertsMeta: document.getElementById("alerts-meta"),
  alertsConfigForm: document.getElementById("alerts-config-form"),
  alertsEnabled: document.getElementById("alerts-enabled"),
  alertsCpuEnabled: document.getElementById("alerts-cpu-enabled"),
  alertsCpuThreshold: document.getElementById("alerts-cpu-threshold"),
  alertsRamEnabled: document.getElementById("alerts-ram-enabled"),
  alertsRamThreshold: document.getElementById("alerts-ram-threshold"),
  alertsDiskEnabled: document.getElementById("alerts-disk-enabled"),
  alertsDiskThreshold: document.getElementById("alerts-disk-threshold"),
  alertsCrashEnabled: document.getElementById("alerts-crash-enabled"),
  alertsNodeOfflineEnabled: document.getElementById("alerts-node-offline-enabled"),
  alertsCooldown: document.getElementById("alerts-cooldown"),
  alertsChatOverride: document.getElementById("alerts-chat-override"),
  alertsFeedback: document.getElementById("alerts-feedback"),
  alertsTestBtn: document.getElementById("alerts-test-btn"),
  alertsSaveBtn: document.getElementById("alerts-save-btn"),
  alertsHistoryList: document.getElementById("alerts-history-list"),
  alertsClearHistoryBtn: document.getElementById("alerts-clear-history-btn"),
  refreshAppsBtn: document.getElementById("refresh-apps-btn"),
  openCustomAppBtn: document.getElementById("open-custom-app-btn"),
  syncStoresBtn: document.getElementById("sync-stores-btn"),
  toggleStoresBtn: document.getElementById("toggle-stores-btn"),
  storesPanel: document.getElementById("stores-panel"),
  storesList: document.getElementById("stores-list"),
  addStoreForm: document.getElementById("add-store-form"),
  storeNameInput: document.getElementById("store-name-input"),
  storeUrlInput: document.getElementById("store-url-input"),
  storesError: document.getElementById("stores-error"),
  filesPathForm: document.getElementById("files-path-form"),
  filesPathInput: document.getElementById("files-path-input"),
  filesStickyBar: document.getElementById("files-sticky-bar"),
  fmBarToggleBtn: document.getElementById("fm-bar-toggle-btn"),
  filesSortSelect: document.getElementById("files-sort-select"),
  filesSearchInput: document.getElementById("files-search-input"),
  filesQuickNav: document.getElementById("files-quick-nav"),
  filesList: document.getElementById("files-list"),
  filesBackBtn: document.getElementById("files-back-btn"),
  filesUpBtn: document.getElementById("files-up-btn"),
  filesMkdirBtn: document.getElementById("files-mkdir-btn"),
  fileUploadInput: document.getElementById("file-upload-input"),
  hostRootsList: document.getElementById("host-roots-list"),
  cloudMountsList: document.getElementById("cloud-mounts-list"),
  rcloneStatusBadge: document.getElementById("rclone-status-badge"),
  rcloneHint: document.getElementById("rclone-hint"),
  openMountModalBtn: document.getElementById("open-mount-modal-btn"),
  mountModal: document.getElementById("mount-modal"),
  mountForm: document.getElementById("mount-form"),
  mountCloseBtn: document.getElementById("mount-close-btn"),
  mountName: document.getElementById("mount-name"),
  mountProvider: document.getElementById("mount-provider"),
  mountRemotePath: document.getElementById("mount-remote-path"),
  mountFieldsOauth: document.getElementById("mount-fields-oauth"),
  mountOauthToken: document.getElementById("mount-oauth-token"),
  mountFieldsS3: document.getElementById("mount-fields-s3"),
  mountS3Vendor: document.getElementById("mount-s3-vendor"),
  mountS3Region: document.getElementById("mount-s3-region"),
  mountS3Endpoint: document.getElementById("mount-s3-endpoint"),
  mountS3Key: document.getElementById("mount-s3-key"),
  mountS3Secret: document.getElementById("mount-s3-secret"),
  mountFieldsWebdav: document.getElementById("mount-fields-webdav"),
  mountWebdavUrl: document.getElementById("mount-webdav-url"),
  mountWebdavUser: document.getElementById("mount-webdav-user"),
  mountWebdavPass: document.getElementById("mount-webdav-pass"),
  mountFieldsSftp: document.getElementById("mount-fields-sftp"),
  mountSftpHost: document.getElementById("mount-sftp-host"),
  mountSftpPort: document.getElementById("mount-sftp-port"),
  mountSftpUser: document.getElementById("mount-sftp-user"),
  mountSftpPass: document.getElementById("mount-sftp-pass"),
  mountSftpKey: document.getElementById("mount-sftp-key"),
  mountError: document.getElementById("mount-error"),
  setupModal: document.getElementById("setup-modal"),
  setupForm: document.getElementById("setup-form"),
  setupSkipBtn: document.getElementById("setup-skip-btn"),
  setupUsername: document.getElementById("setup-username"),
  setupPort: document.getElementById("setup-port"),
  setupPassword: document.getElementById("setup-password"),
  setupError: document.getElementById("setup-error"),
  installModal: document.getElementById("install-modal"),
  installForm: document.getElementById("install-form"),
  installCloseBtn: document.getElementById("install-close-btn"),
  installAppId: document.getElementById("install-app-id"),
  installAppDesc: document.getElementById("install-app-desc"),
  installStackName: document.getElementById("install-stack-name"),
  installRestart: document.getElementById("install-restart"),
  installImage: document.getElementById("install-image"),
  installPorts: document.getElementById("install-ports"),
  installVolumes: document.getElementById("install-volumes"),
  installVars: document.getElementById("install-vars"),
  installYaml: document.getElementById("install-yaml"),
  installPaneForm: document.getElementById("install-pane-form"),
  installPaneYaml: document.getElementById("install-pane-yaml"),
  installError: document.getElementById("install-error"),
  customModal: document.getElementById("custom-modal"),
  customForm: document.getElementById("custom-form"),
  customCloseBtn: document.getElementById("custom-close-btn"),
  customName: document.getElementById("custom-name"),
  customImage: document.getElementById("custom-image"),
  customPorts: document.getElementById("custom-ports"),
  customVolumes: document.getElementById("custom-volumes"),
  customEnv: document.getElementById("custom-env"),
  customYaml: document.getElementById("custom-yaml"),
  customPaneForm: document.getElementById("custom-pane-form"),
  customPaneYaml: document.getElementById("custom-pane-yaml"),
  customError: document.getElementById("custom-error"),
  fileEditorModal: document.getElementById("file-editor-modal"),
  fileEditorForm: document.getElementById("file-editor-form"),
  editorHeading: document.getElementById("editor-heading"),
  editorFilePath: document.getElementById("editor-file-path"),
  editorTextarea: document.getElementById("editor-textarea"),
  editorError: document.getElementById("editor-error"),
  editorCloseBtn: document.getElementById("editor-close-btn"),
  appearanceModal: document.getElementById("appearance-modal"),
  appearanceForm: document.getElementById("appearance-form"),
  appearanceCloseBtn: document.getElementById("appearance-close-btn"),
  prefUiStyle: document.getElementById("pref-ui-style"),
  prefTheme: document.getElementById("pref-theme"),
  prefLanguage: document.getElementById("pref-language"),
  prefPreset: document.getElementById("pref-preset"),
  prefBlur: document.getElementById("pref-blur"),
  prefBlurVal: document.getElementById("pref-blur-val"),
  prefDim: document.getElementById("pref-dim"),
  prefDimVal: document.getElementById("pref-dim-val"),
  avatarUploadInput: document.getElementById("avatar-upload-input"),
  avatarCropBox: document.getElementById("avatar-crop-box"),
  avatarCropCanvas: document.getElementById("avatar-crop-canvas"),
  avatarCropZoom: document.getElementById("avatar-crop-zoom"),
  avatarCropZoomVal: document.getElementById("avatar-crop-zoom-val"),
  avatarCropResetBtn: document.getElementById("avatar-crop-reset-btn"),
  avatarCropCancelBtn: document.getElementById("avatar-crop-cancel-btn"),
  avatarCropHint: document.getElementById("avatar-crop-hint"),
  wallpaperUploadInput: document.getElementById("wallpaper-upload-input"),
  appearanceError: document.getElementById("appearance-error"),
  passwordForm: document.getElementById("password-form"),
  pwCurrent: document.getElementById("pw-current"),
  pwNew: document.getElementById("pw-new"),
  passwordError: document.getElementById("password-error"),
  backupDetectBtn: document.getElementById("backup-detect-btn"),
  backupAddTargetBtn: document.getElementById("backup-add-target-btn"),
  backupRunNowBtn: document.getElementById("backup-run-now-btn"),
  backupStatSchedule: document.getElementById("backup-stat-schedule"),
  backupStatLimit: document.getElementById("backup-stat-limit"),
  backupStatTargets: document.getElementById("backup-stat-targets"),
  backupStatLatest: document.getElementById("backup-stat-latest"),
  backupFeedback: document.getElementById("backup-feedback"),
  backupLimitPill: document.getElementById("backup-limit-pill"),
  backupConfigForm: document.getElementById("backup-config-form"),
  backupApiBaseUrl: document.getElementById("backup-api-base-url"),
  backupPresetLocalBtn: document.getElementById("backup-preset-local-btn"),
  backupPresetCloudBtn: document.getElementById("backup-preset-cloud-btn"),
  backupBotToken: document.getElementById("backup-bot-token"),
  backupTokenStatus: document.getElementById("backup-token-status"),
  backupChatId: document.getElementById("backup-chat-id"),
  backupScheduleEnabled: document.getElementById("backup-schedule-enabled"),
  backupFrequency: document.getElementById("backup-frequency"),
  backupRunTimeField: document.getElementById("backup-run-time-field"),
  backupRunTime: document.getElementById("backup-run-time"),
  backupIntervalField: document.getElementById("backup-interval-field"),
  backupIntervalHours: document.getElementById("backup-interval-hours"),
  backupWeeklyAnchorDay: document.getElementById("backup-weekly-anchor-day"),
  backupOperatorUser: document.getElementById("backup-operator-user"),
  backupKeepDailyMin: document.getElementById("backup-keep-daily-min"),
  backupKeepWeeklyCount: document.getElementById("backup-keep-weekly-count"),
  backupKeepLocalCount: document.getElementById("backup-keep-local-count"),
  backupPruneTelegramEnabled: document.getElementById("backup-prune-telegram-enabled"),
  backupScopeList: document.getElementById("backup-scope-list"),
  backupConfigFeedback: document.getElementById("backup-config-feedback"),
  backupTestTelegramBtn: document.getElementById("backup-test-telegram-btn"),
  backupSyncNodesBtn: document.getElementById("backup-sync-nodes-btn"),
  backupSaveConfigBtn: document.getElementById("backup-save-config-btn"),
  backupTargetsMeta: document.getElementById("backup-targets-meta"),
  backupRefreshTargetsBtn: document.getElementById("backup-refresh-targets-btn"),
  backupTargetsList: document.getElementById("backup-targets-list"),
  backupRunsMeta: document.getElementById("backup-runs-meta"),
  backupLiveIndicator: document.getElementById("backup-live-indicator"),
  backupRefreshRunsBtn: document.getElementById("backup-refresh-runs-btn"),
  backupRunsList: document.getElementById("backup-runs-list"),
  backupTargetModal: document.getElementById("backup-target-modal"),
  backupTargetForm: document.getElementById("backup-target-form"),
  backupTargetModalHeading: document.getElementById("backup-target-modal-heading"),
  backupTargetCloseBtn: document.getElementById("backup-target-close-btn"),
  backupTargetCancelBtn: document.getElementById("backup-target-cancel-btn"),
  backupTargetId: document.getElementById("backup-target-id"),
  backupTargetName: document.getElementById("backup-target-name"),
  backupTargetKind: document.getElementById("backup-target-kind"),
  backupTargetSourceLabel: document.getElementById("backup-target-source-label"),
  backupTargetSourceRef: document.getElementById("backup-target-source-ref"),
  backupTargetSourceHelp: document.getElementById("backup-target-source-help"),
  backupTargetCliFields: document.getElementById("backup-target-cli-fields"),
  backupTargetPreCommand: document.getElementById("backup-target-pre-command"),
  backupTargetOutputPattern: document.getElementById("backup-target-output-pattern"),
  backupTargetEnabled: document.getElementById("backup-target-enabled"),
  backupTargetBrowseBox: document.getElementById("backup-target-browse-box"),
  backupTargetBrowseBtn: document.getElementById("backup-target-browse-btn"),
  backupTargetExcludeCount: document.getElementById("backup-target-exclude-count"),
  backupTargetEntriesList: document.getElementById("backup-target-entries-list"),
  backupTargetError: document.getElementById("backup-target-error"),
  backupTargetSaveBtn: document.getElementById("backup-target-save-btn"),
};

const APP_BRAND_LOGOS = {
  "telegram-bot-api": {
    bg: "#229ED9",
    svg: '<path d="M31.2 12.2 10.6 20.1c-1.4.6-1.4 1.3-.3 1.7l5.3 1.6 2 6.2c.2.7.1.9.8.9.5 0 .8-.2 1.1-.5l2.6-2.5 5.4 4c1 .5 1.7.3 1.9-.9l3.5-16.6c.4-1.4-.5-2-1.7-1.8zm-13.6 10.4 10.7-6.8c.5-.3.9-.1.6.2l-8.8 8-.3 3.6-1.6-4.7-.6-.3z" fill="#ffffff"/>',
  },
  "tg-bot-api": { alias: "telegram-bot-api" },
  telegram: { alias: "telegram-bot-api" },
  nextcloud: {
    bg: "#0082C9",
    svg: '<circle cx="21" cy="21" r="6.2" fill="none" stroke="#ffffff" stroke-width="2.6"/><circle cx="10.8" cy="21" r="3.6" fill="none" stroke="#ffffff" stroke-width="2.4"/><circle cx="31.2" cy="21" r="3.6" fill="none" stroke="#ffffff" stroke-width="2.4"/>',
  },
  "nginx-proxy-manager": {
    bg: "#F15B2A",
    svg: '<polygon points="21,8 32,14.5 32,27.5 21,34 10,27.5 10,14.5" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linejoin="round"/><path d="M21 8v13l11-6.5M21 21 10 14.5M21 21v13" stroke="#ffffff" stroke-width="1.9" stroke-linejoin="round"/>',
  },
  nginx: {
    bg: "#009639",
    svg: '<polygon points="21,8 32.5,14.5 32.5,27.5 21,34 9.5,27.5 9.5,14.5" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linejoin="round"/><path d="M16 27V15l10 12V15" fill="none" stroke="#ffffff" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"/>',
  },
  caddy: {
    bg: "#1F88C0",
    svg: '<rect x="13" y="19" width="16" height="12" rx="3" fill="none" stroke="#ffffff" stroke-width="2.3"/><path d="M16.5 19v-3.5a4.5 4.5 0 0 1 9 0V19" fill="none" stroke="#ffffff" stroke-width="2.3" stroke-linecap="round"/><circle cx="21" cy="25" r="1.8" fill="#ffffff"/>',
  },
  postgres: {
    bg: "#336791",
    svg: '<path d="M15 28c0-7 2.5-13 8-13 4.5 0 7 3.2 7 7.5 0 3.5-1.5 6.5-4.5 6.5-1.8 0-2.5-1.2-2.5-3v-3.5M15 20c-2.5 0-4 2-4 4.5S12.5 29 15 29" fill="none" stroke="#ffffff" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/><circle cx="23.5" cy="19.5" r="1.2" fill="#ffffff"/>',
  },
  redis: {
    bg: "#DC382D",
    svg: '<polygon points="21,11 32,16 21,21 10,16" fill="#ffffff"/><path d="M10 21.5 21 26.5 32 21.5M10 26.5 21 31.5 32 26.5" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>',
  },
  mariadb: {
    bg: "#003545",
    svg: '<path d="M10 26c3-7 7-11 12-11 3 0 5.5 1.8 7 4.2-2.4-.5-4.5.3-6 2-2 2.2-4.2 4.8-8.5 4.8H10z" fill="#ffffff"/><circle cx="23.5" cy="17.5" r="1.1" fill="#003545"/>',
  },
  mongodb: {
    bg: "#13AA52",
    svg: '<path d="M21 9c4.5 5 6.5 9.5 6.5 13.5 0 4.5-2.8 7.5-6.5 9.5-3.7-2-6.5-5-6.5-9.5C14.5 18.5 16.5 14 21 9z" fill="#ffffff"/><path d="M21 15v18" stroke="#13AA52" stroke-width="1.8" stroke-linecap="round"/>',
  },
  mongo: { alias: "mongodb" },
  adminer: {
    bg: "#34567C",
    svg: '<ellipse cx="21" cy="14" rx="9" ry="3.5" fill="none" stroke="#ffffff" stroke-width="2.2"/><path d="M12 14v14c0 2 4 3.5 9 3.5s9-1.5 9-3.5V14M12 21c0 2 4 3.5 9 3.5s9-1.5 9-3.5" fill="none" stroke="#ffffff" stroke-width="2.2"/>',
  },
  "uptime-kuma": {
    bg: "#5CDD8B",
    svg: '<circle cx="21" cy="21" r="11" fill="none" stroke="#062814" stroke-width="2.4"/><polyline points="12.5,21 17,21 19.5,15 22.5,27 25,21 29.5,21" fill="none" stroke="#062814" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>',
  },
  dozzle: {
    bg: "#0284C7",
    svg: '<rect x="10" y="11" width="22" height="20" rx="4" fill="none" stroke="#ffffff" stroke-width="2.2"/><path d="M14.5 17.5 18 21l-3.5 3.5M21 24.5h6.5" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>',
  },
  beszel: {
    bg: "#0F766E",
    svg: '<path d="M11 26a10 10 0 1 1 20 0" fill="none" stroke="#ffffff" stroke-width="2.4" stroke-linecap="round"/><path d="M21 26 26.5 18.5" stroke="#ffffff" stroke-width="2.4" stroke-linecap="round"/><circle cx="21" cy="26" r="2.2" fill="#ffffff"/>',
  },
  n8n: {
    bg: "#EA4B71",
    svg: '<circle cx="13" cy="21" r="3.2" fill="#ffffff"/><circle cx="28.5" cy="14.5" r="3.2" fill="#ffffff"/><circle cx="28.5" cy="27.5" r="3.2" fill="#ffffff"/><path d="M16.2 21h4.3c1.8 0 2.5-6.5 4.8-6.5M20.5 21c1.8 0 2.5 6.5 4.8 6.5" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round"/>',
  },
  gitea: {
    bg: "#609926",
    svg: '<path d="M12 15h14v9a6 6 0 0 1-6 6h-2a6 6 0 0 1-6-6v-9zm14 2h3a3 3 0 0 1 0 6h-3" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linejoin="round"/><circle cx="17" cy="20" r="1.4" fill="#ffffff"/><circle cx="21" cy="24" r="1.4" fill="#ffffff"/><path d="M17 21.4V25M17 21.4c1.5 0 4 1 4 2.6" fill="none" stroke="#ffffff" stroke-width="1.6"/>',
  },
  "code-server": {
    bg: "#007ACC",
    svg: '<path d="M27.5 11.5 14 23.5l-3.5-2.5 13-11.5 4 2zm0 19-4 2-13-11.5 3.5-2.5 13.5 12zM27.5 11.5v19" fill="none" stroke="#ffffff" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"/>',
  },
  filebrowser: {
    bg: "#2979FF",
    svg: '<path d="M10 14h7.5l2.5 2.5H32v13H10V14z" fill="none" stroke="#ffffff" stroke-width="2.3" stroke-linejoin="round"/><path d="M16 23h10" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round"/>',
  },
  jellyfin: {
    bg: "#7B4397",
    svg: '<path d="M21 10c-4 0-11 14-9.5 17.5C13 31 29 31 30.5 27.5 32 24 25 10 21 10zm0 7.5c1.8 0 4.6 6 4 7.5-.6 1.4-7.4 1.4-8 0-.6-1.5 2.2-7.5 4-7.5z" fill="#ffffff"/>',
  },
  vaultwarden: {
    bg: "#175DDC",
    svg: '<path d="M21 9 31 13v8c0 6.2-4.3 10.6-10 12.2-5.7-1.6-10-6-10-12.2v-8L21 9z" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linejoin="round"/><path d="M21 10v22.5c4.8-1.5 8.5-5.3 8.5-10.7v-7.2L21 10z" fill="#ffffff" fill-opacity="0.88"/>',
  },
  "adguard-home": {
    bg: "#67B279",
    svg: '<path d="M21 9.5c4 0 8 1.5 10 2.5v8.5c0 5.8-4.5 9.8-10 12-5.5-2.2-10-6.2-10-12V12c2-1 6-2.5 10-2.5z" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linejoin="round"/><path d="M16.2 21.2 19.6 24.6 26.4 17.4" fill="none" stroke="#ffffff" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>',
  },
  adguard: { alias: "adguard-home" },
  "wireguard-easy": {
    bg: "#88171A",
    svg: '<path d="M21 10c5.8 0 10 4.2 10 10s-4.2 10-10 10-10-4.2-10-10c0-3.2 1.5-6.1 4-8" fill="none" stroke="#ffffff" stroke-width="2.3" stroke-linecap="round"/><path d="M21 14.5a5.5 5.5 0 1 1-4.8 8.2" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round"/><circle cx="21" cy="20" r="2" fill="#ffffff"/>',
  },
  "wg-easy": { alias: "wireguard-easy" },
  wireguard: { alias: "wireguard-easy" },
};

function makeAppLogoSvg(idOrName) {
  const key = String(idOrName || "").toLowerCase().replace(/^amoydash-/, "");
  const orderedKeys = Object.keys(APP_BRAND_LOGOS).sort((a, b) => b.length - a.length);
  const matchedKey = orderedKeys.find((k) => key.includes(k));
  let brand = matchedKey ? APP_BRAND_LOGOS[matchedKey] : null;
  if (brand && brand.alias) {
    brand = APP_BRAND_LOGOS[brand.alias];
  }
  if (brand) {
    return `<svg viewBox="0 0 42 42" width="42" height="42" aria-hidden="true"><rect x="2" y="2" width="38" height="38" rx="12" fill="${brand.bg}" stroke="rgba(255,255,255,0.28)" stroke-width="1.2"/>${brand.svg}</svg>`;
  }
  return '<svg viewBox="0 0 42 42" width="42" height="42" aria-hidden="true"><rect x="2" y="2" width="38" height="38" rx="12" fill="#2563EB" stroke="rgba(255,255,255,0.28)" stroke-width="1.2"/><rect x="12" y="18" width="5" height="4" rx="0.8" fill="#ffffff"/><rect x="18.5" y="18" width="5" height="4" rx="0.8" fill="#ffffff"/><rect x="25" y="18" width="5" height="4" rx="0.8" fill="#ffffff"/><rect x="18.5" y="12.8" width="5" height="4" rx="0.8" fill="#ffffff"/><path d="M10 23.5h22c-.6 4.5-4.3 7.5-10 7.5-6.2 0-11-3.2-12-7.5z" fill="#ffffff"/></svg>';
}

function makeSystemTileSvg(kind) {
  if (kind === "store") {
    return '<svg viewBox="0 0 42 42" width="42" height="42" aria-hidden="true"><rect x="2" y="2" width="38" height="38" rx="12" fill="rgba(255,255,255,0.16)" stroke="rgba(255,255,255,0.58)" stroke-width="1.2"/><path d="M13 17h16l-1.5 11h-13L13 17zm4-3a4 4 0 0 1 8 0" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>';
  }
  if (kind === "files") {
    return '<svg viewBox="0 0 42 42" width="42" height="42" aria-hidden="true"><rect x="2" y="2" width="38" height="38" rx="12" fill="rgba(255,255,255,0.16)" stroke="rgba(255,255,255,0.58)" stroke-width="1.2"/><path d="M11 15h7l2 2h11v11H11V15z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"/></svg>';
  }
  return '<svg viewBox="0 0 42 42" width="42" height="42" aria-hidden="true"><rect x="2" y="2" width="38" height="38" rx="12" fill="rgba(255,255,255,0.16)" stroke="rgba(255,255,255,0.58)" stroke-width="1.2"/><path d="M21 13v16M13 21h16" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>';
}

function formatBytes(bytes) {
  const num = Number(bytes) || 0;
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = num;
  let idx = 0;
  while (value >= 1024 && idx < units.length - 1) {
    value /= 1024;
    idx += 1;
  }
  return `${value.toFixed(idx === 0 ? 0 : 1)} ${units[idx]}`;
}

function formatUptime(totalSec) {
  const sec = Math.max(0, Math.floor(Number(totalSec) || 0));
  const days = Math.floor(sec / 86400);
  const hrs = Math.floor((sec % 86400) / 3600);
  const mins = Math.floor((sec % 3600) / 60);
  if (days > 0) return `${days}d ${hrs}h ${mins}m`;
  if (hrs > 0) return `${hrs}h ${mins}m`;
  return `${mins}m`;
}

function formatTime(unixSeconds) {
  if (!unixSeconds) return "-";
  return new Date(unixSeconds * 1000).toLocaleString();
}

function showBanner(message, type = "ok") {
  els.banner.textContent = message;
  els.banner.classList.remove("is-hidden", "is-ok", "is-error");
  els.banner.classList.add(type === "error" ? "is-error" : "is-ok");
  window.clearTimeout(els.banner._timer);
  els.banner._timer = window.setTimeout(() => {
    els.banner.classList.add("is-hidden");
  }, 4500);
}

function isProxyableApiUrl(url) {
  return (
    url.startsWith("/api/stats") ||
    url.startsWith("/api/processes") ||
    url.startsWith("/api/containers") ||
    url.startsWith("/api/docker") ||
    url.startsWith("/api/systemd") ||
    url.startsWith("/api/apps") ||
    url.startsWith("/api/stacks") ||
    url.startsWith("/api/files") ||
    url.startsWith("/api/mounts") ||
    url.startsWith("/api/backup") ||
    url.startsWith("/api/alerts")
  );
}

async function apiJson(url, options = {}) {
  const headers = new Headers(options.headers || {});
  if (typeof options.body === "string" && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  const isRemote = state.activeNodeId && state.activeNodeId !== "local" && isProxyableApiUrl(url);
  if (isRemote) {
    headers.set("X-AmoyDash-Node", String(state.activeNodeId));
  }
  const res = await fetch(url, {
    credentials: "same-origin",
    ...options,
    headers,
  });
  let payload = null;
  try {
    payload = await res.json();
  } catch {
    payload = null;
  }
  if (!res.ok) {
    const errMsg = payload && payload.error ? payload.error : `Request failed (${res.status})`;
    if (res.status === 401 && url !== "/api/login" && !isRemote) {
      setSignedIn(false);
    }
    throw new Error(errMsg);
  }
  return payload;
}

const VALID_PRESETS = new Set(["cosmic", "aurora", "obsidian", "arctic"]);

const UI_TEXT_EN = {
  "nav:dashboard": "Dashboard",
  "nav:net": "Net Monitor",
  "nav:processes": "Processes & Containers",
  "nav:cpu": "CPU Monitor",
  "nav:ram": "RAM Monitor",
  "nav:backup": "Backup",
  "nav:appearance": "Settings",
  "nav:logout": "Sign Out",
  "#net-heading": "Net Monitor",
  "#proc-heading": "Process & Container Monitor",
  "#cpu-heading": "CPU Monitor",
  "#ram-heading": "RAM & Storage Monitor",
  "#apps-heading": "App Store",
  "#files-heading": "File Manager",
  "#backup-heading": "Telegram Backup & Alerts",
  "#nodes-heading": "Multi-VPS Nodes",
  "#appearance-heading": "Settings & Appearance",
  "#open-nodes-btn": "Multi-VPS Nodes",
  "#sync-stores-btn": "Sync CasaOS Store",
  "#toggle-stores-btn": "Stores",
  "#open-custom-app-btn": "+ Custom App",
  "#refresh-apps-btn": "Refresh",
  "#check-stack-updates-btn": "Check Updates",
  "#backup-detect-btn": "Auto-Detect",
  "#backup-add-target-btn": "+ Custom Target",
  "#backup-run-now-btn": "Backup Now",
  "#backup-config-heading": "Telegram & Policy",
  "#backup-targets-heading": "Backup Targets",
  "#backup-runs-heading": "Run History",
  "#backup-test-telegram-btn": "Test Connection",
  "#backup-save-config-btn": "Save Settings",
  "#alerts-heading": "Telegram Health & Crash Alerts",
  "#alerts-test-btn": "Send Test Alert",
  "#alerts-save-btn": "Save Alert Settings",
  "#alerts-clear-history-btn": "Clear History",
  "#nodes-refresh-btn": "Refresh All",
  "#nodes-add-btn": "+ Add VPS Node",
  "#node-self-heading": "This VPS Node API Token",
  "#log-copy-btn": "Copy Log",
  "#log-clear-btn": "Clear",
  "#log-close-btn": "Close Stream",
  "#refresh-containers-btn": "Refresh",
  "#lbl-pref-ui-style": "UI Style",
  "#lbl-pref-theme": "Color Mode",
  "#lbl-pref-language": "Language / Bahasa",
  "#lbl-pref-preset": "Wallpaper Preset (Liquid Glass)",
  "#lbl-backup-prune-telegram": "Auto-delete old backup messages in Telegram",
  "#appearance-close-btn": "Close",
};

const UI_TEXT_ID = {
  "nav:dashboard": "Dasbor",
  "nav:net": "Monitor Jaringan",
  "nav:processes": "Proses & Container",
  "nav:cpu": "Monitor CPU",
  "nav:ram": "Monitor RAM",
  "nav:backup": "Cadangan",
  "nav:appearance": "Pengaturan",
  "nav:logout": "Keluar",
  "#net-heading": "Monitor Jaringan",
  "#proc-heading": "Monitor Proses & Container",
  "#cpu-heading": "Monitor CPU",
  "#ram-heading": "Monitor RAM & Penyimpanan",
  "#apps-heading": "Toko Aplikasi",
  "#files-heading": "Manajer File",
  "#backup-heading": "Backup & Alert Telegram",
  "#nodes-heading": "Node Multi-VPS",
  "#appearance-heading": "Pengaturan & Tampilan",
  "#open-nodes-btn": "Node Multi-VPS",
  "#sync-stores-btn": "Sinkron CasaOS Store",
  "#toggle-stores-btn": "Daftar Store",
  "#open-custom-app-btn": "+ App Kustom",
  "#refresh-apps-btn": "Muat Ulang",
  "#check-stack-updates-btn": "Cek Pembaruan",
  "#backup-detect-btn": "Deteksi Otomatis",
  "#backup-add-target-btn": "+ Target Kustom",
  "#backup-run-now-btn": "Backup Sekarang",
  "#backup-config-heading": "Telegram & Kebijakan",
  "#backup-targets-heading": "Target Backup",
  "#backup-runs-heading": "Riwayat Backup",
  "#backup-test-telegram-btn": "Tes Koneksi",
  "#backup-save-config-btn": "Simpan Pengaturan",
  "#alerts-heading": "Alert Kesehatan & Crash Telegram",
  "#alerts-test-btn": "Kirim Alert Tes",
  "#alerts-save-btn": "Simpan Alert",
  "#alerts-clear-history-btn": "Hapus Riwayat",
  "#nodes-refresh-btn": "Segarkan Semua",
  "#nodes-add-btn": "+ Tambah Node VPS",
  "#node-self-heading": "Token API Node VPS Ini",
  "#log-copy-btn": "Salin Log",
  "#log-clear-btn": "Bersihkan",
  "#log-close-btn": "Tutup Log",
  "#refresh-containers-btn": "Muat Ulang",
  "#lbl-pref-ui-style": "Gaya Tampilan",
  "#lbl-pref-theme": "Mode Warna",
  "#lbl-pref-language": "Bahasa / Language",
  "#lbl-pref-preset": "Preset Wallpaper (Liquid Glass)",
  "#lbl-backup-prune-telegram": "Hapus otomatis pesan backup lama di Telegram",
  "#appearance-close-btn": "Tutup",
};

function applyLanguage(lang) {
  const code = lang === "id" ? "id" : "en";
  document.documentElement.lang = code;
  const dict = code === "id" ? UI_TEXT_ID : UI_TEXT_EN;
  Object.entries(dict).forEach(([key, text]) => {
    if (key.startsWith("nav:")) {
      const view = key.slice(4);
      let btn = null;
      if (view === "appearance") btn = document.getElementById("open-appearance-btn");
      else if (view === "logout") btn = document.getElementById("logout-btn");
      else btn = document.querySelector(`.dock-item[data-view="${view}"]`);
      if (btn) {
        const lbl = btn.querySelector(".dock-label");
        if (lbl) lbl.textContent = text;
        btn.title = text;
      }
      return;
    }
    const el = document.querySelector(key);
    if (el) el.textContent = text;
  });

  const nodeLabel = document.querySelector(".node-bar-label");
  if (nodeLabel) nodeLabel.textContent = code === "id" ? "VPS Aktif" : "Active VPS";
  document.querySelectorAll('[data-jump="dashboard"]').forEach((btn) => {
    if (btn.classList.contains("glass-btn")) {
      btn.textContent = code === "id" ? "Dasbor" : "Dashboard";
    }
  });
}

function applyAppearance(pref) {
  state.appearance = { ...state.appearance, ...pref };
  const root = document.documentElement;
  root.dataset.theme = state.appearance.theme === "light" ? "light" : "dark";
  root.dataset.style = state.appearance.ui_style === "soft" ? "soft" : "glass";
  const lang = state.appearance.language === "id" ? "id" : "en";
  applyLanguage(lang);
  const preset = VALID_PRESETS.has(state.appearance.wallpaper_preset)
    ? state.appearance.wallpaper_preset
    : "cosmic";
  const blurVal = Math.min(32, Math.max(0, Number(state.appearance.blur) || 0));
  root.style.setProperty("--glass-blur", `${blurVal}px`);
  const dimRaw = state.appearance.wallpaper_dim === undefined || state.appearance.wallpaper_dim === null
    ? 20
    : Number(state.appearance.wallpaper_dim);
  const dimVal = Number.isFinite(dimRaw) ? Math.min(90, Math.max(0, Math.round(dimRaw))) : 20;
  root.style.setProperty("--wallpaper-dim", (dimVal / 100).toFixed(2));

  if (state.appearance.wallpaper_mode === "custom" && state.appearance.wallpaper_url) {
    root.dataset.wallpaper = "custom";
    els.wallpaperLayer.style.backgroundImage = `url("${state.appearance.wallpaper_url}?t=${Date.now()}")`;
  } else {
    root.dataset.wallpaper = preset;
    els.wallpaperLayer.style.backgroundImage = "";
  }

  if (state.appearance.avatar_url) {
    const avatarSrc = `${state.appearance.avatar_url}?t=${Date.now()}`;
    els.loginAvatarImg.src = avatarSrc;
    els.loginAvatarImg.classList.remove("is-hidden");
    els.loginAvatarSvg.classList.add("is-hidden");
    if (els.widgetProfileAvatar) {
      els.widgetProfileAvatar.innerHTML = `<img src="${avatarSrc}" alt="Profile">`;
    }
  } else {
    els.loginAvatarImg.classList.add("is-hidden");
    els.loginAvatarSvg.classList.remove("is-hidden");
    if (els.widgetProfileAvatar) {
      const uname = (els.widgetUser && els.widgetUser.textContent ? els.widgetUser.textContent.replace(/^@/, "") : "A").trim();
      els.widgetProfileAvatar.textContent = (uname[0] || "A").toUpperCase();
    }
  }

  if (els.prefUiStyle) {
    els.prefUiStyle.value = root.dataset.style;
  }
  if (els.prefLanguage) {
    els.prefLanguage.value = lang;
  }
  els.prefTheme.value = root.dataset.theme;
  els.prefPreset.value = preset;
  els.prefBlur.value = String(blurVal);
  els.prefBlurVal.textContent = `${blurVal}px`;
  if (els.prefDim && els.prefDimVal) {
    els.prefDim.value = String(dimVal);
    els.prefDimVal.textContent = `${dimVal}%`;
  }
}

async function loadAppearance() {
  try {
    const pref = await apiJson("/api/settings/appearance");
    applyAppearance(pref);
  } catch {}
}

function updateClock() {
  const now = new Date();
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  const ss = String(now.getSeconds()).padStart(2, "0");
  els.clockTime.textContent = `${hh}:${mm}`;
  els.clockSec.textContent = `:${ss}`;
  els.widgetDate.textContent = now.toLocaleDateString(undefined, {
    weekday: "short",
    day: "2-digit",
    month: "short",
    year: "numeric",
  });
}

function clampPct(v) {
  return Math.min(100, Math.max(0, Number(v) || 0));
}

function niceMax(v) {
  const val = Math.max(1, v);
  const p = Math.pow(10, Math.floor(Math.log10(val)));
  const n = val / p;
  const m = n <= 1 ? 1 : n <= 2 ? 2 : n <= 5 ? 5 : 10;
  return m * p;
}

function smoothPath(pts, top, bottom) {
  const clampY = (y) => Math.min(bottom, Math.max(top, y));
  let d = `M${pts[0][0].toFixed(1)},${pts[0][1].toFixed(1)}`;
  for (let i = 0; i < pts.length - 1; i += 1) {
    const p0 = pts[i - 1] || pts[i];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[i + 2] || p2;
    const c1x = p1[0] + (p2[0] - p0[0]) / 6;
    const c1y = clampY(p1[1] + (p2[1] - p0[1]) / 6);
    const c2x = p2[0] - (p3[0] - p1[0]) / 6;
    const c2y = clampY(p2[1] - (p3[1] - p1[1]) / 6);
    d += ` C${c1x.toFixed(1)},${c1y.toFixed(1)} ${c2x.toFixed(1)},${c2y.toFixed(1)} ${p2[0].toFixed(1)},${p2[1].toFixed(1)}`;
  }
  return d;
}

function formatBitrate(bytesPerSec) {
  const bits = Math.max(0, Number(bytesPerSec) || 0) * 8;
  if (bits >= 1e9) return `${(bits / 1e9).toFixed(2)} Gbps`;
  if (bits >= 1e6) return `${(bits / 1e6).toFixed(1)} Mbps`;
  if (bits >= 1e3) return `${(bits / 1e3).toFixed(1)} Kbps`;
  return `${Math.round(bits)} bps`;
}

let sharedChartTooltip = null;
function getChartTooltip() {
  if (!sharedChartTooltip) {
    sharedChartTooltip = document.createElement("div");
    sharedChartTooltip.className = "chart-tooltip mono is-hidden";
    sharedChartTooltip.setAttribute("aria-hidden", "true");
    document.body.appendChild(sharedChartTooltip);
  }
  return sharedChartTooltip;
}

function hideChartHover(svgEl) {
  if (svgEl) {
    svgEl._hoverPos = null;
    const layer = svgEl.querySelector(".chart-hover-layer");
    if (layer) layer.innerHTML = "";
  }
  if (sharedChartTooltip) {
    sharedChartTooltip.classList.add("is-hidden");
  }
}

function updateChartHover(svgEl, clientX, clientY) {
  const meta = svgEl && svgEl._chartMeta;
  if (!meta || !meta.series || meta.series.length === 0) {
    hideChartHover(svgEl);
    return;
  }
  const rect = svgEl.getBoundingClientRect();
  if (rect.width < 10 || rect.height < 10) return;

  const localX = ((clientX - rect.left) / rect.width) * meta.w;
  const maxLen = Math.max(...meta.series.map((s) => s.data.length));
  if (maxLen < 2) {
    hideChartHover(svgEl);
    return;
  }
  const minSlot = meta.cap - maxLen;
  const rawSlot = Math.round((localX - meta.padL) / meta.step);
  const slot = Math.min(meta.cap - 1, Math.max(minSlot, rawSlot));
  const xPos = meta.padL + slot * meta.step;

  let overlay = `<line class="chart-hover-line" x1="${xPos.toFixed(1)}" y1="${meta.padT}" x2="${xPos.toFixed(1)}" y2="${meta.bottom}"/>`;
  const rows = [];

  meta.series.forEach((s) => {
    const offset = meta.cap - s.data.length;
    const idx = slot - offset;
    if (idx < 0 || idx >= s.data.length) return;
    const val = s.data[idx];
    const yPos = meta.bottom - (Math.min(meta.max, Math.max(0, val)) / meta.max) * meta.innerH;
    overlay += `<circle cx="${xPos.toFixed(1)}" cy="${yPos.toFixed(1)}" r="4.5" class="chart-hover-dot chart-line-${s.tone}"/>`;
    rows.push({
      label: s.label || "Value",
      tone: s.tone || "a",
      display: meta.formatValue ? meta.formatValue(val) : String(val),
    });
  });

  const layer = svgEl.querySelector(".chart-hover-layer");
  if (layer) layer.innerHTML = overlay;

  if (rows.length === 0) {
    hideChartHover(svgEl);
    return;
  }

  const tsList = meta.timestamps || [];
  const tsOffset = meta.cap - tsList.length;
  const tsIdx = slot - tsOffset;
  const tsVal = tsIdx >= 0 && tsIdx < tsList.length ? tsList[tsIdx] : null;
  const timeLabel = tsVal
    ? new Date(tsVal).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" })
    : "";

  const tip = getChartTooltip();
  tip.innerHTML = "";
  if (timeLabel) {
    const tEl = document.createElement("div");
    tEl.className = "chart-tooltip-time";
    tEl.textContent = timeLabel;
    tip.appendChild(tEl);
  }
  rows.forEach((r) => {
    const row = document.createElement("div");
    row.className = "chart-tooltip-row";
    const lbl = document.createElement("span");
    lbl.className = "chart-tooltip-label";
    const sw = document.createElement("i");
    sw.className = `legend-swatch swatch-${r.tone}`;
    lbl.append(sw, document.createTextNode(r.label));
    const valEl = document.createElement("span");
    valEl.className = "chart-tooltip-val";
    valEl.textContent = r.display;
    row.append(lbl, valEl);
    tip.appendChild(row);
  });

  tip.classList.remove("is-hidden");
  const tipRect = tip.getBoundingClientRect();
  const margin = 14;
  let left = clientX + margin;
  if (left + tipRect.width > window.innerWidth - 10) {
    left = Math.max(10, clientX - tipRect.width - margin);
  }
  let top = clientY - tipRect.height - 12;
  if (top < 10) {
    top = Math.min(window.innerHeight - tipRect.height - 10, clientY + 16);
  }
  tip.style.left = `${Math.round(left)}px`;
  tip.style.top = `${Math.round(top)}px`;
}

function bindChartHover(svgEl) {
  if (!svgEl || svgEl._hoverBound) return;
  svgEl._hoverBound = true;
  svgEl.addEventListener("pointermove", (e) => {
    svgEl._hoverPos = { x: e.clientX, y: e.clientY };
    updateChartHover(svgEl, e.clientX, e.clientY);
  });
  svgEl.addEventListener("pointerdown", (e) => {
    svgEl._hoverPos = { x: e.clientX, y: e.clientY };
    updateChartHover(svgEl, e.clientX, e.clientY);
  });
  svgEl.addEventListener("pointerleave", () => {
    hideChartHover(svgEl);
  });
}

function renderChart(svgEl, series, opts = {}) {
  if (!svgEl) return;
  const rect = svgEl.getBoundingClientRect();
  if (rect.width < 10 || rect.height < 10) return;
  const w = Math.round(rect.width);
  const h = Math.round(rect.height);
  svgEl.setAttribute("viewBox", `0 0 ${w} ${h}`);
  const cap = opts.capacity || 30;
  const max = opts.max > 0 ? opts.max : 1;
  const padL = opts.axis ? opts.axisWidth || 44 : 2;
  const padR = 6;
  const padT = 8;
  const padB = opts.axis ? 8 : 4;
  const innerW = Math.max(1, w - padL - padR);
  const innerH = Math.max(1, h - padT - padB);
  const bottom = padT + innerH;
  const uid = svgEl.id;
  let defs = "";
  let grid = "";
  let body = "";

  if (opts.axis) {
    for (let i = 0; i <= 4; i += 1) {
      const y = padT + (innerH * i) / 4;
      grid += `<line class="chart-grid" x1="${padL}" y1="${y.toFixed(1)}" x2="${w - padR}" y2="${y.toFixed(1)}"/>`;
      grid += `<text class="chart-axis" x="${padL - 8}" y="${(y + 4).toFixed(1)}" text-anchor="end">${opts.axis(max * (1 - i / 4))}</text>`;
    }
  } else {
    grid += `<line class="chart-grid" x1="0" y1="${bottom}" x2="${w}" y2="${bottom}"/>`;
  }

  const step = innerW / (cap - 1);
  const slicedSeries = [];
  series.forEach((s, idx) => {
    const data = s.data.slice(-cap);
    slicedSeries.push({ label: s.label, tone: s.tone || "a", data });
    if (data.length < 2) return;
    const offset = cap - data.length;
    const pts = data.map((v, i) => [
      padL + (offset + i) * step,
      bottom - (Math.min(max, Math.max(0, v)) / max) * innerH,
    ]);
    const line = smoothPath(pts, padT, bottom);
    const first = pts[0];
    const last = pts[pts.length - 1];
    const area = `${line} L${last[0].toFixed(1)},${bottom} L${first[0].toFixed(1)},${bottom} Z`;
    const tone = s.tone || "a";
    defs += `<linearGradient id="${uid}-fill-${idx}" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" class="chart-stop-${tone}"/><stop offset="100%" class="chart-stop-end-${tone}"/></linearGradient>`;
    body += `<path d="${area}" fill="url(#${uid}-fill-${idx})"/>`;
    body += `<path d="${line}" fill="none" class="chart-line-${tone}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>`;
    body += `<circle cx="${last[0].toFixed(1)}" cy="${last[1].toFixed(1)}" r="3.6" class="chart-dot chart-line-${tone}"/>`;
  });

  if (!body) {
    body = `<text class="chart-axis" x="${(padL + innerW / 2).toFixed(1)}" y="${(padT + innerH / 2 + 4).toFixed(1)}" text-anchor="middle">Collecting samples</text>`;
  }
  svgEl.innerHTML = `<defs>${defs}</defs>${grid}${body}<g class="chart-hover-layer"></g>`;

  svgEl._chartMeta = {
    w,
    h,
    padL,
    padR,
    padT,
    padB,
    innerW,
    innerH,
    bottom,
    cap,
    max,
    step,
    series: slicedSeries,
    formatValue: opts.formatValue || null,
    timestamps: (opts.timestamps || state.history.ts || []).slice(-cap),
  };
  bindChartHover(svgEl);
  if (svgEl._hoverPos) {
    updateChartHover(svgEl, svgEl._hoverPos.x, svgEl._hoverPos.y);
  }
}

function renderRing(svgEl, pct, tone = "a") {
  if (!svgEl) return;
  const r = 34;
  const c = 2 * Math.PI * r;
  const off = c * (1 - clampPct(pct) / 100);
  svgEl.innerHTML = `<circle cx="44" cy="44" r="${r}" fill="none" class="ring-track" stroke-width="9"/><circle cx="44" cy="44" r="${r}" fill="none" stroke-width="9" stroke-linecap="round" class="ring-arc-${tone}" stroke-dasharray="${c.toFixed(2)}" stroke-dashoffset="${off.toFixed(2)}" transform="rotate(-90 44 44)"/><circle cx="44" cy="44" r="${r - 8}" fill="none" class="ring-inner" stroke-width="1"/>`;
}

function renderBars(container, items, emptyText) {
  if (!container) return;
  if (items.length === 0) {
    container.innerHTML = `<p class="chart-empty">${emptyText}</p>`;
    return;
  }
  const max = Math.max(1, ...items.map((it) => it.value));
  container.innerHTML = "";
  items.forEach((it) => {
    const row = document.createElement("div");
    row.className = "bar-row";
    row.innerHTML = '<span class="bar-label mono"></span><span class="bar-value mono"></span><span class="bar-track"><span class="bar-fill"></span></span>';
    row.querySelector(".bar-label").textContent = it.label;
    row.querySelector(".bar-value").textContent = it.display;
    row.querySelector(".bar-fill").style.width = `${((it.value / max) * 100).toFixed(1)}%`;
    container.appendChild(row);
  });
}

function procBarItems(limit) {
  return state.processes.slice(0, limit).map((p) => ({
    label: p.name,
    value: p.memory_kb,
    display: formatBytes(p.memory_kb * 1024),
  }));
}

function netMax(cap) {
  const vals = [...state.history.rx.slice(-cap), ...state.history.tx.slice(-cap)];
  return niceMax(Math.max(1024, ...vals));
}

function renderAllCharts() {
  const h = state.history;
  const l = state.latest || { ram: 0, disk: 0 };
  const pctAxis = (v) => `${Math.round(v)}%`;
  const pctTip = (v) => `${Number(v || 0).toFixed(1)}%`;
  const rateAxis = (v) => `${formatBytes(v)}/s`;
  const rateTip = (v) => `${formatBytes(v)}/s (${formatBitrate(v)})`;

  renderChart(els.dashCpuChart, [{ label: "CPU", data: h.cpu, tone: "a" }], { max: 100, capacity: 30, formatValue: pctTip });
  renderChart(els.dashNetChart, [{ label: "RX", data: h.rx, tone: "a" }, { label: "TX", data: h.tx, tone: "b" }], { max: netMax(30), capacity: 30, formatValue: rateTip });
  renderChart(els.dashRamChart, [{ label: "RAM", data: h.ram, tone: "c" }], { max: 100, capacity: 30, formatValue: pctTip });
  renderRing(els.dashRamRing, l.ram, "c");

  renderChart(els.cpuDetailChart, [{ label: "CPU", data: h.cpu, tone: "a" }], { max: 100, capacity: 60, axis: pctAxis, axisWidth: 44, formatValue: pctTip });
  renderChart(els.ramDetailChart, [{ label: "RAM", data: h.ram, tone: "c" }], { max: 100, capacity: 60, axis: pctAxis, axisWidth: 44, formatValue: pctTip });
  renderChart(els.netDetailChart, [{ label: "RX", data: h.rx, tone: "a" }, { label: "TX", data: h.tx, tone: "b" }], { max: netMax(60), capacity: 60, axis: rateAxis, axisWidth: 76, formatValue: rateTip });
  renderRing(els.ramDetailRing, l.ram, "c");
  renderRing(els.diskDetailRing, l.disk, "d");

  renderProcessSummary();
  if (state.view === "processes") {
    renderProcessesTable();
  }
}

function maybePromptInitialSetup(me) {
  if (!me || me.onboarding_done) return;
  els.setupError.classList.add("is-hidden");
  els.setupUsername.value = me.username || "admin";
  els.setupPort.value = String(me.current_port || 8080);
  els.setupPassword.value = "";
  if (!els.setupModal.open) {
    els.setupModal.showModal();
  }
}

function pushHistory(arr, val) {
  arr.push(val);
  if (arr.length > 60) arr.shift();
}

function setSignedIn(signedIn, username = "admin") {
  state.signedIn = signedIn;
  state.username = username;
  els.loginScreen.classList.toggle("is-hidden", signedIn);
  els.appShell.classList.toggle("is-hidden", !signedIn);
  els.widgetUser.textContent = `@${username}`;
  if (els.widgetProfileName) {
    els.widgetProfileName.textContent = `@${username}`;
  }
  if (els.widgetProfileAvatar && !state.appearance.avatar_url) {
    els.widgetProfileAvatar.textContent = (username[0] || "A").toUpperCase();
  }

  if (signedIn) {
    updateClock();
    if (!state.clockTimer) {
      state.clockTimer = window.setInterval(updateClock, 1000);
    }
    if (!state.pollTimer) {
      state.pollTimer = window.setInterval(pollTelemetry, 2000);
    }
    pollTelemetry();
    loadContainersAndLauncher();
    pollInstallJobs();
    loadBackupData();
    loadNodes(false);
    switchView("dashboard");
  } else {
    stopLogStream();
    resetBackupState();
    if (state.pollTimer) {
      window.clearInterval(state.pollTimer);
      state.pollTimer = null;
    }
    if (state.jobsTimer) {
      window.clearInterval(state.jobsTimer);
      state.jobsTimer = null;
    }
    els.loginUsername.focus();
  }
}

function switchView(viewName) {
  if (!els.views[viewName]) return;
  hideChartHover(null);
  state.view = viewName;
  els.dockItems.forEach((btn) => {
    btn.classList.toggle("is-active", btn.dataset.view === viewName);
  });
  Object.entries(els.views).forEach(([name, sec]) => {
    sec.classList.toggle("is-hidden", name !== viewName);
  });
  window.requestAnimationFrame(renderAllCharts);

  if (viewName === "dashboard") {
    pollTelemetry();
    loadContainersAndLauncher();
  } else if (viewName === "net") {
    loadSpeedtest();
  } else if (viewName === "processes") {
    loadContainersAndLauncher();
    loadProcesses();
    loadDockerResources();
    loadSystemdServices();
  } else if (viewName === "apps") {
    loadApps();
    loadAppStores();
  } else if (viewName === "installed-apps") {
    loadStacks();
  } else if (viewName === "files") {
    loadFileLocations().then((firstRoot) => {
      loadFiles(state.currentPath || firstRoot || "");
    });
  } else if (viewName === "backup") {
    loadBackupData();
  } else if (viewName === "nodes") {
    loadNodes(false);
    loadSelfNodeToken();
    loadTailscalePeers();
  }
}

async function loadHealth() {
  try {
    const data = await apiJson("/api/health");
    const text = `v${data.version} · ${data.status}`;
    els.healthMeta.textContent = text;
    els.loginHealthMeta.textContent = text;
  } catch {
    els.healthMeta.textContent = "offline";
    els.loginHealthMeta.textContent = "offline";
  }
}

async function pollTelemetry() {
  if (!state.signedIn) return;
  try {
    const [stats, procs] = await Promise.all([
      apiJson("/api/stats"),
      apiJson("/api/processes").catch(() => []),
    ]);
    state.processes = Array.isArray(procs) ? procs : [];

    const cpu = Math.min(100, Math.max(0, Number(stats.cpu_percent) || 0));
    const ram = Math.min(100, Math.max(0, Number(stats.memory.percent) || 0));
    const disk = Math.min(100, Math.max(0, Number(stats.disk.percent) || 0));

    let rxRate = 0;
    let txRate = 0;
    const nowMs = Date.now();
    if (state.prevNet) {
      const dt = Math.max(0.5, (nowMs - state.prevNet.ts) / 1000);
      rxRate = Math.max(0, (stats.network.rx_bytes - state.prevNet.rx) / dt);
      txRate = Math.max(0, (stats.network.tx_bytes - state.prevNet.tx) / dt);
    }
    state.prevNet = {
      rx: stats.network.rx_bytes,
      tx: stats.network.tx_bytes,
      ts: nowMs,
    };

    pushHistory(state.history.cpu, cpu);
    pushHistory(state.history.ram, ram);
    pushHistory(state.history.rx, rxRate);
    pushHistory(state.history.tx, txRate);
    pushHistory(state.history.ts, nowMs);

    els.widgetUptime.textContent = formatUptime(stats.uptime_seconds);
    els.widgetHost.textContent = stats.hostname || "-";
    els.widgetDisk.textContent = `${disk.toFixed(1)}%`;
    els.widgetDiskBar.style.width = `${disk}%`;

    const loadArr = Array.isArray(stats.load_avg) ? stats.load_avg : [0, 0, 0];
    els.dashCpuVal.textContent = `${cpu.toFixed(1)}%`;
    els.dashCpuCores.textContent = `${stats.cpu_cores || 1} cores`;
    els.dashCpuLoad.textContent = `Load ${Number(loadArr[0] || 0).toFixed(2)}`;

    els.cpuDetailVal.textContent = `${cpu.toFixed(1)}%`;
    els.cpuDetailCores.textContent = `${stats.cpu_cores || 1} logical cores`;
    els.cpuDetailLoad.textContent = loadArr.map((v) => Number(v || 0).toFixed(2)).join(" / ");

    els.dashRamVal.textContent = `${ram.toFixed(1)}%`;
    els.dashRamDetail.textContent = `${formatBytes(stats.memory.used)} / ${formatBytes(stats.memory.total)}`;

    els.ramDetailPct.textContent = `${ram.toFixed(1)}%`;
    els.ramDetailBytes.textContent = `${formatBytes(stats.memory.used)} / ${formatBytes(stats.memory.total)}`;
    els.ramDetailFree.textContent = formatBytes(stats.memory.free);
    els.diskDetailPct.textContent = `${disk.toFixed(1)}%`;
    els.diskDetailBytes.textContent = `${formatBytes(stats.disk.used)} / ${formatBytes(stats.disk.total)}`;

    els.dashNetRxRate.textContent = `${formatBytes(rxRate)}/s`;
    els.dashNetTxRate.textContent = `${formatBytes(txRate)}/s`;
    els.dashNetTotals.textContent = `Total ${formatBytes(stats.network.rx_bytes)} / ${formatBytes(stats.network.tx_bytes)}`;

    els.netRxRate.textContent = `${formatBytes(rxRate)}/s`;
    els.netTxRate.textContent = `${formatBytes(txRate)}/s`;
    els.netRxTotal.textContent = `Total: ${formatBytes(stats.network.rx_bytes)}`;
    els.netTxTotal.textContent = `Total: ${formatBytes(stats.network.tx_bytes)}`;
    state.latest = { cpu, ram, disk };
    renderAllCharts();
  } catch {}
}

function renderProcessSummary() {
  const runningContainers = state.containers.filter((c) => c.state === "running").length;
  els.dashProcCount.textContent = String(state.processes.length || state.containers.length);
  els.dashContainerRunning.textContent = `${runningContainers} / ${state.containers.length} containers active`;

  renderBars(els.dashProcBars, procBarItems(4), "Process list needs a Linux host (/proc)");
}

function renderProcessesTable() {
  if (!els.processesList) return;
  const isId = state.appearance && state.appearance.language === "id";
  if (state.processes.length === 0) {
    els.processesList.innerHTML = `<div class="proc-empty">${isId ? "Daftar proses host (/proc) tersedia di Linux VPS." : "Host /proc process list available on Linux VPS."}</div>`;
    return;
  }
  const q = els.procSearch ? els.procSearch.value.trim().toLowerCase() : "";
  const filtered = q
    ? state.processes.filter((p) =>
        String(p.name || "").toLowerCase().includes(q) ||
        String(p.pid || "").includes(q) ||
        String(p.state || "").toLowerCase().includes(q)
      )
    : state.processes;
  if (filtered.length === 0) {
    els.processesList.innerHTML = `<div class="proc-empty">${isId ? "Tidak ada proses yang cocok." : "No matching processes."}</div>`;
    return;
  }
  const maxKb = Math.max(1, ...filtered.map((p) => Number(p.memory_kb) || 0));
  els.processesList.innerHTML = "";
  filtered.forEach((p) => {
    const row = document.createElement("div");
    row.className = "proc-row";

    const nameCol = document.createElement("div");
    nameCol.className = "proc-name-col";

    const nameEl = document.createElement("div");
    nameEl.className = "proc-name";
    nameEl.textContent = p.name || "unknown";

    const badges = document.createElement("div");
    badges.className = "proc-badges";

    const pidPill = document.createElement("span");
    pidPill.className = "proc-pill mono";
    pidPill.textContent = `PID ${p.pid}`;

    const statePill = document.createElement("span");
    statePill.className = "proc-pill";
    statePill.textContent = p.state || "-";

    badges.append(pidPill, statePill);
    nameCol.append(nameEl, badges);

    const barWrap = document.createElement("div");
    barWrap.className = "proc-bar-wrap";
    const barFill = document.createElement("div");
    barFill.className = "proc-bar-fill";
    const pct = Math.max(2, Math.min(100, Math.round(((Number(p.memory_kb) || 0) / maxKb) * 100)));
    barFill.style.width = `${pct}%`;
    barWrap.appendChild(barFill);

    const memEl = document.createElement("div");
    memEl.className = "proc-mem mono";
    memEl.textContent = formatBytes((Number(p.memory_kb) || 0) * 1024);

    row.append(nameCol, barWrap, memEl);
    els.processesList.appendChild(row);
  });
}

if (els.procSearch) {
  els.procSearch.addEventListener("input", () => renderProcessesTable());
}

async function loadProcesses() {
  try {
    const list = await apiJson("/api/processes");
    state.processes = Array.isArray(list) ? list : [];
    renderProcessesTable();
    renderProcessSummary();
  } catch {}
}

function extractFirstPublicPort(ports) {
  if (!Array.isArray(ports)) return null;
  for (const p of ports) {
    const m = String(p).match(/^(\d+):/);
    if (m) return m[1];
  }
  return null;
}

function renderLauncherGrid() {
  els.launcherGrid.innerHTML = "";

  const strip = document.createElement("div");
  strip.className = "launcher-shortcuts";
  const isId = state.appearance && state.appearance.language === "id";
  const shortcuts = [
    { name: isId ? "App Terpasang" : "Installed Apps", icon: makeSystemTileSvg("files"), onClick: () => switchView("installed-apps") },
    { name: isId ? "Toko Aplikasi" : "App Store", icon: makeSystemTileSvg("store"), onClick: () => switchView("apps") },
    { name: isId ? "Manajer File" : "File Manager", icon: makeSystemTileSvg("files"), onClick: () => switchView("files") },
    { name: isId ? "+ App Kustom" : "+ Custom App", icon: makeSystemTileSvg("custom"), onClick: openCustomModal },
  ];
  shortcuts.forEach((sc) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "glass-btn launcher-shortcut-pill";
    btn.innerHTML = `<span class="shortcut-icon">${sc.icon}</span><span class="shortcut-label"></span>`;
    btn.querySelector(".shortcut-label").textContent = sc.name;
    btn.addEventListener("click", sc.onClick);
    strip.appendChild(btn);
  });
  els.launcherGrid.appendChild(strip);

  const cards = document.createElement("div");
  cards.className = "launcher-cards";

  if (!Array.isArray(state.containers) || state.containers.length === 0) {
    const empty = document.createElement("p");
    empty.className = "brand-meta";
    empty.textContent = isId ? "Belum ada container Docker." : "No Docker containers detected yet.";
    cards.appendChild(empty);
    els.launcherGrid.appendChild(cards);
    return;
  }

  state.containers.forEach((c) => {
    const card = document.createElement("article");
    card.className = "glass-tile dock-container-card";

    const port = extractFirstPublicPort(c.ports);
    const displayName = (c.name || c.id).replace(/^amoydash-/, "");
    const stateLower = (c.state || "stopped").toLowerCase();
    const isRunning = stateLower === "running";
    const statusText = port ? `${stateLower} · :${port}` : stateLower;

    const top = document.createElement("div");
    top.className = "dock-card-top";
    top.innerHTML = `
      <span class="dock-card-logo">${makeAppLogoSvg(`${displayName} ${c.image || ""}`)}</span>
      <div class="dock-card-info">
        <strong class="dock-card-name"></strong>
        <span class="dock-card-status mono"><span class="dock-dot ${isRunning ? "is-running" : "is-stopped"}"></span><span class="dock-card-status-text"></span></span>
      </div>
    `;
    top.querySelector(".dock-card-name").textContent = displayName;
    top.querySelector(".dock-card-status-text").textContent = statusText;

    const actions = document.createElement("div");
    actions.className = "dock-card-actions";

    if (port && isRunning) {
      const openBtn = document.createElement("button");
      openBtn.type = "button";
      openBtn.className = "glass-btn btn-sm";
      openBtn.textContent = isId ? "Buka" : "Open";
      openBtn.addEventListener("click", () => {
        window.open(`${window.location.protocol}//${window.location.hostname}:${port}`, "_blank", "noopener");
      });
      actions.appendChild(openBtn);
    }

    const logsBtn = document.createElement("button");
    logsBtn.type = "button";
    logsBtn.className = "glass-btn btn-sm";
    logsBtn.textContent = "Logs";
    logsBtn.addEventListener("click", () => {
      switchView("processes");
      openLogStream(c.id, displayName);
    });
    actions.appendChild(logsBtn);

    const restartBtn = document.createElement("button");
    restartBtn.type = "button";
    restartBtn.className = "glass-btn btn-sm";
    restartBtn.textContent = "Restart";
    restartBtn.addEventListener("click", () => handleContainerAction(c.id, displayName, "restart"));
    actions.appendChild(restartBtn);

    if (!port || !isRunning) {
      const powerBtn = document.createElement("button");
      powerBtn.type = "button";
      powerBtn.className = "glass-btn btn-sm";
      powerBtn.textContent = isRunning ? "Stop" : "Start";
      powerBtn.addEventListener("click", () =>
        handleContainerAction(c.id, displayName, isRunning ? "stop" : "start")
      );
      actions.appendChild(powerBtn);
    }

    card.append(top, actions);
    cards.appendChild(card);
  });

  els.launcherGrid.appendChild(cards);
}

async function loadContainersAndLauncher() {
  try {
    const list = await apiJson("/api/containers");
    state.containers = Array.isArray(list) ? list : [];
  } catch {
    state.containers = [];
  }
  renderLauncherGrid();
  renderContainersTable();
  renderProcessSummary();
}

function renderContainersTable() {
  if (!els.containersList) return;
  const isId = state.appearance && state.appearance.language === "id";
  if (els.containersCountBadge) {
    const running = state.containers.filter((c) => (c.state || "").toLowerCase() === "running").length;
    els.containersCountBadge.textContent = `${running}/${state.containers.length} ${isId ? "aktif" : "running"}`;
  }
  if (state.containers.length === 0) {
    els.containersList.innerHTML = `<div class="proc-empty">${isId ? "Belum ada container Docker." : "No Docker containers detected."}</div>`;
    return;
  }
  els.containersList.innerHTML = "";
  state.containers.forEach((c) => {
    const displayName = (c.name || c.id).replace(/^amoydash-/, "");
    const stateLower = (c.state || "unknown").toLowerCase();
    const isRunning = stateLower === "running";
    const ips = Array.isArray(c.ip_addresses) ? c.ip_addresses : [];
    const ports = Array.isArray(c.ports) ? c.ports : [];

    const row = document.createElement("div");
    row.className = "ctr-row";

    const main = document.createElement("div");
    main.className = "ctr-main";

    const logo = document.createElement("span");
    logo.className = "ctr-logo";
    logo.innerHTML = makeAppLogoSvg(`${displayName} ${c.image || ""}`);

    const info = document.createElement("div");
    info.className = "ctr-info";

    const titleLine = document.createElement("div");
    titleLine.className = "ctr-title-line";

    const nameEl = document.createElement("strong");
    nameEl.className = "ctr-name";
    nameEl.textContent = c.name || c.id;

    const statePill = document.createElement("span");
    statePill.className = `ctr-state-pill ${isRunning ? "is-running" : "is-stopped"}`;
    statePill.innerHTML = `<span class="dock-dot ${isRunning ? "is-running" : "is-stopped"}"></span><span></span>`;
    statePill.lastElementChild.textContent = stateLower;

    titleLine.append(nameEl, statePill);

    const metaLine = document.createElement("div");
    metaLine.className = "ctr-meta-line";

    if (c.image) {
      const imgTag = document.createElement("span");
      imgTag.className = "ctr-tag mono";
      imgTag.textContent = c.image;
      imgTag.title = c.image;
      metaLine.appendChild(imgTag);
    }

    if (ips.length > 0) {
      const ipTag = document.createElement("span");
      ipTag.className = "ctr-tag mono";
      ipTag.textContent = `IP ${ips.join(", ")}`;
      metaLine.appendChild(ipTag);
    }

    if (ports.length > 0) {
      const portTag = document.createElement("span");
      portTag.className = "ctr-tag mono";
      portTag.textContent = ports.join(", ");
      metaLine.appendChild(portTag);
    }

    info.append(titleLine, metaLine);
    main.append(logo, info);

    const actions = document.createElement("div");
    actions.className = "ctr-actions";
    const actionButtons = [
      isRunning
        ? { label: "Stop", action: "stop", cls: "glass-btn btn-sm" }
        : { label: "Start", action: "start", cls: "glass-btn btn-sm" },
      { label: "Restart", action: "restart", cls: "glass-btn btn-sm" },
      { label: "Logs", action: "logs", cls: "glass-btn btn-sm" },
      { label: "Shell", action: "shell", cls: "glass-btn btn-sm" },
      { label: "Remove", action: "remove", cls: "glass-btn btn-sm btn-danger" },
    ];
    actionButtons.forEach(({ label, action, cls }) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = cls;
      btn.textContent = label;
      btn.addEventListener("click", () => handleContainerAction(c.id, c.name || c.id, action));
      actions.appendChild(btn);
    });

    row.append(main, actions);
    els.containersList.appendChild(row);
  });
}

async function handleContainerAction(id, name, action) {
  if (action === "logs") {
    openLogStream(id, name);
    return;
  }
  if (action === "shell") {
    openContainerShell(id, name);
    return;
  }
  try {
    if (action === "remove") {
      await apiJson(`/api/containers/${encodeURIComponent(id)}`, { method: "DELETE" });
      showBanner(`Removed ${name}`);
    } else {
      await apiJson(`/api/containers/${encodeURIComponent(id)}/${action}`, { method: "POST" });
      showBanner(`${name}: ${action} complete`);
    }
    loadContainersAndLauncher();
  } catch (err) {
    showBanner(err.message, "error");
  }
}

function stopLogStream() {
  if (state.logAbort) {
    state.logAbort.abort();
    state.logAbort = null;
  }
  els.logPanel.classList.add("is-hidden");
}

async function openLogStream(id, name) {
  stopLogStream();
  const tail = Math.min(2000, Math.max(1, Number(els.logTailInput.value) || 200));
  els.logTitle.textContent = `Logs: ${name}`;
  els.logOutput.textContent = "Connecting...\n";
  els.logPanel.classList.remove("is-hidden");

  const controller = new AbortController();
  state.logAbort = controller;
  try {
    const res = await fetch(`/api/containers/${encodeURIComponent(id)}/logs?tail=${tail}`, {
      credentials: "same-origin",
      signal: controller.signal,
    });
    if (!res.ok) {
      els.logOutput.textContent = `Log stream failed (${res.status})`;
      return;
    }
    els.logOutput.textContent = "";
    const reader = res.body.getReader();
    const decoder = new TextDecoder();
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      els.logOutput.textContent += decoder.decode(value, { stream: true });
      els.logOutput.scrollTop = els.logOutput.scrollHeight;
    }
  } catch (err) {
    if (err.name !== "AbortError") {
      els.logOutput.textContent += `\n[error: ${err.message}]`;
    }
  }
}

function renderAppCategories() {
  const categories = ["All", ...new Set(state.appsCatalog.map((a) => a.category || "Other"))];
  els.appsCategories.innerHTML = "";
  categories.forEach((cat) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = `cat-btn${state.appsCategory === cat ? " is-active" : ""}`;
    btn.textContent = cat;
    btn.addEventListener("click", () => {
      state.appsCategory = cat;
      renderAppCategories();
      renderApps();
    });
    els.appsCategories.appendChild(btn);
  });
}

function renderApps() {
  const q = state.appsQuery.trim().toLowerCase();
  const filtered = state.appsCatalog.filter((app) => {
    const catOk = state.appsCategory === "All" || (app.category || "Other") === state.appsCategory;
    const hay = `${app.name} ${app.description} ${app.id} ${app.category || ""}`.toLowerCase();
    return catOk && (!q || hay.includes(q));
  });

  if (filtered.length === 0) {
    els.appsList.innerHTML = '<p class="state-cell">No matching apps found.</p>';
    return;
  }

  els.appsList.innerHTML = "";
  filtered.forEach((app) => {
    const card = document.createElement("article");
    card.className = "glass-tile app-card";
    card.innerHTML = `
      <div class="app-card-top">
        <span class="folder-logo"></span>
        <div>
          <h3></h3>
          <p></p>
        </div>
      </div>
      <div class="app-card-foot">
        <span class="brand-meta mono"></span>
        <button type="button" class="glass-btn btn-accent btn-sm">Customize &amp; Install</button>
      </div>
    `;
    const logoSlot = card.querySelector(".folder-logo");
    if (app.icon_url) {
      const img = document.createElement("img");
      img.className = "app-icon-img";
      img.src = app.icon_url;
      img.alt = "";
      img.loading = "lazy";
      img.addEventListener("error", () => {
        logoSlot.innerHTML = makeAppLogoSvg(app.id);
      });
      logoSlot.appendChild(img);
    } else {
      logoSlot.innerHTML = makeAppLogoSvg(app.id);
    }
    card.querySelector("h3").textContent = app.name;
    card.querySelector("p").textContent = app.description;
    const cat = app.category || "Stack";
    const src = app.source && app.source !== "Built-in" ? ` · ${app.source}` : "";
    card.querySelector(".brand-meta").textContent = `${cat}${src}`;
    card.querySelector("button").addEventListener("click", () => openInstallModal(app.id));
    els.appsList.appendChild(card);
  });
}

function renderAppStores(stores) {
  if (!els.storesList) return;
  els.storesList.innerHTML = "";
  if (!Array.isArray(stores) || stores.length === 0) {
    const empty = document.createElement("p");
    empty.className = "state-cell";
    empty.textContent = "No external stores configured.";
    els.storesList.appendChild(empty);
    return;
  }
  stores.forEach((store) => {
    const row = document.createElement("div");
    row.className = "store-item";
    const info = document.createElement("div");
    info.className = "store-item-info";
    const nameEl = document.createElement("div");
    nameEl.className = "store-item-name";
    nameEl.textContent = `${store.name} (${store.app_count || 0} apps)`;
    const urlEl = document.createElement("div");
    urlEl.className = "store-item-url mono";
    urlEl.textContent = store.url;
    info.appendChild(nameEl);
    info.appendChild(urlEl);

    const actions = document.createElement("div");
    actions.className = "btn-row";
    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "glass-btn btn-sm btn-danger";
    delBtn.textContent = "Remove";
    delBtn.addEventListener("click", async () => {
      if (!window.confirm(`Remove store "${store.name}" and its synced apps?`)) return;
      try {
        const updated = await apiJson(`/api/apps/stores/${encodeURIComponent(store.id)}`, {
          method: "DELETE",
        });
        renderAppStores(updated);
        loadApps();
        showBanner(`Store "${store.name}" removed.`);
      } catch (err) {
        showBanner(err.message, true);
      }
    });
    actions.appendChild(delBtn);

    row.appendChild(info);
    row.appendChild(actions);
    els.storesList.appendChild(row);
  });
}

async function loadAppStores() {
  if (!els.storesList) return;
  try {
    const stores = await apiJson("/api/apps/stores");
    renderAppStores(stores);
  } catch {}
}

async function loadApps() {
  try {
    const apps = await apiJson("/api/apps");
    state.appsCatalog = Array.isArray(apps) ? apps : [];
    renderAppCategories();
    renderApps();
  } catch (err) {
    els.appsList.innerHTML = `<p class="state-cell">${err.message}</p>`;
  }
}

function renderStacks() {
  if (state.stacks.length === 0) {
    els.stacksList.innerHTML = '<p class="state-cell">No managed stacks installed yet.</p>';
    return;
  }
  const updatesMap = state.stackUpdates || {};
  els.stacksList.innerHTML = "";
  state.stacks.forEach((s) => {
    const upd = updatesMap[s.name];
    let badgeHtml = "";
    if (upd) {
      if (upd.status === "update_available") {
        badgeHtml = '<span class="backup-pill is-warning mono">Update Available</span>';
      } else if (upd.status === "up_to_date") {
        badgeHtml = '<span class="backup-pill is-success mono">Up to date</span>';
      } else if (upd.status === "not_pulled") {
        badgeHtml = '<span class="backup-pill is-pruned mono">Not pulled</span>';
      } else {
        badgeHtml = '<span class="backup-pill is-pruned mono">Check unavailable</span>';
      }
    }
    const row = document.createElement("div");
    row.className = "glass-tile stack-row";
    row.innerHTML = `
      <div class="stack-card-top">
        <span class="stack-card-logo">${makeAppLogoSvg(s.name)}</span>
        <div class="stack-row-info">
          <div class="stack-row-title">
            <strong class="mono"></strong>
            ${badgeHtml}
          </div>
          <div class="brand-meta mono"></div>
        </div>
      </div>
      <div class="stack-row-actions">
        <button type="button" class="glass-btn btn-sm stack-update-btn">Update</button>
        <button type="button" class="glass-btn btn-danger btn-sm stack-uninstall-btn">Uninstall</button>
      </div>
    `;
    row.querySelector("strong").textContent = s.name;
    row.querySelector(".brand-meta").textContent = s.path;
    const updateBtn = row.querySelector(".stack-update-btn");
    if (upd && upd.status === "update_available") {
      updateBtn.classList.add("btn-accent");
    }
    updateBtn.addEventListener("click", async () => {
      updateBtn.disabled = true;
      updateBtn.textContent = "Updating...";
      try {
        const prune = Boolean(els.stackUpdatePruneCheck && els.stackUpdatePruneCheck.checked);
        await apiJson(`/api/stacks/${encodeURIComponent(s.name)}/update`, {
          method: "POST",
          body: JSON.stringify({ prune }),
        });
        showBanner(`Updating stack ${s.name}... Check live job progress.`);
        pollInstallJobs();
      } catch (err) {
        showBanner(err.message, "error");
      } finally {
        updateBtn.disabled = false;
        updateBtn.textContent = "Update";
      }
    });
    row.querySelector(".stack-uninstall-btn").addEventListener("click", async () => {
      try {
        await apiJson(`/api/stacks/${encodeURIComponent(s.name)}`, { method: "DELETE" });
        showBanner(`Uninstalled stack ${s.name}`);
        loadStacks();
        loadContainersAndLauncher();
      } catch (err) {
        showBanner(err.message, "error");
      }
    });
    els.stacksList.appendChild(row);
  });
}

async function loadStacks() {
  try {
    const stacks = await apiJson("/api/stacks");
    state.stacks = Array.isArray(stacks) ? stacks : [];
    renderStacks();
  } catch {}
}

if (els.checkStackUpdatesBtn) {
  els.checkStackUpdatesBtn.addEventListener("click", async () => {
    const orig = els.checkStackUpdatesBtn.textContent;
    els.checkStackUpdatesBtn.disabled = true;
    els.checkStackUpdatesBtn.textContent = "Checking...";
    try {
      const results = await apiJson("/api/stacks/check-updates", { method: "POST" });
      const map = {};
      let availableCount = 0;
      (Array.isArray(results) ? results : []).forEach((item) => {
        map[item.name] = item;
        if (item.status === "update_available") availableCount += 1;
      });
      state.stackUpdates = map;
      renderStacks();
      if (availableCount > 0) {
        showBanner(`${availableCount} stack(s) have image updates available.`);
      } else {
        showBanner("All checked stacks are up to date.");
      }
    } catch (err) {
      showBanner(err.message, "error");
    } finally {
      els.checkStackUpdatesBtn.disabled = false;
      els.checkStackUpdatesBtn.textContent = orig;
    }
  });
}

function setInstallTab(mode) {
  state.installMode = mode;
  document.querySelectorAll("[data-install-tab]").forEach((btn) => {
    btn.classList.toggle("is-active", btn.dataset.installTab === mode);
  });
  els.installPaneForm.classList.toggle("is-hidden", mode !== "form");
  els.installPaneYaml.classList.toggle("is-hidden", mode !== "yaml");
}

function setCustomTab(mode) {
  state.customMode = mode;
  document.querySelectorAll("[data-custom-tab]").forEach((btn) => {
    btn.classList.toggle("is-active", btn.dataset.customTab === mode);
  });
  els.customPaneForm.classList.toggle("is-hidden", mode !== "form");
  els.customPaneYaml.classList.toggle("is-hidden", mode !== "yaml");
}

async function openInstallModal(appId) {
  els.installError.classList.add("is-hidden");
  setInstallTab("form");
  try {
    const detail = await apiJson(`/api/apps/${encodeURIComponent(appId)}`);
    els.installAppId.value = detail.id;
    els.installAppDesc.textContent = `${detail.name}: ${detail.description}`;
    els.installStackName.value = detail.id;
    els.installImage.value = detail.image || "";
    els.installRestart.value = detail.restart_policy || "unless-stopped";
    els.installPorts.value = "";
    els.installVolumes.value = "";
    els.installYaml.value = detail.compose_yaml || "";
    const vars = Object.entries(detail.default_vars || {})
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([k, v]) => `${k}=${v}`);
    els.installVars.value = vars.join("\n");
    els.installModal.showModal();
  } catch (err) {
    showBanner(err.message, "error");
  }
}

function openCustomModal() {
  els.customError.classList.add("is-hidden");
  setCustomTab("form");
  els.customName.value = "";
  els.customImage.value = "";
  els.customPorts.value = "";
  els.customVolumes.value = "";
  els.customEnv.value = "";
  els.customYaml.value = "";
  els.customModal.showModal();
}

function parseKeyValues(raw) {
  const out = {};
  for (const line of raw.split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    const eq = t.indexOf("=");
    if (eq <= 0) throw new Error(`Invalid KEY=VALUE line: ${t}`);
    out[t.slice(0, eq).trim()] = t.slice(eq + 1).trim();
  }
  return out;
}

function parsePorts(raw) {
  const list = [];
  for (const line of raw.split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    const [pair, protoRaw] = t.split("/");
    const [hostStr, contStr] = pair.split(":");
    const host = Number(hostStr);
    const container = Number(contStr);
    if (!host || !container) throw new Error(`Invalid port mapping: ${t}`);
    list.push({ host, container, protocol: (protoRaw || "tcp").toLowerCase() });
  }
  return list;
}

function parseVolumes(raw) {
  const list = [];
  for (const line of raw.split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    const idx = t.indexOf(":");
    if (idx <= 0) throw new Error(`Invalid volume mapping: ${t}`);
    list.push({ source: t.slice(0, idx).trim(), target: t.slice(idx + 1).trim() });
  }
  return list;
}

function joinPath(base, name) {
  if (!base) return name;
  const normalized = base.replace(/\\+/g, "/");
  return normalized.endsWith("/") ? `${normalized}${name}` : `${normalized}/${name}`;
}

function parentPath(path) {
  const normalized = path.replace(/\\+/g, "/").replace(/\/+$/, "");
  const idx = normalized.lastIndexOf("/");
  if (idx <= 0) return "/";
  return normalized.slice(0, idx);
}

function normalizePath(p) {
  return String(p || "").replace(/\\+/g, "/").replace(/\/+$/, "") || "/";
}

function updateFileNavButtons() {
  els.filesBackBtn.disabled = state.fileHistory.length === 0;
  const cur = normalizePath(state.currentPath);
  const atRoot = !state.currentPath || state.fileRoots.some((r) => normalizePath(r) === cur);
  els.filesUpBtn.disabled = atRoot;
}

function makeFmIconSvg(kind) {
  if (kind === "up") {
    return '<svg viewBox="0 0 36 36" width="34" height="34" aria-hidden="true"><path d="M3 9a3 3 0 0 1 3-3h8l3 3h13a3 3 0 0 1 3 3v16a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V9z" fill="#f59e0b"/><path d="M18 13l6 7h-4v7h-4v-7h-4l6-7z" fill="#16a34a"/></svg>';
  }
  if (kind === "directory") {
    return '<svg viewBox="0 0 36 36" width="34" height="34" aria-hidden="true"><path d="M3 9a3 3 0 0 1 3-3h8l3 3h13a3 3 0 0 1 3 3v16a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V9z" fill="#f59e0b"/><path d="M3 13h30v15a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V13z" fill="#fbbf24" opacity="0.28"/></svg>';
  }
  const colorMap = {
    code: "#38bdf8",
    archive: "#34d399",
    image: "#a78bfa",
    file: "#94a3b8",
  };
  const fill = colorMap[kind] || "#94a3b8";
  return `<svg viewBox="0 0 36 36" width="32" height="32" aria-hidden="true"><path d="M8 4h13l7 7v21a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z" fill="${fill}" opacity="0.22" stroke="${fill}" stroke-width="1.6"/><path d="M21 4v7h7" fill="none" stroke="${fill}" stroke-width="1.6"/><path d="M11 18h14M11 23h10" stroke="${fill}" stroke-width="1.8" stroke-linecap="round"/></svg>`;
}

function classifyFileIconKind(entry) {
  if (entry.type === "directory") return "directory";
  const lower = (entry.name || "").toLowerCase();
  if (/\.(tar|gz|tgz|zip|7z|rar|xz|bz2)$/.test(lower)) return "archive";
  if (/\.(png|jpg|jpeg|webp|gif|svg|ico)$/.test(lower)) return "image";
  if (/\.(yml|yaml|json|toml|env|conf|sh|js|ts|py|rs|md|txt|log|cfg|ini|css|html)$/.test(lower)) return "code";
  return "file";
}

function formatShortDate(unixSeconds) {
  if (!unixSeconds) return "-";
  const d = new Date(unixSeconds * 1000);
  const dd = String(d.getDate()).padStart(2, "0");
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const yy = String(d.getFullYear()).slice(-2);
  return `${dd}/${mm}/${yy}`;
}

function updateFmQuickNavActive() {
  if (!els.filesQuickNav) return;
  const cur = normalizePath(state.currentPath || "");
  els.filesQuickNav.querySelectorAll("[data-fm-root]").forEach((btn) => {
    const root = normalizePath(btn.dataset.fmRoot || "");
    const active = cur === root || cur.startsWith(`${root}/`);
    btn.classList.toggle("is-active", active);
  });
}

function fileExtOf(name) {
  const idx = (name || "").lastIndexOf(".");
  return idx > 0 ? name.slice(idx + 1).toLowerCase() : "";
}

function sortFileEntries(list, mode) {
  return [...list].sort((a, b) => {
    const aDir = a.type === "directory" ? 0 : 1;
    const bDir = b.type === "directory" ? 0 : 1;
    if (aDir !== bDir) return aDir - bDir;

    const aName = (a.name || "").toLowerCase();
    const bName = (b.name || "").toLowerCase();
    const aMod = Number(a.modified) || 0;
    const bMod = Number(b.modified) || 0;
    const aSize = Number(a.size) || 0;
    const bSize = Number(b.size) || 0;

    if (mode === "name_desc") return bName.localeCompare(aName);
    if (mode === "modified_desc") return bMod - aMod || aName.localeCompare(bName);
    if (mode === "modified_asc") return aMod - bMod || aName.localeCompare(bName);
    if (mode === "size_desc") return bSize - aSize || aName.localeCompare(bName);
    if (mode === "size_asc") return aSize - bSize || aName.localeCompare(bName);
    if (mode === "type_asc") {
      return fileExtOf(a.name).localeCompare(fileExtOf(b.name)) || aName.localeCompare(bName);
    }
    return aName.localeCompare(bName);
  });
}

function renderFilesList() {
  if (!els.filesList) return;
  const query = (els.filesSearchInput ? els.filesSearchInput.value : "").trim().toLowerCase();
  const sortMode = els.filesSortSelect ? els.filesSortSelect.value : "name_asc";
  const filtered = (state.currentFileEntries || []).filter((e) =>
    !query || (e.name || "").toLowerCase().includes(query)
  );
  const entries = sortFileEntries(filtered, sortMode);

  els.filesList.innerHTML = "";

  const parent = parentPath(state.currentPath);
  if (parent && parent !== state.currentPath) {
    const upRow = document.createElement("div");
    upRow.className = "fm-row";
    const mainBtn = document.createElement("button");
    mainBtn.type = "button";
    mainBtn.className = "fm-row-main";
    mainBtn.innerHTML = `<span class="fm-icon">${makeFmIconSvg("up")}</span><span class="fm-row-text"><span class="fm-row-name mono">..</span><span class="fm-row-sub">Parent folder</span></span>`;
    mainBtn.addEventListener("click", () => loadFiles(parent));
    upRow.appendChild(mainBtn);
    els.filesList.appendChild(upRow);
  }

  if (entries.length === 0) {
    const empty = document.createElement("p");
    empty.className = "state-cell";
    empty.textContent = query ? "No matching files or folders." : "Directory is empty.";
    els.filesList.appendChild(empty);
    return;
  }

  entries.forEach((entry) => {
    const fullPath = joinPath(state.currentPath, entry.name);
    const isDir = entry.type === "directory";
    const iconKind = classifyFileIconKind(entry);

    const row = document.createElement("div");
    row.className = "fm-row";
    row.setAttribute("role", "listitem");

    const mainBtn = document.createElement("button");
    mainBtn.type = "button";
    mainBtn.className = "fm-row-main";
    const iconSpan = document.createElement("span");
    iconSpan.className = "fm-icon";
    iconSpan.innerHTML = makeFmIconSvg(iconKind);

    const textWrap = document.createElement("span");
    textWrap.className = "fm-row-text";
    const nameEl = document.createElement("span");
    nameEl.className = "fm-row-name";
    nameEl.textContent = entry.name;
    const subEl = document.createElement("span");
    subEl.className = "fm-row-sub mono";
    subEl.textContent = isDir ? "Folder" : formatBytes(entry.size);
    textWrap.append(nameEl, subEl);
    mainBtn.append(iconSpan, textWrap);

    if (isDir && state.currentPath) {
      mainBtn.addEventListener("click", () => loadFiles(fullPath));
    } else if (!isDir && state.currentPath) {
      mainBtn.addEventListener("click", () => openFileEditor(fullPath, entry.name));
    }

    const right = document.createElement("div");
    right.className = "fm-row-right";

    const dateEl = document.createElement("span");
    dateEl.className = "fm-row-date mono";
    dateEl.textContent = formatShortDate(entry.modified);

    const acts = document.createElement("div");
    acts.className = "fm-row-actions";

    if (!isDir && state.currentPath) {
      const editBtn = document.createElement("button");
      editBtn.type = "button";
      editBtn.className = "glass-btn btn-sm";
      editBtn.textContent = "Edit";
      editBtn.addEventListener("click", () => openFileEditor(fullPath, entry.name));
      acts.appendChild(editBtn);

      const dl = document.createElement("a");
      dl.className = "glass-btn btn-sm";
      const nodeParam =
        state.activeNodeId && state.activeNodeId !== "local"
          ? `&_node=${encodeURIComponent(state.activeNodeId)}`
          : "";
      dl.href = `/api/files/download?path=${encodeURIComponent(fullPath)}${nodeParam}`;
      dl.textContent = "DL";
      dl.title = "Download";
      acts.appendChild(dl);
    }

    if (state.currentPath) {
      const renBtn = document.createElement("button");
      renBtn.type = "button";
      renBtn.className = "glass-btn btn-sm";
      renBtn.textContent = "Rename";
      renBtn.addEventListener("click", async () => {
        const nextName = window.prompt("New name:", entry.name);
        if (!nextName || !nextName.trim() || nextName.trim() === entry.name) return;
        try {
          await apiJson("/api/files/rename", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({
              from: fullPath,
              to: joinPath(state.currentPath, nextName.trim()),
            }),
          });
          showBanner(`Renamed to ${nextName.trim()}`);
          loadFiles(state.currentPath);
        } catch (err) {
          showBanner(err.message, "error");
        }
      });
      acts.appendChild(renBtn);

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "glass-btn btn-sm btn-danger";
      delBtn.textContent = "Del";
      delBtn.title = "Delete";
      delBtn.addEventListener("click", async () => {
        try {
          await apiJson(`/api/files?path=${encodeURIComponent(fullPath)}`, { method: "DELETE" });
          showBanner(`Deleted ${entry.name}`);
          loadFiles(state.currentPath);
        } catch (err) {
          showBanner(err.message, "error");
        }
      });
      acts.appendChild(delBtn);
    }

    right.append(dateEl, acts);
    row.append(mainBtn, right);
    els.filesList.appendChild(row);
  });
}

async function loadFiles(targetPath = "", recordHistory = true) {
  if (!state.fileScrollMap) state.fileScrollMap = {};
  const prevPath = state.currentPath ? normalizePath(state.currentPath) : "";
  if (prevPath) {
    state.fileScrollMap[prevPath] =
      window.scrollY || (document.scrollingElement ? document.scrollingElement.scrollTop : 0);
  }
  const nextNorm = targetPath ? normalizePath(targetPath) : "";
  const isGoingUpOrBack =
    !recordHistory || (prevPath && nextNorm && prevPath.startsWith(`${nextNorm}/`));

  if (els.filesList) {
    els.filesList.innerHTML = '<p class="state-cell">Loading directory...</p>';
  }
  const query = targetPath ? `?path=${encodeURIComponent(targetPath)}` : "";
  try {
    const entries = await apiJson(`/api/files${query}`);
    if (targetPath) {
      if (recordHistory && state.currentPath && normalizePath(state.currentPath) !== normalizePath(targetPath)) {
        state.fileHistory.push(state.currentPath);
      }
      state.currentPath = targetPath;
      els.filesPathInput.value = targetPath;
    }
    if (els.filesSearchInput) els.filesSearchInput.value = "";
    state.currentFileEntries = Array.isArray(entries) ? entries : [];
    updateFileNavButtons();
    updateFmQuickNavActive();
    renderFilesList();

    const curNorm = state.currentPath ? normalizePath(state.currentPath) : "";
    const restoreY =
      isGoingUpOrBack && curNorm && typeof state.fileScrollMap[curNorm] === "number"
        ? state.fileScrollMap[curNorm]
        : 0;
    window.requestAnimationFrame(() => {
      window.scrollTo({ top: restoreY, behavior: "instant" });
    });
  } catch (err) {
    if (els.filesList) {
      els.filesList.innerHTML = "";
      const p = document.createElement("p");
      p.className = "state-cell";
      p.textContent = err.message;
      els.filesList.appendChild(p);
    }
  }
}

async function openFileEditor(path, name) {
  els.editorError.classList.add("is-hidden");
  try {
    const res = await apiJson(`/api/files/content?path=${encodeURIComponent(path)}`);
    els.editorHeading.textContent = `Edit: ${name}`;
    els.editorFilePath.value = path;
    els.editorTextarea.value = res.content || "";
    els.fileEditorModal.showModal();
  } catch (err) {
    showBanner(err.message, "error");
  }
}

const PROVIDER_LABELS = {
  drive: "Google Drive",
  onedrive: "OneDrive",
  dropbox: "Dropbox",
  s3: "S3 / R2",
  webdav: "WebDAV",
  sftp: "SFTP",
};

function updateMountProviderFields() {
  const p = els.mountProvider.value;
  const isOauth = p === "drive" || p === "onedrive" || p === "dropbox";
  els.mountFieldsOauth.classList.toggle("is-hidden", !isOauth);
  els.mountFieldsS3.classList.toggle("is-hidden", p !== "s3");
  els.mountFieldsWebdav.classList.toggle("is-hidden", p !== "webdav");
  els.mountFieldsSftp.classList.toggle("is-hidden", p !== "sftp");
}

async function loadFileLocations() {
  try {
    const [rootsData, mountsData] = await Promise.all([
      apiJson("/api/files/roots"),
      apiJson("/api/mounts"),
    ]);

    state.fileRoots = Array.isArray(rootsData.roots) ? rootsData.roots : [];
    els.hostRootsList.innerHTML = "";
    state.fileRoots.forEach((r) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "loc-item mono";
      btn.textContent = r;
      btn.addEventListener("click", () => loadFiles(r));
      els.hostRootsList.appendChild(btn);
    });
    const firstRoot = state.fileRoots[0] || "";

    const ready = Boolean(mountsData.rclone_available && mountsData.fuse_available);
    els.rcloneStatusBadge.textContent = ready ? "rclone ready" : "rclone missing";
    els.rcloneHint.classList.toggle("is-hidden", ready);

    const items = mountsData.items || [];
    if (items.length === 0) {
      els.cloudMountsList.innerHTML = '<span class="brand-meta">No cloud drives configured.</span>';
      return firstRoot;
    }

    els.cloudMountsList.innerHTML = "";
    items.forEach((m) => {
      const card = document.createElement("div");
      card.className = "mount-card";
      card.innerHTML = `
        <div class="mount-card-top">
          <button type="button" class="mount-open-btn mono"></button>
          <span class="brand-meta mono"></span>
        </div>
        <div class="btn-row"></div>
      `;
      const openBtn = card.querySelector(".mount-open-btn");
      openBtn.textContent = m.name;
      openBtn.addEventListener("click", () => loadFiles(m.mount_point));

      card.querySelector(".brand-meta").textContent = `${PROVIDER_LABELS[m.provider] || m.provider} · ${m.mounted ? "mounted" : "idle"}`;

      const row = card.querySelector(".btn-row");
      const toggleBtn = document.createElement("button");
      toggleBtn.type = "button";
      toggleBtn.className = "glass-btn btn-sm";
      toggleBtn.textContent = m.mounted ? "Unmount" : "Mount";
      toggleBtn.addEventListener("click", async () => {
        try {
          const action = m.mounted ? "unmount" : "mount";
          await apiJson(`/api/mounts/${encodeURIComponent(m.name)}/${action}`, { method: "POST" });
          showBanner(`${m.name}: ${action}ed`);
          loadFileLocations();
        } catch (err) {
          showBanner(err.message, "error");
        }
      });

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "glass-btn btn-sm btn-danger";
      delBtn.textContent = "Remove";
      delBtn.addEventListener("click", async () => {
        try {
          await apiJson(`/api/mounts/${encodeURIComponent(m.name)}`, { method: "DELETE" });
          showBanner(`Removed cloud mount ${m.name}`);
          loadFileLocations();
        } catch (err) {
          showBanner(err.message, "error");
        }
      });

      row.append(toggleBtn, delBtn);
      els.cloudMountsList.appendChild(card);
    });
    return firstRoot;
  } catch {
    return "";
  }
}

function buildMountConfigFromForm() {
  const p = els.mountProvider.value;
  if (p === "drive" || p === "onedrive" || p === "dropbox") {
    const token = els.mountOauthToken.value.trim();
    if (!token) throw new Error("Paste the rclone OAuth token JSON first.");
    const cfg = { token };
    if (p === "drive") cfg.scope = "drive";
    return cfg;
  }
  if (p === "s3") {
    const key = els.mountS3Key.value.trim();
    const secret = els.mountS3Secret.value.trim();
    if (!key || !secret) throw new Error("Access Key ID and Secret Access Key are required.");
    const cfg = {
      provider: els.mountS3Vendor.value,
      access_key_id: key,
      secret_access_key: secret,
      region: els.mountS3Region.value.trim() || "auto",
    };
    if (els.mountS3Endpoint.value.trim()) {
      cfg.endpoint = els.mountS3Endpoint.value.trim();
    }
    return cfg;
  }
  if (p === "webdav") {
    const url = els.mountWebdavUrl.value.trim();
    if (!url) throw new Error("WebDAV URL is required.");
    return {
      url,
      vendor: "other",
      user: els.mountWebdavUser.value.trim(),
      pass: els.mountWebdavPass.value,
    };
  }
  const host = els.mountSftpHost.value.trim();
  const user = els.mountSftpUser.value.trim();
  if (!host || !user) throw new Error("SSH Host and Username are required.");
  const cfg = {
    host,
    port: String(Number(els.mountSftpPort.value) || 22),
    user,
  };
  if (els.mountSftpPass.value) cfg.pass = els.mountSftpPass.value;
  if (els.mountSftpKey.value.trim()) cfg.key_file = els.mountSftpKey.value.trim();
  return cfg;
}

function collapseSidebar() {
  if (!els.sidebar.classList.contains("is-collapsed")) {
    els.sidebar.classList.add("is-collapsed");
    els.sidebarToggle.setAttribute("aria-expanded", "false");
    if (els.appShell) els.appShell.classList.remove("is-dock-expanded");
    window.requestAnimationFrame(renderAllCharts);
  }
}

els.sidebarToggle.addEventListener("click", () => {
  const collapsed = els.sidebar.classList.toggle("is-collapsed");
  els.sidebarToggle.setAttribute("aria-expanded", String(!collapsed));
  if (els.appShell) els.appShell.classList.toggle("is-dock-expanded", !collapsed);
  window.requestAnimationFrame(renderAllCharts);
});

if (els.widgetProfileBtn) {
  els.widgetProfileBtn.addEventListener("click", () => {
    if (els.openAppearanceBtn) els.openAppearanceBtn.click();
  });
}

document.addEventListener("pointerdown", (e) => {
  if (!e.target.closest("#sidebar")) {
    collapseSidebar();
  }
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && !document.querySelector("dialog[open]")) {
    collapseSidebar();
  }
});

els.dockItems.forEach((btn) => {
  btn.addEventListener("click", () => {
    switchView(btn.dataset.view);
    collapseSidebar();
  });
});

els.jumpBtns.forEach((btn) => {
  btn.addEventListener("click", () => switchView(btn.dataset.jump));
});

document.querySelectorAll("[data-install-tab]").forEach((btn) => {
  btn.addEventListener("click", () => setInstallTab(btn.dataset.installTab));
});

document.querySelectorAll("[data-custom-tab]").forEach((btn) => {
  btn.addEventListener("click", () => setCustomTab(btn.dataset.customTab));
});

els.loginForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.loginError.classList.add("is-hidden");
  const username = els.loginUsername.value.trim();
  try {
    await apiJson("/api/login", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ username, password: els.loginPassword.value }),
    });
    els.loginPassword.value = "";
    const me = await apiJson("/api/auth/me");
    setSignedIn(true, me.username || username);
    maybePromptInitialSetup(me);
    showBanner("Welcome back.");
  } catch (err) {
    els.loginError.textContent = err.message;
    els.loginError.classList.remove("is-hidden");
  }
});

els.logoutBtn.addEventListener("click", async () => {
  try {
    await apiJson("/api/logout", { method: "POST" });
  } catch {}
  setSignedIn(false);
});

els.refreshContainersBtn.addEventListener("click", () => {
  loadContainersAndLauncher();
  loadProcesses();
});
els.logCloseBtn.addEventListener("click", stopLogStream);
els.refreshAppsBtn.addEventListener("click", () => {
  loadApps();
  loadStacks();
  loadAppStores();
});

if (els.toggleStoresBtn && els.storesPanel) {
  els.toggleStoresBtn.addEventListener("click", () => {
    els.storesPanel.classList.toggle("is-hidden");
    if (!els.storesPanel.classList.contains("is-hidden")) {
      loadAppStores();
    }
  });
}

if (els.syncStoresBtn) {
  els.syncStoresBtn.addEventListener("click", async () => {
    const prevText = els.syncStoresBtn.textContent;
    els.syncStoresBtn.disabled = true;
    els.syncStoresBtn.textContent = "Syncing...";
    try {
      const res = await apiJson("/api/apps/stores/sync", { method: "POST" });
      renderAppStores(res.stores || []);
      await loadApps();
      const warnNote =
        Array.isArray(res.warnings) && res.warnings.length > 0
          ? ` (${res.warnings.length} store warning)`
          : "";
      showBanner(
        `Synced ${res.total_external_apps || 0} apps from ${res.synced_stores || 0} store(s)${warnNote}.`,
        res.synced_stores === 0
      );
    } catch (err) {
      showBanner(err.message, true);
    } finally {
      els.syncStoresBtn.disabled = false;
      els.syncStoresBtn.textContent = prevText;
    }
  });
}

if (els.addStoreForm) {
  els.addStoreForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    els.storesError.classList.add("is-hidden");
    try {
      const updated = await apiJson("/api/apps/stores", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          name: els.storeNameInput.value.trim(),
          url: els.storeUrlInput.value.trim(),
        }),
      });
      els.storeNameInput.value = "";
      els.storeUrlInput.value = "";
      renderAppStores(updated);
      showBanner("App store added. Click Sync CasaOS Store to fetch apps.");
    } catch (err) {
      els.storesError.textContent = err.message;
      els.storesError.classList.remove("is-hidden");
    }
  });
}
els.openCustomAppBtn.addEventListener("click", openCustomModal);
els.appsSearch.addEventListener("input", () => {
  state.appsQuery = els.appsSearch.value;
  renderApps();
});

els.installCloseBtn.addEventListener("click", () => els.installModal.close());
els.customCloseBtn.addEventListener("click", () => els.customModal.close());
els.editorCloseBtn.addEventListener("click", () => els.fileEditorModal.close());
els.appearanceCloseBtn.addEventListener("click", () => els.appearanceModal.close());
els.mountCloseBtn.addEventListener("click", () => els.mountModal.close());

els.setupSkipBtn.addEventListener("click", async () => {
  try {
    await apiJson("/api/auth/setup", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        username: state.username || "admin",
        new_password: "",
        port: Number(els.setupPort.value) || 8080,
      }),
    });
  } catch {}
  els.setupModal.close();
});

els.setupForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.setupError.classList.add("is-hidden");
  try {
    const res = await apiJson("/api/auth/setup", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        username: els.setupUsername.value.trim(),
        new_password: els.setupPassword.value,
        port: Number(els.setupPort.value),
      }),
    });
    state.username = res.username;
    els.widgetUser.textContent = `@${res.username}`;
    if (els.widgetProfileName) {
      els.widgetProfileName.textContent = `@${res.username}`;
    }
    els.setupModal.close();
    if (res.restart_required) {
      showBanner(`Saved! Run: sudo systemctl restart amoydash to switch to port ${res.port}.`);
    } else {
      showBanner("Initial setup saved.");
    }
  } catch (err) {
    els.setupError.textContent = err.message;
    els.setupError.classList.remove("is-hidden");
  }
});

els.openMountModalBtn.addEventListener("click", () => {
  els.mountError.classList.add("is-hidden");
  els.mountForm.reset();
  updateMountProviderFields();
  els.mountModal.showModal();
});

els.mountProvider.addEventListener("change", updateMountProviderFields);

els.mountForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.mountError.classList.add("is-hidden");
  try {
    const config = buildMountConfigFromForm();
    const res = await apiJson("/api/mounts", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        name: els.mountName.value.trim(),
        provider: els.mountProvider.value,
        remote_path: els.mountRemotePath.value.trim(),
        config,
        auto_mount: true,
      }),
    });
    els.mountModal.close();
    showBanner(`Mounted ${res.name} at ${res.mount_point}`);
    loadFileLocations();
    loadFiles(res.mount_point);
  } catch (err) {
    els.mountError.textContent = err.message;
    els.mountError.classList.remove("is-hidden");
  }
});

const avatarCropState = {
  img: null,
  zoom: 1,
  offsetX: 0,
  offsetY: 0,
  dragging: false,
  dragStartX: 0,
  dragStartY: 0,
  origOffsetX: 0,
  origOffsetY: 0,
  objectUrl: null,
};

function clearAvatarCropper() {
  if (avatarCropState.objectUrl) {
    URL.revokeObjectURL(avatarCropState.objectUrl);
    avatarCropState.objectUrl = null;
  }
  avatarCropState.img = null;
  avatarCropState.zoom = 1;
  avatarCropState.offsetX = 0;
  avatarCropState.offsetY = 0;
  avatarCropState.dragging = false;
  if (els.avatarCropZoom) els.avatarCropZoom.value = "1";
  if (els.avatarCropZoomVal) els.avatarCropZoomVal.textContent = "1.0x";
  if (els.avatarCropBox) els.avatarCropBox.classList.add("is-hidden");
  if (els.avatarUploadInput) els.avatarUploadInput.value = "";
}

function clampAvatarCropOffsets(size) {
  const img = avatarCropState.img;
  if (!img) return;
  const baseScale = Math.max(size / img.naturalWidth, size / img.naturalHeight);
  const drawW = img.naturalWidth * baseScale * avatarCropState.zoom;
  const drawH = img.naturalHeight * baseScale * avatarCropState.zoom;
  const maxX = Math.max(0, (drawW - size) / 2);
  const maxY = Math.max(0, (drawH - size) / 2);
  avatarCropState.offsetX = Math.max(-maxX, Math.min(maxX, avatarCropState.offsetX));
  avatarCropState.offsetY = Math.max(-maxY, Math.min(maxY, avatarCropState.offsetY));
}

function drawAvatarCropCanvas() {
  const canvas = els.avatarCropCanvas;
  const img = avatarCropState.img;
  if (!canvas || !img) return;
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const size = canvas.width;
  clampAvatarCropOffsets(size);
  const baseScale = Math.max(size / img.naturalWidth, size / img.naturalHeight);
  const drawW = img.naturalWidth * baseScale * avatarCropState.zoom;
  const drawH = img.naturalHeight * baseScale * avatarCropState.zoom;
  const dx = (size - drawW) / 2 + avatarCropState.offsetX;
  const dy = (size - drawH) / 2 + avatarCropState.offsetY;
  ctx.clearRect(0, 0, size, size);
  ctx.fillStyle = "#0b0d12";
  ctx.fillRect(0, 0, size, size);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(img, dx, dy, drawW, drawH);
}

function exportCroppedAvatarBlob() {
  return new Promise((resolve) => {
    const img = avatarCropState.img;
    const previewCanvas = els.avatarCropCanvas;
    if (!img || !previewCanvas) {
      resolve(null);
      return;
    }
    const outSize = 320;
    const ratio = outSize / previewCanvas.width;
    const out = document.createElement("canvas");
    out.width = outSize;
    out.height = outSize;
    const ctx = out.getContext("2d");
    if (!ctx) {
      resolve(null);
      return;
    }
    const baseScale = Math.max(outSize / img.naturalWidth, outSize / img.naturalHeight);
    const drawW = img.naturalWidth * baseScale * avatarCropState.zoom;
    const drawH = img.naturalHeight * baseScale * avatarCropState.zoom;
    const dx = (outSize - drawW) / 2 + avatarCropState.offsetX * ratio;
    const dy = (outSize - drawH) / 2 + avatarCropState.offsetY * ratio;
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(img, dx, dy, drawW, drawH);
    out.toBlob((blob) => resolve(blob), "image/png");
  });
}

if (els.avatarUploadInput) {
  els.avatarUploadInput.addEventListener("change", () => {
    const file = els.avatarUploadInput.files && els.avatarUploadInput.files[0];
    if (!file) {
      clearAvatarCropper();
      return;
    }
    if (avatarCropState.objectUrl) {
      URL.revokeObjectURL(avatarCropState.objectUrl);
      avatarCropState.objectUrl = null;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        avatarCropState.img = img;
        avatarCropState.zoom = 1;
        avatarCropState.offsetX = 0;
        avatarCropState.offsetY = 0;
        if (els.avatarCropZoom) els.avatarCropZoom.value = "1";
        if (els.avatarCropZoomVal) els.avatarCropZoomVal.textContent = "1.0x";
        if (els.avatarCropBox) els.avatarCropBox.classList.remove("is-hidden");
        drawAvatarCropCanvas();
      };
      img.onerror = () => {
        clearAvatarCropper();
      };
      img.src = String(reader.result || "");
    };
    reader.onerror = () => {
      clearAvatarCropper();
    };
    reader.readAsDataURL(file);
  });
}

if (els.avatarCropZoom) {
  els.avatarCropZoom.addEventListener("input", () => {
    avatarCropState.zoom = Math.max(1, Math.min(3, Number(els.avatarCropZoom.value) || 1));
    if (els.avatarCropZoomVal) els.avatarCropZoomVal.textContent = `${avatarCropState.zoom.toFixed(1)}x`;
    drawAvatarCropCanvas();
  });
}

if (els.avatarCropResetBtn) {
  els.avatarCropResetBtn.addEventListener("click", () => {
    avatarCropState.zoom = 1;
    avatarCropState.offsetX = 0;
    avatarCropState.offsetY = 0;
    if (els.avatarCropZoom) els.avatarCropZoom.value = "1";
    if (els.avatarCropZoomVal) els.avatarCropZoomVal.textContent = "1.0x";
    drawAvatarCropCanvas();
  });
}

if (els.avatarCropCancelBtn) {
  els.avatarCropCancelBtn.addEventListener("click", () => {
    clearAvatarCropper();
  });
}

if (els.avatarCropCanvas) {
  els.avatarCropCanvas.addEventListener("pointerdown", (e) => {
    if (!avatarCropState.img) return;
    avatarCropState.dragging = true;
    avatarCropState.dragStartX = e.clientX;
    avatarCropState.dragStartY = e.clientY;
    avatarCropState.origOffsetX = avatarCropState.offsetX;
    avatarCropState.origOffsetY = avatarCropState.offsetY;
    els.avatarCropCanvas.classList.add("is-dragging");
    els.avatarCropCanvas.setPointerCapture(e.pointerId);
  });

  els.avatarCropCanvas.addEventListener("pointermove", (e) => {
    if (!avatarCropState.dragging) return;
    avatarCropState.offsetX = avatarCropState.origOffsetX + (e.clientX - avatarCropState.dragStartX);
    avatarCropState.offsetY = avatarCropState.origOffsetY + (e.clientY - avatarCropState.dragStartY);
    drawAvatarCropCanvas();
  });

  const endCropDrag = () => {
    if (!avatarCropState.dragging) return;
    avatarCropState.dragging = false;
    els.avatarCropCanvas.classList.remove("is-dragging");
  };
  els.avatarCropCanvas.addEventListener("pointerup", endCropDrag);
  els.avatarCropCanvas.addEventListener("pointercancel", endCropDrag);
}

els.openAppearanceBtn.addEventListener("click", () => {
  collapseSidebar();
  els.appearanceError.classList.add("is-hidden");
  els.passwordError.classList.add("is-hidden");
  clearAvatarCropper();
  els.wallpaperUploadInput.value = "";
  els.pwCurrent.value = "";
  els.pwNew.value = "";
  els.appearanceModal.showModal();
});

els.passwordForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.passwordError.classList.add("is-hidden");
  try {
    await apiJson("/api/auth/password", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        current_password: els.pwCurrent.value,
        new_password: els.pwNew.value,
      }),
    });
    els.pwCurrent.value = "";
    els.pwNew.value = "";
    els.appearanceModal.close();
    showBanner("Admin password updated.");
  } catch (err) {
    els.passwordError.textContent = err.message;
    els.passwordError.classList.remove("is-hidden");
  }
});

els.prefBlur.addEventListener("input", () => {
  els.prefBlurVal.textContent = `${els.prefBlur.value}px`;
  document.documentElement.style.setProperty("--glass-blur", `${els.prefBlur.value}px`);
});

if (els.prefDim && els.prefDimVal) {
  els.prefDim.addEventListener("input", () => {
    const dimVal = Math.min(90, Math.max(0, Number(els.prefDim.value) || 0));
    els.prefDimVal.textContent = `${dimVal}%`;
    document.documentElement.style.setProperty("--wallpaper-dim", (dimVal / 100).toFixed(2));
  });
}

if (els.prefUiStyle) {
  els.prefUiStyle.addEventListener("change", () => {
    document.documentElement.dataset.style = els.prefUiStyle.value === "soft" ? "soft" : "glass";
  });
}

if (els.prefTheme) {
  els.prefTheme.addEventListener("change", () => {
    document.documentElement.dataset.theme = els.prefTheme.value === "light" ? "light" : "dark";
  });
}

if (els.prefLanguage) {
  els.prefLanguage.addEventListener("change", () => {
    applyLanguage(els.prefLanguage.value);
  });
}

els.appearanceForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.appearanceError.classList.add("is-hidden");
  try {
    const avatarFile = els.avatarUploadInput.files && els.avatarUploadInput.files[0];
    if (avatarCropState.img) {
      const croppedBlob = await exportCroppedAvatarBlob();
      if (croppedBlob) {
        const avatarForm = new FormData();
        avatarForm.append("file", croppedBlob, "avatar-cropped.png");
        await apiJson("/api/settings/avatar", { method: "POST", body: avatarForm });
      }
      clearAvatarCropper();
    } else if (avatarFile) {
      const avatarForm = new FormData();
      avatarForm.append("file", avatarFile, avatarFile.name);
      await apiJson("/api/settings/avatar", { method: "POST", body: avatarForm });
    }

    const file = els.wallpaperUploadInput.files && els.wallpaperUploadInput.files[0];
    let wallpaperMode = state.appearance.wallpaper_mode === "custom" ? "custom" : "preset";
    if (file) {
      const form = new FormData();
      form.append("file", file, file.name);
      await apiJson("/api/settings/wallpaper", { method: "POST", body: form });
      wallpaperMode = "custom";
    } else if (els.prefPreset.value !== state.appearance.wallpaper_preset) {
      wallpaperMode = "preset";
    }

    const updated = await apiJson("/api/settings/appearance", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        ui_style: els.prefUiStyle ? els.prefUiStyle.value : "glass",
        theme: els.prefTheme.value,
        language: els.prefLanguage ? els.prefLanguage.value : "en",
        wallpaper_mode: wallpaperMode,
        wallpaper_preset: els.prefPreset.value,
        blur: Number(els.prefBlur.value),
        wallpaper_dim: els.prefDim ? Number(els.prefDim.value) : 20,
      }),
    });
    applyAppearance(updated);
    els.appearanceModal.close();
    showBanner("Appearance updated.");
  } catch (err) {
    els.appearanceError.textContent = err.message;
    els.appearanceError.classList.remove("is-hidden");
  }
});

async function pollInstallJobs() {
  if (!state.signedIn) return;
  try {
    const jobs = await apiJson("/api/apps/jobs");
    renderInstallJobs(Array.isArray(jobs) ? jobs : []);
  } catch {}
}

function renderInstallJobs(jobs) {
  if (!jobs.length) {
    els.installJobsPanel.classList.add("is-hidden");
    if (state.jobsTimer) {
      window.clearInterval(state.jobsTimer);
      state.jobsTimer = null;
    }
    return;
  }

  els.installJobsPanel.classList.remove("is-hidden");
  els.installJobsList.innerHTML = "";

  let hasRunning = false;
  let shouldRefreshApps = false;

  jobs.forEach((job) => {
    const prevStatus = state.knownJobStates[job.id];
    if (prevStatus === "running" && job.status !== "running") {
      shouldRefreshApps = true;
      if (job.status === "success") {
        showBanner(`Installed ${job.name} at ${job.path}`);
      } else {
        showBanner(`Install failed (${job.name}): ${job.error || "see log"}`, "error");
      }
    }
    state.knownJobStates[job.id] = job.status;
    if (job.status === "running") hasRunning = true;

    const card = document.createElement("div");
    card.className = "glass-tile job-card";
    card.innerHTML = `
      <div class="tile-head">
        <strong class="mono"></strong>
        <span class="job-status mono"></span>
      </div>
      <pre class="job-log mono"></pre>
    `;
    card.querySelector("strong").textContent = `${job.name} (${job.path})`;
    const st = card.querySelector(".job-status");
    st.classList.add(job.status);
    st.textContent = job.status === "running" ? "Installing..." : job.status;

    const pre = card.querySelector(".job-log");
    pre.textContent = job.log || "Starting...";
    els.installJobsList.appendChild(card);
    pre.scrollTop = pre.scrollHeight;
  });

  if (shouldRefreshApps) {
    loadStacks();
    loadContainersAndLauncher();
  }

  if (hasRunning && !state.jobsTimer) {
    state.jobsTimer = window.setInterval(pollInstallJobs, 1200);
  } else if (!hasRunning && state.jobsTimer) {
    window.clearInterval(state.jobsTimer);
    state.jobsTimer = null;
  }
}

els.clearJobsBtn.addEventListener("click", async () => {
  try {
    const jobs = await apiJson("/api/apps/jobs", { method: "DELETE" });
    renderInstallJobs(Array.isArray(jobs) ? jobs : []);
  } catch {}
});

els.installForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.installError.classList.add("is-hidden");
  const submitBtn = els.installForm.querySelector('button[type="submit"]');
  const origText = submitBtn.textContent;
  submitBtn.disabled = true;
  submitBtn.textContent = "Starting...";
  try {
    const payload = {
      id: els.installAppId.value,
      stack_name: els.installStackName.value.trim(),
      variables: parseKeyValues(els.installVars.value),
    };
    if (state.installMode === "yaml") {
      payload.compose_yaml = els.installYaml.value;
    } else {
      const ports = parsePorts(els.installPorts.value);
      const volumes = parseVolumes(els.installVolumes.value);
      if (ports.length > 0 || volumes.length > 0) {
        payload.image = els.installImage.value.trim();
        payload.ports = ports;
        payload.volumes = volumes;
        payload.restart_policy = els.installRestart.value;
      }
    }
    const res = await apiJson("/api/apps/install?async=true", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    els.installModal.close();
    showBanner(`Deploying ${res.name} in background...`);
    pollInstallJobs();
  } catch (err) {
    els.installError.textContent = err.message;
    els.installError.classList.remove("is-hidden");
  } finally {
    submitBtn.disabled = false;
    submitBtn.textContent = origText;
  }
});

els.customForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.customError.classList.add("is-hidden");
  const submitBtn = els.customForm.querySelector('button[type="submit"]');
  const origText = submitBtn.textContent;
  submitBtn.disabled = true;
  submitBtn.textContent = "Starting...";
  try {
    const payload = { name: els.customName.value.trim() };
    if (state.customMode === "yaml") {
      payload.compose_yaml = els.customYaml.value;
    } else {
      payload.image = els.customImage.value.trim();
      payload.ports = parsePorts(els.customPorts.value);
      payload.volumes = parseVolumes(els.customVolumes.value);
      payload.env = parseKeyValues(els.customEnv.value);
    }
    const res = await apiJson("/api/apps/custom?async=true", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    els.customModal.close();
    showBanner(`Deploying ${res.name} in background...`);
    pollInstallJobs();
  } catch (err) {
    els.customError.textContent = err.message;
    els.customError.classList.remove("is-hidden");
  } finally {
    submitBtn.disabled = false;
    submitBtn.textContent = origText;
  }
});

els.fileEditorForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.editorError.classList.add("is-hidden");
  try {
    const path = els.editorFilePath.value;
    await apiJson(`/api/files/content?path=${encodeURIComponent(path)}`, {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ content: els.editorTextarea.value }),
    });
    els.fileEditorModal.close();
    showBanner("File saved.");
    loadFiles(state.currentPath);
  } catch (err) {
    els.editorError.textContent = err.message;
    els.editorError.classList.remove("is-hidden");
  }
});

els.filesPathForm.addEventListener("submit", (e) => {
  e.preventDefault();
  loadFiles(els.filesPathInput.value.trim());
});

els.filesBackBtn.addEventListener("click", () => {
  const prev = state.fileHistory.pop();
  if (prev) {
    loadFiles(prev, false);
  }
  updateFileNavButtons();
});

els.filesUpBtn.addEventListener("click", () => {
  if (state.currentPath && !els.filesUpBtn.disabled) {
    loadFiles(parentPath(state.currentPath));
  }
});

els.filesMkdirBtn.addEventListener("click", async () => {
  if (!state.currentPath) {
    showBanner("Open a directory path first.", "error");
    return;
  }
  const name = window.prompt("New folder name:");
  if (!name || !name.trim()) return;
  try {
    await apiJson(`/api/files/mkdir?path=${encodeURIComponent(joinPath(state.currentPath, name.trim()))}`, {
      method: "POST",
    });
    showBanner(`Created ${name.trim()}`);
    loadFiles(state.currentPath);
  } catch (err) {
    showBanner(err.message, "error");
  }
});

els.fileUploadInput.addEventListener("change", async () => {
  const files = els.fileUploadInput.files;
  if (!files || files.length === 0) return;
  if (!state.currentPath) {
    showBanner("Open a directory path before uploading.", "error");
    els.fileUploadInput.value = "";
    return;
  }
  const form = new FormData();
  for (const file of files) {
    form.append("file", file, file.name);
  }
  try {
    const res = await apiJson(`/api/files/upload?path=${encodeURIComponent(state.currentPath)}`, {
      method: "POST",
      body: form,
    });
    showBanner(`Uploaded: ${res.uploaded.join(", ")}`);
    loadFiles(state.currentPath);
  } catch (err) {
    showBanner(err.message, "error");
  } finally {
    els.fileUploadInput.value = "";
  }
});

const BACKUP_WEEKDAYS = {
  mon: "Mon",
  tue: "Tue",
  wed: "Wed",
  thu: "Thu",
  fri: "Fri",
  sat: "Sat",
  sun: "Sun",
};

const BACKUP_TARGET_KIND_META = {
  host_path: {
    badge: "Host Path",
    sourceLabel: "Host Path",
    placeholder: "/etc/nginx",
    help: "Absolute file or directory path on the host.",
  },
  docker_volume: {
    badge: "Docker Volume",
    sourceLabel: "Docker Volume Name",
    placeholder: "nextcloud_data",
    help: "Docker named volume identifier without slashes.",
  },
  docker_stack: {
    badge: "Docker Stack",
    sourceLabel: "Stack Directory Path",
    placeholder: "/opt/amoydash/stacks/my-app",
    help: "Absolute path to the Docker Compose stack directory.",
  },
  cli_hook: {
    badge: "CLI Hook",
    sourceLabel: "Working / Home Directory",
    placeholder: "/home/ubuntu",
    help: "Absolute directory where the pre-archive command runs.",
  },
  amoydash_core: {
    badge: "AmoyDash Core",
    sourceLabel: "AmoyDash Core Path",
    placeholder: "/var/lib/amoydash/amoydash.db",
    help: "Absolute path to AmoyDash SQLite database or config folder.",
  },
};

function showBackupAlert(el, message, type = "ok") {
  if (!el) return;
  el.textContent = message;
  el.classList.remove("is-hidden", "is-ok", "is-error");
  el.classList.add(type === "error" ? "is-error" : "is-ok");
}

function hideBackupAlert(el) {
  if (!el) return;
  el.textContent = "";
  el.classList.add("is-hidden");
  el.classList.remove("is-ok", "is-error");
}

function inferEndpointLimitMb(rawUrl) {
  const trimmed = String(rawUrl || "").trim();
  if (!trimmed) return 2000;
  try {
    const parsed = new URL(trimmed);
    return parsed.hostname.toLowerCase() === "api.telegram.org" ? 50 : 2000;
  } catch {
    return trimmed.toLowerCase().includes("api.telegram.org") ? 50 : 2000;
  }
}

function updateBackupUploadLimitUi(limitBytes) {
  const mb = limitBytes
    ? Math.round(Number(limitBytes) / (1024 * 1024))
    : inferEndpointLimitMb(els.backupApiBaseUrl.value);
  els.backupLimitPill.textContent = `${mb} MB max`;
  els.backupStatLimit.textContent = mb <= 50 ? "50 MB (Cloud)" : `${mb} MB (Local)`;
}

function formatBackupRunTime(hour, minute) {
  const hh = String(Math.min(23, Math.max(0, Number(hour) || 0))).padStart(2, "0");
  const mm = String(Math.min(59, Math.max(0, Number(minute) || 0))).padStart(2, "0");
  return `${hh}:${mm}`;
}

function parseBackupRunTime(raw) {
  const trimmed = String(raw || "").trim();
  const match = trimmed.match(/^(\d{1,2}):(\d{2})$/);
  if (!match) {
    throw new Error("Run time must be in HH:MM format.");
  }
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (!Number.isInteger(hour) || hour < 0 || hour > 23) {
    throw new Error("Run hour must be between 00 and 23.");
  }
  if (!Number.isInteger(minute) || minute < 0 || minute > 59) {
    throw new Error("Run minute must be between 00 and 59.");
  }
  return { hour, minute };
}

function updateBackupScheduleFields() {
  const isDaily = els.backupFrequency.value === "daily";
  els.backupRunTimeField.classList.toggle("is-hidden", !isDaily);
  els.backupIntervalField.classList.toggle("is-hidden", isDaily);
}

function applyBackupConfig(cfg) {
  if (!cfg) return;
  state.backupConfig = cfg;
  const tg = cfg.telegram || {};
  const policy = cfg.policy || {};

  els.backupApiBaseUrl.value = tg.api_base_url || "http://127.0.0.1:8081";
  els.backupChatId.value = tg.chat_id || "";
  els.backupBotToken.value = "";
  if (tg.bot_token_configured) {
    els.backupBotToken.placeholder = "Configured (leave blank to keep)";
    els.backupTokenStatus.textContent = tg.bot_token_preview
      ? `Saved token: ${tg.bot_token_preview}`
      : "Token configured";
  } else {
    els.backupBotToken.placeholder = "123456789:AA...";
    els.backupTokenStatus.textContent = "Not configured yet";
  }

  els.backupScheduleEnabled.checked = Boolean(policy.enabled);
  els.backupFrequency.value = policy.frequency === "interval_hours" ? "interval_hours" : "daily";
  els.backupRunTime.value = formatBackupRunTime(policy.run_hour ?? 2, policy.run_minute ?? 0);
  els.backupIntervalHours.value = String(policy.interval_hours ?? 24);
  els.backupWeeklyAnchorDay.value = policy.weekly_anchor_day || "sun";
  els.backupOperatorUser.value = policy.operator_user || "ubuntu";
  els.backupKeepDailyMin.value = String(policy.keep_daily_min ?? 3);
  els.backupKeepWeeklyCount.value = String(policy.keep_weekly_count ?? 4);
  els.backupKeepLocalCount.value = String(policy.keep_local_count ?? 1);
  if (els.backupPruneTelegramEnabled) {
    els.backupPruneTelegramEnabled.checked = policy.prune_telegram_enabled !== false;
    updateBackupPruneFields();
  }

  updateBackupScheduleFields();
  updateBackupUploadLimitUi(cfg.endpoint_upload_limit_bytes);

  const dayLabel = BACKUP_WEEKDAYS[policy.weekly_anchor_day] || "Sun";
  if (!policy.enabled) {
    els.backupStatSchedule.textContent = "Manual only";
  } else if (policy.frequency === "interval_hours") {
    els.backupStatSchedule.textContent = `Every ${policy.interval_hours}h (${dayLabel})`;
  } else {
    els.backupStatSchedule.textContent = `Daily ${formatBackupRunTime(policy.run_hour ?? 2, policy.run_minute ?? 0)} (${dayLabel})`;
  }
}

function parseBoundedInt(raw, label, min, max) {
  const n = Number(String(raw).trim());
  if (!Number.isInteger(n) || n < min || n > max) {
    throw new Error(`${label} must be an integer between ${min} and ${max}.`);
  }
  return n;
}

function readBackupTelegramPayload() {
  const apiBaseUrl = els.backupApiBaseUrl.value.trim();
  if (!apiBaseUrl) {
    throw new Error("Bot API Endpoint URL cannot be empty.");
  }
  const lowerUrl = apiBaseUrl.toLowerCase();
  if (!lowerUrl.startsWith("http://") && !lowerUrl.startsWith("https://")) {
    throw new Error("Bot API Endpoint URL must start with http:// or https://.");
  }
  const tokenRaw = els.backupBotToken.value.trim();
  const chatId = els.backupChatId.value.trim();
  return {
    bot_token: tokenRaw ? tokenRaw : null,
    chat_id: chatId,
    api_base_url: apiBaseUrl,
  };
}

function readBackupConfigPayload() {
  const telegram = readBackupTelegramPayload();
  const frequency = els.backupFrequency.value === "interval_hours" ? "interval_hours" : "daily";
  const { hour, minute } = parseBackupRunTime(els.backupRunTime.value);
  const intervalHours = parseBoundedInt(els.backupIntervalHours.value, "Interval hours", 1, 720);
  const keepDailyMin = parseBoundedInt(els.backupKeepDailyMin.value, "Keep Daily Min", 0, 365);
  const keepWeeklyCount = parseBoundedInt(els.backupKeepWeeklyCount.value, "Keep Weekly", 0, 104);
  const keepLocalCount = parseBoundedInt(els.backupKeepLocalCount.value, "Keep Local", 0, 100);
  const operatorUser = els.backupOperatorUser.value.trim();
  if (!operatorUser) {
    throw new Error("Operator user cannot be empty.");
  }
  if (operatorUser === "root") {
    throw new Error("Operator user cannot be root.");
  }

  const excludePatterns =
    state.backupConfig &&
    state.backupConfig.policy &&
    Array.isArray(state.backupConfig.policy.exclude_patterns)
      ? state.backupConfig.policy.exclude_patterns
      : [];

  return {
    telegram,
    policy: {
      enabled: Boolean(els.backupScheduleEnabled.checked),
      frequency,
      interval_hours: intervalHours,
      run_hour: hour,
      run_minute: minute,
      weekly_anchor_day: els.backupWeeklyAnchorDay.value || "sun",
      keep_daily_min: keepDailyMin,
      keep_weekly_count: keepWeeklyCount,
      keep_local_count: keepLocalCount,
      prune_telegram_enabled: els.backupPruneTelegramEnabled
        ? Boolean(els.backupPruneTelegramEnabled.checked)
        : true,
      operator_user: operatorUser,
      exclude_patterns: excludePatterns,
    },
  };
}

function makeBackupStateBox(message, isError = false, onRetry = null) {
  const box = document.createElement("div");
  box.className = isError ? "backup-alert is-error backup-state-box" : "backup-empty";
  const text = document.createElement("p");
  text.className = "backup-state-msg";
  text.textContent = message;
  box.appendChild(text);
  if (onRetry) {
    const retryBtn = document.createElement("button");
    retryBtn.type = "button";
    retryBtn.className = "glass-btn btn-sm";
    retryBtn.textContent = "Retry";
    retryBtn.addEventListener("click", onRetry);
    box.appendChild(retryBtn);
  }
  return box;
}

function renderBackupScopeList() {
  if (!els.backupScopeList) return;
  const targets = (Array.isArray(state.backupTargets) ? state.backupTargets : []).filter(
    (t) => t.enabled
  );
  els.backupScopeList.innerHTML = "";
  if (targets.length === 0) {
    els.backupScopeList.innerHTML =
      '<p class="backup-help">No enabled backup targets yet. Enable a target on the right or click + Custom Target.</p>';
    return;
  }
  targets.forEach((t) => {
    const row = document.createElement("div");
    row.className = "backup-scope-row";

    const info = document.createElement("div");
    info.className = "backup-scope-info";

    const title = document.createElement("strong");
    title.className = "mono";
    title.textContent = t.name;

    const pathEl = document.createElement("span");
    pathEl.className = "backup-scope-path mono";
    pathEl.textContent = t.source_ref;

    const tags = document.createElement("div");
    tags.className = "backup-scope-tags";
    const excludes = Array.isArray(t.exclude_patterns) ? t.exclude_patterns : [];
    if (excludes.length === 0) {
      const pill = document.createElement("span");
      pill.className = "backup-pill is-success mono";
      pill.textContent = "All included";
      tags.appendChild(pill);
    } else {
      const pill = document.createElement("span");
      pill.className = "backup-pill is-warning mono";
      const preview = excludes.slice(0, 4).join(", ");
      const extra = excludes.length > 4 ? ` +${excludes.length - 4}` : "";
      pill.textContent = `Excluded: ${preview}${extra}`;
      tags.appendChild(pill);
    }

    info.append(title, pathEl, tags);

    const editBtn = document.createElement("button");
    editBtn.type = "button";
    editBtn.className = "glass-btn btn-sm";
    editBtn.textContent = "Select";
    editBtn.addEventListener("click", () => openBackupTargetModal(t));

    row.append(info, editBtn);
    els.backupScopeList.appendChild(row);
  });
}

function renderBackupTargets() {
  renderBackupScopeList();
  const targets = Array.isArray(state.backupTargets) ? state.backupTargets : [];
  const enabledCount = targets.filter((t) => t.enabled).length;
  els.backupStatTargets.textContent = `${enabledCount} / ${targets.length}`;
  els.backupTargetsMeta.textContent = targets.length
    ? `${enabledCount} enabled of ${targets.length} configured target${targets.length === 1 ? "" : "s"}.`
    : "No targets configured yet.";

  els.backupTargetsList.textContent = "";
  if (targets.length === 0) {
    els.backupTargetsList.appendChild(
      makeBackupStateBox(
        "No backup targets configured yet. Click Auto-Detect to scan AmoyDash, Docker stacks, volumes, and Hermes, or add a Custom Target."
      )
    );
    return;
  }

  targets.forEach((target) => {
    const row = document.createElement("article");
    row.className = `backup-target-row${target.enabled ? "" : " is-disabled"}`;

    const top = document.createElement("div");
    top.className = "backup-target-top";

    const main = document.createElement("div");
    main.className = "backup-target-main";

    const toggleLabel = document.createElement("label");
    toggleLabel.className = "backup-target-toggle";
    toggleLabel.title = target.enabled ? "Disable target" : "Enable target";

    const checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    checkbox.checked = Boolean(target.enabled);
    checkbox.setAttribute("aria-label", `Enable backup target ${target.name}`);
    checkbox.addEventListener("change", async () => {
      const nextEnabled = checkbox.checked;
      checkbox.disabled = true;
      try {
        const updated = await apiJson(`/api/backup/targets/${encodeURIComponent(target.id)}`, {
          method: "PUT",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({
            name: target.name,
            kind: target.kind,
            source_ref: target.source_ref,
            pre_command: target.pre_command || null,
            output_pattern: target.output_pattern || null,
            enabled: nextEnabled,
            auto_detected: Boolean(target.auto_detected),
          }),
        });
        if (!state.signedIn) return;
        state.backupTargets = state.backupTargets.map((item) =>
          item.id === target.id ? updated : item
        );
        renderBackupTargets();
        showBackupAlert(
          els.backupFeedback,
          `${updated.name} ${updated.enabled ? "enabled" : "disabled"}.`
        );
      } catch (err) {
        if (!state.signedIn) return;
        checkbox.checked = !nextEnabled;
        showBackupAlert(els.backupFeedback, err.message, "error");
      } finally {
        checkbox.disabled = false;
      }
    });
    toggleLabel.appendChild(checkbox);

    const nameEl = document.createElement("span");
    nameEl.className = "backup-target-name";
    nameEl.textContent = target.name;

    const kindMeta = BACKUP_TARGET_KIND_META[target.kind] || { badge: target.kind };
    const kindPill = document.createElement("span");
    kindPill.className = "backup-pill is-kind";
    kindPill.textContent = kindMeta.badge;

    main.append(toggleLabel, nameEl, kindPill);

    if (target.auto_detected) {
      const autoPill = document.createElement("span");
      autoPill.className = "backup-pill is-daily";
      autoPill.textContent = "Auto";
      main.appendChild(autoPill);
    }

    const actions = document.createElement("div");
    actions.className = "btn-row";

    const editBtn = document.createElement("button");
    editBtn.type = "button";
    editBtn.className = "glass-btn btn-sm";
    editBtn.textContent = "Edit";
    editBtn.addEventListener("click", () => openBackupTargetModal(target));

    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "glass-btn btn-sm btn-danger";
    delBtn.textContent = "Delete";
    delBtn.addEventListener("click", async () => {
      delBtn.disabled = true;
      delBtn.textContent = "Deleting...";
      try {
        await apiJson(`/api/backup/targets/${encodeURIComponent(target.id)}`, {
          method: "DELETE",
        });
        if (!state.signedIn) return;
        state.backupTargets = state.backupTargets.filter((item) => item.id !== target.id);
        renderBackupTargets();
        showBackupAlert(els.backupFeedback, `Deleted backup target ${target.name}.`);
      } catch (err) {
        if (!state.signedIn) return;
        showBackupAlert(els.backupFeedback, err.message, "error");
        delBtn.disabled = false;
        delBtn.textContent = "Delete";
      }
    });

    actions.append(editBtn, delBtn);
    top.append(main, actions);
    row.appendChild(top);

    const meta = document.createElement("div");
    meta.className = "backup-target-meta";

    const srcLine = document.createElement("div");
    srcLine.className = "backup-code-line";
    const srcKey = document.createElement("span");
    srcKey.textContent = "Source:";
    const srcVal = document.createElement("code");
    srcVal.className = "mono backup-code-val";
    srcVal.textContent = target.source_ref;
    srcLine.append(srcKey, srcVal);
    meta.appendChild(srcLine);

    if (target.pre_command) {
      const cmdLine = document.createElement("div");
      cmdLine.className = "backup-code-line";
      const cmdKey = document.createElement("span");
      cmdKey.textContent = "Pre-command:";
      const cmdVal = document.createElement("code");
      cmdVal.className = "mono backup-code-val";
      cmdVal.textContent = target.pre_command;
      cmdLine.append(cmdKey, cmdVal);
      meta.appendChild(cmdLine);
    }

    if (target.output_pattern) {
      const patLine = document.createElement("div");
      patLine.className = "backup-code-line";
      const patKey = document.createElement("span");
      patKey.textContent = "Pattern:";
      const patVal = document.createElement("code");
      patVal.className = "mono backup-code-val";
      patVal.textContent = target.output_pattern;
      patLine.append(patKey, patVal);
      meta.appendChild(patLine);
    }

    row.appendChild(meta);
    els.backupTargetsList.appendChild(row);
  });
}

function updateBackupTargetKindUi() {
  const kind = els.backupTargetKind.value;
  const info = BACKUP_TARGET_KIND_META[kind] || BACKUP_TARGET_KIND_META.host_path;
  els.backupTargetSourceLabel.textContent = info.sourceLabel;
  els.backupTargetSourceRef.placeholder = info.placeholder;
  els.backupTargetSourceHelp.textContent = info.help;
  const isCli = kind === "cli_hook";
  els.backupTargetCliFields.classList.toggle("is-hidden", !isCli);
  els.backupTargetPreCommand.required = isCli;
}

function updateBackupTargetExcludeCount() {
  if (!els.backupTargetExcludeCount) return;
  const count = state.backupTargetExcludes ? state.backupTargetExcludes.size : 0;
  els.backupTargetExcludeCount.textContent = count > 0 ? `${count} excluded` : "All included";
}

function isEntryExcluded(entry, excludeSet) {
  if (!excludeSet) return false;
  return (
    excludeSet.has(entry.name) ||
    excludeSet.has(`${entry.name}/`) ||
    excludeSet.has(`/${entry.name}`) ||
    excludeSet.has(`/${entry.name}/`)
  );
}

function renderBackupTargetEntries(entries) {
  if (!els.backupTargetEntriesList) return;
  updateBackupTargetExcludeCount();
  if (!Array.isArray(entries) || entries.length === 0) {
    els.backupTargetEntriesList.innerHTML = '<p class="brand-meta">Directory is empty or path is a single file.</p>';
    return;
  }
  els.backupTargetEntriesList.innerHTML = "";
  entries.forEach((entry) => {
    const key = entry.is_dir ? `${entry.name}/` : entry.name;
    const excluded = isEntryExcluded(entry, state.backupTargetExcludes);
    const label = document.createElement("label");
    label.className = `backup-browse-item${excluded ? " is-excluded" : ""}`;

    const left = document.createElement("span");
    left.className = "backup-browse-item-left";
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = !excluded;
    const nameSpan = document.createElement("span");
    nameSpan.className = "backup-browse-item-name mono";
    nameSpan.textContent = entry.is_dir ? `${entry.name}/` : entry.name;
    left.append(cb, nameSpan);

    const meta = document.createElement("span");
    meta.className = "brand-meta mono";
    meta.textContent = entry.is_dir ? "folder" : formatBytes(entry.size);

    cb.addEventListener("change", () => {
      if (!state.backupTargetExcludes) state.backupTargetExcludes = new Set();
      state.backupTargetExcludes.delete(entry.name);
      state.backupTargetExcludes.delete(`${entry.name}/`);
      state.backupTargetExcludes.delete(`/${entry.name}`);
      state.backupTargetExcludes.delete(`/${entry.name}/`);
      if (!cb.checked) {
        state.backupTargetExcludes.add(key);
        label.classList.add("is-excluded");
      } else {
        label.classList.remove("is-excluded");
      }
      updateBackupTargetExcludeCount();
    });

    label.append(left, meta);
    els.backupTargetEntriesList.appendChild(label);
  });
}

async function loadBackupTargetEntries(pathStr) {
  if (!els.backupTargetEntriesList) return;
  const trimmed = (pathStr || "").trim();
  if (!trimmed) {
    els.backupTargetEntriesList.innerHTML = '<p class="brand-meta">Enter a host folder path and click Load Contents.</p>';
    return;
  }
  els.backupTargetEntriesList.innerHTML = '<p class="brand-meta">Loading folder contents...</p>';
  try {
    const entries = await apiJson(`/api/backup/browse?path=${encodeURIComponent(trimmed)}`);
    renderBackupTargetEntries(entries);
  } catch (err) {
    els.backupTargetEntriesList.innerHTML = "";
    const p = document.createElement("p");
    p.className = "brand-meta";
    p.textContent = err.message;
    els.backupTargetEntriesList.appendChild(p);
  }
}

function openBackupTargetModal(target = null) {
  hideBackupAlert(els.backupTargetError);
  const amoydashOpt = els.backupTargetKind.querySelector('option[value="amoydash_core"]');
  const isEditing = Boolean(target);
  els.backupTargetModalHeading.textContent = isEditing ? "Edit Backup Target" : "Add Backup Target";
  state.backupTargetExcludes = new Set(
    target && Array.isArray(target.exclude_patterns) ? target.exclude_patterns : []
  );

  if (target) {
    els.backupTargetId.value = String(target.id);
    els.backupTargetName.value = target.name || "";
    const isCore = target.kind === "amoydash_core";
    if (amoydashOpt) {
      amoydashOpt.hidden = !isCore;
      amoydashOpt.disabled = !isCore;
    }
    els.backupTargetKind.value = target.kind || "host_path";
    els.backupTargetSourceRef.value = target.source_ref || "";
    els.backupTargetPreCommand.value = target.pre_command || "";
    els.backupTargetOutputPattern.value = target.output_pattern || "";
    els.backupTargetEnabled.checked = Boolean(target.enabled);
  } else {
    els.backupTargetId.value = "";
    els.backupTargetName.value = "";
    if (amoydashOpt) {
      amoydashOpt.hidden = true;
      amoydashOpt.disabled = true;
    }
    els.backupTargetKind.value = "host_path";
    els.backupTargetSourceRef.value = "";
    els.backupTargetPreCommand.value = "";
    els.backupTargetOutputPattern.value = "";
    els.backupTargetEnabled.checked = true;
  }

  updateBackupTargetKindUi();
  const canBrowse = ["host_path", "docker_stack", "amoydash_core"].includes(els.backupTargetKind.value);
  if (els.backupTargetBrowseBox) {
    els.backupTargetBrowseBox.classList.toggle("is-hidden", !canBrowse);
  }
  updateBackupTargetExcludeCount();
  if (canBrowse && els.backupTargetSourceRef.value.trim()) {
    loadBackupTargetEntries(els.backupTargetSourceRef.value.trim());
  } else if (els.backupTargetEntriesList) {
    els.backupTargetEntriesList.innerHTML = '<p class="brand-meta">Enter a host folder path and click Load Contents.</p>';
  }
  els.backupTargetModal.showModal();
  els.backupTargetName.focus();
}

function runStatusMeta(status) {
  if (status === "running") return { label: "Running", cls: "is-running" };
  if (status === "success") return { label: "Success", cls: "is-success" };
  if (status === "warning") return { label: "Partial Warning", cls: "is-warning" };
  if (status === "failed") return { label: "Failed", cls: "is-failed" };
  return { label: status || "Unknown", cls: "is-pruned" };
}

function runRetentionMeta(run) {
  if (run.pruned_at !== null && run.pruned_at !== undefined) {
    return { label: "Pruned", cls: "is-pruned" };
  }
  if (run.is_weekly_anchor) {
    return { label: "Weekly Anchor", cls: "is-anchor" };
  }
  if (run.telegram_message_id !== null && run.telegram_message_id !== undefined) {
    return { label: "Daily Retained", cls: "is-daily" };
  }
  return null;
}

function parseRunOutcomes(targetsJson) {
  if (!targetsJson) return [];
  try {
    const parsed = JSON.parse(targetsJson);
    return Array.isArray(parsed) ? parsed : [];
  } catch {
    return [];
  }
}

function updateBackupRunButtonState() {
  const hasRunning = state.backupRuns.some((r) => r.status === "running");
  if (state.backupStartingRun) {
    els.backupRunNowBtn.disabled = true;
    els.backupRunNowBtn.textContent = "Starting...";
  } else if (hasRunning) {
    els.backupRunNowBtn.disabled = true;
    els.backupRunNowBtn.textContent = "Running...";
  } else {
    els.backupRunNowBtn.disabled = false;
    els.backupRunNowBtn.textContent = "Backup Now";
  }
  els.backupLiveIndicator.classList.toggle("is-hidden", !hasRunning);
}

function renderBackupRuns() {
  const runs = Array.isArray(state.backupRuns) ? state.backupRuns : [];
  const openScrollState = new Map();
  els.backupRunsList.querySelectorAll(".backup-log-output").forEach((pre) => {
    const idAttr = pre.dataset.runId;
    if (idAttr) {
      const atBottom = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 12;
      openScrollState.set(Number(idAttr), { scrollTop: pre.scrollTop, atBottom });
    }
  });

  if (runs.length > 0) {
    const latest = runs[0];
    const st = runStatusMeta(latest.status);
    els.backupStatLatest.textContent = `${st.label} (${formatTime(latest.started_at)})`;
    els.backupRunsMeta.textContent = `Showing ${runs.length} recent backup run${runs.length === 1 ? "" : "s"}.`;
  } else {
    els.backupStatLatest.textContent = "No runs yet";
    els.backupRunsMeta.textContent = "No backup runs recorded yet.";
  }

  els.backupRunsList.textContent = "";
  if (runs.length === 0) {
    els.backupRunsList.appendChild(
      makeBackupStateBox(
        "No backup runs recorded yet. Configure Telegram credentials and click Backup Now to start your first snapshot."
      )
    );
    updateBackupRunButtonState();
    return;
  }

  runs.forEach((run) => {
    const card = document.createElement("article");
    card.className = "backup-run-card";

    const head = document.createElement("div");
    head.className = "backup-run-head";

    const badges = document.createElement("div");
    badges.className = "backup-run-badges";

    const idEl = document.createElement("strong");
    idEl.className = "backup-run-id mono";
    idEl.textContent = `#${run.id}`;

    const trigEl = document.createElement("span");
    trigEl.className = "backup-pill is-kind";
    trigEl.textContent = run.trigger === "scheduled" ? "Scheduled" : "Manual";

    const stMeta = runStatusMeta(run.status);
    const statusPill = document.createElement("span");
    statusPill.className = `backup-pill ${stMeta.cls}`;
    statusPill.textContent = stMeta.label;

    badges.append(idEl, trigEl, statusPill);

    const retMeta = runRetentionMeta(run);
    if (retMeta) {
      const retPill = document.createElement("span");
      retPill.className = `backup-pill ${retMeta.cls}`;
      retPill.textContent = retMeta.label;
      badges.appendChild(retPill);
    }

    const actions = document.createElement("div");
    actions.className = "btn-row";

    const isExpanded = state.backupExpandedLogs.has(run.id) || run.status === "running";
    if (run.status === "running") {
      state.backupExpandedLogs.add(run.id);
    }

    const logBtn = document.createElement("button");
    logBtn.type = "button";
    logBtn.className = "glass-btn btn-sm";
    logBtn.setAttribute("aria-expanded", String(isExpanded));
    logBtn.setAttribute("aria-controls", `backup-run-log-${run.id}`);
    logBtn.textContent = isExpanded ? "Hide Log" : "View Log";

    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "glass-btn btn-sm btn-danger";
    delBtn.textContent = "Delete";
    delBtn.disabled = run.status === "running";
    if (run.status === "running") {
      delBtn.title = "Cannot delete an active running backup";
    }
    delBtn.addEventListener("click", async () => {
      delBtn.disabled = true;
      delBtn.textContent = "Deleting...";
      try {
        await apiJson(`/api/backup/runs/${encodeURIComponent(run.id)}`, {
          method: "DELETE",
        });
        if (!state.signedIn) return;
        state.backupExpandedLogs.delete(run.id);
        state.backupRunsEpoch += 1;
        state.backupRuns = state.backupRuns.filter((item) => item.id !== run.id);
        renderBackupRuns();
        showBackupAlert(els.backupFeedback, `Deleted backup run #${run.id}.`);
      } catch (err) {
        if (!state.signedIn) return;
        showBackupAlert(els.backupFeedback, err.message, "error");
        delBtn.disabled = false;
        delBtn.textContent = "Delete";
      }
    });

    const restoreBtn = document.createElement("button");
    restoreBtn.type = "button";
    restoreBtn.className = "glass-btn btn-sm";
    restoreBtn.textContent = "Restore";
    restoreBtn.disabled = run.status === "running" || !run.archive_name;
    restoreBtn.addEventListener("click", async () => {
      restoreBtn.disabled = true;
      restoreBtn.textContent = "Restoring...";
      try {
        const res = await apiJson(`/api/backup/runs/${encodeURIComponent(run.id)}/restore`, {
          method: "POST",
        });
        showBackupAlert(
          els.backupFeedback,
          `Restored run #${run.id} to ${res.restored_path} (${(res.items || []).length} items). Opening in File Manager...`,
          "ok"
        );
        showBanner(`Restored to ${res.restored_path}`);
        switchView("files");
        loadFiles(res.restored_path);
      } catch (err) {
        showBackupAlert(els.backupFeedback, err.message, "error");
      } finally {
        restoreBtn.disabled = false;
        restoreBtn.textContent = "Restore";
      }
    });

    actions.append(logBtn, restoreBtn, delBtn);
    head.append(badges, actions);
    card.appendChild(head);

    const metaRow = document.createElement("div");
    metaRow.className = "backup-run-meta mono";

    const metaItems = [`Started: ${formatTime(run.started_at)}`];
    if (run.finished_at) {
      metaItems.push(`Finished: ${formatTime(run.finished_at)}`);
    }
    metaItems.push(
      `Size: ${
        run.archive_size_bytes !== null && run.archive_size_bytes !== undefined
          ? formatBytes(run.archive_size_bytes)
          : "-"
      }`
    );
    if (run.archive_name) {
      metaItems.push(`Archive: ${run.archive_name}`);
    }
    if (run.telegram_message_id !== null && run.telegram_message_id !== undefined) {
      metaItems.push(`Telegram msg: #${run.telegram_message_id}`);
    }
    if (run.pruned_at !== null && run.pruned_at !== undefined) {
      metaItems.push(`Pruned: ${formatTime(run.pruned_at)}`);
    }
    metaItems.forEach((text) => {
      const span = document.createElement("span");
      span.textContent = text;
      metaRow.appendChild(span);
    });
    card.appendChild(metaRow);

    const outcomes = parseRunOutcomes(run.targets_json);
    if (outcomes.length > 0) {
      const outcomesRow = document.createElement("div");
      outcomesRow.className = "backup-target-outcomes";
      outcomes.forEach((item) => {
        const chip = document.createElement("span");
        const isFailed = item.status !== "ok";
        chip.className = `backup-outcome-chip mono${isFailed ? " is-failed" : ""}`;
        chip.textContent = isFailed
          ? `${item.name}: failed`
          : `${item.name}: ${formatBytes(item.size_bytes)}`;
        if (item.error) {
          chip.title = item.error;
        }
        outcomesRow.appendChild(chip);
      });
      card.appendChild(outcomesRow);
    }

    if (run.warning_text) {
      const warnBox = document.createElement("div");
      warnBox.className = "backup-notice is-warning";
      warnBox.textContent = run.warning_text;
      card.appendChild(warnBox);
    }

    if (run.error_text) {
      const errBox = document.createElement("div");
      errBox.className = "backup-notice is-error";
      errBox.textContent = run.error_text;
      card.appendChild(errBox);
    }

    const logPre = document.createElement("pre");
    logPre.id = `backup-run-log-${run.id}`;
    logPre.dataset.runId = String(run.id);
    logPre.className = `backup-log-output mono${isExpanded ? "" : " is-hidden"}`;
    logPre.textContent = run.log_text || "Waiting for backup log output...";

    logBtn.addEventListener("click", () => {
      const nowOpen = !state.backupExpandedLogs.has(run.id);
      if (nowOpen) {
        state.backupExpandedLogs.add(run.id);
      } else {
        state.backupExpandedLogs.delete(run.id);
      }
      logPre.classList.toggle("is-hidden", !nowOpen);
      logBtn.setAttribute("aria-expanded", String(nowOpen));
      logBtn.textContent = nowOpen ? "Hide Log" : "View Log";
    });

    card.appendChild(logPre);
    els.backupRunsList.appendChild(card);

    if (isExpanded) {
      const prevScroll = openScrollState.get(run.id);
      if (prevScroll && !prevScroll.atBottom) {
        logPre.scrollTop = prevScroll.scrollTop;
      } else {
        logPre.scrollTop = logPre.scrollHeight;
      }
    }
  });

  updateBackupRunButtonState();
}

function upsertBackupRun(run) {
  if (!run || run.id === undefined || run.id === null) return;
  state.backupRunsEpoch += 1;
  const idx = state.backupRuns.findIndex((item) => item.id === run.id);
  if (idx >= 0) {
    state.backupRuns = state.backupRuns.map((item) => (item.id === run.id ? run : item));
  } else {
    state.backupRuns = [run, ...state.backupRuns];
  }
  state.backupRuns.sort(
    (a, b) => (Number(b.started_at) || 0) - (Number(a.started_at) || 0) || (Number(b.id) || 0) - (Number(a.id) || 0)
  );
}

function resetBackupState() {
  stopBackupRunsPolling();
  state.backupConfig = null;
  state.backupTargets = [];
  state.backupRuns = [];
  state.backupRunsEpoch += 1;
  state.backupRunsFetching = false;
  state.backupRunsPendingReload = false;
  state.backupStartingRun = false;
  state.backupExpandedLogs.clear();
  state.backupTrackedRunningIds.clear();
  if (els.backupTargetModal && els.backupTargetModal.open) {
    els.backupTargetModal.close();
  }
  els.backupBotToken.value = "";
  els.backupBotToken.placeholder = "123456789:AA...";
  els.backupTokenStatus.textContent = "Not configured yet";
  els.backupChatId.value = "";
  els.backupApiBaseUrl.value = "http://127.0.0.1:8081";
  els.backupStatSchedule.textContent = "Loading...";
  els.backupStatLimit.textContent = "Loading...";
  hideBackupAlert(els.backupFeedback);
  hideBackupAlert(els.backupConfigFeedback);
  hideBackupAlert(els.backupTargetError);
  renderBackupTargets();
  renderBackupRuns();
  updateBackupRunButtonState();
}

function stopBackupRunsPolling() {
  if (state.backupPollTimer) {
    window.clearInterval(state.backupPollTimer);
    state.backupPollTimer = null;
  }
}

function syncBackupRunsPolling(runs) {
  if (!state.signedIn) {
    stopBackupRunsPolling();
    return;
  }
  const runningIds = new Set(runs.filter((r) => r.status === "running").map((r) => r.id));
  state.backupTrackedRunningIds.forEach((prevId) => {
    if (!runningIds.has(prevId)) {
      const done = runs.find((r) => r.id === prevId);
      if (done) {
        const meta = runStatusMeta(done.status);
        const type = done.status === "failed" ? "error" : "ok";
        showBanner(`Backup #${done.id} finished: ${meta.label}`, type);
        if (state.view === "backup") {
          showBackupAlert(
            els.backupFeedback,
            `Backup run #${done.id} completed with status: ${meta.label}.`,
            type
          );
        }
      }
    }
  });
  state.backupTrackedRunningIds = runningIds;

  if (runningIds.size > 0) {
    if (!state.backupPollTimer) {
      state.backupPollTimer = window.setInterval(() => loadBackupRuns(true), 1500);
    }
  } else {
    stopBackupRunsPolling();
  }
}

async function loadBackupConfig() {
  if (!state.signedIn) return;
  try {
    const cfg = await apiJson("/api/backup/config");
    if (!state.signedIn) return;
    hideBackupAlert(els.backupConfigFeedback);
    applyBackupConfig(cfg);
  } catch (err) {
    if (!state.signedIn) return;
    els.backupStatSchedule.textContent = "Error";
    els.backupStatLimit.textContent = "Error";
    showBackupAlert(els.backupConfigFeedback, err.message, "error");
  }
}

async function loadBackupTargets(showLoading = false) {
  if (!state.signedIn) return;
  if (showLoading && state.backupTargets.length === 0) {
    els.backupTargetsList.textContent = "";
    els.backupTargetsList.appendChild(makeBackupStateBox("Loading backup targets..."));
  }
  try {
    const targets = await apiJson("/api/backup/targets");
    if (!state.signedIn) return;
    state.backupTargets = Array.isArray(targets) ? targets : [];
    renderBackupTargets();
  } catch (err) {
    if (!state.signedIn) return;
    els.backupTargetsList.textContent = "";
    els.backupTargetsList.appendChild(
      makeBackupStateBox(err.message, true, () => loadBackupTargets(true))
    );
  }
}

async function loadBackupRuns(isPoll = false) {
  if (!state.signedIn) return;
  if (state.backupRunsFetching) {
    state.backupRunsPendingReload = true;
    return;
  }
  state.backupRunsFetching = true;
  const fetchEpoch = state.backupRunsEpoch;
  if (!isPoll && state.backupRuns.length === 0) {
    els.backupRunsList.textContent = "";
    els.backupRunsList.appendChild(makeBackupStateBox("Loading backup runs..."));
  }
  try {
    const runs = await apiJson("/api/backup/runs?limit=50");
    if (!state.signedIn) return;
    if (fetchEpoch === state.backupRunsEpoch) {
      state.backupRuns = Array.isArray(runs) ? runs : [];
      renderBackupRuns();
      syncBackupRunsPolling(state.backupRuns);
    } else {
      state.backupRunsPendingReload = true;
    }
  } catch (err) {
    if (!state.signedIn) return;
    if (!isPoll) {
      if (state.backupRuns.length === 0) {
        els.backupRunsList.textContent = "";
        els.backupRunsList.appendChild(
          makeBackupStateBox(err.message, true, () => loadBackupRuns(false))
        );
      } else {
        showBackupAlert(els.backupFeedback, err.message, "error");
      }
    }
  } finally {
    state.backupRunsFetching = false;
    updateBackupRunButtonState();
    if (state.backupRunsPendingReload && state.signedIn) {
      state.backupRunsPendingReload = false;
      loadBackupRuns(true);
    } else {
      state.backupRunsPendingReload = false;
    }
  }
}

async function loadBackupData() {
  if (!state.signedIn) return;
  await Promise.allSettled([
    loadBackupConfig(),
    loadBackupTargets(true),
    loadBackupRuns(false),
    loadAlertsConfig(),
  ]);
}

function renderAlertsView(data) {
  if (!data || !els.alertsConfigForm) return;
  const cfg = data.config || {};
  els.alertsEnabled.checked = Boolean(cfg.enabled);
  els.alertsCpuEnabled.checked = cfg.cpu_enabled !== false;
  els.alertsCpuThreshold.value = String(cfg.cpu_threshold ?? 85);
  els.alertsRamEnabled.checked = cfg.ram_enabled !== false;
  els.alertsRamThreshold.value = String(cfg.ram_threshold ?? 85);
  els.alertsDiskEnabled.checked = cfg.disk_enabled !== false;
  els.alertsDiskThreshold.value = String(cfg.disk_threshold ?? 85);
  els.alertsCrashEnabled.checked = cfg.container_crash_enabled !== false;
  if (els.alertsNodeOfflineEnabled) {
    els.alertsNodeOfflineEnabled.checked = cfg.node_offline_enabled !== false;
  }
  els.alertsCooldown.value = String(cfg.cooldown_minutes ?? 30);
  els.alertsChatOverride.value = cfg.chat_id_override || "";

  els.alertsStatusPill.className = "backup-pill mono";
  if (!data.telegram_ready) {
    els.alertsStatusPill.classList.add("is-warning");
    els.alertsStatusPill.textContent = "Setup Telegram First";
  } else if (cfg.enabled) {
    els.alertsStatusPill.classList.add("is-success");
    els.alertsStatusPill.textContent = "Active";
  } else {
    els.alertsStatusPill.classList.add("is-pruned");
    els.alertsStatusPill.textContent = "Disabled";
  }

  if (els.alertsMeta) {
    els.alertsMeta.textContent = data.telegram_ready
      ? `Target Chat ID: ${data.effective_chat_id}. Evaluates CPU, RAM, Disk, and container crashes every 60s.`
      : "Configure Bot Token & Chat ID in Telegram Destination above to enable Telegram alerts.";
  }

  const history = Array.isArray(data.history) ? data.history : [];
  if (history.length === 0) {
    els.alertsHistoryList.innerHTML = '<p class="state-cell">No alerts triggered yet.</p>';
    return;
  }
  els.alertsHistoryList.innerHTML = "";
  history.forEach((ev) => {
    const row = document.createElement("div");
    row.className = "alert-history-row";
    const main = document.createElement("div");
    main.className = "alert-history-main";
    const title = document.createElement("strong");
    title.textContent = ev.title || "Alert";
    const msg = document.createElement("span");
    msg.className = "brand-meta";
    msg.textContent = ev.message || "";
    const meta = document.createElement("span");
    meta.className = "brand-meta mono";
    const when = ev.timestamp ? new Date(ev.timestamp * 1000).toLocaleString() : "";
    meta.textContent = ev.error ? `${when} - Delivery failed: ${ev.error}` : when;
    main.append(title, msg, meta);

    const pill = document.createElement("span");
    pill.className = "backup-pill mono";
    if (ev.severity === "critical") {
      pill.classList.add("is-failed");
    } else if (ev.severity === "warning") {
      pill.classList.add("is-warning");
    } else if (ev.severity === "recovered") {
      pill.classList.add("is-success");
    } else {
      pill.classList.add("is-daily");
    }
    pill.textContent = ev.delivered ? ev.severity : "failed";

    row.append(main, pill);
    els.alertsHistoryList.appendChild(row);
  });
}

async function loadAlertsConfig() {
  if (!els.alertsConfigForm) return;
  try {
    const data = await apiJson("/api/alerts/config");
    renderAlertsView(data);
  } catch {}
}

if (els.alertsConfigForm) {
  els.alertsConfigForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    hideBackupAlert(els.alertsFeedback);
    els.alertsSaveBtn.disabled = true;
    const orig = els.alertsSaveBtn.textContent;
    els.alertsSaveBtn.textContent = "Saving...";
    try {
      const payload = {
        enabled: els.alertsEnabled.checked,
        cpu_enabled: els.alertsCpuEnabled.checked,
        cpu_threshold: Number(els.alertsCpuThreshold.value) || 85,
        ram_enabled: els.alertsRamEnabled.checked,
        ram_threshold: Number(els.alertsRamThreshold.value) || 85,
        disk_enabled: els.alertsDiskEnabled.checked,
        disk_threshold: Number(els.alertsDiskThreshold.value) || 85,
        container_crash_enabled: els.alertsCrashEnabled.checked,
        node_offline_enabled: els.alertsNodeOfflineEnabled ? els.alertsNodeOfflineEnabled.checked : true,
        cooldown_minutes: Number(els.alertsCooldown.value) || 30,
        chat_id_override: els.alertsChatOverride.value.trim(),
      };
      const updated = await apiJson("/api/alerts/config", {
        method: "PUT",
        body: JSON.stringify(payload),
      });
      renderAlertsView(updated);
      showBackupAlert(els.alertsFeedback, "Alert settings saved.", "ok");
    } catch (err) {
      showBackupAlert(els.alertsFeedback, err.message, "error");
    } finally {
      els.alertsSaveBtn.disabled = false;
      els.alertsSaveBtn.textContent = orig;
    }
  });
}

if (els.alertsTestBtn) {
  els.alertsTestBtn.addEventListener("click", async () => {
    hideBackupAlert(els.alertsFeedback);
    els.alertsTestBtn.disabled = true;
    const orig = els.alertsTestBtn.textContent;
    els.alertsTestBtn.textContent = "Sending...";
    try {
      await apiJson("/api/alerts/test", { method: "POST" });
      showBackupAlert(els.alertsFeedback, "Test alert sent to Telegram.", "ok");
      await loadAlertsConfig();
    } catch (err) {
      showBackupAlert(els.alertsFeedback, err.message, "error");
    } finally {
      els.alertsTestBtn.disabled = false;
      els.alertsTestBtn.textContent = orig;
    }
  });
}

if (els.alertsClearHistoryBtn) {
  els.alertsClearHistoryBtn.addEventListener("click", async () => {
    try {
      const updated = await apiJson("/api/alerts/history", { method: "DELETE" });
      renderAlertsView(updated);
    } catch (err) {
      showBackupAlert(els.alertsFeedback, err.message, "error");
    }
  });
}

function updateNodeBarBadge() {
  if (!els.nodeActiveBadge) return;
  if (!state.activeNodeId || state.activeNodeId === "local") {
    els.nodeActiveBadge.classList.add("is-hidden");
    return;
  }
  const found = (state.nodes || []).find((n) => String(n.id) === String(state.activeNodeId));
  els.nodeActiveBadge.textContent = found ? `Remote: ${found.name}` : "Remote Node";
  els.nodeActiveBadge.classList.remove("is-hidden");
}

function renderNodeSwitcher() {
  if (!els.nodeSwitcher) return;
  const current = String(state.activeNodeId || "local");
  els.nodeSwitcher.innerHTML = '<option value="local">Local VPS (Hub)</option>';
  let stillExists = current === "local";
  (state.nodes || []).forEach((n) => {
    if (!n.enabled) return;
    const opt = document.createElement("option");
    opt.value = String(n.id);
    const statusDot = n.health ? (n.health.online ? "●" : "○") : "•";
    opt.textContent = `${statusDot} ${n.name}`;
    els.nodeSwitcher.appendChild(opt);
    if (String(n.id) === current) stillExists = true;
  });
  if (!stillExists) {
    state.activeNodeId = "local";
  }
  els.nodeSwitcher.value = String(state.activeNodeId || "local");
  updateNodeBarBadge();
}

function switchActiveNode(nodeId) {
  state.activeNodeId = String(nodeId || "local");
  state.history = { cpu: [], ram: [], rx: [], tx: [], ts: [] };
  state.prevNet = null;
  state.stackUpdates = {};
  updateNodeBarBadge();
  if (els.nodeSwitcher) {
    els.nodeSwitcher.value = state.activeNodeId;
  }
  pollTelemetry();
  loadContainersAndLauncher();
  pollInstallJobs();
  if (state.view === "processes") {
    loadDockerResources();
    loadSystemdServices();
  } else if (state.view === "apps") {
    loadApps();
    loadStacks();
    loadAppStores();
  } else if (state.view === "files") {
    loadFileRoots();
  } else if (state.view === "backup") {
    loadBackupData();
  } else if (state.view === "nodes") {
    renderNodesGrid();
  }
}

function renderNodesGrid() {
  if (!els.nodesGrid) return;
  const nodes = state.nodes || [];
  if (nodes.length === 0) {
    els.nodesGrid.innerHTML = '<p class="state-cell">No remote VPS nodes connected yet. Click "+ Add VPS Node" to connect another AmoyDash VPS.</p>';
    return;
  }
  els.nodesGrid.innerHTML = "";
  nodes.forEach((n) => {
    const h = n.health || null;
    const isActive = String(state.activeNodeId) === String(n.id);
    const card = document.createElement("article");
    card.className = `glass-tile node-card${isActive ? " is-active-node" : ""}`;

    const head = document.createElement("div");
    head.className = "tile-head";
    const titleWrap = document.createElement("div");
    const title = document.createElement("strong");
    title.textContent = n.name;
    const urlEl = document.createElement("div");
    urlEl.className = "brand-meta mono";
    urlEl.textContent = n.url;
    titleWrap.append(title, urlEl);

    const pill = document.createElement("span");
    pill.className = "backup-pill mono";
    if (!n.enabled) {
      pill.classList.add("is-pruned");
      pill.textContent = "Disabled";
    } else if (!h) {
      pill.classList.add("is-daily");
      pill.textContent = "Unchecked";
    } else if (h.online) {
      pill.classList.add("is-success");
      pill.textContent = h.latency_ms != null ? `Online · ${h.latency_ms}ms` : "Online";
    } else {
      pill.classList.add("is-failed");
      pill.textContent = "Offline";
    }
    head.append(titleWrap, pill);

    const metrics = document.createElement("div");
    metrics.className = "node-metrics-row mono";
    const cpuTxt = h && h.cpu_percent != null ? `${h.cpu_percent.toFixed(1)}%` : "-";
    const ramTxt = h && h.ram_percent != null ? `${h.ram_percent.toFixed(1)}%` : "-";
    const diskTxt = h && h.disk_percent != null ? `${h.disk_percent.toFixed(1)}%` : "-";
    metrics.innerHTML = `
      <div class="node-metric-pill"><span>CPU</span><strong>${cpuTxt}</strong></div>
      <div class="node-metric-pill"><span>RAM</span><strong>${ramTxt}</strong></div>
      <div class="node-metric-pill"><span>Disk</span><strong>${diskTxt}</strong></div>
    `;

    const meta = document.createElement("div");
    meta.className = "brand-meta mono";
    if (h && h.online) {
      const cInfo = h.containers_total != null ? `${h.containers_running || 0}/${h.containers_total} containers` : "";
      const vInfo = h.version ? `v${h.version}` : "";
      meta.textContent = [vInfo, h.hostname || "", cInfo].filter(Boolean).join(" · ");
    } else if (h && h.last_error) {
      meta.textContent = `Error: ${h.last_error}`;
    } else {
      meta.textContent = n.cf_access_configured ? "CF Access Service Token configured" : "Click Test to verify connection";
    }

    const actions = document.createElement("div");
    actions.className = "btn-row";

    const switchBtn = document.createElement("button");
    switchBtn.type = "button";
    switchBtn.className = `glass-btn btn-sm${isActive ? " btn-accent" : ""}`;
    switchBtn.textContent = isActive ? "Active" : "Switch To";
    switchBtn.disabled = !n.enabled;
    switchBtn.addEventListener("click", () => {
      switchActiveNode(n.id);
      switchView("dashboard");
      showBanner(`Switched to VPS: ${n.name}`);
    });

    const testBtn = document.createElement("button");
    testBtn.type = "button";
    testBtn.className = "glass-btn btn-sm";
    testBtn.textContent = "Test";
    testBtn.addEventListener("click", async () => {
      testBtn.disabled = true;
      testBtn.textContent = "Testing...";
      try {
        const updated = await apiJson(`/api/nodes/${n.id}/test`, { method: "POST" });
        state.nodes = state.nodes.map((item) => (item.id === n.id ? updated : item));
        renderNodeSwitcher();
        renderNodesGrid();
        if (updated.health && updated.health.online) {
          showBanner(`${n.name} is online (${updated.health.latency_ms}ms)`);
        } else {
          showBanner(`${n.name}: ${(updated.health && updated.health.last_error) || "offline"}`, "error");
        }
      } catch (err) {
        showBanner(err.message, "error");
      } finally {
        testBtn.disabled = false;
        testBtn.textContent = "Test";
      }
    });

    const editBtn = document.createElement("button");
    editBtn.type = "button";
    editBtn.className = "glass-btn btn-sm";
    editBtn.textContent = "Edit";
    editBtn.addEventListener("click", () => openNodeModal(n));

    const delBtn = document.createElement("button");
    delBtn.type = "button";
    delBtn.className = "glass-btn btn-danger btn-sm";
    delBtn.textContent = "Delete";
    delBtn.addEventListener("click", async () => {
      try {
        await apiJson(`/api/nodes/${n.id}`, { method: "DELETE" });
        if (String(state.activeNodeId) === String(n.id)) {
          switchActiveNode("local");
        }
        await loadNodes(false);
        showBanner(`Deleted node ${n.name}`);
      } catch (err) {
        showBanner(err.message, "error");
      }
    });

    actions.append(switchBtn, testBtn, editBtn, delBtn);
    card.append(head, metrics, meta, actions);
    els.nodesGrid.appendChild(card);
  });
}

async function loadNodes(probe = false) {
  try {
    const data = probe
      ? await apiJson("/api/nodes/refresh", { method: "POST" })
      : await apiJson("/api/nodes");
    state.nodes = Array.isArray(data) ? data : [];
    renderNodeSwitcher();
    renderNodesGrid();
  } catch {}
}

function renderSelfNodeToken(data) {
  if (!els.nodeSelfTokenInput) return;
  state.selfNodeToken = data;
  els.nodeSelfStatusPill.className = "backup-pill mono";
  if (data && data.enabled && data.token) {
    els.nodeSelfStatusPill.classList.add("is-success");
    els.nodeSelfStatusPill.textContent = data.from_env ? "Enabled (ENV)" : "Enabled";
    els.nodeSelfTokenInput.value = data.token;
    els.nodeSelfCopyBtn.disabled = false;
    if (els.backupSyncNodesBtn) {
  els.backupSyncNodesBtn.addEventListener("click", async () => {
    const orig = els.backupSyncNodesBtn.textContent;
    els.backupSyncNodesBtn.disabled = true;
    els.backupSyncNodesBtn.textContent = "Syncing...";
    try {
      const results = await apiJson("/api/nodes/sync-telegram-all", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({}),
      });
      const list = Array.isArray(results) ? results : [];
      if (list.length === 0) {
        showBanner("No enabled remote nodes to sync.", "error");
      } else {
        const okCount = list.filter((r) => r.ok).length;
        showBanner(`Synced Telegram config to ${okCount}/${list.length} node(s).`);
      }
    } catch (err) {
      showBanner(err.message, "error");
    } finally {
      els.backupSyncNodesBtn.disabled = false;
      els.backupSyncNodesBtn.textContent = orig;
    }
  });
}

if (els.nodeSelfCopyJoinBtn) {
      els.nodeSelfCopyJoinBtn.disabled = !data.join_code;
    }
    els.nodeSelfRotateBtn.textContent = "Rotate Token";
    els.nodeSelfRotateBtn.disabled = Boolean(data.from_env);
    els.nodeSelfDisableBtn.classList.toggle("is-hidden", Boolean(data.from_env));
  } else {
    els.nodeSelfStatusPill.classList.add("is-pruned");
    els.nodeSelfStatusPill.textContent = "Disabled";
    els.nodeSelfTokenInput.value = "";
    els.nodeSelfCopyBtn.disabled = true;
    if (els.backupSyncNodesBtn) {
  els.backupSyncNodesBtn.addEventListener("click", async () => {
    const orig = els.backupSyncNodesBtn.textContent;
    els.backupSyncNodesBtn.disabled = true;
    els.backupSyncNodesBtn.textContent = "Syncing...";
    try {
      const results = await apiJson("/api/nodes/sync-telegram-all", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({}),
      });
      const list = Array.isArray(results) ? results : [];
      if (list.length === 0) {
        showBanner("No enabled remote nodes to sync.", "error");
      } else {
        const okCount = list.filter((r) => r.ok).length;
        showBanner(`Synced Telegram config to ${okCount}/${list.length} node(s).`);
      }
    } catch (err) {
      showBanner(err.message, "error");
    } finally {
      els.backupSyncNodesBtn.disabled = false;
      els.backupSyncNodesBtn.textContent = orig;
    }
  });
}

if (els.nodeSelfCopyJoinBtn) {
      els.nodeSelfCopyJoinBtn.disabled = true;
    }
    els.nodeSelfRotateBtn.textContent = "Generate Token";
    els.nodeSelfRotateBtn.disabled = false;
    els.nodeSelfDisableBtn.classList.add("is-hidden");
  }
}

document.querySelectorAll(".apps-mode-tabs button[data-view]").forEach((btn) => {
  btn.addEventListener("click", () => switchView(btn.dataset.view));
});

function renderSpeedtest(data) {
  if (!els.speedtestDlVal) return;
  const latest = data && data.latest ? data.latest : null;
  if (latest) {
    const dlMbps = Number(latest.download_mbps || 0);
    const ulMbps = Number(latest.upload_mbps || 0);
    const dlMBs = dlMbps / 8;
    const ulMBs = ulMbps / 8;
    els.speedtestDlVal.textContent = dlMbps.toFixed(1);
    if (els.speedtestDlSub) {
      els.speedtestDlSub.textContent = `Mbps · ${dlMBs.toFixed(2)} MB/s`;
    }
    els.speedtestUlVal.textContent = ulMbps.toFixed(1);
    if (els.speedtestUlSub) {
      els.speedtestUlSub.textContent = `Mbps · ${ulMBs.toFixed(2)} MB/s`;
    }
    els.speedtestPingVal.textContent = Number(latest.ping_ms || 0).toFixed(1);
    els.speedtestServerVal.textContent = `ms · ${latest.server_name || "Edge"}`;
    if (els.speedtestSub) {
      els.speedtestSub.textContent = `Last tested: ${new Date(latest.started_at * 1000).toLocaleString()}`;
    }
  } else {
    els.speedtestDlVal.textContent = "-";
    if (els.speedtestDlSub) els.speedtestDlSub.textContent = "Mbps · - MB/s";
    els.speedtestUlVal.textContent = "-";
    if (els.speedtestUlSub) els.speedtestUlSub.textContent = "Mbps · - MB/s";
    els.speedtestPingVal.textContent = "-";
    els.speedtestServerVal.textContent = "ms";
  }
  if (els.speedtestHistory) {
    const history = Array.isArray(data && data.history) ? data.history : [];
    const shown = history.slice(0, 5);
    if (els.speedtestHistoryToggle) {
      const isOpen = !els.speedtestHistory.classList.contains("is-hidden");
      els.speedtestHistoryToggle.textContent = isOpen
        ? `Hide History (${shown.length})`
        : `History (${shown.length})`;
      els.speedtestHistoryToggle.disabled = shown.length === 0;
    }
    els.speedtestHistory.innerHTML = "";
    shown.forEach((item) => {
      const dlMbps = Number(item.download_mbps || 0);
      const ulMbps = Number(item.upload_mbps || 0);
      const row = document.createElement("div");
      row.className = "speedtest-history-row mono";
      row.innerHTML = `<span></span><span></span>`;
      row.children[0].textContent = `${new Date(item.started_at * 1000).toLocaleString()} · ${item.server_name}`;
      row.children[1].textContent = `↓ ${dlMbps.toFixed(1)} Mbps (${(dlMbps / 8).toFixed(2)} MB/s) · ↑ ${ulMbps.toFixed(1)} Mbps (${(ulMbps / 8).toFixed(2)} MB/s) · ${Number(item.ping_ms).toFixed(1)} ms`;
      els.speedtestHistory.appendChild(row);
    });
  }
}

if (els.speedtestHistoryToggle && els.speedtestHistory) {
  els.speedtestHistoryToggle.addEventListener("click", () => {
    const hidden = els.speedtestHistory.classList.toggle("is-hidden");
    const count = els.speedtestHistory.children.length;
    els.speedtestHistoryToggle.textContent = hidden
      ? `History (${count})`
      : `Hide History (${count})`;
  });
}

async function loadSpeedtest() {
  if (!els.speedtestDlVal) return;
  try {
    const data = await apiJson("/api/net/speedtest");
    renderSpeedtest(data);
  } catch {}
}

if (els.speedtestRunBtn) {
  els.speedtestRunBtn.addEventListener("click", async () => {
    const orig = els.speedtestRunBtn.textContent;
    els.speedtestRunBtn.disabled = true;
    els.speedtestRunBtn.textContent = "Testing...";
    try {
      await apiJson("/api/net/speedtest/run", { method: "POST" });
      await loadSpeedtest();
      showBanner("Speedtest completed.");
    } catch (err) {
      showBanner(err.message, "error");
    } finally {
      els.speedtestRunBtn.disabled = false;
      els.speedtestRunBtn.textContent = orig;
    }
  });
}

if (els.backupSyncNodesBtn) {
  els.backupSyncNodesBtn.addEventListener("click", async () => {
    const orig = els.backupSyncNodesBtn.textContent;
    els.backupSyncNodesBtn.disabled = true;
    els.backupSyncNodesBtn.textContent = "Syncing...";
    try {
      const results = await apiJson("/api/nodes/sync-telegram-all", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({}),
      });
      const list = Array.isArray(results) ? results : [];
      if (list.length === 0) {
        showBanner("No enabled remote nodes to sync.", "error");
      } else {
        const okCount = list.filter((r) => r.ok).length;
        showBanner(`Synced Telegram config to ${okCount}/${list.length} node(s).`);
      }
    } catch (err) {
      showBanner(err.message, "error");
    } finally {
      els.backupSyncNodesBtn.disabled = false;
      els.backupSyncNodesBtn.textContent = orig;
    }
  });
}

if (els.nodeSelfCopyJoinBtn) {
  els.nodeSelfCopyJoinBtn.addEventListener("click", async () => {
    const code = state.selfNodeToken && state.selfNodeToken.join_code;
    if (!code) return;
    try {
      await navigator.clipboard.writeText(code);
      showBanner("Join Code copied to clipboard.");
    } catch {
      showBanner("Copy failed.", "error");
    }
  });
}

async function loadTailscalePeers() {
  if (!els.tailscalePeersList) return;
  try {
    const data = await apiJson("/api/nodes/tailscale-peers");
    els.tailscalePeersList.innerHTML = "";
    if (!data.available || !Array.isArray(data.peers) || data.peers.length === 0) {
      els.tailscalePeersList.innerHTML = `<p class="brand-meta">No Tailscale peers detected on this host.</p>`;
      return;
    }
    data.peers.forEach((peer) => {
      const row = document.createElement("div");
      row.className = "tailscale-peer-row";
      row.innerHTML = `
        <div class="tailscale-peer-info">
          <strong class="mono"><span class="dock-dot ${peer.online ? "is-running" : "is-stopped"}"></span> </strong>
          <span class="brand-meta mono"></span>
        </div>
        <button type="button" class="glass-btn btn-sm">Use IP</button>
      `;
      row.querySelector("strong").append(peer.hostname);
      row.querySelector(".brand-meta").textContent = `http://${peer.ip}:2007 (${peer.os || "linux"}) · ${peer.online ? "online" : "offline"}`;
      row.querySelector("button").addEventListener("click", () => {
        openNodeModal(null);
        els.nodeNameInput.value = peer.hostname;
        els.nodeUrlInput.value = `http://${peer.ip}:2007`;
        els.nodeTokenInput.focus();
      });
      els.tailscalePeersList.appendChild(row);
    });
  } catch {}
}

if (els.tailscalePeersRefreshBtn) {
  els.tailscalePeersRefreshBtn.addEventListener("click", loadTailscalePeers);
}

if (els.nodeQuickJoinForm) {
  els.nodeQuickJoinForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    if (els.nodeQuickJoinFeedback) els.nodeQuickJoinFeedback.classList.add("is-hidden");
    const orig = els.nodeQuickJoinBtn.textContent;
    els.nodeQuickJoinBtn.disabled = true;
    els.nodeQuickJoinBtn.textContent = "Joining...";
    try {
      const created = await apiJson("/api/nodes/quick-join", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          join_code: els.nodeQuickJoinInput.value.trim(),
          name: els.nodeQuickNameInput ? els.nodeQuickNameInput.value.trim() : "",
        }),
      });
      els.nodeQuickJoinInput.value = "";
      if (els.nodeQuickNameInput) els.nodeQuickNameInput.value = "";
      await loadNodes(false);
      showBanner(`Node '${created.name}' connected.`);
    } catch (err) {
      if (els.nodeQuickJoinFeedback) {
        els.nodeQuickJoinFeedback.className = "backup-alert is-error";
        els.nodeQuickJoinFeedback.textContent = err.message;
        els.nodeQuickJoinFeedback.classList.remove("is-hidden");
      } else {
        showBanner(err.message, "error");
      }
    } finally {
      els.nodeQuickJoinBtn.disabled = false;
      els.nodeQuickJoinBtn.textContent = orig;
    }
  });
}

async function loadSelfNodeToken() {
  if (!els.nodeSelfTokenInput) return;
  try {
    const data = await apiJson("/api/nodes/self-token");
    renderSelfNodeToken(data);
  } catch {}
}

function openNodeModal(existing = null) {
  if (!els.nodeModal) return;
  els.nodeFormError.classList.add("is-hidden");
  if (existing) {
    els.nodeModalHeading.textContent = `Edit Node: ${existing.name}`;
    els.nodeEditId.value = String(existing.id);
    els.nodeNameInput.value = existing.name || "";
    els.nodeUrlInput.value = existing.url || "";
    els.nodeTokenInput.value = "";
    els.nodeTokenInput.required = false;
    els.nodeTokenHelp.textContent = `Saved token: ${existing.token_preview || "configured"}. Leave blank to keep.`;
    els.nodeCfIdInput.value = existing.cf_access_client_id || "";
    els.nodeCfSecretInput.value = "";
    els.nodeEnabledInput.checked = Boolean(existing.enabled);
  } else {
    els.nodeModalHeading.textContent = "Add VPS Node";
    els.nodeEditId.value = "";
    els.nodeNameInput.value = "";
    els.nodeUrlInput.value = "";
    els.nodeTokenInput.value = "";
    els.nodeTokenInput.required = true;
    els.nodeTokenHelp.textContent = "Generate this token on your remote VPS under Multi-VPS Nodes -> This VPS Node API Token.";
    els.nodeCfIdInput.value = "";
    els.nodeCfSecretInput.value = "";
    els.nodeEnabledInput.checked = true;
  }
  els.nodeModal.showModal();
}

if (els.nodeSwitcher) {
  els.nodeSwitcher.addEventListener("change", () => {
    switchActiveNode(els.nodeSwitcher.value);
  });
}

if (els.openNodesBtn) {
  els.openNodesBtn.addEventListener("click", () => switchView("nodes"));
}

if (els.nodesAddBtn) {
  els.nodesAddBtn.addEventListener("click", () => openNodeModal(null));
}

if (els.nodeModalCloseBtn) {
  els.nodeModalCloseBtn.addEventListener("click", () => els.nodeModal.close());
}

if (els.nodesRefreshBtn) {
  els.nodesRefreshBtn.addEventListener("click", async () => {
    const orig = els.nodesRefreshBtn.textContent;
    els.nodesRefreshBtn.disabled = true;
    els.nodesRefreshBtn.textContent = "Checking...";
    try {
      await loadNodes(true);
      showBanner("All VPS nodes refreshed.");
    } catch (err) {
      showBanner(err.message, "error");
    } finally {
      els.nodesRefreshBtn.disabled = false;
      els.nodesRefreshBtn.textContent = orig;
    }
  });
}

if (els.nodeForm) {
  els.nodeForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    els.nodeFormError.classList.add("is-hidden");
    els.nodeSaveBtn.disabled = true;
    const orig = els.nodeSaveBtn.textContent;
    els.nodeSaveBtn.textContent = "Saving...";
    try {
      const editId = els.nodeEditId.value.trim();
      const payload = {
        name: els.nodeNameInput.value.trim(),
        url: els.nodeUrlInput.value.trim(),
        cf_access_client_id: els.nodeCfIdInput.value.trim(),
        enabled: els.nodeEnabledInput.checked,
      };
      const tok = els.nodeTokenInput.value.trim();
      if (tok || !editId) payload.token = tok;
      const cfSecret = els.nodeCfSecretInput.value.trim();
      if (cfSecret) payload.cf_access_client_secret = cfSecret;

      if (editId) {
        await apiJson(`/api/nodes/${encodeURIComponent(editId)}`, {
          method: "PUT",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(payload),
        });
      } else {
        await apiJson("/api/nodes", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(payload),
        });
      }
      els.nodeModal.close();
      await loadNodes(true);
      showBanner(editId ? "Node updated." : "Node added.");
    } catch (err) {
      els.nodeFormError.textContent = err.message;
      els.nodeFormError.classList.remove("is-hidden");
    } finally {
      els.nodeSaveBtn.disabled = false;
      els.nodeSaveBtn.textContent = orig;
    }
  });
}

if (els.nodeSelfRotateBtn) {
  els.nodeSelfRotateBtn.addEventListener("click", async () => {
    try {
      const data = await apiJson("/api/nodes/self-token/rotate", { method: "POST" });
      renderSelfNodeToken(data);
      showBanner("Generated new 256-bit Node API token.");
    } catch (err) {
      showBanner(err.message, "error");
    }
  });
}

if (els.nodeSelfDisableBtn) {
  els.nodeSelfDisableBtn.addEventListener("click", async () => {
    try {
      const data = await apiJson("/api/nodes/self-token", { method: "DELETE" });
      renderSelfNodeToken(data);
      showBanner("Node mode disabled on this VPS.");
    } catch (err) {
      showBanner(err.message, "error");
    }
  });
}

if (els.nodeSelfCopyBtn) {
  els.nodeSelfCopyBtn.addEventListener("click", async () => {
    const val = els.nodeSelfTokenInput.value;
    if (!val) return;
    try {
      await navigator.clipboard.writeText(val);
      showBanner("Node API token copied to clipboard.");
    } catch {
      els.nodeSelfTokenInput.select();
      showBanner("Select and copy the token from the input field.");
    }
  });
}

els.backupPresetLocalBtn.addEventListener("click", () => {
  els.backupApiBaseUrl.value = "http://127.0.0.1:8081";
  updateBackupUploadLimitUi(null);
});

els.backupPresetCloudBtn.addEventListener("click", () => {
  els.backupApiBaseUrl.value = "https://api.telegram.org";
  updateBackupUploadLimitUi(null);
});

els.backupApiBaseUrl.addEventListener("input", () => {
  updateBackupUploadLimitUi(null);
});

els.backupFrequency.addEventListener("change", updateBackupScheduleFields);

els.backupTestTelegramBtn.addEventListener("click", async () => {
  hideBackupAlert(els.backupConfigFeedback);
  const origText = els.backupTestTelegramBtn.textContent;
  els.backupTestTelegramBtn.disabled = true;
  els.backupTestTelegramBtn.textContent = "Testing...";
  try {
    const tgPayload = readBackupTelegramPayload();
    const res = await apiJson("/api/backup/telegram/test", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(tgPayload),
    });
    if (!state.signedIn) return;
    const msg = res && res.message ? res.message : "Test message sent";
    showBackupAlert(els.backupConfigFeedback, msg, "ok");
    showBanner(msg);
  } catch (err) {
    if (!state.signedIn) return;
    showBackupAlert(els.backupConfigFeedback, err.message, "error");
  } finally {
    els.backupTestTelegramBtn.disabled = false;
    els.backupTestTelegramBtn.textContent = origText;
  }
});

els.backupConfigForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  hideBackupAlert(els.backupConfigFeedback);
  const origText = els.backupSaveConfigBtn.textContent;
  els.backupSaveConfigBtn.disabled = true;
  els.backupSaveConfigBtn.textContent = "Saving...";
  try {
    const payload = readBackupConfigPayload();
    const updated = await apiJson("/api/backup/config", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (!state.signedIn) return;
    applyBackupConfig(updated);
    showBackupAlert(els.backupConfigFeedback, "Backup configuration saved.", "ok");
    showBanner("Backup configuration saved.");
  } catch (err) {
    if (!state.signedIn) return;
    showBackupAlert(els.backupConfigFeedback, err.message, "error");
  } finally {
    els.backupSaveConfigBtn.disabled = false;
    els.backupSaveConfigBtn.textContent = origText;
  }
});

els.backupDetectBtn.addEventListener("click", async () => {
  hideBackupAlert(els.backupFeedback);
  const origText = els.backupDetectBtn.textContent;
  els.backupDetectBtn.disabled = true;
  els.backupDetectBtn.textContent = "Detecting...";
  try {
    const beforeCount = state.backupTargets.length;
    const targets = await apiJson("/api/backup/detect", { method: "POST" });
    if (!state.signedIn) return;
    state.backupTargets = Array.isArray(targets) ? targets : [];
    renderBackupTargets();
    const added = Math.max(0, state.backupTargets.length - beforeCount);
    const msg =
      added > 0
        ? `Auto-detect added ${added} target${added === 1 ? "" : "s"} (${state.backupTargets.length} total).`
        : `Auto-detect complete (${state.backupTargets.length} targets configured).`;
    showBackupAlert(els.backupFeedback, msg, "ok");
    showBanner(msg);
  } catch (err) {
    if (!state.signedIn) return;
    showBackupAlert(els.backupFeedback, err.message, "error");
  } finally {
    els.backupDetectBtn.disabled = false;
    els.backupDetectBtn.textContent = origText;
  }
});

els.backupAddTargetBtn.addEventListener("click", () => openBackupTargetModal(null));
els.backupRefreshTargetsBtn.addEventListener("click", () => loadBackupTargets(true));
els.backupRefreshRunsBtn.addEventListener("click", () => loadBackupRuns(false));

els.backupTargetKind.addEventListener("change", updateBackupTargetKindUi);
els.backupTargetCloseBtn.addEventListener("click", () => els.backupTargetModal.close());
els.backupTargetCancelBtn.addEventListener("click", () => els.backupTargetModal.close());

els.backupTargetForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  hideBackupAlert(els.backupTargetError);
  const origText = els.backupTargetSaveBtn.textContent;
  els.backupTargetSaveBtn.disabled = true;
  els.backupTargetSaveBtn.textContent = "Saving...";
  try {
    const idRaw = els.backupTargetId.value.trim();
    const existing = idRaw
      ? state.backupTargets.find((t) => String(t.id) === idRaw)
      : null;
    const kind = els.backupTargetKind.value;
    const name = els.backupTargetName.value.trim();
    const sourceRef = els.backupTargetSourceRef.value.trim();
    if (!name) throw new Error("Target name is required.");
    if (!sourceRef) throw new Error("Source path or volume name is required.");

    const isCli = kind === "cli_hook";
    const preCommand = isCli ? els.backupTargetPreCommand.value.trim() : null;
    if (isCli && !preCommand) {
      throw new Error("Pre-archive command is required for CLI Hook targets.");
    }
    const outputPatternRaw = isCli ? els.backupTargetOutputPattern.value.trim() : "";
    const payload = {
      name,
      kind,
      source_ref: sourceRef,
      pre_command: isCli ? preCommand : null,
      output_pattern: isCli && outputPatternRaw ? outputPatternRaw : null,
      enabled: Boolean(els.backupTargetEnabled.checked),
      auto_detected: existing ? Boolean(existing.auto_detected) : false,
      exclude_patterns: Array.from(state.backupTargetExcludes || []),
    };

    const url = existing
      ? `/api/backup/targets/${encodeURIComponent(existing.id)}`
      : "/api/backup/targets";
    const method = existing ? "PUT" : "POST";
    const saved = await apiJson(url, {
      method,
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
    });
    if (!state.signedIn) return;

    if (existing) {
      state.backupTargets = state.backupTargets.map((item) =>
        item.id === saved.id ? saved : item
      );
    } else {
      state.backupTargets = [...state.backupTargets, saved];
    }
    renderBackupTargets();
    els.backupTargetModal.close();
    const msg = existing ? `Updated target ${saved.name}.` : `Added target ${saved.name}.`;
    showBackupAlert(els.backupFeedback, msg, "ok");
    showBanner(msg);
  } catch (err) {
    if (!state.signedIn) return;
    showBackupAlert(els.backupTargetError, err.message, "error");
  } finally {
    els.backupTargetSaveBtn.disabled = false;
    els.backupTargetSaveBtn.textContent = origText;
  }
});

els.backupRunNowBtn.addEventListener("click", async () => {
  hideBackupAlert(els.backupFeedback);
  state.backupStartingRun = true;
  updateBackupRunButtonState();
  try {
    const run = await apiJson("/api/backup/run", { method: "POST" });
    if (!state.signedIn) return;
    state.backupStartingRun = false;
    state.backupExpandedLogs.add(run.id);
    state.backupTrackedRunningIds.add(run.id);
    upsertBackupRun(run);
    renderBackupRuns();
    syncBackupRunsPolling(state.backupRuns);
    showBackupAlert(els.backupFeedback, `Backup run #${run.id} started.`, "ok");
    showBanner(`Backup run #${run.id} started.`);
    await loadBackupRuns(false);
  } catch (err) {
    if (!state.signedIn) return;
    state.backupStartingRun = false;
    showBackupAlert(els.backupFeedback, err.message, "error");
    await loadBackupRuns(true);
  } finally {
    state.backupStartingRun = false;
    updateBackupRunButtonState();
  }
});

async function bootstrap() {
  await Promise.all([loadHealth(), loadAppearance()]);
  try {
    const me = await apiJson("/api/auth/me");
    setSignedIn(true, me.username || "admin");
    maybePromptInitialSetup(me);
  } catch {
    setSignedIn(false);
  }
}

window.addEventListener("resize", () => renderAllCharts());

bootstrap();

if (els.backupTargetBrowseBtn) {
  els.backupTargetBrowseBtn.addEventListener("click", () => {
    loadBackupTargetEntries(els.backupTargetSourceRef.value);
  });
}

if (els.backupTargetKind) {
  els.backupTargetKind.addEventListener("change", () => {
    const canBrowse = ["host_path", "docker_stack", "amoydash_core"].includes(els.backupTargetKind.value);
    if (els.backupTargetBrowseBox) {
      els.backupTargetBrowseBox.classList.toggle("is-hidden", !canBrowse);
    }
  });
}

if (els.logClearBtn) {
  els.logClearBtn.addEventListener("click", () => {
    if (els.logOutput) {
      els.logOutput.textContent = "";
    }
  });
}

const shellState = {
  id: "",
  name: "",
  history: [],
  histIdx: -1,
};

function openContainerShell(id, name) {
  if (!els.shellModal) return;
  shellState.id = id;
  shellState.name = name || id;
  shellState.histIdx = shellState.history.length;
  els.shellHeading.textContent = `Shell: ${shellState.name}`;
  els.shellContainerMeta.textContent = `docker exec ${id}`;
  els.shellOutput.textContent = `Connected to ${shellState.name} (${id}). Type a command below.\n`;
  els.shellCmdInput.value = "";
  els.shellModal.showModal();
  els.shellCmdInput.focus();
}

if (els.shellCloseBtn && els.shellModal) {
  els.shellCloseBtn.addEventListener("click", () => els.shellModal.close());
}

if (els.shellClearBtn && els.shellOutput) {
  els.shellClearBtn.addEventListener("click", () => {
    els.shellOutput.textContent = "";
  });
}

if (els.shellCopyBtn && els.shellOutput) {
  els.shellCopyBtn.addEventListener("click", async () => {
    const txt = els.shellOutput.textContent || "";
    if (!txt.trim()) return;
    try {
      await navigator.clipboard.writeText(txt);
      showBanner("Shell output copied.");
    } catch {}
  });
}

if (els.shellCmdInput) {
  els.shellCmdInput.addEventListener("keydown", (e) => {
    if (e.key === "ArrowUp" && shellState.history.length > 0) {
      e.preventDefault();
      shellState.histIdx = Math.max(0, shellState.histIdx - 1);
      els.shellCmdInput.value = shellState.history[shellState.histIdx] || "";
    } else if (e.key === "ArrowDown" && shellState.history.length > 0) {
      e.preventDefault();
      shellState.histIdx = Math.min(shellState.history.length, shellState.histIdx + 1);
      els.shellCmdInput.value = shellState.history[shellState.histIdx] || "";
    }
  });
}

if (els.shellForm) {
  els.shellForm.addEventListener("submit", async (e) => {
    e.preventDefault();
    const cmd = els.shellCmdInput.value.trim();
    if (!cmd || !shellState.id) return;
    shellState.history.push(cmd);
    if (shellState.history.length > 50) shellState.history.shift();
    shellState.histIdx = shellState.history.length;
    els.shellCmdInput.value = "";
    els.shellRunBtn.disabled = true;
    els.shellOutput.textContent += `\n$ ${cmd}\n`;
    els.shellOutput.scrollTop = els.shellOutput.scrollHeight;
    try {
      const res = await apiJson(`/api/containers/${encodeURIComponent(shellState.id)}/exec`, {
        method: "POST",
        body: JSON.stringify({
          command: cmd,
          shell: els.shellBinSelect ? els.shellBinSelect.value : "sh",
        }),
      });
      if (res.stdout) els.shellOutput.textContent += res.stdout;
      if (res.stderr) els.shellOutput.textContent += res.stderr;
      if (!res.stdout && !res.stderr) {
        els.shellOutput.textContent += `(exit ${res.exit_code})\n`;
      } else if (res.exit_code !== 0) {
        els.shellOutput.textContent += `\n[exit code ${res.exit_code}]\n`;
      }
    } catch (err) {
      els.shellOutput.textContent += `Error: ${err.message}\n`;
    } finally {
      els.shellRunBtn.disabled = false;
      els.shellOutput.scrollTop = els.shellOutput.scrollHeight;
      els.shellCmdInput.focus();
    }
  });
}

async function loadDockerResources() {
  if (!els.dockerNetworksList || !els.dockerVolumesList) return;
  try {
    const data = await apiJson("/api/docker/resources");
    if (els.dockerDiskStrip) {
      const disk = Array.isArray(data.disk) ? data.disk : [];
      els.dockerDiskStrip.innerHTML = "";
      disk.forEach((d) => {
        const pill = document.createElement("div");
        pill.className = "docker-disk-pill mono";
        pill.innerHTML = `<span class="brand-meta"></span><strong></strong><span class="brand-meta"></span>`;
        const spans = pill.querySelectorAll("span");
        spans[0].textContent = `${d.kind} (${d.active}/${d.total})`;
        pill.querySelector("strong").textContent = d.size;
        spans[1].textContent = `Reclaimable: ${d.reclaimable}`;
        els.dockerDiskStrip.appendChild(pill);
      });
    }

    const nets = Array.isArray(data.networks) ? data.networks : [];
    els.dockerNetworksList.innerHTML = "";
    if (nets.length === 0) {
      els.dockerNetworksList.innerHTML = '<p class="brand-meta">No Docker networks found.</p>';
    } else {
      nets.forEach((n) => {
        const row = document.createElement("div");
        row.className = "res-item-row";
        const main = document.createElement("div");
        main.className = "res-item-main";
        const title = document.createElement("strong");
        title.className = "mono";
        title.textContent = n.name;
        const sub = document.createElement("span");
        sub.className = "res-item-sub mono";
        sub.textContent = `${n.driver} · ${n.subnet || "no subnet"}`;
        main.append(title, sub);
        const pill = document.createElement("span");
        pill.className = "backup-pill is-daily mono";
        pill.textContent = `${n.containers} ctr`;
        row.append(main, pill);
        els.dockerNetworksList.appendChild(row);
      });
    }

    const vols = Array.isArray(data.volumes) ? data.volumes : [];
    els.dockerVolumesList.innerHTML = "";
    if (vols.length === 0) {
      els.dockerVolumesList.innerHTML = '<p class="brand-meta">No Docker volumes found.</p>';
    } else {
      vols.forEach((v) => {
        const row = document.createElement("div");
        row.className = "res-item-row";
        const main = document.createElement("div");
        main.className = "res-item-main";
        const title = document.createElement("strong");
        title.className = "mono";
        title.textContent = v.name;
        const sub = document.createElement("span");
        sub.className = "res-item-sub mono";
        sub.textContent = v.mountpoint || v.driver;
        main.append(title, sub);
        const pill = document.createElement("span");
        pill.className = "backup-pill is-kind mono";
        pill.textContent = v.driver;
        row.append(main, pill);
        els.dockerVolumesList.appendChild(row);
      });
    }
  } catch (err) {
    els.dockerNetworksList.innerHTML = `<p class="brand-meta">${err.message}</p>`;
  }
}

async function runDockerPrune(target, btn) {
  if (!btn) return;
  const orig = btn.textContent;
  btn.disabled = true;
  btn.textContent = "Pruning...";
  try {
    const res = await apiJson("/api/docker/prune", {
      method: "POST",
      body: JSON.stringify({ target }),
    });
    showBanner(`Pruned ${res.target}: ${res.output.split("\n").pop() || "Done"}`);
    loadDockerResources();
  } catch (err) {
    showBanner(err.message, "error");
  } finally {
    btn.disabled = false;
    btn.textContent = orig;
  }
}

if (els.dockerResRefreshBtn) {
  els.dockerResRefreshBtn.addEventListener("click", loadDockerResources);
}
if (els.dockerPruneImagesBtn) {
  els.dockerPruneImagesBtn.addEventListener("click", () =>
    runDockerPrune("images", els.dockerPruneImagesBtn)
  );
}
if (els.dockerPruneNetworksBtn) {
  els.dockerPruneNetworksBtn.addEventListener("click", () =>
    runDockerPrune("networks", els.dockerPruneNetworksBtn)
  );
}

function renderSystemdServices() {
  if (!els.systemdList) return;
  const q = (els.systemdSearch ? els.systemdSearch.value : "").trim().toLowerCase();
  const list = (state.systemdServices || []).filter(
    (s) =>
      !q ||
      s.unit.toLowerCase().includes(q) ||
      (s.description || "").toLowerCase().includes(q)
  );
  els.systemdList.innerHTML = "";
  if (list.length === 0) {
    els.systemdList.innerHTML = '<p class="brand-meta">No matching systemd services.</p>';
    return;
  }
  list.slice(0, 80).forEach((s) => {
    const row = document.createElement("div");
    row.className = "res-item-row";
    const main = document.createElement("div");
    main.className = "res-item-main";
    const title = document.createElement("strong");
    title.className = "mono";
    title.textContent = s.unit;
    const sub = document.createElement("span");
    sub.className = "res-item-sub";
    sub.textContent = s.description || s.sub;
    main.append(title, sub);

    const right = document.createElement("div");
    right.className = "btn-row";
    const pill = document.createElement("span");
    pill.className = "backup-pill mono";
    if (s.active === "active") pill.classList.add("is-success");
    else if (s.active === "failed") pill.classList.add("is-failed");
    else pill.classList.add("is-pruned");
    pill.textContent = `${s.active} (${s.sub})`;

    const logBtn = document.createElement("button");
    logBtn.type = "button";
    logBtn.className = "glass-btn btn-sm";
    logBtn.textContent = "Logs";
    logBtn.addEventListener("click", async () => {
      try {
        stopLogStream();
        els.logTitle.textContent = `Journal: ${s.unit}`;
        els.logOutput.textContent = "Loading journalctl logs...";
        els.logPanel.classList.remove("is-hidden");
        const res = await apiJson(`/api/systemd/services/${encodeURIComponent(s.unit)}/logs?lines=120`);
        els.logOutput.textContent = res.logs || "No logs.";
        els.logOutput.scrollTop = els.logOutput.scrollHeight;
        els.logPanel.scrollIntoView({ behavior: "smooth", block: "nearest" });
      } catch (err) {
        showBanner(err.message, "error");
      }
    });

    const restartBtn = document.createElement("button");
    restartBtn.type = "button";
    restartBtn.className = "glass-btn btn-sm";
    restartBtn.textContent = "Restart";
    restartBtn.addEventListener("click", async () => {
      restartBtn.disabled = true;
      try {
        await apiJson(`/api/systemd/services/${encodeURIComponent(s.unit)}/restart`, {
          method: "POST",
        });
        showBanner(`Restarted ${s.unit}`);
        loadSystemdServices();
      } catch (err) {
        showBanner(err.message, "error");
      } finally {
        restartBtn.disabled = false;
      }
    });

    right.append(pill, logBtn, restartBtn);
    row.append(main, right);
    els.systemdList.appendChild(row);
  });
}

async function loadSystemdServices() {
  if (!els.systemdList) return;
  try {
    const list = await apiJson("/api/systemd/services");
    state.systemdServices = Array.isArray(list) ? list : [];
    renderSystemdServices();
  } catch (err) {
    els.systemdList.innerHTML = `<p class="brand-meta">${err.message}</p>`;
  }
}

if (els.systemdRefreshBtn) {
  els.systemdRefreshBtn.addEventListener("click", loadSystemdServices);
}
if (els.systemdSearch) {
  els.systemdSearch.addEventListener("input", renderSystemdServices);
}

if (els.nodeSyncTgAllBtn) {
  els.nodeSyncTgAllBtn.addEventListener("click", async () => {
    hideBackupAlert(els.nodeSyncTgFeedback);
    const orig = els.nodeSyncTgAllBtn.textContent;
    els.nodeSyncTgAllBtn.disabled = true;
    els.nodeSyncTgAllBtn.textContent = "Syncing...";
    try {
      const apiOverride = els.nodeSyncApiUrl ? els.nodeSyncApiUrl.value.trim() : "";
      const results = await apiJson("/api/nodes/sync-telegram-all", {
        method: "POST",
        body: JSON.stringify(apiOverride ? { api_base_url_override: apiOverride } : {}),
      });
      const list = Array.isArray(results) ? results : [];
      if (list.length === 0) {
        showBackupAlert(els.nodeSyncTgFeedback, "No enabled remote nodes to sync.", "error");
      } else {
        const okCount = list.filter((r) => r.ok).length;
        const failed = list.filter((r) => !r.ok).map((r) => `${r.name}: ${r.error}`);
        const msg = failed.length
          ? `Synced ${okCount}/${list.length} nodes. Failed: ${failed.join("; ")}`
          : `Telegram config synced to all ${okCount} remote node(s).`;
        showBackupAlert(els.nodeSyncTgFeedback, msg, failed.length ? "error" : "ok");
      }
    } catch (err) {
      showBackupAlert(els.nodeSyncTgFeedback, err.message, "error");
    } finally {
      els.nodeSyncTgAllBtn.disabled = false;
      els.nodeSyncTgAllBtn.textContent = orig;
    }
  });
}

if (els.logCopyBtn) {
  els.logCopyBtn.addEventListener("click", async () => {
    const text = els.logOutput ? els.logOutput.textContent || "" : "";
    if (!text.trim()) {
      showBanner("No log content to copy.", "error");
      return;
    }
    const orig = els.logCopyBtn.textContent;
    try {
      await navigator.clipboard.writeText(text);
      els.logCopyBtn.textContent = "Copied!";
      showBanner("Container logs copied to clipboard.");
    } catch {
      showBanner("Clipboard permission denied.", "error");
    } finally {
      window.setTimeout(() => {
        els.logCopyBtn.textContent = orig;
      }, 1800);
    }
  });
}

function updateBackupPruneFields() {
  if (!els.backupPruneTelegramEnabled) return;
  const on = Boolean(els.backupPruneTelegramEnabled.checked);
  els.backupKeepDailyMin.disabled = !on;
  els.backupKeepWeeklyCount.disabled = !on;
}

if (els.backupPruneTelegramEnabled) {
  els.backupPruneTelegramEnabled.addEventListener("change", updateBackupPruneFields);
}

if (els.filesQuickNav) {
  els.filesQuickNav.querySelectorAll("[data-fm-root]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const target = btn.dataset.fmRoot;
      if (target) loadFiles(target);
    });
  });
}

if (els.filesSearchInput) {
  els.filesSearchInput.addEventListener("input", () => renderFilesList());
}

if (els.filesSortSelect) {
  els.filesSortSelect.addEventListener("change", () => renderFilesList());
}

if (els.fmBarToggleBtn && els.filesStickyBar) {
  els.fmBarToggleBtn.addEventListener("click", () => {
    const collapsed = els.filesStickyBar.classList.toggle("is-collapsed");
    els.filesStickyBar.classList.remove("is-auto-hidden");
    els.fmBarToggleBtn.textContent = collapsed ? "Show Bar" : "Hide Bar";
  });
}

let lastFmScrollY = window.scrollY || 0;
window.addEventListener(
  "scroll",
  () => {
    if (!els.filesStickyBar || state.view !== "files") return;
    if (els.filesStickyBar.classList.contains("is-collapsed")) return;
    const y = window.scrollY || 0;
    const delta = y - lastFmScrollY;
    if (y > 90 && delta > 8) {
      els.filesStickyBar.classList.add("is-auto-hidden");
    } else if (delta < -6 || y <= 40) {
      els.filesStickyBar.classList.remove("is-auto-hidden");
    }
    lastFmScrollY = y;
  },
  { passive: true }
);

document.querySelectorAll("dialog.glass-modal").forEach((dlg) => {
  const origShowModal = dlg.showModal.bind(dlg);
  dlg.showModal = () => {
    dlg._savedScrollY =
      window.scrollY || (document.scrollingElement ? document.scrollingElement.scrollTop : 0);
    origShowModal();
  };

  dlg.addEventListener("close", () => {
    if (typeof dlg._savedScrollY !== "number") return;
    const targetY = dlg._savedScrollY;
    const restore = () => {
      window.scrollTo({ top: targetY, behavior: "instant" });
    };
    restore();
    window.requestAnimationFrame(restore);
    window.setTimeout(restore, 50);
  });

  dlg.addEventListener("click", (e) => {
    if (e.target !== dlg) return;
    const rect = dlg.getBoundingClientRect();
    const inside =
      e.clientX >= rect.left &&
      e.clientX <= rect.right &&
      e.clientY >= rect.top &&
      e.clientY <= rect.bottom;
    if (!inside) {
      dlg.close();
    }
  });
});
