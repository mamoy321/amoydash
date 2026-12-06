# AmoyDash Local Backup & Telegram Local Bot API Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement Phase 1 single-VPS automated and manual backups in AmoyDash with service/CLI auto-detection (including `hermes backup`), compressed `.tar.gz` packaging, Telegram Local Bot API (`tg-bot-api`) delivery up to 2 GB, and crash-safe Telegram retention pruning.

**Architecture:** Build the backup engine, scheduler, auto-detector, and Telegram client (`curl` subprocesses) directly inside AmoyDash's single Rust binary (`src/backup.rs`), backed by new SQLite tables (`backup_targets`, `backup_runs`) and JSON settings (`backup_telegram`, `backup_policy`). Docker volumes are backed up via transient read-only `alpine` containers, while user-scoped host CLI hooks (`hermes backup`) run via a tightly scoped root-owned wrapper (`/usr/local/bin/amoydash-cli-hook`) that rejects `uid 0` and uses `runuser` under a single `/etc/sudoers.d/amoydash-backup` rule.

**Tech Stack:** Rust (`axum`, `tokio`, `bollard`, `rusqlite`, `chrono`, `serde`), SQLite, Docker / Docker Compose, `curl`, `tar`, `bash`/`runuser`, Vanilla JS + HTML + CSS.

**Spec:** [2026-12-06-telegram-backup-design.md](file:///D:/agent/AmoyDash/docs/superpowers/specs/2026-12-06-telegram-backup-design.md)

## Global Constraints

- Core implementation language is Rust; maintain single-binary deployment (`RULES.md`) and avoid adding heavyweight HTTP client crates (`curl` executes Telegram Bot API calls).
- Zero code comments across all code files (`.rs`, `.js`, `.css`, `.html`, `.sh`, `.json`) per project global directives (`R-39`).
- Modular frontend files: `frontend/index.html`, `frontend/styles.css`, and `frontend/app.js` remain separate with full empty/loading/error/success states, WCAG AA contrast, and >=44x44px touch targets on mobile.
- All `/api/backup/*` HTTP endpoints must be mounted inside `protected_routes` behind `auth::require_auth` in `src/lib.rs`.
- `amoydash.service` remains running as unprivileged `User=amoydash` with `ProtectSystem=full`, `PrivateTmp=true`, and `/var/backups/amoydash` in `ReadWritePaths`.
- `/usr/local/bin/amoydash-cli-hook` must strictly reject `root` (`uid 0` / `"root"`) as the target operator user.
- Do not start `amoydash.exe` locally during development verification (user binds local port via SSH tunnel).

## Review Focus

- Saving Telegram config (`PUT /api/backup/config`) with an empty or masked `bot_token` (`"1234...ABCD"`) must preserve the previously stored `bot_token` instead of overwriting it.
- Partial target failure (one enabled target fails while at least one succeeds) must mark the run `status = "warning"`, upload the archive with a `[PARTIAL]` caption notice, record per-target results in `targets_json` and `manifest.json`, and **skip** Telegram/local pruning so existing complete backups stay intact.
- Final `.tar.gz` exceeding the active endpoint limit (`50 * 1024 * 1024` bytes for `https://api.telegram.org`, `2000 * 1024 * 1024` bytes for Local Bot API) must fail cleanly before `curl` upload without modifying Telegram retention state.
- `cli_hook` execution and validation must reject `operator_user = "root"`, invalid Linux usernames, or invalid `source_ref` paths, and `cli_hook` artifact collection must pick only the newly created or matching newest file/folder cleanly even when unrelated files exist in `/home/<USER>`.
- Concurrent `POST /api/backup/run` requests while a run has `status = "running"` must fail immediately with `409 Conflict`, and Telegram `deleteMessage` errors (such as >48h age errors in non-admin/basic groups) must populate `warning_text` without failing the completed backup run.

---

## File Map

- Create: `src/backup.rs` — Backup domain models, config masking, retention math, auto-detector, `BackupRunner` trait + `SystemBackupRunner`, staging/archiving/Telegram pipeline, scheduler helper, Axum HTTP handlers, unit tests.
- Create: `deploy/amoydash-cli-hook` — Scoped root-owned helper script validating non-root `operator_user` and running `runuser` for pre-backup CLI hooks and read-copy staging.
- Modify: `src/error.rs` — Add `AppError::Conflict(String)` mapping to `StatusCode::CONFLICT`.
- Modify: `src/db.rs` — Add `backup_targets` and `backup_runs` schema + typed structs + CRUD/query helpers.
- Modify: `src/state.rs` — Wire `BackupManager` into `AppState::new` and `AppState::with_services`.
- Modify: `src/lib.rs` — Export `pub mod backup`, mount `/api/backup/*` routes in `protected_routes`, update test `AppState` builders, add end-to-end backup API tests.
- Modify: `src/main.rs` — Spawn `BackupManager` scheduler background task on server startup, add `ensure_backup_ready()` into `run_self_update()` using embedded `deploy/amoydash-cli-hook` (`include_str!`).
- Modify: `assets/templates.json` — Add `telegram-bot-api` App Store template (`TELEGRAM_API_ID`, `TELEGRAM_API_HASH`, `/var/backups/amoydash:/var/backups/amoydash:ro`).
- Modify: `deploy/amoydash.service` — Add `/var/backups/amoydash` to `ReadWritePaths`, set `AMOYDASH_BACKUP_DIR=/var/backups/amoydash`, remove `NoNewPrivileges=true` to permit the single scoped `sudoers` rule.
- Modify: `deploy/install.sh` — Provision `/var/backups/amoydash`, install `amoydash-cli-hook` + `/etc/sudoers.d/amoydash-backup`, detect `operator_user`, and optionally collect `TELEGRAM_API_ID`/`TELEGRAM_API_HASH` after Docker ready to deploy `/opt/amoydash/stacks/tg-bot-api`.
- Modify: `frontend/index.html`, `frontend/styles.css`, `frontend/app.js` — Add `Backup` sidebar navigation item and full Backup management view.

---

### Task 1: SQLite Schema & Backup Persistence (`src/db.rs`, `src/error.rs`)

**Files:**
- Modify: `src/error.rs:13-74`
- Modify: `src/db.rs:28-132,350-465`
- Test: `src/db.rs` (new `#[cfg(test)] mod tests`) or `src/lib.rs`

**Interfaces:**
- Produces in `src/error.rs`: `AppError::Conflict(String)`, `pub fn conflict(msg: impl Into<String>) -> Self` -> HTTP `409 Conflict`.
- Produces in `src/db.rs`:
  - `pub struct BackupTargetRecord { pub id: i64, pub name: String, pub kind: String, pub source_ref: String, pub pre_command: Option<String>, pub output_pattern: Option<String>, pub enabled: bool, pub auto_detected: bool, pub created_at: i64 }`
  - `pub struct NewBackupTarget { pub name: String, pub kind: String, pub source_ref: String, pub pre_command: Option<String>, pub output_pattern: Option<String>, pub enabled: bool, pub auto_detected: bool }`
  - `pub struct BackupRunRecord { pub id: i64, pub trigger: String, pub status: String, pub started_at: i64, pub finished_at: Option<i64>, pub archive_name: Option<String>, pub archive_size_bytes: Option<i64>, pub targets_json: String, pub log_text: String, pub telegram_message_id: Option<i64>, pub telegram_chat_id: Option<String>, pub is_weekly_anchor: bool, pub pruned_at: Option<i64>, pub warning_text: Option<String>, pub error_text: Option<String> }`
  - `Database` methods: `list_backup_targets`, `get_backup_target`, `insert_backup_target`, `update_backup_target`, `delete_backup_target`, `insert_backup_run`, `update_backup_run`, `list_backup_runs`, `get_backup_run`, `delete_backup_run`, `mark_backup_runs_pruned`, `list_unpruned_telegram_runs`, `has_weekly_anchor_in_range`.

- [ ] **Step 1: Write failing persistence test in `src/db.rs`**

Add a `#[cfg(test)] mod tests` at the bottom of `src/db.rs` testing `backup_db_targets_and_runs_crud_work`: opens `Database::open_in_memory()`, inserts two `NewBackupTarget` rows (`cli_hook` and `docker_volume`), toggles `enabled` via `update_backup_target`, inserts a running `BackupRunRecord`, updates it to `"success"` with `telegram_message_id: Some(42)`, asserts `has_weekly_anchor_in_range(start, end)` returns `true`, asserts `mark_backup_runs_pruned(&[id], ts)` removes it from `list_unpruned_telegram_runs()`, and verifies `delete_backup_target` returns `true`.

- [ ] **Step 2: Run test to verify failure**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test backup_db_targets_and_runs_crud_work`
Expected: FAIL to compile because `BackupTargetRecord` and `Database::insert_backup_target` do not exist yet.

- [ ] **Step 3: Implement `AppError::conflict` in `src/error.rs` and tables/methods in `src/db.rs`**

In `src/error.rs`, add `Conflict(String)` mapped to `StatusCode::CONFLICT`.
In `src/db.rs::init_schema`, create `backup_targets` and `backup_runs` tables (with `INDEX idx_backup_runs_started_at ON backup_runs(started_at DESC)`). Implement all CRUD methods listed in **Interfaces**, using parameterized `rusqlite::params!` queries and `Arc<Mutex<Connection>>`. Ensure zero code comments.

- [ ] **Step 4: Run tests to verify pass**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test backup_db_targets_and_runs_crud_work`
Expected: PASS (`1 passed; 0 failed`).

- [ ] **Step 5: Commit**

```bash
git add src/error.rs src/db.rs
git commit -m "feat(db): add backup_targets and backup_runs schema and persistence"
```

---

### Task 2: Backup Models, Config Validation & Retention Planner (`src/backup.rs`)

**Files:**
- Create: `src/backup.rs`
- Modify: `src/lib.rs:1-13` (`pub mod backup;`)

**Interfaces:**
- Consumes: `Database`, `AppError`, `Bollard` / `DockerService`.
- Produces in `src/backup.rs`:
  - Config structs: `TelegramBackupConfig`, `TelegramBackupConfigView`, `UpdateTelegramBackupConfig`, `BackupPolicy`, `UpdateBackupConfigRequest`, `BackupConfigResponse`, `TargetRunOutcome` (`status: "ok" | "failed"`).
  - Constants: `CLOUD_TELEGRAM_LIMIT_BYTES: u64 = 50 * 1024 * 1024`, `LOCAL_TELEGRAM_LIMIT_BYTES: u64 = 2000 * 1024 * 1024`, `SETTINGS_TELEGRAM_KEY: &str = "backup_telegram"`, `SETTINGS_POLICY_KEY: &str = "backup_policy"`.
  - Pure helper functions:
    - `pub fn mask_bot_token(token: &str) -> Option<String>`
    - `pub fn validate_telegram_api_url(url: &str) -> Result<String, AppError>`
    - `pub fn validate_operator_user(user: &str) -> Result<String, AppError>` (rejects empty, `"root"`, whitespace, control chars, or anything outside `[a-z_][a-z0-9_-]*[$]?`)
    - `pub fn validate_target_input(kind: &str, source_ref: &str, pre_command: Option<&str>) -> Result<(), AppError>`
    - `pub fn endpoint_upload_limit_bytes(api_base_url: &str) -> u64`
    - `pub fn iso_week_bounds(timestamp: i64) -> (i64, i64)` (UTC/local ISO week start-end or naive local date week bounds)
    - `pub fn compute_telegram_prune_ids(runs: &[BackupRunRecord], keep_daily_min: usize, keep_weekly_count: usize) -> Vec<i64>` (only prunes when evaluating over unpruned uploaded `success` / `warning` rows while protecting the newest `keep_weekly_count` rows with `is_weekly_anchor == true` AND newest `keep_daily_min` `success` rows)
    - `pub fn extract_telegram_message_id(body: &str) -> Result<i64, AppError>`

- [ ] **Step 1: Write failing unit tests in `src/backup.rs`**

In `src/backup.rs` `#[cfg(test)] mod tests`, add:
1. `telegram_config_preserves_existing_token_when_masked_or_blank`: verifies `mask_bot_token("123456789:ABCDEF123456")` returns `"1234...3456"` and `merge_telegram_config` keeps the existing `bot_token` when incoming token is empty or equals `"1234...3456"` or `"***"`.
2. `telegram_retention_protects_daily_floor_and_weekly_anchors`: creates 10 `BackupRunRecord` entries (Mon–Sun week 1 + Mon–Wed week 2, with Sunday marked `is_weekly_anchor: true`); verifies `compute_telegram_prune_ids(runs, 3, 4)` returns older weekday IDs while keeping Sunday anchors and the newest 3 `success` runs untouched.
3. `validation_rejects_root_operator_invalid_urls_and_oversized_archives`: verifies `validate_operator_user("root")` errors, `validate_telegram_api_url("ftp://bad")` errors, and `endpoint_upload_limit_bytes("https://api.telegram.org") == 50 * 1024 * 1024` vs `endpoint_upload_limit_bytes("http://127.0.0.1:8081") == 2000 * 1024 * 1024`.

- [ ] **Step 2: Run tests to verify failure**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test telegram_config_preserves_existing_token_when_masked_or_blank`
Expected: FAIL to compile (`src/backup.rs` missing).

- [ ] **Step 3: Implement `src/backup.rs` core structs, config persistence, validators, and retention math + expose `pub mod backup` in `src/lib.rs`**

Implement all structs, validation rules, `compute_telegram_prune_ids`, and `extract_telegram_message_id`. Keep code comment-free.
Notice for Review Focus #1: when merging `UpdateTelegramBackupConfig`, treat empty `bot_token`, `None`, `"***"`, or any string matching the current `mask_bot_token(&existing)` as "keep existing token". Only replace if a non-masked value is supplied (trimmed, must contain no newlines or whitespace).

- [ ] **Step 4: Run tests to verify pass**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test backup::tests`
Expected: PASS (`3 passed; 0 failed`).

- [ ] **Step 5: Commit**

```bash
git add src/backup.rs src/lib.rs
git commit -m "feat(backup): add config validation, token preservation, and retention planner"
```

---

### Task 3: Execution Pipeline, Auto-Detect Engine & `BackupRunner` Abstraction (`src/backup.rs`)

**Files:**
- Modify: `src/backup.rs`

**Interfaces:**
- Produces in `src/backup.rs`:
  - `pub trait BackupRunner: Send + Sync`:
    - `fn run_cli_hook<'a>(&'a self, operator_user: &'a str, command: &'a str, source_ref: &'a str, output_pattern: Option<&'a str>, dest_dir: &'a Path) -> BoxFuture<'a, Result<CliHookOutput, AppError>>`
    - `fn backup_docker_volume<'a>(&'a self, volume_name: &'a str, dest_tar_gz: &'a Path) -> BoxFuture<'a, Result<(), AppError>>`
    - `fn list_docker_volumes(&self) -> BoxFuture<'_, Result<Vec<String>, AppError>>`
    - `fn detect_hermes_user_dir(&self, operator_user: &str) -> BoxFuture<'_, Option<DetectedCliHint>>`
    - `fn send_telegram_message<'a>(&'a self, api_base_url: &'a str, bot_token: &'a str, chat_id: &'a str, text: &'a str) -> BoxFuture<'a, Result<(), AppError>>`
    - `fn send_telegram_document<'a>(&'a self, api_base_url: &'a str, bot_token: &'a str, chat_id: &'a str, archive_path: &'a Path, caption: &'a str) -> BoxFuture<'a, Result<i64, AppError>>`
    - `fn delete_telegram_message<'a>(&'a self, api_base_url: &'a str, bot_token: &'a str, chat_id: &'a str, message_id: i64) -> BoxFuture<'a, Result<(), AppError>>`
  - `pub struct SystemBackupRunner;` (implements `BackupRunner` via `sudo -n /usr/local/bin/amoydash-cli-hook` or `runuser`/`docker run --rm`/`tar`/`curl`).
  - `pub struct BackupManager { ... }` with methods:
    - `pub fn new(runner: Arc<dyn BackupRunner>, backup_dir: PathBuf, stacks_dir: PathBuf, extra_detect_paths: Vec<PathBuf>) -> Self`
    - `pub fn from_env(runner: SystemBackupRunner) -> Self`
    - `pub async fn detect_targets(&self, db: &Database) -> Result<Vec<BackupTargetRecord>, AppError>`
    - `pub async fn start_backup_run(&self, db: &Database, trigger: &str) -> Result<BackupRunRecord, AppError>` (enforces concurrency lock -> `AppError::conflict` if running, spawns tokio execution task, returns initial `"running"` row)
    - `pub async fn run_backup_blocking(&self, db: &Database, trigger: &str) -> Result<BackupRunRecord, AppError>` (deterministic helper used by scheduler and tests)
    - `pub fn scheduler_due(&self, db: &Database, now_ts: i64) -> Result<bool, AppError>`

- [ ] **Step 1: Write failing execution & pipeline tests in `src/backup.rs`**

Add a `MockBackupRunner` inside `src/backup.rs` `#[cfg(test)]` that simulates configurable failures (`fail_cli_hook`, `fail_delete_48h`, `oversize_archive`, captured uploaded captions/files/deletes) and write 5 unit tests covering the Review Focus scenarios:
1. `partial_target_failure_uploads_with_warning_and_skips_pruning`: seeds 5 prior `success` runs + 2 targets (`host_path` ok + `cli_hook` configured to fail). Verifies completed run has `status == "warning"`, uploaded caption contains `"[PARTIAL]"`, archive contains `manifest.json` with one `"ok"` and one `"failed"` target, AND `deleted_message_ids` is empty (pruning skipped).
2. `oversize_archive_aborts_before_telegram_upload`: triggers upload against `https://api.telegram.org` when staged payload produces >50 MB (or tests `verify_archive_size_for_endpoint` with mock size), asserts `status == "failed"`, upload count == `0`, and `error_text` mentions size limit.
3. `concurrent_backup_run_returns_conflict`: acquires the running flag on `BackupManager`, calls `start_backup_run`, asserts `AppError::Conflict`.
4. `delete_message_48h_failure_records_warning_without_failing_run`: seeds 6 prior `success` runs where mock `delete_telegram_message` returns error `"Bad Request: message can't be deleted"`, runs a succeeding backup, asserts current run finishes with `status == "success"` and `warning_text` non-empty containing the Telegram rejection notice.
5. `auto_detect_discovers_core_stacks_volumes_hermes_without_duplicates`: seeds temp stacks dir + mock Docker volumes (`["nextcloud_data", "tg_bot_api_data"]`) + mock Hermes hint, runs `detect_targets` twice, verifies `amoydash_core`, `docker_stack`, `docker_volume` (skipping `tg_bot_api` cache), and `cli_hook` (`hermes backup`) are created once without duplicating on second scan.

- [ ] **Step 2: Run tests to verify failure**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test partial_target_failure_uploads_with_warning_and_skips_pruning`
Expected: FAIL to compile (`BackupManager` / `BackupRunner` not defined).

- [ ] **Step 3: Implement `SystemBackupRunner` and `BackupManager` in `src/backup.rs`**

Implement:
- `SystemBackupRunner`:
  - `run_cli_hook`: writes staging manifest/args, invokes `/usr/bin/sudo -n /usr/local/bin/amoydash-cli-hook <operator_user> <source_ref> <dest_dir> <output_pattern_or_dash> <command_b64_or_cmd>` with 600s timeout; captures bounded stdout/stderr tail.
  - `backup_docker_volume`: executes `docker run --rm -v <vol>:/source:ro -v <dest_dir_parent>:/out alpine tar -czf /out/<file> -C /source .`.
  - `send_telegram_message`, `send_telegram_document`, `delete_telegram_message`: uses `tokio::process::Command::new("curl")` with `-fsS` (or `-sS` + HTTP status/JSON check) so Telegram JSON `description` is surfaced clearly in `AppError`.
- `BackupManager`:
  - Concurrency guard via `Arc<AtomicBool>` (compare_exchange false->true, RAII guard resets to false on exit/panic).
  - Staging directory `<backup_dir>/.staging-<run_id>`, collects targets independently, skips abort unless zero targets succeeded, computes SHA-256 of payloads (simple pure-Rust or `sha256sum` / no extra crate needed — wait: check `Cargo.toml`! `Cargo.toml` does NOT have `sha2` crate! Either compute via `sha256sum` on Linux / simple byte-size+count or add lightweight pure-Rust/keep `size_bytes` — actually let's check: does `Cargo.toml` need `sha2`? No! `manifest.json` can record `size_bytes` and `status` cleanly without adding new crate dependencies, or run `sha256sum` if available on Linux with `None` fallback on Windows. Keeping `size_bytes` + optional `sha256` from `sha256sum` honors `RULES.md` zero extra crates!).
  - Builds `<backup_dir>/amoydash-backup-<host>-<YYYYMMDD-HHMMSS>.tar.gz` via `tar -czf` (works on both Windows 10/11 built-in `bsdtar` and Linux GNU `tar`!).
  - Size guard check against `endpoint_upload_limit_bytes`, upload, conditional `is_weekly_anchor` + Prune-After-Verify (only when `failed_count == 0`), plus local archive cleanup retaining `keep_local_count`.
  - Scheduler check `scheduler_due(db, now_ts)`: checks `policy.enabled`, avoids overlapping if `running` or if `last_scheduled_at` already ran today/within `interval_hours`, and matches `run_hour`/`run_minute` in local clock (`chrono::Local`).

- [ ] **Step 4: Run tests to verify pass**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test backup::tests`
Expected: PASS (`8 passed; 0 failed`).

- [ ] **Step 5: Commit**

```bash
git add src/backup.rs
git commit -m "feat(backup): implement backup execution pipeline, auto-detect, and retention"
```

---

### Task 4: HTTP Endpoints, `AppState` Wiring & Background Scheduler (`src/state.rs`, `src/lib.rs`, `src/main.rs`, `src/backup.rs`)

**Files:**
- Modify: `src/state.rs:1-58`
- Modify: `src/backup.rs` (add Axum handlers)
- Modify: `src/lib.rs:47-125,1610-1937` (mount routes, update existing test `with_services` calls if signature changed, add API E2E test)
- Modify: `src/main.rs:210-232` (spawn background scheduler loop)

**Interfaces:**
- Consumes: `AppState`, `BackupManager`, `Database`.
- Produces HTTP endpoints inside `protected_routes` (`src/lib.rs`):
  - `GET /api/backup/config` -> `backup::get_backup_config_handler`
  - `PUT /api/backup/config` -> `backup::update_backup_config_handler`
  - `POST /api/backup/telegram/test` -> `backup::test_telegram_handler`
  - `POST /api/backup/detect` -> `backup::detect_backup_targets_handler`
  - `GET /api/backup/targets` -> `backup::list_backup_targets_handler`
  - `POST /api/backup/targets` -> `backup::create_backup_target_handler`
  - `PUT /api/backup/targets/{id}` -> `backup::update_backup_target_handler`
  - `DELETE /api/backup/targets/{id}` -> `backup::delete_backup_target_handler`
  - `POST /api/backup/run` -> `backup::run_backup_handler`
  - `GET /api/backup/runs` -> `backup::list_backup_runs_handler`
  - `DELETE /api/backup/runs/{id}` -> `backup::delete_backup_run_handler`
- `AppState::with_backup` (or default `BackupManager` in `with_services` + `with_backup(self, backup: BackupManager) -> Self` builder method so existing 28 tests don't break!). Note: Adding `with_backup(mut self, backup: BackupManager) -> Self` keeps all existing `AppState::with_services(...)` calls intact with zero churn!

- [ ] **Step 1: Write failing HTTP integration test in `src/lib.rs`**

Add `backup_routes_enforce_auth_mask_tokens_and_run_e2e` to `src/lib.rs`:
- Verifies `GET /api/backup/config` and `POST /api/backup/run` return `401 Unauthorized` without cookie.
- Signs in with session cookie, `PUT /api/backup/config` with `bot_token: "111222:SecretTokenXYZ"`, `GET /api/backup/config` asserts `bot_token` is NOT echoed raw (`bot_token_preview == "1112...nXYZ"`), re-submits `PUT /api/backup/config` with `bot_token: ""` and verifies stored token still works when calling `POST /api/backup/telegram/test`.
- Calls `POST /api/backup/detect`, `POST /api/backup/targets` (adds custom path), `POST /api/backup/run`, polls `GET /api/backup/runs` until finished, asserts `status == "success"` and archive exists in temp backup dir.

- [ ] **Step 2: Run test to verify failure**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test backup_routes_enforce_auth_mask_tokens_and_run_e2e`
Expected: FAIL to compile (`backup` field / routes missing).

- [ ] **Step 3: Implement handlers in `src/backup.rs`, update `src/state.rs`, register routes in `src/lib.rs`, and spawn scheduler in `src/main.rs`**

In `src/main.rs`, spawn a background task before `axum::serve` that ticks every `Duration::from_secs(60)` and triggers `state.backup.run_backup_blocking(&state.db, "scheduled")` whenever `state.backup.scheduler_due(&state.db, Utc::now().timestamp())` returns `Ok(true)`.

- [ ] **Step 4: Run full test suite to verify pass**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test`
Expected: PASS (all existing 28 tests + all new backup tests).

- [ ] **Step 5: Commit**

```bash
git add src/backup.rs src/state.rs src/lib.rs src/main.rs
git commit -m "feat(backup): wire backup REST API, auth protection, and cron scheduler"
```

---

### Task 5: Installer, Scoped CLI Wrapper, Systemd Hardening, Self-Update & App Store Template (`deploy/*`, `assets/templates.json`, `src/main.rs`)

**Files:**
- Create: `deploy/amoydash-cli-hook`
- Modify: `deploy/amoydash.service`
- Modify: `deploy/install.sh`
- Modify: `assets/templates.json`
- Modify: `src/main.rs:9-185` (`ensure_backup_ready` called inside `run_self_update`)
- Test: `src/lib.rs` (extend `apps_list_returns_embedded_templates` or add check asserting `telegram-bot-api` template exists and has `/var/backups/amoydash:/var/backups/amoydash:ro` + `TELEGRAM_LOCAL`)

**Interfaces:**
- Script contract for `deploy/amoydash-cli-hook`:
  `amoydash-cli-hook <operator_user> <source_ref> <dest_dir> <output_pattern_or_dash> <command>`
  - Must verify `id -u "$OP_USER" != 0` and `"$OP_USER" != "root"`.
  - Runs inside user's `$HOME` via `runuser -u "$OP_USER" -- env HOME="$OP_HOME" PATH="$OP_HOME/.local/bin:/usr/local/bin:/usr/bin:/bin" sh -lc "$CMD"` if `<command>` is non-empty and not `"-"`.
  - Copies either the matched newest file (`output_pattern` / newest modified file created or updated in `source_ref`) or `source_ref` contents into `<dest_dir>`, then sets `chown -R amoydash:amoydash "$DEST_DIR"` and `chmod -R a+rX "$DEST_DIR"` so `amoydash` can package it cleanly.
- `deploy/install.sh` prompts (only when interactive TTY and `tg-bot-api` not yet present, or when `AMOYDASH_TG_API_ID` / `AMOYDASH_TG_API_HASH` env vars set):
  - Collects `TELEGRAM_API_ID` & `TELEGRAM_API_HASH` right after Docker ready, writes `/opt/amoydash/stacks/tg-bot-api/docker-compose.yml` (owned `amoydash:amoydash`), runs `docker compose up -d`.
- `src/main.rs` embeds `deploy/amoydash-cli-hook` via `include_str!("../deploy/amoydash-cli-hook")` and runs `ensure_backup_ready()` during `run_self_update()` so upgrading existing VPSes (`sudo amoydash update`) automatically creates `/var/backups/amoydash`, writes `/usr/local/bin/amoydash-cli-hook` (`0755`), writes `/etc/sudoers.d/amoydash-backup` (`0440`), and updates `/etc/systemd/system/amoydash.service` (`ReadWritePaths` + removing `NoNewPrivileges=true` + `daemon-reload`).

- [ ] **Step 1: Write failing test in `src/lib.rs` for `telegram-bot-api` template**

Add assertion in `src/lib.rs` test `telegram_bot_api_template_is_embedded_and_valid`: inspects `AppStore::with_stacks_dir(...)` templates, finds `id == "telegram-bot-api"`, verifies `default_vars` includes `TELEGRAM_API_ID` and `TELEGRAM_API_HASH`, and `compose_yaml` contains `aiogram/telegram-bot-api:latest`, `TELEGRAM_LOCAL: "1"`, `127.0.0.1:8081:8081`, and `/var/backups/amoydash:/var/backups/amoydash:ro`.

- [ ] **Step 2: Run test to verify failure**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test telegram_bot_api_template_is_embedded_and_valid`
Expected: FAIL (`telegram-bot-api` not found in `templates.json`).

- [ ] **Step 3: Implement `deploy/amoydash-cli-hook`, `assets/templates.json`, `deploy/amoydash.service`, `deploy/install.sh`, and `src/main.rs::ensure_backup_ready`**

Ensure LF line endings (`\n`) on `deploy/amoydash-cli-hook`, `deploy/amoydash.service`, and `deploy/install.sh`, and strictly zero comments (except required `#!/usr/bin/env bash` / `#!/usr/bin/env sh` shebang on scripts). Validate `deploy/amoydash-cli-hook` handles `"--read-only-copy"` mode (when `<command>` is `"-"`, skips CLI execution and only copies `<source_ref>` cleanly for unreadable `/home/<USER>/...` paths!).

- [ ] **Step 4: Run tests and shell syntax check**

Run: `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test`
Verify shell syntax cleanly if `bash` (`git bash` / WSL) is present (`bash -n deploy/install.sh deploy/amoydash-cli-hook`).
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add deploy/amoydash-cli-hook deploy/amoydash.service deploy/install.sh assets/templates.json src/main.rs src/lib.rs
git commit -m "feat(deploy): add tg-bot-api installer setup, template, and scoped cli hook"
```

---

### Task 6: Frontend Backup Dashboard UI (`frontend/index.html`, `frontend/styles.css`, `frontend/app.js`)

**Files:**
- Modify: `frontend/index.html`
- Modify: `frontend/styles.css`
- Modify: `frontend/app.js`

**Interfaces:**
- Consumes:
  - `GET/PUT /api/backup/config`
  - `POST /api/backup/telegram/test`
  - `POST /api/backup/detect`
  - `GET/POST/PUT/DELETE /api/backup/targets`
  - `POST /api/backup/run`
  - `GET/DELETE /api/backup/runs`
- UI Controls & Elements:
  - Sidebar button `.dock-item[data-view="backup"]` ("Backup").
  - View section `#view-backup.stage-view.is-hidden` matching AmoyDash's `.glass-panel`, `.section-head`, `.pill-btn` design language:
    - Header controls: `#backup-detect-btn` ("Auto-Detect"), `#backup-add-target-btn` ("+ Custom Target"), `#backup-run-now-btn` ("Backup Now").
    - Telegram & Policy panel: Local Bot API URL (`http://127.0.0.1:8081` or standard Cloud preset button), masked Bot Token input (`#backup-bot-token`, showing `"Configured (leave blank to keep)"` placeholder when saved), Group/Chat ID (`#backup-chat-id`), `#backup-test-telegram-btn`, Schedule toggle & frequency (`daily` / `interval_hours`, run time `HH:MM` or hours), `operator_user`, retention inputs (`keep_daily_min`, `keep_weekly_count`, `keep_local_count`), `#backup-save-config-btn`, plus inline status/error feedback.
    - Targets list (`#backup-targets-list`) with empty state, enable checkbox/toggle, kind badge, `pre_command` + `source_ref`, Edit & Delete actions + modal `#backup-target-modal` supporting `host_path`, `docker_volume`, `docker_stack`, `cli_hook`.
    - Run History list (`#backup-runs-list`) with live `1500ms` polling whenever a run has `status === "running"`, showing status pill (`Running`, `Success`, `Partial Warning`, `Failed`), retention pill (`Weekly Anchor`, `Daily Retained`, `Pruned`), size/timestamp, Telegram warning notice, collapsible log output, and Delete action.

- [ ] **Step 1: Add Backup sidebar navigation, view section, and target modal in `frontend/index.html`**

Strictly zero HTML comments, accessible labels, explicit `type="button"` / `type="submit"`, minimum `44px` interactive controls on touch devices.

- [ ] **Step 2: Add glassmorphic backup layout styles in `frontend/styles.css`**

Use existing CSS custom properties (`--glass`, `--border`, `--text`, `--accent`, etc.) with high WCAG AA contrast for status pills (`success`, `warning`, `failed`, `running`, `anchor`) and responsive grid rules for mobile viewports. Strictly zero CSS comments.

- [ ] **Step 3: Implement backup state, polling, and event handlers in `frontend/app.js`**

Wire `loadBackupData()` on view switch and auth bootstrap; implement safe DOM creation (`textContent` for user/log strings, zero unsafe XSS HTML interpolation), live polling during active `running` backup jobs, disabled loading button states, and clean error surfacing. Strictly zero JS comments.

- [ ] **Step 4: Verify JS syntax, full Rust test suite & dev build**

Run:
`node --check D:\agent\AmoyDash\frontend\app.js`
`$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"; cargo test; if ($LASTEXITCODE -eq 0) { cargo build }`
Expected: Exit code `0` for `node --check`, all Rust unit/integration tests pass, and `cargo build` succeeds (do NOT run `amoydash.exe`).

- [ ] **Step 5: Commit & Prepare Release**

Bump `Cargo.toml` and `.github/workflows/build-linux.yml` version when user is ready to release (`v0.2.0`), then commit frontend changes:
```bash
git add frontend/index.html frontend/styles.css frontend/app.js
git commit -m "feat(ui): add Backup management view, Telegram config, and live run logs"
```

---

## Self-Review Checklist (Passed)

- **Spec coverage**: Every section of `2026-12-06-telegram-backup-design.md` maps directly to Tasks 1–6 (SQLite schema, config & retention rules, partial failure warning + skip pruning, 2 GB / 50 MB size guard, auto-detect + `hermes backup` CLI wrapper, installer `TELEGRAM_API_ID`/`TELEGRAM_API_HASH` setup + `telegram-bot-api` App Store template, `sudo amoydash update` provisioning, and UI).
- **Review Focus coverage**: All 5 high-risk failure modes have dedicated unit/integration tests pinned inside Tasks 2, 3, and 4.
- **Type consistency**: `BackupTargetRecord`, `NewBackupTarget`, `BackupRunRecord`, `BackupManager`, `BackupRunner`, `SystemBackupRunner`, `TelegramBackupConfig`, `BackupPolicy`, `AppError::conflict` match identically across Tasks 1–6.
