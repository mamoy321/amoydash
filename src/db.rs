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

#[derive(Debug, Clone)]
pub struct MountRecord {
    pub name: String,
    pub provider: String,
    pub remote_path: String,
    pub mount_point: String,
    pub config_json: String,
    pub created_at: i64,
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
