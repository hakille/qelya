import SwiftUI

/// Root 3-Layer Spatial Shell for Liquid Cards OS (iOS 17+ SwiftUI).
///
/// Strict OLED Minimalism Architecture:
/// - Canvas: `#0A0F1D` Deep Night Blue
/// - Ambient Proactive Pulse Strip above the Master Deck
/// - Layer A: `MasterDeckView` (4 permanent horizontal physics-snapping cards: Argent, Temps, Projets, Autour)
/// - Layer B: `EphemeralCardOverlay` (all 21 Atomic Pre-Verified Primitives floating over Master Deck, swipe-left dissolve)
/// - Layer C: `OmniInputBarView` (bottom thumb zone: Telegraphic Text, L'Œil Viewfinder, Voice Mutation)
/// - Flagship Sheets: QuickPay & Digital Receipt, Connected Apps, AI Autonomy Center, Compte & Passkeys, L'Œil Viewfinder.
public struct LiquidSpatialShellView: View {
    @State private var store: LiquidCoreStore

    public init(store: LiquidCoreStore = LiquidCoreStore()) {
        _store = State(initialValue: store)
    }

    public var body: some View {
        let auroraColor = LiquidTokens.Colors.auroraTint(for: store.activeMasterCard)

        ZStack(alignment: .bottom) {
            // Deep Night Blue OLED Canvas + Dynamic Pillar-Synced Ambient Aurora
            ZStack {
                LiquidTokens.Colors.canvasBackground

                RadialGradient(
                    colors: [
                        auroraColor.opacity(0.22),
                        auroraColor.opacity(0.06),
                        Color.clear
                    ],
                    center: UnitPoint(x: 0.5, y: 0.04),
                    startRadius: 18,
                    endRadius: 420
                )
                .animation(.easeInOut(duration: 0.45), value: store.activeMasterCard)

                RadialGradient(
                    colors: [
                        LiquidTokens.Colors.accentAction.opacity(0.10),
                        Color.clear
                    ],
                    center: UnitPoint(x: 0.85, y: 0.92),
                    startRadius: 10,
                    endRadius: 280
                )
            }
            .ignoresSafeArea()

            // Layer A — Proactive Pulse Strip + Permanent Master Deck
            VStack(spacing: 10) {
                if let receipt = store.lastReceipt {
                    settlementToast(receipt)
                        .padding(.horizontal, 16)
                        .transition(.move(edge: .top).combined(with: .opacity))
                } else if let toast = store.lastBannerToast {
                    statusToast(toast)
                        .padding(.horizontal, 16)
                        .transition(.move(edge: .top).combined(with: .opacity))
                }

                // Meta Muse-Inspired Proactive Pulse Strip
                if store.ephemeralStack.isEmpty && !store.activeProactivePulses.isEmpty {
                    ProactivePulseStripView(store: store)
                        .transition(.move(edge: .top).combined(with: .opacity))
                }

                MasterDeckView(store: store)
                    .padding(.bottom, LiquidTokens.Layout.omniBarHeight + 52)
                    .scaleEffect(store.ephemeralStack.isEmpty ? 1.0 : 0.96)
                    .opacity(store.ephemeralStack.isEmpty ? 1.0 : 0.58)
                    .animation(LiquidTokens.Motion.ephemeralPresent, value: store.ephemeralStack.isEmpty)
            }
            .padding(.top, 8)

            // Layer B — Floating Liquid Ephemeral Card Stack
            EphemeralCardOverlay(store: store)
                .animation(LiquidTokens.Motion.ephemeralPresent, value: store.ephemeralStack.last?.cardId)

            // Layer C — Persistent Bottom Thumb Zone Omni-Input Bar + Quick-Intent Chips
            OmniInputBarView(store: store)
                .padding(.bottom, 10)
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
        .sheet(isPresented: $store.showConnectedAppsSheet) {
            ConnectedAppsSheetView(store: store)
        }
        .sheet(isPresented: $store.showAutonomySheet) {
            AutonomyCenterSheetView(
                store: store,
                initialTabRaw: store.autonomyInitialTabRaw
            )
        }
        .sheet(isPresented: $store.showAuthPasskeySheet) {
            AuthPasskeySheetView(store: store)
        }
        .sheet(isPresented: $store.showVisionViewfinderSheet) {
            VisionViewfinderSheetView(store: store)
        }
        .sheet(isPresented: $store.showCardHistorySheet) {
            CardHistorySheetView(store: store)
        }
        .sheet(isPresented: $store.showOnboardingSheet) {
            QelyaOnboardingSheetView(store: store)
                .interactiveDismissDisabled(false)
        }
    }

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
                Text("\(receipt.merchantName) • Reçu disponible dans Argent")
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
