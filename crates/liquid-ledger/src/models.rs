use std::collections::BTreeMap;

use liquid_crypto::PaymentChallengePayload;
use serde::{Deserialize, Serialize};

use crate::error::LedgerError;

/// Canonical account codes used in double-entry bookkeeping.
pub mod accounts {
    pub const USER_CHECKING: &str = "user:checking";
    pub const USER_VAULT_RESERVED: &str = "user:vault_reserved";
    pub const FEES_INTERCHANGE: &str = "fees:interchange";
    pub const SYSTEM_FUNDING: &str = "system:funding";

    pub fn merchant(merchant_id: &str) -> String {
        format!("merchant:{merchant_id}")
    }

    pub fn virtual_card(card_id: &str) -> String {
        format!("virtual_card:{card_id}")
    }
}

/// Default merchant interchange rate: 0.8% (80 basis points).
pub const INTERCHANGE_BPS: i64 = 80;

/// Computes the transparent 0.8% merchant interchange fee in minor units, rounded half-up.
pub fn calculate_interchange_minor(amount_minor: i64) -> i64 {
    if amount_minor <= 0 {
        return 0;
    }
    let fee = ((amount_minor as i128 * INTERCHANGE_BPS as i128 + 5_000) / 10_000) as i64;
    fee.min(amount_minor.saturating_sub(1))
}

/// Direction of a single double-entry journal line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum EntryDirection {
    Debit,
    Credit,
}

impl EntryDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Debit => "DEBIT",
            Self::Credit => "CREDIT",
        }
    }

    pub fn parse(s: &str) -> Result<Self, LedgerError> {
        match s {
            "DEBIT" => Ok(Self::Debit),
            "CREDIT" => Ok(Self::Credit),
            other => Err(LedgerError::InvalidInput(format!(
                "invalid entry direction: {other}"
            ))),
        }
    }
}

/// Input line used when posting a new balanced journal entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewJournalLine {
    pub account: String,
    pub owner_id: String,
    pub direction: EntryDirection,
    pub amount_minor: i64,
    pub currency: String,
}

/// Input payload for posting a balanced double-entry journal transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewJournalEntry {
    pub entry_type: String,
    pub reference_id: Option<String>,
    pub description: String,
    pub lines: Vec<NewJournalLine>,
}

/// Persisted double-entry journal line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLine {
    pub id: String,
    pub entry_id: String,
    pub account: String,
    pub owner_id: String,
    pub direction: EntryDirection,
    pub amount_minor: i64,
    pub currency: String,
}

/// Persisted double-entry journal entry with all its balanced lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: String,
    pub entry_type: String,
    pub reference_id: Option<String>,
    pub description: String,
    pub created_at_epoch: i64,
    pub lines: Vec<JournalLine>,
}

/// Per-account aggregate balance row inside a [`TrialBalanceReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountBalanceRow {
    pub owner_id: String,
    pub account: String,
    pub currency: String,
    pub total_debits_minor: i64,
    pub total_credits_minor: i64,
    /// `total_debits_minor - total_credits_minor` (positive for debit-normal assets like `user:checking`).
    pub net_balance_minor: i64,
}

/// Per-currency debit/credit conservation summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CurrencyTrialBalance {
    pub currency: String,
    pub total_debits_minor: i64,
    pub total_credits_minor: i64,
    pub drift_minor: i64,
    pub balanced: bool,
}

/// Global trial balance verification report proving zero accounting drift across all entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialBalanceReport {
    pub total_entries: usize,
    pub total_lines: usize,
    pub global_debits_minor: i64,
    pub global_credits_minor: i64,
    pub global_drift_minor: i64,
    pub is_balanced: bool,
    pub by_currency: Vec<CurrencyTrialBalance>,
    pub accounts: Vec<AccountBalanceRow>,
}

/// Real-time liquidity breakdown for a user's Vault & Pay view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultBalanceSnapshot {
    pub user_id: String,
    pub currency: String,
    /// Total checking funds (`spendable_checking_minor + vault_reserved_minor`), e.g. `1842_50` (€1,842.50).
    pub total_checking_minor: i64,
    /// Directly spendable balance on `user:checking`, e.g. `1284_40` (€1,284.40).
    pub spendable_checking_minor: i64,
    /// Earmarked monthly budget on `user:vault_reserved`, e.g. `558_10` (€558.10).
    pub vault_reserved_minor: i64,
    /// Real remaining-to-live (`total_checking_minor - vault_reserved_minor`), equal to `spendable_checking_minor`.
    pub remaining_to_live_minor: i64,
}

/// Modular payment rails supported by Liquid Cards OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentRailKind {
    ApplePay,
    GooglePay,
    SepaInstant,
    MobileMoneyQr,
    VirtualCardBaaS,
}

impl PaymentRailKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::ApplePay => "apple_pay",
            Self::GooglePay => "google_pay",
            Self::SepaInstant => "sepa_instant",
            Self::MobileMoneyQr => "mobile_money_qr",
            Self::VirtualCardBaaS => "virtual_card_baas",
        }
    }

    pub fn parse(s: &str) -> Result<Self, LedgerError> {
        match s {
            "apple_pay" => Ok(Self::ApplePay),
            "google_pay" => Ok(Self::GooglePay),
            "sepa_instant" => Ok(Self::SepaInstant),
            "mobile_money_qr" => Ok(Self::MobileMoneyQr),
            "virtual_card_baas" => Ok(Self::VirtualCardBaaS),
            other => Err(LedgerError::InvalidInput(format!(
                "unknown payment rail: {other}"
            ))),
        }
    }

    /// Returns metadata describing this payment rail's operational characteristics.
    pub fn spec(&self) -> PaymentRailSpec {
        match self {
            Self::ApplePay => PaymentRailSpec {
                kind: *self,
                display_name: "Apple Pay",
                instant_finality: true,
                interchange_bps: INTERCHANGE_BPS,
                supports_biometric_enclave: true,
            },
            Self::GooglePay => PaymentRailSpec {
                kind: *self,
                display_name: "Google Pay",
                instant_finality: true,
                interchange_bps: INTERCHANGE_BPS,
                supports_biometric_enclave: true,
            },
            Self::SepaInstant => PaymentRailSpec {
                kind: *self,
                display_name: "SEPA Instant",
                instant_finality: true,
                interchange_bps: INTERCHANGE_BPS,
                supports_biometric_enclave: true,
            },
            Self::MobileMoneyQr => PaymentRailSpec {
                kind: *self,
                display_name: "Mobile Money QR",
                instant_finality: true,
                interchange_bps: INTERCHANGE_BPS,
                supports_biometric_enclave: true,
            },
            Self::VirtualCardBaaS => PaymentRailSpec {
                kind: *self,
                display_name: "Virtual Card BaaS",
                instant_finality: false,
                interchange_bps: INTERCHANGE_BPS,
                supports_biometric_enclave: true,
            },
        }
    }
}

/// Descriptive capabilities of a payment rail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaymentRailSpec {
    pub kind: PaymentRailKind,
    pub display_name: &'static str,
    pub instant_finality: bool,
    pub interchange_bps: i64,
    pub supports_biometric_enclave: bool,
}

/// Extension trait for pluggable external payment rail settlement adapters.
pub trait PaymentRailAdapter: Send + Sync {
    fn rail_kind(&self) -> PaymentRailKind;
    fn spec(&self) -> PaymentRailSpec {
        self.rail_kind().spec()
    }
    fn validate_rail_request(&self, amount_minor: i64, currency: &str) -> Result<(), LedgerError> {
        if amount_minor <= 0 {
            return Err(LedgerError::InvalidAmount(amount_minor));
        }
        validate_currency(currency)
    }
}

/// Registered hardware/enclave device public key for a user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceKeyRecord {
    pub user_id: String,
    pub key_id: String,
    pub pubkey_hex: String,
    pub registered_at_epoch: i64,
    pub active: bool,
}

/// Server-issued `TX_CHALLENGE` containing the canonical [`PaymentChallengePayload`]
/// and the server's Ed25519 attestation proving it came from the transactional ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssuedTxChallenge {
    pub payload: PaymentChallengePayload,
    pub user_id: String,
    pub merchant_name: String,
    pub rail: PaymentRailKind,
    pub issued_at_epoch: i64,
    pub server_attestation_hex: String,
    pub server_pubkey_hex: String,
}

/// Client request executing a hardware-signed payment challenge with strict idempotency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutePaymentRequest {
    pub challenge_id: String,
    pub user_id: String,
    pub device_pubkey_hex: String,
    pub signature_hex: String,
    pub idempotency_key: String,
}

/// Immutable settlement receipt returned after atomic double-entry execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettlementReceipt {
    pub receipt_id: String,
    pub journal_entry_id: String,
    pub challenge_id: String,
    pub user_id: String,
    pub merchant_id: String,
    pub merchant_name: String,
    pub amount_minor: i64,
    pub interchange_fee_minor: i64,
    pub merchant_net_minor: i64,
    pub currency: String,
    pub rail: PaymentRailKind,
    pub device_pubkey_hex: String,
    pub signature_hex: String,
    pub idempotency_key: String,
    pub settled_at_epoch: i64,
    pub new_checking_balance_minor: i64,
}

/// Spend control state of a virtual card or subscription kill-switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum VirtualCardStatus {
    Active,
    Capped { limit_minor: i64 },
    Frozen,
}

/// Recurring merchant subscription backed by an isolated virtual card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionRecord {
    pub id: String,
    pub user_id: String,
    pub merchant_id: String,
    pub merchant_name: String,
    pub category: String,
    pub amount_minor: i64,
    pub currency: String,
    pub renewal_date: String,
    pub virtual_card_id: String,
    pub virtual_card_last4: String,
    pub status: VirtualCardStatus,
}

/// Structured reason when a subscription or virtual card charge is denied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum DenialReason {
    CardFrozen,
    ExceedsCap {
        limit_minor: i64,
        attempted_minor: i64,
    },
    ExactAmountMismatch {
        expected_minor: i64,
        attempted_minor: i64,
    },
    SingleUseAlreadyUsed,
    InsufficientFunds {
        available_minor: i64,
        required_minor: i64,
    },
}

/// Result of attempting to authorize a recurring subscription or virtual card charge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum AuthorizationDecision {
    Approved {
        authorization_id: String,
        journal_entry_id: String,
        amount_minor: i64,
        interchange_fee_minor: i64,
        currency: String,
        remaining_checking_minor: i64,
    },
    Denied {
        reason: DenialReason,
        message: String,
    },
}

/// Single-use virtual card locked to an exact amount that auto-freezes after 1 authorization.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SingleUseVirtualCard {
    pub card_id: String,
    pub user_id: String,
    pub merchant_name: String,
    pub exact_amount_minor: i64,
    pub currency: String,
    pub masked_number: String,
    pub last4: String,
    pub cvv: String,
    pub expiry: String,
    pub status: VirtualCardStatus,
    pub used: bool,
    pub created_at_epoch: i64,
    pub used_at_epoch: Option<i64>,
}

/// Summary returned by [`crate::LedgerStore::seed_demo_data`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeedReport {
    pub user_id: String,
    pub already_seeded: bool,
    pub subscriptions_seeded: usize,
    pub initial_entries_seeded: usize,
    pub balance: VaultBalanceSnapshot,
}

/// Validates an ISO-4217 3-letter uppercase currency code.
pub fn validate_currency(currency: &str) -> Result<(), LedgerError> {
    if currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase()) {
        Ok(())
    } else {
        Err(LedgerError::InvalidCurrency(currency.to_string()))
    }
}

/// Runtime double-entry invariant checker:
/// - Must contain at least two lines
/// - Every line must have `amount_minor > 0`
/// - Every line must have a valid 3-char uppercase currency
/// - `sum(debits) == sum(credits)` per currency using overflow-checked arithmetic
pub fn validate_balanced_lines(lines: &[NewJournalLine]) -> Result<(), LedgerError> {
    if lines.len() < 2 {
        return Err(LedgerError::EmptyJournalEntry);
    }
    let mut totals_by_currency: BTreeMap<&str, (i64, i64)> = BTreeMap::new();
    for line in lines {
        if line.amount_minor <= 0 {
            return Err(LedgerError::InvalidAmount(line.amount_minor));
        }
        validate_currency(&line.currency)?;
        if line.account.trim().is_empty() || line.owner_id.trim().is_empty() {
            return Err(LedgerError::InvalidAccount(
                "account and owner_id must be non-empty".to_string(),
            ));
        }
        let totals = totals_by_currency
            .entry(line.currency.as_str())
            .or_insert((0, 0));
        match line.direction {
            EntryDirection::Debit => {
                totals.0 = totals
                    .0
                    .checked_add(line.amount_minor)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
            }
            EntryDirection::Credit => {
                totals.1 = totals
                    .1
                    .checked_add(line.amount_minor)
                    .ok_or(LedgerError::ArithmeticOverflow)?;
            }
        }
    }

    for (currency, (debits, credits)) in totals_by_currency {
        if debits != credits {
            return Err(LedgerError::UnbalancedJournalEntry {
                currency: currency.to_string(),
                total_debits_minor: debits,
                total_credits_minor: credits,
            });
        }
    }
    Ok(())
}
