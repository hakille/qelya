//! Encrypted Personal Memory Graph for Liquid Cards OS.
//!
//! Stores user preferences, saved places, frequent contacts, and receipts in SQLite
//! encrypted at rest via [`liquid_crypto::ContextCipher`] (`ChaCha20-Poly1305` + `HKDF-SHA256`),
//! with length-prefixed AAD strictly bound to `(user_id, record_type)`.

use serde::{Deserialize, Serialize};

#[cfg(feature = "sqlite")]
use std::path::Path;
#[cfg(feature = "sqlite")]
use std::sync::Mutex;

#[cfg(feature = "sqlite")]
use chrono::Utc;
#[cfg(feature = "sqlite")]
use liquid_crypto::{ContextCipher, EncryptedContextBlob};
#[cfg(feature = "sqlite")]
use rusqlite::{params, Connection, OptionalExtension};
#[cfg(feature = "sqlite")]
use serde::de::DeserializeOwned;

#[cfg(feature = "sqlite")]
use crate::error::CoreError;

/// Canonical demo user ID seeded throughout Liquid Cards OS.
pub const DEMO_USER_ID: &str = "usr_demo";

/// Record type tags used as part of the AEAD associated data `(user_id, record_type)`.
pub mod record_types {
    pub const PREFERENCES: &str = "user_preferences";
    pub const PLACE: &str = "saved_place";
    pub const CONTACT: &str = "contact";
    pub const RECEIPT: &str = "receipt";
    pub const ARCHIVE_EVENT: &str = "archive_event";
}

/// Core personal preferences used by Tier 0/1/2 pipelines to personalize cards.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserPreferences {
    pub user_id: String,
    pub display_name: String,
    pub dietary: Vec<String>,
    pub lunch_budget_minor: i64,
    pub monthly_budget_minor: i64,
    pub currency: String,
    pub home_address: String,
    pub work_address: String,
    pub frequent_contacts: Vec<String>,
}

impl UserPreferences {
    /// Returns the rich default seed profile for `"usr_demo"`.
    #[must_use]
    pub fn demo_default() -> Self {
        Self {
            user_id: DEMO_USER_ID.to_string(),
            display_name: "Amadou".to_string(),
            dietary: vec!["végétarien".to_string(), "sans-arachides".to_string()],
            lunch_budget_minor: 1_800,
            monthly_budget_minor: 150_000,
            currency: "EUR".to_string(),
            home_address: "14 Rue de Turenne, Paris 4e".to_string(),
            work_address: "Station F, Paris 13e".to_string(),
            frequent_contacts: vec![
                "Camille".to_string(),
                "Léo".to_string(),
                "Sofia".to_string(),
                "Youssef".to_string(),
            ],
        }
    }
}

impl Default for UserPreferences {
    fn default() -> Self {
        Self::demo_default()
    }
}

/// Saved geographic place stored in the personal memory graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedPlace {
    pub id: String,
    pub name: String,
    pub category: String,
    pub address: String,
    pub lat: f64,
    pub lng: f64,
    pub notes: Option<String>,
}

/// Contact entry stored in the personal memory graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryContact {
    pub id: String,
    pub name: String,
    pub handle: String,
    pub iban_hint: Option<String>,
    pub frequent: bool,
}

/// Archived merchant receipt stored in the personal memory graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryReceipt {
    pub id: String,
    pub merchant_name: String,
    pub amount_minor: i64,
    pub currency: String,
    pub category: String,
    pub timestamp_iso: String,
    pub items: Vec<String>,
}

/// Decrypted snapshot of a user's Personal Memory Graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryGraphSnapshot {
    pub user_id: String,
    pub preferences: UserPreferences,
    pub places: Vec<SavedPlace>,
    pub contacts: Vec<MemoryContact>,
    pub receipts: Vec<MemoryReceipt>,
    pub encrypted_record_count: usize,
}

/// Raw encrypted database row returned for audit/backup verification.
#[cfg(feature = "sqlite")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedMemoryRow {
    pub user_id: String,
    pub record_type: String,
    pub record_id: String,
    pub blob: EncryptedContextBlob,
    pub updated_at_epoch: i64,
}

/// SQLite-backed Encrypted Personal Memory Graph using [`ContextCipher`].
///
/// Every JSON record is encrypted with a per-user HKDF-SHA256 derived key and
/// ChaCha20-Poly1305 AEAD bound to `(user_id, record_type)` so zero plaintext
/// personal data is ever persisted in SQLite.
#[cfg(feature = "sqlite")]
pub struct EncryptedMemoryStore {
    conn: Mutex<Connection>,
    cipher: ContextCipher,
}

#[cfg(feature = "sqlite")]
impl EncryptedMemoryStore {
    /// Creates an in-memory encrypted SQLite store with the provided 32-byte master key.
    pub fn in_memory(master_key: [u8; 32]) -> Result<Self, CoreError> {
        let conn = Connection::open_in_memory()?;
        let store = Self {
            conn: Mutex::new(conn),
            cipher: ContextCipher::new(master_key),
        };
        store.init_schema()?;
        Ok(store)
    }

    /// Opens or creates a file-backed encrypted SQLite store (WAL enabled).
    pub fn open(path: impl AsRef<Path>, master_key: [u8; 32]) -> Result<Self, CoreError> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        let store = Self {
            conn: Mutex::new(conn),
            cipher: ContextCipher::new(master_key),
        };
        store.init_schema()?;
        Ok(store)
    }

    fn init_schema(&self) -> Result<(), CoreError> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS memory_records (
                user_id TEXT NOT NULL,
                record_type TEXT NOT NULL,
                record_id TEXT NOT NULL,
                nonce_hex TEXT NOT NULL,
                ciphertext_hex TEXT NOT NULL,
                key_version INTEGER NOT NULL,
                updated_at_epoch INTEGER NOT NULL,
                PRIMARY KEY (user_id, record_type, record_id)
            );
            CREATE INDEX IF NOT EXISTS idx_memory_user_type
                ON memory_records (user_id, record_type);",
        )?;
        Ok(())
    }

    /// Encrypts and upserts any serializable record under `(user_id, record_type, record_id)`.
    pub fn put_encrypted<T: Serialize>(
        &self,
        user_id: &str,
        record_type: &str,
        record_id: &str,
        value: &T,
    ) -> Result<EncryptedContextBlob, CoreError> {
        if record_id.trim().is_empty() {
            return Err(CoreError::InvalidInput(
                "record_id must not be empty".to_string(),
            ));
        }
        let plaintext = serde_json::to_vec(value)?;
        let blob = self.cipher.encrypt(user_id, record_type, &plaintext)?;
        let now = Utc::now().timestamp();

        let conn = self
            .conn
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        conn.execute(
            "INSERT INTO memory_records (
                user_id, record_type, record_id, nonce_hex, ciphertext_hex, key_version, updated_at_epoch
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(user_id, record_type, record_id) DO UPDATE SET
                nonce_hex = excluded.nonce_hex,
                ciphertext_hex = excluded.ciphertext_hex,
                key_version = excluded.key_version,
                updated_at_epoch = excluded.updated_at_epoch",
            params![
                user_id,
                record_type,
                record_id,
                blob.nonce_hex,
                blob.ciphertext_hex,
                i64::from(blob.key_version),
                now,
            ],
        )?;
        Ok(blob)
    }

    /// Decrypts and deserializes a single record for `(user_id, record_type, record_id)`.
    pub fn get_encrypted<T: DeserializeOwned>(
        &self,
        user_id: &str,
        record_type: &str,
        record_id: &str,
    ) -> Result<Option<T>, CoreError> {
        let blob_opt: Option<EncryptedContextBlob> = {
            let conn = self
                .conn
                .lock()
                .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
            conn.query_row(
                "SELECT nonce_hex, ciphertext_hex, key_version
                 FROM memory_records
                 WHERE user_id = ?1 AND record_type = ?2 AND record_id = ?3",
                params![user_id, record_type, record_id],
                |row| {
                    Ok(EncryptedContextBlob {
                        nonce_hex: row.get(0)?,
                        ciphertext_hex: row.get(1)?,
                        key_version: row.get::<_, u16>(2)?,
                    })
                },
            )
            .optional()?
        };

        let Some(blob) = blob_opt else {
            return Ok(None);
        };
        let plaintext = self.cipher.decrypt(user_id, record_type, &blob)?;
        let value = serde_json::from_slice(&plaintext)?;
        Ok(Some(value))
    }

    /// Decrypts all records of `record_type` belonging to `user_id`.
    pub fn list_encrypted<T: DeserializeOwned>(
        &self,
        user_id: &str,
        record_type: &str,
    ) -> Result<Vec<T>, CoreError> {
        let blobs: Vec<EncryptedContextBlob> = {
            let conn = self
                .conn
                .lock()
                .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
            let mut stmt = conn.prepare(
                "SELECT nonce_hex, ciphertext_hex, key_version
                 FROM memory_records
                 WHERE user_id = ?1 AND record_type = ?2
                 ORDER BY record_id ASC",
            )?;
            let rows = stmt.query_map(params![user_id, record_type], |row| {
                Ok(EncryptedContextBlob {
                    nonce_hex: row.get(0)?,
                    ciphertext_hex: row.get(1)?,
                    key_version: row.get::<_, u16>(2)?,
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            out
        };

        let mut results = Vec::with_capacity(blobs.len());
        for blob in blobs {
            let plaintext = self.cipher.decrypt(user_id, record_type, &blob)?;
            results.push(serde_json::from_slice(&plaintext)?);
        }
        Ok(results)
    }

    /// Returns raw encrypted rows stored in SQLite for zero-plaintext verification or E2EE backup.
    pub fn raw_encrypted_rows(&self, user_id: &str) -> Result<Vec<EncryptedMemoryRow>, CoreError> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| CoreError::LockPoisoned(e.to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT user_id, record_type, record_id, nonce_hex, ciphertext_hex, key_version, updated_at_epoch
             FROM memory_records
             WHERE user_id = ?1
             ORDER BY record_type ASC, record_id ASC",
        )?;
        let rows = stmt.query_map(params![user_id], |row| {
            Ok(EncryptedMemoryRow {
                user_id: row.get(0)?,
                record_type: row.get(1)?,
                record_id: row.get(2)?,
                blob: EncryptedContextBlob {
                    nonce_hex: row.get(3)?,
                    ciphertext_hex: row.get(4)?,
                    key_version: row.get::<_, u16>(5)?,
                },
                updated_at_epoch: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Saves encrypted user preferences.
    pub fn save_preferences(&self, prefs: &UserPreferences) -> Result<(), CoreError> {
        self.put_encrypted(&prefs.user_id, record_types::PREFERENCES, "primary", prefs)?;
        Ok(())
    }

    /// Loads encrypted user preferences if stored.
    pub fn get_preferences(&self, user_id: &str) -> Result<Option<UserPreferences>, CoreError> {
        self.get_encrypted(user_id, record_types::PREFERENCES, "primary")
    }

    /// Loads encrypted user preferences or returns [`UserPreferences::demo_default`] if absent.
    pub fn get_or_default_preferences(&self, user_id: &str) -> Result<UserPreferences, CoreError> {
        Ok(self
            .get_preferences(user_id)?
            .unwrap_or_else(UserPreferences::demo_default))
    }

    /// Saves a geographic place into the encrypted memory graph.
    pub fn save_place(&self, user_id: &str, place: &SavedPlace) -> Result<(), CoreError> {
        self.put_encrypted(user_id, record_types::PLACE, &place.id, place)?;
        Ok(())
    }

    /// Lists all saved places for `user_id`.
    pub fn list_places(&self, user_id: &str) -> Result<Vec<SavedPlace>, CoreError> {
        self.list_encrypted(user_id, record_types::PLACE)
    }

    /// Saves a contact into the encrypted memory graph.
    pub fn save_contact(&self, user_id: &str, contact: &MemoryContact) -> Result<(), CoreError> {
        self.put_encrypted(user_id, record_types::CONTACT, &contact.id, contact)?;
        Ok(())
    }

    /// Lists all contacts for `user_id`.
    pub fn list_contacts(&self, user_id: &str) -> Result<Vec<MemoryContact>, CoreError> {
        self.list_encrypted(user_id, record_types::CONTACT)
    }

    /// Saves an itemized receipt into the encrypted memory graph.
    pub fn save_receipt(&self, user_id: &str, receipt: &MemoryReceipt) -> Result<(), CoreError> {
        self.put_encrypted(user_id, record_types::RECEIPT, &receipt.id, receipt)?;
        Ok(())
    }

    /// Lists all saved receipts for `user_id`.
    pub fn list_receipts(&self, user_id: &str) -> Result<Vec<MemoryReceipt>, CoreError> {
        self.list_encrypted(user_id, record_types::RECEIPT)
    }

    /// Idempotently seeds the rich encrypted demo Personal Memory Graph for `"usr_demo"`.
    pub fn seed_demo_user(&self) -> Result<MemoryGraphSnapshot, CoreError> {
        if self.get_preferences(DEMO_USER_ID)?.is_none() {
            let prefs = UserPreferences::demo_default();
            self.save_preferences(&prefs)?;

            let places = default_demo_places();
            for place in &places {
                self.save_place(DEMO_USER_ID, place)?;
            }

            let contacts = default_demo_contacts();
            for contact in &contacts {
                self.save_contact(DEMO_USER_ID, contact)?;
            }

            let receipts = default_demo_receipts();
            for receipt in &receipts {
                self.save_receipt(DEMO_USER_ID, receipt)?;
            }
        }
        self.snapshot(DEMO_USER_ID)
    }

    /// Returns a decrypted [`MemoryGraphSnapshot`] for `user_id`.
    pub fn snapshot(&self, user_id: &str) -> Result<MemoryGraphSnapshot, CoreError> {
        let preferences = self.get_or_default_preferences(user_id)?;
        let places = self.list_places(user_id)?;
        let contacts = self.list_contacts(user_id)?;
        let receipts = self.list_receipts(user_id)?;
        let encrypted_record_count = self.raw_encrypted_rows(user_id)?.len();
        Ok(MemoryGraphSnapshot {
            user_id: user_id.to_string(),
            preferences,
            places,
            contacts,
            receipts,
            encrypted_record_count,
        })
    }
}

/// Default saved Paris places for `"usr_demo"`.
#[must_use]
pub fn default_demo_places() -> Vec<SavedPlace> {
    vec![
        SavedPlace {
            id: "place_home".to_string(),
            name: "Domicile — Le Marais".to_string(),
            category: "home".to_string(),
            address: "14 Rue de Turenne, Paris 4e".to_string(),
            lat: 48.8566,
            lng: 2.3652,
            notes: Some("Code porte B42".to_string()),
        },
        SavedPlace {
            id: "place_work".to_string(),
            name: "Station F".to_string(),
            category: "work".to_string(),
            address: "5 Parvis Alan Turing, Paris 13e".to_string(),
            lat: 48.8344,
            lng: 2.3709,
            notes: Some("Bâtiment Share — Poste 42".to_string()),
        },
        SavedPlace {
            id: "place_gare_lyon".to_string(),
            name: "Gare de Lyon".to_string(),
            category: "transit".to_string(),
            address: "Place Louis-Armand, Paris 12e".to_string(),
            lat: 48.8443,
            lng: 2.3744,
            notes: Some("Hall 2 — TGV Sud-Est".to_string()),
        },
    ]
}

/// Default frequent contacts for `"usr_demo"`.
#[must_use]
pub fn default_demo_contacts() -> Vec<MemoryContact> {
    vec![
        MemoryContact {
            id: "ctc_camille".to_string(),
            name: "Camille".to_string(),
            handle: "@camille.p".to_string(),
            iban_hint: Some("FR76 •••• 4821".to_string()),
            frequent: true,
        },
        MemoryContact {
            id: "ctc_leo".to_string(),
            name: "Léo".to_string(),
            handle: "@leo.m".to_string(),
            iban_hint: Some("FR76 •••• 9104".to_string()),
            frequent: true,
        },
        MemoryContact {
            id: "ctc_sofia".to_string(),
            name: "Sofia".to_string(),
            handle: "@sofia.k".to_string(),
            iban_hint: Some("FR76 •••• 3319".to_string()),
            frequent: true,
        },
        MemoryContact {
            id: "ctc_youssef".to_string(),
            name: "Youssef".to_string(),
            handle: "@youssef.b".to_string(),
            iban_hint: Some("FR76 •••• 7742".to_string()),
            frequent: true,
        },
    ]
}

/// Default receipts for `"usr_demo"`.
#[must_use]
pub fn default_demo_receipts() -> Vec<MemoryReceipt> {
    vec![
        MemoryReceipt {
            id: "rcpt_miznon_01".to_string(),
            merchant_name: "Miznon Marais".to_string(),
            amount_minor: 1_400,
            currency: "EUR".to_string(),
            category: "dining".to_string(),
            timestamp_iso: "2026-12-23T12:34:00Z".to_string(),
            items: vec!["Pita Chou-Fleur Rôti".to_string(), "Limonade Menthe".to_string()],
        },
        MemoryReceipt {
            id: "rcpt_bistro_arts_01".to_string(),
            merchant_name: "Bistro des Arts".to_string(),
            amount_minor: 4_860,
            currency: "EUR".to_string(),
            category: "dining".to_string(),
            timestamp_iso: "2026-12-20T20:15:00Z".to_string(),
            items: vec![
                "2x Velouté Potimarron".to_string(),
                "Risotto Truffe Végé".to_string(),
                "Eau Pétillante".to_string(),
                "2x Expresso".to_string(),
            ],
        },
    ]
}
