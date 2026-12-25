//! Zero-Trust Authentication & Multi-Region Identity Engine (`liquid-auth`) for Liquid Cards OS.
//!
//! Provides:
//! - Real **Argon2id** password hashing & verification (`register_email_password`, `login_email_password`).
//! - **FIDO2 / WebAuthn Passkeys** challenge-response with strict monotonic `sign_count` checks.
//! - **HMAC-SHA256 JWT** access tokens (15 min TTL) carrying `sub`, `email`, `region`, `sid`.
//! - **RFC 9700 Rotating Refresh Token Families** stored exclusively as SHA-256 hashes with
//!   immediate family + session revocation upon replay/reuse detection.
//! - Multi-device session management (`list_sessions`, `revoke_session`, `logout`).
//! - Sovereign data-residency switching (`eu-west-paris`, `us-east-virginia`,
//!   `ap-northeast-tokyo`, `af-west-dakar`) and `PostgresAuthConfig` schema verification.

pub mod crypto;
pub mod error;
pub mod models;
pub mod service;
pub mod store;

pub use error::AuthError;
pub use models::{
    region_compliance_framework, validate_currency, validate_region, AuthAuditEntry, AuthResult,
    AuthTokens, DemoSeedResult, PasskeyChallenge, PasskeyRecord, PostgresAuthConfig,
    RefreshTokenRecord, SessionRecord, StoredUser, TokenClaims, UserProfile, DEMO_CURRENCY,
    DEMO_DISPLAY_NAME, DEMO_EMAIL, DEMO_LOCALE, DEMO_PASSWORD, DEMO_REGION, DEMO_USER_ID,
    EXPECTED_POSTGRES_SCHEMA_VERSION, SUPPORTED_REGIONS,
};
pub use service::{
    AuthConfig, AuthService, DEFAULT_ACCESS_TTL_SECS, DEFAULT_CHALLENGE_TTL_SECS,
    DEFAULT_REFRESH_TTL_SECS, DEFAULT_RP_ID,
};
pub use store::{AuthStore, SqliteAuthStore};

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};

    use super::*;

    const TEST_JWT_SECRET: &str = "liquid-auth-test-secret-key-2026-32-bytes-minimum!";

    #[test]
    fn test_argon2id_register_login_and_wrong_password_rejection() {
        let svc = AuthService::new_in_memory(TEST_JWT_SECRET).expect("in-memory auth service");

        let reg = svc
            .register_email_password(
                "Sami.Diallo@LiquidCards.app",
                "Sovereign#2026!",
                "Sami Diallo",
                "af-west-dakar",
                "fr-SN",
                "XOF",
            )
            .expect("register succeeds");

        assert_eq!(reg.user.email, "sami.diallo@liquidcards.app");
        assert_eq!(reg.user.data_region, "af-west-dakar");
        assert_eq!(reg.user.currency, "XOF");
        assert_eq!(reg.user.compliance_framework, "CEDEAO / CDP (Senegal)");
        assert_eq!(reg.tokens.token_type, "Bearer");
        assert_eq!(reg.tokens.expires_in_secs, DEFAULT_ACCESS_TTL_SECS);

        // Verify password stored as real Argon2id PHC hash, never plaintext.
        let stored = svc
            .store()
            .get_user_by_id(&reg.user.user_id)
            .expect("query user")
            .expect("user exists");
        let phc = stored.password_hash.expect("password hash present");
        assert!(phc.starts_with("$argon2id$v=19$"));
        assert!(!phc.contains("Sovereign#2026!"));

        // Duplicate registration must fail.
        let dup_err = svc
            .register_email_password(
                "sami.diallo@liquidcards.app",
                "AnotherPass#99",
                "Duplicate",
                "eu-west-paris",
                "fr-FR",
                "EUR",
            )
            .expect_err("duplicate email rejected");
        assert!(matches!(dup_err, AuthError::EmailAlreadyExists(_)));

        // Wrong password must be rejected cleanly.
        let wrong_err = svc
            .login_email_password(
                "sami.diallo@liquidcards.app",
                "WrongPassword123!",
                "Pixel 10",
            )
            .expect_err("wrong password rejected");
        assert_eq!(wrong_err, AuthError::InvalidCredentials);

        // Unknown email also returns generic InvalidCredentials (anti-enumeration).
        let missing_err = svc
            .login_email_password("nobody@liquidcards.app", "Sovereign#2026!", "Pixel 10")
            .expect_err("unknown email rejected");
        assert_eq!(missing_err, AuthError::InvalidCredentials);

        // Correct password logs in and creates a second active session.
        let login = svc
            .login_email_password(
                "sami.diallo@liquidcards.app",
                "Sovereign#2026!",
                "iPad Pro M4",
            )
            .expect("login succeeds");
        assert_eq!(login.user.user_id, reg.user.user_id);
        assert_eq!(login.user.active_session_count, 2);
        assert_ne!(login.session.session_id, reg.session.session_id);
    }

    #[test]
    fn test_jwt_verification_tampering_and_expiry() {
        let svc = AuthService::new_in_memory(TEST_JWT_SECRET).expect("service");
        let reg = svc
            .register_email_password(
                "claire@liquidcards.app",
                "LiquidAuth2026!",
                "Claire Laurent",
                "eu-west-paris",
                "fr-FR",
                "EUR",
            )
            .expect("register");

        // Valid JWT verifies cleanly with exact claims.
        let claims = svc
            .verify_access_token(&reg.tokens.access_token)
            .expect("valid JWT");
        assert_eq!(claims.sub, reg.user.user_id);
        assert_eq!(claims.email, "claire@liquidcards.app");
        assert_eq!(claims.region, "eu-west-paris");
        assert_eq!(claims.sid, reg.session.session_id);

        // Tampered payload fails HMAC-SHA256 verification.
        let mut parts: Vec<&str> = reg.tokens.access_token.split('.').collect();
        assert_eq!(parts.len(), 3);
        let tampered_payload = format!("{}x", &parts[1][..parts[1].len() - 1]);
        parts[1] = &tampered_payload;
        let tampered_jwt = parts.join(".");
        let err = svc
            .verify_access_token(&tampered_jwt)
            .expect_err("tampered JWT rejected");
        assert!(matches!(err, AuthError::InvalidToken(_)));

        // Wrong signing secret fails verification.
        let other_svc =
            AuthService::new_in_memory("different-secret-key-not-matching-original-123")
                .expect("other service");
        assert!(matches!(
            other_svc.verify_access_token(&reg.tokens.access_token),
            Err(AuthError::InvalidToken(_))
        ));

        // Expired token rejected deterministically.
        let future = Utc::now() + Duration::seconds(DEFAULT_ACCESS_TTL_SECS + 5);
        let exp_err = svc
            .verify_access_token_at(&reg.tokens.access_token, future)
            .expect_err("expired token rejected");
        assert_eq!(exp_err, AuthError::TokenExpired);
    }

    #[test]
    fn test_passkey_challenge_verify_and_monotonic_sign_count() {
        let svc = AuthService::new_in_memory(TEST_JWT_SECRET).expect("service");
        let reg = svc
            .register_email_password(
                "kenji@liquidcards.app",
                "TokyoVault#2026",
                "Kenji Sato",
                "ap-northeast-tokyo",
                "ja-JP",
                "JPY",
            )
            .expect("register");

        // Register a FIDO2 Passkey.
        let passkey = svc
            .register_passkey(&reg.user.user_id, "YubiKey 5C NFC")
            .expect("register passkey");
        assert_eq!(passkey.sign_count, 0);

        // 1st challenge + complete_passkey_auth increments sign_count to 1.
        let chg1 = svc
            .begin_passkey_auth("kenji@liquidcards.app")
            .expect("begin passkey auth");
        assert!(chg1
            .allowed_credential_ids
            .contains(&passkey.credential_id));
        let auth1 = svc
            .complete_passkey_auth(&chg1.challenge_id, &passkey.credential_id, "YubiKey 5C NFC")
            .expect("complete passkey auth 1");
        assert_eq!(auth1.session.auth_method, "passkey");
        let claims = svc
            .verify_access_token(&auth1.tokens.access_token)
            .expect("valid passkey JWT");
        assert_eq!(claims.region, "ap-northeast-tokyo");

        // Replaying the exact same challenge must fail.
        let replay_chg_err = svc
            .complete_passkey_auth(&chg1.challenge_id, &passkey.credential_id, "YubiKey 5C NFC")
            .expect_err("replayed challenge rejected");
        assert!(matches!(replay_chg_err, AuthError::ChallengeNotFound(_)));

        // Stored sign_count is now 1.
        let updated_pk = svc
            .store()
            .get_passkey(&passkey.credential_id)
            .expect("get passkey")
            .expect("passkey exists");
        assert_eq!(updated_pk.sign_count, 1);

        // 2nd challenge with non-monotonic sign_count (1 <= 1) must be rejected as cloned authenticator!
        let chg2 = svc
            .begin_passkey_auth("kenji@liquidcards.app")
            .expect("begin passkey auth 2");
        let clone_err = svc
            .complete_passkey_auth_with_sign_count(
                &chg2.challenge_id,
                &passkey.credential_id,
                1,
                "Cloned Key",
            )
            .expect_err("non-monotonic sign_count rejected");
        assert_eq!(
            clone_err,
            AuthError::PasskeySignCountReplay {
                stored: 1,
                received: 1
            }
        );

        // Strictly monotonic sign_count (5 > 1) succeeds and persists sign_count = 5.
        let auth2 = svc
            .complete_passkey_auth_with_sign_count(
                &chg2.challenge_id,
                &passkey.credential_id,
                5,
                "YubiKey 5C NFC",
            )
            .expect("monotonic sign_count accepted");
        assert_eq!(auth2.user.user_id, reg.user.user_id);

        let updated_pk2 = svc
            .store()
            .get_passkey(&passkey.credential_id)
            .expect("get passkey")
            .expect("passkey exists");
        assert_eq!(updated_pk2.sign_count, 5);
    }

    #[test]
    fn test_refresh_token_rotation_and_rfc9700_reuse_detection() {
        let svc = AuthService::new_in_memory(TEST_JWT_SECRET).expect("service");
        let reg = svc
            .register_email_password(
                "elena@liquidcards.app",
                "ZeroTrust#2026!",
                "Elena Vance",
                "us-east-virginia",
                "en-US",
                "USD",
            )
            .expect("register");

        let rt1 = reg.tokens.refresh_token.clone();
        let family_id = reg.tokens.family_id.clone();
        let session_id = reg.session.session_id.clone();

        // Legitimate rotation 1: rt1 -> rt2.
        let rot1 = svc.refresh_session(&rt1).expect("rotation 1 succeeds");
        assert_eq!(rot1.tokens.family_id, family_id);
        assert_eq!(rot1.tokens.session_id, session_id);
        assert_ne!(rot1.tokens.refresh_token, rt1);
        let rt2 = rot1.tokens.refresh_token.clone();

        // Legitimate rotation 2: rt2 -> rt3.
        let rot2 = svc.refresh_session(&rt2).expect("rotation 2 succeeds");
        let rt3 = rot2.tokens.refresh_token.clone();
        assert_ne!(rt3, rt2);

        // ATTACK SIMULATION: Attacker replays already-rotated rt1!
        let reuse_err = svc
            .refresh_session(&rt1)
            .expect_err("replayed refresh token must trigger RFC 9700 reuse detection");
        assert_eq!(
            reuse_err,
            AuthError::TokenReuseDetected {
                family_id: family_id.clone(),
                session_id: session_id.clone(),
            }
        );

        // Entire token family AND owning session must now be revoked immediately!
        // Even the previously valid, unused rt3 must be rejected!
        let rt3_err = svc
            .refresh_session(&rt3)
            .expect_err("rt3 in compromised family must be revoked");
        assert!(matches!(
            rt3_err,
            AuthError::TokenReuseDetected { .. } | AuthError::SessionRevoked
        ));

        // Active access token check must also report SessionRevoked.
        assert_eq!(
            svc.verify_active_access_token(&rot2.tokens.access_token)
                .expect_err("revoked session rejected"),
            AuthError::SessionRevoked
        );

        // Security audit log recorded `token_reuse_detected`.
        let audit = svc
            .list_audit_log(&reg.user.user_id, 20)
            .expect("audit log");
        assert!(audit.iter().any(|e| e.event_type == "token_reuse_detected"));
    }

    #[test]
    fn test_multi_device_session_revocation_logout_and_region_switch() {
        let svc = AuthService::new_in_memory(TEST_JWT_SECRET).expect("service");
        let reg = svc
            .register_email_password(
                "nadia@liquidcards.app",
                "MultiDevice#26!",
                "Nadia Benali",
                "eu-west-paris",
                "fr-FR",
                "EUR",
            )
            .expect("register");
        let login2 = svc
            .login_email_password("nadia@liquidcards.app", "MultiDevice#26!", "MacBook Air M4")
            .expect("second device login");

        let sessions = svc.list_sessions(&reg.user.user_id).expect("list sessions");
        assert_eq!(sessions.len(), 2);
        assert_eq!(sessions.iter().filter(|s| s.is_active).count(), 2);

        // Revoke device 2 specifically.
        svc.revoke_session(&reg.user.user_id, &login2.session.session_id)
            .expect("revoke session 2");
        assert_eq!(
            svc.refresh_session(&login2.tokens.refresh_token)
                .expect_err("revoked session refresh rejected"),
            AuthError::SessionRevoked
        );

        // Device 1 remains active!
        assert!(svc
            .verify_active_access_token(&reg.tokens.access_token)
            .is_ok());

        // Logout device 1.
        svc.logout(&reg.session.session_id).expect("logout");
        assert_eq!(
            svc.verify_active_access_token(&reg.tokens.access_token)
                .expect_err("logged out session rejected"),
            AuthError::SessionRevoked
        );

        // Regional residency & locale switching.
        let updated = svc
            .update_region_locale(&reg.user.user_id, "ap-northeast-tokyo", "ja-JP", "JPY")
            .expect("update region/locale");
        assert_eq!(updated.data_region, "ap-northeast-tokyo");
        assert_eq!(updated.compliance_framework, "APPI (Japan)");
        assert_eq!(updated.locale, "ja-JP");
        assert_eq!(updated.currency, "JPY");

        // Invalid region rejected.
        assert!(matches!(
            svc.update_region_locale(&reg.user.user_id, "mars-olympus-1", "en-US", "USD"),
            Err(AuthError::InvalidRegion(_))
        ));
    }

    #[test]
    fn test_demo_account_seed_and_one_tap_passkey_flow() {
        let (svc, seed) = AuthService::new_demo(TEST_JWT_SECRET).expect("seeded demo service");

        assert_eq!(seed.user.user_id, DEMO_USER_ID);
        assert_eq!(seed.user.email, DEMO_EMAIL);
        assert_eq!(seed.user.display_name, DEMO_DISPLAY_NAME);
        assert_eq!(seed.user.data_region, DEMO_REGION);
        assert_eq!(seed.user.locale, DEMO_LOCALE);
        assert_eq!(seed.user.currency, DEMO_CURRENCY);
        assert_eq!(seed.passkeys.len(), 2);
        assert_eq!(seed.passkeys[0].device_name, "iPhone 17 Pro • Face ID");
        assert_eq!(seed.passkeys[1].device_name, "MacBook Pro • Touch ID");
        assert_eq!(seed.sessions.len(), 2);
        assert!(seed.sessions.iter().all(|s| s.is_active));

        // Idempotent second call must not duplicate passkeys or sessions.
        let seed_again = svc.seed_demo_account().expect("idempotent seed");
        assert_eq!(seed_again.passkeys.len(), 2);
        assert_eq!(seed_again.sessions.len(), 2);

        // Demo email/password login works with "Liquid2026!".
        let pw_login = svc
            .login_email_password(DEMO_EMAIL, DEMO_PASSWORD, "Chrome • macOS")
            .expect("demo password login");
        assert_eq!(pw_login.user.user_id, DEMO_USER_ID);

        // 1-tap Passkey login works with seeded iPhone 17 Pro Passkey.
        let chg = svc
            .begin_passkey_auth(DEMO_EMAIL)
            .expect("begin demo passkey auth");
        let pk_login = svc
            .complete_passkey_auth(
                &chg.challenge_id,
                &seed.passkeys[0].credential_id,
                "iPhone 17 Pro • Face ID",
            )
            .expect("1-tap demo passkey login");
        let claims = svc
            .verify_access_token(&pk_login.tokens.access_token)
            .expect("demo JWT valid");
        assert_eq!(claims.sub, DEMO_USER_ID);
        assert_eq!(claims.region, DEMO_REGION);
    }

    #[test]
    fn test_postgres_auth_config_validation_and_schema_version_check() {
        let mut cfg = PostgresAuthConfig::from_url(
            "postgres://liquid:supersecret@pg.eu-west-paris.liquid.internal:5432/liquid_os?sslmode=verify-full",
            "eu-west-paris",
            40,
        )
        .expect("valid postgres config");

        assert_eq!(cfg.ssl_mode, "verify-full");
        assert_eq!(
            cfg.masked_url(),
            "postgres://***@pg.eu-west-paris.liquid.internal:5432/liquid_os?sslmode=verify-full"
        );
        assert_eq!(cfg.expected_schema_version, EXPECTED_POSTGRES_SCHEMA_VERSION);

        // Older schema version rejected.
        assert!(matches!(
            cfg.verify_schema_version(3),
            Err(AuthError::DatabaseConfigError(_))
        ));

        // Matching version 5 accepted.
        assert_eq!(cfg.verify_schema_version(5).expect("version 5 valid"), 5);
        assert_eq!(cfg.verified_schema_version, Some(5));

        // Non-postgres scheme rejected.
        assert!(matches!(
            PostgresAuthConfig::from_url("mysql://root:pass@localhost/db", "eu-west-paris", 10),
            Err(AuthError::DatabaseConfigError(_))
        ));
    }

    #[test]
    fn test_passkey_revocation_and_cross_user_session_isolation() {
        let svc = AuthService::new_in_memory(TEST_JWT_SECRET).expect("service");
        let alice = svc
            .register_email_password(
                "alice@liquidcards.app",
                "AliceSecure#26",
                "Alice",
                "eu-west-paris",
                "fr-FR",
                "EUR",
            )
            .expect("alice");
        let bob = svc
            .register_email_password(
                "bob@liquidcards.app",
                "BobSecure#2026",
                "Bob",
                "us-east-virginia",
                "en-US",
                "USD",
            )
            .expect("bob");

        // Bob must NOT be able to revoke Alice's session.
        assert!(matches!(
            svc.revoke_session(&bob.user.user_id, &alice.session.session_id),
            Err(AuthError::SessionNotFound(_))
        ));
        assert!(svc
            .verify_active_access_token(&alice.tokens.access_token)
            .is_ok());

        // Register and revoke Alice's passkey.
        let pk = svc
            .register_passkey(&alice.user.user_id, "iPhone 17 Pro • Face ID")
            .expect("register passkey");
        svc.revoke_passkey(&alice.user.user_id, &pk.credential_id)
            .expect("revoke passkey");
        assert!(svc
            .list_passkeys(&alice.user.user_id)
            .expect("list passkeys")
            .is_empty());
        assert!(matches!(
            svc.begin_passkey_auth("alice@liquidcards.app"),
            Err(AuthError::PasskeyNotFound(_))
        ));
    }

    #[test]
    fn test_validation_rejects_weak_passwords_and_invalid_inputs() {
        let svc = AuthService::new_in_memory(TEST_JWT_SECRET).expect("service");
        assert!(matches!(
            svc.register_email_password(
                "not-an-email",
                "ValidPassword123!",
                "Bad Email",
                "eu-west-paris",
                "fr-FR",
                "EUR"
            ),
            Err(AuthError::InvalidEmail(_))
        ));
        assert!(matches!(
            svc.register_email_password(
                "short@liquidcards.app",
                "12345",
                "Short Pass",
                "eu-west-paris",
                "fr-FR",
                "EUR"
            ),
            Err(AuthError::WeakPassword(_))
        ));
        assert!(matches!(
            svc.register_email_password(
                "badccy@liquidcards.app",
                "ValidPassword123!",
                "Bad Currency",
                "eu-west-paris",
                "fr-FR",
                "EURO"
            ),
            Err(AuthError::InvalidCurrency(_))
        ));
    }

    #[test]
    fn test_file_backed_sqlite_wal_store_persistence() {
        let path = std::env::temp_dir().join(format!(
            "liquid_auth_wal_test_{}.sqlite",
            uuid::Uuid::new_v4().simple()
        ));

        {
            let store = std::sync::Arc::new(SqliteAuthStore::open(&path).expect("open wal store"));
            assert_eq!(
                store.schema_version().expect("schema version"),
                EXPECTED_POSTGRES_SCHEMA_VERSION
            );
            let svc = AuthService::new(store, AuthConfig::new(TEST_JWT_SECRET));
            let seed = svc.seed_demo_account().expect("seed demo");
            assert_eq!(seed.user.user_id, DEMO_USER_ID);
        }

        // Reopen from disk and confirm user + passkeys + sessions persisted.
        {
            let store =
                std::sync::Arc::new(SqliteAuthStore::open(&path).expect("reopen wal store"));
            let svc = AuthService::new(store, AuthConfig::new(TEST_JWT_SECRET));
            let profile = svc.get_user_profile(DEMO_USER_ID).expect("persisted demo");
            assert_eq!(profile.email, DEMO_EMAIL);
            assert_eq!(profile.passkey_count, 2);
            assert_eq!(profile.active_session_count, 2);
        }

        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }
}
