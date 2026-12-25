-- =============================================================================
-- Liquid Cards OS — PostgreSQL 16 Production Migration 0005
-- Model Context Protocol (MCP) Servers, Tool Grants, Sentinel Proactive Goals
-- & Proactive A2UI 1.0 Signal Pulses
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- Registered MCP Servers (Declarative A2UI 1.0 Tool Providers)
-- -----------------------------------------------------------------------------
CREATE TABLE mcp_servers (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    server_slug     TEXT NOT NULL,
    display_name    TEXT NOT NULL,
    transport       TEXT NOT NULL
        CHECK (transport IN ('stdio', 'streamable_http', 'sse', 'quic_lcbp')),
    endpoint        TEXT NOT NULL,
    auth_mode       TEXT NOT NULL DEFAULT 'bearer'
        CHECK (auth_mode IN ('none', 'bearer', 'oauth2_pkce', 'mtls', 'ed25519_sig')),
    enabled         BOOLEAN NOT NULL DEFAULT true,
    scopes          TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    trust_tier      TEXT NOT NULL DEFAULT 'sandboxed'
        CHECK (trust_tier IN ('first_party', 'verified', 'sandboxed')),
    a2ui_version    TEXT NOT NULL DEFAULT '1.0',
    last_health_at  TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, server_slug)
);

CREATE INDEX idx_mcp_servers_user_enabled ON mcp_servers (user_id, enabled);

CREATE TRIGGER trg_mcp_servers_updated_at
    BEFORE UPDATE ON mcp_servers
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- Granular MCP Tool Capability Grants
-- -----------------------------------------------------------------------------
CREATE TABLE mcp_tool_grants (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    mcp_server_id                   UUID NOT NULL REFERENCES mcp_servers(id) ON DELETE CASCADE,
    tool_name                       TEXT NOT NULL,
    required_autonomy_level         SMALLINT NOT NULL DEFAULT 1
        CHECK (required_autonomy_level BETWEEN 0 AND 3),
    granted_scopes                  TEXT[] NOT NULL DEFAULT ARRAY[]::TEXT[],
    max_calls_per_hour              INTEGER NOT NULL DEFAULT 60 CHECK (max_calls_per_hour > 0),
    requires_point_of_consequence   BOOLEAN NOT NULL DEFAULT true,
    enabled                         BOOLEAN NOT NULL DEFAULT true,
    granted_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at                      TIMESTAMPTZ,
    UNIQUE (mcp_server_id, tool_name)
);

CREATE INDEX idx_mcp_tool_grants_user ON mcp_tool_grants (user_id, mcp_server_id)
    WHERE enabled = true AND revoked_at IS NULL;

-- -----------------------------------------------------------------------------
-- Sentinel Background Proactive Goals (Meta Muse Pattern)
-- -----------------------------------------------------------------------------
CREATE TABLE proactive_goals (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    goal_type           TEXT NOT NULL,
    title               TEXT NOT NULL,
    description         TEXT NOT NULL,
    domain              TEXT NOT NULL,
    cadence_cron        TEXT NOT NULL DEFAULT '*/15 * * * *',
    autonomy_level      SMALLINT NOT NULL DEFAULT 1 CHECK (autonomy_level BETWEEN 0 AND 3),
    status              TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'paused', 'completed', 'archived')),
    conditions          JSONB NOT NULL DEFAULT '{}'::JSONB,
    last_evaluated_at   TIMESTAMPTZ,
    next_evaluation_at  TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_proactive_goals_user_status ON proactive_goals (user_id, status);
CREATE INDEX idx_proactive_goals_schedule ON proactive_goals (next_evaluation_at)
    WHERE status = 'active';

CREATE TRIGGER trg_proactive_goals_updated_at
    BEFORE UPDATE ON proactive_goals
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- Proactive Pulses (Declarative A2UI 1.0 Cards & Actionable Signals)
-- -----------------------------------------------------------------------------
CREATE TABLE proactive_pulses (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    goal_id             UUID REFERENCES proactive_goals(id) ON DELETE SET NULL,
    pulse_kind          TEXT NOT NULL,
    priority            TEXT NOT NULL DEFAULT 'normal'
        CHECK (priority IN ('low', 'normal', 'high', 'urgent')),
    title               TEXT NOT NULL,
    summary             TEXT NOT NULL,
    a2ui_card_payload   JSONB NOT NULL DEFAULT '{}'::JSONB,
    suggested_action    JSONB,
    status              TEXT NOT NULL DEFAULT 'unread'
        CHECK (status IN ('unread', 'surfaced', 'acted', 'dismissed', 'snoozed', 'expired')),
    snoozed_until       TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    acted_at            TIMESTAMPTZ
);

CREATE INDEX idx_proactive_pulses_user_feed ON proactive_pulses (user_id, status, created_at DESC);
CREATE INDEX idx_proactive_pulses_goal ON proactive_pulses (goal_id);

-- -----------------------------------------------------------------------------
-- Row-Level Security Policies
-- -----------------------------------------------------------------------------
ALTER TABLE mcp_servers ENABLE ROW LEVEL SECURITY;
ALTER TABLE mcp_servers FORCE ROW LEVEL SECURITY;
CREATE POLICY mcp_servers_rls ON mcp_servers
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE mcp_tool_grants ENABLE ROW LEVEL SECURITY;
ALTER TABLE mcp_tool_grants FORCE ROW LEVEL SECURITY;
CREATE POLICY mcp_tool_grants_rls ON mcp_tool_grants
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE proactive_goals ENABLE ROW LEVEL SECURITY;
ALTER TABLE proactive_goals FORCE ROW LEVEL SECURITY;
CREATE POLICY proactive_goals_rls ON proactive_goals
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE proactive_pulses ENABLE ROW LEVEL SECURITY;
ALTER TABLE proactive_pulses FORCE ROW LEVEL SECURITY;
CREATE POLICY proactive_pulses_rls ON proactive_pulses
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

INSERT INTO schema_migrations (version, name)
VALUES (5, '0005_mcp_proactive_signals')
ON CONFLICT (version) DO NOTHING;

COMMIT;
