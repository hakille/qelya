<div align="center">

# Qelya `v0.5.0`

**Your Personal Action & Payment OS — Built on a 12-Crate Rust Core, Binary `LCBP v0.1`, Zero-Trust Double-Entry Ledger, Wasmtime Capability Sandbox & Dual-Stack Edge Gateway.**

[![CI Pipeline](https://github.com/hakille/qelya/actions/workflows/ci.yml/badge.svg)](https://github.com/hakille/qelya/actions/workflows/ci.yml)
[![Download Android APK](https://img.shields.io/badge/Android%20APK-Qelya%20v0.5.0-10B981?style=flat&logo=android&logoColor=white)](https://github.com/hakille/qelya/releases/latest/download/Qelya-v0.5.0-android.apk)
[![Latest Release](https://img.shields.io/github/v/release/hakille/qelya?color=3B82F6&label=Release)](https://github.com/hakille/qelya/releases/latest)
[![Rust Core](https://img.shields.io/badge/Rust-12%20Crates%20%7C%20no__std%20Core-F59E0B?logo=rust&logoColor=white)](#workspace-map-12-rust-crates--web--mobile)
[![Protocol](https://img.shields.io/badge/Protocol-LCBP%20v0.1%20%7C%20QUIC%2FHTTP3-0A0F1D?labelColor=151D2F)](#lcbp-v01-binary-wire-protocol)

*« Dis Qelya… » / « Hey Qelya… »*

[Quick Start](#quick-start) · [Feature Matrix](#cross-platform-feature-matrix-v050) · [Architecture](#system-architecture) · [API Reference](#gateway-rest-websocket--quic-api-reference-v050) · [Production Deployment](#postgresql-16--multi-region-production-deployment) · [Brand System](docs/BRAND_IDENTITY.md)

</div>

---

## Why Qelya?

**Qelya** replaces dozens of fragmented, ad-heavy mobile apps with a **reactive 3-layer spatial operating system** rendered from pre-verified atomic UI primitives streamed over an authenticated binary wire protocol (**LCBP v0.1**):

1. **Layer A — The Master Deck**: Four persistent, high-clarity anchors synced with an ambient OLED aurora backdrop — **Argent** *(Vault & Pay, 3D Titanium Card, 7-day spending sparkline, instant subscription kill-switch)*, **Temps** *(Living Timeline)*, **Projets** *(Execution Deck)*, and **Autour** *(Spatial Radar)*.
2. **Layer B — The Ephemeral Stack**: Context-driven floating cards synthesized in `< 250 ms` (or `< 20 ms` offline via Tier 0 Reflex), mutated live by voice (`COMPONENT_PATCH`), persisted & shareable at `/card/:id`, and dissolved cleanly upon completion (`CARD_CLOSE`).
3. **Layer C — Multimodal Omni-Input & L'Œil**: Natural French/English text & voice intents (*« Dis Qelya… »*) and optical scene scanning (`Invoice`, `ForeignMenu`, `EventPoster`, `RetailProduct`) streaming progressive binary frames.

> Explore [`docs/BRAND_IDENTITY.md`](docs/BRAND_IDENTITY.md) for Qelya's visual identity (Concept A folded sapphire-to-emerald glass emblem `#3B82F6` → `#10B981` on OLED `#0A0F1D`), [`mobile/README.md`](mobile/README.md) for native Android & iOS clients, and [`infra/ARCHITECTURE.md`](infra/ARCHITECTURE.md) for multi-region sovereignty & zero-trust cryptography.

---

## Cross-Platform Feature Matrix (`v0.5.0`)

| Capability | Web OS (`React + Vite`) | Android (`Compose / SDK 35`) | iOS (`SwiftUI 17+`) |
| :--- | :---: | :---: | :---: |
| **3-Layer Spatial Shell + Dynamic Pillar OLED Aurora** | ✅ Mobile + VisionOS Dual-Pane | ✅ 120Hz `HorizontalPager` | ✅ Native SwiftUI Spring |
| **Concept A Qelya Mark + Bottom Scroll Edge Fade** | ✅ SVG `QelyaMark` | ✅ Compose `Canvas` + Adaptive Icon | ✅ `QelyaMarkView` `Path` |
| **Interactive 3D Titanium Card (Tilt / NFC / Reveal PAN & CVV)** | ✅ Pointer Tilt + Copy Toast | ✅ Gyroscope Parallax + Copy Toast | ✅ Tilt + Haptic Reveal |
| **7-Day Spending Sparkline & Category Breakdown** | ✅ Live SVG + Hover Tooltip | ✅ Native Compose `Canvas` | ✅ Native SwiftUI `Canvas` |
| **800 ms Hold-to-Pay + Ed25519 Cryptographic Receipt** | ✅ Web Audio + Ed25519 | ✅ `VibrationEffect` + StrongBox | ✅ `CoreHaptics` + Secure Enclave |
| **Live Weather (Open-Meteo) + Offline Fallback** | ✅ Any City + 5-Day | ✅ Any City + 5-Day | ✅ Any City + 5-Day |
| **Live Knowledge (Wikipedia FR REST) + Structured Facts** | ✅ Live Badge + Fact Grid | ✅ Live Badge + Thumbnail/Facts | ✅ Live Badge + Fact Grid |
| **Smart Math, Loan, Tip & Live ECB FX (`EUR/USD/GBP/CHF/JPY/XOF/CAD`)** | ✅ Live `/api/v1/fx/rates` | ✅ Live Frankfurter ECB | ✅ Live Frankfurter ECB |
| **5-Category Interactive Quiz + Score & Streak Tracking** | ✅ 5 Categories + Streak | ✅ 5 Categories + Streak | ✅ 5 Categories + Streak |
| **French Voice Dictation & L'Œil Optical Scanner** | ✅ Omni-Input + L'Œil | ✅ `RecognizerIntent` + CameraX | ✅ `SFSpeechRecognizer` + L'Œil |
| **Persistent State, Card History & Pinned Favorites** | ✅ `localStorage` + `/card/:id` | ✅ `QelyaLocalStore` + Share Sheet | ✅ `UserDefaults` + Favorites |
| **Proactive Sentinel, 4-Level Autonomy & Routines** | ✅ Full Governance + Undo | ✅ + Android Notifications | ✅ + Dynamic Island Live Activity |
| **Platform Superpowers** | ✅ `⌘K` Command Palette | ✅ Jetpack Glance Home Widgets | ✅ ActivityKit Live Activities |

---

## System Architecture

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│                        Clients (Post-App Renderers)                          │
│  apps/liquid-os-web (React 18 + Vite 6 + OLED CSS + TS LCBP Binary Decoder) │
│  mobile/android (Kotlin 2.0 + Compose + SDK 35)  │  mobile/ios (SwiftUI 17+) │
│  crates/liquid-wasm (wasm-bindgen Browser & Viral /card/:id Runtime)         │
└─────────────────────┬───────────────────────────────────┬────────────────────┘
                      │ HTTPS REST + Binary WS (/ws/lcbp) │ Native QUIC (ALPN: lcbp/0.1)
                      ▼                                   ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│                 crates/liquid-gateway (Dual-Stack Edge Gateway)              │
│  Axum 0.8 REST + /ws/lcbp │ Quinn 0.11 QUIC/TLS 1.3 │ Security Headers      │
│  Sliding-Window Rate Limit│ Prometheus /api/v1/metrics │ QelyaStore Trait   │
└───────┬─────────────────────┬─────────────────────┬──────────────────┬───────┘
        │                     │                     │                  │
        ▼                     ▼                     ▼                  ▼
┌───────────────────┐ ┌───────────────────┐ ┌──────────────────┐ ┌─────────────┐
│ liquid-ai-router  │ │   liquid-core     │ │  liquid-ledger   │ │ liquid-auth │
│ Tier 0: Reflex    │ │ 3-Layer OS FSM    │ │ Double-Entry WAL │ │ Passkeys    │
│ Tier 1: LSM+Live  │ │ E2EE Memory Graph │ │ Zero-Drift Trial │ │ Argon2id    │
│ Tier 2: L'Œil     │ │ Voice Mutator     │ │ Ed25519 Receipts │ │ JWT + RFC   │
│ Open-Meteo/Wiki/FX│ │ UniFFI Facade     │ │ Kill-Switch Card │ │ 9700 Reuse  │
└─────────┬─────────┘ └───────────────────┘ └────────┬─────────┘ └─────────────┘
          │                                          │
          ▼                                          ▼
┌───────────────────────────┐   ┌───────────────────────────┐   ┌──────────────┐
│   liquid-wasm-sandbox     │   │      liquid-crypto        │   │  liquid-mcp  │
│ Wasmtime 29 Fuel Meter    │   │ Ed25519 Enclave (Zeroize) │   │  + proactive │
│ Signed LSM v1 + 3 Plugins │   │ HKDF + ChaCha20 E2EE      │   │ 4-Lv Autonomy│
└─────────────┬─────────────┘   └───────────────────────────┘   └──────────────┘
              ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│         Foundation Layer (#![no_std] + alloc, #![forbid(unsafe_code)])       │
│   crates/lcbp-protocol (LCBP v0.1 Wire + ChaCha20-Poly1305 AEAD + LEB128)    │
│   crates/liquid-primitives (OLED Tokens, 21+ Primitives, Binary AST Codec)   │
└──────────────────────────────────────────────────────────────────────────────┘
```

---

## Workspace Map (12 Rust Crates + Web + Mobile)

| Crate / App | Role & Guarantees |
| :--- | :--- |
| **`crates/lcbp-protocol`** | `#![no_std]` + `alloc` binary framing protocol (**LCBP v0.1**) with ChaCha20-Poly1305 AEAD, canonical LEB128 varint lengths, 256 KiB DoS ceiling, and stateful `LcbpStreamDecoder`. |
| **`crates/liquid-primitives`** | `#![no_std]` + `alloc` OLED design tokens, 21+ pre-verified atomic UI primitives (`0x01..=0x17`, including `CalculatorCard`, `QuizCard`, `KnowledgeCard`, `WeatherCard`, `PermissionGateCard`), cent-exact `SplitAllocator`, `CardPatch`, and compact Binary AST codec. |
| **`crates/liquid-crypto`** | Zero-trust cryptography: domain-separated `PaymentChallengePayload` (`LIQUID_CARDS_OS_TX_V1`), `Ed25519SoftwareEnclave` (`ZeroizeOnDrop`), `ServerAttestor`, HKDF-SHA256 + ChaCha20-Poly1305 `ContextCipher` (E2EE), and LSM manifest signing. |
| **`crates/liquid-ledger`** | ACID SQLite WAL double-entry financial ledger guaranteeing zero global drift (`sum(debits) == sum(credits)`), Ed25519-signed transfers & receipts, strict idempotency, subscription virtual card kill-switch (`Active` / `Capped` / `Frozen`), and single-use virtual cards. |
| **`crates/liquid-wasm-sandbox`** | Capability-based Wasmtime 29 runtime with deterministic fuel metering, linear memory ceilings, zero-ambient egress checks, Ed25519-signed `LSM v1` manifests, and embedded WAT plugins (`bistro_express`, `transit_live`, `price_oracle`). |
| **`crates/liquid-auth`** | Zero-trust identity: WebAuthn/FIDO2 Passkeys, Argon2id password hashing, 15-minute JWTs, RFC 9700 rotating refresh token family reuse detection, and regional residency controls. |
| **`crates/liquid-mcp`** | Declarative Model Context Protocol hub with per-tool capability grants, hourly rate caps, and typed A2UI 1.0 schema enforcement (zero untrusted HTML iframes). |
| **`crates/liquid-proactive`** | Meta Muse-inspired Proactive Sentinel engine: background goals, urgent insight pulses, 4-level AI autonomy governance (`0..3`), Point-of-Consequence permission gates, and reversible audit undo. |
| **`crates/liquid-core`** | Reactive 3-layer OS state machine (`MasterDeckState` + `EphemeralStackState`), encrypted SQLite personal memory graph, Tier 0 offline reflex (`< 20 ms`), voice mutator, and UniFFI native facade (`liquid_core.udl`). |
| **`crates/liquid-ai-router`** | Hybrid AI Router combining Tier 0 Reflex, Tier 1 Wasmtime LSM + Live Connectors (Open-Meteo Weather, Wikipedia FR, Frankfurter ECB FX, safe math/loan/tip evaluator with 3 s timeout & offline fallback), Tier 2 L'Œil Vision streaming, and pluggable Tier 3 LLM providers. |
| **`crates/liquid-wasm`** | `wasm-bindgen` (`cdylib` + `rlib`) WebAssembly runtime for browsers and zero-install viral `/card/:id` hydration. |
| **`crates/liquid-gateway`** | Dual-stack Edge Gateway serving **Native QUIC/LCBP v0.1** (`UDP :8443`), **Axum 0.8 REST + Binary WS `/ws/lcbp`** (`TCP :8080`), Prometheus `/api/v1/metrics`, security headers, sliding-window rate limiting, and pluggable `QelyaStore` (`InMemoryQelyaStore` + `DATABASE_URL` PostgreSQL hook). |
| **`apps/liquid-os-web`** | Flagship React 18 + Vite 6 + TypeScript OLED Web OS (Mobile + VisionOS Dual-Pane Panoramic Desktop, `⌘K` Command Palette, 7-day SVG Sparkline, `/card/:id` shareable cards). |
| **`mobile/`** | Native Android (`mobile/android/LiquidCardsOS`, Kotlin 2.0 / Jetpack Compose / SDK 35) and iOS (`mobile/ios/LiquidCardsOS`, SwiftUI 17+) clients. |

---

## LCBP v0.1 Binary Wire Protocol

Every frame transmitted over **QUIC (`ALPN: lcbp/0.1`)**, **Binary WebSocket (`/ws/lcbp`)**, or REST envelopes adheres strictly to the **LCBP v0.1** wire layout:

```text
+-----------+-----------+-----------+-------------------+------------------------+--------------------+-------------------+
| Magic     | Version   | OpCode    | CardID            | PayloadLength          | Encrypted Payload  | AuthTag           |
| 1 byte    | 1 byte    | 1 byte    | 8 bytes (u64 BE)  | 1..4 bytes (uLEB128)   | N bytes (<=256KiB) | 16 bytes          |
| 0x4C ('L')| 0x01      | 0x01..05  | Big-Endian u64    | Canonical Varint       | ChaCha20 Ciphertext| Detached Poly1305 |
+-----------+-----------+-----------+-------------------+------------------------+--------------------+-------------------+
|<----------------------- Authenticated Associated Data (AAD) ------------------>|
```

- **OpCodes**: `0x01 CARD_INIT` · `0x02 COMPONENT_PATCH` · `0x03 ACTION_BIND` · `0x04 TX_CHALLENGE` · `0x05 CARD_CLOSE`
- **AEAD**: `ChaCha20-Poly1305` with 12-byte nonce `card_id_be[0..8] || frame_seq_be[0..4]` and the exact header bytes as AAD. Any single-bit tamper fails authentication immediately.

---

## Gateway REST, WebSocket & QUIC API Reference (`v0.5.0`)

Every HTTP response is hardened with `X-Content-Type-Options: nosniff`, `Referrer-Policy: strict-origin-when-cross-origin`, `Permissions-Policy`, and per-client sliding-window `X-RateLimit-Remaining` headers.

### Observability, Analytics & Live Data (`v0.5.0`)

| Method | Endpoint | Description |
| :--- | :--- | :--- |
| `GET` | `/api/v1/health` | Service health (`version: "0.5.0"`), `uptime_seconds`, `active_sessions`, `active_ws_connections`, `storage_backend`, `ledger_balanced`, subsystem statuses (`ledger`, `auth`, `ai_router`, `mcp_hub`, `proactive`, `storage`), and latency/frame telemetry |
| `GET` | `/api/v1/metrics` | Prometheus text exposition (`text/plain; version=0.0.4`): `requests_total`, `active_ws_connections`, `cards_generated_total`, `ledger_transfers_total`, `proactive_routines_executed` |
| `POST` | `/api/v1/ledger/transfer` | Validates double-entry transfer (`recipient_name`, `amount_minor`, `currency?`, `memo?`, `category?`, `idempotency_key?`), settles ledger atomically, signs Ed25519 receipt (`receipt_hash`, `signature_hex`, `device_pubkey_hex`), and returns `journal_entry_id`, updated `balances`, and `master_deck` |
| `GET` | `/api/v1/analytics/spending` | 7-day spending `daily_series`, `categories` breakdown with OLED color tokens, `total_7d_minor`, `daily_average_minor`, active/frozen subscription totals, and `remaining_to_live_minor` |
| `GET` | `/api/v1/cards` | Lists persisted generated cards in the gateway ring buffer |
| `POST` / `GET` | `/api/v1/cards`, `/api/v1/cards/{id}` | Persists and retrieves shareable cards (`crd_*` or numeric `card_id`) returning `{ id, share_url, source, pinned, created_at, card }` to hydrate `/card/:id` links |
| `GET` | `/api/v1/fx/rates` | Live ECB FX rates via Frankfurter (`EUR`, `USD`, `GBP`, `CHF`, `JPY`, `XOF`, `CAD`) with `live` indicator and automatic offline fallback |

### Core OS, Payments, Vision, Identity & Governance

| Transport / Method | Endpoint | Description |
| :--- | :--- | :--- |
| `GET` | `/api/v1/bootstrap` | Session ChaCha20 key, registered Ed25519 pubkey, E2EE preferences, Master Deck, and LSM services |
| `POST` | `/api/v1/intent` | Routes intents across Tier 0/1/3 (including live Open-Meteo, Wikipedia FR, FX & math) and returns `CardSchema` + LCBP v0.1 frame |
| `POST` | `/api/v1/mutate` | Applies direct voice mutations (`COMPONENT_PATCH`) to an active Ephemeral Card |
| `POST` | `/api/v1/vision` | Streams Tier 2 L'Œil progressive LCBP frames (`invoice`, `foreign_menu`, `event_poster`, `retail_product`) |
| `POST` | `/api/v1/pay/execute` | Enforces `>= 800 ms` hold, verifies Ed25519 signature over `TX_CHALLENGE`, settles double-entry ledger idempotently, and emits `0x05 CARD_CLOSE` |
| `POST` | `/api/v1/pay/p2p` | Issues a zero-trust P2P payment challenge envelope |
| `POST` | `/api/v1/subscriptions/{id}/control` | Real-time virtual card kill-switch (`active`, `capped` + `limit_minor`, `frozen`) |
| `POST` | `/api/v1/virtual-cards/single-use` | Issues an exact-amount single-use virtual card that auto-burns on first authorization |
| `GET` | `/api/v1/ledger/journal` | Inspects double-entry journal entries and zero-drift `TrialBalanceReport` |
| `POST` | `/api/v1/timeline/action`, `/api/v1/projects/add`, `/api/v1/projects/{id}/toggle` | Master Deck timeline & project mutations |
| `GET` / `POST` | `/api/v1/auth/{status,login,register,passkey/login,passkey/register,logout,region}` | Passkey/Argon2id authentication, session revocation & regional residency |
| `GET` / `POST` | `/api/v1/mcp/{servers,toggle,register,call}` | MCP server registry, capability toggles & typed tool execution |
| `GET` / `POST` | `/api/v1/proactive/*`, `/api/v1/autonomy/*`, `/api/v1/routines/*` | Proactive Sentinel pulses, 4-level autonomy policies, permission gates, audit undo & scheduled routines |
| `WS` | `/ws/lcbp` | Multiplexed binary WebSocket streaming ChaCha20-Poly1305 LCBP v0.1 frames + RPC |
| `QUIC (UDP)` | `:8443` (`ALPN: lcbp/0.1`) | Native TLS 1.3 QUIC server streaming authenticated LCBP v0.1 binary frames |

---

## Quick Start

### 1. Run the Unified Rust Edge Gateway (REST + Binary WS + QUIC + Web OS SPA)

```bash
# Optional env vars: LIQUID_BIND_HOST=0.0.0.0 LIQUID_HTTP_PORT=8080 LIQUID_QUIC_PORT=8443 DATABASE_URL=postgres://...
cargo run --release -p liquid-gateway
```

Boots with a zero-drift double-entry ledger, Ed25519 enclave, 3 signed Wasmtime LSM plugins, Prometheus `/api/v1/metrics`, and serves `apps/liquid-os-web/dist` (including `/card/:id`) on `:8080` alongside `/ws/lcbp` and QUIC `:8443`.

### 2. Develop the Flagship Web OS (`apps/liquid-os-web`)

```bash
cd apps/liquid-os-web
npm ci
npm run dev   # Proxies /api and /ws -> http://127.0.0.1:8080
```

### 3. Install or Build Qelya Android (`v0.5.0`)

- **Direct Install**: Download [`Qelya-v0.5.0-android.apk`](https://github.com/hakille/qelya/releases/latest/download/Qelya-v0.5.0-android.apk) from GitHub Releases (Android 10+ / API 29+, standalone ready with live Open-Meteo, Wikipedia FR & ECB FX).
- **Build from Source** (JDK 21 + Android SDK 35 + Gradle 8.8):
  ```bash
  cd mobile/android/LiquidCardsOS
  gradle testDebugUnitTest assembleDebug --no-daemon
  ```

### 4. Launch Full Production-Parity Local Stack (PostgreSQL 16 + Redis 7 + Gateway)

```bash
docker compose -f infra/docker-compose.yml up --build
curl -fsS http://127.0.0.1:8080/api/v1/health | jq
curl -fsS http://127.0.0.1:8080/api/v1/metrics
```

---

## PostgreSQL 16 & Multi-Region Production Deployment

Qelya is engineered for **Active-Active Multi-Region Data Residency** so user PII, passkeys, and double-entry journals remain cell-pinned inside their legal jurisdiction (see [`infra/ARCHITECTURE.md`](infra/ARCHITECTURE.md)):

| Sovereign Cell (`data_region`) | Cloud Region | Compliance | Default Currency |
| :--- | :--- | :--- | :---: |
| `eu-west-paris` | `eu-west-3` (Paris) | **GDPR / PSD2 / ACPR** | `EUR` |
| `us-east-virginia` | `us-east-1` (N. Virginia) | **CCPA / SOC 2 Type II** | `USD` |
| `ap-northeast-tokyo` | `ap-northeast-1` (Tokyo) | **APPI / MAS** | `JPY` |
| `af-west-dakar` | `af-south-1` / Dakar PoP | **CEDEAO / CDP / UEMOA** | `XOF` |

- **PostgreSQL 16 Migrations (`infra/migrations/0001..0005`)**: Native RFC 9562 `uuid_generate_v7()`, strict `FORCE ROW LEVEL SECURITY` (`app.current_user_id` + `app.current_region`, PgBouncer transaction-mode safe), immutable audit logs, and a deferred constraint trigger (`verify_journal_entry_balanced()`) enforcing `SUM(debit_minor) = SUM(credit_minor)` on every `COMMIT`.
- **Kubernetes (`infra/k8s/deployment.yaml`)**: Hardened `qelya` namespace (`pod-security: restricted`, non-root UID `10001`, read-only rootfs), startup/readiness/liveness probes on `/api/v1/health`, Prometheus scraping on `/api/v1/metrics`, dual TCP/UDP `LoadBalancer` services, `PodDisruptionBudget` (`minAvailable: 2`), and `HorizontalPodAutoscaler` (`3..50` replicas).
  ```bash
  kubectl apply -f infra/k8s/deployment.yaml
  ```
- **Terraform (`infra/terraform/main.tf`)**: Provisions per-region KMS keys, Aurora PostgreSQL 16 clusters (`qelya_os`), and AWS Global Accelerator dual-stack Anycast QUIC HTTP/3 (UDP `:443`) + HTTPS/WSS (TCP `:443`).
  ```bash
  cd infra/terraform && terraform init && terraform plan
  ```
- **CI/CD Automation (`.github/workflows/`)**:
  - [`ci.yml`](.github/workflows/ci.yml): Parallel `rust-core` (tests + strict Clippy + `#![no_std]` checks), `web-os` (Node 22 + `npm ci` + `npm run build`), and `android-app` (JDK 21 + SDK 35 + Gradle 8.8 unit tests + APK build & upload).
  - [`release-android.yml`](.github/workflows/release-android.yml): On `v*` tag push (or manual dispatch), tests, builds & signs `Qelya-<tag>-android.apk`, verifies with `apksigner` & `aapt2`, generates `.sha256`, and publishes directly to GitHub Releases.

---

## Verification & Quality Gates

```bash
# 1. Full 12-crate Rust workspace test suite (unit, proptest, Wasmtime, Ed25519, HTTP, WS, QUIC)
cargo test --workspace

# 2. Enforce zero Clippy warnings across all 12 crates and targets
cargo clippy --workspace --all-targets -- -D warnings

# 3. Verify #![no_std] foundation crates compile cleanly without std
cargo check -p lcbp-protocol --no-default-features
cargo check -p liquid-primitives --no-default-features

# 4. Type-check & build flagship Web OS bundle
cd apps/liquid-os-web && npm run build

# 5. Run Android unit tests & assemble signed APK
cd mobile/android/LiquidCardsOS && gradle testDebugUnitTest assembleDebug --no-daemon
```
