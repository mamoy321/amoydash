use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
}

#[derive(Debug, Clone)]
pub struct SessionUser {
    pub user_id: i64,
    pub username: String,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SpeedtestRunRecord {
    pub id: i64,
    pub started_at: i64,
    pub ping_ms: f64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub server_name: String,
    pub status: String,
    pub error_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct MountRecord {
    pub name: String,
    pub provider: String,
    pub remote_path: String,
    pub mount_point: String,
    pub config_json: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BackupTargetRecord {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub source_ref: String,
    pub pre_command: Option<String>,
    pub output_pattern: Option<String>,
    pub enabled: bool,
    pub auto_detected: bool,
    pub created_at: i64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NewBackupTarget {
    pub name: String,
    pub kind: String,
    pub source_ref: String,
    pub pre_command: Option<String>,
    pub output_pattern: Option<String>,
    pub enabled: bool,
    pub auto_detected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BackupRunRecord {
    pub id: i64,
    pub trigger: String,
    pub status: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub archive_name: Option<String>,
    pub archive_size_bytes: Option<i64>,
    pub targets_json: String,
    pub log_text: String,
    pub telegram_message_id: Option<i64>,
    pub telegram_chat_id: Option<String>,
    pub is_weekly_anchor: bool,
    pub pruned_at: Option<i64>,
    pub warning_text: Option<String>,
    pub error_text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ManagedNodeRecord {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub token: String,
    pub cf_access_client_id: Option<String>,
    pub cf_access_client_secret: Option<String>,
    pub enabled: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewManagedNode {
    pub name: String,
    pub url: String,
    pub token: String,
    pub cf_access_client_id: Option<String>,
    pub cf_access_client_secret: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone)]
pub struct ExternalAppTemplateRecord {
    pub id: String,
    pub store_id: String,
    pub store_name: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub compose_url: String,
    pub default_vars_json: String,
    pub compose_yaml: String,
    pub synced_at: i64,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, AppError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| AppError::internal(format!("create db dir: {e}")))?;
            }
        }

        let conn = Connection::open(path)
            .map_err(|e| AppError::internal(format!("open sqlite db: {e}")))?;

        enforce_strict_permissions(path);

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| AppError::internal(format!("open in-memory sqlite: {e}")))?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn default_db_path() -> PathBuf {
        if let Ok(path) = std::env::var("AMOYDASH_DB_PATH") {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }

        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            return PathBuf::from(home)
                .join(".config")
                .join("amoydash")
                .join("amoydash.db");
        }

        PathBuf::from("amoydash.db")
    }

    fn init_schema(&self) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;

             CREATE TABLE IF NOT EXISTS users (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 username TEXT NOT NULL UNIQUE,
                 password_hash TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS sessions (
                 token TEXT PRIMARY KEY,
                 user_id INTEGER NOT NULL,
                 expires_at INTEGER NOT NULL,
                 created_at INTEGER NOT NULL,
                 FOREIGN KEY(user_id) REFERENCES users(id) ON DELETE CASCADE
             );

             CREATE INDEX IF NOT EXISTS idx_sessions_expires_at ON sessions(expires_at);

             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL,
                 updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS mounts (
                 name TEXT PRIMARY KEY,
                 provider TEXT NOT NULL,
                 remote_path TEXT NOT NULL,
                 mount_point TEXT NOT NULL,
                 config_json TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS backup_targets (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 source_ref TEXT NOT NULL,
                 pre_command TEXT,
                 output_pattern TEXT,
                 enabled INTEGER NOT NULL DEFAULT 1,
                 auto_detected INTEGER NOT NULL DEFAULT 0,
                 created_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS backup_runs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 trigger TEXT NOT NULL,
                 status TEXT NOT NULL,
                 started_at INTEGER NOT NULL,
                 finished_at INTEGER,
                 archive_name TEXT,
                 archive_size_bytes INTEGER,
                 targets_json TEXT NOT NULL,
                 log_text TEXT NOT NULL,
                 telegram_message_id INTEGER,
                 telegram_chat_id TEXT,
                 is_weekly_anchor INTEGER NOT NULL DEFAULT 0,
                 pruned_at INTEGER,
                 warning_text TEXT,
                 error_text TEXT
             );

             CREATE INDEX IF NOT EXISTS idx_backup_runs_started_at ON backup_runs(started_at DESC);

             CREATE TABLE IF NOT EXISTS app_store_templates (
                 id TEXT PRIMARY KEY,
                 store_id TEXT NOT NULL,
                 store_name TEXT NOT NULL,
                 name TEXT NOT NULL,
                 category TEXT NOT NULL,
                 description TEXT NOT NULL,
                 icon_url TEXT,
                 compose_url TEXT NOT NULL,
                 default_vars_json TEXT NOT NULL,
                 compose_yaml TEXT NOT NULL,
                 synced_at INTEGER NOT NULL
             );

             CREATE INDEX IF NOT EXISTS idx_app_store_templates_store_id ON app_store_templates(store_id);

             CREATE TABLE IF NOT EXISTS managed_nodes (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL UNIQUE,
                 url TEXT NOT NULL,
                 token TEXT NOT NULL,
                 cf_access_client_id TEXT,
                 cf_access_client_secret TEXT,
                 enabled INTEGER NOT NULL DEFAULT 1,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS speedtest_runs (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 started_at INTEGER NOT NULL,
                 ping_ms REAL NOT NULL,
                 download_mbps REAL NOT NULL,
                 upload_mbps REAL NOT NULL,
                 server_name TEXT NOT NULL,
                 status TEXT NOT NULL,
                 error_text TEXT
             );",
        )
        .map_err(|e| AppError::internal(format!("init sqlite schema: {e}")))?;

        Ok(())
    }

    pub fn count_users(&self) -> Result<i64, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row("SELECT COUNT(*) FROM users", [], |row| row.get(0))
            .map_err(|e| AppError::internal(format!("count users: {e}")))
    }

    pub fn create_user(&self, username: &str, password_hash: &str) -> Result<i64, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let now = Utc::now().timestamp();
        conn.execute(
            "INSERT INTO users (username, password_hash, created_at) VALUES (?1, ?2, ?3)",
            params![username, password_hash, now],
        )
        .map_err(|e| AppError::internal(format!("insert user: {e}")))?;

        Ok(conn.last_insert_rowid())
    }

    pub fn find_user_by_username(&self, username: &str) -> Result<Option<UserRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row(
            "SELECT id, username, password_hash FROM users WHERE username = ?1",
            params![username],
            |row| {
                Ok(UserRecord {
                    id: row.get(0)?,
                    username: row.get(1)?,
                    password_hash: row.get(2)?,
                })
            },
        )
        .optional()
        .map_err(|e| AppError::internal(format!("query user: {e}")))
    }

    pub fn find_user_by_id(&self, user_id: i64) -> Result<Option<UserRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row(
            "SELECT id, username, password_hash FROM users WHERE id = ?1",
            params![user_id],
            |row| {
                Ok(UserRecord {
                    id: row.get(0)?,
                    username: row.get(1)?,
                    password_hash: row.get(2)?,
                })
            },
        )
        .optional()
        .map_err(|e| AppError::internal(format!("query user by id: {e}")))
    }

    pub fn update_password_and_prune_sessions(
        &self,
        user_id: i64,
        password_hash: &str,
        keep_token: Option<&str>,
    ) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.execute(
            "UPDATE users SET password_hash = ?1 WHERE id = ?2",
            params![password_hash, user_id],
        )
        .map_err(|e| AppError::internal(format!("update user password: {e}")))?;

        match keep_token {
            Some(token) => {
                conn.execute(
                    "DELETE FROM sessions WHERE user_id = ?1 AND token != ?2",
                    params![user_id, token],
                )
                .map_err(|e| AppError::internal(format!("prune sessions: {e}")))?;
            }
            None => {
                conn.execute("DELETE FROM sessions WHERE user_id = ?1", params![user_id])
                    .map_err(|e| AppError::internal(format!("clear sessions: {e}")))?;
            }
        }

        Ok(())
    }

    pub fn update_username(&self, user_id: i64, new_username: &str) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.execute(
            "UPDATE users SET username = ?1 WHERE id = ?2",
            params![new_username, user_id],
        )
        .map_err(|e| AppError::bad_request(format!("cannot update username: {e}")))?;

        Ok(())
    }

    pub fn create_session(
        &self,
        token: &str,
        user_id: i64,
        ttl_seconds: i64,
    ) -> Result<i64, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let now = Utc::now().timestamp();
        let expires_at = now + ttl_seconds;

        conn.execute(
            "INSERT INTO sessions (token, user_id, expires_at, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![token, user_id, expires_at, now],
        )
        .map_err(|e| AppError::internal(format!("insert session: {e}")))?;

        Ok(expires_at)
    }

    pub fn find_valid_session(&self, token: &str) -> Result<Option<SessionUser>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let now = Utc::now().timestamp();
        let record = conn
            .query_row(
                "SELECT s.user_id, u.username, s.expires_at
                 FROM sessions s
                 JOIN users u ON u.id = s.user_id
                 WHERE s.token = ?1",
                params![token],
                |row| {
                    Ok(SessionUser {
                        user_id: row.get(0)?,
                        username: row.get(1)?,
                        expires_at: row.get(2)?,
                    })
                },
            )
            .optional()
            .map_err(|e| AppError::internal(format!("query session: {e}")))?;

        match record {
            Some(session) if session.expires_at > now => Ok(Some(session)),
            Some(_) => {
                let _ = conn.execute("DELETE FROM sessions WHERE token = ?1", params![token]);
                Ok(None)
            }
            None => Ok(None),
        }
    }

    pub fn delete_session(&self, token: &str) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.execute("DELETE FROM sessions WHERE token = ?1", params![token])
            .map_err(|e| AppError::internal(format!("delete session: {e}")))?;

        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| AppError::internal(format!("get setting: {e}")))
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let now = Utc::now().timestamp();
        conn.execute(
            "INSERT INTO settings (key, value, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, now],
        )
        .map_err(|e| AppError::internal(format!("set setting: {e}")))?;

        Ok(())
    }

    pub fn list_mounts(&self) -> Result<Vec<MountRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let mut stmt = conn
            .prepare(
                "SELECT name, provider, remote_path, mount_point, config_json, created_at
                 FROM mounts ORDER BY name ASC",
            )
            .map_err(|e| AppError::internal(format!("prepare list_mounts: {e}")))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(MountRecord {
                    name: row.get(0)?,
                    provider: row.get(1)?,
                    remote_path: row.get(2)?,
                    mount_point: row.get(3)?,
                    config_json: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })
            .map_err(|e| AppError::internal(format!("query mounts: {e}")))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::internal(format!("read mount row: {e}")))?);
        }
        Ok(out)
    }

    pub fn get_mount(&self, name: &str) -> Result<Option<MountRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row(
            "SELECT name, provider, remote_path, mount_point, config_json, created_at
             FROM mounts WHERE name = ?1",
            params![name],
            |row| {
                Ok(MountRecord {
                    name: row.get(0)?,
                    provider: row.get(1)?,
                    remote_path: row.get(2)?,
                    mount_point: row.get(3)?,
                    config_json: row.get(4)?,
                    created_at: row.get(5)?,
                })
            },
        )
        .optional()
        .map_err(|e| AppError::internal(format!("get mount: {e}")))
    }

    pub fn upsert_mount(&self, record: &MountRecord) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.execute(
            "INSERT INTO mounts (name, provider, remote_path, mount_point, config_json, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(name) DO UPDATE SET
               provider = excluded.provider,
               remote_path = excluded.remote_path,
               mount_point = excluded.mount_point,
               config_json = excluded.config_json",
            params![
                record.name,
                record.provider,
                record.remote_path,
                record.mount_point,
                record.config_json,
                record.created_at
            ],
        )
        .map_err(|e| AppError::internal(format!("upsert mount: {e}")))?;

        Ok(())
    }

    pub fn delete_mount(&self, name: &str) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let affected = conn
            .execute("DELETE FROM mounts WHERE name = ?1", params![name])
            .map_err(|e| AppError::internal(format!("delete mount: {e}")))?;

        Ok(affected > 0)
    }

    pub fn list_backup_targets(&self) -> Result<Vec<BackupTargetRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, name, kind, source_ref, pre_command, output_pattern, enabled, auto_detected, created_at
                 FROM backup_targets ORDER BY id ASC",
            )
            .map_err(|e| AppError::internal(format!("prepare list_backup_targets: {e}")))?;

        let rows = stmt
            .query_map([], map_backup_target_row)
            .map_err(|e| AppError::internal(format!("query backup_targets: {e}")))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::internal(format!("read backup_target row: {e}")))?);
        }
        Ok(out)
    }

    pub fn get_backup_target(&self, id: i64) -> Result<Option<BackupTargetRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row(
            "SELECT id, name, kind, source_ref, pre_command, output_pattern, enabled, auto_detected, created_at
             FROM backup_targets WHERE id = ?1",
            params![id],
            map_backup_target_row,
        )
        .optional()
        .map_err(|e| AppError::internal(format!("get backup_target: {e}")))
    }

    pub fn insert_backup_target(
        &self,
        input: &NewBackupTarget,
    ) -> Result<BackupTargetRecord, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let now = Utc::now().timestamp();
        conn.execute(
            "INSERT INTO backup_targets (name, kind, source_ref, pre_command, output_pattern, enabled, auto_detected, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                input.name,
                input.kind,
                input.source_ref,
                input.pre_command,
                input.output_pattern,
                i64::from(input.enabled),
                i64::from(input.auto_detected),
                now
            ],
        )
        .map_err(|e| AppError::internal(format!("insert backup_target: {e}")))?;

        Ok(BackupTargetRecord {
            id: conn.last_insert_rowid(),
            name: input.name.clone(),
            kind: input.kind.clone(),
            source_ref: input.source_ref.clone(),
            pre_command: input.pre_command.clone(),
            output_pattern: input.output_pattern.clone(),
            enabled: input.enabled,
            auto_detected: input.auto_detected,
            created_at: now,
        })
    }

    pub fn update_backup_target(
        &self,
        id: i64,
        input: &NewBackupTarget,
    ) -> Result<Option<BackupTargetRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let affected = conn
            .execute(
                "UPDATE backup_targets
                 SET name = ?1, kind = ?2, source_ref = ?3, pre_command = ?4, output_pattern = ?5, enabled = ?6, auto_detected = ?7
                 WHERE id = ?8",
                params![
                    input.name,
                    input.kind,
                    input.source_ref,
                    input.pre_command,
                    input.output_pattern,
                    i64::from(input.enabled),
                    i64::from(input.auto_detected),
                    id
                ],
            )
            .map_err(|e| AppError::internal(format!("update backup_target: {e}")))?;

        if affected == 0 {
            return Ok(None);
        }

        conn.query_row(
            "SELECT id, name, kind, source_ref, pre_command, output_pattern, enabled, auto_detected, created_at
             FROM backup_targets WHERE id = ?1",
            params![id],
            map_backup_target_row,
        )
        .optional()
        .map_err(|e| AppError::internal(format!("reload backup_target: {e}")))
    }

    pub fn delete_backup_target(&self, id: i64) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let affected = conn
            .execute("DELETE FROM backup_targets WHERE id = ?1", params![id])
            .map_err(|e| AppError::internal(format!("delete backup_target: {e}")))?;

        Ok(affected > 0)
    }

    pub fn insert_backup_run(
        &self,
        trigger: &str,
        targets_json: &str,
        started_at: i64,
    ) -> Result<i64, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.execute(
            "INSERT INTO backup_runs (trigger, status, started_at, targets_json, log_text, is_weekly_anchor)
             VALUES (?1, 'running', ?2, ?3, '', 0)",
            params![trigger, started_at, targets_json],
        )
        .map_err(|e| AppError::internal(format!("insert backup_run: {e}")))?;

        Ok(conn.last_insert_rowid())
    }

    pub fn update_backup_run(&self, record: &BackupRunRecord) -> Result<(), AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.execute(
            "UPDATE backup_runs
             SET trigger = ?1, status = ?2, started_at = ?3, finished_at = ?4, archive_name = ?5,
                 archive_size_bytes = ?6, targets_json = ?7, log_text = ?8, telegram_message_id = ?9,
                 telegram_chat_id = ?10, is_weekly_anchor = ?11, pruned_at = ?12, warning_text = ?13,
                 error_text = ?14
             WHERE id = ?15",
            params![
                record.trigger,
                record.status,
                record.started_at,
                record.finished_at,
                record.archive_name,
                record.archive_size_bytes,
                record.targets_json,
                record.log_text,
                record.telegram_message_id,
                record.telegram_chat_id,
                i64::from(record.is_weekly_anchor),
                record.pruned_at,
                record.warning_text,
                record.error_text,
                record.id
            ],
        )
        .map_err(|e| AppError::internal(format!("update backup_run: {e}")))?;

        Ok(())
    }

    pub fn list_backup_runs(&self, limit: usize) -> Result<Vec<BackupRunRecord>, AppError> {
        if limit == 0 {
            return Ok(Vec::new());
        }

        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, trigger, status, started_at, finished_at, archive_name, archive_size_bytes,
                        targets_json, log_text, telegram_message_id, telegram_chat_id, is_weekly_anchor,
                        pruned_at, warning_text, error_text
                 FROM backup_runs ORDER BY started_at DESC, id DESC LIMIT ?1",
            )
            .map_err(|e| AppError::internal(format!("prepare list_backup_runs: {e}")))?;

        let capped = limit.min(i64::MAX as usize) as i64;
        let rows = stmt
            .query_map(params![capped], map_backup_run_row)
            .map_err(|e| AppError::internal(format!("query backup_runs: {e}")))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::internal(format!("read backup_run row: {e}")))?);
        }
        Ok(out)
    }

    pub fn get_backup_run(&self, id: i64) -> Result<Option<BackupRunRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row(
            "SELECT id, trigger, status, started_at, finished_at, archive_name, archive_size_bytes,
                    targets_json, log_text, telegram_message_id, telegram_chat_id, is_weekly_anchor,
                    pruned_at, warning_text, error_text
             FROM backup_runs WHERE id = ?1",
            params![id],
            map_backup_run_row,
        )
        .optional()
        .map_err(|e| AppError::internal(format!("get backup_run: {e}")))
    }

    pub fn delete_backup_run(&self, id: i64) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let affected = conn
            .execute("DELETE FROM backup_runs WHERE id = ?1", params![id])
            .map_err(|e| AppError::internal(format!("delete backup_run: {e}")))?;

        Ok(affected > 0)
    }

    pub fn fail_stale_running_backup_runs(
        &self,
        finished_at: i64,
        error_text: &str,
    ) -> Result<usize, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let affected = conn
            .execute(
                "UPDATE backup_runs
                 SET status = 'failed',
                     finished_at = ?1,
                     error_text = COALESCE(NULLIF(error_text, ''), ?2)
                 WHERE status = 'running'",
                params![finished_at, error_text],
            )
            .map_err(|e| AppError::internal(format!("fail stale running backup_runs: {e}")))?;

        Ok(affected)
    }

    pub fn mark_backup_runs_pruned(&self, ids: &[i64], pruned_at: i64) -> Result<(), AppError> {
        if ids.is_empty() {
            return Ok(());
        }

        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let tx = conn
            .transaction()
            .map_err(|e| AppError::internal(format!("begin prune tx: {e}")))?;

        {
            let mut stmt = tx
                .prepare("UPDATE backup_runs SET pruned_at = ?1 WHERE id = ?2")
                .map_err(|e| AppError::internal(format!("prepare prune update: {e}")))?;

            for id in ids {
                stmt.execute(params![pruned_at, id])
                    .map_err(|e| AppError::internal(format!("mark backup_run pruned: {e}")))?;
            }
        }

        tx.commit()
            .map_err(|e| AppError::internal(format!("commit prune tx: {e}")))?;

        Ok(())
    }

    pub fn list_unpruned_telegram_runs(&self) -> Result<Vec<BackupRunRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, trigger, status, started_at, finished_at, archive_name, archive_size_bytes,
                        targets_json, log_text, telegram_message_id, telegram_chat_id, is_weekly_anchor,
                        pruned_at, warning_text, error_text
                 FROM backup_runs
                 WHERE pruned_at IS NULL
                   AND telegram_message_id IS NOT NULL
                   AND status IN ('success', 'warning')
                 ORDER BY started_at DESC, id DESC",
            )
            .map_err(|e| AppError::internal(format!("prepare list_unpruned_telegram_runs: {e}")))?;

        let rows = stmt
            .query_map([], map_backup_run_row)
            .map_err(|e| AppError::internal(format!("query unpruned telegram runs: {e}")))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(
                r.map_err(|e| AppError::internal(format!("read unpruned telegram run row: {e}")))?,
            );
        }
        Ok(out)
    }

    pub fn has_weekly_anchor_in_range(
        &self,
        start_ts: i64,
        end_ts: i64,
    ) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let exists: i64 = conn
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM backup_runs
                    WHERE is_weekly_anchor = 1
                      AND status = 'success'
                      AND started_at >= ?1
                      AND started_at <= ?2
                 )",
                params![start_ts, end_ts],
                |row| row.get(0),
            )
            .map_err(|e| AppError::internal(format!("check weekly anchor: {e}")))?;

        Ok(exists != 0)
    }

    pub fn db_path(&self) -> Option<PathBuf> {
        let conn = self.conn.lock().ok()?;
        conn.path()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
    }

    pub fn backup_to(&self, dest: &Path) -> Result<(), AppError> {
        if let Some(parent) = dest.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| AppError::internal(format!("create sqlite backup dir: {e}")))?;
            }
        }
        if dest.exists() {
            std::fs::remove_file(dest)
                .map_err(|e| AppError::internal(format!("replace existing sqlite backup: {e}")))?;
        }
        let dest_str = dest.to_string_lossy().to_string();
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;
        conn.execute("VACUUM INTO ?1", params![dest_str])
            .map_err(|e| AppError::internal(format!("sqlite backup vacuum into: {e}")))?;
        Ok(())
    }

    pub fn list_external_app_templates(&self) -> Result<Vec<ExternalAppTemplateRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, store_id, store_name, name, category, description, icon_url,
                        compose_url, default_vars_json, compose_yaml, synced_at
                 FROM app_store_templates
                 ORDER BY LOWER(name) ASC, id ASC",
            )
            .map_err(|e| AppError::internal(format!("prepare list_external_app_templates: {e}")))?;

        let rows = stmt
            .query_map([], map_external_app_template_row)
            .map_err(|e| AppError::internal(format!("query external app templates: {e}")))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(
                r.map_err(|e| AppError::internal(format!("read external app template row: {e}")))?,
            );
        }
        Ok(out)
    }

    pub fn get_external_app_template(
        &self,
        id: &str,
    ) -> Result<Option<ExternalAppTemplateRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row(
            "SELECT id, store_id, store_name, name, category, description, icon_url,
                    compose_url, default_vars_json, compose_yaml, synced_at
             FROM app_store_templates WHERE id = ?1",
            params![id],
            map_external_app_template_row,
        )
        .optional()
        .map_err(|e| AppError::internal(format!("get external app template: {e}")))
    }

    pub fn replace_store_app_templates(
        &self,
        store_id: &str,
        records: &[ExternalAppTemplateRecord],
    ) -> Result<usize, AppError> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let tx = conn
            .transaction()
            .map_err(|e| AppError::internal(format!("begin replace_store_app_templates tx: {e}")))?;

        tx.execute(
            "DELETE FROM app_store_templates WHERE store_id = ?1",
            params![store_id],
        )
        .map_err(|e| AppError::internal(format!("delete store app templates: {e}")))?;

        let mut inserted = 0usize;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO app_store_templates
                     (id, store_id, store_name, name, category, description, icon_url,
                      compose_url, default_vars_json, compose_yaml, synced_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                )
                .map_err(|e| {
                    AppError::internal(format!("prepare insert external app template: {e}"))
                })?;

            for rec in records {
                stmt.execute(params![
                    rec.id,
                    rec.store_id,
                    rec.store_name,
                    rec.name,
                    rec.category,
                    rec.description,
                    rec.icon_url,
                    rec.compose_url,
                    rec.default_vars_json,
                    rec.compose_yaml,
                    rec.synced_at
                ])
                .map_err(|e| AppError::internal(format!("insert external app template: {e}")))?;
                inserted += 1;
            }
        }

        tx.commit()
            .map_err(|e| AppError::internal(format!("commit replace_store_app_templates: {e}")))?;
        Ok(inserted)
    }

    pub fn delete_store_app_templates(&self, store_id: &str) -> Result<usize, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let affected = conn
            .execute(
                "DELETE FROM app_store_templates WHERE store_id = ?1",
                params![store_id],
            )
            .map_err(|e| AppError::internal(format!("delete store app templates: {e}")))?;
        Ok(affected)
    }

    pub fn count_external_app_templates_by_store(
        &self,
    ) -> Result<std::collections::HashMap<String, usize>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let mut stmt = conn
            .prepare("SELECT store_id, COUNT(*) FROM app_store_templates GROUP BY store_id")
            .map_err(|e| AppError::internal(format!("prepare store counts: {e}")))?;

        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)))
            .map_err(|e| AppError::internal(format!("query store counts: {e}")))?;

        let mut out = std::collections::HashMap::new();
        for r in rows {
            let (store_id, count) =
                r.map_err(|e| AppError::internal(format!("read store count row: {e}")))?;
            out.insert(store_id, count.max(0) as usize);
        }
        Ok(out)
    }

    pub fn list_managed_nodes(&self) -> Result<Vec<ManagedNodeRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, name, url, token, cf_access_client_id, cf_access_client_secret, enabled, created_at, updated_at
                 FROM managed_nodes ORDER BY name ASC, id ASC",
            )
            .map_err(|e| AppError::internal(format!("prepare list_managed_nodes: {e}")))?;

        let rows = stmt
            .query_map([], map_managed_node_row)
            .map_err(|e| AppError::internal(format!("query managed_nodes: {e}")))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::internal(format!("read managed_node row: {e}")))?);
        }
        Ok(out)
    }

    pub fn get_managed_node(&self, id: i64) -> Result<Option<ManagedNodeRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        conn.query_row(
            "SELECT id, name, url, token, cf_access_client_id, cf_access_client_secret, enabled, created_at, updated_at
             FROM managed_nodes WHERE id = ?1",
            params![id],
            map_managed_node_row,
        )
        .optional()
        .map_err(|e| AppError::internal(format!("get managed_node: {e}")))
    }

    pub fn insert_managed_node(&self, node: &NewManagedNode) -> Result<ManagedNodeRecord, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let now = Utc::now().timestamp();
        conn.execute(
            "INSERT INTO managed_nodes (name, url, token, cf_access_client_id, cf_access_client_secret, enabled, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                node.name,
                node.url,
                node.token,
                node.cf_access_client_id,
                node.cf_access_client_secret,
                i64::from(node.enabled),
                now,
                now
            ],
        )
        .map_err(|e| {
            if e.to_string().contains("UNIQUE") {
                AppError::conflict("a node with this name already exists")
            } else {
                AppError::internal(format!("insert managed_node: {e}"))
            }
        })?;

        let id = conn.last_insert_rowid();
        Ok(ManagedNodeRecord {
            id,
            name: node.name.clone(),
            url: node.url.clone(),
            token: node.token.clone(),
            cf_access_client_id: node.cf_access_client_id.clone(),
            cf_access_client_secret: node.cf_access_client_secret.clone(),
            enabled: node.enabled,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn update_managed_node(&self, record: &ManagedNodeRecord) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let now = Utc::now().timestamp();
        let affected = conn
            .execute(
                "UPDATE managed_nodes
                 SET name = ?1, url = ?2, token = ?3, cf_access_client_id = ?4, cf_access_client_secret = ?5, enabled = ?6, updated_at = ?7
                 WHERE id = ?8",
                params![
                    record.name,
                    record.url,
                    record.token,
                    record.cf_access_client_id,
                    record.cf_access_client_secret,
                    i64::from(record.enabled),
                    now,
                    record.id
                ],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE") {
                    AppError::conflict("a node with this name already exists")
                } else {
                    AppError::internal(format!("update managed_node: {e}"))
                }
            })?;
        Ok(affected > 0)
    }

    pub fn delete_managed_node(&self, id: i64) -> Result<bool, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;

        let affected = conn
            .execute("DELETE FROM managed_nodes WHERE id = ?1", params![id])
            .map_err(|e| AppError::internal(format!("delete managed_node: {e}")))?;
        Ok(affected > 0)
    }

    pub fn insert_speedtest_run(
        &self,
        started_at: i64,
        ping_ms: f64,
        download_mbps: f64,
        upload_mbps: f64,
        server_name: &str,
        status: &str,
        error_text: Option<&str>,
    ) -> Result<i64, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;
        conn.execute(
            "INSERT INTO speedtest_runs (started_at, ping_ms, download_mbps, upload_mbps, server_name, status, error_text)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                started_at,
                ping_ms,
                download_mbps,
                upload_mbps,
                server_name,
                status,
                error_text
            ],
        )
        .map_err(|e| AppError::internal(format!("insert speedtest_run: {e}")))?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_speedtest_runs(&self, limit: usize) -> Result<Vec<SpeedtestRunRecord>, AppError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::internal("db mutex poisoned"))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, started_at, ping_ms, download_mbps, upload_mbps, server_name, status, error_text
                 FROM speedtest_runs
                 ORDER BY id DESC
                 LIMIT ?1",
            )
            .map_err(|e| AppError::internal(format!("prepare list_speedtest_runs: {e}")))?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(SpeedtestRunRecord {
                    id: row.get(0)?,
                    started_at: row.get(1)?,
                    ping_ms: row.get(2)?,
                    download_mbps: row.get(3)?,
                    upload_mbps: row.get(4)?,
                    server_name: row.get(5)?,
                    status: row.get(6)?,
                    error_text: row.get(7)?,
                })
            })
            .map_err(|e| AppError::internal(format!("query list_speedtest_runs: {e}")))?;
        let mut out = Vec::new();
        for item in rows {
            out.push(item.map_err(|e| AppError::internal(format!("read speedtest_run: {e}")))?);
        }
        Ok(out)
    }
}

fn map_managed_node_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ManagedNodeRecord> {
    Ok(ManagedNodeRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        url: row.get(2)?,
        token: row.get(3)?,
        cf_access_client_id: row.get(4)?,
        cf_access_client_secret: row.get(5)?,
        enabled: row.get::<_, i64>(6)? != 0,
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

fn map_external_app_template_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<ExternalAppTemplateRecord> {
    Ok(ExternalAppTemplateRecord {
        id: row.get(0)?,
        store_id: row.get(1)?,
        store_name: row.get(2)?,
        name: row.get(3)?,
        category: row.get(4)?,
        description: row.get(5)?,
        icon_url: row.get(6)?,
        compose_url: row.get(7)?,
        default_vars_json: row.get(8)?,
        compose_yaml: row.get(9)?,
        synced_at: row.get(10)?,
    })
}

fn map_backup_target_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<BackupTargetRecord> {
    Ok(BackupTargetRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        kind: row.get(2)?,
        source_ref: row.get(3)?,
        pre_command: row.get(4)?,
        output_pattern: row.get(5)?,
        enabled: row.get::<_, i64>(6)? != 0,
        auto_detected: row.get::<_, i64>(7)? != 0,
        created_at: row.get(8)?,
    })
}

fn map_backup_run_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<BackupRunRecord> {
    Ok(BackupRunRecord {
        id: row.get(0)?,
        trigger: row.get(1)?,
        status: row.get(2)?,
        started_at: row.get(3)?,
        finished_at: row.get(4)?,
        archive_name: row.get(5)?,
        archive_size_bytes: row.get(6)?,
        targets_json: row.get(7)?,
        log_text: row.get(8)?,
        telegram_message_id: row.get(9)?,
        telegram_chat_id: row.get(10)?,
        is_weekly_anchor: row.get::<_, i64>(11)? != 0,
        pruned_at: row.get(12)?,
        warning_text: row.get(13)?,
        error_text: row.get(14)?,
    })
}

#[cfg(unix)]
fn enforce_strict_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(metadata) = std::fs::metadata(path) {
        let mut perms = metadata.permissions();
        perms.set_mode(0o600);
        let _ = std::fs::set_permissions(path, perms);
    }
}

#[cfg(not(unix))]
fn enforce_strict_permissions(_path: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_db_targets_and_runs_crud_work() {
        let db = Database::open_in_memory().unwrap();

        let t1 = db
            .insert_backup_target(&NewBackupTarget {
                name: "hermes".to_string(),
                kind: "cli_hook".to_string(),
                source_ref: "/home/ubuntu".to_string(),
                pre_command: Some("hermes backup".to_string()),
                output_pattern: Some("*.tar.gz".to_string()),
                enabled: true,
                auto_detected: true,
            })
            .unwrap();
        let t2 = db
            .insert_backup_target(&NewBackupTarget {
                name: "nextcloud_data".to_string(),
                kind: "docker_volume".to_string(),
                source_ref: "nextcloud_data".to_string(),
                pre_command: None,
                output_pattern: None,
                enabled: true,
                auto_detected: false,
            })
            .unwrap();

        assert_eq!(db.list_backup_targets().unwrap().len(), 2);
        assert_eq!(db.get_backup_target(t2.id).unwrap(), Some(t2.clone()));

        let updated = db
            .update_backup_target(
                t1.id,
                &NewBackupTarget {
                    name: t1.name.clone(),
                    kind: t1.kind.clone(),
                    source_ref: t1.source_ref.clone(),
                    pre_command: t1.pre_command.clone(),
                    output_pattern: t1.output_pattern.clone(),
                    enabled: false,
                    auto_detected: t1.auto_detected,
                },
            )
            .unwrap()
            .unwrap();
        assert!(!updated.enabled);
        assert_eq!(updated.created_at, t1.created_at);

        let run_id = db
            .insert_backup_run("manual", "[]", 1_700_000_100)
            .unwrap();
        let mut run = db.get_backup_run(run_id).unwrap().unwrap();
        assert_eq!(run.status, "running");

        run.status = "success".to_string();
        run.finished_at = Some(1_700_000_200);
        run.archive_name = Some("amoydash-backup-vps-20261206-020000.tar.gz".to_string());
        run.archive_size_bytes = Some(1024);
        run.targets_json = "[{\"target_id\":2,\"status\":\"ok\"}]".to_string();
        run.log_text = "done".to_string();
        run.telegram_message_id = Some(42);
        run.telegram_chat_id = Some("-100123456".to_string());
        run.is_weekly_anchor = true;
        db.update_backup_run(&run).unwrap();

        let runs = db.list_backup_runs(10).unwrap();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status, "success");
        assert_eq!(runs[0].telegram_message_id, Some(42));

        assert!(db
            .has_weekly_anchor_in_range(1_700_000_000, 1_700_600_000)
            .unwrap());
        assert!(!db
            .has_weekly_anchor_in_range(1_700_600_001, 1_700_900_000)
            .unwrap());

        let unpruned = db.list_unpruned_telegram_runs().unwrap();
        assert_eq!(unpruned.len(), 1);
        assert_eq!(unpruned[0].id, run_id);

        db.mark_backup_runs_pruned(&[run_id], 1_700_000_500).unwrap();
        assert!(db.list_unpruned_telegram_runs().unwrap().is_empty());

        assert!(db.delete_backup_run(run_id).unwrap());
        assert!(db.get_backup_run(run_id).unwrap().is_none());

        assert!(db.delete_backup_target(t1.id).unwrap());
        assert!(!db.delete_backup_target(t1.id).unwrap());
    }

    #[test]
    fn fail_stale_running_backup_runs_marks_only_running_rows() {
        let db = Database::open_in_memory().unwrap();
        let stale_id_1 = db
            .insert_backup_run("manual", "[]", 1_700_000_100)
            .unwrap();
        let finished_id = db
            .insert_backup_run("scheduled", "[]", 1_700_000_200)
            .unwrap();
        let mut finished = db.get_backup_run(finished_id).unwrap().unwrap();
        finished.status = "success".to_string();
        finished.finished_at = Some(1_700_000_250);
        db.update_backup_run(&finished).unwrap();

        let stale_id_2 = db
            .insert_backup_run("scheduled", "[]", 1_700_000_300)
            .unwrap();

        let updated = db
            .fail_stale_running_backup_runs(
                1_700_000_999,
                "Interrupted by server restart or crash",
            )
            .unwrap();
        assert_eq!(updated, 2);

        for stale_id in [stale_id_1, stale_id_2] {
            let rec = db.get_backup_run(stale_id).unwrap().unwrap();
            assert_eq!(rec.status, "failed");
            assert_eq!(rec.finished_at, Some(1_700_000_999));
            assert_eq!(
                rec.error_text.as_deref(),
                Some("Interrupted by server restart or crash")
            );
        }

        let untouched = db.get_backup_run(finished_id).unwrap().unwrap();
        assert_eq!(untouched.status, "success");
        assert_eq!(untouched.finished_at, Some(1_700_000_250));
        assert!(untouched.error_text.is_none());

        let second_pass = db
            .fail_stale_running_backup_runs(
                1_700_001_000,
                "Interrupted by server restart or crash",
            )
            .unwrap();
        assert_eq!(second_pass, 0);
    }
}
