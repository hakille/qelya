use std::collections::BTreeMap;
use std::path::Path;

use chrono::{Datelike, Duration, Utc};
use liquid_crypto::{
    generate_nonce_hex, validate_public_key_hex, verify_payment_signature, PaymentChallengePayload,
    ServerAttestor,
};
use parking_lot::Mutex;
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use uuid::Uuid;

use crate::error::LedgerError;
use crate::models::{
    accounts, calculate_interchange_minor, validate_balanced_lines, validate_currency,
    AccountBalanceRow, AuthorizationDecision, CurrencyTrialBalance, DenialReason, DeviceKeyRecord,
    EntryDirection, ExecutePaymentRequest, IssuedTxChallenge, JournalEntry, JournalLine,
    NewJournalEntry, NewJournalLine, PaymentRailKind, SeedReport, SettlementReceipt,
    SingleUseVirtualCard, SubscriptionRecord, TrialBalanceReport, VaultBalanceSnapshot,
    VirtualCardStatus,
};
use crate::store::LedgerStore;

const DEMO_USER_ID: &str = "usr_demo";
const DEMO_CURRENCY: &str = "EUR";

/// Production-quality embedded SQLite implementation of [`LedgerStore`].
///
/// Features:
/// - WAL journal mode + `foreign_keys = ON` + `busy_timeout = 5000ms`
/// - `BEGIN IMMEDIATE` atomic transactions with `CHECK (amount_minor > 0)` DB constraints
/// - Hard runtime + database double-entry conservation (`sum(debits) == sum(credits)`)
/// - Strict idempotency table (`idempotency_keys`) safe under concurrent multi-threaded retries
/// - Zero-trust `TX_CHALLENGE` coordinator with Ed25519 signature verification & server attestation
/// - Virtual card & subscription kill-switch enforcement
pub struct SqliteLedgerStore {
    conn: Mutex<Connection>,
    attestor: ServerAttestor,
}

impl SqliteLedgerStore {
    /// Creates an in-memory SQLite ledger with a freshly generated [`ServerAttestor`].
    pub fn in_memory() -> Result<Self, LedgerError> {
        Self::in_memory_with_attestor(ServerAttestor::generate("srv-attest-ephemeral"))
    }

    /// Creates an in-memory SQLite ledger with an explicit [`ServerAttestor`].
    pub fn in_memory_with_attestor(attestor: ServerAttestor) -> Result<Self, LedgerError> {
        let conn = Connection::open_in_memory()?;
        Self::from_connection(conn, attestor)
    }

    /// Opens or creates a file-backed SQLite ledger (WAL mode enabled) with a fresh [`ServerAttestor`].
    pub fn open(path: impl AsRef<Path>) -> Result<Self, LedgerError> {
        Self::open_with_attestor(path, ServerAttestor::generate("srv-attest-default"))
    }

    /// Opens or creates a file-backed SQLite ledger (WAL mode enabled) with an explicit [`ServerAttestor`].
    pub fn open_with_attestor(
        path: impl AsRef<Path>,
        attestor: ServerAttestor,
    ) -> Result<Self, LedgerError> {
        let conn = Connection::open(path)?;
        Self::from_connection(conn, attestor)
    }

    fn from_connection(conn: Connection, attestor: ServerAttestor) -> Result<Self, LedgerError> {
        configure_connection(&conn)?;
        init_schema(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            attestor,
        })
    }
}

fn configure_connection(conn: &Connection) -> Result<(), LedgerError> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA busy_timeout = 5000;
         PRAGMA synchronous = NORMAL;",
    )?;
    // Enable WAL mode for file-backed DBs (returns "memory" harmlessly for :memory: DBs).
    let _: String = conn.query_row("PRAGMA journal_mode = WAL;", [], |row| row.get(0))?;
    Ok(())
}

fn init_schema(conn: &Connection) -> Result<(), LedgerError> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS journal_entries (
            id TEXT PRIMARY KEY,
            entry_type TEXT NOT NULL,
            reference_id TEXT,
            description TEXT NOT NULL,
            created_at_epoch INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS journal_lines (
            id TEXT PRIMARY KEY,
            entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
            account TEXT NOT NULL,
            owner_id TEXT NOT NULL,
            direction TEXT NOT NULL CHECK (direction IN ('DEBIT', 'CREDIT')),
            amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
            currency TEXT NOT NULL CHECK (length(currency) = 3)
        );

        CREATE INDEX IF NOT EXISTS idx_journal_lines_entry
            ON journal_lines(entry_id);
        CREATE INDEX IF NOT EXISTS idx_journal_lines_owner_acct_ccy
            ON journal_lines(owner_id, account, currency);

        CREATE TABLE IF NOT EXISTS device_keys (
            user_id TEXT NOT NULL,
            key_id TEXT NOT NULL,
            pubkey_hex TEXT NOT NULL,
            registered_at_epoch INTEGER NOT NULL,
            active INTEGER NOT NULL DEFAULT 1,
            PRIMARY KEY (user_id, key_id),
            UNIQUE (user_id, pubkey_hex)
        );

        CREATE TABLE IF NOT EXISTS tx_challenges (
            challenge_id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            merchant_id TEXT NOT NULL,
            merchant_name TEXT NOT NULL,
            amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
            currency TEXT NOT NULL CHECK (length(currency) = 3),
            nonce_hex TEXT NOT NULL UNIQUE,
            rail TEXT NOT NULL,
            issued_at_epoch INTEGER NOT NULL,
            expires_at_epoch INTEGER NOT NULL,
            server_attestation_hex TEXT NOT NULL,
            server_pubkey_hex TEXT NOT NULL,
            consumed_at_epoch INTEGER
        );

        CREATE TABLE IF NOT EXISTS settlement_receipts (
            receipt_id TEXT PRIMARY KEY,
            journal_entry_id TEXT NOT NULL REFERENCES journal_entries(id) ON DELETE RESTRICT,
            challenge_id TEXT NOT NULL UNIQUE REFERENCES tx_challenges(challenge_id) ON DELETE RESTRICT,
            user_id TEXT NOT NULL,
            idempotency_key TEXT NOT NULL UNIQUE,
            receipt_json TEXT NOT NULL,
            settled_at_epoch INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS idempotency_keys (
            idempotency_key TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            challenge_id TEXT NOT NULL,
            receipt_json TEXT NOT NULL,
            created_at_epoch INTEGER NOT NULL
        );

        CREATE TABLE IF NOT EXISTS subscriptions (
            id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            merchant_id TEXT NOT NULL,
            merchant_name TEXT NOT NULL,
            category TEXT NOT NULL,
            amount_minor INTEGER NOT NULL CHECK (amount_minor > 0),
            currency TEXT NOT NULL CHECK (length(currency) = 3),
            renewal_date TEXT NOT NULL,
            virtual_card_id TEXT NOT NULL UNIQUE,
            virtual_card_last4 TEXT NOT NULL,
            status_json TEXT NOT NULL,
            updated_at_epoch INTEGER NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_subscriptions_user
            ON subscriptions(user_id);

        CREATE TABLE IF NOT EXISTS single_use_virtual_cards (
            card_id TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            merchant_name TEXT NOT NULL,
            exact_amount_minor INTEGER NOT NULL CHECK (exact_amount_minor > 0),
            currency TEXT NOT NULL CHECK (length(currency) = 3),
            masked_number TEXT NOT NULL,
            last4 TEXT NOT NULL,
            cvv TEXT NOT NULL,
            expiry TEXT NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('ACTIVE', 'FROZEN')),
            used INTEGER NOT NULL DEFAULT 0,
            created_at_epoch INTEGER NOT NULL,
            used_at_epoch INTEGER
        );

        CREATE INDEX IF NOT EXISTS idx_single_use_cards_user
            ON single_use_virtual_cards(user_id);
        ",
    )?;
    Ok(())
}

fn now_epoch() -> i64 {
    Utc::now().timestamp()
}

fn post_journal_entry_tx(
    tx: &Transaction<'_>,
    entry: NewJournalEntry,
    created_at_epoch: i64,
) -> Result<JournalEntry, LedgerError> {
    validate_balanced_lines(&entry.lines)?;

    // Hard runtime conservation assertion in addition to validate_balanced_lines.
    let (sum_debits, sum_credits) = entry.lines.iter().fold((0i128, 0i128), |acc, l| match l.direction {
        EntryDirection::Debit => (acc.0 + l.amount_minor as i128, acc.1),
        EntryDirection::Credit => (acc.0, acc.1 + l.amount_minor as i128),
    });
    assert_eq!(
        sum_debits, sum_credits,
        "double-entry invariant violated: debits ({sum_debits}) != credits ({sum_credits})"
    );

    let entry_id = format!("je_{}", Uuid::new_v4().simple());
    tx.execute(
        "INSERT INTO journal_entries (id, entry_type, reference_id, description, created_at_epoch)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            entry_id,
            entry.entry_type,
            entry.reference_id,
            entry.description,
            created_at_epoch
        ],
    )?;

    let mut persisted_lines = Vec::with_capacity(entry.lines.len());
    for line in entry.lines {
        let line_id = format!("jl_{}", Uuid::new_v4().simple());
        tx.execute(
            "INSERT INTO journal_lines (id, entry_id, account, owner_id, direction, amount_minor, currency)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                line_id,
                entry_id,
                line.account,
                line.owner_id,
                line.direction.as_str(),
                line.amount_minor,
                line.currency
            ],
        )?;
        persisted_lines.push(JournalLine {
            id: line_id,
            entry_id: entry_id.clone(),
            account: line.account,
            owner_id: line.owner_id,
            direction: line.direction,
            amount_minor: line.amount_minor,
            currency: line.currency,
        });
    }

    Ok(JournalEntry {
        id: entry_id,
        entry_type: entry.entry_type,
        reference_id: entry.reference_id,
        description: entry.description,
        created_at_epoch,
        lines: persisted_lines,
    })
}

fn account_balance_tx(
    conn: &Connection,
    owner_id: &str,
    account: &str,
    currency: &str,
) -> Result<i64, LedgerError> {
    let balance: i64 = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN direction = 'DEBIT' THEN amount_minor ELSE -amount_minor END), 0)
         FROM journal_lines
         WHERE owner_id = ?1 AND account = ?2 AND currency = ?3",
        params![owner_id, account, currency],
        |row| row.get(0),
    )?;
    Ok(balance)
}

fn build_balance_snapshot(
    conn: &Connection,
    user_id: &str,
    currency: &str,
) -> Result<VaultBalanceSnapshot, LedgerError> {
    let spendable_checking_minor = account_balance_tx(conn, user_id, accounts::USER_CHECKING, currency)?;
    let vault_reserved_minor =
        account_balance_tx(conn, user_id, accounts::USER_VAULT_RESERVED, currency)?;
    let total_checking_minor = spendable_checking_minor
        .checked_add(vault_reserved_minor)
        .ok_or(LedgerError::ArithmeticOverflow)?;
    Ok(VaultBalanceSnapshot {
        user_id: user_id.to_string(),
        currency: currency.to_string(),
        total_checking_minor,
        spendable_checking_minor,
        vault_reserved_minor,
        remaining_to_live_minor: spendable_checking_minor,
    })
}

fn build_payment_lines(
    user_id: &str,
    merchant_id: &str,
    amount_minor: i64,
    currency: &str,
    via_virtual_card: Option<&str>,
) -> (Vec<NewJournalLine>, i64) {
    let interchange_minor = calculate_interchange_minor(amount_minor);
    let merchant_acct = accounts::merchant(merchant_id);
    let mut lines = Vec::with_capacity(6);

    if let Some(vc_id) = via_virtual_card {
        let vc_acct = accounts::virtual_card(vc_id);
        // Clearing pass-through via virtual_card:<id>
        lines.push(NewJournalLine {
            account: accounts::USER_CHECKING.to_string(),
            owner_id: user_id.to_string(),
            direction: EntryDirection::Credit,
            amount_minor,
            currency: currency.to_string(),
        });
        lines.push(NewJournalLine {
            account: vc_acct.clone(),
            owner_id: user_id.to_string(),
            direction: EntryDirection::Debit,
            amount_minor,
            currency: currency.to_string(),
        });
        lines.push(NewJournalLine {
            account: vc_acct,
            owner_id: user_id.to_string(),
            direction: EntryDirection::Credit,
            amount_minor,
            currency: currency.to_string(),
        });
        lines.push(NewJournalLine {
            account: merchant_acct.clone(),
            owner_id: merchant_acct.clone(),
            direction: EntryDirection::Debit,
            amount_minor,
            currency: currency.to_string(),
        });
    } else {
        // Direct user:checking -> merchant:<id>
        lines.push(NewJournalLine {
            account: accounts::USER_CHECKING.to_string(),
            owner_id: user_id.to_string(),
            direction: EntryDirection::Credit,
            amount_minor,
            currency: currency.to_string(),
        });
        lines.push(NewJournalLine {
            account: merchant_acct.clone(),
            owner_id: merchant_acct.clone(),
            direction: EntryDirection::Debit,
            amount_minor,
            currency: currency.to_string(),
        });
    }

    // Transparent 0.8% merchant interchange recorded between merchant:<id> and fees:interchange
    // so the user pays the exact amount while the merchant bears interchange transparently.
    if interchange_minor > 0 {
        lines.push(NewJournalLine {
            account: merchant_acct.clone(),
            owner_id: merchant_acct,
            direction: EntryDirection::Credit,
            amount_minor: interchange_minor,
            currency: currency.to_string(),
        });
        lines.push(NewJournalLine {
            account: accounts::FEES_INTERCHANGE.to_string(),
            owner_id: "system".to_string(),
            direction: EntryDirection::Debit,
            amount_minor: interchange_minor,
            currency: currency.to_string(),
        });
    }

    (lines, interchange_minor)
}

fn slugify_merchant(name: &str) -> String {
    let slug: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = slug.trim_matches('_');
    if trimmed.is_empty() {
        "merchant".to_string()
    } else {
        trimmed.to_string()
    }
}

fn row_to_subscription(row: &rusqlite::Row<'_>) -> Result<SubscriptionRecord, LedgerError> {
    let status_json: String = row.get(10)?;
    let status: VirtualCardStatus = serde_json::from_str(&status_json)?;
    Ok(SubscriptionRecord {
        id: row.get(0)?,
        user_id: row.get(1)?,
        merchant_id: row.get(2)?,
        merchant_name: row.get(3)?,
        category: row.get(4)?,
        amount_minor: row.get(5)?,
        currency: row.get(6)?,
        renewal_date: row.get(7)?,
        virtual_card_id: row.get(8)?,
        virtual_card_last4: row.get(9)?,
        status,
    })
}

fn row_to_single_use_card(row: &rusqlite::Row<'_>) -> Result<SingleUseVirtualCard, LedgerError> {
    let status_str: String = row.get(9)?;
    let status = match status_str.as_str() {
        "ACTIVE" => VirtualCardStatus::Active,
        "FROZEN" => VirtualCardStatus::Frozen,
        other => {
            return Err(LedgerError::InvalidInput(format!(
                "invalid single-use card status: {other}"
            )))
        }
    };
    let used_int: i64 = row.get(10)?;
    Ok(SingleUseVirtualCard {
        card_id: row.get(0)?,
        user_id: row.get(1)?,
        merchant_name: row.get(2)?,
        exact_amount_minor: row.get(3)?,
        currency: row.get(4)?,
        masked_number: row.get(5)?,
        last4: row.get(6)?,
        cvv: row.get(7)?,
        expiry: row.get(8)?,
        status,
        used: used_int != 0,
        created_at_epoch: row.get(11)?,
        used_at_epoch: row.get(12)?,
    })
}

impl LedgerStore for SqliteLedgerStore {
    fn server_pubkey_hex(&self) -> String {
        self.attestor.public_key_hex()
    }

    fn seed_demo_data(&self) -> Result<SeedReport, LedgerError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

        let existing_entries: i64 = tx.query_row(
            "SELECT COUNT(*) FROM journal_lines WHERE owner_id = ?1",
            params![DEMO_USER_ID],
            |r| r.get(0),
        )?;
        if existing_entries > 0 {
            let sub_count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM subscriptions WHERE user_id = ?1",
                params![DEMO_USER_ID],
                |r| r.get(0),
            )?;
            let balance = build_balance_snapshot(&tx, DEMO_USER_ID, DEMO_CURRENCY)?;
            tx.commit()?;
            return Ok(SeedReport {
                user_id: DEMO_USER_ID.to_string(),
                already_seeded: true,
                subscriptions_seeded: sub_count as usize,
                initial_entries_seeded: 0,
                balance,
            });
        }

        let base_ts = now_epoch() - 7 * 86_400;
        let mut entries_seeded = 0usize;

        // 1. Monthly salary funding: +2,150.00 EUR into user:checking
        post_journal_entry_tx(
            &tx,
            NewJournalEntry {
                entry_type: "FUNDING".to_string(),
                reference_id: Some("seed_salary_2026_12".to_string()),
                description: "Monthly payroll deposit (SEPA Instant)".to_string(),
                lines: vec![
                    NewJournalLine {
                        account: accounts::USER_CHECKING.to_string(),
                        owner_id: DEMO_USER_ID.to_string(),
                        direction: EntryDirection::Debit,
                        amount_minor: 215_000,
                        currency: DEMO_CURRENCY.to_string(),
                    },
                    NewJournalLine {
                        account: accounts::SYSTEM_FUNDING.to_string(),
                        owner_id: "system".to_string(),
                        direction: EntryDirection::Credit,
                        amount_minor: 215_000,
                        currency: DEMO_CURRENCY.to_string(),
                    },
                ],
            },
            base_ts,
        )?;
        entries_seeded += 1;

        // 2. Realistic initial transactions totaling 307.50 EUR
        //    Remaining checking before reserve = 2,150.00 - 307.50 = 1,842.50 EUR (184_250)
        let initial_txs: &[(&str, &str, i64, i64)] = &[
            ("mrc_carrefour", "Carrefour Market Paris 11e", 8_420, base_ts + 86_400),
            ("mrc_sncf", "SNCF Connect TGV INOUI", 6_800, base_ts + 2 * 86_400),
            ("mrc_edf", "EDF Energie Mensualite", 9_240, base_ts + 3 * 86_400),
            ("mrc_poilane", "Boulangerie Poilane", 1_490, base_ts + 4 * 86_400),
            ("mrc_pharma_monge", "Pharmacie Monge", 4_800, base_ts + 5 * 86_400),
        ];

        for (idx, (merchant_id, desc, amount_minor, ts)) in initial_txs.iter().enumerate() {
            let (lines, _) = build_payment_lines(DEMO_USER_ID, merchant_id, *amount_minor, DEMO_CURRENCY, None);
            post_journal_entry_tx(
                &tx,
                NewJournalEntry {
                    entry_type: "PAYMENT_SETTLEMENT".to_string(),
                    reference_id: Some(format!("seed_tx_{}", idx + 1)),
                    description: (*desc).to_string(),
                    lines,
                },
                *ts,
            )?;
            entries_seeded += 1;
        }

        // 3. Monthly budget vault reservation: 558.10 EUR (55_810) moved to user:vault_reserved
        //    Leaving spendable user:checking (remaining-to-live) = 1,284.40 EUR (128_440)
        post_journal_entry_tx(
            &tx,
            NewJournalEntry {
                entry_type: "VAULT_RESERVE".to_string(),
                reference_id: Some("seed_monthly_budget_reserve".to_string()),
                description: "Monthly recurring bills & budget vault reservation".to_string(),
                lines: vec![
                    NewJournalLine {
                        account: accounts::USER_VAULT_RESERVED.to_string(),
                        owner_id: DEMO_USER_ID.to_string(),
                        direction: EntryDirection::Debit,
                        amount_minor: 55_810,
                        currency: DEMO_CURRENCY.to_string(),
                    },
                    NewJournalLine {
                        account: accounts::USER_CHECKING.to_string(),
                        owner_id: DEMO_USER_ID.to_string(),
                        direction: EntryDirection::Credit,
                        amount_minor: 55_810,
                        currency: DEMO_CURRENCY.to_string(),
                    },
                ],
            },
            base_ts + 6 * 86_400,
        )?;
        entries_seeded += 1;

        struct SeedSubscriptionSpec {
            id: &'static str,
            merchant_id: &'static str,
            merchant_name: &'static str,
            category: &'static str,
            amount_minor: i64,
            renewal_date: &'static str,
            vc_id: &'static str,
            last4: &'static str,
        }

        // 4. Five realistic recurring subscriptions with isolated virtual cards
        let subscriptions = [
            SeedSubscriptionSpec {
                id: "sub_netflix",
                merchant_id: "mrc_netflix",
                merchant_name: "Netflix",
                category: "Streaming",
                amount_minor: 1_799,
                renewal_date: "2027-01-05",
                vc_id: "vc_sub_netflix",
                last4: "4821",
            },
            SeedSubscriptionSpec {
                id: "sub_spotify",
                merchant_id: "mrc_spotify",
                merchant_name: "Spotify Duo",
                category: "Music",
                amount_minor: 1_499,
                renewal_date: "2027-01-09",
                vc_id: "vc_sub_spotify",
                last4: "7314",
            },
            SeedSubscriptionSpec {
                id: "sub_adobe",
                merchant_id: "mrc_adobe",
                merchant_name: "Adobe CC",
                category: "Productivity",
                amount_minor: 2_399,
                renewal_date: "2027-01-14",
                vc_id: "vc_sub_adobe",
                last4: "9052",
            },
            SeedSubscriptionSpec {
                id: "sub_basicfit",
                merchant_id: "mrc_basicfit",
                merchant_name: "Basic-Fit",
                category: "Fitness",
                amount_minor: 2_999,
                renewal_date: "2027-01-01",
                vc_id: "vc_sub_basicfit",
                last4: "6183",
            },
            SeedSubscriptionSpec {
                id: "sub_icloud",
                merchant_id: "mrc_icloud",
                merchant_name: "iCloud+",
                category: "Cloud Storage",
                amount_minor: 299,
                renewal_date: "2027-01-19",
                vc_id: "vc_sub_icloud",
                last4: "2409",
            },
        ];

        let now = now_epoch();
        let active_json = serde_json::to_string(&VirtualCardStatus::Active)?;
        for sub in &subscriptions {
            tx.execute(
                "INSERT INTO subscriptions (
                    id, user_id, merchant_id, merchant_name, category,
                    amount_minor, currency, renewal_date,
                    virtual_card_id, virtual_card_last4, status_json, updated_at_epoch
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    sub.id,
                    DEMO_USER_ID,
                    sub.merchant_id,
                    sub.merchant_name,
                    sub.category,
                    sub.amount_minor,
                    DEMO_CURRENCY,
                    sub.renewal_date,
                    sub.vc_id,
                    sub.last4,
                    active_json,
                    now
                ],
            )?;
        }

        let balance = build_balance_snapshot(&tx, DEMO_USER_ID, DEMO_CURRENCY)?;
        tx.commit()?;

        Ok(SeedReport {
            user_id: DEMO_USER_ID.to_string(),
            already_seeded: false,
            subscriptions_seeded: subscriptions.len(),
            initial_entries_seeded: entries_seeded,
            balance,
        })
    }

    fn post_journal_entry(&self, entry: NewJournalEntry) -> Result<JournalEntry, LedgerError> {
        let mut conn = self.conn.lock();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = post_journal_entry_tx(&tx, entry, now_epoch())?;
        tx.commit()?;
        Ok(result)
    }

    fn list_journal_entries(&self, limit: usize) -> Result<Vec<JournalEntry>, LedgerError> {
        let conn = self.conn.lock();
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut entry_stmt = conn.prepare(
            "SELECT id, entry_type, reference_id, description, created_at_epoch
             FROM journal_entries
             ORDER BY created_at_epoch DESC, rowid DESC
             LIMIT ?1",
        )?;
        let entries_raw = entry_stmt
            .query_map(params![limit_i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut line_stmt = conn.prepare(
            "SELECT id, entry_id, account, owner_id, direction, amount_minor, currency
             FROM journal_lines
             WHERE entry_id = ?1
             ORDER BY rowid ASC",
        )?;

        let mut result = Vec::with_capacity(entries_raw.len());
        for (id, entry_type, reference_id, description, created_at_epoch) in entries_raw {
            let line_rows = line_stmt
                .query_map(params![id], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, String>(6)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;

            let mut lines = Vec::with_capacity(line_rows.len());
            for (lid, eid, account, owner_id, dir_str, amount_minor, currency) in line_rows {
                lines.push(JournalLine {
                    id: lid,
                    entry_id: eid,
                    account,
                    owner_id,
                    direction: EntryDirection::parse(&dir_str)?,
                    amount_minor,
                    currency,
                });
            }

            result.push(JournalEntry {
                id,
                entry_type,
                reference_id,
                description,
                created_at_epoch,
                lines,
            });
        }

        Ok(result)
    }

    fn get_account_balance(
        &self,
        owner_id: &str,
        account: &str,
        currency: &str,
    ) -> Result<i64, LedgerError> {
        validate_currency(currency)?;
        let conn = self.conn.lock();
        account_balance_tx(&conn, owner_id, account, currency)
    }

    fn get_balance_snapshot(
        &self,
        user_id: &str,
        currency: &str,
    ) -> Result<VaultBalanceSnapshot, LedgerError> {
        validate_currency(currency)?;
        let conn = self.conn.lock();
        build_balance_snapshot(&conn, user_id, currency)
    }

    fn verify_global_trial_balance(&self) -> Result<TrialBalanceReport, LedgerError> {
        let conn = self.conn.lock();
        let total_entries: i64 =
            conn.query_row("SELECT COUNT(*) FROM journal_entries", [], |r| r.get(0))?;
        let total_lines: i64 =
            conn.query_row("SELECT COUNT(*) FROM journal_lines", [], |r| r.get(0))?;

        let mut stmt = conn.prepare(
            "SELECT owner_id, account, currency,
                    COALESCE(SUM(CASE WHEN direction = 'DEBIT' THEN amount_minor ELSE 0 END), 0) AS debits,
                    COALESCE(SUM(CASE WHEN direction = 'CREDIT' THEN amount_minor ELSE 0 END), 0) AS credits
             FROM journal_lines
             GROUP BY owner_id, account, currency
             ORDER BY currency ASC, owner_id ASC, account ASC",
        )?;

        let rows = stmt
            .query_map([], |row| {
                let debits: i64 = row.get(3)?;
                let credits: i64 = row.get(4)?;
                Ok(AccountBalanceRow {
                    owner_id: row.get(0)?,
                    account: row.get(1)?,
                    currency: row.get(2)?,
                    total_debits_minor: debits,
                    total_credits_minor: credits,
                    net_balance_minor: debits - credits,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut by_ccy_map: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        let mut global_debits: i64 = 0;
        let mut global_credits: i64 = 0;

        for row in &rows {
            global_debits = global_debits
                .checked_add(row.total_debits_minor)
                .ok_or(LedgerError::ArithmeticOverflow)?;
            global_credits = global_credits
                .checked_add(row.total_credits_minor)
                .ok_or(LedgerError::ArithmeticOverflow)?;

            let entry = by_ccy_map.entry(row.currency.clone()).or_insert((0, 0));
            entry.0 = entry
                .0
                .checked_add(row.total_debits_minor)
                .ok_or(LedgerError::ArithmeticOverflow)?;
            entry.1 = entry
                .1
                .checked_add(row.total_credits_minor)
                .ok_or(LedgerError::ArithmeticOverflow)?;
        }

        let mut by_currency = Vec::with_capacity(by_ccy_map.len());
        let mut all_currencies_balanced = true;
        for (currency, (debits, credits)) in by_ccy_map {
            let drift = debits - credits;
            let balanced = drift == 0;
            if !balanced {
                all_currencies_balanced = false;
            }
            by_currency.push(CurrencyTrialBalance {
                currency,
                total_debits_minor: debits,
                total_credits_minor: credits,
                drift_minor: drift,
                balanced,
            });
        }

        let global_drift = global_debits - global_credits;
        let is_balanced = global_drift == 0 && all_currencies_balanced;

        if !is_balanced {
            return Err(LedgerError::TrialBalanceDrift {
                total_debits_minor: global_debits,
                total_credits_minor: global_credits,
            });
        }

        Ok(TrialBalanceReport {
            total_entries: total_entries as usize,
            total_lines: total_lines as usize,
            global_debits_minor: global_debits,
            global_credits_minor: global_credits,
            global_drift_minor: global_drift,
            is_balanced,
            by_currency,
            accounts: rows,
        })
    }

    fn register_device_pubkey(
        &self,
        user_id: &str,
        key_id: &str,
        pubkey_hex: &str,
    ) -> Result<DeviceKeyRecord, LedgerError> {
        if user_id.trim().is_empty() || key_id.trim().is_empty() {
            return Err(LedgerError::InvalidInput(
                "user_id and key_id must be non-empty".to_string(),
            ));
        }
        validate_public_key_hex(pubkey_hex)?;

        let now = now_epoch();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO device_keys (user_id, key_id, pubkey_hex, registered_at_epoch, active)
             VALUES (?1, ?2, ?3, ?4, 1)
             ON CONFLICT(user_id, key_id) DO UPDATE SET
                 pubkey_hex = excluded.pubkey_hex,
                 registered_at_epoch = excluded.registered_at_epoch,
                 active = 1",
            params![user_id, key_id, pubkey_hex, now],
        )?;

        Ok(DeviceKeyRecord {
            user_id: user_id.to_string(),
            key_id: key_id.to_string(),
            pubkey_hex: pubkey_hex.to_string(),
            registered_at_epoch: now,
            active: true,
        })
    }

    fn list_device_pubkeys(&self, user_id: &str) -> Result<Vec<DeviceKeyRecord>, LedgerError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT user_id, key_id, pubkey_hex, registered_at_epoch, active
             FROM device_keys
             WHERE user_id = ?1 AND active = 1
             ORDER BY registered_at_epoch DESC",
        )?;
        let records = stmt
            .query_map(params![user_id], |row| {
                let active_int: i64 = row.get(4)?;
                Ok(DeviceKeyRecord {
                    user_id: row.get(0)?,
                    key_id: row.get(1)?,
                    pubkey_hex: row.get(2)?,
                    registered_at_epoch: row.get(3)?,
                    active: active_int != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(records)
    }

    fn issue_tx_challenge_with_ttl(
        &self,
        user_id: &str,
        merchant_id: &str,
        merchant_name: &str,
        amount_minor: i64,
        currency: &str,
        rail: PaymentRailKind,
        ttl_secs: i64,
    ) -> Result<IssuedTxChallenge, LedgerError> {
        if user_id.trim().is_empty()
            || merchant_id.trim().is_empty()
            || merchant_name.trim().is_empty()
        {
            return Err(LedgerError::InvalidInput(
                "user_id, merchant_id, and merchant_name must be non-empty".to_string(),
            ));
        }
        if amount_minor <= 0 {
            return Err(LedgerError::InvalidAmount(amount_minor));
        }
        validate_currency(currency)?;

        let issued_at_epoch = now_epoch();
        let expires_at_epoch = issued_at_epoch
            .checked_add(ttl_secs)
            .ok_or(LedgerError::ArithmeticOverflow)?;
        let challenge_id = format!("chg_{}", Uuid::new_v4().simple());
        let nonce_hex = generate_nonce_hex(16);

        let payload = PaymentChallengePayload {
            challenge_id: challenge_id.clone(),
            amount_minor,
            currency: currency.to_string(),
            merchant_id: merchant_id.to_string(),
            nonce_hex: nonce_hex.clone(),
            expires_at_epoch,
        };

        let server_attestation_hex = self.attestor.attest_challenge(&payload);
        let server_pubkey_hex = self.attestor.public_key_hex();

        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO tx_challenges (
                challenge_id, user_id, merchant_id, merchant_name,
                amount_minor, currency, nonce_hex, rail,
                issued_at_epoch, expires_at_epoch,
                server_attestation_hex, server_pubkey_hex, consumed_at_epoch
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, NULL)",
            params![
                challenge_id,
                user_id,
                merchant_id,
                merchant_name,
                amount_minor,
                currency,
                nonce_hex,
                rail.as_str(),
                issued_at_epoch,
                expires_at_epoch,
                server_attestation_hex,
                server_pubkey_hex,
            ],
        )?;

        Ok(IssuedTxChallenge {
            payload,
            user_id: user_id.to_string(),
            merchant_name: merchant_name.to_string(),
            rail,
            issued_at_epoch,
            server_attestation_hex,
            server_pubkey_hex,
        })
    }

    fn execute_signed_payment(
        &self,
        req: ExecutePaymentRequest,
    ) -> Result<SettlementReceipt, LedgerError> {
        if req.idempotency_key.trim().is_empty()
            || req.challenge_id.trim().is_empty()
            || req.user_id.trim().is_empty()
        {
            return Err(LedgerError::InvalidInput(
                "idempotency_key, challenge_id, and user_id must be non-empty".to_string(),
            ));
        }

        let mut conn = self.conn.lock();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

        // 1. Strict idempotency check FIRST (returns exact original receipt without double-debiting).
        let existing_idem: Option<(String, String, String)> = tx
            .query_row(
                "SELECT user_id, challenge_id, receipt_json
                 FROM idempotency_keys
                 WHERE idempotency_key = ?1",
                params![req.idempotency_key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        if let Some((stored_user_id, stored_challenge_id, receipt_json)) = existing_idem {
            if stored_user_id != req.user_id || stored_challenge_id != req.challenge_id {
                return Err(LedgerError::IdempotencyConflict {
                    idempotency_key: req.idempotency_key,
                });
            }
            let receipt: SettlementReceipt = serde_json::from_str(&receipt_json)?;
            tx.commit()?;
            return Ok(receipt);
        }

        // 2. Verify device public key is registered and active for this user.
        let key_registered: i64 = tx.query_row(
            "SELECT COUNT(*) FROM device_keys
             WHERE user_id = ?1 AND pubkey_hex = ?2 AND active = 1",
            params![req.user_id, req.device_pubkey_hex],
            |row| row.get(0),
        )?;
        if key_registered == 0 {
            return Err(LedgerError::UnregisteredDeviceKey {
                user_id: req.user_id,
            });
        }

        struct StoredChallengeRow {
            user_id: String,
            merchant_id: String,
            merchant_name: String,
            amount_minor: i64,
            currency: String,
            nonce_hex: String,
            rail_str: String,
            expires_at_epoch: i64,
            consumed_at_epoch: Option<i64>,
        }

        // 3. Load and validate TX_CHALLENGE (exists, belongs to user, unused, not expired).
        let challenge_row: Option<StoredChallengeRow> = tx
            .query_row(
                "SELECT user_id, merchant_id, merchant_name, amount_minor, currency,
                        nonce_hex, rail, expires_at_epoch, consumed_at_epoch
                 FROM tx_challenges
                 WHERE challenge_id = ?1",
                params![req.challenge_id],
                |row| {
                    Ok(StoredChallengeRow {
                        user_id: row.get(0)?,
                        merchant_id: row.get(1)?,
                        merchant_name: row.get(2)?,
                        amount_minor: row.get(3)?,
                        currency: row.get(4)?,
                        nonce_hex: row.get(5)?,
                        rail_str: row.get(6)?,
                        expires_at_epoch: row.get(7)?,
                        consumed_at_epoch: row.get(8)?,
                    })
                },
            )
            .optional()?;

        let stored = challenge_row
            .ok_or_else(|| LedgerError::ChallengeNotFound(req.challenge_id.clone()))?;

        if stored.user_id != req.user_id {
            return Err(LedgerError::ChallengeUserMismatch {
                challenge_id: req.challenge_id,
                user_id: req.user_id,
            });
        }
        if stored.consumed_at_epoch.is_some() {
            return Err(LedgerError::ChallengeAlreadyConsumed(req.challenge_id));
        }
        let now = now_epoch();
        if now > stored.expires_at_epoch {
            return Err(LedgerError::ChallengeExpired {
                challenge_id: req.challenge_id,
                expires_at_epoch: stored.expires_at_epoch,
                now_epoch: now,
            });
        }

        // 4. Verify Ed25519 signature over canonical challenge payload digest.
        let payload = PaymentChallengePayload {
            challenge_id: req.challenge_id.clone(),
            amount_minor: stored.amount_minor,
            currency: stored.currency.clone(),
            merchant_id: stored.merchant_id.clone(),
            nonce_hex: stored.nonce_hex,
            expires_at_epoch: stored.expires_at_epoch,
        };
        verify_payment_signature(&req.device_pubkey_hex, &payload, &req.signature_hex)?;

        // 5. Verify sufficient spendable user:checking balance.
        let available_minor =
            account_balance_tx(&tx, &req.user_id, accounts::USER_CHECKING, &stored.currency)?;
        if available_minor < stored.amount_minor {
            return Err(LedgerError::InsufficientFunds {
                available_minor,
                required_minor: stored.amount_minor,
            });
        }

        // 6. Atomically write balanced double-entry journal (with 0.8% merchant interchange).
        let (lines, interchange_fee_minor) = build_payment_lines(
            &req.user_id,
            &stored.merchant_id,
            stored.amount_minor,
            &stored.currency,
            None,
        );
        let rail = PaymentRailKind::parse(&stored.rail_str)?;
        let journal = post_journal_entry_tx(
            &tx,
            NewJournalEntry {
                entry_type: "PAYMENT_SETTLEMENT".to_string(),
                reference_id: Some(req.challenge_id.clone()),
                description: format!(
                    "Signed {} payment to {}",
                    rail.spec().display_name,
                    stored.merchant_name
                ),
                lines,
            },
            now,
        )?;

        let merchant_id = stored.merchant_id;
        let merchant_name = stored.merchant_name;
        let amount_minor = stored.amount_minor;
        let currency = stored.currency;

        // 7. Mark challenge consumed.
        let updated = tx.execute(
            "UPDATE tx_challenges
             SET consumed_at_epoch = ?1
             WHERE challenge_id = ?2 AND consumed_at_epoch IS NULL",
            params![now, req.challenge_id],
        )?;
        if updated != 1 {
            return Err(LedgerError::ChallengeAlreadyConsumed(req.challenge_id));
        }

        // 8. Record SettlementReceipt & idempotency key.
        let new_checking_balance_minor = available_minor - amount_minor;
        let receipt = SettlementReceipt {
            receipt_id: format!("rcpt_{}", Uuid::new_v4().simple()),
            journal_entry_id: journal.id.clone(),
            challenge_id: req.challenge_id.clone(),
            user_id: req.user_id.clone(),
            merchant_id,
            merchant_name,
            amount_minor,
            interchange_fee_minor,
            merchant_net_minor: amount_minor - interchange_fee_minor,
            currency,
            rail,
            device_pubkey_hex: req.device_pubkey_hex,
            signature_hex: req.signature_hex,
            idempotency_key: req.idempotency_key.clone(),
            settled_at_epoch: now,
            new_checking_balance_minor,
        };
        let receipt_json = serde_json::to_string(&receipt)?;

        tx.execute(
            "INSERT INTO settlement_receipts (
                receipt_id, journal_entry_id, challenge_id, user_id,
                idempotency_key, receipt_json, settled_at_epoch
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                receipt.receipt_id,
                receipt.journal_entry_id,
                receipt.challenge_id,
                receipt.user_id,
                receipt.idempotency_key,
                receipt_json,
                now
            ],
        )?;

        tx.execute(
            "INSERT INTO idempotency_keys (
                idempotency_key, user_id, challenge_id, receipt_json, created_at_epoch
             ) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                req.idempotency_key,
                req.user_id,
                req.challenge_id,
                receipt_json,
                now
            ],
        )?;

        tx.commit()?;
        Ok(receipt)
    }

    fn list_subscriptions(&self, user_id: &str) -> Result<Vec<SubscriptionRecord>, LedgerError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, user_id, merchant_id, merchant_name, category,
                    amount_minor, currency, renewal_date,
                    virtual_card_id, virtual_card_last4, status_json
             FROM subscriptions
             WHERE user_id = ?1
             ORDER BY renewal_date ASC, merchant_name ASC",
        )?;
        let mut rows = stmt.query(params![user_id])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(row_to_subscription(row)?);
        }
        Ok(out)
    }

    fn get_subscription(&self, sub_id: &str) -> Result<SubscriptionRecord, LedgerError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, user_id, merchant_id, merchant_name, category,
                    amount_minor, currency, renewal_date,
                    virtual_card_id, virtual_card_last4, status_json
             FROM subscriptions
             WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![sub_id])?;
        if let Some(row) = rows.next()? {
            row_to_subscription(row)
        } else {
            Err(LedgerError::SubscriptionNotFound(sub_id.to_string()))
        }
    }

    fn update_subscription_control(
        &self,
        sub_id: &str,
        status: VirtualCardStatus,
    ) -> Result<SubscriptionRecord, LedgerError> {
        if let VirtualCardStatus::Capped { limit_minor } = status {
            if limit_minor <= 0 {
                return Err(LedgerError::InvalidAmount(limit_minor));
            }
        }
        let status_json = serde_json::to_string(&status)?;
        let now = now_epoch();

        let conn = self.conn.lock();
        let updated = conn.execute(
            "UPDATE subscriptions
             SET status_json = ?1, updated_at_epoch = ?2
             WHERE id = ?3",
            params![status_json, now, sub_id],
        )?;
        if updated == 0 {
            return Err(LedgerError::SubscriptionNotFound(sub_id.to_string()));
        }

        let mut stmt = conn.prepare(
            "SELECT id, user_id, merchant_id, merchant_name, category,
                    amount_minor, currency, renewal_date,
                    virtual_card_id, virtual_card_last4, status_json
             FROM subscriptions
             WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![sub_id])?;
        let row = rows
            .next()?
            .ok_or_else(|| LedgerError::SubscriptionNotFound(sub_id.to_string()))?;
        row_to_subscription(row)
    }

    fn authorize_subscription_charge(
        &self,
        sub_id: &str,
        amount_minor: i64,
    ) -> Result<AuthorizationDecision, LedgerError> {
        if amount_minor <= 0 {
            return Err(LedgerError::InvalidAmount(amount_minor));
        }

        let mut conn = self.conn.lock();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

        let sub = {
            let mut stmt = tx.prepare(
                "SELECT id, user_id, merchant_id, merchant_name, category,
                        amount_minor, currency, renewal_date,
                        virtual_card_id, virtual_card_last4, status_json
                 FROM subscriptions
                 WHERE id = ?1",
            )?;
            let mut rows = stmt.query(params![sub_id])?;
            match rows.next()? {
                Some(row) => row_to_subscription(row)?,
                None => return Err(LedgerError::SubscriptionNotFound(sub_id.to_string())),
            }
        };

        // Enforce kill-switch controls before touching any balance.
        match sub.status {
            VirtualCardStatus::Frozen => {
                tx.commit()?;
                return Ok(AuthorizationDecision::Denied {
                    reason: DenialReason::CardFrozen,
                    message: format!(
                        "Subscription virtual card •••• {} ({}) is frozen",
                        sub.virtual_card_last4, sub.merchant_name
                    ),
                });
            }
            VirtualCardStatus::Capped { limit_minor } if amount_minor > limit_minor => {
                tx.commit()?;
                return Ok(AuthorizationDecision::Denied {
                    reason: DenialReason::ExceedsCap {
                        limit_minor,
                        attempted_minor: amount_minor,
                    },
                    message: format!(
                        "Charge of {amount_minor} exceeds cap of {limit_minor} on {} (•••• {})",
                        sub.merchant_name, sub.virtual_card_last4
                    ),
                });
            }
            VirtualCardStatus::Active | VirtualCardStatus::Capped { .. } => {}
        }

        let available_minor =
            account_balance_tx(&tx, &sub.user_id, accounts::USER_CHECKING, &sub.currency)?;
        if available_minor < amount_minor {
            tx.commit()?;
            return Ok(AuthorizationDecision::Denied {
                reason: DenialReason::InsufficientFunds {
                    available_minor,
                    required_minor: amount_minor,
                },
                message: format!(
                    "Insufficient checking balance ({available_minor}) for {} charge ({amount_minor})",
                    sub.merchant_name
                ),
            });
        }

        let now = now_epoch();
        let (lines, interchange_fee_minor) = build_payment_lines(
            &sub.user_id,
            &sub.merchant_id,
            amount_minor,
            &sub.currency,
            Some(&sub.virtual_card_id),
        );
        let journal = post_journal_entry_tx(
            &tx,
            NewJournalEntry {
                entry_type: "SUBSCRIPTION_CHARGE".to_string(),
                reference_id: Some(sub.id.clone()),
                description: format!(
                    "Recurring charge: {} (virtual card •••• {})",
                    sub.merchant_name, sub.virtual_card_last4
                ),
                lines,
            },
            now,
        )?;
        tx.commit()?;

        Ok(AuthorizationDecision::Approved {
            authorization_id: format!("auth_{}", Uuid::new_v4().simple()),
            journal_entry_id: journal.id,
            amount_minor,
            interchange_fee_minor,
            currency: sub.currency,
            remaining_checking_minor: available_minor - amount_minor,
        })
    }

    fn issue_single_use_virtual_card(
        &self,
        user_id: &str,
        merchant_name: &str,
        exact_amount_minor: i64,
        currency: &str,
    ) -> Result<SingleUseVirtualCard, LedgerError> {
        if user_id.trim().is_empty() || merchant_name.trim().is_empty() {
            return Err(LedgerError::InvalidInput(
                "user_id and merchant_name must be non-empty".to_string(),
            ));
        }
        if exact_amount_minor <= 0 {
            return Err(LedgerError::InvalidAmount(exact_amount_minor));
        }
        validate_currency(currency)?;

        let mut rng = rand::thread_rng();
        let last4_num: u16 = rng.gen_range(1000..=9999);
        let cvv_num: u16 = rng.gen_range(100..=999);
        let last4 = format!("{last4_num:04}");
        let masked_number = format!("4532 •••• •••• {last4}");
        let cvv = format!("{cvv_num:03}");

        let exp_dt = Utc::now() + Duration::days(365);
        let expiry = format!("{:02}/{:02}", exp_dt.month(), exp_dt.year() % 100);
        let card_id = format!("vc1_{}", Uuid::new_v4().simple());
        let created_at_epoch = now_epoch();

        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO single_use_virtual_cards (
                card_id, user_id, merchant_name, exact_amount_minor, currency,
                masked_number, last4, cvv, expiry, status, used, created_at_epoch, used_at_epoch
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'ACTIVE', 0, ?10, NULL)",
            params![
                card_id,
                user_id,
                merchant_name,
                exact_amount_minor,
                currency,
                masked_number,
                last4,
                cvv,
                expiry,
                created_at_epoch
            ],
        )?;

        Ok(SingleUseVirtualCard {
            card_id,
            user_id: user_id.to_string(),
            merchant_name: merchant_name.to_string(),
            exact_amount_minor,
            currency: currency.to_string(),
            masked_number,
            last4,
            cvv,
            expiry,
            status: VirtualCardStatus::Active,
            used: false,
            created_at_epoch,
            used_at_epoch: None,
        })
    }

    fn get_single_use_virtual_card(&self, card_id: &str) -> Result<SingleUseVirtualCard, LedgerError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT card_id, user_id, merchant_name, exact_amount_minor, currency,
                    masked_number, last4, cvv, expiry, status, used, created_at_epoch, used_at_epoch
             FROM single_use_virtual_cards
             WHERE card_id = ?1",
        )?;
        let mut rows = stmt.query(params![card_id])?;
        if let Some(row) = rows.next()? {
            row_to_single_use_card(row)
        } else {
            Err(LedgerError::VirtualCardNotFound(card_id.to_string()))
        }
    }

    fn list_single_use_virtual_cards(
        &self,
        user_id: &str,
    ) -> Result<Vec<SingleUseVirtualCard>, LedgerError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT card_id, user_id, merchant_name, exact_amount_minor, currency,
                    masked_number, last4, cvv, expiry, status, used, created_at_epoch, used_at_epoch
             FROM single_use_virtual_cards
             WHERE user_id = ?1
             ORDER BY created_at_epoch DESC",
        )?;
        let mut rows = stmt.query(params![user_id])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            out.push(row_to_single_use_card(row)?);
        }
        Ok(out)
    }

    fn authorize_single_use_card_charge(
        &self,
        card_id: &str,
        merchant_name: &str,
        amount_minor: i64,
    ) -> Result<AuthorizationDecision, LedgerError> {
        if amount_minor <= 0 {
            return Err(LedgerError::InvalidAmount(amount_minor));
        }

        let mut conn = self.conn.lock();
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;

        let card = {
            let mut stmt = tx.prepare(
                "SELECT card_id, user_id, merchant_name, exact_amount_minor, currency,
                        masked_number, last4, cvv, expiry, status, used, created_at_epoch, used_at_epoch
                 FROM single_use_virtual_cards
                 WHERE card_id = ?1",
            )?;
            let mut rows = stmt.query(params![card_id])?;
            match rows.next()? {
                Some(row) => row_to_single_use_card(row)?,
                None => return Err(LedgerError::VirtualCardNotFound(card_id.to_string())),
            }
        };

        if card.used {
            tx.commit()?;
            return Ok(AuthorizationDecision::Denied {
                reason: DenialReason::SingleUseAlreadyUsed,
                message: format!(
                    "Single-use card {} was already consumed and auto-frozen",
                    card.masked_number
                ),
            });
        }
        if matches!(card.status, VirtualCardStatus::Frozen) {
            tx.commit()?;
            return Ok(AuthorizationDecision::Denied {
                reason: DenialReason::CardFrozen,
                message: format!("Single-use card {} is frozen", card.masked_number),
            });
        }
        if amount_minor != card.exact_amount_minor {
            tx.commit()?;
            return Ok(AuthorizationDecision::Denied {
                reason: DenialReason::ExactAmountMismatch {
                    expected_minor: card.exact_amount_minor,
                    attempted_minor: amount_minor,
                },
                message: format!(
                    "Single-use card {} is locked to exact amount {} (attempted {})",
                    card.masked_number, card.exact_amount_minor, amount_minor
                ),
            });
        }

        let available_minor =
            account_balance_tx(&tx, &card.user_id, accounts::USER_CHECKING, &card.currency)?;
        if available_minor < amount_minor {
            tx.commit()?;
            return Ok(AuthorizationDecision::Denied {
                reason: DenialReason::InsufficientFunds {
                    available_minor,
                    required_minor: amount_minor,
                },
                message: format!(
                    "Insufficient checking balance ({available_minor}) for single-use card charge ({amount_minor})"
                ),
            });
        }

        let now = now_epoch();
        let merchant_id = format!("mrc_{}", slugify_merchant(merchant_name));
        let (lines, interchange_fee_minor) = build_payment_lines(
            &card.user_id,
            &merchant_id,
            amount_minor,
            &card.currency,
            Some(&card.card_id),
        );
        let journal = post_journal_entry_tx(
            &tx,
            NewJournalEntry {
                entry_type: "VIRTUAL_CARD_CHARGE".to_string(),
                reference_id: Some(card.card_id.clone()),
                description: format!(
                    "Single-use virtual card {} payment to {merchant_name}",
                    card.masked_number
                ),
                lines,
            },
            now,
        )?;

        // Auto-freeze immediately after 1 authorization.
        tx.execute(
            "UPDATE single_use_virtual_cards
             SET status = 'FROZEN', used = 1, used_at_epoch = ?1
             WHERE card_id = ?2",
            params![now, card.card_id],
        )?;
        tx.commit()?;

        Ok(AuthorizationDecision::Approved {
            authorization_id: format!("auth_{}", Uuid::new_v4().simple()),
            journal_entry_id: journal.id,
            amount_minor,
            interchange_fee_minor,
            currency: card.currency,
            remaining_checking_minor: available_minor - amount_minor,
        })
    }
}
