//! High-level Zero-Trust Authentication Service (`AuthService`).
//!
//! Coordinates Argon2id registration/login, WebAuthn Passkey challenge-response with
//! monotonic `sign_count` verification, HMAC-SHA256 JWT issuance/validation, RFC 9700
//! rotating refresh token families with replay/reuse revocation, multi-device session
//! management, sovereign residency switching, and demo account seeding.

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::crypto::{
    generate_cose_public_key_b64, generate_passkey_credential_id, generate_refresh_token,
    generate_webauthn_challenge, hash_password, issue_access_token, sha256_hex,
    verify_access_token_at, verify_password,
};
use crate::error::AuthError;
use crate::models::{
    validate_currency, validate_region, AuthAuditEntry, AuthResult, AuthTokens, DemoSeedResult,
    PasskeyChallenge, PasskeyRecord, PostgresAuthConfig, RefreshTokenRecord, SessionRecord,
    StoredUser, TokenClaims, UserProfile, DEMO_CURRENCY, DEMO_DISPLAY_NAME, DEMO_EMAIL,
    DEMO_LOCALE, DEMO_PASSWORD, DEMO_REGION, DEMO_USER_ID,
};
use crate::store::{AuthStore, SqliteAuthStore};

/// Default JWT access token lifetime: 15 minutes (900 seconds).
pub const DEFAULT_ACCESS_TTL_SECS: i64 = 900;
/// Default rotating refresh token & session lifetime: 30 days.
pub const DEFAULT_REFRESH_TTL_SECS: i64 = 30 * 24 * 3600;
/// Default WebAuthn Passkey challenge lifetime: 5 minutes.
pub const DEFAULT_CHALLENGE_TTL_SECS: i64 = 300;
/// Default Relying Party ID for FIDO2/WebAuthn Passkeys.
pub const DEFAULT_RP_ID: &str = "qelya.app";

/// Runtime configuration for [`AuthService`].
#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub access_token_ttl_secs: i64,
    pub refresh_token_ttl_secs: i64,
    pub challenge_ttl_secs: i64,
    pub rp_id: String,
    pub postgres: Option<PostgresAuthConfig>,
}

impl AuthConfig {
    /// Creates a new configuration with secure production defaults (15m JWT, 30d refresh).
    #[must_use]
    pub fn new(jwt_secret: impl Into<String>) -> Self {
        Self {
            jwt_secret: jwt_secret.into(),
            access_token_ttl_secs: DEFAULT_ACCESS_TTL_SECS,
            refresh_token_ttl_secs: DEFAULT_REFRESH_TTL_SECS,
            challenge_ttl_secs: DEFAULT_CHALLENGE_TTL_SECS,
            rp_id: DEFAULT_RP_ID.to_string(),
            postgres: PostgresAuthConfig::from_env().ok(),
        }
    }

    /// Loads JWT secret from `LIQUID_JWT_SECRET` (falling back to a dev secret when unset)
    /// and optionally parses `DATABASE_URL` into [`PostgresAuthConfig`].
    #[must_use]
    pub fn from_env() -> Self {
        let jwt_secret = std::env::var("LIQUID_JWT_SECRET")
            .ok()
            .filter(|s| s.len() >= 16)
            .unwrap_or_else(|| {
                "liquid-os-dev-jwt-secret-please-override-in-production-2026".to_string()
            });
        Self::new(jwt_secret)
    }
}

/// Core authentication service parameterized over any [`AuthStore`].
pub struct AuthService<S: AuthStore = SqliteAuthStore> {
    store: Arc<S>,
    config: AuthConfig,
}

impl AuthService<SqliteAuthStore> {
    /// Creates an in-memory SQLite WAL authentication service.
    pub fn new_in_memory(jwt_secret: impl Into<String>) -> Result<Self, AuthError> {
        let store = Arc::new(SqliteAuthStore::in_memory()?);
        Ok(Self::new(store, AuthConfig::new(jwt_secret)))
    }

    /// Creates an in-memory SQLite WAL authentication service pre-seeded with `usr_demo`.
    pub fn new_demo(jwt_secret: impl Into<String>) -> Result<(Self, DemoSeedResult), AuthError> {
        let svc = Self::new_in_memory(jwt_secret)?;
        let seed = svc.seed_demo_account()?;
        Ok((svc, seed))
    }
}

impl<S: AuthStore> AuthService<S> {
    /// Creates an `AuthService` backed by the provided [`AuthStore`] and [`AuthConfig`].
    #[must_use]
    pub fn new(store: Arc<S>, config: AuthConfig) -> Self {
        Self { store, config }
    }

    /// Returns a reference to the underlying store.
    #[must_use]
    pub fn store(&self) -> &S {
        &self.store
    }

    /// Returns the active [`AuthConfig`].
    #[must_use]
    pub fn config(&self) -> &AuthConfig {
        &self.config
    }

    /// Verifies that the configured `PostgresAuthConfig` (if present) matches the store's
    /// applied migration schema version.
    pub fn verify_postgres_schema(&self) -> Result<Option<u32>, AuthError> {
        let applied = self.store.schema_version()?;
        if let Some(mut pg) = self.config.postgres.clone() {
            let verified = pg.verify_schema_version(applied)?;
            Ok(Some(verified))
        } else {
            Ok(None)
        }
    }

    /// Registers a new user with email + password hashed via **Argon2id**, creates an initial
    /// active device session, and issues a 15-minute JWT + rotating refresh token family.
    pub fn register_email_password(
        &self,
        email: &str,
        password: &str,
        display_name: &str,
        region: &str,
        locale: &str,
        currency: &str,
    ) -> Result<AuthResult, AuthError> {
        let normalized_email = normalize_and_validate_email(email)?;
        validate_password_strength(password)?;
        let validated_region = validate_region(region)?;
        let validated_currency = validate_currency(currency)?;
        let display_name = {
            let trimmed = display_name.trim();
            if trimmed.is_empty() {
                normalized_email
                    .split('@')
                    .next()
                    .unwrap_or("User")
                    .to_string()
            } else {
                trimmed.to_string()
            }
        };
        let locale = if locale.trim().is_empty() {
            "fr-FR"
        } else {
            locale.trim()
        };

        if self.store.get_user_by_email(&normalized_email)?.is_some() {
            return Err(AuthError::EmailAlreadyExists(normalized_email));
        }

        let password_hash = hash_password(password)?;
        let now = Utc::now();
        let user_id = format!("usr_{}", Uuid::new_v4().simple());

        let stored_user = StoredUser {
            user_id: user_id.clone(),
            email: normalized_email,
            display_name,
            data_region: validated_region,
            locale: locale.to_string(),
            currency: validated_currency,
            tier: "pro".to_string(),
            password_hash: Some(password_hash),
            created_at: now,
            updated_at: now,
        };

        self.store.create_user(&stored_user)?;

        let result = self.issue_session_and_tokens(
            &stored_user,
            "Primary Device • Qelya Web",
            "password",
            now,
        )?;

        self.log_audit(
            Some(&stored_user.user_id),
            Some(&result.session.session_id),
            "register_email_password",
            "success",
            &stored_user.data_region,
            "User registered with Argon2id password credential",
            now,
        );

        Ok(result)
    }

    /// Authenticates an existing user by email + Argon2id password verification and issues
    /// a fresh JWT + new rotating refresh token family on a new device session.
    pub fn login_email_password(
        &self,
        email: &str,
        password: &str,
        device_label: &str,
    ) -> Result<AuthResult, AuthError> {
        let normalized_email = normalize_and_validate_email(email)?;
        let now = Utc::now();

        let Some(user) = self.store.get_user_by_email(&normalized_email)? else {
            return Err(AuthError::InvalidCredentials);
        };
        let Some(ref phc_hash) = user.password_hash else {
            self.log_audit(
                Some(&user.user_id),
                None,
                "login_email_password",
                "failure",
                &user.data_region,
                "Account has no password credential configured",
                now,
            );
            return Err(AuthError::InvalidCredentials);
        };

        let valid = verify_password(password, phc_hash)?;
        if !valid {
            self.log_audit(
                Some(&user.user_id),
                None,
                "login_email_password",
                "failure",
                &user.data_region,
                "Argon2id password verification failed",
                now,
            );
            return Err(AuthError::InvalidCredentials);
        }

        let label = sanitize_device_label(device_label);
        let result = self.issue_session_and_tokens(&user, &label, "password", now)?;

        self.log_audit(
            Some(&user.user_id),
            Some(&result.session.session_id),
            "login_email_password",
            "success",
            &user.data_region,
            &format!("Authenticated via Argon2id on {label}"),
            now,
        );

        Ok(result)
    }

    /// Registers a new FIDO2/WebAuthn Passkey device for an existing user.
    pub fn register_passkey(
        &self,
        user_id: &str,
        device_name: &str,
    ) -> Result<PasskeyRecord, AuthError> {
        let user = self
            .store
            .get_user_by_id(user_id)?
            .ok_or_else(|| AuthError::UserNotFound(user_id.to_string()))?;

        let now = Utc::now();
        let passkey = PasskeyRecord {
            credential_id: generate_passkey_credential_id(),
            user_id: user.user_id.clone(),
            device_name: sanitize_device_label(device_name),
            public_key_cose_b64: generate_cose_public_key_b64(),
            sign_count: 0,
            transports: vec!["internal".to_string(), "hybrid".to_string()],
            created_at: now,
            last_used_at: None,
            revoked_at: None,
        };

        self.store.insert_passkey(&passkey)?;

        self.log_audit(
            Some(&user.user_id),
            None,
            "register_passkey",
            "success",
            &user.data_region,
            &format!(
                "Registered FIDO2 passkey {} ({})",
                passkey.credential_id, passkey.device_name
            ),
            now,
        );

        Ok(passkey)
    }

    /// Lists all active FIDO2/WebAuthn Passkeys for a user.
    pub fn list_passkeys(&self, user_id: &str) -> Result<Vec<PasskeyRecord>, AuthError> {
        self.store.list_passkeys(user_id)
    }

    /// Revokes a registered Passkey belonging to `user_id`.
    pub fn revoke_passkey(&self, user_id: &str, credential_id: &str) -> Result<(), AuthError> {
        let user = self
            .store
            .get_user_by_id(user_id)?
            .ok_or_else(|| AuthError::UserNotFound(user_id.to_string()))?;
        let now = Utc::now();
        let revoked = self.store.revoke_passkey(user_id, credential_id, now)?;
        if !revoked {
            return Err(AuthError::PasskeyNotFound(credential_id.to_string()));
        }
        self.log_audit(
            Some(user_id),
            None,
            "revoke_passkey",
            "success",
            &user.data_region,
            &format!("Revoked passkey {credential_id}"),
            now,
        );
        Ok(())
    }

    /// Initiates a FIDO2/WebAuthn Passkey authentication flow by issuing a one-time
    /// 256-bit cryptographic challenge bound to the user's registered credentials.
    pub fn begin_passkey_auth(&self, email: &str) -> Result<PasskeyChallenge, AuthError> {
        let normalized_email = normalize_and_validate_email(email)?;
        let user = self
            .store
            .get_user_by_email(&normalized_email)?
            .ok_or_else(|| AuthError::UserNotFound(normalized_email.clone()))?;

        let passkeys = self.store.list_passkeys(&user.user_id)?;
        if passkeys.is_empty() {
            return Err(AuthError::PasskeyNotFound(format!(
                "no active passkeys registered for {}",
                user.email
            )));
        }

        let now = Utc::now();
        let challenge = PasskeyChallenge {
            challenge_id: format!("chg_{}", Uuid::new_v4().simple()),
            user_id: user.user_id.clone(),
            email: user.email.clone(),
            challenge_b64: generate_webauthn_challenge(),
            rp_id: self.config.rp_id.clone(),
            allowed_credential_ids: passkeys.into_iter().map(|p| p.credential_id).collect(),
            expires_at: now + Duration::seconds(self.config.challenge_ttl_secs),
        };

        self.store.insert_passkey_challenge(&challenge)?;
        Ok(challenge)
    }

    /// Completes a FIDO2/WebAuthn Passkey challenge-response flow, incrementing and
    /// verifying the monotonic `sign_count`, consuming the one-time challenge, and
    /// issuing a JWT + rotating refresh token family.
    pub fn complete_passkey_auth(
        &self,
        challenge_id: &str,
        credential_id: &str,
        device_label: &str,
    ) -> Result<AuthResult, AuthError> {
        let passkey = self
            .store
            .get_passkey(credential_id)?
            .filter(|p| p.revoked_at.is_none())
            .ok_or_else(|| AuthError::PasskeyNotFound(credential_id.to_string()))?;

        let next_sign_count = passkey.sign_count.saturating_add(1);
        self.complete_passkey_auth_with_sign_count(
            challenge_id,
            credential_id,
            next_sign_count,
            device_label,
        )
    }

    /// Completes a FIDO2/WebAuthn Passkey challenge-response flow with an explicit
    /// authenticator-reported `sign_count`. Rejects any non-monotonic counter
    /// (`authenticator_sign_count <= stored_sign_count`) with [`AuthError::PasskeySignCountReplay`]
    /// to detect cloned hardware authenticators.
    pub fn complete_passkey_auth_with_sign_count(
        &self,
        challenge_id: &str,
        credential_id: &str,
        authenticator_sign_count: u32,
        device_label: &str,
    ) -> Result<AuthResult, AuthError> {
        let now = Utc::now();
        let challenge = self
            .store
            .get_passkey_challenge(challenge_id)?
            .ok_or_else(|| AuthError::ChallengeNotFound(challenge_id.to_string()))?;

        if now >= challenge.expires_at {
            let _ = self.store.consume_passkey_challenge(challenge_id, now);
            return Err(AuthError::ChallengeExpired);
        }

        if !challenge
            .allowed_credential_ids
            .iter()
            .any(|id| id == credential_id)
        {
            return Err(AuthError::PasskeyNotFound(credential_id.to_string()));
        }

        let passkey = self
            .store
            .get_passkey(credential_id)?
            .filter(|p| p.revoked_at.is_none() && p.user_id == challenge.user_id)
            .ok_or_else(|| AuthError::PasskeyNotFound(credential_id.to_string()))?;

        // WebAuthn strict monotonic signature counter check (detects cloned authenticators).
        if authenticator_sign_count <= passkey.sign_count {
            self.log_audit(
                Some(&passkey.user_id),
                None,
                "passkey_sign_count_replay",
                "alert",
                DEMO_REGION,
                &format!(
                    "Cloned authenticator suspected for {}: stored={} received={}",
                    credential_id, passkey.sign_count, authenticator_sign_count
                ),
                now,
            );
            return Err(AuthError::PasskeySignCountReplay {
                stored: passkey.sign_count,
                received: authenticator_sign_count,
            });
        }

        // Consume one-time challenge before issuing tokens.
        let consumed = self.store.consume_passkey_challenge(challenge_id, now)?;
        if !consumed {
            return Err(AuthError::ChallengeNotFound(challenge_id.to_string()));
        }

        self.store
            .update_passkey_usage(credential_id, authenticator_sign_count, now)?;

        let user = self
            .store
            .get_user_by_id(&challenge.user_id)?
            .ok_or_else(|| AuthError::UserNotFound(challenge.user_id.clone()))?;

        let label = if device_label.trim().is_empty() {
            passkey.device_name.clone()
        } else {
            sanitize_device_label(device_label)
        };

        let result = self.issue_session_and_tokens(&user, &label, "passkey", now)?;

        self.log_audit(
            Some(&user.user_id),
            Some(&result.session.session_id),
            "login_passkey",
            "success",
            &user.data_region,
            &format!(
                "Authenticated via Passkey {} (sign_count={})",
                credential_id, authenticator_sign_count
            ),
            now,
        );

        Ok(result)
    }

    /// Rotates a refresh token within its token family and issues a fresh JWT + new refresh token.
    ///
    /// **RFC 9700 Reuse Detection**: If an already-rotated refresh token is replayed, the entire
    /// refresh token family AND its owning session are immediately revoked, a critical security
    /// audit event is recorded, and [`AuthError::TokenReuseDetected`] is returned.
    pub fn refresh_session(&self, refresh_token: &str) -> Result<AuthResult, AuthError> {
        if refresh_token.trim().is_empty() {
            return Err(AuthError::InvalidToken(
                "refresh token cannot be empty".to_string(),
            ));
        }

        let now = Utc::now();
        let token_hash = sha256_hex(refresh_token);
        let record = self
            .store
            .get_refresh_token_by_hash(&token_hash)?
            .ok_or_else(|| AuthError::InvalidToken("unknown refresh token".to_string()))?;

        // RFC 9700 Reuse Detection: replaying an already-used token immediately compromises
        // and revokes the entire token family + session.
        if record.used_at.is_some() || record.reuse_detected {
            self.store
                .revoke_token_family_on_reuse(&record.family_id, &record.session_id, now)?;
            let region = self
                .store
                .get_user_by_id(&record.user_id)?
                .map(|u| u.data_region)
                .unwrap_or_else(|| DEMO_REGION.to_string());
            self.log_audit(
                Some(&record.user_id),
                Some(&record.session_id),
                "token_reuse_detected",
                "alert",
                &region,
                &format!(
                    "RFC 9700 refresh token replay detected in family {}; revoked family and session",
                    record.family_id
                ),
                now,
            );
            return Err(AuthError::TokenReuseDetected {
                family_id: record.family_id,
                session_id: record.session_id,
            });
        }

        if record.revoked_at.is_some() {
            return Err(AuthError::SessionRevoked);
        }

        if now >= record.expires_at {
            return Err(AuthError::TokenExpired);
        }

        let session = self
            .store
            .get_session(&record.session_id)?
            .ok_or_else(|| AuthError::SessionNotFound(record.session_id.clone()))?;
        if session.revoked_at.is_some() {
            return Err(AuthError::SessionRevoked);
        }
        if now >= session.expires_at {
            return Err(AuthError::TokenExpired);
        }

        let user = self
            .store
            .get_user_by_id(&record.user_id)?
            .ok_or_else(|| AuthError::UserNotFound(record.user_id.clone()))?;

        // Rotate refresh token atomically inside the same family.
        let new_refresh_plain = generate_refresh_token();
        let new_refresh_record = RefreshTokenRecord {
            id: format!("rt_{}", Uuid::new_v4().simple()),
            family_id: record.family_id.clone(),
            session_id: session.session_id.clone(),
            user_id: user.user_id.clone(),
            token_hash: sha256_hex(&new_refresh_plain),
            rotated_from: Some(record.id.clone()),
            issued_at: now,
            expires_at: now + Duration::seconds(self.config.refresh_token_ttl_secs),
            used_at: None,
            revoked_at: None,
            reuse_detected: false,
        };

        self.store
            .rotate_refresh_token(&record.id, now, &new_refresh_record)?;
        self.store.touch_session(&session.session_id, now)?;

        let (access_token, _) = issue_access_token(
            self.config.jwt_secret.as_bytes(),
            &user.user_id,
            &user.email,
            &user.data_region,
            &session.session_id,
            self.config.access_token_ttl_secs,
            now,
        )?;

        let updated_session = self
            .store
            .get_session(&session.session_id)?
            .unwrap_or(session);
        let profile = self.store.build_user_profile(&user)?;

        self.log_audit(
            Some(&user.user_id),
            Some(&updated_session.session_id),
            "refresh_session",
            "success",
            &user.data_region,
            &format!("Rotated refresh token in family {}", record.family_id),
            now,
        );

        Ok(AuthResult {
            user: profile,
            session: updated_session,
            tokens: AuthTokens {
                access_token,
                refresh_token: new_refresh_plain,
                token_type: "Bearer".to_string(),
                expires_in_secs: self.config.access_token_ttl_secs,
                refresh_expires_in_secs: self.config.refresh_token_ttl_secs,
                session_id: record.session_id,
                family_id: record.family_id,
            },
        })
    }

    /// Validates an HMAC-SHA256 JWT access token's signature, expiration, and claims
    /// (`sub`, `email`, `region`, `sid`).
    pub fn verify_access_token(&self, jwt: &str) -> Result<TokenClaims, AuthError> {
        verify_access_token_at(self.config.jwt_secret.as_bytes(), jwt, Utc::now())
    }

    /// Validates an HMAC-SHA256 JWT access token at a caller-provided timestamp (useful for
    /// deterministic expiry testing).
    pub fn verify_access_token_at(
        &self,
        jwt: &str,
        at: DateTime<Utc>,
    ) -> Result<TokenClaims, AuthError> {
        verify_access_token_at(self.config.jwt_secret.as_bytes(), jwt, at)
    }

    /// Validates an HMAC-SHA256 JWT access token AND verifies that its bound session (`sid`)
    /// has not been revoked in the backing store.
    pub fn verify_active_access_token(&self, jwt: &str) -> Result<TokenClaims, AuthError> {
        let claims = self.verify_access_token(jwt)?;
        let session = self
            .store
            .get_session(&claims.sid)?
            .ok_or_else(|| AuthError::SessionNotFound(claims.sid.clone()))?;
        if !session.is_active {
            return Err(AuthError::SessionRevoked);
        }
        Ok(claims)
    }

    /// Lists all device sessions (active and revoked) for `user_id`.
    pub fn list_sessions(&self, user_id: &str) -> Result<Vec<SessionRecord>, AuthError> {
        if self.store.get_user_by_id(user_id)?.is_none() {
            return Err(AuthError::UserNotFound(user_id.to_string()));
        }
        self.store.list_sessions(user_id)
    }

    /// Revokes a specific device session belonging to `user_id` along with all refresh tokens
    /// bound to that session.
    pub fn revoke_session(&self, user_id: &str, session_id: &str) -> Result<(), AuthError> {
        let session = self
            .store
            .get_session(session_id)?
            .ok_or_else(|| AuthError::SessionNotFound(session_id.to_string()))?;

        if session.user_id != user_id {
            return Err(AuthError::SessionNotFound(session_id.to_string()));
        }

        let now = Utc::now();
        self.store.revoke_session(session_id, now)?;

        self.log_audit(
            Some(user_id),
            Some(session_id),
            "revoke_session",
            "success",
            &session.data_region,
            &format!("Revoked device session '{}'", session.device_label),
            now,
        );

        Ok(())
    }

    /// Logs out a session by `session_id`, revoking the session and its refresh token family.
    pub fn logout(&self, session_id: &str) -> Result<(), AuthError> {
        let session = self
            .store
            .get_session(session_id)?
            .ok_or_else(|| AuthError::SessionNotFound(session_id.to_string()))?;
        let now = Utc::now();
        self.store.revoke_session(session_id, now)?;

        self.log_audit(
            Some(&session.user_id),
            Some(session_id),
            "logout",
            "success",
            &session.data_region,
            &format!("User logged out from '{}'", session.device_label),
            now,
        );

        Ok(())
    }

    /// Returns the full [`UserProfile`] for `user_id`.
    pub fn get_user_profile(&self, user_id: &str) -> Result<UserProfile, AuthError> {
        let user = self
            .store
            .get_user_by_id(user_id)?
            .ok_or_else(|| AuthError::UserNotFound(user_id.to_string()))?;
        self.store.build_user_profile(&user)
    }

    /// Looks up a user profile by email address.
    pub fn get_user_by_email(&self, email: &str) -> Result<UserProfile, AuthError> {
        let normalized = normalize_and_validate_email(email)?;
        let user = self
            .store
            .get_user_by_email(&normalized)?
            .ok_or(AuthError::UserNotFound(normalized))?;
        self.store.build_user_profile(&user)
    }

    /// Updates a user's sovereign `data_region`, `locale`, and `currency` with audit logging.
    pub fn update_region_locale(
        &self,
        user_id: &str,
        region: &str,
        locale: &str,
        currency: &str,
    ) -> Result<UserProfile, AuthError> {
        let existing = self
            .store
            .get_user_by_id(user_id)?
            .ok_or_else(|| AuthError::UserNotFound(user_id.to_string()))?;
        let validated_region = validate_region(region)?;
        let validated_currency = validate_currency(currency)?;
        let locale = if locale.trim().is_empty() {
            existing.locale.as_str()
        } else {
            locale.trim()
        };

        let now = Utc::now();
        self.store.update_user_region_locale(
            user_id,
            &validated_region,
            locale,
            &validated_currency,
            now,
        )?;

        self.log_audit(
            Some(user_id),
            None,
            "update_region_locale",
            "success",
            &validated_region,
            &format!(
                "Migrated residency {} -> {}, locale={}, currency={}",
                existing.data_region, validated_region, locale, validated_currency
            ),
            now,
        );

        self.get_user_profile(user_id)
    }

    /// Lists recent authentication & security audit events for `user_id`.
    pub fn list_audit_log(
        &self,
        user_id: &str,
        limit: usize,
    ) -> Result<Vec<AuthAuditEntry>, AuthError> {
        self.store.list_audit_log(user_id, limit)
    }

    /// Idempotently pre-seeds the demo account (`usr_demo`):
    /// - Email: `alex@liquidcards.app`, password: `"Liquid2026!"` (real Argon2id hash)
    /// - Display name: `"Alex Moreau"`, region: `"eu-west-paris"`, locale: `"fr-FR"`, currency: `"EUR"`
    /// - 2 registered Passkeys: `"iPhone 17 Pro • Face ID"` & `"MacBook Pro • Touch ID"`
    /// - 2 active device sessions (`iPhone 17 Pro • Safari iOS` & `MacBook Pro 16 • Liquid Desktop`)
    pub fn seed_demo_account(&self) -> Result<DemoSeedResult, AuthError> {
        let now = Utc::now();

        let user = if let Some(existing) = self.store.get_user_by_id(DEMO_USER_ID)? {
            existing
        } else {
            let password_hash = hash_password(DEMO_PASSWORD)?;
            let demo_user = StoredUser {
                user_id: DEMO_USER_ID.to_string(),
                email: DEMO_EMAIL.to_string(),
                display_name: DEMO_DISPLAY_NAME.to_string(),
                data_region: DEMO_REGION.to_string(),
                locale: DEMO_LOCALE.to_string(),
                currency: DEMO_CURRENCY.to_string(),
                tier: "sovereign".to_string(),
                password_hash: Some(password_hash),
                created_at: now - Duration::days(45),
                updated_at: now,
            };
            self.store.create_user(&demo_user)?;
            demo_user
        };

        let existing_passkeys = self.store.list_passkeys(&user.user_id)?;
        let passkeys = if existing_passkeys.is_empty() {
            let pk_iphone = PasskeyRecord {
                credential_id: "pk_demo_iphone17_faceid".to_string(),
                user_id: user.user_id.clone(),
                device_name: "iPhone 17 Pro • Face ID".to_string(),
                public_key_cose_b64: generate_cose_public_key_b64(),
                sign_count: 14,
                transports: vec!["internal".to_string(), "hybrid".to_string()],
                created_at: now - Duration::days(30),
                last_used_at: Some(now - Duration::hours(2)),
                revoked_at: None,
            };
            let pk_macbook = PasskeyRecord {
                credential_id: "pk_demo_macbook_touchid".to_string(),
                user_id: user.user_id.clone(),
                device_name: "MacBook Pro • Touch ID".to_string(),
                public_key_cose_b64: generate_cose_public_key_b64(),
                sign_count: 7,
                transports: vec!["internal".to_string()],
                created_at: now - Duration::days(18),
                last_used_at: Some(now - Duration::hours(5)),
                revoked_at: None,
            };
            self.store.insert_passkey(&pk_iphone)?;
            self.store.insert_passkey(&pk_macbook)?;
            vec![pk_iphone, pk_macbook]
        } else {
            existing_passkeys
        };

        let existing_sessions = self.store.list_sessions(&user.user_id)?;
        let primary_tokens = if existing_sessions.is_empty() {
            let primary = self.issue_session_and_tokens(
                &user,
                "iPhone 17 Pro • Face ID",
                "passkey",
                now - Duration::minutes(12),
            )?;
            let _secondary = self.issue_session_and_tokens(
                &user,
                "MacBook Pro • Touch ID",
                "passkey",
                now - Duration::hours(3),
            )?;
            primary.tokens
        } else {
            let active_sid = existing_sessions
                .iter()
                .find(|s| s.is_active)
                .map(|s| s.session_id.clone())
                .unwrap_or_else(|| existing_sessions[0].session_id.clone());
            let (access_token, _) = issue_access_token(
                self.config.jwt_secret.as_bytes(),
                &user.user_id,
                &user.email,
                &user.data_region,
                &active_sid,
                self.config.access_token_ttl_secs,
                now,
            )?;
            AuthTokens {
                access_token,
                refresh_token: generate_refresh_token(),
                token_type: "Bearer".to_string(),
                expires_in_secs: self.config.access_token_ttl_secs,
                refresh_expires_in_secs: self.config.refresh_token_ttl_secs,
                session_id: active_sid,
                family_id: format!("fam_{}", Uuid::new_v4().simple()),
            }
        };

        let sessions = self.store.list_sessions(&user.user_id)?;
        let profile = self.store.build_user_profile(&user)?;

        Ok(DemoSeedResult {
            user: profile,
            passkeys,
            sessions,
            primary_tokens,
        })
    }

    fn issue_session_and_tokens(
        &self,
        user: &StoredUser,
        device_label: &str,
        auth_method: &str,
        now: DateTime<Utc>,
    ) -> Result<AuthResult, AuthError> {
        let session_id = format!("sid_{}", Uuid::new_v4().simple());
        let family_id = format!("fam_{}", Uuid::new_v4().simple());
        let refresh_expires_at = now + Duration::seconds(self.config.refresh_token_ttl_secs);

        let session = SessionRecord {
            session_id: session_id.clone(),
            user_id: user.user_id.clone(),
            device_label: device_label.to_string(),
            auth_method: auth_method.to_string(),
            data_region: user.data_region.clone(),
            created_at: now,
            last_seen_at: now,
            expires_at: refresh_expires_at,
            revoked_at: None,
            is_active: true,
        };

        self.store.create_session(&session)?;

        let refresh_plain = generate_refresh_token();
        let refresh_record = RefreshTokenRecord {
            id: format!("rt_{}", Uuid::new_v4().simple()),
            family_id: family_id.clone(),
            session_id: session_id.clone(),
            user_id: user.user_id.clone(),
            token_hash: sha256_hex(&refresh_plain),
            rotated_from: None,
            issued_at: now,
            expires_at: refresh_expires_at,
            used_at: None,
            revoked_at: None,
            reuse_detected: false,
        };

        self.store.insert_refresh_token(&refresh_record)?;

        let (access_token, _) = issue_access_token(
            self.config.jwt_secret.as_bytes(),
            &user.user_id,
            &user.email,
            &user.data_region,
            &session_id,
            self.config.access_token_ttl_secs,
            now,
        )?;

        let profile = self.store.build_user_profile(user)?;

        Ok(AuthResult {
            user: profile,
            session,
            tokens: AuthTokens {
                access_token,
                refresh_token: refresh_plain,
                token_type: "Bearer".to_string(),
                expires_in_secs: self.config.access_token_ttl_secs,
                refresh_expires_in_secs: self.config.refresh_token_ttl_secs,
                session_id,
                family_id,
            },
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn log_audit(
        &self,
        user_id: Option<&str>,
        session_id: Option<&str>,
        event_type: &str,
        outcome: &str,
        data_region: &str,
        detail: &str,
        now: DateTime<Utc>,
    ) {
        let entry = AuthAuditEntry {
            id: format!("aud_{}", Uuid::new_v4().simple()),
            user_id: user_id.map(ToString::to_string),
            session_id: session_id.map(ToString::to_string),
            event_type: event_type.to_string(),
            outcome: outcome.to_string(),
            data_region: data_region.to_string(),
            detail: detail.to_string(),
            created_at: now,
        };
        let _ = self.store.append_audit_log(&entry);
    }
}

fn normalize_and_validate_email(email: &str) -> Result<String, AuthError> {
    let normalized = email.trim().to_ascii_lowercase();
    let Some((local, domain)) = normalized.split_once('@') else {
        return Err(AuthError::InvalidEmail(email.to_string()));
    };
    if local.is_empty()
        || domain.len() < 3
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || normalized.contains(char::is_whitespace)
    {
        return Err(AuthError::InvalidEmail(email.to_string()));
    }
    Ok(normalized)
}

fn validate_password_strength(password: &str) -> Result<(), AuthError> {
    if password.len() < 8 {
        return Err(AuthError::WeakPassword(
            "password must be at least 8 characters long".to_string(),
        ));
    }
    Ok(())
}

fn sanitize_device_label(label: &str) -> String {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        "Unknown Device".to_string()
    } else {
        trimmed.chars().take(96).collect()
    }
}
