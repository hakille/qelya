//! Persistence abstraction (`AuthStore`) and embedded SQLite WAL implementation (`SqliteAuthStore`).

use std::path::Path;

use chrono::{DateTime, Utc};
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AuthError;
use crate::models::{
    region_compliance_framework, AuthAuditEntry, PasskeyChallenge, PasskeyRecord,
    RefreshTokenRecord, SessionRecord, StoredUser, UserProfile, EXPECTED_POSTGRES_SCHEMA_VERSION,
};

/// Storage backend trait implemented by [`SqliteAuthStore`] locally and designed for
/// direct drop-in parity with PostgreSQL 16 (`infra/migrations/0001..0005`).
pub trait AuthStore: Send + Sync {
    /// Returns the applied schema migration version in this store.
    fn schema_version(&self) -> Result<u32, AuthError>;

    /// Creates a new user with optional Argon2id password credential.
    fn create_user(&self, user: &StoredUser) -> Result<(), AuthError>;

    /// Looks up a user by exact `user_id`.
    fn get_user_by_id(&self, user_id: &str) -> Result<Option<StoredUser>, AuthError>;

    /// Looks up a user by case-insensitive normalized email.
    fn get_user_by_email(&self, normalized_email: &str) -> Result<Option<StoredUser>, AuthError>;

    /// Updates a user's sovereign `data_region`, `locale`, and `currency`.
    fn update_user_region_locale(
        &self,
        user_id: &str,
        region: &str,
        locale: &str,
        currency: &str,
        updated_at: DateTime<Utc>,
    ) -> Result<(), AuthError>;

    /// Registers a FIDO2/WebAuthn Passkey credential for a user.
    fn insert_passkey(&self, passkey: &PasskeyRecord) -> Result<(), AuthError>;

    /// Fetches a Passkey by its `credential_id`.
    fn get_passkey(&self, credential_id: &str) -> Result<Option<PasskeyRecord>, AuthError>;

    /// Lists all non-revoked Passkeys for a user.
    fn list_passkeys(&self, user_id: &str) -> Result<Vec<PasskeyRecord>, AuthError>;

    /// Updates a Passkey's monotonic `sign_count` and `last_used_at`.
    fn update_passkey_usage(
        &self,
        credential_id: &str,
        new_sign_count: u32,
        used_at: DateTime<Utc>,
    ) -> Result<(), AuthError>;

    /// Marks a Passkey as revoked.
    fn revoke_passkey(
        &self,
        user_id: &str,
        credential_id: &str,
        revoked_at: DateTime<Utc>,
    ) -> Result<bool, AuthError>;

    /// Persists a one-time WebAuthn authentication challenge.
    fn insert_passkey_challenge(&self, challenge: &PasskeyChallenge) -> Result<(), AuthError>;

    /// Fetches a pending WebAuthn challenge by `challenge_id`.
    fn get_passkey_challenge(
        &self,
        challenge_id: &str,
    ) -> Result<Option<PasskeyChallenge>, AuthError>;

    /// Marks a WebAuthn challenge as consumed so it can never be replayed.
    fn consume_passkey_challenge(
        &self,
        challenge_id: &str,
        consumed_at: DateTime<Utc>,
    ) -> Result<bool, AuthError>;

    /// Creates a new active device session.
    fn create_session(&self, session: &SessionRecord) -> Result<(), AuthError>;

    /// Fetches a session by `session_id`.
    fn get_session(&self, session_id: &str) -> Result<Option<SessionRecord>, AuthError>;

    /// Lists all sessions (active and revoked, newest first) for a user.
    fn list_sessions(&self, user_id: &str) -> Result<Vec<SessionRecord>, AuthError>;

    /// Updates `last_seen_at` on an active session.
    fn touch_session(&self, session_id: &str, seen_at: DateTime<Utc>) -> Result<(), AuthError>;

    /// Revokes a session and all refresh tokens associated with it.
    fn revoke_session(
        &self,
        session_id: &str,
        revoked_at: DateTime<Utc>,
    ) -> Result<bool, AuthError>;

    /// Inserts a SHA-256 hashed refresh token into a token family.
    fn insert_refresh_token(&self, token: &RefreshTokenRecord) -> Result<(), AuthError>;

    /// Looks up a refresh token record by its SHA-256 hex digest.
    fn get_refresh_token_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<RefreshTokenRecord>, AuthError>;

    /// Atomically marks the old refresh token as `used_at` and inserts the rotated successor.
    fn rotate_refresh_token(
        &self,
        old_token_id: &str,
        used_at: DateTime<Utc>,
        new_token: &RefreshTokenRecord,
    ) -> Result<(), AuthError>;

    /// RFC 9700 Reuse Detection: revokes EVERY refresh token in `family_id`, marks
    /// `reuse_detected = true`, and revokes the owning `session_id` atomically.
    fn revoke_token_family_on_reuse(
        &self,
        family_id: &str,
        session_id: &str,
        detected_at: DateTime<Utc>,
    ) -> Result<(), AuthError>;

    /// Appends an immutable authentication audit log record.
    fn append_audit_log(&self, entry: &AuthAuditEntry) -> Result<(), AuthError>;

    /// Lists recent audit log entries for a user (newest first).
    fn list_audit_log(&self, user_id: &str, limit: usize) -> Result<Vec<AuthAuditEntry>, AuthError>;

    /// Builds a hydrated [`UserProfile`] including live active passkey and session counts.
    fn build_user_profile(&self, user: &StoredUser) -> Result<UserProfile, AuthError> {
        let passkeys = self.list_passkeys(&user.user_id)?;
        let sessions = self.list_sessions(&user.user_id)?;
        let active_sessions = sessions.iter().filter(|s| s.is_active).count() as u32;
        Ok(UserProfile {
            user_id: user.user_id.clone(),
            email: user.email.clone(),
            display_name: user.display_name.clone(),
            data_region: user.data_region.clone(),
            compliance_framework: region_compliance_framework(&user.data_region).to_string(),
            locale: user.locale.clone(),
            currency: user.currency.clone(),
            tier: user.tier.clone(),
            passkey_count: passkeys.len() as u32,
            active_session_count: active_sessions,
            created_at: user.created_at,
            updated_at: user.updated_at,
        })
    }
}

/// Embedded SQLite WAL authentication engine ready immediately for local/edge execution.
pub struct SqliteAuthStore {
    conn: Mutex<Connection>,
}

impl SqliteAuthStore {
    /// Opens an in-memory SQLite database initialized with the full `liquid-auth` schema.
    pub fn in_memory() -> Result<Self, AuthError> {
        let conn = Connection::open_in_memory().map_err(map_sql_err)?;
        Self::initialize(conn)
    }

    /// Opens or creates a file-backed SQLite database in WAL mode.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AuthError> {
        let conn = Connection::open(path).map_err(map_sql_err)?;
        Self::initialize(conn)
    }

    fn initialize(conn: Connection) -> Result<Self, AuthError> {
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS schema_migrations (
                version     INTEGER PRIMARY KEY,
                name        TEXT NOT NULL UNIQUE,
                applied_at  TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS users (
                user_id         TEXT PRIMARY KEY,
                email           TEXT NOT NULL UNIQUE COLLATE NOCASE,
                display_name    TEXT NOT NULL,
                data_region     TEXT NOT NULL,
                locale          TEXT NOT NULL,
                currency        TEXT NOT NULL,
                tier            TEXT NOT NULL DEFAULT 'pro',
                created_at      TEXT NOT NULL,
                updated_at      TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS auth_credentials (
                user_id         TEXT PRIMARY KEY REFERENCES users(user_id) ON DELETE CASCADE,
                password_hash   TEXT NOT NULL,
                updated_at      TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS webauthn_passkeys (
                credential_id       TEXT PRIMARY KEY,
                user_id             TEXT NOT NULL REFERENCES users(user_id) ON DELETE CASCADE,
                device_name         TEXT NOT NULL,
                public_key_cose_b64 TEXT NOT NULL,
                sign_count          INTEGER NOT NULL DEFAULT 0,
                transports_json     TEXT NOT NULL,
                created_at          TEXT NOT NULL,
                last_used_at        TEXT,
                revoked_at          TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_passkeys_user ON webauthn_passkeys(user_id);

            CREATE TABLE IF NOT EXISTS webauthn_challenges (
                challenge_id                TEXT PRIMARY KEY,
                user_id                     TEXT NOT NULL REFERENCES users(user_id) ON DELETE CASCADE,
                email                       TEXT NOT NULL,
                challenge_b64               TEXT NOT NULL,
                rp_id                       TEXT NOT NULL,
                allowed_credentials_json    TEXT NOT NULL,
                expires_at                  TEXT NOT NULL,
                consumed_at                 TEXT
            );

            CREATE TABLE IF NOT EXISTS auth_sessions (
                session_id      TEXT PRIMARY KEY,
                user_id         TEXT NOT NULL REFERENCES users(user_id) ON DELETE CASCADE,
                device_label    TEXT NOT NULL,
                auth_method     TEXT NOT NULL,
                data_region     TEXT NOT NULL,
                created_at      TEXT NOT NULL,
                last_seen_at    TEXT NOT NULL,
                expires_at      TEXT NOT NULL,
                revoked_at      TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_sessions_user ON auth_sessions(user_id, created_at DESC);

            CREATE TABLE IF NOT EXISTS refresh_token_families (
                id              TEXT PRIMARY KEY,
                family_id       TEXT NOT NULL,
                session_id      TEXT NOT NULL REFERENCES auth_sessions(session_id) ON DELETE CASCADE,
                user_id         TEXT NOT NULL REFERENCES users(user_id) ON DELETE CASCADE,
                token_hash      TEXT NOT NULL UNIQUE,
                rotated_from    TEXT,
                issued_at       TEXT NOT NULL,
                expires_at      TEXT NOT NULL,
                used_at         TEXT,
                revoked_at      TEXT,
                reuse_detected  INTEGER NOT NULL DEFAULT 0
            );

            CREATE INDEX IF NOT EXISTS idx_refresh_family ON refresh_token_families(family_id);
            CREATE INDEX IF NOT EXISTS idx_refresh_session ON refresh_token_families(session_id);

            CREATE TABLE IF NOT EXISTS auth_audit_log (
                id          TEXT PRIMARY KEY,
                user_id     TEXT,
                session_id  TEXT,
                event_type  TEXT NOT NULL,
                outcome     TEXT NOT NULL,
                data_region TEXT NOT NULL,
                detail      TEXT NOT NULL,
                created_at  TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_audit_user ON auth_audit_log(user_id, created_at DESC);
            ",
        )
        .map_err(map_sql_err)?;

        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
            params![
                EXPECTED_POSTGRES_SCHEMA_VERSION,
                "0005_mcp_proactive_signals",
                now
            ],
        )
        .map_err(map_sql_err)?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }
}

impl AuthStore for SqliteAuthStore {
    fn schema_version(&self) -> Result<u32, AuthError> {
        let conn = self.conn.lock();
        let ver: Option<u32> = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .map_err(map_sql_err)?;
        Ok(ver.unwrap_or(0))
    }

    fn create_user(&self, user: &StoredUser) -> Result<(), AuthError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction().map_err(map_sql_err)?;

        let insert_res = tx.execute(
            "INSERT INTO users (user_id, email, display_name, data_region, locale, currency, tier, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                user.user_id,
                user.email,
                user.display_name,
                user.data_region,
                user.locale,
                user.currency,
                user.tier,
                user.created_at.to_rfc3339(),
                user.updated_at.to_rfc3339(),
            ],
        );

        if let Err(err) = insert_res {
            if let rusqlite::Error::SqliteFailure(sqlite_err, _) = &err {
                if sqlite_err.code == rusqlite::ErrorCode::ConstraintViolation {
                    return Err(AuthError::EmailAlreadyExists(user.email.clone()));
                }
            }
            return Err(map_sql_err(err));
        }

        if let Some(ref hash) = user.password_hash {
            tx.execute(
                "INSERT INTO auth_credentials (user_id, password_hash, updated_at) VALUES (?1, ?2, ?3)",
                params![user.user_id, hash, user.updated_at.to_rfc3339()],
            )
            .map_err(map_sql_err)?;
        }

        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    fn get_user_by_id(&self, user_id: &str) -> Result<Option<StoredUser>, AuthError> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT u.user_id, u.email, u.display_name, u.data_region, u.locale, u.currency, u.tier,
                    c.password_hash, u.created_at, u.updated_at
             FROM users u
             LEFT JOIN auth_credentials c ON c.user_id = u.user_id
             WHERE u.user_id = ?1",
            params![user_id],
            parse_stored_user_row,
        )
        .optional()
        .map_err(map_sql_err)
    }

    fn get_user_by_email(&self, normalized_email: &str) -> Result<Option<StoredUser>, AuthError> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT u.user_id, u.email, u.display_name, u.data_region, u.locale, u.currency, u.tier,
                    c.password_hash, u.created_at, u.updated_at
             FROM users u
             LEFT JOIN auth_credentials c ON c.user_id = u.user_id
             WHERE lower(u.email) = lower(?1)",
            params![normalized_email],
            parse_stored_user_row,
        )
        .optional()
        .map_err(map_sql_err)
    }

    fn update_user_region_locale(
        &self,
        user_id: &str,
        region: &str,
        locale: &str,
        currency: &str,
        updated_at: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        let conn = self.conn.lock();
        let affected = conn
            .execute(
                "UPDATE users SET data_region = ?1, locale = ?2, currency = ?3, updated_at = ?4
                 WHERE user_id = ?5",
                params![region, locale, currency, updated_at.to_rfc3339(), user_id],
            )
            .map_err(map_sql_err)?;
        if affected == 0 {
            return Err(AuthError::UserNotFound(user_id.to_string()));
        }
        Ok(())
    }

    fn insert_passkey(&self, passkey: &PasskeyRecord) -> Result<(), AuthError> {
        let conn = self.conn.lock();
        let transports_json =
            serde_json::to_string(&passkey.transports).map_err(|e| AuthError::StorageError(e.to_string()))?;
        conn.execute(
            "INSERT INTO webauthn_passkeys
             (credential_id, user_id, device_name, public_key_cose_b64, sign_count, transports_json, created_at, last_used_at, revoked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                passkey.credential_id,
                passkey.user_id,
                passkey.device_name,
                passkey.public_key_cose_b64,
                i64::from(passkey.sign_count),
                transports_json,
                passkey.created_at.to_rfc3339(),
                passkey.last_used_at.map(|d| d.to_rfc3339()),
                passkey.revoked_at.map(|d| d.to_rfc3339()),
            ],
        )
        .map_err(map_sql_err)?;
        Ok(())
    }

    fn get_passkey(&self, credential_id: &str) -> Result<Option<PasskeyRecord>, AuthError> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT credential_id, user_id, device_name, public_key_cose_b64, sign_count,
                    transports_json, created_at, last_used_at, revoked_at
             FROM webauthn_passkeys
             WHERE credential_id = ?1",
            params![credential_id],
            parse_passkey_row,
        )
        .optional()
        .map_err(map_sql_err)
    }

    fn list_passkeys(&self, user_id: &str) -> Result<Vec<PasskeyRecord>, AuthError> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT credential_id, user_id, device_name, public_key_cose_b64, sign_count,
                        transports_json, created_at, last_used_at, revoked_at
                 FROM webauthn_passkeys
                 WHERE user_id = ?1 AND revoked_at IS NULL
                 ORDER BY created_at ASC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![user_id], parse_passkey_row)
            .map_err(map_sql_err)?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row.map_err(map_sql_err)?);
        }
        Ok(result)
    }

    fn update_passkey_usage(
        &self,
        credential_id: &str,
        new_sign_count: u32,
        used_at: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        let conn = self.conn.lock();
        let affected = conn
            .execute(
                "UPDATE webauthn_passkeys SET sign_count = ?1, last_used_at = ?2
                 WHERE credential_id = ?3 AND revoked_at IS NULL",
                params![i64::from(new_sign_count), used_at.to_rfc3339(), credential_id],
            )
            .map_err(map_sql_err)?;
        if affected == 0 {
            return Err(AuthError::PasskeyNotFound(credential_id.to_string()));
        }
        Ok(())
    }

    fn revoke_passkey(
        &self,
        user_id: &str,
        credential_id: &str,
        revoked_at: DateTime<Utc>,
    ) -> Result<bool, AuthError> {
        let conn = self.conn.lock();
        let affected = conn
            .execute(
                "UPDATE webauthn_passkeys SET revoked_at = ?1
                 WHERE credential_id = ?2 AND user_id = ?3 AND revoked_at IS NULL",
                params![revoked_at.to_rfc3339(), credential_id, user_id],
            )
            .map_err(map_sql_err)?;
        Ok(affected > 0)
    }

    fn insert_passkey_challenge(&self, challenge: &PasskeyChallenge) -> Result<(), AuthError> {
        let conn = self.conn.lock();
        let allowed_json = serde_json::to_string(&challenge.allowed_credential_ids)
            .map_err(|e| AuthError::StorageError(e.to_string()))?;
        conn.execute(
            "INSERT INTO webauthn_challenges
             (challenge_id, user_id, email, challenge_b64, rp_id, allowed_credentials_json, expires_at, consumed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL)",
            params![
                challenge.challenge_id,
                challenge.user_id,
                challenge.email,
                challenge.challenge_b64,
                challenge.rp_id,
                allowed_json,
                challenge.expires_at.to_rfc3339(),
            ],
        )
        .map_err(map_sql_err)?;
        Ok(())
    }

    fn get_passkey_challenge(
        &self,
        challenge_id: &str,
    ) -> Result<Option<PasskeyChallenge>, AuthError> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT challenge_id, user_id, email, challenge_b64, rp_id, allowed_credentials_json, expires_at
             FROM webauthn_challenges
             WHERE challenge_id = ?1 AND consumed_at IS NULL",
            params![challenge_id],
            |row| {
                let allowed_str: String = row.get(5)?;
                let allowed_credential_ids: Vec<String> =
                    serde_json::from_str(&allowed_str).unwrap_or_default();
                let expires_raw: String = row.get(6)?;
                let expires_at = parse_rfc3339_sql(&expires_raw)?;
                Ok(PasskeyChallenge {
                    challenge_id: row.get(0)?,
                    user_id: row.get(1)?,
                    email: row.get(2)?,
                    challenge_b64: row.get(3)?,
                    rp_id: row.get(4)?,
                    allowed_credential_ids,
                    expires_at,
                })
            },
        )
        .optional()
        .map_err(map_sql_err)
    }

    fn consume_passkey_challenge(
        &self,
        challenge_id: &str,
        consumed_at: DateTime<Utc>,
    ) -> Result<bool, AuthError> {
        let conn = self.conn.lock();
        let affected = conn
            .execute(
                "UPDATE webauthn_challenges SET consumed_at = ?1
                 WHERE challenge_id = ?2 AND consumed_at IS NULL",
                params![consumed_at.to_rfc3339(), challenge_id],
            )
            .map_err(map_sql_err)?;
        Ok(affected > 0)
    }

    fn create_session(&self, session: &SessionRecord) -> Result<(), AuthError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO auth_sessions
             (session_id, user_id, device_label, auth_method, data_region, created_at, last_seen_at, expires_at, revoked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                session.session_id,
                session.user_id,
                session.device_label,
                session.auth_method,
                session.data_region,
                session.created_at.to_rfc3339(),
                session.last_seen_at.to_rfc3339(),
                session.expires_at.to_rfc3339(),
                session.revoked_at.map(|d| d.to_rfc3339()),
            ],
        )
        .map_err(map_sql_err)?;
        Ok(())
    }

    fn get_session(&self, session_id: &str) -> Result<Option<SessionRecord>, AuthError> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT session_id, user_id, device_label, auth_method, data_region,
                    created_at, last_seen_at, expires_at, revoked_at
             FROM auth_sessions
             WHERE session_id = ?1",
            params![session_id],
            parse_session_row,
        )
        .optional()
        .map_err(map_sql_err)
    }

    fn list_sessions(&self, user_id: &str) -> Result<Vec<SessionRecord>, AuthError> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT session_id, user_id, device_label, auth_method, data_region,
                        created_at, last_seen_at, expires_at, revoked_at
                 FROM auth_sessions
                 WHERE user_id = ?1
                 ORDER BY created_at DESC",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![user_id], parse_session_row)
            .map_err(map_sql_err)?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row.map_err(map_sql_err)?);
        }
        Ok(result)
    }

    fn touch_session(&self, session_id: &str, seen_at: DateTime<Utc>) -> Result<(), AuthError> {
        let conn = self.conn.lock();
        conn.execute(
            "UPDATE auth_sessions SET last_seen_at = ?1 WHERE session_id = ?2",
            params![seen_at.to_rfc3339(), session_id],
        )
        .map_err(map_sql_err)?;
        Ok(())
    }

    fn revoke_session(
        &self,
        session_id: &str,
        revoked_at: DateTime<Utc>,
    ) -> Result<bool, AuthError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction().map_err(map_sql_err)?;
        let ts = revoked_at.to_rfc3339();
        let affected = tx
            .execute(
                "UPDATE auth_sessions SET revoked_at = COALESCE(revoked_at, ?1) WHERE session_id = ?2",
                params![ts, session_id],
            )
            .map_err(map_sql_err)?;
        tx.execute(
            "UPDATE refresh_token_families SET revoked_at = COALESCE(revoked_at, ?1) WHERE session_id = ?2",
            params![ts, session_id],
        )
        .map_err(map_sql_err)?;
        tx.commit().map_err(map_sql_err)?;
        Ok(affected > 0)
    }

    fn insert_refresh_token(&self, token: &RefreshTokenRecord) -> Result<(), AuthError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO refresh_token_families
             (id, family_id, session_id, user_id, token_hash, rotated_from, issued_at, expires_at, used_at, revoked_at, reuse_detected)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                token.id,
                token.family_id,
                token.session_id,
                token.user_id,
                token.token_hash,
                token.rotated_from,
                token.issued_at.to_rfc3339(),
                token.expires_at.to_rfc3339(),
                token.used_at.map(|d| d.to_rfc3339()),
                token.revoked_at.map(|d| d.to_rfc3339()),
                i32::from(token.reuse_detected),
            ],
        )
        .map_err(map_sql_err)?;
        Ok(())
    }

    fn get_refresh_token_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<RefreshTokenRecord>, AuthError> {
        let conn = self.conn.lock();
        conn.query_row(
            "SELECT id, family_id, session_id, user_id, token_hash, rotated_from,
                    issued_at, expires_at, used_at, revoked_at, reuse_detected
             FROM refresh_token_families
             WHERE token_hash = ?1",
            params![token_hash],
            |row| {
                let issued_raw: String = row.get(6)?;
                let expires_raw: String = row.get(7)?;
                let used_raw: Option<String> = row.get(8)?;
                let revoked_raw: Option<String> = row.get(9)?;
                let reuse_int: i32 = row.get(10)?;
                Ok(RefreshTokenRecord {
                    id: row.get(0)?,
                    family_id: row.get(1)?,
                    session_id: row.get(2)?,
                    user_id: row.get(3)?,
                    token_hash: row.get(4)?,
                    rotated_from: row.get(5)?,
                    issued_at: parse_rfc3339_sql(&issued_raw)?,
                    expires_at: parse_rfc3339_sql(&expires_raw)?,
                    used_at: used_raw.as_deref().map(parse_rfc3339_sql).transpose()?,
                    revoked_at: revoked_raw.as_deref().map(parse_rfc3339_sql).transpose()?,
                    reuse_detected: reuse_int != 0,
                })
            },
        )
        .optional()
        .map_err(map_sql_err)
    }

    fn rotate_refresh_token(
        &self,
        old_token_id: &str,
        used_at: DateTime<Utc>,
        new_token: &RefreshTokenRecord,
    ) -> Result<(), AuthError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction().map_err(map_sql_err)?;
        tx.execute(
            "UPDATE refresh_token_families SET used_at = ?1 WHERE id = ?2",
            params![used_at.to_rfc3339(), old_token_id],
        )
        .map_err(map_sql_err)?;
        tx.execute(
            "INSERT INTO refresh_token_families
             (id, family_id, session_id, user_id, token_hash, rotated_from, issued_at, expires_at, used_at, revoked_at, reuse_detected)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, 0)",
            params![
                new_token.id,
                new_token.family_id,
                new_token.session_id,
                new_token.user_id,
                new_token.token_hash,
                new_token.rotated_from,
                new_token.issued_at.to_rfc3339(),
                new_token.expires_at.to_rfc3339(),
            ],
        )
        .map_err(map_sql_err)?;
        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    fn revoke_token_family_on_reuse(
        &self,
        family_id: &str,
        session_id: &str,
        detected_at: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction().map_err(map_sql_err)?;
        let ts = detected_at.to_rfc3339();
        tx.execute(
            "UPDATE refresh_token_families
             SET revoked_at = COALESCE(revoked_at, ?1), reuse_detected = 1
             WHERE family_id = ?2",
            params![ts, family_id],
        )
        .map_err(map_sql_err)?;
        tx.execute(
            "UPDATE auth_sessions
             SET revoked_at = COALESCE(revoked_at, ?1)
             WHERE session_id = ?2",
            params![ts, session_id],
        )
        .map_err(map_sql_err)?;
        tx.commit().map_err(map_sql_err)?;
        Ok(())
    }

    fn append_audit_log(&self, entry: &AuthAuditEntry) -> Result<(), AuthError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO auth_audit_log (id, user_id, session_id, event_type, outcome, data_region, detail, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                entry.id,
                entry.user_id,
                entry.session_id,
                entry.event_type,
                entry.outcome,
                entry.data_region,
                entry.detail,
                entry.created_at.to_rfc3339(),
            ],
        )
        .map_err(map_sql_err)?;
        Ok(())
    }

    fn list_audit_log(&self, user_id: &str, limit: usize) -> Result<Vec<AuthAuditEntry>, AuthError> {
        let conn = self.conn.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, user_id, session_id, event_type, outcome, data_region, detail, created_at
                 FROM auth_audit_log
                 WHERE user_id = ?1
                 ORDER BY created_at DESC
                 LIMIT ?2",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![user_id, limit as i64], |row| {
                let created_raw: String = row.get(7)?;
                Ok(AuthAuditEntry {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    session_id: row.get(2)?,
                    event_type: row.get(3)?,
                    outcome: row.get(4)?,
                    data_region: row.get(5)?,
                    detail: row.get(6)?,
                    created_at: parse_rfc3339_sql(&created_raw)?,
                })
            })
            .map_err(map_sql_err)?;
        let mut entries = Vec::new();
        for row in rows {
            entries.push(row.map_err(map_sql_err)?);
        }
        Ok(entries)
    }
}

fn map_sql_err(err: rusqlite::Error) -> AuthError {
    AuthError::StorageError(err.to_string())
}

fn parse_rfc3339_sql(raw: &str) -> Result<DateTime<Utc>, rusqlite::Error> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(
                0,
                rusqlite::types::Type::Text,
                Box::new(e),
            )
        })
}

fn parse_stored_user_row(row: &rusqlite::Row<'_>) -> Result<StoredUser, rusqlite::Error> {
    let created_raw: String = row.get(8)?;
    let updated_raw: String = row.get(9)?;
    Ok(StoredUser {
        user_id: row.get(0)?,
        email: row.get(1)?,
        display_name: row.get(2)?,
        data_region: row.get(3)?,
        locale: row.get(4)?,
        currency: row.get(5)?,
        tier: row.get(6)?,
        password_hash: row.get(7)?,
        created_at: parse_rfc3339_sql(&created_raw)?,
        updated_at: parse_rfc3339_sql(&updated_raw)?,
    })
}

fn parse_passkey_row(row: &rusqlite::Row<'_>) -> Result<PasskeyRecord, rusqlite::Error> {
    let sign_count_i64: i64 = row.get(4)?;
    let transports_json: String = row.get(5)?;
    let transports: Vec<String> = serde_json::from_str(&transports_json).unwrap_or_default();
    let created_raw: String = row.get(6)?;
    let last_used_raw: Option<String> = row.get(7)?;
    let revoked_raw: Option<String> = row.get(8)?;
    Ok(PasskeyRecord {
        credential_id: row.get(0)?,
        user_id: row.get(1)?,
        device_name: row.get(2)?,
        public_key_cose_b64: row.get(3)?,
        sign_count: u32::try_from(sign_count_i64).unwrap_or(0),
        transports,
        created_at: parse_rfc3339_sql(&created_raw)?,
        last_used_at: last_used_raw
            .as_deref()
            .map(parse_rfc3339_sql)
            .transpose()?,
        revoked_at: revoked_raw
            .as_deref()
            .map(parse_rfc3339_sql)
            .transpose()?,
    })
}

fn parse_session_row(row: &rusqlite::Row<'_>) -> Result<SessionRecord, rusqlite::Error> {
    let created_raw: String = row.get(5)?;
    let last_seen_raw: String = row.get(6)?;
    let expires_raw: String = row.get(7)?;
    let revoked_raw: Option<String> = row.get(8)?;
    let expires_at = parse_rfc3339_sql(&expires_raw)?;
    let revoked_at = revoked_raw
        .as_deref()
        .map(parse_rfc3339_sql)
        .transpose()?;
    let is_active = revoked_at.is_none() && Utc::now() < expires_at;
    Ok(SessionRecord {
        session_id: row.get(0)?,
        user_id: row.get(1)?,
        device_label: row.get(2)?,
        auth_method: row.get(3)?,
        data_region: row.get(4)?,
        created_at: parse_rfc3339_sql(&created_raw)?,
        last_seen_at: parse_rfc3339_sql(&last_seen_raw)?,
        expires_at,
        revoked_at,
        is_active,
    })
}
