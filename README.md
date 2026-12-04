# AmoyDash

Lightweight, single-binary self-hosted Linux and Docker management dashboard written in Rust (`axum`, `tokio`, `bollard`, `rusqlite`, `argon2`) with a responsive Liquid Glass UI.

## One-Click Install (Ubuntu / Debian VPS)

```bash
curl -fsSL https://raw.githubusercontent.com/mamoy321/amoydash/main/deploy/install.sh | sudo bash
```

To bind directly to a public/LAN port during install (recommended to place behind Caddy/Nginx TLS in production):

```bash
curl -fsSL https://raw.githubusercontent.com/mamoy321/amoydash/main/deploy/install.sh | sudo AMOYDASH_BIND=0.0.0.0:8080 bash
```

The installer verifies the SHA256 binary checksum, installs `rclone` + `fuse3` for Cloud Mounts, creates the `amoydash` system service, and generates a strong random admin password saved in `/etc/amoydash/amoydash.env`.

## Features

- **Real-Time Host Telemetry:** CPU, RAM, Disk, Network RX/TX throughput, Uptime, Load Average, and top Linux processes with smooth SVG charts.
- **Full Docker Control:** Manage all containers on the VPS (`start`, `stop`, `restart`, `remove`, and bounded live log streaming) via `/var/run/docker.sock`.
- **App Store & Custom Apps:** 20 embedded Docker Compose templates with pre-install customization, plus Custom Container Form and raw Compose YAML deployment.
- **File Manager & Cloud Mounts:** Host directory browser (upload up to 100 MB, download, inline text editor, rename, mkdir, delete) and `rclone` FUSE mounts for Google Drive, OneDrive, Dropbox, S3 / Cloudflare R2, WebDAV, and SFTP.
- **Liquid Glass UI:** Customizable wallpaper presets, custom wallpaper & login profile photo upload, adjustable glass blur, and in-app admin password rotation.

## Build from Source

```bash
cargo test
cargo build --release
```

## Reverse Proxy (Caddy TLS)

```caddyfile
dash.example.com {
    reverse_proxy 127.0.0.1:8080
}
```
