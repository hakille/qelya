//! Domain models, multi-region residency definitions, JWT claims, and PostgreSQL configuration.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::AuthError;

/// Supported sovereign data-residency regions across Liquid Cards OS cells.
pub const SUPPORTED_REGIONS: &[&str] = &[
    "eu-west-paris",
    "us-east-virginia",
    "ap-northeast-tokyo",
    "af-west-dakar",
];

/// Latest PostgreSQL 16 migration schema version expected from `infra/migrations/0001..0005`.
pub const EXPECTED_POSTGRES_SCHEMA_VERSION: u32 = 5;

/// Deterministic demo user identifier seeded by [`crate::AuthService::seed_demo_account`].
pub const DEMO_USER_ID: &str = "usr_demo";
pub const DEMO_EMAIL: &str = "alex@qelya.app";
pub const DEMO_PASSWORD: &str = "Liquid2026!";
pub const DEMO_DISPLAY_NAME: &str = "Alex Moreau";
pub const DEMO_REGION: &str = "eu-west-paris";
pub const DEMO_LOCALE: &str = "fr-FR";
pub const DEMO_CURRENCY: &str = "EUR";

/// Validates that a `data_region` string matches one of the active global cells.
pub fn validate_region(region: &str) -> Result<String, AuthError> {
    let normalized = region.trim().to_ascii_lowercase();
    if SUPPORTED_REGIONS.contains(&normalized.as_str()) {
        Ok(normalized)
    } else {
        Err(AuthError::InvalidRegion(region.to_string()))
    }
}

/// Validates a 3-character ISO-4217 currency code.
pub fn validate_currency(currency: &str) -> Result<String, AuthError> {
    let normalized = currency.trim().to_ascii_uppercase();
    if normalized.len() == 3 && normalized.bytes().all(|b| b.is_ascii_uppercase()) {
        Ok(normalized)
    } else {
        Err(AuthError::InvalidCurrency(currency.to_string()))
    }
}

/// Returns the data-protection compliance regime for a validated region.
#[must_use]
pub fn region_compliance_framework(region: &str) -> &'static str {
    match region {
        "eu-west-paris" => "GDPR (EU)",
        "us-east-virginia" => "CCPA / CPRA (US)",
        "ap-northeast-tokyo" => "APPI (Japan)",
        "af-west-dakar" => "CEDEAO / CDP (Senegal)",
        _ => "LOCAL",
    }
}

/// Public user profile returned by authentication and residency endpoints.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UserProfile {
    pub user_id: String,
    pub email: String,
    pub display_name: String,
    pub data_region: String,
    pub compliance_framework: String,
    pub locale: String,
    pub currency: String,
    pub tier: String,
    pub passkey_count: u32,
    pub active_session_count: u32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Registered FIDO2 / WebAuthn Passkey credential metadata.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PasskeyRecord {
    pub credential_id: String,
    pub user_id: String,
    pub device_name: String,
    pub public_key_cose_b64: String,
    pub sign_count: u32,
    pub transports: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
}

/// One-time WebAuthn authentication challenge issued by `begin_passkey_auth`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PasskeyChallenge {
    pub challenge_id: String,
    pub user_id: String,
    pub email: String,
    pub challenge_b64: String,
    pub rp_id: String,
    pub allowed_credential_ids: Vec<String>,
    pub expires_at: DateTime<Utc>,
}

/// Active or revoked user device session.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionRecord {
    pub session_id: String,
    pub user_id: String,
    pub device_label: String,
    pub auth_method: String,
    pub data_region: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub is_active: bool,
}

/// Verified HMAC-SHA256 JWT access token claims.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TokenClaims {
    /// Subject (`user_id`).
    pub sub: String,
    /// Verified user email.
    pub email: String,
    /// Sovereign data-residency region (`eu-west-paris`, etc.).
    pub region: String,
    /// Bound session identifier (`session_id`).
    pub sid: String,
    /// Unique JWT ID.
    pub jti: String,
    /// Token issuer (`liquid-cards-os`).
    pub iss: String,
    /// Issued-at Unix timestamp (seconds).
    pub iat: i64,
    /// Expiration Unix timestamp (seconds).
    pub exp: i64,
}

/// Token bundle issued upon registration, login, passkey auth, or refresh rotation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in_secs: i64,
    pub refresh_expires_in_secs: i64,
    pub session_id: String,
    pub family_id: String,
}

/// Full authentication response combining profile, active session, and issued tokens.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthResult {
    pub user: UserProfile,
    pub session: SessionRecord,
    pub tokens: AuthTokens,
}

/// Append-only authentication security audit record.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthAuditEntry {
    pub id: String,
    pub user_id: Option<String>,
    pub session_id: Option<String>,
    pub event_type: String,
    pub outcome: String,
    pub data_region: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
}

/// Result of seeding the demo account (`usr_demo`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DemoSeedResult {
    pub user: UserProfile,
    pub passkeys: Vec<PasskeyRecord>,
    pub sessions: Vec<SessionRecord>,
    pub primary_tokens: AuthTokens,
}

/// Internal stored refresh token row (stores only the SHA-256 hex digest, never the raw token).
#[derive(Debug, Clone)]
pub struct RefreshTokenRecord {
    pub id: String,
    pub family_id: String,
    pub session_id: String,
    pub user_id: String,
    pub token_hash: String,
    pub rotated_from: Option<String>,
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub reuse_detected: bool,
}

/// Internal stored user row including Argon2id PHC hash.
#[derive(Debug, Clone)]
pub struct StoredUser {
    pub user_id: String,
    pub email: String,
    pub display_name: String,
    pub data_region: String,
    pub locale: String,
    pub currency: String,
    pub tier: String,
    pub password_hash: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Production PostgreSQL 16 configuration parsed from `DATABASE_URL` with
/// schema migration version verification against `infra/migrations/0001..0005`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PostgresAuthConfig {
    pub database_url: String,
    pub data_region: String,
    pub pool_max_connections: u32,
    pub ssl_mode: String,
    pub expected_schema_version: u32,
    pub verified_schema_version: Option<u32>,
}

impl PostgresAuthConfig {
    /// Reads PostgreSQL configuration from environment variables:
    /// - `DATABASE_URL` (required, must start with `postgres://` or `postgresql://`)
    /// - `LIQUID_DATA_REGION` (optional, defaults to `eu-west-paris`)
    /// - `LIQUID_PG_MAX_CONNECTIONS` (optional, defaults to `40`)
    pub fn from_env() -> Result<Self, AuthError> {
        let database_url = std::env::var("DATABASE_URL").map_err(|_| {
            AuthError::DatabaseConfigError(
                "DATABASE_URL environment variable is not set".to_string(),
            )
        })?;

        let region = std::env::var("LIQUID_DATA_REGION")
            .unwrap_or_else(|_| DEMO_REGION.to_string());
        let max_conns = std::env::var("LIQUID_PG_MAX_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(40);

        Self::from_url(database_url, &region, max_conns)
    }

    /// Constructs and validates a `PostgresAuthConfig` from an explicit connection URL.
    pub fn from_url(
        database_url: impl Into<String>,
        data_region: &str,
        pool_max_connections: u32,
    ) -> Result<Self, AuthError> {
        let url = database_url.into().trim().to_string();
        if !(url.starts_with("postgres://") || url.starts_with("postgresql://")) {
            return Err(AuthError::DatabaseConfigError(
                "DATABASE_URL must use the postgres:// or postgresql:// scheme".to_string(),
            ));
        }
        if pool_max_connections == 0 {
            return Err(AuthError::DatabaseConfigError(
                "pool_max_connections must be greater than 0".to_string(),
            ));
        }
        let region = validate_region(data_region)?;
        let ssl_mode = extract_query_param(&url, "sslmode").unwrap_or_else(|| "require".to_string());

        Ok(Self {
            database_url: url,
            data_region: region,
            pool_max_connections,
            ssl_mode,
            expected_schema_version: EXPECTED_POSTGRES_SCHEMA_VERSION,
            verified_schema_version: None,
        })
    }

    /// Verifies that the PostgreSQL `schema_migrations` version satisfies the minimum
    /// expected version (`0005_mcp_proactive_signals.sql`).
    pub fn verify_schema_version(&mut self, applied_version: u32) -> Result<u32, AuthError> {
        if applied_version < self.expected_schema_version {
            return Err(AuthError::DatabaseConfigError(format!(
                "PostgreSQL schema version {} is older than required version {}; run infra/migrations/0001..0005",
                applied_version, self.expected_schema_version
            )));
        }
        self.verified_schema_version = Some(applied_version);
        Ok(applied_version)
    }

    /// Returns a log-safe connection string with embedded credentials redacted.
    #[must_use]
    pub fn masked_url(&self) -> String {
        if let Some(scheme_idx) = self.database_url.find("://") {
            let after_scheme = &self.database_url[scheme_idx + 3..];
            if let Some(at_idx) = after_scheme.find('@') {
                return format!(
                    "{}://***@{}",
                    &self.database_url[..scheme_idx],
                    &after_scheme[at_idx + 1..]
                );
            }
        }
        self.database_url.clone()
    }
}

fn extract_query_param(url: &str, key: &str) -> Option<String> {
    let (_, query) = url.split_once('?')?;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key && !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}
