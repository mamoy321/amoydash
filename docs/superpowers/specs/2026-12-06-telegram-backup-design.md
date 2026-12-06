# AmoyDash Local Backup & Telegram Local Bot API Design

**Date:** 2026-12-06  
**Target Scope:** Phase 1 — Single-VPS Backup Engine, Local Telegram Bot API Integration, and Retention Safety  
**Deferred Scope (Phase 2):** Multi-VPS control & cross-server backup orchestration

---

## 1. Intent & Why

AmoyDash users manage Docker stacks and host tools (such as `hermes`) on a single VPS and need reliable, low-maintenance backups delivered straight to a Telegram group without exposing raw VPS files to the internet or building heavyweight external backup servers.

Standard Telegram Cloud Bot API caps uploads at 50 MB, which is too small for real VPS backups. Running a local `aiogram/telegram-bot-api` container raises that limit to 2 GB. In addition, tools like `hermes` provide their own backup command (`hermes backup`) whose output lands inside `/home/<USER>/`, so AmoyDash must support pre-backup CLI hooks alongside Docker volume snapshots and host paths. Finally, automated cleanup of old Telegram backup messages must never leave the user with zero backups if a weekly backup day (such as Sunday) crashes.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
- **One-step installer setup (`deploy/install.sh`)**: After Docker is ensured, optionally collect `TELEGRAM_API_ID` and `TELEGRAM_API_HASH` (can be skipped cleanly), write `/opt/amoydash/stacks/tg-bot-api/docker-compose.yml` with `TELEGRAM_LOCAL: "1"` and `/var/backups/amoydash:/var/backups/amoydash:ro`, and start it so it appears immediately in AmoyDash Stacks/Dashboard.
- **App Store template (`assets/templates.json`)**: Provide a `telegram-bot-api` template so existing VPS installations can deploy `tg-bot-api` from the UI as well.
- **Telegram Credentials & Endpoint UI**: Configure Bot Token, Group/Chat ID, Local Bot API base URL (default `http://127.0.0.1:8081`, or `https://api.telegram.org`), and a "Send Test Message" action.
- **Auto-Detect + Custom Targets**:
  - Discover AmoyDash's own data (`/var/lib/amoydash/amoydash.db`, `/etc/amoydash`, `/opt/amoydash/stacks`), active Docker named volumes (read-only snapshot via transient `alpine` helper), common host configs if readable, and host CLI tools such as `hermes`.
  - Allow adding/editing/toggling custom host paths, Docker volumes, and CLI pre-backup hooks (e.g., command `hermes backup`, output path `/home/<USER>`, optional output filename/extension filter such as newest matching archive or folder).
- **Compression & Delivery**: Package enabled targets + a `manifest.json` metadata summary into a timestamped `.tar.gz` archive in `/var/backups/amoydash` and upload it via `sendDocument` to the configured Telegram group.
- **Manual Trigger & Cron/Schedule**: Provide a manual "Backup Now" button with live progress/logs plus an automatic scheduler (`daily` at a chosen time or `interval_hours`, matching Monday-through-Sunday schedules).
- **Crash-Safe Telegram Retention**: Never prune previous Telegram backups unless a *complete* backup (`status = 'success'`, zero failed targets) has uploaded and received Telegram `ok: true` + `message_id`. Keep a minimum safety floor of recent daily backups plus protected weekly anchors.

### Non-Goals (Deferred)
- Multi-VPS remote agent communication and fleet-wide backup triggering (Phase 2).
- One-click restore wizard in the UI.
- Client-side GPG/age archive encryption before upload.

### Anti-Goals
- Running the main `amoydash` web server as `root`.
- Pruning old Telegram messages *before* a new backup finishes uploading and returns `ok: true`.
- Introducing external database servers or heavy dependencies that break AmoyDash's single-binary Rust architecture (`RULES.md`).

---

## 3. Constraints

- **Single-binary Rust architecture (`RULES.md`)**: Backend stays in Rust (`axum`, `tokio`, `bollard`, `rusqlite`) serving the static HTML/CSS/JS frontend on a single port, with no extra always-on worker containers for the backup logic itself.
- **Systemd Isolation (`deploy/amoydash.service`)**: AmoyDash runs as unprivileged user `amoydash` with `ProtectSystem=full`. `/var/backups/amoydash` must be created and added to `ReadWritePaths`.
- **Cross-User CLI Execution (`hermes backup`)**: User-installed CLI tools in `/home/<USER>` cannot be executed as `<USER>` while `NoNewPrivileges=true` blocks privilege transitions, and files inside `/home/<USER>` may have `0700`/`0600` permissions.
- **Telegram `deleteMessage` 48-Hour Rule**: Bots cannot delete messages older than 48 hours in ordinary Telegram groups. Deleting older daily backups requires a **Supergroup** where the bot is **Admin with Delete Messages permission**. Failures to delete old messages must warn gracefully rather than failing the backup run.
- **Frontend Directives**: Separate `index.html`, `styles.css`, and `app.js`; zero code comments across all languages; full empty/loading/error/success states.

---

## 4. Approaches Considered

1. **Approach 1 (Selected): In-Binary Rust Backup Engine + Scoped Non-Root CLI Wrapper + Transient Docker Volume Snapshot**
   - Backup orchestration, auto-detect, `.tar.gz` archiving, cron-style scheduler, Telegram upload/cleanup via `curl`, and live job tracking live inside `amoydash`.
   - Docker volumes are archived via `docker run --rm` mounting each volume `:ro` and `/var/backups/amoydash/staging/...` `:rw`.
   - Host CLI hooks (`hermes backup`) invoke a tiny root-installed wrapper (`/usr/local/bin/amoydash-cli-hook`) permitted exclusively via `/etc/sudoers.d/amoydash-backup` (`amoydash ALL=(root) NOPASSWD: /usr/local/bin/amoydash-cli-hook`), which explicitly rejects `operator_user == root` (`uid 0`), switches via `runuser -u <operator>` to execute the command, and copies only the matched output path/file into `/var/backups/amoydash` owned by `amoydash:amoydash`. (`NoNewPrivileges=true` is removed from `amoydash.service` solely to permit this single `sudoers` rule while retaining `ProtectSystem=full`, `PrivateTmp=true`, and `User=amoydash`.)
   - *Trade-off*: Requires `install.sh` (and `sudo amoydash update`) to configure the sudoers file and wrapper script, but preserves least-privilege web execution, supports arbitrary host CLI tools like `hermes`, and stays lean in one binary.

2. **Approach 2: Dedicated Docker Backup Worker Container**
   - Deploy a companion container mounting `/`, `/var/run/docker.sock`, and `/var/backups/amoydash`.
   - *Trade-off*: Easy host file access, but cannot cleanly run host-installed CLIs like `hermes` whose runtime/virtualenv/config lives on the host user profile, and adds permanent container memory overhead.

3. **Approach 3: Run `amoydash.service` Directly as Primary VPS User (`ubuntu`)**
   - Eliminates cross-user wrapper complexity.
   - *Trade-off*: Any web dashboard vulnerability exposes all personal files of the primary VPS user; weaker separation than `User=amoydash`.

---

## 5. Architecture & Data Model

### 5.1 Installer & System Updates (`deploy/install.sh`, `deploy/amoydash.service`, `src/main.rs`)
- Ensure `/var/backups/amoydash` exists (`0750`, owned by `amoydash:amoydash`).
- Add `ReadWritePaths=... /var/backups/amoydash` and `Environment=AMOYDASH_BACKUP_DIR=/var/backups/amoydash`, removing `NoNewPrivileges=true` so the scoped `sudoers` rule can execute `/usr/local/bin/amoydash-cli-hook`.
- Record detected non-root VPS user (`SUDO_USER`, fallback prompt or editable in UI) as default `operator_user`.
- During fresh install (or if `/opt/amoydash/stacks/tg-bot-api` does not exist and interactive TTY or `AMOYDASH_TG_API_ID`/`AMOYDASH_TG_API_HASH` env vars are provided):
  - Prompt for `TELEGRAM_API_ID` and `TELEGRAM_API_HASH` (Enter to skip).
  - Write `/opt/amoydash/stacks/tg-bot-api/docker-compose.yml` matching:
    ```yaml
    services:
      tg-bot-api:
        image: aiogram/telegram-bot-api:latest
        container_name: tg-bot-api
        restart: unless-stopped
        ports:
          - "127.0.0.1:8081:8081"
        environment:
          TELEGRAM_API_ID: "<id>"
          TELEGRAM_API_HASH: "<hash>"
          TELEGRAM_LOCAL: "1"
        volumes:
          - ./tg-bot-api-data:/var/lib/telegram-bot-api
          - /var/backups/amoydash:/var/backups/amoydash:ro
    ```
  - Run `docker compose up -d` inside `/opt/amoydash/stacks/tg-bot-api` after Docker is verified ready.
- Ensure `sudo amoydash update` (in `src/main.rs`) idempotently creates `/var/backups/amoydash`, updates the wrapper script + `/etc/sudoers.d/amoydash-backup`, and updates systemd unit permissions if outdated before restarting `amoydash`.

### 5.2 SQLite Schema (`src/db.rs`)
1. `settings` entries:
   - `backup_telegram`: JSON `{ "bot_token": "...", "chat_id": "...", "api_base_url": "http://127.0.0.1:8081" }`
   - `backup_policy`: JSON `{ "enabled": false, "frequency": "daily" | "interval_hours", "interval_hours": 24, "run_hour": 2, "run_minute": 0, "weekly_anchor_day": "sun", "keep_daily_min": 3, "keep_weekly_count": 4, "keep_local_count": 1, "operator_user": "ubuntu" }`
2. `backup_targets` table:
   - `id INTEGER PRIMARY KEY AUTOINCREMENT`
   - `name TEXT NOT NULL`
   - `kind TEXT NOT NULL` (`amoydash_core` | `docker_stack` | `docker_volume` | `host_path` | `cli_hook`)
   - `source_ref TEXT NOT NULL` (filesystem path, output dir, or Docker volume name)
   - `pre_command TEXT` (optional CLI command for `cli_hook`, e.g. `hermes backup`)
   - `output_pattern TEXT` (optional glob/basename prefix for `cli_hook`, e.g. pick newest matching file created/updated in `source_ref` or include folder)
   - `enabled INTEGER NOT NULL DEFAULT 1`
   - `auto_detected INTEGER NOT NULL DEFAULT 0`
   - `created_at INTEGER NOT NULL`
3. `backup_runs` table:
   - `id INTEGER PRIMARY KEY AUTOINCREMENT`
   - `trigger TEXT NOT NULL` (`manual` | `scheduled`)
   - `status TEXT NOT NULL` (`running` | `success` | `warning` | `failed`)
   - `started_at INTEGER NOT NULL`
   - `finished_at INTEGER`
   - `archive_name TEXT`
   - `archive_size_bytes INTEGER`
   - `targets_json TEXT NOT NULL` (array of per-target outcomes `{ target_id, name, kind, status, size_bytes, error }`)
   - `log_text TEXT NOT NULL`
   - `telegram_message_id INTEGER`
   - `telegram_chat_id TEXT`
   - `is_weekly_anchor INTEGER NOT NULL DEFAULT 0`
   - `pruned_at INTEGER`
   - `warning_text TEXT`
   - `error_text TEXT`

### 5.3 Backup Execution Pipeline
1. **Concurrency guard**: Only one backup job runs at a time (`Mutex`/active flag in `BackupManager`).
2. **Collect into temp staging dir** (`/var/backups/amoydash/.staging-<run_id>`):
   - Each enabled target executes independently inside a per-target try/catch and records `{ target_id, name, kind, status: "ok" | "failed", size_bytes, error }` in `targets_json` and `manifest.json`:
     - `amoydash_core` / `host_path`: copy into staging (if `/home/<USER>/...` fails direct read with permission denied and `operator_user` is configured, fall back to copying via `amoydash-cli-hook` helper cleanly).
     - `docker_stack`: copy stack compose/env directory (`/opt/amoydash/stacks/<name>`).
     - `docker_volume`: run transient container `docker run --rm -v <vol>:/source:ro -v <staging>:/out alpine tar -czf /out/<vol>.tar.gz -C /source .`.
     - `cli_hook`: execute `pre_command` via `/usr/local/bin/amoydash-cli-hook` as non-root `operator_user` with timeout (default 10 minutes), record exit code & stdout/stderr tail in run log, then collect matched newest output artifact(s) or directory from `source_ref` into staging.
   - If a target fails (e.g. missing path or non-zero `pre_command`), mark that target `"failed"` with its error and **continue packaging remaining targets**. Abort the run as `failed` (skip packaging/upload) only if **zero** enabled targets succeed.
3. **Compress & Size Guard**: Write `manifest.json` (run metadata, per-target statuses/sizes, SHA-256 of collected payloads) into staging, create final `/var/backups/amoydash/amoydash-backup-<hostname>-<YYYYMMDD-HHMMSS>.tar.gz`, remove staging dir. Verify archive size fits the active Telegram endpoint limit (`50 MB` for `api.telegram.org`, `2000 MB` for Local Bot API); if exceeded, fail cleanly before upload with an explicit error advising to exclude large paths/volumes or switch to Local Bot API (no multi-part archive splitting in Phase 1).
4. **Upload to Telegram**:
   - Call `<api_base_url>/bot<bot_token>/sendDocument` via `curl` (`-F chat_id=... -F document=@<archive_path> -F caption=...`). Append a `[PARTIAL]` notice to the caption if any target failed.
   - Parse JSON response: verify `ok == true` and extract `result.message_id`.
   - If upload fails, mark run `failed`, keep all existing Telegram messages and archive, stop before pruning.
5. **Prune-After-Verify (Telegram & Local)**:
   - If one or more targets failed (`status = 'warning'`), record `telegram_message_id`, `warning_text` summarizing the failed targets, and **do NOT prune any previous Telegram backups or mark `is_weekly_anchor = 1`** (partial runs must never evict older complete backups).
   - If all enabled targets succeeded (`status = 'success'`), record `telegram_message_id`, `telegram_chat_id`, and `is_weekly_anchor`:
     - Marked `1` if today matches `weekly_anchor_day` (default Sunday in local host timezone), OR if no `is_weekly_anchor = 1` exists yet for the current ISO year-week (protects against missed Sunday).
   - **Telegram prune logic** (runs only on full `status = 'success'`):
     - Evaluated over non-pruned `status = 'success'` rows (`telegram_message_id IS NOT NULL`).
     - Keep the newest `keep_weekly_count` rows where `is_weekly_anchor = 1`.
     - Keep the newest `keep_daily_min` rows overall (safety floor).
     - Any remaining non-anchor `status = 'success'` rows (plus expired weekly anchors beyond `keep_weekly_count`, and optionally non-anchored `warning` rows older than `keep_daily_min` once full `success` replacements exist) are deleted via `<api_base_url>/bot<bot_token>/deleteMessage`.
     - On HTTP/API success (`ok: true`), set `pruned_at = now`. On Telegram rejection (e.g. >48h limit in non-admin/non-supergroup), append a clear note to `warning_text` and continue cleanly without retrying endlessly.
   - **Local prune logic**: Retain at most `keep_local_count` newest `.tar.gz` files in `/var/backups/amoydash` (default `1` so disk usage stays minimal while keeping one immediate local fallback; `0` deletes immediately after verified Telegram upload).

### 5.4 Auto-Detect Heuristics
When `POST /api/backup/detect` runs, it inspects non-destructively (adds missing detected targets, never deletes user-edited/custom ones):
1. **AmoyDash Core**: `/var/lib/amoydash/amoydash.db` and `/etc/amoydash`.
2. **Docker Stacks**: subdirectories under `/opt/amoydash/stacks/*`.
3. **Docker Volumes**: named volumes via `bollard::list_volumes`, excluding `tg-bot-api` session/cache data by default unless user enables it.
4. **Hermes CLI**: checks if `hermes` binary is resolvable for `operator_user` (e.g. `/usr/local/bin/hermes`, `/home/<operator>/.local/bin/hermes`) or `/home/<operator>/.hermes` exists; adds a `cli_hook` target (`command: hermes backup`, `source_ref: /home/<operator>`, output matching newest backup produced or `.hermes`).
5. **Common Host Configs**: `/etc/nginx` or `/etc/caddy` if present and readable.

### 5.5 HTTP API & Frontend View
- **Routes (all authenticated)**:
  - `GET /api/backup/config`, `PUT /api/backup/config` (never returns raw `bot_token`; returns `bot_token_configured: bool` + masked preview e.g. `1234...ABCD`; preserves old token if omitted or masked placeholder on save)
  - `POST /api/backup/telegram/test`
  - `POST /api/backup/detect`
  - `GET /api/backup/targets`, `POST /api/backup/targets`, `PUT /api/backup/targets/{id}`, `DELETE /api/backup/targets/{id}`
  - `POST /api/backup/run`
  - `GET /api/backup/runs`
  - `DELETE /api/backup/runs/{id}` (optional cleanup of run entry/local file)
- **UI (`Backup` item in Sidebar)**:
  - Summary status banner (next scheduled run, last run result, safety retention summary).
  - Action bar: **Auto-Detect Services**, **+ Custom Target / CLI Hook**, **Backup Now** (disables while running, streams/polls live logs cleanly).
  - Target list with enable toggle, type badge (`Stack`, `Volume`, `Path`, `CLI Hook`), pre-command summary, and edit/delete controls.
  - Telegram & Schedule configuration panel (Local Bot API URL, Bot Token, Chat ID, Test Connection button, Schedule frequency/time, Weekly Anchor + Daily Safety Floor + Local archive retention counts).
  - Run History list showing status, archive size, Telegram delivery status, retention status (`Weekly Anchor`, `Daily Retained`, `Pruned`, or warning badge), and collapsible run log.

---

## 6. Left to the Builder

- Exact Rust module organization (`src/backup.rs`, `src/db.rs` migrations, `src/main.rs` scheduler spawn).
- Background scheduler loop granularity (e.g., 60-second tick evaluating local host time + last scheduled run timestamp persisted so restarts don't double-fire or skip awkwardly).
- Exact output diffing/matching logic for `cli_hook` (e.g. scanning `source_ref` before vs after `pre_command` by mtime/new files or configurable `output_pattern`, handling both single archive output and directory output).
- Exact UI markup/styles matching AmoyDash's existing glassmorphism tokens, accessibility contrast, and zero-comment directive.
