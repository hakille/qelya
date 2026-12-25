-- =============================================================================
-- Liquid Cards OS — PostgreSQL 16 Production Migration 0004
-- 4-Level AI Autonomy Policies, Point-of-Consequence Permission Requests &
-- Reversible AI Action Audit Log (Meta Muse Governance Pattern)
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- AI Autonomy Policies (Global + Per-Domain Levels 0..3)
-- 0 = Observe, 1 = Propose, 2 = Act-with-Undo, 3 = Autonomous-within-Guardrails
-- -----------------------------------------------------------------------------
CREATE TABLE ai_autonomy_policies (
    id                              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    domain                          TEXT NOT NULL
        CHECK (domain IN (
            'global',
            'payments',
            'subscriptions',
            'virtual_cards',
            'calendar',
            'messaging',
            'travel',
            'mcp_tools'
        )),
    autonomy_level                  SMALLINT NOT NULL DEFAULT 1
        CHECK (autonomy_level BETWEEN 0 AND 3),
    max_auto_amount_minor           BIGINT NOT NULL DEFAULT 0 CHECK (max_auto_amount_minor >= 0),
    require_biometric_above_minor   BIGINT NOT NULL DEFAULT 5000 CHECK (require_biometric_above_minor >= 0),
    currency                        CHAR(3) NOT NULL DEFAULT 'EUR' CHECK (currency ~ '^[A-Z]{3}$'),
    undo_window_seconds             INTEGER NOT NULL DEFAULT 300 CHECK (undo_window_seconds BETWEEN 0 AND 86400),
    emergency_kill_switch           BOOLEAN NOT NULL DEFAULT false,
    created_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, domain)
);

CREATE INDEX idx_ai_autonomy_policies_user ON ai_autonomy_policies (user_id, domain);

CREATE TRIGGER trg_ai_autonomy_policies_updated_at
    BEFORE UPDATE ON ai_autonomy_policies
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- Point-of-Consequence AI Permission Requests
-- -----------------------------------------------------------------------------
CREATE TABLE ai_permission_requests (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                 UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    domain                  TEXT NOT NULL,
    action_type             TEXT NOT NULL,
    title                   TEXT NOT NULL,
    reasoning               TEXT NOT NULL,
    impact                  TEXT NOT NULL,
    risk_level              TEXT NOT NULL
        CHECK (risk_level IN ('low', 'medium', 'high', 'critical')),
    reversible              BOOLEAN NOT NULL DEFAULT true,
    estimated_amount_minor  BIGINT CHECK (estimated_amount_minor IS NULL OR estimated_amount_minor >= 0),
    currency                CHAR(3) CHECK (currency IS NULL OR currency ~ '^[A-Z]{3}$'),
    proposed_payload        JSONB NOT NULL DEFAULT '{}'::JSONB,
    status                  TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'approved', 'denied', 'expired', 'executed', 'undone')),
    decided_by              TEXT,
    decided_at              TIMESTAMPTZ,
    expires_at              TIMESTAMPTZ NOT NULL DEFAULT (now() + INTERVAL '15 minutes'),
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_ai_perm_req_user_status ON ai_permission_requests (user_id, status, created_at DESC);
CREATE INDEX idx_ai_perm_req_expires ON ai_permission_requests (expires_at) WHERE status = 'pending';

CREATE TRIGGER trg_ai_permission_requests_updated_at
    BEFORE UPDATE ON ai_permission_requests
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- AI Action Audit Log (Supports Reversible Undo + Rollback Payload)
-- -----------------------------------------------------------------------------
CREATE TABLE ai_action_audit_log (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                 UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    permission_request_id   UUID REFERENCES ai_permission_requests(id) ON DELETE SET NULL,
    domain                  TEXT NOT NULL,
    action_type             TEXT NOT NULL,
    autonomy_level          SMALLINT NOT NULL CHECK (autonomy_level BETWEEN 0 AND 3),
    reasoning               TEXT NOT NULL,
    executed_payload        JSONB NOT NULL DEFAULT '{}'::JSONB,
    rollback_payload        JSONB,
    reversible              BOOLEAN NOT NULL DEFAULT true,
    executed_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    undo_deadline_at        TIMESTAMPTZ,
    undone_at               TIMESTAMPTZ,
    undone_by               TEXT,
    undo_reason             TEXT,
    CHECK (undone_at IS NULL OR reversible = true)
);

CREATE INDEX idx_ai_action_audit_user_time ON ai_action_audit_log (user_id, executed_at DESC);
CREATE INDEX idx_ai_action_audit_undoable ON ai_action_audit_log (user_id, undo_deadline_at)
    WHERE reversible = true AND undone_at IS NULL;

-- -----------------------------------------------------------------------------
-- Row-Level Security Policies
-- -----------------------------------------------------------------------------
ALTER TABLE ai_autonomy_policies ENABLE ROW LEVEL SECURITY;
ALTER TABLE ai_autonomy_policies FORCE ROW LEVEL SECURITY;
CREATE POLICY ai_autonomy_policies_rls ON ai_autonomy_policies
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE ai_permission_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE ai_permission_requests FORCE ROW LEVEL SECURITY;
CREATE POLICY ai_permission_requests_rls ON ai_permission_requests
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE ai_action_audit_log ENABLE ROW LEVEL SECURITY;
ALTER TABLE ai_action_audit_log FORCE ROW LEVEL SECURITY;
CREATE POLICY ai_action_audit_log_rls ON ai_action_audit_log
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

INSERT INTO schema_migrations (version, name)
VALUES (4, '0004_ai_autonomy_permissions')
ON CONFLICT (version) DO NOTHING;

COMMIT;
