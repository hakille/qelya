-- =============================================================================
-- Liquid Cards OS — PostgreSQL 16 Production Migration 0002
-- Authentication: Argon2id Credentials, WebAuthn Passkeys, Ed25519 Hardware Keys,
-- Rotating Refresh Token Families (RFC 9700 Reuse Detection), OAuth2/OIDC & Audit
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- Argon2id Password Credentials (PHC String Format)
-- -----------------------------------------------------------------------------
CREATE TABLE auth_credentials (
    user_id             UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    password_hash       TEXT NOT NULL CHECK (password_hash LIKE '$argon2id$%'),
    hash_algorithm      TEXT NOT NULL DEFAULT 'argon2id',
    failed_attempts     SMALLINT NOT NULL DEFAULT 0 CHECK (failed_attempts >= 0),
    locked_until        TIMESTAMPTZ,
    password_updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TRIGGER trg_auth_credentials_updated_at
    BEFORE UPDATE ON auth_credentials
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- FIDO2 / WebAuthn Passkeys
-- -----------------------------------------------------------------------------
CREATE TABLE webauthn_passkeys (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    credential_id       TEXT NOT NULL UNIQUE,
    public_key_cose     BYTEA NOT NULL,
    sign_count          BIGINT NOT NULL DEFAULT 0 CHECK (sign_count >= 0),
    device_name         TEXT NOT NULL,
    transports          TEXT[] NOT NULL DEFAULT ARRAY['internal', 'hybrid']::TEXT[],
    aaguid              UUID,
    backup_eligible     BOOLEAN NOT NULL DEFAULT true,
    backup_state        BOOLEAN NOT NULL DEFAULT false,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at        TIMESTAMPTZ,
    revoked_at          TIMESTAMPTZ
);

CREATE INDEX idx_webauthn_passkeys_user ON webauthn_passkeys (user_id) WHERE revoked_at IS NULL;

-- -----------------------------------------------------------------------------
-- Ed25519 Hardware Attestation Device Keys (Secure Enclave / StrongBox)
-- -----------------------------------------------------------------------------
CREATE TABLE device_keys_ed25519 (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    device_id           TEXT NOT NULL,
    device_label        TEXT NOT NULL,
    public_key_ed25519  BYTEA NOT NULL CHECK (octet_length(public_key_ed25519) = 32),
    attestation_format  TEXT NOT NULL DEFAULT 'none'
        CHECK (attestation_format IN ('none', 'apple-app-attest', 'android-key-attestation', 'webauthn-packed', 'software-enclave')),
    attestation_payload BYTEA,
    platform            TEXT NOT NULL DEFAULT 'unknown',
    trusted_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_signed_at      TIMESTAMPTZ,
    revoked_at          TIMESTAMPTZ,
    UNIQUE (user_id, device_id)
);

CREATE INDEX idx_device_keys_ed25519_user ON device_keys_ed25519 (user_id) WHERE revoked_at IS NULL;

-- -----------------------------------------------------------------------------
-- Active Multi-Device Sessions
-- -----------------------------------------------------------------------------
CREATE TABLE auth_sessions (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    device_key_id       UUID REFERENCES device_keys_ed25519(id) ON DELETE SET NULL,
    device_label        TEXT NOT NULL,
    auth_method         TEXT NOT NULL
        CHECK (auth_method IN ('passkey', 'password', 'oauth_apple', 'oauth_google', 'device_enclave')),
    data_region         TEXT NOT NULL
        CHECK (data_region IN (
            'eu-west-paris',
            'us-east-virginia',
            'ap-northeast-tokyo',
            'af-west-dakar'
        )),
    ip_hash             TEXT,
    user_agent          TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at          TIMESTAMPTZ NOT NULL,
    revoked_at          TIMESTAMPTZ
);

CREATE INDEX idx_auth_sessions_user_active ON auth_sessions (user_id, expires_at) WHERE revoked_at IS NULL;

-- -----------------------------------------------------------------------------
-- Rotating Refresh Token Families (SHA-256 Hashed + RFC 9700 Reuse Detection)
-- -----------------------------------------------------------------------------
CREATE TABLE refresh_token_families (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    family_id           UUID NOT NULL,
    session_id          UUID NOT NULL REFERENCES auth_sessions(id) ON DELETE CASCADE,
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash          CHAR(64) NOT NULL UNIQUE CHECK (token_hash ~ '^[0-9a-f]{64}$'),
    rotated_from        UUID REFERENCES refresh_token_families(id) ON DELETE SET NULL,
    issued_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at          TIMESTAMPTZ NOT NULL,
    used_at             TIMESTAMPTZ,
    revoked_at          TIMESTAMPTZ,
    reuse_detected      BOOLEAN NOT NULL DEFAULT false,
    reuse_detected_at   TIMESTAMPTZ
);

CREATE INDEX idx_refresh_families_family_id ON refresh_token_families (family_id);
CREATE INDEX idx_refresh_families_session_id ON refresh_token_families (session_id);
CREATE INDEX idx_refresh_families_user_active ON refresh_token_families (user_id)
    WHERE revoked_at IS NULL AND used_at IS NULL;

-- -----------------------------------------------------------------------------
-- OAuth2 / OIDC External Identities (Apple / Google)
-- -----------------------------------------------------------------------------
CREATE TABLE oauth_identities (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider            TEXT NOT NULL CHECK (provider IN ('apple', 'google', 'oidc')),
    provider_subject    TEXT NOT NULL,
    email               TEXT,
    email_verified      BOOLEAN NOT NULL DEFAULT false,
    linked_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_login_at       TIMESTAMPTZ,
    UNIQUE (provider, provider_subject)
);

CREATE INDEX idx_oauth_identities_user ON oauth_identities (user_id);

-- -----------------------------------------------------------------------------
-- Immutable Security & Authentication Audit Log
-- -----------------------------------------------------------------------------
CREATE TABLE auth_audit_log (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID REFERENCES users(id) ON DELETE SET NULL,
    session_id          UUID REFERENCES auth_sessions(id) ON DELETE SET NULL,
    event_type          TEXT NOT NULL,
    outcome             TEXT NOT NULL CHECK (outcome IN ('success', 'failure', 'blocked', 'alert')),
    data_region         TEXT NOT NULL,
    ip_hash             TEXT,
    metadata            JSONB NOT NULL DEFAULT '{}'::JSONB,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_auth_audit_user_time ON auth_audit_log (user_id, created_at DESC);
CREATE INDEX idx_auth_audit_event_time ON auth_audit_log (event_type, created_at DESC);

CREATE OR REPLACE FUNCTION prevent_audit_log_mutation()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'auth_audit_log is append-only; UPDATE and DELETE are forbidden';
END;
$$;

CREATE TRIGGER trg_auth_audit_log_immutable
    BEFORE UPDATE OR DELETE ON auth_audit_log
    FOR EACH ROW
    EXECUTE FUNCTION prevent_audit_log_mutation();

-- -----------------------------------------------------------------------------
-- Row-Level Security Policies
-- -----------------------------------------------------------------------------
ALTER TABLE auth_credentials ENABLE ROW LEVEL SECURITY;
ALTER TABLE auth_credentials FORCE ROW LEVEL SECURITY;
CREATE POLICY auth_credentials_rls ON auth_credentials
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE webauthn_passkeys ENABLE ROW LEVEL SECURITY;
ALTER TABLE webauthn_passkeys FORCE ROW LEVEL SECURITY;
CREATE POLICY webauthn_passkeys_rls ON webauthn_passkeys
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE device_keys_ed25519 ENABLE ROW LEVEL SECURITY;
ALTER TABLE device_keys_ed25519 FORCE ROW LEVEL SECURITY;
CREATE POLICY device_keys_ed25519_rls ON device_keys_ed25519
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE auth_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE auth_sessions FORCE ROW LEVEL SECURITY;
CREATE POLICY auth_sessions_rls ON auth_sessions
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE refresh_token_families ENABLE ROW LEVEL SECURITY;
ALTER TABLE refresh_token_families FORCE ROW LEVEL SECURITY;
CREATE POLICY refresh_token_families_rls ON refresh_token_families
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE oauth_identities ENABLE ROW LEVEL SECURITY;
ALTER TABLE oauth_identities FORCE ROW LEVEL SECURITY;
CREATE POLICY oauth_identities_rls ON oauth_identities
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE auth_audit_log ENABLE ROW LEVEL SECURITY;
ALTER TABLE auth_audit_log FORCE ROW LEVEL SECURITY;
CREATE POLICY auth_audit_log_rls ON auth_audit_log
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

INSERT INTO schema_migrations (version, name)
VALUES (2, '0002_auth_passkeys_sessions')
ON CONFLICT (version) DO NOTHING;

COMMIT;
