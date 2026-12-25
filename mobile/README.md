# Qelya — Native Mobile Clients (iOS SwiftUI & Android Jetpack Compose)

Production-grade native **iOS 17+ (`Swift 5.10 / SwiftUI`)** and **Android (`Kotlin 2.0 / Jetpack Compose + Material3 Dark OLED Override`)** client architectures for **Qelya** (*« Dis Qelya » / « Hey Qelya »*), powered directly by our 12-crate Rust Core workspace via **UniFFI (`crates/liquid-core/src/liquid_core.udl`)**, **LCBP v0.1** binary frames over multiplexed WebSocket (`/ws/lcbp`) and native **QUIC/HTTP3 (0-RTT)**.

---

## 1. v3/v4 Spatial & Proactive Architecture

```text
+-----------------------------------------------------------------------------+
|                        QELYA OS v4 — OLED CANVAS (#0A0F1D)                  |
|                                                                             |
|  +-----------------------------------------------------------------------+  |
|  | PROACTIVE SENTINEL BAR (Meta Muse Pulses + Long-Running Routines)     |  |
|  | [Pluie 18h15] [Hausse Adobe] [Emails Camille] [Vol AF274] [Routines]  |  |
|  +-----------------------------------------------------------------------+  |
|                                                                             |
|  +-----------------------------------------------------------------------+  |
|  | LAYER A — MASTER DECK (4 Horizontal 120Hz Physics-Snapping Cards)     |  |
|  | [1. Vault & Pay] [2. Living Timeline] [3. Execution] [4. Radar]       |  |
|  +-----------------------------------------------------------------------+  |
|                ^                                                            |
|                |  Swipe-Left Dissolve (120Hz Spring) + 8-Card History Ring  |
|  +-----------------------------------------------------------------------+  |
|  | LAYER B — LIQUID EPHEMERAL STACK (21+ Constrained Primitives 0x01..17)|  |
|  | HeaderStat • SpatialMiniMap • OptionSelector • SplitAllocator         |  |
|  | TimeSlotPicker • PriceComparator • FilteredList • AlertBanner         |  |
|  | CalculatorCard (0x11) • QuizCard (0x12) • KnowledgeCard (0x13)        |  |
|  | WeatherCard (0x14) • DataTable (0x15) • PermissionGateCard (0x16)     |  |
|  | ActionChipRow (0x17) • [LOCKED] VerifiedPayTrigger (0x06, 800ms Hold) |  |
|  +-----------------------------------------------------------------------+  |
|                                                                             |
|  +-----------------------------------------------------------------------+  |
|  | LAYER C — OMNI-INPUT BAR (Bottom Thumb Zone)                          |  |
|  | [L'Œil Vision Hold]  [Telegraphic Text <20ms]  [Voice Mutate Hold]    |  |
|  +-----------------------------------------------------------------------+  |
+-----------------------------------------------------------------------------+
               |                                          |
  UniFFI (`liquid_core.udl`)                  Multiplexed `/ws/lcbp` + QUIC 0-RTT
               v                                          v
+-----------------------------------------------------------------------------+
|                    12-CRATE RUST CORE WORKSPACE (`crates/`)                 |
|  lcbp-protocol • liquid-primitives • liquid-crypto • liquid-ledger          |
|  liquid-wasm-sandbox • liquid-auth (Passkeys/JWT) • liquid-mcp (6+ MCP)     |
|  liquid-proactive (4-Level Autonomy + Routines) • liquid-core (UniFFI)      |
|  liquid-ai-router • liquid-wasm • liquid-gateway (Axum + WS RPC + Quinn)    |
+-----------------------------------------------------------------------------+
```

---

## 2. Mandatory Design System Tokens (Apple/Google OLED Minimalism)

| Token | Hex | Role |
|---|---|---|
| `canvasBackground` | `#0A0F1D` | Deep Night Blue OLED background |
| `cardSurface` | `#151D2F` | Elevated card container surface |
| `cardBorder` | `#26324D` | Crisp `1px` hairline card border |
| `textPrimary` | `#F8FAFC` | Optical White primary typography |
| `textSecondary` | `#94A3B8` | Secondary metadata & captions |
| `accentAction` | `#3B82F6` | Electric Blue — ready actions, MCP connectors & spatial telemetry |
| `accentFinance` | `#10B981` | Emerald — verified financial, VaultPay & budget confirmation |
| `accentAlert` | `#F59E0B` | Amber — subscription kill-switch, permission gates & transit alerts |

**Non-negotiable UI invariants:**
- Zero purple hues, zero bottom tab bars, zero hidden hamburger drawers.
- Monospaced tabular digits (`monospacedDigit()` on iOS, `fontFeatureSettings = "tnum"` on Android) on every financial figure, calculator readout, timer, and margin badge.
- 120Hz spring curves for horizontal card snapping and swipe-left Ephemeral Card dissolve.

---

## 3. Native System Surfaces (v3/v4): Live Activities, Glance Widgets & Passkeys

### iOS Live Activities & Dynamic Island (`ActivityKit` / `WidgetKit`)
- **Transit Margin & Delay Live Activity**: Surfaces real-time `LivingTimeline` departures (e.g., *TGV 6625 • Gare de Lyon*, *Métro Ligne 1 abrité*) directly on the Lock Screen and Dynamic Island compact leading/trailing pills, updated via APNs push tokens or `/ws/lcbp` push frames.
- **Flight Boarding & Routine Progress**: Pins active `mcp.travel.flights` gate status (`AF274 · CDG 2E · Porte K42`) and running **Proactive Routines** (*Briefing Matinal*, *Veille Retards Transports*) with one-tap `AppIntent` deep links into the Ephemeral Stack.
- **Permission Gate Quick-Approval**: Interactive Lock Screen banner for pending `PermissionGateCard` requests (non-payment reversible actions only; payments ALWAYS require in-app 800 ms hold + Face ID).

### Android Glance Widgets (`androidx.glance.appwidget`)
- **VaultPay & Remaining-to-Live Widget (2x2 / 4x2)**: Renders live tabular `remaining_to_live_minor`, active subscription shield alerts (*Bouclier Anti-Hausse*), and quick-launch Omni-Input / L'Œil Vision triggers using OLED tokens (`#0A0F1D` / `#151D2F`).
- **Proactive Pulse & Routine Launcher Widget (4x2)**: Displays the top 2 active `ProactivePulse` cards and toggle switches for the 4 seeded **Proactive Routines** (`routine_morning_brief`, `routine_sub_shield`, `routine_transit_guard`, `routine_travel_mode`) backed by `WorkManager` + `LiquidCoreHandle`.

### WebAuthn / FIDO2 Passkeys & Hardware Enclave Signing
1. **Passwordless Passkey Sign-In (`liquid-auth`)**:
   - **iOS**: `ASAuthorizationPlatformPublicKeyCredentialProvider` (`AuthenticationServices`) bound to `liquid-gateway` endpoints `/api/v1/auth/passkey/{register,login}` (or WS RPC `auth_passkey_login` / `auth_register_passkey`).
   - **Android**: AndroidX **Credential Manager** (`androidx.credentials.CredentialManager` + `CreatePublicKeyCredentialRequest` / `GetPublicKeyCredentialOption`) with hardware-backed discoverable credentials and monotonic `sign_count` replay protection.
2. **Zero-Trust Payment Trigger (`VerifiedPayTrigger`, tag `0x06`)**:
   - Immutable locked system component (`merchantId`, `merchantName`, `amountMinor`, `currency`, `nonceHex`, `expiresAtEpoch`, `serverAttestationHex`).
   - **Continuous 800 ms Hold** with progressive semantic haptics:
     - **iOS**: `CHHapticEngine` (`CoreHaptics`) continuous pattern ramping intensity `0.25 -> 1.0` and sharpness `0.20 -> 0.92` into a heavy transient thump.
     - **Android**: `VibratorManager` / `VibrationEffect` 10-step amplitude ramp culminating in `EFFECT_HEAVY_CLICK`.
   - **Canonical Challenge Digest** (identical across iOS, Android, and Rust `crates/liquid-crypto`):
     ```text
     SHA256(
       "LIQUID_CARDS_OS_TX_V1" || "|" ||
       big_endian_i64(amount_minor) || "|" ||
       utf8(merchant_id) || "|" ||
       utf8(uppercase(currency)) || "|" ||
       utf8(lowercase(nonce_hex)) || "|" ||
       big_endian_i64(expires_at_epoch)
     )
     ```
   - **Hardware Biometric Gate + Ed25519 Signature**:
     - **iOS (`SecureEnclaveSigner.swift`)**: `LocalAuthentication` (`LAContext` Face ID / Touch ID) + `CryptoKit` `Curve25519.Signing.PrivateKey` sealed in device-only Keychain.
     - **Android (`StrongBoxSigner.kt`)**: AndroidX `BiometricPrompt` (`BIOMETRIC_STRONG`) + Android KeyStore StrongBox (`NamedParameterSpec.ED25519`, `setIsStrongBoxBacked(true)` with automatic TEE fallback).
   - **Hard Autonomy Invariant**: Even at Autonomy Level 3 (`AutoTrusted`), payment executions NEVER auto-execute and always emit `RequiresBiometricPay`.

---

## 4. UniFFI Schema (`liquid_core.udl`) & Binding Generation (`uniffi-bindgen`)

The canonical UniFFI Interface Definition lives at [`crates/liquid-core/src/liquid_core.udl`](../crates/liquid-core/src/liquid_core.udl) and maps 1:1 to `crates/liquid-core/src/uniffi_api.rs`:

| `LiquidCoreHandle` Method | Purpose |
|---|---|
| `new_demo()` / `with_seed_hex(enclave_seed_hex, memory_master_key_hex)` | Initialize on-device runtime, encrypted SQLite memory graph & Ed25519 enclave |
| `process_telegraphic_input(command)` | Tier 0 offline reflex (< 20 ms: split, subscriptions, schedule, briefing, budget, calculator, quiz) |
| `evaluate_calculator(expression)` | Deterministic `CalculatorCard` (`0x11`) arithmetic / currency / unit / tip engine |
| `generate_quiz(topic)` | Interactive `QuizCard` (`0x12`) multi-question / guided choice generator |
| `mutate_active_card_voice(card_id, command)` | Atomic voice `COMPONENT_PATCH` mutation on an active Ephemeral Card |
| `get_master_deck_json()` / `get_ephemeral_stack_json()` | Materialized Master Deck & Layer B Ephemeral Stack state snapshots |
| `decode_lcbp_frame(key_hex, frame_seq, frame_hex)` | ChaCha20-Poly1305 verification + LCBP v0.1 Binary AST decoding |
| `sign_tx_challenge(challenge_json)` | Ed25519 cryptographic signing of server-attested `PaymentChallengePayload` |
| `shift_timeline_event_15m_json` / `notify_timeline_contact` / `toggle_project_completed_json` | Direct offline-first Master Deck mutations |

### Step 1: Build Rust Targets for iOS & Android

```bash
# iOS (Apple Silicon device + Simulator)
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
cargo build --release -p liquid-core --target aarch64-apple-ios
cargo build --release -p liquid-core --target aarch64-apple-ios-sim

# Android (arm64-v8a device + x86_64 emulator)
rustup target add aarch64-linux-android x86_64-linux-android
cargo ndk -t arm64-v8a -t x86_64 \
  -o mobile/android/LiquidCardsOS/app/src/main/jniLibs \
  build --release -p liquid-core
```

### Step 2: Generate Swift & Kotlin Bindings from `liquid_core.udl`

```bash
# Generate Swift bindings + C modulemap from crates/liquid-core/src/liquid_core.udl
uniffi-bindgen generate crates/liquid-core/src/liquid_core.udl \
  --language swift \
  --out-dir mobile/ios/LiquidCardsOS/GeneratedFFI

# Package XCFramework for SwiftPM
xcodebuild -create-xcframework \
  -library target/aarch64-apple-ios/release/libliquid_core.a \
  -headers mobile/ios/LiquidCardsOS/GeneratedFFI \
  -library target/aarch64-apple-ios-sim/release/libliquid_core.a \
  -headers mobile/ios/LiquidCardsOS/GeneratedFFI \
  -output mobile/ios/LiquidCardsOS/Frameworks/LiquidCoreFFI.xcframework

# Generate Kotlin bindings (JNA) from crates/liquid-core/src/liquid_core.udl
uniffi-bindgen generate crates/liquid-core/src/liquid_core.udl \
  --language kotlin \
  --out-dir mobile/android/LiquidCardsOS/app/src/main/java
```

---

## 5. Multiplexed `/ws/lcbp` RPC & Native Transport Contract

Native clients maintain a single persistent binary+JSON WebSocket (`/ws/lcbp`) or QUIC stream (`UDP :8443`) for online Tier 1/2/MCP/Proactive operations:

- **Core Intents & Vision**: `bootstrap`, `intent`, `vision`, `mutate`, `history_list` (8-card ring buffer)
- **VaultPay & Master Deck**: `pay_execute`, `p2p_challenge`, `subscription_control`, `single_use_card`, `timeline_action`, `project_toggle`, `project_add`, `update_preferences`, `ledger_journal`
- **Identity & Passkeys**: `auth_status`, `auth_login`, `auth_register`, `auth_passkey_login`, `auth_register_passkey`, `auth_revoke_session`, `auth_logout`, `auth_region`
- **Universal MCP Hub**: `mcp_list`, `mcp_toggle`, `mcp_register`, `mcp_call`
- **Proactive Sentinel, Autonomy & Routines**: `proactive_snapshot`, `proactive_dismiss`, `proactive_snooze`, `proactive_act`, `autonomy_update`, `permission_resolve`, `audit_undo`, `routines_list`, `routine_toggle`, `routine_create`, `routine_run`

---

## 6. Xcode & Android Studio Integration

### Xcode (iOS 17+ / Swift 5.10)
1. Open `mobile/ios/LiquidCardsOS/Package.swift` in Xcode 15.4+ or attach it as a local Swift Package.
2. Configure capabilities & `Info.plist`:
   - `NSFaceIDUsageDescription`, `NSCameraUsageDescription`, `NSMicrophoneUsageDescription`
   - `NSSupportsLiveActivities = YES` (for ActivityKit / Dynamic Island)
   - Associated Domains (`webcredentials:qelya.app`) for Passkeys
3. Mount `LiquidSpatialShellView()` in your `@main` `App` `WindowGroup`.
4. Add `.binaryTarget(name: "LiquidCoreFFI", path: "Frameworks/LiquidCoreFFI.xcframework")` to `Package.swift` and conform `LiquidCoreHandle` to `LiquidCoreBridgeProtocol`.

### Android Studio (Kotlin 2.0 / Jetpack Compose)
1. Open `mobile/android/LiquidCardsOS/` in Android Studio Ladybug (2024.2+) with JDK 17.
2. Place compiled `libliquid_core.so` artifacts under `app/src/main/jniLibs/{arm64-v8a,x86_64}/` and bind them to `os.liquidcards.core.LiquidCoreBridge`.
3. Enable `androidx.credentials` (Passkeys), `androidx.glance:glance-appwidget` (Home Screen Widgets), and launch `:app` on Android 13+ (API 33+) for StrongBox Ed25519 + `BiometricPrompt` (graceful TEE fallback on API 29+ emulators).

---

## 7. File Map

### iOS (`mobile/ios/LiquidCardsOS/`)
- `Package.swift` — Swift 5.10 / iOS 17+ package manifest with strict concurrency
- `Sources/LiquidCardsOS/DesignSystem/LiquidTokens.swift` — OLED palette, monospaced-digit typography, 120Hz spring curves
- `Sources/LiquidCardsOS/Core/LiquidCoreBridge.swift` — LCBP v0.1 framing, `LiquidCoreBridgeProtocol`, `@Observable LiquidCoreStore`, `LocalLiquidCoreBridge`
- `Sources/LiquidCardsOS/Security/SecureEnclaveSigner.swift` — `CryptoKit` Ed25519 + `LocalAuthentication` Face ID / Touch ID gate
- `Sources/LiquidCardsOS/Components/VerifiedPayTriggerView.swift` — 800 ms hold + `CHHapticEngine` progressive ramp + ring/fill progress
- `Sources/LiquidCardsOS/Views/MasterDeckView.swift` — 4 horizontal snapping Master Cards
- `Sources/LiquidCardsOS/Views/EphemeralCardOverlay.swift` — Layer B constrained primitives + swipe-left dissolve
- `Sources/LiquidCardsOS/Views/OmniInputBarView.swift` — Layer C telegraphic text, L'Œil vision hold, voice mutation hold
- `Sources/LiquidCardsOS/Views/LiquidSpatialShellView.swift` — Root 3-Layer spatial shell

### Android (`mobile/android/LiquidCardsOS/`)
- `settings.gradle.kts`, `build.gradle.kts`, `app/build.gradle.kts`, `app/src/main/AndroidManifest.xml`
- `app/src/main/java/os/liquidcards/design/LiquidTokens.kt` — OLED palette, `tnum` typography, Material3 dark override
- `app/src/main/java/os/liquidcards/core/LiquidCoreBridge.kt` — LCBP v0.1 framing, `LiquidCoreBridge`, `StateFlow` reactive store
- `app/src/main/java/os/liquidcards/security/StrongBoxSigner.kt` — Android KeyStore StrongBox + `BiometricPrompt` + Ed25519 signing
- `app/src/main/java/os/liquidcards/components/VerifiedPayTrigger.kt` — 800 ms continuous pointer hold + `VibrationEffect` ramp
- `app/src/main/java/os/liquidcards/ui/MasterDeckPager.kt` — 4 horizontal Master Cards via `HorizontalPager`
- `app/src/main/java/os/liquidcards/ui/EphemeralCardStack.kt` — Layer B constrained primitives + swipe-left dissolve
- `app/src/main/java/os/liquidcards/ui/OmniInputBar.kt` — Layer C telegraphic text, L'Œil vision hold, voice mutation hold
- `app/src/main/java/os/liquidcards/ui/LiquidSpatialShell.kt` — Root 3-Layer spatial shell + `LiquidMainActivity`
