#!/usr/bin/env bash
set -euo pipefail

REPO="${AMOYDASH_REPO:-mamoy321/amoydash}"
BIND_ADDR="${AMOYDASH_BIND:-127.0.0.1:8080}"
INSTALL_BIN="/usr/local/bin/amoydash"
ENV_FILE="/etc/amoydash/amoydash.env"
SERVICE_FILE="/etc/systemd/system/amoydash.service"

if [ "$(id -u)" -ne 0 ]; then
  echo "Error: run this installer as root (curl -fsSL ... | sudo bash)" >&2
  exit 1
fi

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64|amd64) ASSET="amoydash-linux-x86_64" ;;
  aarch64|arm64) ASSET="amoydash-linux-aarch64" ;;
  *)
    echo "Error: unsupported architecture: $ARCH" >&2
    exit 1
    ;;
esac

echo "[1/5] Installing system dependencies (curl, rclone, fuse3)..."
if command -v apt-get >/dev/null 2>&1; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y -qq curl ca-certificates rclone fuse3 >/dev/null
fi

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

BASE_URL="https://github.com/${REPO}/releases/latest/download"
echo "[2/5] Downloading ${ASSET} from ${REPO}..."
curl -fL "${BASE_URL}/${ASSET}" -o "${TMP_DIR}/${ASSET}"
curl -fL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"

echo "[3/5] Verifying SHA256 checksum..."
(
  cd "$TMP_DIR"
  grep " ${ASSET}\$" SHA256SUMS.txt | sha256sum -c -
)

install -m 0755 "${TMP_DIR}/${ASSET}" "$INSTALL_BIN"

echo "[4/5] Configuring user, directories, and credentials..."
if ! id -u amoydash >/dev/null 2>&1; then
  useradd --system --no-create-home --shell /usr/sbin/nologin amoydash
fi
if getent group docker >/dev/null 2>&1; then
  usermod -aG docker amoydash
fi

mkdir -p /etc/amoydash /var/lib/amoydash /opt/amoydash/stacks /mnt/amoydash
chown -R amoydash:amoydash /var/lib/amoydash /opt/amoydash /mnt/amoydash
chmod 0750 /var/lib/amoydash

GENERATED_PW=""
if [ ! -f "$ENV_FILE" ]; then
  ADMIN_USER="${AMOYDASH_ADMIN_USER:-admin}"
  if [ -n "${AMOYDASH_ADMIN_PASSWORD:-}" ]; then
    ADMIN_PW="$AMOYDASH_ADMIN_PASSWORD"
  else
    ADMIN_PW="$(tr -dc 'A-Za-z0-9' </dev/urandom | head -c 20)"
    GENERATED_PW="$ADMIN_PW"
  fi
  cat >"$ENV_FILE" <<EOF
AMOYDASH_BIND=${BIND_ADDR}
AMOYDASH_DB_PATH=/var/lib/amoydash/amoydash.db
AMOYDASH_STACKS_DIR=/opt/amoydash/stacks
AMOYDASH_MOUNTS_DIR=/mnt/amoydash
AMOYDASH_FILE_ROOTS=/opt,/home,/var/lib/docker/volumes,/mnt/amoydash
AMOYDASH_ADMIN_USER=${ADMIN_USER}
AMOYDASH_ADMIN_PASSWORD=${ADMIN_PW}
RUST_LOG=amoydash=info,tower_http=info
EOF
  chmod 0600 "$ENV_FILE"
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
SupplementaryGroups=docker
EnvironmentFile=/etc/amoydash/amoydash.env
ExecStart=/usr/local/bin/amoydash
Restart=on-failure
RestartSec=5
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=full
ReadWritePaths=/var/lib/amoydash /opt /home /var/lib/docker/volumes /mnt/amoydash

[Install]
WantedBy=multi-user.target
EOF

systemctl daemon-reload
systemctl enable --now amoydash

echo ""
echo "=========================================="
echo " AmoyDash installed and running!"
echo " Listening on: http://${BIND_ADDR}"
if [ -n "$GENERATED_PW" ]; then
  echo " Admin User  : admin"
  echo " Admin Pass  : ${GENERATED_PW}"
  echo " (Saved in ${ENV_FILE}; change anytime in Settings)"
fi
echo "=========================================="
