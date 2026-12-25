# Qelya

> **Votre OS Personnel d'Actions & Paiement — propulsé par le moteur Rust Core (`liquid-core`), le protocole binaire `LCBP v0.1`, un Grand Livre financier double-entrée Zero-Trust, un bac à sable Wasmtime à capacités et une passerelle Edge Dual-Stack.**

**Qelya** (*« Dis Qelya » / « Hey Qelya »*) remplace les dizaines d'applications silotées par un **système d'exploitation réactif à 3 couches** piloté par des primitives d'interface atomiques pré-vérifiées diffusées sur un protocole binaire authentifié (**LCBP v0.1**) :

- **Layer A — The Master Deck**: Four persistent, high-clarity anchors (`Vault & Pay`, `Living Timeline`, `Execution Deck`, `Spatial Radar`).
- **Layer B — The Ephemeral Stack**: Context-driven floating Qelya cards synthesized in `< 250 ms` (or `< 20 ms` offline via Tier 0 Reflex), mutated live by voice (`COMPONENT_PATCH`), and dissolved cleanly upon completion (`CARD_CLOSE`).
- **Layer C — Multimodal Omni-Input & L’Œil**: Telegraphic text/voice intents (*« Dis Qelya… »*) and optical scene scanning (`Invoice`, `ForeignMenu`, `EventPoster`, `RetailProduct`) streaming progressive binary frames.

> Voir [`docs/BRAND_IDENTITY.md`](docs/BRAND_IDENTITY.md) pour la charte de marque **Qelya** (Concept A — carte pliée lumineuse `#3B82F6` → `#10B981` sur OLED `#0A0F1D`, screening juridique et signature acoustique).

---

## System Architecture

```text
┌────────────────────────────────────────────────────────────────────────────┐
│                       Clients (Post-App Renderers)                         │
│   apps/liquid-os-web (React + Vite + OLED CSS + TS LCBP Binary Decoder)    │
│   mobile/ios (SwiftUI + UniFFI)   │   mobile/android (Compose + UniFFI)    │
│   crates/liquid-wasm (wasm-bindgen Browser & Viral /card/:id Runtime)      │
└───────────────────┬────────────────────────────────────┬───────────────────┘
                    │ HTTP REST + Binary WS (/ws/lcbp)   │ Native QUIC (ALPN: lcbp/0.1)
                    ▼                                    ▼
┌────────────────────────────────────────────────────────────────────────────┐
│                   crates/liquid-gateway (Edge Gateway)                     │
│   Axum 0.8 REST + /ws/lcbp  │  Quinn 0.11 QUIC/TLS 1.3  │  Rate Limiter    │
└───────────────────┬──────────────────┬──────────────────┬──────────────────┘
                    │                  │                  │
                    ▼                  ▼                  ▼
┌─────────────────────────┐  ┌──────────────────┐  ┌─────────────────────────┐
│ crates/liquid-ai-router │  │ crates/liquid-   │  │ crates/liquid-ledger    │
│  Tier 0: Reflex (<20ms) │  │        core      │  │  SQLite WAL Double-Entry│
│  Tier 1: LSM + Ledger   │  │  3-Layer OS FSM  │  │  Zero-Drift Trial Bal.  │
│  Tier 2: L’Œil Vision   │  │  E2EE Memory DB  │  │  TX_CHALLENGE + Ed25519 │
│  Tier 3: Pluggable LLM  │  │  Voice Mutator   │  │  16x Idempotency Engine │
└────────────┬────────────┘  └──────────────────┘  │  Virtual Card Kill-Sw.  │
             │                                     └────────────┬────────────┘
             ▼                                                  │
┌─────────────────────────┐                        ┌────────────▼────────────┐
│crates/liquid-wasm-sandbox│                       │   crates/liquid-crypto  │
│  Wasmtime 29 Fuel Meter │                        │  Ed25519 Enclave Signer │
│  Ed25519 Signed LSM v1  │                        │  Server Attestation     │
│  Zero-Ambient Egress    │                        │  HKDF + ChaCha20 E2EE   │
└────────────┬────────────┘                        └─────────────────────────┘
             │
             ▼
┌────────────────────────────────────────────────────────────────────────────┐
│       Foundation Layer (#![no_std] + alloc, #![forbid(unsafe_code)])       │
│  crates/lcbp-protocol (LCBP v0.1 Wire + ChaCha20-Poly1305 AEAD + LEB128)   │
│  crates/liquid-primitives (OLED Tokens, 15 Primitives, Binary AST Codec)   │
└────────────────────────────────────────────────────────────────────────────┘
```

---

## Workspace Map (9 Rust Crates + Web + Mobile)

| Crate / App | Role & Guarantees |
| :--- | :--- |
| **`crates/lcbp-protocol`** | `#![no_std]` + `alloc` binary framing protocol (**LCBP v0.1**) with ChaCha20-Poly1305 AEAD, canonical LEB128 varint lengths, 256 KiB DoS ceiling, and stateful streaming decoder (`LcbpStreamDecoder`). |
| **`crates/liquid-primitives`** | `#![no_std]` + `alloc` canonical OLED design tokens (`#0A0F1D`, `#151D2F`, `#26324D`, `#3B82F6`, `#10B981`, `#F59E0B`), 15 pre-verified atomic UI primitives (`0x01..=0x0F`), cent-exact `SplitAllocator`, atomic `CardPatch`, `CardValidator`, and compact Binary AST codec. |
| **`crates/liquid-crypto`** | Zero-trust cryptography: domain-separated `PaymentChallengePayload` (`LIQUID_CARDS_OS_TX_V1`), `Ed25519SoftwareEnclave` (`ZeroizeOnDrop`), `ServerAttestor` (`LIQUID_CARDS_OS_SERVER_ATTEST_V1`), HKDF-SHA256 + ChaCha20-Poly1305 `ContextCipher` (E2EE), and LSM manifest signing. |
| **`crates/liquid-ledger`** | ACID SQLite WAL double-entry financial ledger guaranteeing zero global accounting drift (`sum(debits) == sum(credits)`), server-attested `TX_CHALLENGE`, Ed25519 payment verification with 0.8% merchant interchange, strict idempotency, subscription virtual card controls (`Active` / `Capped` / `Frozen`), and exact-amount single-use virtual cards. |
| **`crates/liquid-wasm-sandbox`** | Capability-based Wasmtime 29 runtime with deterministic fuel metering, linear memory ceilings, zero-ambient-authority egress checks (`env::check_egress_allowed`), Ed25519-signed Liquid Service Manifests (`LSM v1`), and 3 embedded WAT plugins (`bistro_express`, `transit_live`, `price_oracle`). |
| **`crates/liquid-core`** | Reactive 3-layer OS state machine (`MasterDeckState` + `EphemeralStackState`), encrypted SQLite personal memory graph, Tier 0 offline reflex classifier (`< 20 ms`), direct voice mutation engine (`mutate_card_voice`), and UniFFI native facade (`LiquidCoreHandle`). |
| **`crates/liquid-ai-router`** | 3-Tier Hybrid AI Router orchestrating Tier 0 Reflex, Tier 1 Wasmtime LSM + Ledger structuring (`< 250 ms`), Tier 2 L’Œil progressive LCBP Vision streaming (`Invoice`, `ForeignMenu`, `EventPoster`, `RetailProduct`), and pluggable Tier 3 `ExternalLlmProvider`. |
| **`crates/liquid-wasm`** | `wasm-bindgen` (`cdylib` + `rlib`) WebAssembly runtime for browsers and zero-install viral Web Cards (`/card/:id`): LCBP decoding, cent-exact split rebalancing, offline Tier 0 reflex, and Ed25519 signing. |
| **`crates/liquid-gateway`** | Dual-stack Edge Gateway serving **Native QUIC/LCBP v0.1** (`quinn` + `rustls` + `rcgen`, default UDP `:8443`) and **Axum 0.8 HTTP REST + Binary WebSocket `/ws/lcbp`** (default TCP `:8080`) with token-bucket rate limiting and live telemetry. |
| **`apps/liquid-os-web`** | Flagship Vite + React + TypeScript + Vanilla OLED CSS application implementing the full 3-layer **Qelya** experience, live binary LCBP v0.1 WebSocket parser, 800 ms hold-to-pay trigger with Web Audio haptics, L’Œil viewfinder, viral `/card/:id` route, and engineering Telemetry Inspector. |
| **`mobile/`** | Native SwiftUI (`mobile/ios/LiquidCardsOS`) and Jetpack Compose (`mobile/android/LiquidCardsOS`) **Qelya** clients built against the `liquid-core` UniFFI contract. |

---

## LCBP v0.1 Wire Protocol Specification

Every frame transmitted over **QUIC (`ALPN: lcbp/0.1`)**, **Binary WebSocket (`/ws/lcbp`)**, or REST hex envelopes adheres strictly to the **LCBP v0.1** binary layout:

```text
+-----------+-----------+-----------+-------------------+------------------------+--------------------+-------------------+
| Magic     | Version   | OpCode    | CardID            | PayloadLength          | Encrypted Payload  | AuthTag           |
| 1 byte    | 1 byte    | 1 byte    | 8 bytes (u64 BE)  | 1..4 bytes (uLEB128)   | N bytes (<=256KiB) | 16 bytes          |
| 0x4C ('L')| 0x01      | 0x01..05  | Big-Endian u64    | Canonical Varint       | ChaCha20 Ciphertext| Detached Poly1305 |
+-----------+-----------+-----------+-------------------+------------------------+--------------------+-------------------+
|<----------------------- Authenticated Associated Data (AAD) ------------------>|
```

- **OpCodes**:
  - `0x01` `CARD_INIT` — Full compact Binary AST `CardSchema` materialization
  - `0x02` `COMPONENT_PATCH` — Atomic `CardPatch` delta mutation (voice edits, Vision progressive updates)
  - `0x03` `ACTION_BIND` — Client intent / interactive action dispatch
  - `0x04` `TX_CHALLENGE` — Server-attested payment challenge envelope
  - `0x05` `CARD_CLOSE` — Card teardown / settlement dissolution frame
- **AEAD Construction**: `ChaCha20-Poly1305` with 12-byte nonce `card_id_be[0..8] || frame_seq_be[0..4]` and exact header bytes as AAD. Tampering with a single bit of header, length, ciphertext, or tag fails authentication immediately.

---

## Gateway REST, WebSocket & QUIC Endpoints

| Transport / Method | Endpoint | Description |
| :--- | :--- | :--- |
| `GET` | `/api/v1/health` | Gateway health, protocol version, double-entry trial balance status, and live metrics |
| `GET` | `/api/v1/bootstrap` | Session ChaCha20 key, registered Ed25519 enclave pubkey, E2EE preferences, Master Deck, LSM services |
| `POST` | `/api/v1/intent` | Routes telegraphic intents across Tier 0/1/3 and returns validated `CardSchema` + real LCBP v0.1 frame |
| `POST` | `/api/v1/mutate` | Applies direct voice mutations (`COMPONENT_PATCH`) to an active Ephemeral Card |
| `POST` | `/api/v1/vision` | Streams Tier 2 L’Œil progressive LCBP frames (`invoice`, `foreign_menu`, `event_poster`, `retail_product`) |
| `POST` | `/api/v1/pay/execute` | Enforces `>= 800 ms` hold duration, verifies Ed25519 signature over server-stored `TX_CHALLENGE`, settles double-entry ledger idempotently, and emits `0x05 CARD_CLOSE` |
| `POST` | `/api/v1/subscriptions/{id}/control` | Real-time virtual card kill-switch (`active`, `capped` + `limit_minor`, `frozen`) |
| `POST` | `/api/v1/virtual-cards/single-use` | Issues exact-amount single-use virtual card that auto-freezes on first authorization |
| `POST` | `/api/v1/timeline/action` | Interactive Living Timeline controls (`notify_contact`, `shift_15m`, `add_event`) |
| `POST` | `/api/v1/projects/{id}/toggle` | Toggles concrete micro-action completion in Execution Deck |
| `POST` / `GET` | `/api/v1/share`, `/api/v1/share/{id}` | Creates and retrieves viral zero-install shared Qelya Cards (`/card/:id`) |
| `GET` | `/api/v1/ledger/journal` | Inspects double-entry journal entries and zero-drift `TrialBalanceReport` |
| `WS` | `/ws/lcbp` | Binary WebSocket streaming real ChaCha20-Poly1305 LCBP v0.1 `ArrayBuffer` frames + telemetry JSON |
| `QUIC (UDP)` | `:8443` (`ALPN: lcbp/0.1`) | Native TLS 1.3 QUIC server streaming authenticated LCBP v0.1 binary frames |

---

## Quickstart

### 1. Run the Unified Rust Edge Gateway (REST + Binary WS + QUIC + Frontend SPA)

```bash
# Optional overrides: LIQUID_BIND_HOST=0.0.0.0 LIQUID_HTTP_PORT=8080 LIQUID_QUIC_PORT=8443 LIQUID_STATIC_DIR=./apps/liquid-os-web/dist
cargo run --release -p liquid-gateway
```

The gateway boots with a seeded double-entry SQLite ledger (`€1,842.50` checking / `€558.10` vault reserved / `€1,284.40` remaining-to-live, 5 recurring subscriptions), registered Ed25519 demo enclave, 3 Ed25519-signed Wasmtime LSM plugins, encrypted personal memory graph, and automatically serves the compiled `apps/liquid-os-web/dist` SPA (including deep links like `/card/:id`) on port `8080` alongside `/api/v1/*`, `/ws/lcbp`, and QUIC `:8443`.

### 2. Launch the Qelya Web Application

```bash
cd apps/liquid-os-web
npm install
npm run dev
```

Vite automatically proxies `/api` → `http://127.0.0.1:8080` and `/ws` → `ws://127.0.0.1:8080`.

---

## Verification & Test Commands

```bash
# Run the complete 9-crate Rust workspace test suite (unit, proptest, Wasmtime, Ed25519, HTTP, WS, QUIC)
cargo test --workspace

# Enforce zero Clippy warnings across all 9 crates and all targets
cargo clippy --workspace --all-targets -- -D warnings

# Verify #![no_std] foundation crates compile without std
cargo check -p lcbp-protocol --no-default-features
cargo check -p liquid-primitives --no-default-features

# Type-check and build the production web bundle
cd apps/liquid-os-web && npm run build
```
