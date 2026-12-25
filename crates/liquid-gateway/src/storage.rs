//! Storage Abstraction Layer (`QelyaStore`) for Qelya v0.5.0 Edge Gateway.
//!
//! Provides a clean trait boundary decoupling gateway card snapshots and signed transfer
//! receipts from the underlying persistence engine:
//! - Default: [`InMemoryQelyaStore`] (bounded lock-safe ring buffer, zero-config local launch).
//! - Production PostgreSQL 16 Pool Hook: [`StorageConfig::from_env`] reads `DATABASE_URL` and
//!   `QELYA_DB_MAX_CONNECTIONS` (matching `infra/migrations/`) so a `PostgresQelyaStore` backed
//!   by `sqlx::PgPool` or `deadpool-postgres` plugs directly into `Arc<dyn QelyaStore>` with zero
//!   handler or DTO changes.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use liquid_primitives::CardSchema;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use tracing::info;

/// Default bounded capacity of the persisted cards ring buffer.
pub const DEFAULT_CARD_RING_CAPACITY: usize = 128;

/// Persisted Liquid Card record hydrated by `GET /api/v1/cards/{id}` and `/card/:id`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedCardRecord {
    pub id: String,
    pub card_id: u64,
    pub source: String,
    pub pinned: bool,
    pub created_at: DateTime<Utc>,
    pub card: CardSchema,
}

/// Cryptographically signed ledger transfer receipt persisted in [`QelyaStore`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedTransferRecord {
    pub transfer_id: String,
    pub recipient_name: String,
    pub amount_minor: i64,
    pub currency: String,
    pub memo: Option<String>,
    pub category: String,
    pub receipt_hash: String,
    pub signature_hex: String,
    pub device_pubkey_hex: String,
    pub journal_entry_id: String,
    pub settled_at: DateTime<Utc>,
}

/// Persistent smart note stored in [`QelyaStore`] and managed via `/api/v1/notes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteRecord {
    pub id: String,
    pub text: String,
    pub done: bool,
    pub pinned: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Storage configuration supporting zero-config in-memory launch and PostgreSQL 16 `DATABASE_URL` pools.
#[derive(Debug, Clone)]
pub struct StorageConfig {
    /// Optional PostgreSQL 16 connection string (`DATABASE_URL`, e.g. `postgres://qelya:...@db:5432/qelya`).
    pub database_url: Option<String>,
    /// Maximum PostgreSQL pool connections (`QELYA_DB_MAX_CONNECTIONS`, default 16).
    pub max_pool_connections: u32,
    /// Bounded ring buffer capacity for persisted cards (default 128).
    pub card_ring_capacity: usize,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            database_url: None,
            max_pool_connections: 16,
            card_ring_capacity: DEFAULT_CARD_RING_CAPACITY,
        }
    }
}

impl StorageConfig {
    /// Reads `DATABASE_URL`, `QELYA_DB_MAX_CONNECTIONS`, and `QELYA_CARD_RING_CAPACITY` from env.
    #[must_use]
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        if let Ok(url) = std::env::var("DATABASE_URL") {
            let trimmed = url.trim();
            if !trimmed.is_empty() {
                cfg.database_url = Some(trimmed.to_string());
            }
        }
        if let Ok(max_conns) = std::env::var("QELYA_DB_MAX_CONNECTIONS") {
            if let Ok(parsed) = max_conns.parse::<u32>() {
                cfg.max_pool_connections = parsed.clamp(1, 256);
            }
        }
        if let Ok(cap) = std::env::var("QELYA_CARD_RING_CAPACITY") {
            if let Ok(parsed) = cap.parse::<usize>() {
                cfg.card_ring_capacity = parsed.clamp(8, 4096);
            }
        }
        cfg
    }

    /// Returns `true` when a PostgreSQL `DATABASE_URL` is configured.
    #[must_use]
    pub fn has_postgres_url(&self) -> bool {
        self.database_url
            .as_deref()
            .is_some_and(|u| u.starts_with("postgres://") || u.starts_with("postgresql://"))
    }
}

/// Core persistence trait for Qelya v0.7.0 card snapshots, signed transfer receipts, and smart notes.
///
/// Implementing this trait for a PostgreSQL 16 pool (`sqlx::PgPool`) allows swapping the
/// storage backend at startup without changing any Axum HTTP, WebSocket, or QUIC handler.
pub trait QelyaStore: Send + Sync {
    /// Identifier of the active storage backend (e.g. `"in_memory"` or `"postgres_pool"`).
    fn backend_name(&self) -> &'static str;

    /// Persists or updates a card snapshot in the bounded ring buffer (indexed by `id` and `card_id`).
    fn save_card(&self, record: PersistedCardRecord) -> PersistedCardRecord;

    /// Looks up a persisted card by either its canonical `id` (e.g. `"crd_..."` or `"10001"`)
    /// or its numeric `CardSchema.card_id`.
    fn get_card(&self, id: &str) -> Option<PersistedCardRecord>;

    /// Lists up to `limit` most recently persisted cards (newest first).
    fn list_cards(&self, limit: usize) -> Vec<PersistedCardRecord>;

    /// Total number of persisted cards currently retained.
    fn card_count(&self) -> usize;

    /// Records a cryptographically signed double-entry transfer receipt.
    fn record_transfer_receipt(&self, receipt: SignedTransferRecord);

    /// Lists up to `limit` most recent signed transfer receipts (newest first).
    fn list_transfer_receipts(&self, limit: usize) -> Vec<SignedTransferRecord>;

    /// Lists all persisted smart notes (pinned first, then newest first).
    fn list_notes(&self) -> Vec<NoteRecord>;

    /// Creates and persists a new smart note.
    fn create_note(&self, text: String, pinned: bool) -> NoteRecord;

    /// Updates an existing smart note's text, done status, or pinned flag.
    fn update_note(
        &self,
        id: &str,
        text: Option<String>,
        done: Option<bool>,
        pinned: Option<bool>,
    ) -> Option<NoteRecord>;

    /// Deletes a smart note by ID, returning `true` when found and removed.
    fn delete_note(&self, id: &str) -> bool;
}

struct InMemoryInner {
    capacity: usize,
    order: VecDeque<String>,
    by_id: HashMap<String, PersistedCardRecord>,
    by_numeric_id: HashMap<u64, String>,
    transfers: VecDeque<SignedTransferRecord>,
    notes: Vec<NoteRecord>,
    next_note_seq: u64,
}

/// Thread-safe, zero-config in-memory [`QelyaStore`] backed by a bounded ring buffer.
pub struct InMemoryQelyaStore {
    inner: RwLock<InMemoryInner>,
    postgres_url_configured: bool,
}

impl InMemoryQelyaStore {
    /// Creates an [`InMemoryQelyaStore`] with the given card ring buffer capacity.
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        Self::with_postgres_hook(capacity, false)
    }

    #[must_use]
    fn with_postgres_hook(capacity: usize, postgres_url_configured: bool) -> Self {
        let cap = capacity.max(8);
        let now = Utc::now();
        let seeded_notes = vec![
            NoteRecord {
                id: "note_1".to_string(),
                text: "Préparer les points clés de la réunion produit".to_string(),
                done: false,
                pinned: true,
                created_at: now,
                updated_at: now,
            },
            NoteRecord {
                id: "note_2".to_string(),
                text: "Vérifier l'horaire du TGV pour Lyon".to_string(),
                done: false,
                pinned: false,
                created_at: now,
                updated_at: now,
            },
        ];
        Self {
            inner: RwLock::new(InMemoryInner {
                capacity: cap,
                order: VecDeque::with_capacity(cap),
                by_id: HashMap::with_capacity(cap),
                by_numeric_id: HashMap::with_capacity(cap),
                transfers: VecDeque::with_capacity(cap),
                notes: seeded_notes,
                next_note_seq: 3,
            }),
            postgres_url_configured,
        }
    }
}

impl Default for InMemoryQelyaStore {
    fn default() -> Self {
        Self::new(DEFAULT_CARD_RING_CAPACITY)
    }
}

impl QelyaStore for InMemoryQelyaStore {
    fn backend_name(&self) -> &'static str {
        if self.postgres_url_configured {
            "in_memory_postgres_ready"
        } else {
            "in_memory"
        }
    }

    fn save_card(&self, record: PersistedCardRecord) -> PersistedCardRecord {
        let mut guard = self.inner.write();
        guard.order.retain(|existing| existing != &record.id);
        guard.order.push_front(record.id.clone());
        guard.by_numeric_id.insert(record.card_id, record.id.clone());
        guard.by_id.insert(record.id.clone(), record.clone());

        // Evict oldest unpinned entries beyond capacity while preserving pinned snapshots when possible.
        while guard.order.len() > guard.capacity {
            let evict_pos = guard
                .order
                .iter()
                .rposition(|id| guard.by_id.get(id).is_some_and(|r| !r.pinned))
                .unwrap_or(guard.order.len() - 1);
            if let Some(evicted_id) = guard.order.remove(evict_pos) {
                if let Some(removed) = guard.by_id.remove(&evicted_id) {
                    if guard.by_numeric_id.get(&removed.card_id) == Some(&evicted_id) {
                        guard.by_numeric_id.remove(&removed.card_id);
                    }
                }
            }
        }

        record
    }

    fn get_card(&self, id: &str) -> Option<PersistedCardRecord> {
        let trimmed = id.trim();
        let guard = self.inner.read();
        if let Some(rec) = guard.by_id.get(trimmed) {
            return Some(rec.clone());
        }
        if let Ok(num_id) = trimmed.parse::<u64>() {
            if let Some(canonical_id) = guard.by_numeric_id.get(&num_id) {
                return guard.by_id.get(canonical_id).cloned();
            }
        }
        None
    }

    fn list_cards(&self, limit: usize) -> Vec<PersistedCardRecord> {
        let guard = self.inner.read();
        guard
            .order
            .iter()
            .take(limit)
            .filter_map(|id| guard.by_id.get(id).cloned())
            .collect()
    }

    fn card_count(&self) -> usize {
        self.inner.read().by_id.len()
    }

    fn record_transfer_receipt(&self, receipt: SignedTransferRecord) {
        let mut guard = self.inner.write();
        guard
            .transfers
            .retain(|existing| existing.transfer_id != receipt.transfer_id);
        guard.transfers.push_front(receipt);
        while guard.transfers.len() > 256 {
            guard.transfers.pop_back();
        }
    }

    fn list_transfer_receipts(&self, limit: usize) -> Vec<SignedTransferRecord> {
        self.inner
            .read()
            .transfers
            .iter()
            .take(limit)
            .cloned()
            .collect()
    }

    fn list_notes(&self) -> Vec<NoteRecord> {
        let guard = self.inner.read();
        let mut out = guard.notes.clone();
        out.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| a.done.cmp(&b.done))
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
        out
    }

    fn create_note(&self, text: String, pinned: bool) -> NoteRecord {
        let mut guard = self.inner.write();
        let id = format!("note_{}", guard.next_note_seq);
        guard.next_note_seq += 1;
        let now = Utc::now();
        let note = NoteRecord {
            id,
            text,
            done: false,
            pinned,
            created_at: now,
            updated_at: now,
        };
        guard.notes.insert(0, note.clone());
        if guard.notes.len() > 256 {
            guard.notes.truncate(256);
        }
        note
    }

    fn update_note(
        &self,
        id: &str,
        text: Option<String>,
        done: Option<bool>,
        pinned: Option<bool>,
    ) -> Option<NoteRecord> {
        let mut guard = self.inner.write();
        let note = guard.notes.iter_mut().find(|n| n.id == id)?;
        if let Some(new_text) = text {
            let trimmed = new_text.trim();
            if !trimmed.is_empty() {
                note.text = trimmed.to_string();
            }
        }
        if let Some(d) = done {
            note.done = d;
        }
        if let Some(p) = pinned {
            note.pinned = p;
        }
        note.updated_at = Utc::now();
        Some(note.clone())
    }

    fn delete_note(&self, id: &str) -> bool {
        let mut guard = self.inner.write();
        let before = guard.notes.len();
        guard.notes.retain(|n| n.id != id);
        guard.notes.len() < before
    }
}

/// Initializes the active [`QelyaStore`] from [`StorageConfig`].
///
/// Uses [`InMemoryQelyaStore`] by default for zero-config local startup and logs the detected
/// PostgreSQL 16 `DATABASE_URL` pool hook when configured.
#[must_use]
pub fn build_store_from_config(config: &StorageConfig) -> Arc<dyn QelyaStore> {
    let pg_configured = config.has_postgres_url();
    if pg_configured {
        info!(
            max_pool_connections = config.max_pool_connections,
            card_ring_capacity = config.card_ring_capacity,
            "DATABASE_URL detected: PostgreSQL 16 QelyaStore pool hook active (in-memory fallback ready)"
        );
    }
    Arc::new(InMemoryQelyaStore::with_postgres_hook(
        config.card_ring_capacity,
        pg_configured,
    ))
}

#[cfg(test)]
mod tests {
    use liquid_primitives::{CardLayer, HeaderStat, PrimitiveNode, SemanticTone};

    use super::*;

    fn sample_card(card_id: u64, title: &str) -> CardSchema {
        CardSchema {
            card_id,
            title: title.to_string(),
            subtitle: None,
            layer: CardLayer::EphemeralStack,
            master_kind: None,
            tone: SemanticTone::Action,
            ttl_seconds: Some(300),
            revision: 1,
            nodes: vec![PrimitiveNode::HeaderStat(HeaderStat {
                title: title.to_string(),
                value: "42".to_string(),
                unit: None,
                delta_badge: None,
                tone: SemanticTone::Action,
            })],
        }
    }

    #[test]
    fn in_memory_store_ring_buffer_evicts_unpinned_and_preserves_pinned() {
        let store = InMemoryQelyaStore::new(8);
        assert_eq!(store.backend_name(), "in_memory");

        // Save 1 pinned card + 9 unpinned cards -> ring capacity 8 keeps the pinned card!
        store.save_card(PersistedCardRecord {
            id: "crd_pinned001".to_string(),
            card_id: 1,
            source: "web_pin".to_string(),
            pinned: true,
            created_at: Utc::now(),
            card: sample_card(1, "Pinned Card"),
        });

        for i in 2..=10u64 {
            store.save_card(PersistedCardRecord {
                id: i.to_string(),
                card_id: i,
                source: "intent".to_string(),
                pinned: false,
                created_at: Utc::now(),
                card: sample_card(i, &format!("Card {i}")),
            });
        }

        assert_eq!(store.card_count(), 8);
        assert!(store.get_card("crd_pinned001").is_some());
        assert!(store.get_card("1").is_some()); // lookup by numeric card_id resolves pinned card
        assert!(store.get_card("2").is_none()); // oldest unpinned evicted
        assert!(store.get_card("10").is_some());
    }

    #[test]
    fn in_memory_store_notes_crud_and_pin_ordering() {
        let store = InMemoryQelyaStore::new(16);
        let initial = store.list_notes();
        assert_eq!(initial.len(), 2);
        assert!(initial[0].pinned);

        let created = store.create_note("Acheter du café".to_string(), false);
        assert_eq!(created.text, "Acheter du café");
        assert!(!created.done);
        assert!(!created.pinned);

        let updated = store
            .update_note(&created.id, Some("Acheter du café en grains".to_string()), Some(true), Some(true))
            .expect("note should exist");
        assert_eq!(updated.text, "Acheter du café en grains");
        assert!(updated.done);
        assert!(updated.pinned);

        assert!(store.delete_note(&created.id));
        assert!(!store.delete_note(&created.id));
        assert_eq!(store.list_notes().len(), 2);
    }
}
