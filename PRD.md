# PRD: AmoyDash (Lightweight Self-Hosted Docker Dashboard)

## 1. Overview & Goals
**AmoyDash** is a lightning-fast, lightweight self-hosted management dashboard for Linux/Docker environments, written in **Rust** (Backend) and a clean responsive Web UI. Inspired by modern minimalist dashboards, it is designed for maximum speed, minimal resource footprint (~15MB RAM), and zero bloat.

## 2. Target Users
- Developers and VPS owners who want a fast, direct interface to manage Docker containers, view real-time host stats, and explore files without heavy panels like Portainer or CasaOS.

## 3. Core Features (MVP Scope)
1. **System Resource Monitoring**: Real-time CPU usage, RAM utilization, Disk space breakdown, and Network throughput.
2. **Docker Container Management**:
   - List all containers (Running, Stopped, Restarting).
   - Start, Stop, Restart, and Remove containers.
   - Stream container logs in real-time.
3. **App Store / One-Click Templates**:
   - Install pre-configured docker-compose stacks (e.g., Nginx, Postgres, Redis).
4. **File Manager**:
   - Browse, create, delete, upload, and download files on the host filesystem.
5. **Authentication**:
   - Secure token/session login (JWT or secure cookie) with hashed admin password.

## 4. Tech Stack
- **Backend**: Rust (Axum framework + Tokio async runtime + Bollard Docker client + Rusqlite for config/auth).
- **Frontend**: Single-page responsive HTML/Tailwind CSS/Vanilla JS or lightweight Svelte (served directly from Rust binary for single-binary distribution).
- **Deployment**: Single standalone binary (`amoydash`) or systemd service.
