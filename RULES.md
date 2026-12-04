# AmoyDash RULES.md

## Purpose
AmoyDash is a secure, high-performance Docker and system monitoring dashboard built with Rust.

## Language & Stack
- **Core implementation language: Rust** (mandatory).
- **Web framework**: Axum (`axum`, `tokio`).
- **Docker integration**: `bollard` crate.
- **Database/Config**: `rusqlite` (light, embedded, perfect for single-binary).

## Design & Architecture
- **Single-binary target**: No separate frontend server. Serve HTML directly from the Rust binary for easy deployment.
- **API-first design**: Expose JSON REST API, frontend is thin layer.
- **Security-first**: Default bind to localhost. No public exposure of raw Docker socket. Authentication required for any mutative API (create, delete, restart).

## Core API Surface
- `GET /api/health` → health check.
- `GET /api/stats` → system stats (CPU, RAM, disk, network).
- `GET /api/containers` → list containers.
- `POST /api/containers/{id}/start|stop|restart|remove`
- `GET /api/containers/{id}/logs`
- `GET /api/apps` / `POST /api/apps/install` (compose stacks)
- `GET|POST|DELETE /api/files?path=...`
- Auth endpoints: `/api/login`, `/api/logout`

## Development Rules
- All mutable operations must require auth.
- File path handling must block `../` traversal (path sanitization mandatory).
- Logs and container actions must validate container existence before acting.
- Respect Docker rate limits — stream logs with bounded output.
- Performance: keep binary lean — no unnecessary dependencies.

## Testing Strategy
- Unit tests for stats parsing, file path sanitizer, auth handler, container CRUD.
- Integration test against real Docker daemon (optionally mocked via Docker test container).

## Deployment
- Build with `cargo build --release`.
- Run via systemd or similar supervisor.
- Must expose `/api/health` for status checks.

## Constraints
- No mimimal GUI bloat — focus on REST API ergonomics and single-page UI.
- Must not require Docker-in-Docker (DinD); use host Docker socket via bollard.
- Do not store plain-text credentials; use Argon2 or similar hashing.

## Resolved Decisions
- **Rust is the backend language**. Confirmed.
- Frontend is served by the same Rust binary over a single TCP port.
- Configuration file is optional; defaults to `/etc/amoydash/` or `~/.config/amoydash/`.
