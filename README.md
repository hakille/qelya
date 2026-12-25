<div align="center">

# Qelya `v0.7.0`

**Zero-Chrome Pure Intent OS + Living Intelligence — Built on a 12-Crate Rust Core, Binary `LCBP v0.1`, SSE Streaming, Optional Multi-Provider LLM Driver, Zero-Trust Double-Entry Ledger, Wasmtime Sandbox & Dual-Stack Edge Gateway.**

[![CI Pipeline](https://github.com/hakille/qelya/actions/workflows/ci.yml/badge.svg)](https://github.com/hakille/qelya/actions/workflows/ci.yml)
[![Download Android APK](https://img.shields.io/badge/Android%20APK-Qelya%20v0.7.0-10B981?style=flat&logo=android&logoColor=white)](https://github.com/hakille/qelya/releases/latest/download/Qelya-v0.7.0-android.apk)
[![Latest Release](https://img.shields.io/github/v/release/hakille/qelya?color=3B82F6&label=Release)](https://github.com/hakille/qelya/releases/latest)
[![Rust Core](https://img.shields.io/badge/Rust-12%20Crates%20%7C%20no__std%20Core-F59E0B?logo=rust&logoColor=white)](#workspace-map-12-rust-crates--web--mobile)
[![Protocol](https://img.shields.io/badge/Protocol-LCBP%20v0.1%20%7C%20QUIC%2FHTTP3%20%7C%20SSE-0A0F1D?labelColor=151D2F)](#lcbp-v01-binary-wire-protocol)

*« Dis Qelya… » / « Hey Qelya… »*

[Pure Intent Canvas](#the-zero-chrome-pure-intent-canvas) · [Feature Matrix](#cross-platform-feature-matrix-v070) · [LLM & SSE](#optional-real-llm-activation--sse-streaming) · [API Reference](#gateway-rest-sse-websocket--quic-api-reference-v070) · [Quick Start](#quick-start) · [Production](#postgresql-16--multi-region-production-deployment) · [Brand System](docs/BRAND_IDENTITY.md)

</div>

---

## The Zero-Chrome Pure Intent Canvas

**Qelya v0.7.0** eliminates app grids, tab bars, notification badges, and modal onboarding in favor of a **Zero-Chrome Pure Intent Canvas**:

1. **Resting State — Pure OLED Serenity & The Living Orb**: At launch, Qelya opens on an uncluttered `#0A0F1D` canvas with only the **Qelya** mark top-left, a breathing **Living Orb** (`QelyaLivingOrb`) centered on screen, and a single floating glass **Omni-Input Capsule** (`[L'Œil]` · *« Dis Qelya… »* · `[Mic / ↑]`) at the bottom — zero top-right icons, zero pillar tabs, zero bottom suggestion chips, zero onboarding modals.
2. **Instant On-Demand UI Materialization**: Speak, type, or scan with **L'Œil**, and the Living Orb pulses with real-time synthesis stages (*« Analyse de votre intention… »* → *« Données en direct… »* → *« Composition de l'interface… »*) before morphing smoothly into the exact interactive surface needed:
   - **Weather** *(Open-Meteo live 5-day forecast for any city)*
   - **Bank & 3D Titanium Card** *(zero-trust vault, 7-day spending sparkline, subscription kill-switch, 800 ms Hold-to-Pay + Ed25519 receipt)*
   - **Timer / Pomodoro / Stopwatch** *(glowing radial progress ring, presets, live countdown/chrono, completion chime/haptics)*
   - **Live Markets** *(CoinGecko live BTC, ETH, SOL & Gold/XAU with 24h badges, sparklines & `EUR / USD` toggle)*
   - **Smart Notes** *(instant capture via `« note : acheter du café »`, check-off, pin & persistent vault)*
   - **Agenda (`Temps`)** · **Projects (`Projets`)** · **Nearby (`Autour`)**
   - **Wikipedia Knowledge** *(live Wikipedia FR REST summaries + structured fact grids)*
   - **World News** *(live Franceinfo RSS headlines & editorial digests)*
   - **Translator** *(live French ↔ EN/ES/DE/IT/JA/AR translation with phonetic hints)*
   - **Travel Itineraries** *(multi-day destination timeline + live destination weather + budget)*
   - **Interactive Recipes** *(ingredients checklist, prep/cook times & step-by-step instructions)*
   - **5-Category Interactive Quiz** & **Smart Finance/FX Calculator** *(live Frankfurter ECB rates)*
3. **Contextual Follow-Ups & Effortless Dissolve**: Follow up naturally on whatever is materialized (*« et à Lyon ? »* on Weather, *« ajoute 2 min »* or *« pause »* on Timer, *« en USD »* on Markets, *« gèle Netflix »* on Bank, *« ajoute acheter du pain »* on Notes), compare side-by-side on desktop (*« compare météo Paris et Tokyo »*), or say *« efface »* / tap `✕` to dissolve cleanly back to the Living Orb.

> Explore [`docs/BRAND_IDENTITY.md`](docs/BRAND_IDENTITY.md) for Qelya's OLED visual identity (Concept A folded glass mark `#3B82F6` → `#10B981` + Concept B Living Orb on `#0A0F1D`), [`mobile/README.md`](mobile/README.md) for native Android & iOS clients, and [`infra/ARCHITECTURE.md`](infra/ARCHITECTURE.md) for multi-region sovereignty & zero-trust security.

---

## Cross-Platform Feature Matrix (`v0.7.0`)

| Capability | Web OS (`React + Vite`) | Android (`Compose / SDK 35`) | iOS (`SwiftUI 17+`) |
| :--- | :---: | :---: | :---: |
| **Zero-Chrome Pure Intent Launch (`Empty` + `QelyaLivingOrb`)** | ✅ + Side-by-Side Split | ✅ 120Hz Spring + Ripple | ✅ Native SwiftUI Spring |
| **Progressive Live Stage Feedback (SSE / Live Fetch)** | ✅ `POST /api/v1/stream/intent` | ✅ Live Orb Stage Orbit | ✅ Live Orb Stage Orbit |
| **Bank & 3D Titanium Card + 7-Day Sparkline + 800 ms Hold-to-Pay** | ✅ Tilt + Ed25519 | ✅ Gyroscope + StrongBox | ✅ Tilt + Secure Enclave |
| **Interactive Timer / Pomodoro / Stopwatch Surface** | ✅ Glowing SVG Ring + Chime | ✅ Compose `Canvas` + Haptics | ✅ `Circle().trim` + CoreHaptics |
| **Live Crypto & Markets (`BTC / ETH / SOL / XAU`, `EUR/USD`)** | ✅ `/api/v1/markets` + SVG | ✅ CoinGecko Live + `Canvas` | ✅ CoinGecko Live + `Canvas` |
| **Persistent Smart Notes (`« note : ... »` Instant Capture)** | ✅ `localStorage` + `/api/v1/notes` | ✅ `QelyaLocalStore` JSON | ✅ `QelyaLocalStore` JSON |
| **Live Weather (Open-Meteo) + Wikipedia FR + ECB FX** | ✅ Live + Offline Fallback | ✅ Live + Offline Fallback | ✅ Live + Offline Fallback |
| **Live News (Franceinfo RSS), Translator, Travel & Recipes** | ✅ Full Rich Cards | ✅ Live RSS / MyMemory + Cards | ✅ Live RSS / MyMemory + Cards |
| **Contextual Follow-Ups (`et à Lyon ?`, `ajoute 2 min`, `en USD`)** | ✅ Active Surface Context | ✅ Active Surface Context | ✅ Active Surface Context |
| **5-Category Interactive Quiz + Smart Math/Loan/Tip Calculator** | ✅ Score & Streak | ✅ Score & Streak | ✅ Score & Streak |
| **French Voice Dictation & L'Œil Optical Scanner** | ✅ Omni-Input + L'Œil | ✅ `RecognizerIntent` + CameraX | ✅ `SFSpeechRecognizer` + L'Œil |
| **Platform Superpowers** | ✅ `⌘K` + `/card/:id` Share | ✅ Glance Home Widgets | ✅ Dynamic Island Live Activity |

---

## Optional Real LLM Activation & SSE Streaming

Qelya runs **100% standalone with zero API keys** via its deterministic Rust AI Router, Wasmtime LSM sandbox, and direct public live connectors (Open-Meteo, Wikipedia FR, Frankfurter ECB, CoinGecko, Franceinfo RSS). To unlock **real generative LLM UI synthesis** via Qelya's `#![forbid(unsafe_code)]` Rustls 0.23 driver (`crates/liquid-ai-router/src/llm.rs`), set either provider key:

```bash
# Option A — Google Gemini (structured JSON -> validated CardSchema)
export GEMINI_API_KEY="AIza..."
export QELYA_LLM_MODEL="gemini-2.5-flash"   # Optional model override

# Option B — OpenAI or OpenAI-compatible endpoint (Ollama, vLLM, Groq, OpenRouter, etc.)
export OPENAI_API_KEY="sk-..."
export OPENAI_BASE_URL="https://api.openai.com/v1"  # Optional custom base URL
export QELYA_LLM_MODEL="gpt-4o-mini"                # Optional model override

# Force 100% deterministic offline local engine (also automatic in cargo test)
export QELYA_OFFLINE=1
```

- **Strict Safety & Schema Validation**: Every LLM response is parsed and validated into Qelya's typed `CardSchema` (verifying atomic primitive types, clamping string lengths, stripping unknown/unsafe fields — zero raw HTML/JS iframes). If no key is set or the upstream provider times out (`5 s`), Qelya falls back instantaneously to the local deterministic engine.
- **Health Introspection**: `GET /api/v1/health` reports `"llm_provider": "gemini" | "openai" | "local_engine"`.
- **Real-Time SSE Streaming (`POST /api/v1/stream/intent`)**: Streams 4 progressive `text/event-stream` JSON events so clients animate the Living Orb through each synthesis stage before materializing the final surface:
  1. `event: understanding` → `{"stage":"understanding","label":"Analyse de votre intention…","progress_pct":20}`
  2. `event: live_data` → `{"stage":"live_data","label":"Données en direct…","progress_pct":55}`
  3. `event: composing` → `{"stage":"composing","label":"Composition de l'interface…","progress_pct":85}`
  4. `event: ready` → `{"stage":"ready","label":"Prêt","progress_pct":100,"response": <IntentResponse>}`

---

## System Architecture

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│                 Clients (Zero-Chrome Pure Intent Renderers)                  │
│  apps/liquid-os-web (React 18 + Vite 6 + SSE Client + TS LCBP Decoder)       │
│  mobile/android (Kotlin 2.0 + Compose + SDK 35)  │  mobile/ios (SwiftUI 17+) │
│  crates/liquid-wasm (wasm-bindgen Browser & Viral /card/:id Runtime)         │
└─────────────────────┬───────────────────────────────────┬────────────────────┘
                      │ HTTPS REST + SSE + WS (/ws/lcbp)  │ Native QUIC (ALPN: lcbp/0.1)
                      ▼                                   ▼
┌──────────────────────────────────────────────────────────────────────────────┐
│                 crates/liquid-gateway (Dual-Stack Edge Gateway)              │
│  Axum 0.8 REST/SSE/WS │ Quinn 0.11 QUIC/TLS 1.3 │ Security & Rate Limits     │
│  Prometheus /api/v1/metrics │ QelyaStore (Cards, Notes, Sessions, Ledger)    │
└───────┬─────────────────────┬─────────────────────┬──────────────────┬───────┘
        │                     │                     │                  │
        ▼                     ▼                     ▼                  ▼
┌───────────────────┐ ┌───────────────────┐ ┌──────────────────┐ ┌─────────────┐
│ liquid-ai-router  │ │   liquid-core     │ │  liquid-ledger   │ │ liquid-auth │
│ Tier 0: Reflex    │ │ Intent OS FSM     │ │ Double-Entry WAL │ │ Passkeys    │
│ Tier 1: LSM+Live  │ │ E2EE Memory Graph │ │ Zero-Drift Trial │ │ Argon2id    │
│ Tier 2: L'Œil     │ │ Voice Mutator     │ │ Ed25519 Receipts │ │ JWT + RFC   │
│ Tier 3: Gemini/   │ │ UniFFI Facade     │ │ Kill-Switch Card │ │ 9700 Reuse  │
│  OpenAI Rustls LLM│ └───────────────────┘ └────────┬─────────┘ └─────────────┘
└─────────┬─────────┘                                │
          ▼                                          ▼
┌───────────────────────────┐   ┌───────────────────────────┐   ┌──────────────┐
│   liquid-wasm-sandbox     │   │      liquid-crypto        │   │  liquid-mcp  │
│ Wasmtime 29 Fuel Meter    │   │ Ed25519 Enclave (Zeroize) │   │ Live Feeds + │
│ Signed LSM v1 + 3 Plugins │   │ HKDF + ChaCha20 E2EE      │   │  proactive   │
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
| **`crates/liquid-mcp`** | Declarative Model Context Protocol hub with per-tool capability grants, hourly rate caps, typed A2UI 1.0 enforcement, and live Rustls connectors (`fetch_live_markets` via CoinGecko, `fetch_live_news` via Franceinfo RSS, Open-Meteo, Wikipedia FR, Frankfurter ECB) with TTL caches & deterministic offline fallbacks. |
| **`crates/liquid-proactive`** | Meta Muse-inspired Proactive Sentinel engine: background goals, urgent insight pulses, 4-level AI autonomy governance (`0..3`), Point-of-Consequence permission gates, and reversible audit undo. |
| **`crates/liquid-core`** | Reactive Intent OS state machine, encrypted SQLite personal memory graph, Tier 0 offline reflex (`< 20 ms`), voice mutator, and UniFFI native facade (`liquid_core.udl`). |
| **`crates/liquid-ai-router`** | Hybrid AI Router combining Tier 0 Reflex, Tier 1 Wasmtime LSM + Live Connectors + Rich Templates (News, Translator, Travel Itinerary, Recipe, Weather, Wikipedia, FX/Math, Quiz), Tier 2 L'Œil Vision streaming, `surface_directive` (`bank`, `timeline`, `projects`, `nearby`, `timer`, `markets`, `notes`, `clear`) + `surface_meta`, and optional Tier 3 Gemini/OpenAI Rustls LLM driver (`llm.rs`). |
| **`crates/liquid-wasm`** | `wasm-bindgen` (`cdylib` + `rlib`) WebAssembly runtime for browsers and zero-install viral `/card/:id` hydration. |
| **`crates/liquid-gateway`** | Dual-stack Edge Gateway serving **Native QUIC/LCBP v0.1** (`UDP :8443`), **Axum 0.8 REST + SSE `/api/v1/stream/intent` + Binary WS `/ws/lcbp`** (`TCP :8080`), Prometheus `/api/v1/metrics`, security headers, sliding-window rate limiting, and `QelyaStore` (cards, persistent notes, sessions, PostgreSQL `DATABASE_URL` hook). |
| **`apps/liquid-os-web`** | Flagship Zero-Chrome React 18 + Vite 6 + TypeScript OLED Web OS (Living Orb, SSE progressive stages, Timer/Markets/Notes/Bank/Weather/News/Translator/Travel/Recipe surfaces, desktop side-by-side split, `⌘K` palette, `/card/:id`). |
| **`mobile/`** | Native Zero-Chrome Android (`mobile/android/LiquidCardsOS`, Kotlin 2.0 / Compose / SDK 35, `v0.7.0`) and iOS (`mobile/ios/LiquidCardsOS`, SwiftUI 17+, `v0.7.0`) clients. |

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

## Gateway REST, SSE, WebSocket & QUIC API Reference (`v0.7.0`)

Every HTTP response is hardened with `X-Content-Type-Options: nosniff`, `Referrer-Policy: strict-origin-when-cross-origin`, `Permissions-Policy`, and per-client sliding-window `X-RateLimit-Remaining` headers.

### Living Intelligence, SSE Streaming, Live Feeds & Notes (`v0.7.0`)

| Method | Endpoint | Description |
| :--- | :--- | :--- |
| `GET` | `/api/v1/health` | Service health (`version: "0.7.0"`), `llm_provider` (`"gemini"` \| `"openai"` \| `"local_engine"`), `uptime_seconds`, `active_sessions`, `active_ws_connections`, `storage_backend`, `ledger_balanced`, subsystem statuses, and latency telemetry |
| `POST` | `/api/v1/stream/intent` | **SSE (`text/event-stream`)** streaming intent pipeline accepting `{ input, active_card_id? }`, emitting progressive `understanding` (20%) → `live_data` (55%) → `composing` (85%) → `ready` (100% + full `IntentResponse` including `surface_directive` & `surface_meta`) |
| `POST` | `/api/v1/intent` | Synchronous hybrid intent router returning `CardSchema`, LCBP v0.1 frame, optional `surface_directive` (`"bank"`, `"timeline"`, `"projects"`, `"nearby"`, `"timer"`, `"markets"`, `"notes"`, `"clear"`), and optional `surface_meta` (e.g. `{ duration_seconds, label, is_stopwatch }` for timer or `{ created_note_id, created_note_text }` when auto-saving `« note : ... »`) |
| `GET` | `/api/v1/markets` | Live CoinGecko market prices (`BTC`, `ETH`, `SOL`, `XAU`) with 3 s timeout, 5-min TTL cache & offline fallback returning `{ source, live, updated_at, assets: [{ id, symbol, name, price_eur, price_usd, change_24h_pct, sparkline }] }` |
| `GET` | `/api/v1/news` | Live Franceinfo RSS headlines with 3 s timeout, 10-min TTL cache & French editorial offline fallback returning `{ source, live, updated_at, items: [{ id, title, summary, category, source, url, published_at }] }` |
| `GET` | `/api/v1/notes` | Lists persistent smart notes backed by `QelyaStore` returning `{ notes: NoteRecord[], count }` (`NoteRecord`: `{ id, text, done, pinned, created_at, updated_at }`) |
| `POST` | `/api/v1/notes` | Creates a note (`{ text, pinned? }`) and returns `{ note, notes, count }` |
| `PATCH` | `/api/v1/notes/{id}` | Updates note fields (`{ text?, done?, pinned? }`) and returns `{ note, notes, count }` |
| `DELETE` | `/api/v1/notes/{id}` | Deletes a note and returns `{ deleted_id, notes, count }` |
| `GET` | `/api/v1/fx/rates` | Live ECB FX rates via Frankfurter (`EUR`, `USD`, `GBP`, `CHF`, `JPY`, `XOF`, `CAD`) with `live` indicator and automatic offline fallback |
| `GET` | `/api/v1/metrics` | Prometheus text exposition (`text/plain; version=0.0.4`): `requests_total`, `active_ws_connections`, `cards_generated_total`, `ledger_transfers_total`, `proactive_routines_executed` |

### Core OS, Payments, Vision, Analytics, Identity & Governance

| Transport / Method | Endpoint | Description |
| :--- | :--- | :--- |
| `GET` | `/api/v1/bootstrap` | Session ChaCha20 key, registered Ed25519 pubkey, E2EE preferences, Master Deck, and LSM services |
| `POST` | `/api/v1/mutate` | Applies direct voice mutations (`COMPONENT_PATCH`) to an active Ephemeral Card |
| `POST` | `/api/v1/vision` | Streams Tier 2 L'Œil progressive LCBP frames (`invoice`, `foreign_menu`, `event_poster`, `retail_product`) |
| `POST` | `/api/v1/ledger/transfer` | Validates double-entry transfer (`recipient_name`, `amount_minor`, `currency?`, `memo?`, `category?`, `idempotency_key?`), settles ledger atomically, and signs an Ed25519 receipt |
| `GET` | `/api/v1/analytics/spending` | 7-day spending `daily_series`, `categories` breakdown with OLED color tokens, `total_7d_minor`, `daily_average_minor`, active/frozen subscriptions, and `remaining_to_live_minor` |
| `GET` / `POST` | `/api/v1/cards`, `/api/v1/cards/{id}` | Persists, lists, and retrieves shareable cards (`crd_*` or numeric `card_id`) hydrating `/card/:id` links |
| `POST` | `/api/v1/pay/execute` | Enforces `>= 800 ms` hold, verifies Ed25519 signature over `TX_CHALLENGE`, settles double-entry ledger idempotently, and emits `0x05 CARD_CLOSE` |
| `POST` | `/api/v1/pay/p2p` | Issues a zero-trust P2P payment challenge envelope |
| `POST` | `/api/v1/subscriptions/{id}/control` | Real-time virtual card kill-switch (`active`, `capped` + `limit_minor`, `frozen`) |
| `POST` | `/api/v1/virtual-cards/single-use` | Issues an exact-amount single-use virtual card that auto-burns on first authorization |
| `GET` | `/api/v1/ledger/journal` | Inspects double-entry journal entries and zero-drift `TrialBalanceReport` |
| `POST` | `/api/v1/timeline/action`, `/api/v1/projects/add`, `/api/v1/projects/{id}/toggle` | Agenda & project mutations |
| `GET` / `POST` | `/api/v1/auth/{status,login,register,passkey/login,passkey/register,logout,region}` | Passkey/Argon2id authentication, session revocation & regional residency |
| `GET` / `POST` | `/api/v1/mcp/{servers,toggle,register,call}` | MCP server registry, capability toggles & typed tool execution |
| `GET` / `POST` | `/api/v1/proactive/*`, `/api/v1/autonomy/*`, `/api/v1/routines/*` | Proactive Sentinel pulses, 4-level autonomy policies, permission gates, audit undo & scheduled routines |
| `WS` | `/ws/lcbp` | Multiplexed binary WebSocket streaming ChaCha20-Poly1305 LCBP v0.1 frames + RPC (`surface_directive` & `surface_meta` included) |
| `QUIC (UDP)` | `:8443` (`ALPN: lcbp/0.1`) | Native TLS 1.3 QUIC server streaming authenticated LCBP v0.1 binary frames |

---

## Quick Start

### 1. Run the Unified Rust Edge Gateway (REST + SSE + Binary WS + QUIC + Web OS SPA)

```bash
# Optional LLM activation: export GEMINI_API_KEY=... or OPENAI_API_KEY=... QELYA_LLM_MODEL=...
# Optional binding/DB:     LIQUID_BIND_HOST=0.0.0.0 LIQUID_HTTP_PORT=8080 LIQUID_QUIC_PORT=8443 DATABASE_URL=postgres://...
cargo run --release -p liquid-gateway
```

Boots with a zero-drift double-entry ledger, Ed25519 enclave, 3 signed Wasmtime LSM plugins, SSE streaming (`/api/v1/stream/intent`), live CoinGecko/Franceinfo/Open-Meteo/Wikipedia/ECB connectors, Prometheus `/api/v1/metrics`, and serves `apps/liquid-os-web/dist` (including `/card/:id`) on `:8080` alongside `/ws/lcbp` and QUIC `:8443`.

### 2. Develop the Flagship Web OS (`apps/liquid-os-web`)

```bash
cd apps/liquid-os-web
npm ci
npm run dev   # Proxies /api and /ws -> http://127.0.0.1:8080
```

### 3. Install or Build Qelya Android (`v0.7.0`)

- **Direct Install**: Download [`Qelya-v0.7.0-android.apk`](https://github.com/hakille/qelya/releases/latest/download/Qelya-v0.7.0-android.apk) from GitHub Releases (Android 10+ / API 29+, Zero-Chrome Living Orb launch, standalone ready with live Open-Meteo, CoinGecko, Franceinfo RSS, MyMemory Translator, Wikipedia FR & ECB FX).
- **Build from Source** (JDK 21 + Android SDK 35 + Gradle 8.8):
  ```bash
  cd mobile/android/LiquidCardsOS
  gradle testDebugUnitTest assembleDebug --no-daemon
  ```

### 4. Launch Full Production-Parity Local Stack (PostgreSQL 16 + Redis 7 + Gateway)

```bash
# Optional: export GEMINI_API_KEY="AIza..." or OPENAI_API_KEY="sk-..." before launching
docker compose -f infra/docker-compose.yml up --build
curl -fsS http://127.0.0.1:8080/api/v1/health | jq
curl -fsS http://127.0.0.1:8080/api/v1/markets | jq
curl -fsS -N -H "Content-Type: application/json" \
  -d '{"input":"minuteur 5 min"}' \
  http://127.0.0.1:8080/api/v1/stream/intent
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
- **Kubernetes (`infra/k8s/deployment.yaml`)**: Hardened `qelya` namespace (`pod-security: restricted`, non-root UID `10001`, read-only rootfs, `ghcr.io/hakille/qelya-gateway:0.7.0`), optional LLM secret refs (`qelya-llm-secrets`: `gemini_api_key`, `openai_api_key`, `openai_base_url`, `llm_model`), startup/readiness/liveness probes on `/api/v1/health`, Prometheus scraping on `/api/v1/metrics`, dual TCP/UDP `LoadBalancer` services, `PodDisruptionBudget` (`minAvailable: 2`), and `HorizontalPodAutoscaler` (`3..50` replicas).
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
# 1. Full 12-crate Rust workspace test suite (unit, proptest, Wasmtime, Ed25519, SSE, HTTP, WS, QUIC)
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
