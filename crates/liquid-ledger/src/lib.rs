//! Production-grade double-entry financial ledger, zero-trust `TX_CHALLENGE` coordinator,
//! strict idempotency engine, and virtual card / subscription kill-switch for Liquid Cards OS.

pub mod error;
pub mod models;
pub mod sqlite;
pub mod store;

pub use error::LedgerError;
pub use models::{
    accounts, calculate_interchange_minor, validate_balanced_lines, validate_currency,
    AccountBalanceRow, AuthorizationDecision, CurrencyTrialBalance, DenialReason, DeviceKeyRecord,
    EntryDirection, ExecutePaymentRequest, IssuedTxChallenge, JournalEntry, JournalLine,
    NewJournalEntry, NewJournalLine, PaymentRailAdapter, PaymentRailKind, PaymentRailSpec,
    SeedReport, SettlementReceipt, SingleUseVirtualCard, SubscriptionRecord, TrialBalanceReport,
    VaultBalanceSnapshot, VirtualCardStatus, INTERCHANGE_BPS,
};
pub use sqlite::SqliteLedgerStore;
pub use store::LedgerStore;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};
    use std::thread;

    use liquid_crypto::{
        verify_server_attestation, Ed25519SoftwareEnclave, HardwareSigner, ServerAttestor,
    };

    use super::*;

    fn setup_seeded_store() -> (SqliteLedgerStore, Ed25519SoftwareEnclave) {
        let attestor = ServerAttestor::from_seed("srv-test-key", [0x11; 32]);
        let store = SqliteLedgerStore::in_memory_with_attestor(attestor).unwrap();
        store.seed_demo_data().unwrap();
        let enclave = Ed25519SoftwareEnclave::from_seed("enclave-demo-1", [0x22; 32]);
        store
            .register_device_pubkey("usr_demo", enclave.key_id(), &enclave.public_key_hex())
            .unwrap();
        (store, enclave)
    }

    #[test]
    fn seed_demo_data_balances_subscriptions_and_idempotency() {
        let store = SqliteLedgerStore::in_memory().unwrap();
        let report = store.seed_demo_data().unwrap();

        assert!(!report.already_seeded);
        assert_eq!(report.user_id, "usr_demo");
        assert_eq!(report.subscriptions_seeded, 5);
        assert_eq!(report.balance.total_checking_minor, 184_250);
        assert_eq!(report.balance.vault_reserved_minor, 55_810);
        assert_eq!(report.balance.remaining_to_live_minor, 128_440);
        assert_eq!(report.balance.spendable_checking_minor, 128_440);

        // Verify all 5 subscriptions exist with exact expected amounts.
        let subs = store.list_subscriptions("usr_demo").unwrap();
        assert_eq!(subs.len(), 5);
        let total_subs: i64 = subs.iter().map(|s| s.amount_minor).sum();
        assert_eq!(total_subs, 1_799 + 1_499 + 2_399 + 2_999 + 299);

        // Calling seed_demo_data a second time is idempotent.
        let report2 = store.seed_demo_data().unwrap();
        assert!(report2.already_seeded);
        assert_eq!(report2.balance, report.balance);

        // Global trial balance proves zero accounting drift.
        let tb = store.verify_global_trial_balance().unwrap();
        assert!(tb.is_balanced);
        assert_eq!(tb.global_drift_minor, 0);
        assert_eq!(tb.global_debits_minor, tb.global_credits_minor);
        assert_eq!(tb.total_entries, 7);
    }

    #[test]
    fn double_entry_rejects_unbalanced_or_non_positive_entries() {
        let store = SqliteLedgerStore::in_memory().unwrap();

        // Unbalanced entry must be rejected.
        let unbalanced = store.post_journal_entry(NewJournalEntry {
            entry_type: "MANUAL".to_string(),
            reference_id: None,
            description: "Unbalanced test".to_string(),
            lines: vec![
                NewJournalLine {
                    account: accounts::USER_CHECKING.to_string(),
                    owner_id: "usr_demo".to_string(),
                    direction: EntryDirection::Debit,
                    amount_minor: 5_000,
                    currency: "EUR".to_string(),
                },
                NewJournalLine {
                    account: accounts::SYSTEM_FUNDING.to_string(),
                    owner_id: "system".to_string(),
                    direction: EntryDirection::Credit,
                    amount_minor: 4_999,
                    currency: "EUR".to_string(),
                },
            ],
        });
        assert!(matches!(
            unbalanced,
            Err(LedgerError::UnbalancedJournalEntry { .. })
        ));

        // Zero or negative amount must be rejected.
        let zero_amt = store.post_journal_entry(NewJournalEntry {
            entry_type: "MANUAL".to_string(),
            reference_id: None,
            description: "Zero amount test".to_string(),
            lines: vec![
                NewJournalLine {
                    account: accounts::USER_CHECKING.to_string(),
                    owner_id: "usr_demo".to_string(),
                    direction: EntryDirection::Debit,
                    amount_minor: 0,
                    currency: "EUR".to_string(),
                },
                NewJournalLine {
                    account: accounts::SYSTEM_FUNDING.to_string(),
                    owner_id: "system".to_string(),
                    direction: EntryDirection::Credit,
                    amount_minor: 0,
                    currency: "EUR".to_string(),
                },
            ],
        });
        assert!(matches!(zero_amt, Err(LedgerError::InvalidAmount(0))));
    }

    #[test]
    fn zero_trust_signed_payment_with_server_attestation_and_interchange() {
        let (store, enclave) = setup_seeded_store();

        let issued = store
            .issue_tx_challenge(
                "usr_demo",
                "mrc_fnac",
                "Fnac Champs-Elysees",
                10_000,
                "EUR",
                PaymentRailKind::ApplePay,
            )
            .unwrap();

        // Verify 16-byte random hex nonce (32 hex chars) and 120s TTL.
        assert_eq!(issued.payload.nonce_hex.len(), 32);
        assert_eq!(issued.payload.expires_at_epoch - issued.issued_at_epoch, 120);

        // Client verifies server attestation proving challenge came from genuine ledger server.
        assert!(verify_server_attestation(
            &store.server_pubkey_hex(),
            &issued.payload,
            &issued.server_attestation_hex
        )
        .is_ok());

        // Device enclave signs canonical payload digest.
        let sig_hex = enclave.sign_payment_challenge(&issued.payload).unwrap();

        let receipt = store
            .execute_signed_payment(ExecutePaymentRequest {
                challenge_id: issued.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: enclave.public_key_hex(),
                signature_hex: sig_hex,
                idempotency_key: "idem-fnac-001".to_string(),
            })
            .unwrap();

        assert_eq!(receipt.amount_minor, 10_000);
        assert_eq!(receipt.interchange_fee_minor, 80); // exact 0.8% of 10_000
        assert_eq!(receipt.merchant_net_minor, 9_920);
        assert_eq!(receipt.new_checking_balance_minor, 128_440 - 10_000);

        // Verify merchant net balance and interchange balance directly in ledger.
        assert_eq!(
            store
                .get_account_balance("merchant:mrc_fnac", "merchant:mrc_fnac", "EUR")
                .unwrap(),
            9_920
        );
        assert_eq!(
            store
                .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
                .unwrap(),
            118_440
        );

        // Journal entries list includes the new settlement entry at head.
        let entries = store.list_journal_entries(5).unwrap();
        assert_eq!(entries[0].id, receipt.journal_entry_id);
        assert_eq!(entries[0].lines.len(), 4);

        // Global trial balance still has zero drift.
        let tb = store.verify_global_trial_balance().unwrap();
        assert!(tb.is_balanced);
        assert_eq!(tb.global_drift_minor, 0);
    }

    #[test]
    fn tamper_rejection_for_amount_merchant_nonce_expired_and_reused_challenge() {
        let (store, enclave) = setup_seeded_store();

        let issued = store
            .issue_tx_challenge(
                "usr_demo",
                "mrc_uber",
                "Uber Paris",
                2_500,
                "EUR",
                PaymentRailKind::SepaInstant,
            )
            .unwrap();

        // 1. Tampered amount signed by client -> rejected!
        let mut tampered_amt = issued.payload.clone();
        tampered_amt.amount_minor = 100;
        let bad_sig_amt = enclave.sign_payment_challenge(&tampered_amt).unwrap();
        assert!(matches!(
            store.execute_signed_payment(ExecutePaymentRequest {
                challenge_id: issued.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: enclave.public_key_hex(),
                signature_hex: bad_sig_amt,
                idempotency_key: "idem-bad-amt".to_string(),
            }),
            Err(LedgerError::Crypto(_))
        ));

        // 2. Tampered merchant signed by client -> rejected!
        let mut tampered_mrc = issued.payload.clone();
        tampered_mrc.merchant_id = "mrc_attacker".to_string();
        let bad_sig_mrc = enclave.sign_payment_challenge(&tampered_mrc).unwrap();
        assert!(matches!(
            store.execute_signed_payment(ExecutePaymentRequest {
                challenge_id: issued.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: enclave.public_key_hex(),
                signature_hex: bad_sig_mrc,
                idempotency_key: "idem-bad-mrc".to_string(),
            }),
            Err(LedgerError::Crypto(_))
        ));

        // 3. Tampered nonce signed by client -> rejected!
        let mut tampered_nonce = issued.payload.clone();
        tampered_nonce.nonce_hex = "00000000000000000000000000000000".to_string();
        let bad_sig_nonce = enclave.sign_payment_challenge(&tampered_nonce).unwrap();
        assert!(matches!(
            store.execute_signed_payment(ExecutePaymentRequest {
                challenge_id: issued.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: enclave.public_key_hex(),
                signature_hex: bad_sig_nonce,
                idempotency_key: "idem-bad-nonce".to_string(),
            }),
            Err(LedgerError::Crypto(_))
        ));

        // 4. Unregistered device key -> rejected!
        let rogue_enclave = Ed25519SoftwareEnclave::generate("rogue");
        let rogue_sig = rogue_enclave.sign_payment_challenge(&issued.payload).unwrap();
        assert!(matches!(
            store.execute_signed_payment(ExecutePaymentRequest {
                challenge_id: issued.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: rogue_enclave.public_key_hex(),
                signature_hex: rogue_sig,
                idempotency_key: "idem-rogue".to_string(),
            }),
            Err(LedgerError::UnregisteredDeviceKey { .. })
        ));

        // 5. Expired challenge -> rejected!
        let expired = store
            .issue_tx_challenge_with_ttl(
                "usr_demo",
                "mrc_uber",
                "Uber Paris",
                2_500,
                "EUR",
                PaymentRailKind::SepaInstant,
                -5,
            )
            .unwrap();
        let expired_sig = enclave.sign_payment_challenge(&expired.payload).unwrap();
        assert!(matches!(
            store.execute_signed_payment(ExecutePaymentRequest {
                challenge_id: expired.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: enclave.public_key_hex(),
                signature_hex: expired_sig,
                idempotency_key: "idem-expired".to_string(),
            }),
            Err(LedgerError::ChallengeExpired { .. })
        ));

        // 6. Execute valid challenge once, then attempting to replay with a new idempotency key fails!
        let valid_sig = enclave.sign_payment_challenge(&issued.payload).unwrap();
        store
            .execute_signed_payment(ExecutePaymentRequest {
                challenge_id: issued.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: enclave.public_key_hex(),
                signature_hex: valid_sig.clone(),
                idempotency_key: "idem-valid-1".to_string(),
            })
            .unwrap();
        assert!(matches!(
            store.execute_signed_payment(ExecutePaymentRequest {
                challenge_id: issued.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: enclave.public_key_hex(),
                signature_hex: valid_sig,
                idempotency_key: "idem-replay-new-key".to_string(),
            }),
            Err(LedgerError::ChallengeAlreadyConsumed(_))
        ));

        // Balance reflects ONLY the single valid 2_500 payment.
        assert_eq!(
            store
                .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
                .unwrap(),
            128_440 - 2_500
        );
    }

    #[test]
    fn concurrent_16_thread_idempotency_debits_exactly_once() {
        let (store, enclave) = setup_seeded_store();
        let store = Arc::new(store);
        let initial_balance = store
            .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
            .unwrap();

        let issued = store
            .issue_tx_challenge(
                "usr_demo",
                "mrc_amazon",
                "Amazon EU",
                5_000,
                "EUR",
                PaymentRailKind::GooglePay,
            )
            .unwrap();
        let sig_hex = enclave.sign_payment_challenge(&issued.payload).unwrap();
        let pubkey_hex = enclave.public_key_hex();

        let threads = 16;
        let barrier = Arc::new(Barrier::new(threads));
        let mut handles = Vec::with_capacity(threads);

        for _ in 0..threads {
            let store_c = Arc::clone(&store);
            let barrier_c = Arc::clone(&barrier);
            let req = ExecutePaymentRequest {
                challenge_id: issued.payload.challenge_id.clone(),
                user_id: "usr_demo".to_string(),
                device_pubkey_hex: pubkey_hex.clone(),
                signature_hex: sig_hex.clone(),
                idempotency_key: "idem-concurrent-16x".to_string(),
            };
            handles.push(thread::spawn(move || {
                barrier_c.wait();
                store_c.execute_signed_payment(req).unwrap()
            }));
        }

        let receipts: Vec<SettlementReceipt> = handles
            .into_iter()
            .map(|h| h.join().expect("worker thread panicked"))
            .collect();

        // All 16 threads received the EXACT identical SettlementReceipt.
        let first = &receipts[0];
        for r in &receipts[1..] {
            assert_eq!(r, first);
        }

        // Checking account was debited EXACTLY ONCE (not 16 times!).
        let final_balance = store
            .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
            .unwrap();
        assert_eq!(final_balance, initial_balance - 5_000);

        // Trial balance holds with zero drift.
        let tb = store.verify_global_trial_balance().unwrap();
        assert!(tb.is_balanced);
        assert_eq!(tb.global_drift_minor, 0);
    }

    #[test]
    fn subscription_kill_switch_blocks_frozen_and_over_cap_charges() {
        let (store, _) = setup_seeded_store();
        let start_balance = store
            .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
            .unwrap();

        // 1. Freeze Netflix -> charge MUST be denied, balance unchanged.
        let frozen_sub = store
            .update_subscription_control("sub_netflix", VirtualCardStatus::Frozen)
            .unwrap();
        assert_eq!(frozen_sub.status, VirtualCardStatus::Frozen);

        let decision = store
            .authorize_subscription_charge("sub_netflix", 1_799)
            .unwrap();
        assert!(matches!(
            decision,
            AuthorizationDecision::Denied {
                reason: DenialReason::CardFrozen,
                ..
            }
        ));
        assert_eq!(
            store
                .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
                .unwrap(),
            start_balance
        );

        // 2. Cap Adobe CC at 2_000 -> price hike to 2_399 MUST be denied, 1_999 approved.
        store
            .update_subscription_control("sub_adobe", VirtualCardStatus::Capped { limit_minor: 2_000 })
            .unwrap();

        let over_cap = store
            .authorize_subscription_charge("sub_adobe", 2_399)
            .unwrap();
        assert!(matches!(
            over_cap,
            AuthorizationDecision::Denied {
                reason: DenialReason::ExceedsCap {
                    limit_minor: 2_000,
                    attempted_minor: 2_399,
                },
                ..
            }
        ));
        assert_eq!(
            store
                .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
                .unwrap(),
            start_balance
        );

        let under_cap = store
            .authorize_subscription_charge("sub_adobe", 1_999)
            .unwrap();
        assert!(matches!(under_cap, AuthorizationDecision::Approved { .. }));
        assert_eq!(
            store
                .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
                .unwrap(),
            start_balance - 1_999
        );

        let tb = store.verify_global_trial_balance().unwrap();
        assert!(tb.is_balanced);
    }

    #[test]
    fn single_use_virtual_card_enforces_exact_amount_and_auto_freezes() {
        let (store, _) = setup_seeded_store();
        let start_balance = store
            .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
            .unwrap();

        let card = store
            .issue_single_use_virtual_card("usr_demo", "BackMarket", 34_900, "EUR")
            .unwrap();
        assert!(card.masked_number.starts_with("4532 •••• •••• "));
        assert_eq!(card.last4.len(), 4);
        assert_eq!(card.cvv.len(), 3);
        assert_eq!(card.status, VirtualCardStatus::Active);
        assert!(!card.used);

        // Wrong amount (+1 cent) MUST be denied, card stays active for real checkout.
        let wrong_high = store
            .authorize_single_use_card_charge(&card.card_id, "BackMarket", 34_901)
            .unwrap();
        assert!(matches!(
            wrong_high,
            AuthorizationDecision::Denied {
                reason: DenialReason::ExactAmountMismatch {
                    expected_minor: 34_900,
                    attempted_minor: 34_901,
                },
                ..
            }
        ));

        // Wrong amount (-1 cent) MUST also be denied.
        let wrong_low = store
            .authorize_single_use_card_charge(&card.card_id, "BackMarket", 34_899)
            .unwrap();
        assert!(matches!(
            wrong_low,
            AuthorizationDecision::Denied {
                reason: DenialReason::ExactAmountMismatch { .. },
                ..
            }
        ));

        // Exact amount succeeds and auto-freezes the card immediately.
        let ok = store
            .authorize_single_use_card_charge(&card.card_id, "BackMarket", 34_900)
            .unwrap();
        assert!(matches!(ok, AuthorizationDecision::Approved { .. }));
        assert_eq!(
            store
                .get_account_balance("usr_demo", accounts::USER_CHECKING, "EUR")
                .unwrap(),
            start_balance - 34_900
        );

        let refreshed = store.get_single_use_virtual_card(&card.card_id).unwrap();
        assert!(refreshed.used);
        assert_eq!(refreshed.status, VirtualCardStatus::Frozen);
        assert!(refreshed.used_at_epoch.is_some());

        // Second charge attempt (even with exact amount) MUST be denied!
        let second = store
            .authorize_single_use_card_charge(&card.card_id, "BackMarket", 34_900)
            .unwrap();
        assert!(matches!(
            second,
            AuthorizationDecision::Denied {
                reason: DenialReason::SingleUseAlreadyUsed,
                ..
            }
        ));

        // Trial balance remains strictly zero-drift.
        let tb = store.verify_global_trial_balance().unwrap();
        assert!(tb.is_balanced);
        assert_eq!(tb.global_drift_minor, 0);
    }

    #[test]
    fn insufficient_funds_cannot_spend_vault_reserved_budget() {
        let (store, enclave) = setup_seeded_store();
        // Spendable checking is 128_440; vault_reserved is 55_810 (total 184_250).
        // Attempting to spend 150_000 must fail so reserved bills remain protected!
        let issued = store
            .issue_tx_challenge(
                "usr_demo",
                "mrc_luxury",
                "Boutique Luxe",
                150_000,
                "EUR",
                PaymentRailKind::VirtualCardBaaS,
            )
            .unwrap();
        let sig = enclave.sign_payment_challenge(&issued.payload).unwrap();

        let err = store.execute_signed_payment(ExecutePaymentRequest {
            challenge_id: issued.payload.challenge_id,
            user_id: "usr_demo".to_string(),
            device_pubkey_hex: enclave.public_key_hex(),
            signature_hex: sig,
            idempotency_key: "idem-overdraft".to_string(),
        });
        assert!(matches!(
            err,
            Err(LedgerError::InsufficientFunds {
                available_minor: 128_440,
                required_minor: 150_000,
            })
        ));
    }

    #[test]
    fn file_backed_wal_persistence_roundtrip() {
        let path = std::env::temp_dir().join(format!(
            "liquid_ledger_wal_test_{}.sqlite3",
            uuid::Uuid::new_v4().simple()
        ));
        {
            let store = SqliteLedgerStore::open(&path).unwrap();
            store.seed_demo_data().unwrap();
            store
                .update_subscription_control("sub_basicfit", VirtualCardStatus::Frozen)
                .unwrap();
        }
        {
            let reopened = SqliteLedgerStore::open(&path).unwrap();
            let sub = reopened.get_subscription("sub_basicfit").unwrap();
            assert_eq!(sub.status, VirtualCardStatus::Frozen);
            let tb = reopened.verify_global_trial_balance().unwrap();
            assert!(tb.is_balanced);
            assert_eq!(tb.total_entries, 7);
        }
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(format!("{}-wal", path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", path.display()));
    }
}
