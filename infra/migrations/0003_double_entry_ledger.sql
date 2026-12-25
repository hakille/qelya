-- =============================================================================
-- Liquid Cards OS — PostgreSQL 16 Production Migration 0003
-- Double-Entry Financial Ledger, Deferred Balance Trigger, Idempotency Keys,
-- Zero-Trust TX_CHALLENGE, Virtual Cards & Subscription Kill-Switch
-- =============================================================================

BEGIN;

-- -----------------------------------------------------------------------------
-- Ledger Accounts (Chart of Accounts per User & Currency)
-- -----------------------------------------------------------------------------
CREATE TABLE ledger_accounts (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    account_code    TEXT NOT NULL,
    account_name    TEXT NOT NULL,
    account_type    TEXT NOT NULL
        CHECK (account_type IN ('asset', 'liability', 'equity', 'revenue', 'expense')),
    currency        CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    data_region     TEXT NOT NULL
        CHECK (data_region IN (
            'eu-west-paris',
            'us-east-virginia',
            'ap-northeast-tokyo',
            'af-west-dakar'
        )),
    status          TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'frozen', 'closed')),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    closed_at       TIMESTAMPTZ,
    UNIQUE (user_id, account_code, currency)
);

CREATE INDEX idx_ledger_accounts_user ON ledger_accounts (user_id, currency);

-- -----------------------------------------------------------------------------
-- Idempotency Keys (Exactly-Once Financial Execution Guard)
-- -----------------------------------------------------------------------------
CREATE TABLE idempotency_keys (
    id              UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id         UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    scope           TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    request_hash    CHAR(64) NOT NULL CHECK (request_hash ~ '^[0-9a-f]{64}$'),
    status          TEXT NOT NULL DEFAULT 'in_progress'
        CHECK (status IN ('in_progress', 'completed', 'failed')),
    response_status SMALLINT,
    response_body   JSONB,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at      TIMESTAMPTZ NOT NULL DEFAULT (now() + INTERVAL '24 hours'),
    UNIQUE (user_id, scope, idempotency_key)
);

CREATE INDEX idx_idempotency_keys_expires ON idempotency_keys (expires_at);

-- -----------------------------------------------------------------------------
-- Zero-Trust Hardware-Signed TX_CHALLENGE Coordinator
-- -----------------------------------------------------------------------------
CREATE TABLE tx_challenges (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    device_key_id       UUID REFERENCES device_keys_ed25519(id) ON DELETE SET NULL,
    nonce_hex           CHAR(64) NOT NULL UNIQUE CHECK (nonce_hex ~ '^[0-9a-f]{64}$'),
    payload_sha256      CHAR(64) NOT NULL CHECK (payload_sha256 ~ '^[0-9a-f]{64}$'),
    amount_minor        BIGINT NOT NULL CHECK (amount_minor > 0),
    currency            CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    recipient_ref       TEXT NOT NULL,
    min_hold_ms         INTEGER NOT NULL DEFAULT 1500 CHECK (min_hold_ms >= 0),
    verified_hold_ms    INTEGER,
    signature_ed25519   BYTEA CHECK (signature_ed25519 IS NULL OR octet_length(signature_ed25519) = 64),
    status              TEXT NOT NULL DEFAULT 'pending'
        CHECK (status IN ('pending', 'verified', 'consumed', 'expired', 'rejected')),
    issued_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at          TIMESTAMPTZ NOT NULL,
    consumed_at         TIMESTAMPTZ
);

CREATE INDEX idx_tx_challenges_user_status ON tx_challenges (user_id, status, expires_at);

-- -----------------------------------------------------------------------------
-- Double-Entry Journal Headers (Immutable Once Posted)
-- -----------------------------------------------------------------------------
CREATE TABLE ledger_journal_entries (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    idempotency_key_id  UUID UNIQUE REFERENCES idempotency_keys(id) ON DELETE RESTRICT,
    tx_challenge_id     UUID UNIQUE REFERENCES tx_challenges(id) ON DELETE RESTRICT,
    reference           TEXT NOT NULL,
    description         TEXT NOT NULL,
    currency            CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    data_region         TEXT NOT NULL
        CHECK (data_region IN (
            'eu-west-paris',
            'us-east-virginia',
            'ap-northeast-tokyo',
            'af-west-dakar'
        )),
    status              TEXT NOT NULL DEFAULT 'posted'
        CHECK (status IN ('posted', 'reversed')),
    reversal_of_id      UUID REFERENCES ledger_journal_entries(id) ON DELETE RESTRICT,
    metadata            JSONB NOT NULL DEFAULT '{}'::JSONB,
    posted_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_ledger_entries_user_time ON ledger_journal_entries (user_id, posted_at DESC);

-- -----------------------------------------------------------------------------
-- Double-Entry Journal Lines (Strict Minor Units, Positive Debit OR Credit)
-- -----------------------------------------------------------------------------
CREATE TABLE ledger_journal_lines (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    journal_entry_id    UUID NOT NULL REFERENCES ledger_journal_entries(id) ON DELETE RESTRICT,
    account_id          UUID NOT NULL REFERENCES ledger_accounts(id) ON DELETE RESTRICT,
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    debit_minor         BIGINT NOT NULL DEFAULT 0 CHECK (debit_minor >= 0),
    credit_minor        BIGINT NOT NULL DEFAULT 0 CHECK (credit_minor >= 0),
    currency            CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    memo                TEXT,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (
        (debit_minor > 0 AND credit_minor = 0)
        OR (credit_minor > 0 AND debit_minor = 0)
    )
);

CREATE INDEX idx_ledger_lines_entry ON ledger_journal_lines (journal_entry_id);
CREATE INDEX idx_ledger_lines_account ON ledger_journal_lines (account_id, created_at DESC);

-- -----------------------------------------------------------------------------
-- Deferred Constraint Trigger: Guarantees SUM(debit) = SUM(credit) at COMMIT
-- -----------------------------------------------------------------------------
CREATE OR REPLACE FUNCTION verify_journal_entry_balanced()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
DECLARE
    target_entry_id UUID;
    total_debit     BIGINT;
    total_credit    BIGINT;
    line_count      BIGINT;
    distinct_ccy    BIGINT;
BEGIN
    target_entry_id := COALESCE(NEW.journal_entry_id, OLD.journal_entry_id);

    SELECT
        COALESCE(SUM(debit_minor), 0),
        COALESCE(SUM(credit_minor), 0),
        COUNT(*),
        COUNT(DISTINCT currency)
    INTO total_debit, total_credit, line_count, distinct_ccy
    FROM ledger_journal_lines
    WHERE journal_entry_id = target_entry_id;

    IF line_count < 2 THEN
        RAISE EXCEPTION
            'Double-entry invariant violated for journal_entry_id %: expected at least 2 lines, got %',
            target_entry_id, line_count;
    END IF;

    IF distinct_ccy <> 1 THEN
        RAISE EXCEPTION
            'Multi-currency mismatch in journal_entry_id %: all lines must share 1 currency (found %)',
            target_entry_id, distinct_ccy;
    END IF;

    IF total_debit <> total_credit THEN
        RAISE EXCEPTION
            'Double-entry imbalance for journal_entry_id %: SUM(debit)=% <> SUM(credit)=%',
            target_entry_id, total_debit, total_credit;
    END IF;

    RETURN NULL;
END;
$$;

CREATE CONSTRAINT TRIGGER trg_verify_journal_entry_balanced
    AFTER INSERT OR UPDATE OR DELETE ON ledger_journal_lines
    DEFERRABLE INITIALLY DEFERRED
    FOR EACH ROW
    EXECUTE FUNCTION verify_journal_entry_balanced();

-- Prevent tampering with posted journal lines (corrections must use reversal entries)
CREATE OR REPLACE FUNCTION prevent_ledger_line_mutation()
RETURNS TRIGGER
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'ledger_journal_lines are immutable; post a compensating reversal entry instead';
END;
$$;

CREATE TRIGGER trg_ledger_lines_immutable
    BEFORE UPDATE OR DELETE ON ledger_journal_lines
    FOR EACH ROW
    EXECUTE FUNCTION prevent_ledger_line_mutation();

-- -----------------------------------------------------------------------------
-- Single-Use & Merchant-Locked Virtual Cards
-- -----------------------------------------------------------------------------
CREATE TABLE virtual_cards (
    id                      UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id                 UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    ledger_account_id       UUID NOT NULL REFERENCES ledger_accounts(id) ON DELETE RESTRICT,
    card_label              TEXT NOT NULL,
    last4                   CHAR(4) NOT NULL CHECK (last4 ~ '^[0-9]{4}$'),
    pan_token               TEXT NOT NULL UNIQUE,
    merchant_lock           TEXT,
    spending_limit_minor    BIGINT NOT NULL CHECK (spending_limit_minor > 0),
    spent_minor             BIGINT NOT NULL DEFAULT 0 CHECK (spent_minor >= 0),
    currency                CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    single_use              BOOLEAN NOT NULL DEFAULT false,
    status                  TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'frozen', 'burned', 'expired')),
    expires_at              TIMESTAMPTZ NOT NULL,
    frozen_at               TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at              TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_virtual_cards_user_status ON virtual_cards (user_id, status);

CREATE TRIGGER trg_virtual_cards_updated_at
    BEFORE UPDATE ON virtual_cards
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- Subscriptions & Instant Kill-Switch Controls
-- -----------------------------------------------------------------------------
CREATE TABLE subscriptions (
    id                  UUID PRIMARY KEY DEFAULT uuid_generate_v7(),
    user_id             UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    virtual_card_id     UUID REFERENCES virtual_cards(id) ON DELETE SET NULL,
    merchant_name       TEXT NOT NULL,
    merchant_mcc        CHAR(4),
    amount_minor        BIGINT NOT NULL CHECK (amount_minor > 0),
    currency            CHAR(3) NOT NULL CHECK (currency ~ '^[A-Z]{3}$'),
    billing_cycle       TEXT NOT NULL DEFAULT 'monthly'
        CHECK (billing_cycle IN ('weekly', 'monthly', 'quarterly', 'annual')),
    next_charge_at      TIMESTAMPTZ,
    kill_switch_enabled BOOLEAN NOT NULL DEFAULT false,
    status              TEXT NOT NULL DEFAULT 'active'
        CHECK (status IN ('active', 'paused', 'blocked', 'canceled')),
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_subscriptions_user_status ON subscriptions (user_id, status);

CREATE TRIGGER trg_subscriptions_updated_at
    BEFORE UPDATE ON subscriptions
    FOR EACH ROW
    EXECUTE FUNCTION set_updated_at();

-- -----------------------------------------------------------------------------
-- Row-Level Security Policies
-- -----------------------------------------------------------------------------
ALTER TABLE ledger_accounts ENABLE ROW LEVEL SECURITY;
ALTER TABLE ledger_accounts FORCE ROW LEVEL SECURITY;
CREATE POLICY ledger_accounts_rls ON ledger_accounts
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE idempotency_keys ENABLE ROW LEVEL SECURITY;
ALTER TABLE idempotency_keys FORCE ROW LEVEL SECURITY;
CREATE POLICY idempotency_keys_rls ON idempotency_keys
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE tx_challenges ENABLE ROW LEVEL SECURITY;
ALTER TABLE tx_challenges FORCE ROW LEVEL SECURITY;
CREATE POLICY tx_challenges_rls ON tx_challenges
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE ledger_journal_entries ENABLE ROW LEVEL SECURITY;
ALTER TABLE ledger_journal_entries FORCE ROW LEVEL SECURITY;
CREATE POLICY ledger_journal_entries_rls ON ledger_journal_entries
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE ledger_journal_lines ENABLE ROW LEVEL SECURITY;
ALTER TABLE ledger_journal_lines FORCE ROW LEVEL SECURITY;
CREATE POLICY ledger_journal_lines_rls ON ledger_journal_lines
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE virtual_cards ENABLE ROW LEVEL SECURITY;
ALTER TABLE virtual_cards FORCE ROW LEVEL SECURITY;
CREATE POLICY virtual_cards_rls ON virtual_cards
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

ALTER TABLE subscriptions ENABLE ROW LEVEL SECURITY;
ALTER TABLE subscriptions FORCE ROW LEVEL SECURITY;
CREATE POLICY subscriptions_rls ON subscriptions
    USING (app_is_service_role() OR user_id = app_current_user_id())
    WITH CHECK (app_is_service_role() OR user_id = app_current_user_id());

INSERT INTO schema_migrations (version, name)
VALUES (3, '0003_double_entry_ledger')
ON CONFLICT (version) DO NOTHING;

COMMIT;
