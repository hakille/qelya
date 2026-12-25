-- =============================================================================
-- Liquid Cards OS — PostgreSQL 16 Production Migration 0001
-- Core Users, Data Residency Regions, AEAD Preferences & Row-Level Security
-- =============================================================================

BEGIN;

CREATE EXTENSION IF NOT EXISTS pgcrypto;

-- -----------------------------------------------------------------------------
-- Schema Migration Ledger
-- -----------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS schema_migrations (
    version     INTEGER PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    applied_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- -----------------------------------------------------------------------------
-- RFC 9562 UUIDv7 Generator (native PostgreSQL 16 PL/pgSQL implementation)
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION uuid_generate_v7()
RETURNS UUID
LANGUAGE plpgsql
VOLATILE
AS $$
DECLARE
    unix_ts_ms BYTEA;
    uuid_bytes BYTEA;
BEGIN
    unix_ts_ms := substring(int8send(floor(extract(epoch FROM clock_timestamp()) * 1000)::BIGINT) FROM 3 FOR 6);
    uuid_bytes := unix_ts_ms || gen_random_bytes(10);
    -- Set version to 7 (0111) in byte 6
    uuid_bytes := set_byte(uuid_bytes, 6, (get_byte(uuid_bytes, 6) & 15) | 112);
    -- Set RFC 4122/9562 variant (10xx) in byte 8
    uuid_bytes := set_byte(uuid_bytes, 8, (get_byte(uuid_bytes, 8) & 63) | 128);
    RETURN encode(uuid_bytes, 'hex')::UUID;
END;
$$;

-- -----------------------------------------------------------------------------
-- Shared Trigger & RLS Context Helper Functions
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION set_updated_at()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at := now();
    RETURN NEW;
END;
$$;

CREATE OR REPLACE FUNCTION app_current_user_id()
RETURNS UUID
LANGUAGE sql
STABLE
AS $$
    SELECT NULLIF(current_setting('app.current_user_id', true), '')::UUID;
$$;

CREATE OR REPLACE FUNCTION app_current_region()
RETURNS TEXT
LANGUAGE sql
STABLE
AS $$
    SELECT NULLIF(current_setting('app.current_region', true), '');
$$;

CREATE OR REPLACE FUNCTION app_is_service_role()
RETURNS BOOLEAN
LANGUAGE sql
STABLE
AS $$
    SELECT COALESCE(current_setting('app.service_role', true), '') = 'system';
$$;

-- -----------------------------------------------------------------------------
-- Core Users Table (Multi-Region Data Residency & Localization)
-- -----------------------------------------------------------------------------
CREATE TABLE users (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    external_ref    TEXT UNIQUE,
    email           TEXT NOT NULL,
    display_name    TEXT NOT NULL,
    data_region     TEXT NOT NULL
        CHECK (data_region IN (
            'eu-west-paris',
            'us-east-virginia',
            'ap-northeast-tokyo',
            'af-west-dakar'
        )),
    locale          TEXT NOT NULL DEFAULT 'fr-FR',
    currency        CHAR(3) NOT NULL DEFAULT 'EUR'
        CHECK (currency ~ '^[A-Z]{3}$'),
    tier            TEXT NOT NULL DEFAULT 'free'
        CHECK (tier IN ('free', 'pro', 'enterprise', 'sovereign')),
    status          TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'suspended', 'migrating', 'deleted')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX uq_users_email_lower ON users (lower(email));
CREATE INDEX idx_users_data_region ON users (data_region);
CREATE INDEX idx_users_tier_status ON users (tier, status);

CREATE TRIGGER trg_users_updated_at
    BEFORE UPDATE ON users
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- End-to-End Encrypted User Preferences (AEAD Blobs)
-- -----------------------------------------------------------------------------
CREATE TABLE user_preferences_encrypted (
    user_id         UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    data_region     TEXT NOT NULL
        CHECK (data_region IN (
            'eu-west-paris',
            'us-east-virginia',
            'ap-northeast-tokyo',
            'af-west-dakar'
        )),
    aead_algorithm  TEXT NOT NULL DEFAULT 'xchacha20poly1305'
        CHECK (aead_algorithm IN ('xchacha20poly1305', 'chacha20poly1305', 'aes256gcm')),
    key_version     INTEGER NOT NULL DEFAULT 1 CHECK (key_version > 0),
    nonce           BYTEA NOT NULL CHECK (octet_length(nonce) BETWEEN 12 AND 24),
    aad             BYTEA NOT NULL DEFAULT ''::BYTEA,
    ciphertext      BYTEA NOT NULL CHECK (octet_length(ciphertext) >= 16),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_user_prefs_region ON user_preferences_encrypted (data_region);

CREATE TRIGGER trg_user_prefs_updated_at
    BEFORE UPDATE ON user_preferences_encrypted
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- Row-Level Security (Strict Per-User & Regional Residency Isolation)
-- -----------------------------------------------------------------------------
ALTER TABLE users ENABLE ROW LEVEL SECURITY;
ALTER TABLE users FORCE ROW LEVEL SECURITY;

CREATE POLICY users_isolation_policy ON users
    USING (
        app_is_service_role()
        OR (
            id = app_current_user_id()
            AND (app_current_region() IS NULL OR data_region = app_current_region())
        )
    )
    WITH CHECK (
        app_is_service_role()
        OR (
            id = app_current_user_id()
            AND (app_current_region() IS NULL OR data_region = app_current_region())
        )
    );

ALTER TABLE user_preferences_encrypted ENABLE ROW LEVEL SECURITY;
ALTER TABLE user_preferences_encrypted FORCE ROW LEVEL SECURITY;

CREATE POLICY user_preferences_isolation_policy ON user_preferences_encrypted
    USING (
        app_is_service_role()
        OR (
            user_id = app_current_user_id()
            AND (app_current_region() IS NULL OR data_region = app_current_region())
        )
    )
    WITH CHECK (
        app_is_service_role()
        OR (
            user_id = app_current_user_id()
            AND (app_current_region() IS NULL OR data_region = app_current_region())
        )
    );

INSERT INTO schema_migrations (version, name)
VALUES (1, '0001_core_users_regions')
ON CONFLICT (version) DO NOTHING;

COMMIT;
