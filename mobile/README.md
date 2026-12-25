# Qelya v0.5.0 — Native Mobile Clients (Android Jetpack Compose & iOS SwiftUI)

Production-grade native **Android (`Kotlin 2.0 / Jetpack Compose + Material3 Dark OLED Override`, `app.qelya.android`, SDK 35)** and **iOS 17+ (`Swift 5.9+ / SwiftUI`)** clients for **Qelya** (*« Dis Qelya » / « Hey Qelya »*), backed by the 12-crate Rust Core workspace via **UniFFI (`crates/liquid-core/src/liquid_core.udl`)**, **LCBP v0.1** binary frames over multiplexed WebSocket (`/ws/lcbp`), native **QUIC/HTTP3**, and direct live data connectors with instant 0 ms offline fallback.

---

## 1. v0.5.0 Spatial, Live-Data & Proactive Architecture

```text
+-----------------------------------------------------------------------------+
|                    QELYA v0.5.0 — OLED AURORA CANVAS (#0A0F1D)              |
|     Dynamic Pillar Aurora: Emerald | Cyan | Subtle Violet | Horizon Amber   |
|                                                                             |
|  +-----------------------------------------------------------------------+  |
|  | QELYA CONCEPT A MARK  •  PROACTIVE SENTINEL PILL  •  APPS / PROFIL    |  |
|  +-----------------------------------------------------------------------+  |
|                                                                             |
|  +-----------------------------------------------------------------------+  |
|  | LAYER A — MASTER DECK (4 Swipeable 120Hz Spring Cards + Bottom Fade)  |  |
|  | [1. Argent (Titanium 3D + 7-Day Sparkline)] [2. Temps]                |  |
|  | [3. Projets]                                [4. Autour (Radar)]       |  |
|  +-----------------------------------------------------------------------+  |
|                ^                                                            |
|                |  Swipe-Left Dissolve (120Hz Spring) + Persistent History   |
|  +-----------------------------------------------------------------------+  |
|  | LAYER B — EPHEMERAL CARD STACK (21+ Atomic Primitives 0x01..0x17)     |  |
|  | WeatherCard (Open-Meteo 5-Day) • KnowledgeCard (Wikipedia FR Live)    |  |
|  | CalculatorCard (Math / Loan / Tip / ECB Live FX) • QuizCard (5 Cats)  |  |
|  | SplitAllocator • PriceComparator • PermissionGateCard • DataTable     |  |
|  | [LOCKED] VerifiedPayTrigger (0x06, 800ms Hold + Hardware Ed25519)     |  |
|  +-----------------------------------------------------------------------+  |
|                                                                             |
|  +-----------------------------------------------------------------------+  |
|  | QUICK-INTENT CHIPS: Météo • Calcul • Savoir • Quiz • Routines • Hist. |  |
|  | LAYER C — OMNI-INPUT BAR ("Dis Qelya…" + L'Œil CameraX + Voice FR)    |  |
|  +-----------------------------------------------------------------------+  |
+-----------------------------------------------------------------------------+
               |                                          |
  UniFFI (`liquid_core.udl`)                  Multiplexed `/ws/lcbp` + QUIC
               v                                          v
+-----------------------------------------------------------------------------+
|                    12-CRATE RUST CORE WORKSPACE (`crates/`)                 |
|  lcbp-protocol • liquid-primitives • liquid-crypto • liquid-ledger          |
|  liquid-wasm-sandbox • liquid-auth (Passkeys/JWT) • liquid-mcp              |
|  liquid-proactive (4-Level Autonomy + Routines) • liquid-core (UniFFI)      |
|  liquid-ai-router • liquid-wasm • liquid-gateway (Axum + WS RPC + Quinn)    |
+-----------------------------------------------------------------------------+
```

---

## 2. What's New in Qelya Mobile v0.5.0

- **Flagship OLED Visual & Motion Polish**:
  - Custom vector **Qelya Concept A Brand Mark** (`Canvas` on Android, `QelyaMarkView` `Path` on iOS) with animated status shimmer and unread alert indicators.
  - **Dynamic Ambient Aurora Backdrop** smoothly cross-fading to match the active pillar (*Argent* Emerald `#10B981`, *Temps* Cyan `#38BDF8`, *Projets* Violet `#A78BFA`, *Autour* Amber `#F59E0B`).
  - **Smooth Bottom Edge Scroll Fade** (`Brush.verticalGradient` / `LinearGradient`) so Master Card rows never clip awkwardly above the input dock.
  - **3D Titanium Virtual Card**: Gyroscope/accelerometer parallax metallic shimmer, NFC contactless wave emblem, Qelya mark, and 1-tap reveal/copy for masked PAN & CVV with haptic feedback.
  - **Compact 7-Day Spending Sparkline & Category Bar** rendered natively on `Canvas` inside the *Argent* card with live budget recalculation when subscriptions are frozen or transfers execute.
  - **Non-Truncating Omni-Input Dock**: Crisp rotating placeholders (`« Dis Qelya… météo, calcul, savoir »`) + 1-tap Quick-Intent chips (`Météo`, `Calcul`, `Savoir`, `Quiz`, `Routines`, `Historique`).
- **Real-World Live Data (Zero API Key, Instant 0 ms Offline Fallback)**:
  - **Live Weather (Open-Meteo)**: Real-time geocoding & 5-day forecast for any city worldwide (Paris, Dakar, Lyon, Tokyo, New York, Abidjan…) with instant deterministic offline fallback.
  - **Live Knowledge (French Wikipedia REST API)**: Live summaries, descriptions, structured facts, and source badge (`Wikipédia · En direct`) for any query (*« Qui est… »*, *« C'est quoi… »*, *« Explique… »*).
  - **Live FX & Smart Finance Calculator (Frankfurter ECB)**: Live `EUR / USD / GBP / CHF / JPY / XOF / CAD` exchange rates + safe arithmetic, percentage, loan amortization, and group tip calculator.
  - **5-Category Interactive Quiz**: Culture G, Tech & IA, Finance, Géographie, and Sciences with live score, streak badge, explanations, and replay.
- **Persistent Local Vault & Native OS Capabilities**:
  - **Persistent State (`QelyaLocalStore`)**: Survives app restarts across Android (`SharedPreferences` + JSON) and iOS (`UserDefaults` + JSON) — balances, frozen subscriptions, custom routines, autonomy level (`0..3`), connected app states, recent & pinned card history, quiz streak, onboarding flag, haptics toggle, and remote Qelya Cloud gateway URL.
  - **Native French Voice Dictation**: Android `RecognizerIntent.ACTION_RECOGNIZE_SPEECH` (`fr-FR`) and iOS `SFSpeechRecognizer(locale: Locale(identifier: "fr-FR"))` with pulsing waveform feedback and graceful emulator/simulator fallback.
  - **L'Œil Live Camera Viewfinder**: CameraX preview on Android (runtime `CAMERA` permission with seamless interactive demo fallback).
  - **Proactive Sentinel Notifications**: `QelyaNotificationHelper` posts Android 13+ notifications (`POST_NOTIFICATIONS`) when proactive alerts or routines trigger.
  - **3-Slide OLED Onboarding & Card History/Favorites Sheet**: Reopen, pin/unpin, or share generated cards via native share sheet.

---

## 3. Mandatory Design System Tokens (OLED Minimalism)

| Token | Hex | Role |
| :--- | :--- | :--- |
| `canvasBackground` | `#0A0F1D` | Deep Night Blue OLED background |
| `cardSurface` | `#151D2F` | Elevated card container surface |
| `cardBorder` | `#26324D` | Crisp `1px` hairline card border |
| `textPrimary` | `#F8FAFC` | Optical White primary typography |
| `textSecondary` | `#94A3B8` | Secondary metadata & captions |
| `accentAction` | `#3B82F6` | Electric Blue — ready actions, connected apps & spatial telemetry |
| `accentFinance` | `#10B981` | Emerald — verified financial, Argent aurora & payment confirmation |
| `accentAlert` | `#F59E0B` | Amber — subscription kill-switch, permission gates & Autour aurora |

**Non-negotiable UI invariants:**
- Monospaced tabular digits (`monospacedDigit()` on iOS, `fontFeatureSettings = "tnum"` on Android) on every financial figure, calculator readout, sparkline tooltip, and timer.
- 120Hz spring curves for horizontal card snapping and swipe-left Ephemeral Card dissolve.
- Zero developer jargon in consumer French UI strings (no `"LCBP"`, `"MCP"`, `"Wasm"`, `"JSON"`, `"API"`, or `"Debug"`).

---

## 4. Native System Surfaces & Hardware Security

### iOS Live Activities & Dynamic Island (`ActivityKit` / `WidgetKit`)
- **`LiquidLiveActivityWidget.swift` (v0.5.0)**: Surfaces live budget & payment status, proactive alert pills, transit departures, flight boarding gates, and active routines directly on the Lock Screen and Dynamic Island.
- **Permission Gate Quick-Approval**: Interactive Lock Screen banner for pending non-payment reversible actions (payments ALWAYS require in-app 800 ms hold + Face ID).

### Android Glance Widgets (`androidx.glance.appwidget`)
- **`LiquidGlanceWidget.kt`**: OLED 2×2 / 4×2 Home Screen widgets displaying live tabular remaining-to-live budget, active subscription shield alerts, and 1-tap *Dis Qelya* / *L'Œil* launchers.

### WebAuthn / FIDO2 Passkeys & Hardware Enclave Signing
1. **Passwordless Passkeys (`liquid-auth`)**:
   - **Android**: AndroidX Credential Manager (`androidx.credentials.CredentialManager`) with discoverable passkeys and monotonic `sign_count` verification.
   - **iOS**: `ASAuthorizationPlatformPublicKeyCredentialProvider` (`AuthenticationServices`) bound to `/api/v1/auth/passkey/{register,login}`.
2. **Zero-Trust Payment Trigger (`VerifiedPayTrigger`, tag `0x06`)**:
   - **Continuous 800 ms Hold** with progressive semantic haptics (`CHHapticEngine` on iOS, `VibratorManager` / `VibrationEffect` ramp on Android).
   - **Canonical Challenge Digest** (identical across iOS, Android, Web, and Rust `crates/liquid-crypto`):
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
     - **Android (`StrongBoxSigner.kt`)**: AndroidX `BiometricPrompt` (`BIOMETRIC_STRONG`) + Android KeyStore StrongBox (`NamedParameterSpec.ED25519` with TEE fallback).
     - **iOS (`SecureEnclaveSigner.swift`)**: `LAContext` (Face ID / Touch ID) + `CryptoKit` `Curve25519.Signing.PrivateKey` sealed in device-only Keychain.
   - **Hard Autonomy Invariant**: Even at Autonomy Level 3, financial payments NEVER auto-execute without the 800 ms hold + biometric signature.

---

## 5. Building, Testing & Releasing

### Android (`mobile/android/LiquidCardsOS/` — JDK 21, SDK 35, Gradle 8.8)

```bash
cd mobile/android/LiquidCardsOS

# Run all unit tests & assemble the v2-signed installable APK
gradle testDebugUnitTest assembleDebug --no-daemon

# Verify APK cryptographic signature & package badging
"$ANDROID_HOME/build-tools/35.0.0/apksigner" verify --verbose \
  app/build/outputs/apk/debug/app-debug.apk
"$ANDROID_HOME/build-tools/35.0.0/aapt2" dump badging \
  app/build/outputs/apk/debug/app-debug.apk | head -n 5
```

- **Package ID**: `app.qelya.android` · **Version**: `0.5.0` (`versionCode = 5`) · **Min SDK**: `29` (Android 10+) · **Target/Compile SDK**: `35`
- **Automated Releases**: Pushing any `v*` tag (or running **Release Android APK** via `workflow_dispatch`) triggers [`.github/workflows/release-android.yml`](../.github/workflows/release-android.yml), which tests, signs, verifies, computes SHA-256, and attaches `Qelya-<tag>-android.apk` + `.sha256` directly to the GitHub Release.
- Optional repository secrets for production Play Store / release-keystore signing: `QELYA_KEYSTORE_BASE64`, `QELYA_KEYSTORE_PASSWORD`, `QELYA_KEY_ALIAS`, `QELYA_KEY_PASSWORD`.

### iOS (`mobile/ios/LiquidCardsOS/` — Xcode 15.4+ / iOS 17+ / Swift 5.9+)
1. Open `mobile/ios/LiquidCardsOS/Package.swift` in Xcode 15.4+ or add it as a local Swift Package.
2. Configure `Info.plist` keys: `NSFaceIDUsageDescription`, `NSCameraUsageDescription`, `NSMicrophoneUsageDescription`, `NSSpeechRecognitionUsageDescription`, `NSSupportsLiveActivities = YES`, and Associated Domains (`webcredentials:qelya.app`).
3. Mount `LiquidSpatialShellView()` in your `@main` `App` `WindowGroup`.

### Optional Rust UniFFI Native Bindings (`crates/liquid-core/src/liquid_core.udl`)

```bash
# Android native libraries (arm64-v8a + x86_64)
rustup target add aarch64-linux-android x86_64-linux-android
cargo ndk -t arm64-v8a -t x86_64 \
  -o mobile/android/LiquidCardsOS/app/src/main/jniLibs \
  build --release -p liquid-core

# iOS Apple Silicon device + Simulator
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
cargo build --release -p liquid-core --target aarch64-apple-ios
cargo build --release -p liquid-core --target aarch64-apple-ios-sim

# Generate Swift & Kotlin bindings
uniffi-bindgen generate crates/liquid-core/src/liquid_core.udl \
  --language swift --out-dir mobile/ios/LiquidCardsOS/GeneratedFFI
uniffi-bindgen generate crates/liquid-core/src/liquid_core.udl \
  --language kotlin --out-dir mobile/android/LiquidCardsOS/app/src/main/java
```

---

## 6. File Map

### Android (`mobile/android/LiquidCardsOS/`)
- `build.gradle.kts`, `settings.gradle.kts`, `gradle.properties`, `app/build.gradle.kts`, `app/src/main/AndroidManifest.xml`
- `app/src/main/java/os/liquidcards/design/` — OLED tokens, `tnum` typography, Qelya Concept A mark & ambient aurora helpers
- `app/src/main/java/os/liquidcards/core/` — `LiquidCoreBridge.kt`, `LiquidGatewayClient.kt`, `QelyaLocalStore.kt`, `QelyaNotificationHelper.kt`, live Open-Meteo / Wikipedia FR / Frankfurter FX & math engines
- `app/src/main/java/os/liquidcards/security/StrongBoxSigner.kt` — Android KeyStore StrongBox + `BiometricPrompt` + Ed25519 signing
- `app/src/main/java/os/liquidcards/components/` — `VerifiedPayTrigger.kt` (800 ms hold + haptics), `RichPrimitives.kt`
- `app/src/main/java/os/liquidcards/ui/` — `LiquidSpatialShell.kt`, `MasterDeckPager.kt`, `EphemeralCardStack.kt`, `OmniInputBar.kt`, `QuickPayBottomSheet.kt`, `ConsumerHubSheets.kt`
- `app/src/main/java/os/liquidcards/widget/LiquidGlanceWidget.kt` — Jetpack Glance OLED home screen widgets
- `app/src/main/res/` — Concept A adaptive launcher icon (`mipmap-anydpi-v26/ic_launcher*.xml`) & zero-flash `Theme.Qelya`
- `app/src/test/` — JUnit test suite covering math/FX, live parsers, local store persistence, quiz engine, split allocator & LCBP framing

### iOS (`mobile/ios/LiquidCardsOS/`)
- `Package.swift` — Swift 5.9+ / iOS 17+ package manifest
- `Sources/LiquidCardsOS/DesignSystem/LiquidTokens.swift` — OLED palette, pillar aurora colors, monospaced-digit typography, 120Hz spring curves
- `Sources/LiquidCardsOS/Core/` — `LiquidCoreBridge.swift`, `LiquidGatewayClient.swift`, `QelyaLocalStore.swift`, live Open-Meteo / Wikipedia FR / Frankfurter FX & speech dictation controllers
- `Sources/LiquidCardsOS/Security/SecureEnclaveSigner.swift` — `CryptoKit` Ed25519 + `LocalAuthentication` Face ID / Touch ID gate
- `Sources/LiquidCardsOS/Components/` — `VerifiedPayTriggerView.swift` (800 ms hold + `CHHapticEngine`), `RichPrimitivesViews.swift`
- `Sources/LiquidCardsOS/Views/` — `LiquidSpatialShellView.swift`, `MasterDeckView.swift`, `EphemeralCardOverlay.swift`, `OmniInputBarView.swift`, `QuickPaySheetView.swift`, `ConsumerHubSheets.swift`
- `Sources/LiquidCardsOS/Widgets/LiquidLiveActivityWidget.swift` — ActivityKit / Dynamic Island live surface for Qelya v0.5.0
