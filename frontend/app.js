const state = {
  view: "dashboard",
  signedIn: false,
  username: "admin",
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
  },
  prevNet: null,
  appearance: {
    theme: "dark",
    wallpaper_mode: "preset",
    wallpaper_preset: "cosmic",
    wallpaper_url: null,
    blur: 18,
  },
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
    files: document.getElementById("view-files"),
  },
  clockTime: document.getElementById("clock-time"),
  clockSec: document.getElementById("clock-sec"),
  widgetDate: document.getElementById("widget-date"),
  widgetUptime: document.getElementById("widget-uptime"),
  widgetHost: document.getElementById("widget-host"),
  widgetUser: document.getElementById("widget-user"),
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
  procDetailBars: document.getElementById("proc-detail-bars"),
  containersTbody: document.getElementById("containers-tbody"),
  processesTbody: document.getElementById("processes-tbody"),
  refreshContainersBtn: document.getElementById("refresh-containers-btn"),
  logPanel: document.getElementById("log-panel"),
  logTitle: document.getElementById("log-title"),
  logTailInput: document.getElementById("log-tail-input"),
  logCloseBtn: document.getElementById("log-close-btn"),
  logOutput: document.getElementById("log-output"),
  appsSearch: document.getElementById("apps-search"),
  appsCategories: document.getElementById("apps-categories"),
  appsList: document.getElementById("apps-list"),
  stacksList: document.getElementById("stacks-list"),
  refreshAppsBtn: document.getElementById("refresh-apps-btn"),
  openCustomAppBtn: document.getElementById("open-custom-app-btn"),
  filesPathForm: document.getElementById("files-path-form"),
  filesPathInput: document.getElementById("files-path-input"),
  filesTbody: document.getElementById("files-tbody"),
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
  prefTheme: document.getElementById("pref-theme"),
  prefPreset: document.getElementById("pref-preset"),
  prefBlur: document.getElementById("pref-blur"),
  prefBlurVal: document.getElementById("pref-blur-val"),
  avatarUploadInput: document.getElementById("avatar-upload-input"),
  wallpaperUploadInput: document.getElementById("wallpaper-upload-input"),
  appearanceError: document.getElementById("appearance-error"),
  passwordForm: document.getElementById("password-form"),
  pwCurrent: document.getElementById("pw-current"),
  pwNew: document.getElementById("pw-new"),
  passwordError: document.getElementById("password-error"),
};

const APP_BADGES = {
  nginx: { bg: "#009639", label: "NX" },
  "nginx-proxy-manager": { bg: "#f15b2a", label: "PM" },
  caddy: { bg: "#1f88c0", label: "CD" },
  postgres: { bg: "#336791", label: "PG" },
  redis: { bg: "#dc382d", label: "RD" },
  mariadb: { bg: "#003545", label: "DB" },
  mongodb: { bg: "#13aa52", label: "MG" },
  adminer: { bg: "#34567c", label: "AD" },
  "uptime-kuma": { bg: "#5cdd8b", label: "UK" },
  dozzle: { bg: "#0284c7", label: "DZ" },
  beszel: { bg: "#0f766e", label: "BZ" },
  n8n: { bg: "#ea4b71", label: "N8" },
  gitea: { bg: "#609926", label: "GT" },
  "code-server": { bg: "#007acc", label: "VS" },
  filebrowser: { bg: "#2979ff", label: "FB" },
  nextcloud: { bg: "#0082c9", label: "NC" },
  jellyfin: { bg: "#7b4397", label: "JF" },
  vaultwarden: { bg: "#175ddc", label: "VW" },
  "adguard-home": { bg: "#67b279", label: "AG" },
  "wireguard-easy": { bg: "#88171a", label: "WG" },
};

function makeAppLogoSvg(idOrName) {
  const key = String(idOrName || "").toLowerCase().replace(/^amoydash-/, "");
  const matchedKey = Object.keys(APP_BADGES).find((k) => key.includes(k));
  const badge = matchedKey
    ? APP_BADGES[matchedKey]
    : { bg: "#60a5fa", label: key.slice(0, 2).toUpperCase() || "DK" };
  return `<svg viewBox="0 0 42 42" width="42" height="42" aria-hidden="true"><defs><linearGradient id="g-${badge.label}" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#ffffff" stop-opacity="0.45"/><stop offset="45%" stop-color="${badge.bg}" stop-opacity="0.52"/><stop offset="100%" stop-color="${badge.bg}" stop-opacity="0.88"/></linearGradient></defs><rect x="2" y="2" width="38" height="38" rx="12" fill="url(#g-${badge.label})" stroke="rgba(255,255,255,0.62)" stroke-width="1.2"/><text x="21" y="26" text-anchor="middle" fill="#ffffff" font-family="ui-monospace,monospace" font-size="13" font-weight="700">${badge.label}</text></svg>`;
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

async function apiJson(url, options = {}) {
  const res = await fetch(url, {
    credentials: "same-origin",
    ...options,
  });
  let payload = null;
  try {
    payload = await res.json();
  } catch {
    payload = null;
  }
  if (!res.ok) {
    const errMsg = payload && payload.error ? payload.error : `Request failed (${res.status})`;
    if (res.status === 401 && url !== "/api/login") {
      setSignedIn(false);
    }
    throw new Error(errMsg);
  }
  return payload;
}

const VALID_PRESETS = new Set(["cosmic", "aurora", "obsidian", "arctic"]);

function applyAppearance(pref) {
  state.appearance = { ...state.appearance, ...pref };
  const root = document.documentElement;
  root.dataset.theme = state.appearance.theme === "light" ? "light" : "dark";
  const preset = VALID_PRESETS.has(state.appearance.wallpaper_preset)
    ? state.appearance.wallpaper_preset
    : "cosmic";
  const blurVal = Math.min(32, Math.max(0, Number(state.appearance.blur) || 0));
  root.style.setProperty("--glass-blur", `${blurVal}px`);

  if (state.appearance.wallpaper_mode === "custom" && state.appearance.wallpaper_url) {
    root.dataset.wallpaper = "custom";
    els.wallpaperLayer.style.backgroundImage = `url("${state.appearance.wallpaper_url}?t=${Date.now()}")`;
  } else {
    root.dataset.wallpaper = preset;
    els.wallpaperLayer.style.backgroundImage = "";
  }

  if (state.appearance.avatar_url) {
    els.loginAvatarImg.src = `${state.appearance.avatar_url}?t=${Date.now()}`;
    els.loginAvatarImg.classList.remove("is-hidden");
    els.loginAvatarSvg.classList.add("is-hidden");
  } else {
    els.loginAvatarImg.classList.add("is-hidden");
    els.loginAvatarSvg.classList.remove("is-hidden");
  }

  els.prefTheme.value = root.dataset.theme;
  els.prefPreset.value = preset;
  els.prefBlur.value = String(blurVal);
  els.prefBlurVal.textContent = `${blurVal}px`;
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
  series.forEach((s, idx) => {
    const data = s.data.slice(-cap);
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
  svgEl.innerHTML = `<defs>${defs}</defs>${grid}${body}`;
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
  const rateAxis = (v) => `${formatBytes(v)}/s`;

  renderChart(els.dashCpuChart, [{ data: h.cpu, tone: "a" }], { max: 100, capacity: 30 });
  renderChart(els.dashNetChart, [{ data: h.rx, tone: "a" }, { data: h.tx, tone: "b" }], { max: netMax(30), capacity: 30 });
  renderChart(els.dashRamChart, [{ data: h.ram, tone: "c" }], { max: 100, capacity: 30 });
  renderRing(els.dashRamRing, l.ram, "c");

  renderChart(els.cpuDetailChart, [{ data: h.cpu, tone: "a" }], { max: 100, capacity: 60, axis: pctAxis, axisWidth: 44 });
  renderChart(els.ramDetailChart, [{ data: h.ram, tone: "c" }], { max: 100, capacity: 60, axis: pctAxis, axisWidth: 44 });
  renderChart(els.netDetailChart, [{ data: h.rx, tone: "a" }, { data: h.tx, tone: "b" }], { max: netMax(60), capacity: 60, axis: rateAxis, axisWidth: 76 });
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
    switchView("dashboard");
  } else {
    stopLogStream();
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
  } else if (viewName === "processes") {
    loadContainersAndLauncher();
    loadProcesses();
  } else if (viewName === "apps") {
    loadApps();
    loadStacks();
  } else if (viewName === "files") {
    loadFileLocations().then((firstRoot) => {
      loadFiles(state.currentPath || firstRoot || "");
    });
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
  renderBars(els.procDetailBars, procBarItems(8), "Process list needs a Linux host (/proc)");
  if (state.processes.length === 0) {
    els.processesTbody.innerHTML = '<tr><td colspan="4" class="state-cell">Host /proc process list available on Linux VPS.</td></tr>';
    return;
  }
  els.processesTbody.innerHTML = "";
  state.processes.forEach((p) => {
    const tr = document.createElement("tr");
    tr.innerHTML = `<td class="mono">${p.pid}</td><td class="mono"></td><td></td><td class="mono">${formatBytes(p.memory_kb * 1024)}</td>`;
    tr.children[1].textContent = p.name;
    tr.children[2].textContent = p.state;
    els.processesTbody.appendChild(tr);
  });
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

  const staticTiles = [
    { name: "App Store", meta: "Catalog", icon: makeSystemTileSvg("store"), onClick: () => switchView("apps") },
    { name: "File Manager", meta: "Host FS", icon: makeSystemTileSvg("files"), onClick: () => switchView("files") },
    { name: "Custom App", meta: "Compose / Form", icon: makeSystemTileSvg("custom"), onClick: openCustomModal },
  ];

  staticTiles.forEach((tile) => {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "folder-tile";
    btn.innerHTML = `<span class="folder-logo">${tile.icon}</span><span class="folder-name"></span><span class="folder-meta mono"></span>`;
    btn.querySelector(".folder-name").textContent = tile.name;
    btn.querySelector(".folder-meta").textContent = tile.meta;
    btn.addEventListener("click", tile.onClick);
    els.launcherGrid.appendChild(btn);
  });

  state.containers.forEach((c) => {
    const wrap = document.createElement("div");
    wrap.className = "folder-tile";
    wrap.tabIndex = 0;
    wrap.setAttribute("role", "button");

    const port = extractFirstPublicPort(c.ports);
    const displayName = (c.name || c.id).replace(/^amoydash-/, "");
    wrap.innerHTML = `
      <span class="status-dot ${(c.state || "").toLowerCase()}" title="${c.state || "unknown"}"></span>
      <button type="button" class="tile-menu-btn" aria-label="Manage ${displayName}">&#8942;</button>
      <span class="folder-logo">${makeAppLogoSvg(displayName || c.image)}</span>
      <span class="folder-name"></span>
      <span class="folder-meta mono"></span>
    `;
    wrap.querySelector(".folder-name").textContent = displayName;
    wrap.querySelector(".folder-meta").textContent = port ? `:${port}` : c.state || "stopped";

    wrap.addEventListener("click", (e) => {
      if (e.target.closest(".tile-menu-btn")) return;
      if (port) {
        window.open(`${window.location.protocol}//${window.location.hostname}:${port}`, "_blank", "noopener");
      } else {
        switchView("processes");
      }
    });

    wrap.querySelector(".tile-menu-btn").addEventListener("click", () => {
      switchView("processes");
      openLogStream(c.id, displayName);
    });

    els.launcherGrid.appendChild(wrap);
  });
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
  if (state.containers.length === 0) {
    els.containersTbody.innerHTML = '<tr><td colspan="5" class="state-cell">No Docker containers detected.</td></tr>';
    return;
  }
  els.containersTbody.innerHTML = "";
  state.containers.forEach((c) => {
    const tr = document.createElement("tr");
    const nameTd = document.createElement("td");
    nameTd.className = "mono";
    nameTd.textContent = c.name || c.id;

    const imageTd = document.createElement("td");
    imageTd.className = "mono";
    imageTd.textContent = c.image;

    const stateTd = document.createElement("td");
    stateTd.textContent = c.state || "unknown";

    const portsTd = document.createElement("td");
    portsTd.className = "mono";
    portsTd.textContent = Array.isArray(c.ports) && c.ports.length ? c.ports.join(", ") : "-";

    const actTd = document.createElement("td");
    const row = document.createElement("div");
    row.className = "btn-row";
    [
      { label: "Start", action: "start", cls: "glass-btn btn-sm" },
      { label: "Stop", action: "stop", cls: "glass-btn btn-sm" },
      { label: "Restart", action: "restart", cls: "glass-btn btn-sm" },
      { label: "Logs", action: "logs", cls: "glass-btn btn-sm" },
      { label: "Remove", action: "remove", cls: "glass-btn btn-sm btn-danger" },
    ].forEach(({ label, action, cls }) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = cls;
      btn.textContent = label;
      btn.addEventListener("click", () => handleContainerAction(c.id, c.name || c.id, action));
      row.appendChild(btn);
    });
    actTd.appendChild(row);
    tr.append(nameTd, imageTd, stateTd, portsTd, actTd);
    els.containersTbody.appendChild(tr);
  });
}

async function handleContainerAction(id, name, action) {
  if (action === "logs") {
    openLogStream(id, name);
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
        <span class="folder-logo">${makeAppLogoSvg(app.id)}</span>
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
    card.querySelector("h3").textContent = app.name;
    card.querySelector("p").textContent = app.description;
    card.querySelector(".brand-meta").textContent = app.category || "Stack";
    card.querySelector("button").addEventListener("click", () => openInstallModal(app.id));
    els.appsList.appendChild(card);
  });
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

async function loadStacks() {
  try {
    const stacks = await apiJson("/api/stacks");
    state.stacks = Array.isArray(stacks) ? stacks : [];
    if (state.stacks.length === 0) {
      els.stacksList.innerHTML = '<p class="state-cell">No managed stacks installed yet.</p>';
      return;
    }
    els.stacksList.innerHTML = "";
    state.stacks.forEach((s) => {
      const row = document.createElement("div");
      row.className = "glass-tile stack-row";
      row.innerHTML = `
        <div>
          <strong class="mono"></strong>
          <div class="brand-meta mono"></div>
        </div>
        <button type="button" class="glass-btn btn-danger btn-sm">Uninstall</button>
      `;
      row.querySelector("strong").textContent = s.name;
      row.querySelector(".brand-meta").textContent = s.path;
      row.querySelector("button").addEventListener("click", async () => {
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
  } catch {}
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

async function loadFiles(targetPath = "", recordHistory = true) {
  els.filesTbody.innerHTML = '<tr><td colspan="5" class="state-cell">Loading directory...</td></tr>';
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
    updateFileNavButtons();
    if (!Array.isArray(entries) || entries.length === 0) {
      els.filesTbody.innerHTML = '<tr><td colspan="5" class="state-cell">Directory is empty.</td></tr>';
      return;
    }
    els.filesTbody.innerHTML = "";
    entries.forEach((entry) => {
      const tr = document.createElement("tr");
      const fullPath = joinPath(state.currentPath, entry.name);

      const nameTd = document.createElement("td");
      nameTd.className = "mono";
      if (entry.type === "directory" && state.currentPath) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "file-link mono";
        btn.textContent = `${entry.name}/`;
        btn.addEventListener("click", () => loadFiles(fullPath));
        nameTd.appendChild(btn);
      } else {
        nameTd.textContent = entry.name;
      }

      const typeTd = document.createElement("td");
      typeTd.textContent = entry.type;

      const sizeTd = document.createElement("td");
      sizeTd.className = "mono";
      sizeTd.textContent = entry.type === "directory" ? "-" : formatBytes(entry.size);

      const modTd = document.createElement("td");
      modTd.className = "mono";
      modTd.textContent = formatTime(entry.modified);

      const actTd = document.createElement("td");
      const row = document.createElement("div");
      row.className = "btn-row";

      if (entry.type === "file" && state.currentPath) {
        const editBtn = document.createElement("button");
        editBtn.type = "button";
        editBtn.className = "glass-btn btn-sm";
        editBtn.textContent = "Edit";
        editBtn.addEventListener("click", () => openFileEditor(fullPath, entry.name));
        row.appendChild(editBtn);

        const dl = document.createElement("a");
        dl.className = "glass-btn btn-sm";
        dl.href = `/api/files/download?path=${encodeURIComponent(fullPath)}`;
        dl.textContent = "Download";
        row.appendChild(dl);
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
        row.appendChild(renBtn);

        const delBtn = document.createElement("button");
        delBtn.type = "button";
        delBtn.className = "glass-btn btn-sm btn-danger";
        delBtn.textContent = "Delete";
        delBtn.addEventListener("click", async () => {
          try {
            await apiJson(`/api/files?path=${encodeURIComponent(fullPath)}`, { method: "DELETE" });
            showBanner(`Deleted ${entry.name}`);
            loadFiles(state.currentPath);
          } catch (err) {
            showBanner(err.message, "error");
          }
        });
        row.appendChild(delBtn);
      }

      actTd.appendChild(row);
      tr.append(nameTd, typeTd, sizeTd, modTd, actTd);
      els.filesTbody.appendChild(tr);
    });
  } catch (err) {
    els.filesTbody.innerHTML = `<tr><td colspan="5" class="state-cell">${err.message}</td></tr>`;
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
  }
}

els.sidebarToggle.addEventListener("click", () => {
  const collapsed = els.sidebar.classList.toggle("is-collapsed");
  els.sidebarToggle.setAttribute("aria-expanded", String(!collapsed));
});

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
});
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

els.openAppearanceBtn.addEventListener("click", () => {
  collapseSidebar();
  els.appearanceError.classList.add("is-hidden");
  els.passwordError.classList.add("is-hidden");
  els.avatarUploadInput.value = "";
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

els.appearanceForm.addEventListener("submit", async (e) => {
  e.preventDefault();
  els.appearanceError.classList.add("is-hidden");
  try {
    const avatarFile = els.avatarUploadInput.files && els.avatarUploadInput.files[0];
    if (avatarFile) {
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
        theme: els.prefTheme.value,
        wallpaper_mode: wallpaperMode,
        wallpaper_preset: els.prefPreset.value,
        blur: Number(els.prefBlur.value),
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
