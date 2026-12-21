#!/usr/bin/env bash
set -euo pipefail

REPO="${AMOYDASH_REPO:-mamoy321/amoydash}"
INSTALL_BIN="/usr/local/bin/amoydash"
HOOK_BIN="/usr/local/bin/amoydash-cli-hook"
SUDOERS_FILE="/etc/sudoers.d/amoydash-backup"
ENV_FILE="/etc/amoydash/amoydash.env"
SERVICE_FILE="/etc/systemd/system/amoydash.service"
DB_FILE="/var/lib/amoydash/amoydash.db"
BACKUP_DIR="/var/backups/amoydash"

if [ "$(id -u)" -ne 0 ]; then
  echo "Error: run this installer as root (curl -fsSL ... | sudo bash)" >&2
  exit 1
fi

has_tty() {
  ( : </dev/tty && : >/dev/tty ) 2>/dev/null
}

is_port_in_use() {
  local p="$1"
  if command -v ss >/dev/null 2>&1; then
    ss -tuln | awk '{print $5}' | grep -Eq "(^|:)${p}\$"
  else
    return 1
  fi
}

find_free_port() {
  local p=8080
  while [ "$p" -lt 9000 ]; do
    if ! is_port_in_use "$p"; then
      echo "$p"
      return 0
    fi
    p=$((p + 1))
  done
  echo "8080"
}

has_compose() {
  docker compose version >/dev/null 2>&1 || command -v docker-compose >/dev/null 2>&1
}

detect_operator_user() {
  local candidate="${AMOYDASH_OPERATOR_USER:-${SUDO_USER:-}}"
  if [ -n "$candidate" ] && [ "$candidate" != "root" ] && id -u "$candidate" >/dev/null 2>&1; then
    if [ "$(id -u "$candidate")" -ne 0 ]; then
      echo "$candidate"
      return 0
    fi
  fi
  if [ -r /etc/passwd ]; then
    candidate="$(awk -F: '$3 >= 1000 && $3 < 65534 && $1 != "nobody" && $7 !~ /(nologin|false)$/ {print $1; exit}' /etc/passwd || true)"
    if [ -n "$candidate" ] && id -u "$candidate" >/dev/null 2>&1; then
      echo "$candidate"
      return 0
    fi
  fi
  echo "ubuntu"
}

ensure_amoydash_identity() {
  if ! id -u amoydash >/dev/null 2>&1; then
    useradd --system --no-create-home --shell /usr/sbin/nologin amoydash
  fi
  if getent group docker >/dev/null 2>&1; then
    usermod -aG docker amoydash
    if [ -n "${SUDO_USER:-}" ] && id -u "$SUDO_USER" >/dev/null 2>&1; then
      usermod -aG docker "$SUDO_USER"
    fi
  fi
  if [ -n "${SUDO_USER:-}" ] && getent group "$SUDO_USER" >/dev/null 2>&1; then
    usermod -aG "$SUDO_USER" amoydash
  fi
  if getent group systemd-journal >/dev/null 2>&1; then
    usermod -aG systemd-journal amoydash
  fi
  if getent group adm >/dev/null 2>&1; then
    usermod -aG adm amoydash
  fi
  mkdir -p /etc/amoydash /var/lib/amoydash "$BACKUP_DIR" /opt/amoydash/stacks /mnt/amoydash
  chown amoydash:amoydash "$BACKUP_DIR"
  chmod 0750 "$BACKUP_DIR"
}

install_docker() {
  if ! command -v docker >/dev/null 2>&1; then
    echo "  Installing Docker Engine + Compose..."
    if command -v apt-get >/dev/null 2>&1; then
      apt-get install -y -qq docker.io >/dev/null 2>&1 || true
      apt-get install -y -qq docker-compose-v2 >/dev/null 2>&1 || apt-get install -y -qq docker-compose >/dev/null 2>&1 || true
    fi
    if ! command -v docker >/dev/null 2>&1 || ! has_compose; then
      curl -fsSL https://get.docker.com | sh >/dev/null
    fi
  elif ! has_compose; then
    echo "  Installing Docker Compose plugin..."
    if command -v apt-get >/dev/null 2>&1; then
      apt-get install -y -qq docker-compose-v2 >/dev/null 2>&1 || apt-get install -y -qq docker-compose >/dev/null 2>&1 || true
    fi
    if ! has_compose; then
      curl -fsSL https://get.docker.com | sh >/dev/null
    fi
  fi

  if command -v systemctl >/dev/null 2>&1 && systemctl list-unit-files docker.service >/dev/null 2>&1; then
    systemctl enable --now docker >/dev/null 2>&1 || true
  fi

  if ! command -v speedtest-cli >/dev/null 2>&1 && command -v apt-get >/dev/null 2>&1; then
    apt-get install -y -qq speedtest-cli >/dev/null 2>&1 || true
  fi
}

setup_tg_bot_api() {
  local tg_dir="/opt/amoydash/stacks/tg-bot-api"
  local tg_id="${AMOYDASH_TG_API_ID:-}"
  local tg_hash="${AMOYDASH_TG_API_HASH:-}"

  if [ -z "$tg_id" ] && [ -z "$tg_hash" ]; then
    if [ -f "${tg_dir}/docker-compose.yml" ] || ! has_tty; then
      return 0
    fi
    echo "" >/dev/tty
    echo "--- Optional: Telegram Local Bot API (2 GB backup uploads) ---" >/dev/tty
    printf "Install Telegram Local Bot API container (2 GB upload)? [y/N]: " >/dev/tty
    local install_tg_local=""
    read -r install_tg_local </dev/tty || install_tg_local=""
    case "$install_tg_local" in
      [yY]|[yY][eE][sS]) ;;
      *)
        echo "  Skipping Telegram Local Bot API (using standard 50 MB Bot API)." >/dev/tty
        return 0
        ;;
    esac
    echo "Get API_ID & API_HASH at https://my.telegram.org (press Enter to skip)." >/dev/tty
    printf "TELEGRAM_API_ID (Enter to skip): " >/dev/tty
    read -r tg_id </dev/tty || tg_id=""
    if [ -z "$tg_id" ]; then
      return 0
    fi
  fi

  if [ -n "$tg_id" ] && [ -z "$tg_hash" ] && has_tty; then
    printf "TELEGRAM_API_HASH: " >/dev/tty
    read -r tg_hash </dev/tty || tg_hash=""
  fi

  if [ -z "$tg_id" ] || [ -z "$tg_hash" ]; then
    echo "  Skipping tg-bot-api setup (both TELEGRAM_API_ID and TELEGRAM_API_HASH are required)." >&2
    return 0
  fi

  if ! printf '%s' "$tg_id" | grep -Eq '^[0-9]+$'; then
    echo "  Skipping tg-bot-api setup: TELEGRAM_API_ID must be numeric." >&2
    return 0
  fi

  if printf '%s' "$tg_hash" | grep -Eq '[[:space:]]'; then
    echo "  Skipping tg-bot-api setup: TELEGRAM_API_HASH cannot contain whitespace." >&2
    return 0
  fi

  mkdir -p "$tg_dir"
  cat >"${tg_dir}/.env" <<EOF
TELEGRAM_API_ID=${tg_id}
TELEGRAM_API_HASH=${tg_hash}
EOF
  chmod 0600 "${tg_dir}/.env"

  cat >"${tg_dir}/docker-compose.yml" <<'EOF'
services:
  tg-bot-api:
    image: aiogram/telegram-bot-api:latest
    container_name: tg-bot-api
    restart: unless-stopped
    ports:
      - "127.0.0.1:8081:8081"
    environment:
      TELEGRAM_API_ID: "${TELEGRAM_API_ID}"
      TELEGRAM_API_HASH: "${TELEGRAM_API_HASH}"
      TELEGRAM_LOCAL: "1"
    volumes:
      - tg_bot_api_data:/var/lib/telegram-bot-api
      - /var/backups/amoydash:/var/backups/amoydash:ro
volumes:
  tg_bot_api_data:
EOF
  chown -R amoydash:amoydash "$tg_dir"

  if has_compose; then
    echo "  Starting Telegram Local Bot API container..."
    if docker compose version >/dev/null 2>&1; then
      ( cd "$tg_dir" && docker compose up -d ) || echo "  Warning: failed to start tg-bot-api stack." >&2
    elif command -v docker-compose >/dev/null 2>&1; then
      ( cd "$tg_dir" && docker-compose up -d ) || echo "  Warning: failed to start tg-bot-api stack." >&2
    fi
  fi
}

build_from_source() {
  local tmp_dir="$1"
  echo "[2/5] Building AmoyDash from source on this server..."
  if command -v apt-get >/dev/null 2>&1; then
    apt-get install -y -qq git build-essential pkg-config >/dev/null
  fi
  if ! command -v cargo >/dev/null 2>&1; then
    curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal >/dev/null
    export PATH="${HOME}/.cargo/bin:${PATH}"
  fi
  git clone --depth 1 "https://github.com/${REPO}.git" "${tmp_dir}/src" >/dev/null
  (
    cd "${tmp_dir}/src"
    cargo build --release
  )
  systemctl stop amoydash >/dev/null 2>&1 || true
  install -m 0755 "${tmp_dir}/src/target/release/amoydash" "$INSTALL_BIN"
}

install_backup_tooling() {
  local tmp_dir="$1"
  if [ -x "$INSTALL_BIN" ] && grep -Fqa "ensure-backup" "$INSTALL_BIN" 2>/dev/null; then
    "$INSTALL_BIN" ensure-backup || true
  fi
  if [ ! -x "$HOOK_BIN" ] && [ -f "${tmp_dir}/src/deploy/amoydash-cli-hook" ]; then
    install -m 0755 -o root -g root "${tmp_dir}/src/deploy/amoydash-cli-hook" "$HOOK_BIN"
  fi
  if [ ! -x "$HOOK_BIN" ]; then
    if curl -fsSL "https://raw.githubusercontent.com/${REPO}/main/deploy/amoydash-cli-hook" -o "${tmp_dir}/amoydash-cli-hook" 2>/dev/null; then
      install -m 0755 -o root -g root "${tmp_dir}/amoydash-cli-hook" "$HOOK_BIN"
    fi
  fi
  if [ ! -f "$SUDOERS_FILE" ]; then
    local tmp_sudoers="${tmp_dir}/amoydash-backup.sudoers"
    printf 'amoydash ALL=(root) NOPASSWD: /usr/local/bin/amoydash-cli-hook\n' > "$tmp_sudoers"
    chmod 0440 "$tmp_sudoers"
    if command -v visudo >/dev/null 2>&1; then
      if visudo -cf "$tmp_sudoers" >/dev/null 2>&1; then
        install -m 0440 -o root -g root "$tmp_sudoers" "$SUDOERS_FILE"
      fi
    else
      install -m 0440 -o root -g root "$tmp_sudoers" "$SUDOERS_FILE"
    fi
  fi
}

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) ASSET="amoydash-linux-x86_64" ;;
  aarch64|arm64) ASSET="amoydash-linux-aarch64" ;;
  *) ASSET="" ;;
esac

echo "[1/5] Installing system dependencies (curl, rclone, fuse3, docker)..."
if command -v apt-get >/dev/null 2>&1; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y -qq curl ca-certificates rclone fuse3 >/dev/null
fi
install_docker
ensure_amoydash_identity
setup_tg_bot_api

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

BUILT_FROM_SOURCE=0
if [ "${AMOYDASH_BUILD:-}" = "source" ] || [ -z "$ASSET" ]; then
  build_from_source "$TMP_DIR"
  echo "[3/5] Source build completed."
  BUILT_FROM_SOURCE=1
else
  BASE_URL="https://github.com/${REPO}/releases/latest/download"
  echo "[2/5] Downloading ${ASSET} from ${REPO}..."
  if curl -fsSL "${BASE_URL}/${ASSET}" -o "${TMP_DIR}/${ASSET}" && curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"; then
    echo "[3/5] Verifying SHA256 checksum..."
    (
      cd "$TMP_DIR"
      grep " ${ASSET}\$" SHA256SUMS.txt | sha256sum -c -
    )
    systemctl stop amoydash >/dev/null 2>&1 || true
    install -m 0755 "${TMP_DIR}/${ASSET}" "$INSTALL_BIN"
  else
    echo "  Release binary not available yet, falling back to source build..."
    build_from_source "$TMP_DIR"
    echo "[3/5] Source build completed."
    BUILT_FROM_SOURCE=1
  fi
fi

echo "[4/5] Configuring user, directories, backup hook, and credentials..."
ensure_amoydash_identity
install_backup_tooling "$TMP_DIR"

DEFAULT_OP_USER="$(detect_operator_user)"
DO_CONFIGURE=0
PW_WAS_CUSTOM=0
if [ ! -s "$ENV_FILE" ]; then
  DO_CONFIGURE=1
elif has_tty; then
  printf "Existing config found. Reconfigure port/username/password? [y/N]: " >/dev/tty
  read -r RECONF_ANS </dev/tty || RECONF_ANS=""
  if [ "$RECONF_ANS" = "y" ] || [ "$RECONF_ANS" = "Y" ]; then
    DO_CONFIGURE=1
    rm -f "$DB_FILE" "${DB_FILE}-wal" "${DB_FILE}-shm"
  fi
fi

if [ "$DO_CONFIGURE" -eq 1 ]; then
  DEFAULT_PORT="$(find_free_port)"
  CHOSEN_PORT="$DEFAULT_PORT"
  CHOSEN_HOST="127.0.0.1"
  COOKIE_SECURE="true"
  ADMIN_USER="${AMOYDASH_ADMIN_USER:-admin}"
  ADMIN_PW="${AMOYDASH_ADMIN_PASSWORD:-}"
  OP_USER="$DEFAULT_OP_USER"

  if [ -n "${AMOYDASH_BIND:-}" ]; then
    CHOSEN_HOST="${AMOYDASH_BIND%:*}"
    CHOSEN_PORT="${AMOYDASH_BIND##*:}"
  elif has_tty; then
    echo "" >/dev/tty
    echo "--- AmoyDash Setup ---" >/dev/tty
    while true; do
      printf "Port [%s]: " "$DEFAULT_PORT" >/dev/tty
      read -r INPUT_PORT </dev/tty || INPUT_PORT=""
      INPUT_PORT="${INPUT_PORT:-$DEFAULT_PORT}"
      if ! echo "$INPUT_PORT" | grep -Eq '^[0-9]+$' || [ "$INPUT_PORT" -lt 1024 ] || [ "$INPUT_PORT" -gt 65535 ]; then
        echo "  Enter a valid port between 1024 and 65535." >/dev/tty
      elif is_port_in_use "$INPUT_PORT"; then
        echo "  Port ${INPUT_PORT} is already in use on this VPS. Pick another port." >/dev/tty
      else
        CHOSEN_PORT="$INPUT_PORT"
        break
      fi
    done

    printf "Bind Mode (1 = 127.0.0.1 SSH Tunnel/Domain HTTPS, 2 = 0.0.0.0 Public IP HTTP) [1]: " >/dev/tty
    read -r INPUT_MODE </dev/tty || INPUT_MODE=""
    if [ "$INPUT_MODE" = "2" ]; then
      CHOSEN_HOST="0.0.0.0"
      COOKIE_SECURE="false"
    fi

    printf "Admin Username [%s]: " "$ADMIN_USER" >/dev/tty
    read -r INPUT_USER </dev/tty || INPUT_USER=""
    if [ -n "$INPUT_USER" ]; then
      ADMIN_USER="$INPUT_USER"
    fi

    while true; do
      printf "Admin Password (min 8 chars, press Enter to auto-generate): " >/dev/tty
      read -r -s INPUT_PW </dev/tty || INPUT_PW=""
      echo "" >/dev/tty
      if [ -z "$INPUT_PW" ]; then
        ADMIN_PW="$(od -An -N12 -tx1 /dev/urandom | tr -d ' \n')"
        break
      elif [ "${#INPUT_PW}" -ge 8 ]; then
        ADMIN_PW="$INPUT_PW"
        PW_WAS_CUSTOM=1
        break
      else
        echo "  Password must be at least 8 characters." >/dev/tty
      fi
    done

    while true; do
      printf "Linux Operator User for CLI backups [%s]: " "$DEFAULT_OP_USER" >/dev/tty
      read -r INPUT_OP_USER </dev/tty || INPUT_OP_USER=""
      OP_USER="${INPUT_OP_USER:-$DEFAULT_OP_USER}"
      if [ "$OP_USER" != "root" ] && printf '%s' "$OP_USER" | grep -Eq '^[a-z_][a-z0-9_-]*\$?$'; then
        break
      fi
      echo "  Enter a valid non-root Linux username." >/dev/tty
    done
  fi

  if [ -z "$ADMIN_PW" ]; then
    ADMIN_PW="$(od -An -N12 -tx1 /dev/urandom | tr -d ' \n')"
  fi

  cat >"$ENV_FILE" <<EOF
AMOYDASH_BIND=${CHOSEN_HOST}:${CHOSEN_PORT}
AMOYDASH_COOKIE_SECURE=${COOKIE_SECURE}
AMOYDASH_DB_PATH=${DB_FILE}
AMOYDASH_STACKS_DIR=/opt/amoydash/stacks
AMOYDASH_MOUNTS_DIR=/mnt/amoydash
AMOYDASH_BACKUP_DIR=${BACKUP_DIR}
AMOYDASH_OPERATOR_USER=${OP_USER}
AMOYDASH_FILE_ROOTS=/opt,/home,/var/lib/docker/volumes,/mnt/amoydash
AMOYDASH_ADMIN_USER=${ADMIN_USER}
AMOYDASH_ADMIN_PASSWORD=${ADMIN_PW}
RUST_LOG=amoydash=info,tower_http=info
EOF
  chmod 0600 "$ENV_FILE"
else
  if ! grep -q '^AMOYDASH_BACKUP_DIR=' "$ENV_FILE"; then
    printf 'AMOYDASH_BACKUP_DIR=%s\n' "$BACKUP_DIR" >> "$ENV_FILE"
  fi
  if ! grep -q '^AMOYDASH_OPERATOR_USER=' "$ENV_FILE"; then
    printf 'AMOYDASH_OPERATOR_USER=%s\n' "$DEFAULT_OP_USER" >> "$ENV_FILE"
  fi
fi

mkdir -p /etc/amoydash
chown -R amoydash:amoydash /etc/amoydash /var/lib/amoydash "$BACKUP_DIR" /opt/amoydash /mnt/amoydash
chmod 0750 /etc/amoydash /var/lib/amoydash "$BACKUP_DIR"
if [ -f "$ENV_FILE" ]; then
  chmod 0600 "$ENV_FILE"
fi

ACTIVE_BIND="$(grep '^AMOYDASH_BIND=' "$ENV_FILE" | cut -d= -f2- || echo "127.0.0.1:8080")"
ACTIVE_USER="$(grep '^AMOYDASH_ADMIN_USER=' "$ENV_FILE" | cut -d= -f2- || echo "admin")"
ACTIVE_PASS="$(grep '^AMOYDASH_ADMIN_PASSWORD=' "$ENV_FILE" | cut -d= -f2- || echo "(set in database)")"
ACTIVE_PORT="${ACTIVE_BIND##*:}"
ACTIVE_HOST="${ACTIVE_BIND%:*}"

if [ "$PW_WAS_CUSTOM" -eq 1 ]; then
  DISPLAY_PASS="(hidden - using the password you entered)"
else
  DISPLAY_PASS="$ACTIVE_PASS"
fi

echo "[5/5] Enabling systemd service..."
cat >"$SERVICE_FILE" <<'EOF'
[Unit]
Description=AmoyDash Lightweight Docker Dashboard
After=network-online.target docker.service
Wants=network-online.target

[Service]
Type=simple
User=amoydash
Group=amoydash
Environment=AMOYDASH_BACKUP_DIR=/var/backups/amoydash
EnvironmentFile=/etc/amoydash/amoydash.env
Environment=PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin:/snap/bin
ExecStart=/usr/local/bin/amoydash
Restart=on-failure
RestartSec=5
PrivateTmp=true
ProtectSystem=full
ReadWritePaths=/var/lib/amoydash /var/backups/amoydash -/etc/amoydash -/opt -/home -/var/lib/docker/volumes -/mnt/amoydash

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable amoydash >/dev/null
systemctl restart amoydash

HEALTH_OK=0
for _ in 1 2 3 4 5; do
  if curl -fsS "http://127.0.0.1:${ACTIVE_PORT}/api/health" >/dev/null 2>&1; then
    HEALTH_OK=1
    break
  fi
  sleep 1
done

SERVICE_STATE="$(systemctl is-active amoydash || true)"
DOCKER_STATE="missing"
if command -v docker >/dev/null 2>&1 && has_compose; then
  DOCKER_STATE="ready"
fi

if [ "$HEALTH_OK" -ne 1 ]; then
  echo "" >&2
  echo "Warning: AmoyDash did not respond on port ${ACTIVE_PORT}. Recent logs:" >&2
  journalctl -u amoydash -n 20 --no-pager >&2 || true
  exit 1
fi

echo ""
echo "=================================================="
echo " AmoyDash Installation Complete"
echo "--------------------------------------------------"
echo " Service Status : ${SERVICE_STATE} (healthy)"
echo " Docker Compose : ${DOCKER_STATE}"
if [ "$BUILT_FROM_SOURCE" -eq 1 ]; then
  echo " Install Mode   : built from source"
fi
echo " Bind Address   : http://${ACTIVE_BIND} (Port ${ACTIVE_PORT})"
echo " Admin Username : ${ACTIVE_USER}"
echo " Admin Password : ${DISPLAY_PASS}"
echo " Backup Dir     : ${BACKUP_DIR}"
echo " Config File    : ${ENV_FILE}"
echo "--------------------------------------------------"
if [ "$ACTIVE_HOST" = "0.0.0.0" ]; then
  echo " Direct Browser URL: http://<VPS_PUBLIC_IP>:${ACTIVE_PORT}"
else
  echo " Access via SSH Tunnel from your laptop:"
  echo "   ssh -L ${ACTIVE_PORT}:127.0.0.1:${ACTIVE_PORT} ubuntu@<VPS_IP>"
  echo "   Then open: http://127.0.0.1:${ACTIVE_PORT}"
fi
echo "=================================================="
