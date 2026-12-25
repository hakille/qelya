use crate::error::LedgerError;
use crate::models::{
    AuthorizationDecision, DeviceKeyRecord, ExecutePaymentRequest, IssuedTxChallenge, JournalEntry,
    NewJournalEntry, PaymentRailKind, SeedReport, SettlementReceipt, SingleUseVirtualCard,
    SubscriptionRecord, TrialBalanceReport, VaultBalanceSnapshot, VirtualCardStatus,
};

/// Storage abstraction for the Liquid Cards OS financial ledger.
///
/// Designed for clean drop-in replacement with PostgreSQL or TigerBeetle
/// while providing a production-grade embedded [`crate::SqliteLedgerStore`] today.
pub trait LedgerStore: Send + Sync {
    /// Returns the hex-encoded Ed25519 public key of the ledger's server attestor.
    fn server_pubkey_hex(&self) -> String;

    /// Seeds realistic demo data for `"usr_demo"` idempotently.
    fn seed_demo_data(&self) -> Result<SeedReport, LedgerError>;

    /// Atomically posts a balanced double-entry journal transaction.
    fn post_journal_entry(&self, entry: NewJournalEntry) -> Result<JournalEntry, LedgerError>;

    /// Lists the most recent journal entries (newest first), up to `limit`.
    fn list_journal_entries(&self, limit: usize) -> Result<Vec<JournalEntry>, LedgerError>;

    /// Returns the debit-normal net balance (`sum(debits) - sum(credits)`) for `(owner_id, account, currency)`.
    fn get_account_balance(
        &self,
        owner_id: &str,
        account: &str,
        currency: &str,
    ) -> Result<i64, LedgerError>;

    /// Returns the user's real-time checking, vault-reserved, and remaining-to-live snapshot.
    fn get_balance_snapshot(
        &self,
        user_id: &str,
        currency: &str,
    ) -> Result<VaultBalanceSnapshot, LedgerError>;

    /// Verifies global double-entry conservation (`sum(debits) == sum(credits)`) across the entire ledger.
    fn verify_global_trial_balance(&self) -> Result<TrialBalanceReport, LedgerError>;

    /// Registers a hardware/enclave Ed25519 public key for `user_id`.
    fn register_device_pubkey(
        &self,
        user_id: &str,
        key_id: &str,
        pubkey_hex: &str,
    ) -> Result<DeviceKeyRecord, LedgerError>;

    /// Lists all active registered device public keys for `user_id`.
    fn list_device_pubkeys(&self, user_id: &str) -> Result<Vec<DeviceKeyRecord>, LedgerError>;

    /// Issues a server-attested `TX_CHALLENGE` with a 16-byte random hex nonce and 120-second TTL.
    fn issue_tx_challenge(
        &self,
        user_id: &str,
        merchant_id: &str,
        merchant_name: &str,
        amount_minor: i64,
        currency: &str,
        rail: PaymentRailKind,
    ) -> Result<IssuedTxChallenge, LedgerError> {
        self.issue_tx_challenge_with_ttl(
            user_id,
            merchant_id,
            merchant_name,
            amount_minor,
            currency,
            rail,
            120,
        )
    }

    /// Issues a server-attested `TX_CHALLENGE` with an explicit TTL in seconds.
    #[allow(clippy::too_many_arguments)]
    fn issue_tx_challenge_with_ttl(
        &self,
        user_id: &str,
        merchant_id: &str,
        merchant_name: &str,
        amount_minor: i64,
        currency: &str,
        rail: PaymentRailKind,
        ttl_secs: i64,
    ) -> Result<IssuedTxChallenge, LedgerError>;

    /// Verifies idempotency, challenge validity, Ed25519 device signature, and balance,
    /// then atomically executes double-entry settlement with 0.8% merchant interchange.
    fn execute_signed_payment(
        &self,
        req: ExecutePaymentRequest,
    ) -> Result<SettlementReceipt, LedgerError>;

    /// Lists all recurring subscriptions for `user_id`.
    fn list_subscriptions(&self, user_id: &str) -> Result<Vec<SubscriptionRecord>, LedgerError>;

    /// Fetches a single subscription record by ID.
    fn get_subscription(&self, sub_id: &str) -> Result<SubscriptionRecord, LedgerError>;

    /// Updates a subscription's virtual card kill-switch (`Active`, `Capped`, or `Frozen`).
    fn update_subscription_control(
        &self,
        sub_id: &str,
        status: VirtualCardStatus,
    ) -> Result<SubscriptionRecord, LedgerError>;

    /// Authorizes or denies a merchant charge against a subscription's isolated virtual card.
    fn authorize_subscription_charge(
        &self,
        sub_id: &str,
        amount_minor: i64,
    ) -> Result<AuthorizationDecision, LedgerError>;

    /// Issues a single-use virtual card locked to an exact amount that auto-freezes after 1 use.
    fn issue_single_use_virtual_card(
        &self,
        user_id: &str,
        merchant_name: &str,
        exact_amount_minor: i64,
        currency: &str,
    ) -> Result<SingleUseVirtualCard, LedgerError>;

    /// Fetches a single-use virtual card by `card_id`.
    fn get_single_use_virtual_card(&self, card_id: &str) -> Result<SingleUseVirtualCard, LedgerError>;

    /// Lists all single-use virtual cards for `user_id`.
    fn list_single_use_virtual_cards(
        &self,
        user_id: &str,
    ) -> Result<Vec<SingleUseVirtualCard>, LedgerError>;

    /// Authorizes a single-use virtual card charge: enforces exact amount and auto-freezes after 1 use.
    fn authorize_single_use_card_charge(
        &self,
        card_id: &str,
        merchant_name: &str,
        amount_minor: i64,
    ) -> Result<AuthorizationDecision, LedgerError>;
}
