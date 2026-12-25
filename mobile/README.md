# Qelya v0.7.0 — Native Mobile Clients (Android Jetpack Compose & iOS SwiftUI)

Production-grade native **Android (`Kotlin 2.0 / Jetpack Compose + Material3 Dark OLED Override`, `app.qelya.android`, SDK 35, `versionCode = 7`, `versionName = "0.7.0"`)** and **iOS 17+ (`Swift 5.9+ / SwiftUI`, `v0.7.0`)** clients for **Qelya** (*« Dis Qelya » / « Hey Qelya »*), delivering the **Zero-Chrome Pure Intent Canvas** and **Living Intelligence** backed by the 12-crate Rust Core workspace via **UniFFI (`crates/liquid-core/src/liquid_core.udl`)**, **LCBP v0.1** binary frames over multiplexed WebSocket (`/ws/lcbp`), native **QUIC/HTTP3**, and direct live internet feeds with instant 0 ms offline fallback.

---

## 1. v0.7.0 Zero-Chrome Pure Intent Canvas & Living Intelligence

```text
+-----------------------------------------------------------------------------+
|                QELYA v0.7.0 — ZERO-CHROME OLED CANVAS (#0A0F1D)             |
|   Adaptive Surface Aurora: Emerald | Cyan | Gold | Violet | Horizon Amber   |
|                                                                             |
|  +-----------------------------------------------------------------------+  |
|  | QELYA CONCEPT A MARK  "Qelya"              (EMPTY at rest | <- / X)   |  |
|  +-----------------------------------------------------------------------+  |
|                                                                             |
|                     AT REST (`ActiveSurface.Empty`):                        |
|                       (  QelyaLivingOrb — Breathing  )                      |
|                    Interactive ripple + live stage orbit                    |
|              Zero top-right icons • Zero pillar tabs • Zero modals          |
|                                                                             |
|                  ON INTENT -> INSTANT SURFACE MATERIALIZATION:              |
|  +-----------------------------------------------------------------------+  |
|  | • Timer / Pomodoro / Stopwatch (Radial Canvas Ring + Haptics)         |  |
|  | • Live Markets (CoinGecko BTC/ETH/SOL/XAU + Sparklines + EUR/USD)     |  |
|  | • Persistent Smart Notes ("note : ..." instant capture + pin/check)   |  |
|  | • Bank & 3D Titanium Card (7-Day Sparkline + 800ms Hold-to-Pay)       |  |
|  | • Agenda (Temps) • Projects (Projets) • Nearby (Autour)               |  |
|  | • Generated Cards: Weather (Open-Meteo), Wikipedia FR, Franceinfo RSS |  |
|  |   News, MyMemory Translator, Travel Itinerary, Recipe, FX/Math, Quiz  |  |
|  +-----------------------------------------------------------------------+  |
|                                                                             |
|  +-----------------------------------------------------------------------+  |
|  | FLOATING GLASS CAPSULE:  [L'Œil]  "Dis Qelya…"            [Mic / ↑]   |  |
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
|  liquid-ai-router (Tier 0..3 + Optional Gemini/OpenAI) • liquid-gateway     |
+-----------------------------------------------------------------------------+
```

---

## 2. What's New in Qelya Mobile v0.7.0 ("Living Intelligence")

- **Zero-Chrome Pure Intent Launch (Preserved & Elevated)**:
  - Launches directly on `ActiveSurface.Empty` (`onboardingCompleted = true`) with the **QelyaLivingOrb** centered on deep `#0A0F1D` OLED black — no hub buttons top-right at rest, no pillar tabs, no bottom suggestion chips, no onboarding modal.
  - Upgraded **QelyaLivingOrb** reacts with a tactile touch ripple and animated **live stage orbit** while querying real internet feeds (*« Interrogation Open-Meteo… »*, *« Cours des marchés… »*, *« Traduction… »*).
  - Top-right reveals only clean `←` and `✕` controls when a surface is active, letting any surface dissolve effortlessly back to the Living Orb.
- **3 New Native First-Class Interactive Surfaces (`LivingSurfacesV7.kt` / `LivingSurfacesV7View.swift`)**:
  - **Interactive Timer, Pomodoro & Stopwatch (`ActiveSurface.Timer`)**: Huge tabular countdown (`05:00`), glowing circular `Canvas` / `Circle().trim` progress ring (emerald → cyan → amber in the final 30 s), quick presets (`1 min`, `5 min`, `15 min`, `Pomodoro 25m`, `Chrono`), Play/Pause, Reset, `+1 min`, and celebratory haptic completion pulse (`VibrationEffect` / `CoreHaptics`). Natural French duration parsing supports *« minuteur 5 min »*, *« timer 90 sec »*, *« minuteur 1h30 »*, *« pomodoro »*, and *« chrono »*.
  - **Live Crypto & Markets (`ActiveSurface.Markets`)**: Real-time **CoinGecko** public API (`BTC`, `ETH`, `SOL`, plus Gold `XAU`, 4 s timeout, 5-min cache, deterministic offline fallback) with native `Canvas` sparklines, 24h emerald/coral badges, refresh button, and `EUR / USD` toggle.
  - **Persistent Smart Notes Vault (`ActiveSurface.Notes`)**: Inline quick-add field, pinned notes section, animated check-off strikethrough, pin toggle, and delete — persisted in `QelyaLocalStore`. Speaking or typing *« note : acheter du café »* instantly captures the note and materializes the Notes surface.
- **New Live Public Internet Feeds & Rich Generative Cards (Zero API Key)**:
  - **Live French News (Franceinfo RSS)**: Lightweight XML feed parser (`https://www.francetvinfo.fr/titres.rss`) with crisp editorial offline fallback for *« actualités »*, *« news »*, *« quoi de neuf »*.
  - **Live Translator (MyMemory API)**: Real-time French ↔ EN/ES/DE/IT/JA/AR translation with offline phrase dictionary fallback (*« traduis bonjour en japonais »*).
  - **Travel Itineraries**: Multi-day trip planner (*« voyage à Tokyo »*, *« week-end à Rome »*, *« itinéraire Lisbonne »*) combining live destination Open-Meteo weather, timeline, and budget estimate.
  - **Interactive Recipes**: Structured ingredient lists, prep/cook timing, and step-by-step instructions (*« recette carbonara »*, *« recette thiéboudienne »*, *« recette crêpes »*).
  - **Live Weather (Open-Meteo), Wikipedia FR REST, Frankfurter ECB FX & 5-Category Quiz**: All retained with instant offline fallback.
- **Conversational Contextual Follow-Ups**:
  - On **Weather**: *« et à Dakar ? »* or *« et Lyon ? »* updates live weather in place.
  - On **Timer**: *« ajoute 2 minutes »*, *« pause »*, *« reprends »*, *« reset »* controls the running countdown.
  - On **Markets**: *« en dollars »* / *« en euros »* switches live currency display (`USD` / `EUR`).
  - On **Bank**: *« gèle Netflix »* / *« dégèle Netflix »* executes the virtual card kill-switch live.
  - On **Notes**: *« ajoute acheter du café »* appends directly to the notes vault.
- **Flagship Vault, Voice & Vision**:
  - **3D Titanium Virtual Card** with gyroscope parallax, NFC wave emblem, 1-tap PAN/CVV reveal, and native 7-day spending sparkline.
  - **Native French Voice Dictation** (`RecognizerIntent` on Android, `SFSpeechRecognizer` on iOS) and **L'Œil CameraX** viewfinder.
  - **Proactive Sentinel Notifications** (`QelyaNotificationHelper` on Android 13+) and **Dynamic Island Live Activities** (`LiquidLiveActivityWidget.swift` on iOS).

---

## 3. Mandatory Design System Tokens (OLED Minimalism)

| Token | Hex | Role |
| :--- | :--- | :--- |
| `canvasBackground` | `#0A0F1D` | Deep Night Blue OLED background |
| `cardSurface` | `#151D2F` | Elevated card container surface |
| `cardBorder` | `#26324D` | Crisp `1px` hairline card border |
| `textPrimary` | `#F8FAFC` | Optical White primary typography |
| `textSecondary` | `#94A3B8` | Secondary metadata & captions |
| `accentAction` | `#3B82F6` | Electric Blue — ready actions & spatial telemetry |
| `accentFinance` | `#10B981` | Emerald — verified financial, Bank/Markets aurora & payment confirmation |
| `accentAlert` | `#F59E0B` | Amber — subscription kill-switch, permission gates & Nearby aurora |

**Non-negotiable UI invariants:**
- **Zero-Chrome Resting State**: Default launch is ALWAYS `ActiveSurface.Empty` + `QelyaLivingOrb` (`onboardingCompleted = true`).
- Monospaced tabular digits (`monospacedDigit()` on iOS, `fontFeatureSettings = "tnum"` on Android) on every financial figure, market price, sparkline tooltip, calculator readout, and timer countdown.
- 120Hz spring curves for surface materialization, card snapping, and swipe-left dissolve.
- Zero developer jargon in consumer French UI strings (no `"LCBP"`, `"MCP"`, `"Wasm"`, `"JSON"`, `"API"`, or `"Debug"`).

---

## 4. Native System Surfaces & Hardware Security

### iOS Live Activities & Dynamic Island (`ActivityKit` / `WidgetKit`)
- **`LiquidLiveActivityWidget.swift` (v0.7.0)**: Surfaces live budget & payment status, active timers, proactive alert pills, transit departures, flight boarding gates, and routines directly on the Lock Screen and Dynamic Island.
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

- **Package ID**: `app.qelya.android` · **Version**: `0.7.0` (`versionCode = 7`) · **Min SDK**: `29` (Android 10+) · **Target/Compile SDK**: `35`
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
- `app/src/main/java/os/liquidcards/design/` — OLED tokens, `tnum` typography, Qelya Concept A mark, `QelyaLivingOrb.kt` & ambient aurora helpers
- `app/src/main/java/os/liquidcards/core/` — `LiquidCoreBridge.kt` (`ActiveSurface`, `TimerUiState`, `MarketAsset`, `QelyaNote`), `LiquidGatewayClient.kt`, `QelyaLiveDataService.kt` (Open-Meteo, Wikipedia FR, Frankfurter FX, CoinGecko Markets, Franceinfo RSS News, MyMemory Translator), `QelyaLocalStore.kt`, `QelyaNotificationHelper.kt`
- `app/src/main/java/os/liquidcards/security/StrongBoxSigner.kt` — Android KeyStore StrongBox + `BiometricPrompt` + Ed25519 signing
- `app/src/main/java/os/liquidcards/components/` — `VerifiedPayTrigger.kt` (800 ms hold + haptics), `RichPrimitives.kt`
- `app/src/main/java/os/liquidcards/ui/` — `LiquidSpatialShell.kt`, `LivingSurfacesV7.kt` (`TimerSurfaceView`, `MarketsSurfaceView`, `NotesSurfaceView`), `MasterDeckPager.kt`, `EphemeralCardStack.kt`, `OmniInputBar.kt`, `QuickPayBottomSheet.kt`, `ConsumerHubSheets.kt`
- `app/src/main/java/os/liquidcards/widget/LiquidGlanceWidget.kt` — Jetpack Glance OLED home screen widgets
- `app/src/main/res/` — Concept A adaptive launcher icon (`mipmap-anydpi-v26/ic_launcher*.xml`) & zero-flash `Theme.Qelya`
- `app/src/test/` — JUnit test suite (`QelyaCoreTest`, `QelyaEngineV5Test`, `QelyaIntentRouterV6Test`, `QelyaLivingIntelligenceV7Test`)

### iOS (`mobile/ios/LiquidCardsOS/`)
- `Package.swift` — Swift 5.9+ / iOS 17+ package manifest
- `Sources/LiquidCardsOS/DesignSystem/LiquidTokens.swift` — OLED palette, per-surface aurora tints, monospaced-digit typography, 120Hz spring curves
- `Sources/LiquidCardsOS/Core/` — `LiquidCoreBridge.swift`, `LiquidGatewayClient.swift` (Open-Meteo, Wikipedia FR, Frankfurter FX, CoinGecko Markets, Franceinfo RSS News, MyMemory Translator), `QelyaLocalStore.swift`
- `Sources/LiquidCardsOS/Security/SecureEnclaveSigner.swift` — `CryptoKit` Ed25519 + `LocalAuthentication` Face ID / Touch ID gate
- `Sources/LiquidCardsOS/Components/` — `VerifiedPayTriggerView.swift` (800 ms hold + `CHHapticEngine`), `RichPrimitivesViews.swift`
- `Sources/LiquidCardsOS/Views/` — `LiquidSpatialShellView.swift`, `QelyaLivingOrbView.swift`, `LivingSurfacesV7View.swift` (`TimerSurfaceView`, `MarketsSurfaceView`, `NotesSurfaceView`), `MasterDeckView.swift`, `EphemeralCardOverlay.swift`, `OmniInputBarView.swift`, `QuickPaySheetView.swift`, `ConsumerHubSheets.swift`
- `Sources/LiquidCardsOS/Widgets/LiquidLiveActivityWidget.swift` — ActivityKit / Dynamic Island live surface for Qelya v0.7.0
