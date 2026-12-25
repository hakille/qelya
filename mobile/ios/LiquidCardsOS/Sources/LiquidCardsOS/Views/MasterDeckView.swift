import SwiftUI
import UIKit

/// Layer A — Permanent Consumer Master Deck.
/// 4 horizontal physics-snapping OLED cards with zero tab bars and zero developer jargon:
/// 1. Argent (Budget Pace Arc, 3D-tilting OLED Titanium Virtual Card, QuickPay, Subscriptions Shield with Cap Slider, Digital Receipts)
/// 2. Temps (Ambient next-moment + weather strip, RER A delay with iMessage-style sent bubble, + Ajouter un moment)
/// 3. Projets (Live 15-min Focus Sprint Timer, real-life consumer projects with radial progress rings, + Nouveau projet)
/// 4. Autour (Interactive dark OLED Canvas Marais map, category filter pills, floating place preview, live transit, Rentrer chez moi)
public struct MasterDeckView: View {
    @Bindable var store: LiquidCoreStore
    @State private var scrolledCardId: MasterCardKind? = .vaultPay

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    public var body: some View {
        VStack(spacing: 10) {
            // Minimal Spatial Deck Header + Native Qelya Concept A Emblem + Consumer Hub Triggers
            HStack(spacing: 7) {
                Button {
                    LiquidTokens.Haptics.light()
                    withAnimation(LiquidTokens.Motion.masterSnap) {
                        store.activeMasterCard = .vaultPay
                        scrolledCardId = .vaultPay
                    }
                } label: {
                    QelyaMarkView(size: 22)
                        .frame(width: 32, height: 32)
                        .background(Circle().fill(LiquidTokens.Colors.cardSurface))
                        .overlay(
                            Circle().strokeBorder(
                                LiquidTokens.Colors.auroraTint(for: store.activeMasterCard).opacity(0.45),
                                lineWidth: 1
                            )
                        )
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Qelya")

                HStack(spacing: 5) {
                    ForEach(MasterCardKind.allCases) { kind in
                        let isActive = store.activeMasterCard == kind
                        let accent = deckAccent(for: kind)
                        Button {
                            LiquidTokens.Haptics.light()
                            withAnimation(LiquidTokens.Motion.masterSnap) {
                                store.activeMasterCard = kind
                                scrolledCardId = kind
                            }
                        } label: {
                            HStack(spacing: 5) {
                                Image(systemName: kind.iconName)
                                    .font(.system(size: isActive ? 10 : 11, weight: .semibold))
                                    .foregroundStyle(isActive ? accent : LiquidTokens.Colors.textSecondary.opacity(0.75))
                                if isActive {
                                    Text(kind.title)
                                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                }
                            }
                            .padding(.horizontal, isActive ? 10 : 7)
                            .padding(.vertical, 6)
                            .background(
                                Capsule().fill(isActive ? LiquidTokens.Colors.cardSurface : Color.clear)
                            )
                            .overlay(
                                Capsule().strokeBorder(
                                    isActive ? accent.opacity(0.55) : Color.clear,
                                    lineWidth: LiquidTokens.Layout.borderWidth
                                )
                            )
                        }
                        .buttonStyle(.plain)
                    }
                }

                Spacer(minLength: 4)

                // Apps Connectées, Autonomie IA, Compte & Passkeys
                HStack(spacing: 6) {
                    hubIconButton(
                        icon: "square.grid.2x2.fill",
                        accent: LiquidTokens.Colors.accentAction,
                        badgeCount: 0,
                        accessibilityLabel: "Apps Connectées"
                    ) {
                        store.showConnectedAppsSheet = true
                    }

                    hubIconButton(
                        icon: "shield.lefthalf.filled",
                        accent: store.pendingPermissionCount > 0 ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.accentFinance,
                        badgeCount: store.pendingPermissionCount,
                        accessibilityLabel: "Autonomie IA"
                    ) {
                        store.openAutonomyCenter()
                    }

                    hubIconButton(
                        icon: "person.crop.circle.fill",
                        accent: LiquidTokens.Colors.textPrimary,
                        badgeCount: 0,
                        accessibilityLabel: "Compte et Passkeys"
                    ) {
                        store.showAuthPasskeySheet = true
                    }
                }
            }
            .padding(.horizontal, 16)

            // 4-Card Horizontal Physics-Snapping ScrollView with Smooth Bottom Fade Mask
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: 14) {
                    VaultPayMasterCard(store: store)
                        .containerRelativeFrame(.horizontal, count: 1, spacing: 14)
                        .id(MasterCardKind.vaultPay)

                    LivingTimelineMasterCard(store: store)
                        .containerRelativeFrame(.horizontal, count: 1, spacing: 14)
                        .id(MasterCardKind.livingTimeline)

                    ExecutionDeckMasterCard(store: store)
                        .containerRelativeFrame(.horizontal, count: 1, spacing: 14)
                        .id(MasterCardKind.executionDeck)

                    SpatialRadarMasterCard(store: store)
                        .containerRelativeFrame(.horizontal, count: 1, spacing: 14)
                        .id(MasterCardKind.spatialRadar)
                }
                .scrollTargetLayout()
            }
            .contentMargins(.horizontal, 16, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
            .scrollPosition(id: $scrolledCardId)
            .mask(
                LinearGradient(
                    gradient: Gradient(stops: [
                        .init(color: .black, location: 0.0),
                        .init(color: .black, location: 0.90),
                        .init(color: .clear, location: 1.0)
                    ]),
                    startPoint: .top,
                    endPoint: .bottom
                )
            )
            .onChange(of: scrolledCardId) { _, newValue in
                if let newValue, store.activeMasterCard != newValue {
                    withAnimation(LiquidTokens.Motion.masterSnap) {
                        store.activeMasterCard = newValue
                    }
                }
            }
        }
    }

    @ViewBuilder
    private func hubIconButton(
        icon: String,
        accent: Color,
        badgeCount: Int,
        accessibilityLabel: String,
        action: @escaping () -> Void
    ) -> some View {
        Button {
            LiquidTokens.Haptics.light()
            action()
        } label: {
            ZStack(alignment: .topTrailing) {
                Image(systemName: icon)
                    .font(.system(size: 13, weight: .semibold))
                    .foregroundStyle(accent)
                    .frame(width: 32, height: 32)
                    .background(Circle().fill(LiquidTokens.Colors.cardSurface))
                    .overlay(Circle().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))

                if badgeCount > 0 {
                    Text("\(badgeCount)")
                        .font(.system(size: 9, weight: .bold).monospacedDigit())
                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                        .frame(width: 15, height: 15)
                        .background(Circle().fill(LiquidTokens.Colors.accentAlert))
                        .offset(x: 3, y: -3)
                }
            }
        }
        .buttonStyle(.plain)
        .accessibilityLabel(accessibilityLabel)
    }

    private func deckAccent(for kind: MasterCardKind) -> Color {
        LiquidTokens.Colors.auroraTint(for: kind)
    }
}

// MARK: - Card 1: Argent (Budget Pace Arc + 3D Titanium Virtual Card + Subscriptions Shield + Receipts)

private struct VaultPayMasterCard: View {
    @Bindable var store: LiquidCoreStore
    @State private var expandedCapSubId: String? = nil

    var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing) {
                cardHeader(
                    eyebrow: MasterCardKind.vaultPay.eyebrow,
                    title: MasterCardKind.vaultPay.title,
                    badge: "ÉQUILIBRÉ",
                    badgeColor: LiquidTokens.Colors.accentFinance
                )

                // Curved OLED Budget Pace Arc Gauge
                BudgetPaceArcView(
                    remainingMinor: store.vaultState.remainingToLiveMinor,
                    checkingMinor: store.vaultState.checkingBalanceMinor,
                    reservedMinor: store.vaultState.reservedBudgetMinor,
                    currency: store.vaultState.currency,
                    progress: store.vaultState.budgetPaceProgress
                )

                // Compact 7-Day Spending Sparkline (`Canvas`)
                SpendingSparklineCardView(
                    points: store.weeklySpendingPoints(),
                    currency: store.vaultState.currency,
                    frozenSavingsMinor: store.frozenSubscriptionsMonthlyMinor
                )

                // Interactive 3D-Tilting OLED Titanium Virtual Card
                TitaniumVirtualCardView(
                    maskedNumber: store.vaultState.activeSingleUseCardMask,
                    holderName: store.vaultState.cardHolderName,
                    isFrozen: store.vaultState.primaryCardFrozen,
                    onToggleFreeze: {
                        store.togglePrimaryCardFreeze()
                    },
                    onCopiedPan: {
                        store.showToast("Numéro de carte copié")
                    }
                )

                // Quick Financial Actions
                HStack(spacing: 8) {
                    quickIntentButton(
                        title: "Envoyer / Recevoir",
                        icon: "arrow.up.arrow.down.circle.fill",
                        accent: LiquidTokens.Colors.accentFinance
                    ) {
                        store.showQuickPaySheet = true
                    }

                    quickIntentButton(
                        title: "Partager note",
                        icon: "person.3.fill",
                        accent: LiquidTokens.Colors.accentAction
                    ) {
                        Task { await store.submitTelegraphicIntent("partager addition 84€") }
                    }
                }

                // Bouclier Abonnements with Live Cap Slider & Freeze Toggle
                VStack(alignment: .leading, spacing: 8) {
                    HStack {
                        Text("BOUCLIER ABONNEMENTS")
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        Spacer()
                        Text("\(store.vaultState.subscriptions.filter { $0.status.isFrozen }.count) GELÉ(S)")
                            .font(LiquidTokens.Typography.monoLabel)
                            .foregroundStyle(LiquidTokens.Colors.accentAlert)
                    }

                    ForEach(store.vaultState.subscriptions) { sub in
                        VStack(alignment: .leading, spacing: 8) {
                            HStack(spacing: 10) {
                                VStack(alignment: .leading, spacing: 2) {
                                    Text(sub.merchantName)
                                        .font(LiquidTokens.Typography.headline)
                                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    Text("••\(sub.virtualCardLast4) • \(sub.renewalDate) • \(sub.status.label)")
                                        .font(LiquidTokens.Typography.caption)
                                        .foregroundStyle(
                                            sub.status.isFrozen
                                                ? LiquidTokens.Colors.accentAlert
                                                : LiquidTokens.Colors.textSecondary
                                        )
                                }

                                Spacer(minLength: 4)

                                Text(LiquidCurrency.format(minor: sub.amountMinor, currency: sub.currency))
                                    .font(LiquidTokens.Typography.numericBody)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)

                                Button {
                                    withAnimation(LiquidTokens.Motion.microTap) {
                                        expandedCapSubId = (expandedCapSubId == sub.id) ? nil : sub.id
                                    }
                                } label: {
                                    Image(systemName: "slider.horizontal.3")
                                        .font(.system(size: 12, weight: .semibold))
                                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                                        .frame(width: 28, height: 28)
                                        .background(Circle().fill(LiquidTokens.Colors.canvasBackground))
                                        .overlay(Circle().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                                }
                                .buttonStyle(.plain)

                                Button {
                                    Task { await store.toggleSubscriptionFreeze(subscriptionId: sub.id) }
                                } label: {
                                    Text(sub.status.isFrozen ? "Réactiver" : "Geler")
                                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                                        .foregroundStyle(
                                            sub.status.isFrozen
                                                ? LiquidTokens.Colors.textPrimary
                                                : LiquidTokens.Colors.accentAlert
                                        )
                                        .padding(.horizontal, 9)
                                        .padding(.vertical, 6)
                                        .background(
                                            Capsule().fill(
                                                sub.status.isFrozen
                                                    ? LiquidTokens.Colors.accentAlert.opacity(0.28)
                                                    : LiquidTokens.Colors.canvasBackground
                                            )
                                        )
                                        .overlay(
                                            Capsule().strokeBorder(
                                                sub.status.isFrozen ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.cardBorder,
                                                lineWidth: 1
                                            )
                                        )
                                }
                                .buttonStyle(.plain)
                            }

                            if expandedCapSubId == sub.id {
                                let currentCapEur = Double(sub.status.capLimitMinor ?? max(sub.amountMinor + 500, 2000)) / 100.0
                                VStack(alignment: .leading, spacing: 4) {
                                    HStack {
                                        Text("Plafond mensuel de la carte")
                                            .font(LiquidTokens.Typography.caption)
                                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                        Spacer()
                                        Text(LiquidCurrency.format(minor: Int64(round(currentCapEur * 100)), currency: sub.currency))
                                            .font(LiquidTokens.Typography.monoLabel)
                                            .foregroundStyle(LiquidTokens.Colors.accentFinance)
                                    }
                                    Slider(
                                        value: Binding(
                                            get: { currentCapEur },
                                            set: { newVal in
                                                let minor = Int64(round(newVal * 100))
                                                Task { await store.capSubscription(subscriptionId: sub.id, limitMinor: minor) }
                                            }
                                        ),
                                        in: 5...120,
                                        step: 1
                                    )
                                    .tint(LiquidTokens.Colors.accentFinance)
                                }
                                .padding(.top, 4)
                            }
                        }
                        .padding(12)
                        .background(
                            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                                .fill(LiquidTokens.Colors.cardElevated)
                        )
                    }
                }

                // Derniers mouvements (Clickable -> Digital Receipt Sheet)
                if !store.vaultState.recentTransactions.isEmpty {
                    VStack(alignment: .leading, spacing: 8) {
                        Text("DERNIERS MOUVEMENTS")
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)

                        ForEach(store.vaultState.recentTransactions) { tx in
                            Button {
                                LiquidTokens.Haptics.light()
                                store.selectedReceiptTransaction = tx
                            } label: {
                                HStack(spacing: 10) {
                                    VStack(alignment: .leading, spacing: 2) {
                                        Text(tx.merchantName)
                                            .font(LiquidTokens.Typography.headline)
                                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                        Text("\(tx.category) • \(tx.timestampLabel)")
                                            .font(LiquidTokens.Typography.caption)
                                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    }
                                    Spacer()
                                    Text("-\(LiquidCurrency.format(minor: tx.amountMinor, currency: tx.currency))")
                                        .font(LiquidTokens.Typography.numericBody)
                                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    Image(systemName: "chevron.right")
                                        .font(.system(size: 11, weight: .semibold))
                                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                }
                                .padding(12)
                                .background(
                                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                                        .fill(LiquidTokens.Colors.cardElevated)
                                )
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
            }
            .padding(LiquidTokens.Layout.cardPadding)
        }
        .liquidCardSurface()
    }
}

/// Curved OLED Semicircular Budget Pace Gauge (`Path` arc stroke).
private struct BudgetPaceArcView: View {
    let remainingMinor: Int64
    let checkingMinor: Int64
    let reservedMinor: Int64
    let currency: String
    let progress: Double

    var body: some View {
        VStack(spacing: 10) {
            ZStack {
                // Background Arc Track
                ArcGaugeShape(progress: 1.0)
                    .stroke(
                        LiquidTokens.Colors.cardBorder,
                        style: StrokeStyle(lineWidth: 10, lineCap: .round)
                    )
                    .frame(height: 104)

                // Active Emerald-to-Blue Pace Arc
                ArcGaugeShape(progress: progress)
                    .stroke(
                        LinearGradient(
                            colors: [LiquidTokens.Colors.accentAction, LiquidTokens.Colors.accentFinance],
                            startPoint: .leading,
                            endPoint: .trailing
                        ),
                        style: StrokeStyle(lineWidth: 10, lineCap: .round)
                    )
                    .frame(height: 104)

                VStack(spacing: 3) {
                    Text("RESTE À VIVRE")
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    Text(LiquidCurrency.format(minor: remainingMinor, currency: currency))
                        .font(LiquidTokens.Typography.displayMetric)
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                    Text("Rythme maîtrisé • \(Int(round(progress * 100))) % disponible")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                }
                .offset(y: 16)
            }

            HStack(spacing: 12) {
                Label(
                    "Compte \(LiquidCurrency.format(minor: checkingMinor, currency: currency))",
                    systemImage: "building.columns.fill"
                )
                Spacer()
                Label(
                    "Réservé \(LiquidCurrency.format(minor: reservedMinor, currency: currency))",
                    systemImage: "lock.fill"
                )
            }
            .font(LiquidTokens.Typography.caption)
            .foregroundStyle(LiquidTokens.Colors.textSecondary)
        }
        .padding(14)
        .background(
            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                .fill(LiquidTokens.Colors.cardElevated)
        )
    }
}

private struct ArcGaugeShape: Shape {
    var progress: Double

    var animatableData: Double {
        get { progress }
        set { progress = newValue }
    }

    func path(in rect: CGRect) -> Path {
        let clamped = min(1.0, max(0.0, progress))
        let radius = min(rect.width * 0.44, rect.height * 0.90)
        let center = CGPoint(x: rect.midX, y: rect.maxY - 6)
        var path = Path()
        path.addArc(
            center: center,
            radius: radius,
            startAngle: .degrees(185),
            endAngle: .degrees(185 + 170 * clamped),
            clockwise: false
        )
        return path
    }
}

/// Interactive 3D-Tilting OLED Titanium Virtual Card (`rotation3DEffect` + Specular Sheen + Tap-to-Reveal PAN/CVV + Frost Freeze Overlay).
private struct TitaniumVirtualCardView: View {
    let maskedNumber: String
    let holderName: String
    let isFrozen: Bool
    let onToggleFreeze: () -> Void
    let onCopiedPan: () -> Void

    @State private var tiltX: Double = 0
    @State private var tiltY: Double = 0
    @State private var revealNumber: Bool = false
    @State private var copiedPan: Bool = false

    var body: some View {
        ZStack {
            // Brushed OLED Titanium Surface
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .fill(
                    LinearGradient(
                        colors: isFrozen
                            ? [Color(hex: 0x0F2038), Color(hex: 0x162C4A), Color(hex: 0x0B1526)]
                            : [Color(hex: 0x1B253B), Color(hex: 0x111829), Color(hex: 0x0A0F1D)],
                        startPoint: .topLeading,
                        endPoint: .bottomTrailing
                    )
                )

            // Dynamic Specular Sheen responding to 3D Drag Tilt
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .fill(
                    RadialGradient(
                        colors: [
                            LiquidTokens.Colors.textPrimary.opacity(0.16),
                            Color.clear
                        ],
                        center: UnitPoint(
                            x: min(0.95, max(0.05, 0.5 + tiltY / 24.0)),
                            y: min(0.95, max(0.05, 0.35 - tiltX / 24.0))
                        ),
                        startRadius: 8,
                        endRadius: 170
                    )
                )

            // Card Content
            VStack(alignment: .leading, spacing: 12) {
                HStack {
                    HStack(spacing: 6) {
                        QelyaMarkView(size: 18)
                        Text("QELYA • TITANE")
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        Image(systemName: "wave.3.right")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(LiquidTokens.Colors.accentAction)
                    }
                    Spacer()
                    Text(isFrozen ? "GELÉE" : "ACTIVE")
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(isFrozen ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.accentFinance)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(LiquidTokens.Colors.canvasBackground.opacity(0.8)))
                }

                // Tap-to-reveal Masked PAN & CVV with haptic feedback
                Button {
                    LiquidTokens.Haptics.medium()
                    withAnimation(LiquidTokens.Motion.microTap) {
                        revealNumber.toggle()
                    }
                } label: {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(revealNumber ? "4532  8910  4421  7741" : maskedNumber)
                            .font(.system(size: 18, weight: .semibold, design: .monospaced))
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            .contentTransition(.numericText())
                        Text(revealNumber ? "Toucher pour masquer" : "Toucher pour révéler numéro & CVV")
                            .font(.system(size: 10, weight: .medium))
                            .foregroundStyle(LiquidTokens.Colors.accentAction.opacity(0.85))
                    }
                }
                .buttonStyle(.plain)

                HStack(alignment: .bottom) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(holderName)
                            .font(LiquidTokens.Typography.monoLabel)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        Text("EXP 09/29 • CVV \(revealNumber ? "418" : "•••")")
                            .font(LiquidTokens.Typography.monoLabel)
                            .foregroundStyle(revealNumber ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textSecondary)
                    }

                    Spacer()

                    HStack(spacing: 8) {
                        if revealNumber {
                            Button {
                                UIPasteboard.general.string = "4532891044217741"
                                LiquidTokens.Haptics.success()
                                copiedPan = true
                                onCopiedPan()
                                Task { @MainActor in
                                    try? await Task.sleep(for: .seconds(1.8))
                                    copiedPan = false
                                }
                            } label: {
                                Image(systemName: copiedPan ? "checkmark" : "doc.on.doc")
                                    .font(.system(size: 11, weight: .semibold))
                                    .foregroundStyle(copiedPan ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textPrimary)
                                    .frame(width: 30, height: 30)
                                    .background(Circle().fill(LiquidTokens.Colors.canvasBackground.opacity(0.75)))
                            }
                            .buttonStyle(.plain)
                            .accessibilityLabel("Copier le numéro de carte")
                        }

                        Button {
                            LiquidTokens.Haptics.medium()
                            withAnimation(LiquidTokens.Motion.microTap) {
                                revealNumber.toggle()
                            }
                        } label: {
                            Image(systemName: revealNumber ? "eye.slash.fill" : "eye.fill")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .frame(width: 30, height: 30)
                                .background(Circle().fill(LiquidTokens.Colors.canvasBackground.opacity(0.75)))
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(revealNumber ? "Masquer les chiffres" : "Révéler les chiffres")

                        Button(action: onToggleFreeze) {
                            Image(systemName: isFrozen ? "flame.fill" : "snowflake")
                                .font(.system(size: 12, weight: .semibold))
                                .foregroundStyle(isFrozen ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.accentAction)
                                .frame(width: 30, height: 30)
                                .background(Circle().fill(LiquidTokens.Colors.canvasBackground.opacity(0.75)))
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(isFrozen ? "Réactiver la carte" : "Geler la carte")
                    }
                }
            }
            .padding(18)

            // Frost Freeze Overlay when Card is Frozen
            if isFrozen {
                RoundedRectangle(cornerRadius: 20, style: .continuous)
                    .fill(LiquidTokens.Colors.accentAction.opacity(0.12))
                    .overlay(
                        HStack(spacing: 6) {
                            Image(systemName: "snowflake")
                            Text("Carte temporairement gelée")
                        }
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        .padding(.horizontal, 12)
                        .padding(.vertical, 6)
                        .background(Capsule().fill(LiquidTokens.Colors.canvasBackground.opacity(0.88)))
                        .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentAction.opacity(0.6), lineWidth: 1))
                    )
                    .allowsHitTesting(false)
            }
        }
        .frame(height: 164)
        .overlay(
            RoundedRectangle(cornerRadius: 20, style: .continuous)
                .strokeBorder(
                    isFrozen ? LiquidTokens.Colors.accentAction.opacity(0.75) : LiquidTokens.Colors.cardBorder,
                    lineWidth: 1.2
                )
        )
        .rotation3DEffect(.degrees(tiltX), axis: (x: 1, y: 0, z: 0), perspective: 0.55)
        .rotation3DEffect(.degrees(tiltY), axis: (x: 0, y: 1, z: 0), perspective: 0.55)
        .gesture(
            DragGesture(minimumDistance: 2)
                .onChanged { value in
                    let dx = Double(value.translation.width)
                    let dy = Double(value.translation.height)
                    tiltY = min(12, max(-12, dx / 10.0))
                    tiltX = min(12, max(-12, -dy / 10.0))
                }
                .onEnded { _ in
                    withAnimation(LiquidTokens.Motion.masterSnap) {
                        tiltX = 0
                        tiltY = 0
                    }
                }
        )
    }
}

// MARK: - Card 2: Temps (Ambient Weather Strip + RER A iMessage Preview + Add Moment)

private struct LivingTimelineMasterCard: View {
    @Bindable var store: LiquidCoreStore
    @State private var showAddEventSheet: Bool = false
    @State private var newEventTime: String = "16:30"
    @State private var newEventTitle: String = ""
    @State private var newEventLocation: String = ""

    private var nextEvent: TimelineEventItem? {
        store.timelineState.events.first(where: { !$0.isCompleted })
    }

    var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing) {
                HStack(alignment: .top) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(MasterCardKind.livingTimeline.eyebrow)
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        Text(MasterCardKind.livingTimeline.title)
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }
                    Spacer()
                    Button {
                        LiquidTokens.Haptics.light()
                        showAddEventSheet = true
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "plus")
                            Text("Moment")
                        }
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(Capsule().fill(LiquidTokens.Colors.accentAction.opacity(0.14)))
                        .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentAction.opacity(0.45), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }

                // Ambient Next-Moment + Weather Strip
                Button {
                    Task { await store.submitTelegraphicIntent("météo paris") }
                } label: {
                    HStack(spacing: 12) {
                        HStack(spacing: 7) {
                            Image(systemName: store.timelineState.weatherIcon)
                                .font(.system(size: 18, weight: .semibold))
                                .foregroundStyle(LiquidTokens.Colors.accentAlert)
                            Text("\(store.timelineState.weatherTempC)°")
                                .font(LiquidTokens.Typography.numericBody)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        }

                        Divider()
                            .frame(height: 22)
                            .overlay(LiquidTokens.Colors.cardBorder)

                        VStack(alignment: .leading, spacing: 2) {
                            Text(nextEvent.map { "Prochain : \($0.timeLabel) • \($0.title)" } ?? "Journée libre")
                                .font(LiquidTokens.Typography.caption.weight(.semibold))
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .lineLimit(1)
                            Text(store.timelineState.weatherStripSummary)
                                .font(.system(size: 11, weight: .medium))
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }

                        Spacer()

                        Image(systemName: "chevron.right")
                            .font(.system(size: 11, weight: .semibold))
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    }
                    .padding(12)
                    .background(
                        RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                            .fill(LiquidTokens.Colors.cardElevated)
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                            .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
                    )
                }
                .buttonStyle(.plain)

                // RER A Delay Alert + iMessage-style Sent Preview Bubble
                if let delaySummary = store.timelineState.activeDelaySummary {
                    VStack(alignment: .leading, spacing: 10) {
                        HStack {
                            Image(systemName: "exclamationmark.triangle.fill")
                                .foregroundStyle(LiquidTokens.Colors.accentAlert)
                            Text("MARGE DYNAMIQUE : +\(store.timelineState.dynamicMarginMinutes) MIN")
                                .font(LiquidTokens.Typography.eyebrow)
                                .foregroundStyle(LiquidTokens.Colors.accentAlert)
                            Spacer()
                        }

                        Text(delaySummary)
                            .font(LiquidTokens.Typography.body)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)

                        if let sentMessage = store.timelineState.sentMessagePreview {
                            // iMessage-style Sent Preview Bubble
                            VStack(alignment: .trailing, spacing: 4) {
                                Text(sentMessage)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 9)
                                    .background(
                                        RoundedRectangle(cornerRadius: 16, style: .continuous)
                                            .fill(LiquidTokens.Colors.accentAction)
                                    )
                                HStack(spacing: 4) {
                                    Image(systemName: "checkmark.circle.fill")
                                        .font(.system(size: 10))
                                    Text("Envoyé à Camille • À l'instant")
                                }
                                .font(.system(size: 10, weight: .semibold))
                                .foregroundStyle(LiquidTokens.Colors.accentFinance)
                            }
                            .frame(maxWidth: .infinity, alignment: .trailing)
                        }

                        HStack(spacing: 8) {
                            Button {
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    store.sendRerDelayMessageToCamille()
                                }
                            } label: {
                                HStack(spacing: 5) {
                                    Image(systemName: "message.fill")
                                    Text(store.timelineState.sentMessagePreview == nil ? "Prévenir Camille" : "Renvoyer")
                                }
                                .font(LiquidTokens.Typography.caption.weight(.semibold))
                                .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 8)
                                .background(Capsule().fill(LiquidTokens.Colors.accentAction))
                            }
                            .buttonStyle(.plain)

                            Button {
                                LiquidLiveActivityManager.shared.startTransitAlert(
                                    lineSummary: "RER A +12 min • Châtelet",
                                    marginMinutes: store.timelineState.dynamicMarginMinutes
                                )
                                Task { await store.submitTelegraphicIntent("rer trajet ligne 14") }
                            } label: {
                                HStack(spacing: 5) {
                                    Image(systemName: "arrow.triangle.branch")
                                    Text("Itinéraire L14")
                                }
                                .font(LiquidTokens.Typography.caption.weight(.semibold))
                                .foregroundStyle(LiquidTokens.Colors.accentAlert)
                                .padding(.horizontal, 12)
                                .padding(.vertical, 8)
                                .background(Capsule().fill(LiquidTokens.Colors.accentAlert.opacity(0.16)))
                                .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentAlert.opacity(0.6), lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(14)
                    .background(
                        RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                            .fill(LiquidTokens.Colors.accentAlert.opacity(0.09))
                    )
                    .overlay(
                        RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                            .strokeBorder(LiquidTokens.Colors.accentAlert.opacity(0.5), lineWidth: 1)
                    )
                }

                // Chronological Stream
                VStack(spacing: 10) {
                    ForEach(store.timelineState.events) { event in
                        HStack(alignment: .top, spacing: 12) {
                            VStack(spacing: 4) {
                                Text(event.timeLabel)
                                    .font(LiquidTokens.Typography.numericBody)
                                    .foregroundStyle(event.isCompleted ? LiquidTokens.Colors.textSecondary : LiquidTokens.Colors.textPrimary)
                                Text("+\(event.transitMarginMin)m")
                                    .font(LiquidTokens.Typography.monoLabel)
                                    .foregroundStyle(LiquidTokens.Colors.accent(for: event.status))
                            }
                            .frame(width: 52, alignment: .leading)

                            VStack(alignment: .leading, spacing: 4) {
                                Text(event.title)
                                    .font(LiquidTokens.Typography.headline)
                                    .foregroundStyle(event.isCompleted ? LiquidTokens.Colors.textSecondary : LiquidTokens.Colors.textPrimary)
                                    .strikethrough(event.isCompleted)
                                Text(event.location)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)

                                if let corrective = event.correctiveAction {
                                    Button {
                                        if corrective.lowercased().contains("camille") {
                                            withAnimation(LiquidTokens.Motion.microTap) {
                                                store.sendRerDelayMessageToCamille()
                                            }
                                        } else {
                                            Task { await store.submitTelegraphicIntent("rer trajet ligne 14") }
                                        }
                                    } label: {
                                        Text(corrective)
                                            .font(LiquidTokens.Typography.caption.weight(.semibold))
                                            .foregroundStyle(LiquidTokens.Colors.accent(for: event.status))
                                            .padding(.horizontal, 10)
                                            .padding(.vertical, 5)
                                            .background(Capsule().fill(LiquidTokens.Colors.accent(for: event.status).opacity(0.16)))
                                    }
                                    .buttonStyle(.plain)
                                    .padding(.top, 2)
                                }
                            }
                            Spacer()
                        }
                        .padding(12)
                        .background(
                            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                                .fill(LiquidTokens.Colors.cardElevated)
                        )
                    }
                }
            }
            .padding(LiquidTokens.Layout.cardPadding)
        }
        .liquidCardSurface()
        .sheet(isPresented: $showAddEventSheet) {
            NavigationStack {
                ZStack {
                    LiquidTokens.Colors.canvasBackground.ignoresSafeArea()
                    VStack(spacing: 14) {
                        sheetTextField(label: "Heure", placeholder: "16:30", text: $newEventTime)
                        sheetTextField(label: "Titre du moment", placeholder: "Café avec Sofia", text: $newEventTitle)
                        sheetTextField(label: "Lieu", placeholder: "Le Marais, Paris", text: $newEventLocation)

                        Button {
                            guard !newEventTitle.trimmingCharacters(in: .whitespaces).isEmpty else { return }
                            Task {
                                await store.addTimelineEvent(
                                    timeLabel: newEventTime.isEmpty ? "16:30" : newEventTime,
                                    title: newEventTitle,
                                    location: newEventLocation
                                )
                                newEventTitle = ""
                                newEventLocation = ""
                                showAddEventSheet = false
                            }
                        } label: {
                            Text("Ajouter à aujourd'hui")
                                .font(LiquidTokens.Typography.headline)
                                .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 14)
                                .background(RoundedRectangle(cornerRadius: 14).fill(LiquidTokens.Colors.accentAction))
                        }
                        .buttonStyle(.plain)
                        Spacer()
                    }
                    .padding(20)
                }
                .navigationTitle("+ Ajouter un moment")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Fermer") { showAddEventSheet = false }
                            .foregroundStyle(LiquidTokens.Colors.accentAction)
                    }
                }
            }
            .presentationDetents([.medium])
            .preferredColorScheme(.dark)
        }
    }
}

// MARK: - Card 3: Projets (15-min Focus Sprint Timer + Radial Progress Rings + Nouveau Projet)

private struct ExecutionDeckMasterCard: View {
    @Bindable var store: LiquidCoreStore
    @State private var showAddProjectSheet: Bool = false
    @State private var newTitle: String = ""
    @State private var newCategory: String = "Personnel"
    @State private var newNextAction: String = ""
    @State private var newDueHint: String = "Cette semaine"

    private var formattedFocusClock: String {
        let mins = store.focusSprintRemainingSeconds / 60
        let secs = store.focusSprintRemainingSeconds % 60
        return String(format: "%02d:%02d", mins, secs)
    }

    private var focusProgress: Double {
        let total = max(1, store.focusSprintTotalSeconds)
        return 1.0 - (Double(store.focusSprintRemainingSeconds) / Double(total))
    }

    var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing) {
                HStack(alignment: .top) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(MasterCardKind.executionDeck.eyebrow)
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        Text(MasterCardKind.executionDeck.title)
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }
                    Spacer()
                    Button {
                        LiquidTokens.Haptics.light()
                        showAddProjectSheet = true
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "plus")
                            Text("Projet")
                        }
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(Capsule().fill(LiquidTokens.Colors.accentAction.opacity(0.14)))
                        .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentAction.opacity(0.45), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }

                // Built-in Live 15-Min Focus Sprint Timer
                HStack(spacing: 14) {
                    ZStack {
                        Circle()
                            .stroke(LiquidTokens.Colors.cardBorder, lineWidth: 5)
                            .frame(width: 62, height: 62)
                        Circle()
                            .trim(from: 0, to: max(0.04, focusProgress))
                            .stroke(
                                store.focusSprintRunning ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAction,
                                style: StrokeStyle(lineWidth: 5, lineCap: .round)
                            )
                            .rotationEffect(.degrees(-90))
                            .frame(width: 62, height: 62)
                        Text(formattedFocusClock)
                            .font(.system(size: 13, weight: .bold).monospacedDigit())
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }

                    VStack(alignment: .leading, spacing: 3) {
                        Text("SPRINT FOCUS • 15 MIN")
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(store.focusSprintRunning ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAction)
                        Text(store.focusSprintProjectTitle)
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            .lineLimit(1)
                        Text(store.focusSprintRunning ? "En cours • Affiché sur Dynamic Island" : "Une seule action concrète, zéro distraction")
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            .lineLimit(1)
                    }

                    Spacer(minLength: 4)

                    HStack(spacing: 6) {
                        Button {
                            store.startOrPauseFocusSprint()
                        } label: {
                            Image(systemName: store.focusSprintRunning ? "pause.fill" : "play.fill")
                                .font(.system(size: 14, weight: .bold))
                                .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                .frame(width: 36, height: 36)
                                .background(Circle().fill(store.focusSprintRunning ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.accentAction))
                        }
                        .buttonStyle(.plain)

                        if store.focusSprintRemainingSeconds < store.focusSprintTotalSeconds {
                            Button {
                                store.resetFocusSprint()
                            } label: {
                                Image(systemName: "arrow.counterclockwise")
                                    .font(.system(size: 12, weight: .bold))
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    .frame(width: 32, height: 32)
                                    .background(Circle().fill(LiquidTokens.Colors.canvasBackground))
                                    .overlay(Circle().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                .padding(14)
                .background(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(LiquidTokens.Colors.cardElevated)
                )
                .overlay(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .strokeBorder(
                            store.focusSprintRunning ? LiquidTokens.Colors.accentFinance.opacity(0.6) : LiquidTokens.Colors.cardBorder,
                            lineWidth: 1
                        )
                )

                // Consumer Projects with Radial Progress Rings
                VStack(spacing: 12) {
                    ForEach(store.executionProjects) { project in
                        VStack(alignment: .leading, spacing: 10) {
                            HStack(spacing: 12) {
                                // Radial Progress Ring
                                ZStack {
                                    Circle()
                                        .stroke(LiquidTokens.Colors.cardBorder, lineWidth: 4)
                                        .frame(width: 44, height: 44)
                                    Circle()
                                        .trim(from: 0, to: CGFloat(project.progressPct) / 100.0)
                                        .stroke(
                                            project.completed ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAction,
                                            style: StrokeStyle(lineWidth: 4, lineCap: .round)
                                        )
                                        .rotationEffect(.degrees(-90))
                                        .frame(width: 44, height: 44)
                                    Text("\(project.progressPct)%")
                                        .font(.system(size: 10, weight: .bold).monospacedDigit())
                                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                }

                                VStack(alignment: .leading, spacing: 2) {
                                    HStack(spacing: 6) {
                                        Text(project.category.uppercased())
                                            .font(.system(size: 10, weight: .bold))
                                            .foregroundStyle(LiquidTokens.Colors.accentAction)
                                        Text("• \(project.dueHint)")
                                            .font(.system(size: 11, weight: .medium))
                                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    }
                                    Text(project.title)
                                        .font(LiquidTokens.Typography.headline)
                                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                }

                                Spacer()

                                Button {
                                    store.startOrPauseFocusSprint(projectTitle: project.title)
                                } label: {
                                    Image(systemName: "timer")
                                        .font(.system(size: 13, weight: .semibold))
                                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                                        .frame(width: 30, height: 30)
                                        .background(Circle().fill(LiquidTokens.Colors.canvasBackground))
                                        .overlay(Circle().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                                }
                                .buttonStyle(.plain)
                            }

                            // Next Concrete Micro-Action Toggle
                            Button {
                                Task { await store.toggleExecutionMicroAction(projectId: project.id) }
                            } label: {
                                HStack(alignment: .top, spacing: 10) {
                                    Image(systemName: project.completed ? "checkmark.circle.fill" : "circle")
                                        .font(.system(size: 18, weight: .semibold))
                                        .foregroundStyle(
                                            project.completed
                                                ? LiquidTokens.Colors.accentFinance
                                                : LiquidTokens.Colors.accentAction
                                        )

                                    Text(project.nextMicroAction)
                                        .font(LiquidTokens.Typography.body)
                                        .foregroundStyle(
                                            project.completed
                                                ? LiquidTokens.Colors.textSecondary
                                                : LiquidTokens.Colors.textPrimary
                                        )
                                        .strikethrough(project.completed, color: LiquidTokens.Colors.textSecondary)
                                        .multilineTextAlignment(.leading)

                                    Spacer(minLength: 4)
                                }
                                .padding(10)
                                .background(
                                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                                        .fill(LiquidTokens.Colors.canvasBackground.opacity(0.72))
                                )
                                .overlay(
                                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                                        .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
                                )
                            }
                            .buttonStyle(.plain)
                        }
                        .padding(14)
                        .background(
                            RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                                .fill(LiquidTokens.Colors.cardElevated)
                        )
                    }
                }
            }
            .padding(LiquidTokens.Layout.cardPadding)
        }
        .liquidCardSurface()
        .sheet(isPresented: $showAddProjectSheet) {
            NavigationStack {
                ZStack {
                    LiquidTokens.Colors.canvasBackground.ignoresSafeArea()
                    VStack(spacing: 14) {
                        sheetTextField(label: "Nom du projet", placeholder: "Ex. Appartement Montmartre", text: $newTitle)
                        sheetTextField(label: "Catégorie", placeholder: "Voyage, Travail, Sport…", text: $newCategory)
                        sheetTextField(label: "Prochaine micro-action", placeholder: "Ex. Envoyer le dossier", text: $newNextAction)
                        sheetTextField(label: "Échéance", placeholder: "Vendredi", text: $newDueHint)

                        Button {
                            guard !newTitle.trimmingCharacters(in: .whitespaces).isEmpty else { return }
                            Task {
                                await store.addExecutionProject(
                                    title: newTitle,
                                    category: newCategory.isEmpty ? "Personnel" : newCategory,
                                    nextAction: newNextAction.isEmpty ? "Définir la première étape" : newNextAction,
                                    dueHint: newDueHint
                                )
                                newTitle = ""
                                newNextAction = ""
                                showAddProjectSheet = false
                            }
                        } label: {
                            Text("Créer le projet")
                                .font(LiquidTokens.Typography.headline)
                                .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 14)
                                .background(RoundedRectangle(cornerRadius: 14).fill(LiquidTokens.Colors.accentAction))
                        }
                        .buttonStyle(.plain)
                        Spacer()
                    }
                    .padding(20)
                }
                .navigationTitle("+ Nouveau projet")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Fermer") { showAddProjectSheet = false }
                            .foregroundStyle(LiquidTokens.Colors.accentAction)
                    }
                }
            }
            .presentationDetents([.medium])
            .preferredColorScheme(.dark)
        }
    }
}

// MARK: - Card 4: Autour (Interactive OLED Marais Map + Filters + Place Preview + Transit + Rentrer chez moi)

private struct SpatialRadarMasterCard: View {
    @Bindable var store: LiquidCoreStore
    @State private var selectedCategory: String = "Tout"
    @State private var previewedPin: SpatialServicePin? = nil

    private let categories = ["Tout", "Manger", "Transports", "Boutiques"]

    private var filteredPins: [SpatialServicePin] {
        if selectedCategory == "Tout" { return store.spatialPins }
        return store.spatialPins.filter { $0.category == selectedCategory }
    }

    var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing) {
                HStack(alignment: .top) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text(MasterCardKind.spatialRadar.eyebrow)
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        Text(MasterCardKind.spatialRadar.title)
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }
                    Spacer()
                    Button {
                        LiquidTokens.Haptics.light()
                        Task { await store.submitTelegraphicIntent("rentrer chez moi") }
                    } label: {
                        HStack(spacing: 5) {
                            Image(systemName: "house.fill")
                            Text("Rentrer chez moi")
                        }
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 6)
                        .background(Capsule().fill(LiquidTokens.Colors.accentFinance.opacity(0.14)))
                        .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentFinance.opacity(0.45), lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }

                // Category Filter Pills
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 7) {
                        ForEach(categories, id: \.self) { category in
                            let active = selectedCategory == category
                            Button {
                                LiquidTokens.Haptics.light()
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    selectedCategory = category
                                    if let prev = previewedPin, category != "Tout", prev.category != category {
                                        previewedPin = nil
                                    }
                                }
                            } label: {
                                Text(category)
                                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                                    .foregroundStyle(active ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.textSecondary)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 6)
                                    .background(Capsule().fill(active ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.cardElevated))
                                    .overlay(Capsule().strokeBorder(active ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.cardBorder, lineWidth: 1))
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }

                // Interactive Dark OLED Canvas Marais Map + Floating Place Preview
                ZStack(alignment: .bottom) {
                    MaraisInteractiveMapCanvas(
                        pins: filteredPins,
                        selectedPinId: previewedPin?.id
                    ) { pin in
                        LiquidTokens.Haptics.light()
                        withAnimation(LiquidTokens.Motion.microTap) {
                            previewedPin = pin
                        }
                    }
                    .frame(height: 214)

                    if let pin = previewedPin {
                        HStack(spacing: 10) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(pin.name)
                                    .font(LiquidTokens.Typography.headline)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                Text("\(pin.address) • \(pin.etaMinutes) min à pied")
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    .lineLimit(1)
                            }
                            Spacer()
                            Button {
                                LiquidTokens.Haptics.medium()
                                Task { await store.submitTelegraphicIntent(pin.launchIntent) }
                            } label: {
                                Text("Ouvrir")
                                    .font(LiquidTokens.Typography.caption.weight(.bold))
                                    .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                    .padding(.horizontal, 12)
                                    .padding(.vertical, 7)
                                    .background(Capsule().fill(LiquidTokens.Colors.accentFinance))
                            }
                            .buttonStyle(.plain)

                            Button {
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    previewedPin = nil
                                }
                            } label: {
                                Image(systemName: "xmark")
                                    .font(.system(size: 11, weight: .bold))
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                    .frame(width: 24, height: 24)
                            }
                            .buttonStyle(.plain)
                        }
                        .padding(11)
                        .liquidCardSurface(cornerRadius: 16, borderColor: LiquidTokens.Colors.accentFinance.opacity(0.6))
                        .padding(10)
                        .transition(.move(edge: .bottom).combined(with: .opacity))
                    }
                }

                // Live Transit Rows
                VStack(alignment: .leading, spacing: 8) {
                    Text("TRANSPORTS EN DIRECT")
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)

                    ForEach(store.transitNearby) { line in
                        Button {
                            Task { await store.submitTelegraphicIntent("rer trajet ligne 14") }
                        } label: {
                            HStack(spacing: 10) {
                                Text(line.line)
                                    .font(LiquidTokens.Typography.caption.weight(.bold))
                                    .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                    .padding(.horizontal, 8)
                                    .padding(.vertical, 4)
                                    .background(Capsule().fill(LiquidTokens.Colors.accent(for: line.tone)))

                                VStack(alignment: .leading, spacing: 2) {
                                    Text(line.station)
                                        .font(LiquidTokens.Typography.body.weight(.semibold))
                                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    Text(line.statusLabel)
                                        .font(LiquidTokens.Typography.caption)
                                        .foregroundStyle(LiquidTokens.Colors.accent(for: line.tone))
                                }

                                Spacer()

                                Text("\(line.etaMinutes) min")
                                    .font(LiquidTokens.Typography.numericBody)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            }
                            .padding(11)
                            .background(
                                RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                                    .fill(LiquidTokens.Colors.cardElevated)
                            )
                        }
                        .buttonStyle(.plain)
                    }
                }
            }
            .padding(LiquidTokens.Layout.cardPadding)
        }
        .liquidCardSurface()
    }
}

private struct MaraisInteractiveMapCanvas: View {
    let pins: [SpatialServicePin]
    let selectedPinId: String?
    let onSelectPin: (SpatialServicePin) -> Void

    var body: some View {
        GeometryReader { geo in
            ZStack {
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .fill(LiquidTokens.Colors.canvasBackground)

                Canvas { context, size in
                    let center = CGPoint(x: size.width * 0.50, y: size.height * 0.50)

                    // Stylized Marais Parisian streets
                    for idx in 1..<6 {
                        let x = size.width * CGFloat(idx) / 6.0
                        var vStreet = Path()
                        vStreet.move(to: CGPoint(x: x, y: 0))
                        vStreet.addLine(to: CGPoint(x: x - 14, y: size.height))
                        context.stroke(vStreet, with: .color(LiquidTokens.Colors.cardBorder.opacity(0.45)), lineWidth: 1)
                    }
                    for idx in 1..<5 {
                        let y = size.height * CGFloat(idx) / 5.0
                        var hStreet = Path()
                        hStreet.move(to: CGPoint(x: 0, y: y))
                        hStreet.addLine(to: CGPoint(x: size.width, y: y + 10))
                        context.stroke(hStreet, with: .color(LiquidTokens.Colors.cardBorder.opacity(0.45)), lineWidth: 1)
                    }

                    // Stylized Seine river curve at bottom
                    var seine = Path()
                    seine.move(to: CGPoint(x: 0, y: size.height * 0.90))
                    seine.addQuadCurve(
                        to: CGPoint(x: size.width, y: size.height * 0.84),
                        control: CGPoint(x: size.width * 0.52, y: size.height * 0.98)
                    )
                    context.stroke(seine, with: .color(LiquidTokens.Colors.accentAction.opacity(0.28)), lineWidth: 8)

                    // Concentric radar range rings
                    for radius in [36.0, 72.0, 108.0] {
                        let rect = CGRect(x: center.x - radius, y: center.y - radius, width: radius * 2, height: radius * 2)
                        context.stroke(Path(ellipseIn: rect), with: .color(LiquidTokens.Colors.accentAction.opacity(0.22)), lineWidth: 1)
                    }

                    // User position halo + dot
                    let haloRect = CGRect(x: center.x - 11, y: center.y - 11, width: 22, height: 22)
                    context.fill(Path(ellipseIn: haloRect), with: .color(LiquidTokens.Colors.accentAction.opacity(0.25)))
                    let userRect = CGRect(x: center.x - 5, y: center.y - 5, width: 10, height: 10)
                    context.fill(Path(ellipseIn: userRect), with: .color(LiquidTokens.Colors.accentAction))
                }

                // Interactive Place Markers
                ForEach(pins) { pin in
                    let isSelected = selectedPinId == pin.id
                    let point = CGPoint(x: geo.size.width * pin.mapX, y: geo.size.height * pin.mapY)
                    Button {
                        onSelectPin(pin)
                    } label: {
                        HStack(spacing: 4) {
                            Circle()
                                .fill(pin.highlight || isSelected ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAction)
                                .frame(width: 6, height: 6)
                            Text(pin.name.components(separatedBy: " ").first ?? pin.name)
                                .font(LiquidTokens.Typography.caption.weight(.semibold))
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            Text(pin.priceHint)
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.accentFinance)
                        }
                        .padding(.horizontal, 9)
                        .padding(.vertical, 5)
                        .background(Capsule().fill(LiquidTokens.Colors.cardSurface.opacity(0.95)))
                        .overlay(
                            Capsule().strokeBorder(
                                isSelected ? LiquidTokens.Colors.accentFinance : (pin.highlight ? LiquidTokens.Colors.accentFinance.opacity(0.7) : LiquidTokens.Colors.cardBorder),
                                lineWidth: isSelected ? 1.5 : 1
                            )
                        )
                    }
                    .buttonStyle(.plain)
                    .position(point)
                }
            }
            .overlay(
                RoundedRectangle(cornerRadius: 16, style: .continuous)
                    .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
            )
            .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
        }
    }
}

// MARK: - Shared Card Chrome Helpers

@ViewBuilder
private func cardHeader(eyebrow: String, title: String, badge: String, badgeColor: Color) -> some View {
    HStack(alignment: .top) {
        VStack(alignment: .leading, spacing: 3) {
            Text(eyebrow)
                .font(LiquidTokens.Typography.eyebrow)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)
            Text(title)
                .font(LiquidTokens.Typography.cardTitle)
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
        }

        Spacer()

        Text(badge)
            .font(LiquidTokens.Typography.monoLabel)
            .foregroundStyle(badgeColor)
            .padding(.horizontal, 9)
            .padding(.vertical, 4)
            .background(Capsule().fill(badgeColor.opacity(0.14)))
            .overlay(Capsule().strokeBorder(badgeColor.opacity(0.45), lineWidth: 1))
    }
}

@ViewBuilder
private func quickIntentButton(
    title: String,
    icon: String,
    accent: Color,
    action: @escaping () -> Void
) -> some View {
    Button {
        LiquidTokens.Haptics.light()
        action()
    } label: {
        HStack(spacing: 7) {
            Image(systemName: icon)
                .font(.system(size: 13, weight: .semibold))
                .foregroundStyle(accent)
            Text(title)
                .font(LiquidTokens.Typography.caption.weight(.semibold))
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                .lineLimit(1)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 11)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(LiquidTokens.Colors.cardElevated)
        )
        .overlay(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .strokeBorder(accent.opacity(0.45), lineWidth: 1)
        )
    }
    .buttonStyle(.plain)
}

@ViewBuilder
private func sheetTextField(label: String, placeholder: String, text: Binding<String>) -> some View {
    VStack(alignment: .leading, spacing: 5) {
        Text(label.uppercased())
            .font(LiquidTokens.Typography.eyebrow)
            .foregroundStyle(LiquidTokens.Colors.textSecondary)
        TextField(
            "",
            text: text,
            prompt: Text(placeholder).foregroundStyle(LiquidTokens.Colors.textSecondary)
        )
        .font(LiquidTokens.Typography.body)
        .foregroundStyle(LiquidTokens.Colors.textPrimary)
        .padding(12)
        .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(LiquidTokens.Colors.cardSurface))
        .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
    }
}
