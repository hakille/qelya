use liquid_crypto::CryptoError;
use thiserror::Error;

/// Errors returned by [`crate::LedgerStore`] operations.
#[derive(Debug, Error)]
pub enum LedgerError {
    #[error("cryptographic error: {0}")]
    Crypto(#[from] CryptoError),

    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("invalid amount: {0} minor units (must be > 0)")]
    InvalidAmount(i64),

    #[error("invalid currency code: {0} (must be 3 uppercase ASCII letters)")]
    InvalidCurrency(String),

    #[error("invalid account specification: {0}")]
    InvalidAccount(String),

    #[error("invalid input: {0}")]
    InvalidInput(String),

    #[error("journal entry must contain at least two lines")]
    EmptyJournalEntry,

    #[error("unbalanced journal entry for {currency}: debits={total_debits_minor}, credits={total_credits_minor}")]
    UnbalancedJournalEntry {
        currency: String,
        total_debits_minor: i64,
        total_credits_minor: i64,
    },

    #[error("trial balance drift detected: debits={total_debits_minor}, credits={total_credits_minor}")]
    TrialBalanceDrift {
        total_debits_minor: i64,
        total_credits_minor: i64,
    },

    #[error("arithmetic overflow while computing ledger balances")]
    ArithmeticOverflow,

    #[error("device public key is not registered for user {user_id}")]
    UnregisteredDeviceKey { user_id: String },

    #[error("challenge not found: {0}")]
    ChallengeNotFound(String),

    #[error("challenge {challenge_id} does not belong to user {user_id}")]
    ChallengeUserMismatch {
        challenge_id: String,
        user_id: String,
    },

    #[error("challenge {0} has already been consumed")]
    ChallengeAlreadyConsumed(String),

    #[error("challenge {challenge_id} expired at epoch {expires_at_epoch} (now={now_epoch})")]
    ChallengeExpired {
        challenge_id: String,
        expires_at_epoch: i64,
        now_epoch: i64,
    },

    #[error("idempotency key {idempotency_key} was already used for a different challenge or user")]
    IdempotencyConflict { idempotency_key: String },

    #[error("insufficient checking balance: available={available_minor}, required={required_minor}")]
    InsufficientFunds {
        available_minor: i64,
        required_minor: i64,
    },

    #[error("subscription not found: {0}")]
    SubscriptionNotFound(String),

    #[error("virtual card not found: {0}")]
    VirtualCardNotFound(String),
}
