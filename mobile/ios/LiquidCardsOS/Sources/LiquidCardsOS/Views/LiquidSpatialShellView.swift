import SwiftUI

/// Root Zero-Chrome Pure Intent-First Canvas for Qelya v0.7.0 (iOS 17+ SwiftUI).
///
/// Architectural Pillars:
/// - **Default Launch = Pure Empty Void (`ActiveSurface.empty`)**:
///   Zero default widgets, zero tabs, zero top-right hub icons, zero proactive banners,
///   zero bottom suggestion chips, zero forced onboarding modals.
/// - **Top Bar**: Generous breathing room — ONLY `QelyaMarkView` + `"Qelya"` on left.
///   Right side is EMPTY when `.empty`, and fades in a whisper-quiet `←` (if history exists) + `✕`
///   ONLY when a surface is active.
/// - **Empty Resting State**: Centered procedural `QelyaLivingOrbView` (reacting to voice & intent loading,
///   tappable to speak) + single refined muted prompt `"Parlez ou écrivez pour afficher votre espace"`.
/// - **Materialized Surface State**: Smooth `.opacity` + `.scale(scale: 0.96)` materialization of the exact
///   requested full surface (`Bank`, `Timeline`, `Projects`, `Nearby`, `Timer`, `Markets`, `Notes`, or `Generated`) with smooth bottom fade.
/// - **Bottom Floating Input Dock**: `[L'Œil]` · `"Dis Qelya…"` · `[Mic / ↑]`.
public struct LiquidSpatialShellView: View {
    @State private var store: LiquidCoreStore
    @State private var speechController = QelyaSpeechDictationController()

    public init(store: LiquidCoreStore = LiquidCoreStore()) {
        _store = State(initialValue: store)
    }

    public var body: some View {
        let auroraColor = LiquidTokens.Colors.auroraTint(for: store.activeSurface)

        ZStack(alignment: .bottom) {
            // Deep Night Blue OLED Void + Whisper-Soft Surface-Synced Ambient Aurora
            ZStack {
                LiquidTokens.Colors.canvasBackground

                RadialGradient(
                    colors: [
                        auroraColor.opacity(store.activeSurface.isEmpty ? 0.14 : 0.22),
                        auroraColor.opacity(store.activeSurface.isEmpty ? 0.04 : 0.06),
                        Color.clear
                    ],
                    center: UnitPoint(x: 0.5, y: store.activeSurface.isEmpty ? 0.42 : 0.06),
                    startRadius: 18,
                    endRadius: store.activeSurface.isEmpty ? 360 : 420
                )
                .animation(.easeInOut(duration: 0.48), value: store.activeSurface.transitionKey)

                RadialGradient(
                    colors: [
                        LiquidTokens.Colors.accentFinance.opacity(store.activeSurface.isEmpty ? 0.07 : 0.04),
                        Color.clear
                    ],
                    center: UnitPoint(x: 0.84, y: 0.90),
                    startRadius: 12,
                    endRadius: 280
                )
            }
            .ignoresSafeArea()

            // Main Spatial Column: Top Bar + Center Stage (Empty Void or Materialized Surface)
            VStack(spacing: 0) {
                topBrandBar
                    .padding(.top, 14)
                    .padding(.horizontal, 20)
                    .padding(.bottom, 12)

                // Contextual Toast (Only appears momentarily after direct user actions such as payment or freeze)
                if let receipt = store.lastReceipt {
                    settlementToast(receipt)
                        .padding(.horizontal, 20)
                        .padding(.bottom, 10)
                        .transition(.move(edge: .top).combined(with: .opacity))
                } else if let toast = store.lastBannerToast {
                    statusToast(toast)
                        .padding(.horizontal, 20)
                        .padding(.bottom, 10)
                        .transition(.move(edge: .top).combined(with: .opacity))
                }

                // Dynamic Center Canvas
                ZStack {
                    if store.activeSurface.isEmpty {
                        emptyVoidCanvas
                            .transition(.opacity.combined(with: .scale(scale: 0.96)))
                    } else {
                        materializedSurfaceCanvas
                            .id(store.activeSurface.transitionKey)
                            .transition(.opacity.combined(with: .scale(scale: 0.96)))
                    }
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .animation(LiquidTokens.Motion.ephemeralPresent, value: store.activeSurface.transitionKey)
            }

            // Bottom Floating Input Dock (Generous Bottom Spacing, Zero Chips)
            OmniInputBarView(store: store, speechController: speechController)
                .padding(.bottom, 16)
        }
        .preferredColorScheme(.dark)
        .task {
            await store.hydrateFromCore()
        }
        .sheet(isPresented: $store.showQuickPaySheet) {
            QuickPaySheetView(store: store)
        }
        .sheet(item: $store.selectedReceiptTransaction) { tx in
            DigitalReceiptSheetView(transaction: tx)
                .presentationDetents([.medium, .large])
        }
        .sheet(isPresented: $store.showVisionViewfinderSheet) {
            VisionViewfinderSheetView(store: store)
        }
    }

    // MARK: - Zero-Chrome Top Brand Bar

    @ViewBuilder
    private var topBrandBar: some View {
        HStack(spacing: 10) {
            Button {
                guard !store.activeSurface.isEmpty else { return }
                LiquidTokens.Haptics.light()
                withAnimation(LiquidTokens.Motion.ephemeralDissolve) {
                    store.clearSurface()
                }
            } label: {
                HStack(spacing: 9) {
                    QelyaMarkView(size: 24)
                    Text(LiquidTokens.Brand.name)
                        .font(.system(size: 18, weight: .semibold, design: .default))
                        .tracking(-0.2)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                }
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Qelya")

            Spacer()

            // Strictly EMPTY on `.empty`; fades in whisper-quiet `←` (if history) + `✕` ONLY when active
            if !store.activeSurface.isEmpty {
                HStack(spacing: 8) {
                    if !store.surfaceHistory.isEmpty {
                        Button {
                            LiquidTokens.Haptics.light()
                            withAnimation(LiquidTokens.Motion.ephemeralDissolve) {
                                store.navigateBackSurface()
                            }
                        } label: {
                            Image(systemName: "arrow.left")
                                .font(.system(size: 13, weight: .medium))
                                .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.85))
                                .frame(width: 34, height: 34)
                                .background(
                                    Circle().fill(LiquidTokens.Colors.cardSurface.opacity(0.72))
                                )
                                .overlay(
                                    Circle().strokeBorder(LiquidTokens.Colors.cardBorder.opacity(0.7), lineWidth: 1)
                                )
                        }
                        .buttonStyle(.plain)
                        .transition(.opacity.combined(with: .scale(scale: 0.9)))
                        .accessibilityLabel("Revenir à la vue précédente")
                    }

                    Button {
                        LiquidTokens.Haptics.light()
                        withAnimation(LiquidTokens.Motion.ephemeralDissolve) {
                            store.clearSurface()
                        }
                    } label: {
                        Image(systemName: "xmark")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.85))
                            .frame(width: 34, height: 34)
                            .background(
                                Circle().fill(LiquidTokens.Colors.cardSurface.opacity(0.72))
                            )
                            .overlay(
                                Circle().strokeBorder(LiquidTokens.Colors.cardBorder.opacity(0.7), lineWidth: 1)
                            )
                    }
                    .buttonStyle(.plain)
                    .transition(.opacity.combined(with: .scale(scale: 0.9)))
                    .accessibilityLabel("Effacer l'écran")
                }
                .transition(.opacity)
            }
        }
        .frame(height: 36)
        .animation(LiquidTokens.Motion.ephemeralPresent, value: store.activeSurface.isEmpty)
        .animation(LiquidTokens.Motion.microTap, value: store.surfaceHistory.isEmpty)
    }

    // MARK: - Empty Resting State (Pure Void + Living Orb)

    @ViewBuilder
    private var emptyVoidCanvas: some View {
        VStack(spacing: 22) {
            Spacer()

            QelyaLivingOrbView(
                isListening: speechController.isListening,
                isThinking: store.isIntentLoading,
                size: 176
            ) {
                triggerVoiceFromOrb()
            }

            Text(emptyStateCaption)
                .font(.system(size: 15, weight: .regular, design: .default))
                .foregroundStyle(
                    speechController.isListening
                        ? LiquidTokens.Colors.textPrimary.opacity(0.92)
                        : LiquidTokens.Colors.textSecondary.opacity(0.78)
                )
                .multilineTextAlignment(.center)
                .lineLimit(2)
                .padding(.horizontal, 36)
                .animation(.easeInOut(duration: 0.22), value: emptyStateCaption)

            Spacer()
            Spacer()
        }
        .padding(.bottom, LiquidTokens.Layout.omniBarHeight + 36)
    }

    private var emptyStateCaption: String {
        if speechController.isListening {
            if !speechController.liveTranscript.isEmpty {
                return "« \(speechController.liveTranscript) »"
            }
            return "Je vous écoute…"
        }
        if store.isIntentLoading {
            return "Préparation de votre espace…"
        }
        return "Parlez ou écrivez pour afficher votre espace"
    }

    // MARK: - Materialized On-Demand Surface Stage

    @ViewBuilder
    private var materializedSurfaceCanvas: some View {
        Group {
            switch store.activeSurface {
            case .empty:
                EmptyView()
            case .bank:
                VaultPayMasterCard(store: store)
            case .timeline:
                LivingTimelineMasterCard(store: store)
            case .projects:
                ExecutionDeckMasterCard(store: store)
            case .nearby:
                SpatialRadarMasterCard(store: store)
            case .timer:
                TimerSurfaceView(store: store)
            case .markets:
                MarketsSurfaceView(store: store)
            case .notes:
                NotesSurfaceView(store: store)
            case .generated(let card):
                GeneratedSurfaceView(store: store, card: card)
            }
        }
        .padding(.horizontal, 16)
        .padding(.bottom, LiquidTokens.Layout.omniBarHeight + 34)
        .mask(
            LinearGradient(
                gradient: Gradient(stops: [
                    .init(color: .black, location: 0.0),
                    .init(color: .black, location: 0.88),
                    .init(color: .clear, location: 1.0)
                ]),
                startPoint: .top,
                endPoint: .bottom
            )
        )
    }

    private func triggerVoiceFromOrb() {
        speechController.toggleListening(fallbackHint: "Météo Paris aujourd'hui") { transcript in
            store.isVoiceHolding = false
            store.activeInputMode = .telegraphicText
            Task {
                await store.submitIntent(transcript)
            }
        }
        withAnimation(LiquidTokens.Motion.microTap) {
            store.isVoiceHolding = speechController.isListening
            store.activeInputMode = speechController.isListening ? .voiceMutationHold : .telegraphicText
        }
    }

    // MARK: - Subtle Action Toasts

    @ViewBuilder
    private func settlementToast(_ receipt: PaymentSettlementReceipt) -> some View {
        HStack(spacing: 10) {
            Image(systemName: "checkmark.shield.fill")
                .foregroundStyle(LiquidTokens.Colors.accentFinance)
            VStack(alignment: .leading, spacing: 1) {
                Text("Paiement confirmé • \(LiquidCurrency.format(minor: receipt.amountMinor, currency: receipt.currency))")
                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    .lineLimit(1)
                Text("\(receipt.merchantName) • Reçu disponible dans votre banque")
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(LiquidTokens.Colors.accentFinance)
                    .lineLimit(1)
            }
            Spacer()
            Button {
                withAnimation(LiquidTokens.Motion.microTap) {
                    store.lastReceipt = nil
                }
            } label: {
                Image(systemName: "xmark")
                    .font(.system(size: 11, weight: .bold))
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
            }
            .buttonStyle(.plain)
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .liquidCardSurface(
            cornerRadius: 14,
            borderColor: LiquidTokens.Colors.accentFinance.opacity(0.6)
        )
    }

    @ViewBuilder
    private func statusToast(_ message: String) -> some View {
        HStack(spacing: 8) {
            Image(systemName: "sparkles")
                .font(.system(size: 12, weight: .semibold))
                .foregroundStyle(LiquidTokens.Colors.accentAction)
            Text(message)
                .font(LiquidTokens.Typography.caption.weight(.semibold))
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                .lineLimit(1)
            Spacer()
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 9)
        .liquidCardSurface(
            cornerRadius: 14,
            borderColor: LiquidTokens.Colors.accentAction.opacity(0.5)
        )
    }
}
