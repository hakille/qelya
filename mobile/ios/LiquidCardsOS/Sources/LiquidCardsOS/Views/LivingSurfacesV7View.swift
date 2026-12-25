import Combine
import CoreHaptics
import SwiftUI
import UIKit

/// First-Class Interactive Living Intelligence Surfaces for Qelya v0.7.0 (iOS 17+ SwiftUI).
///
/// Strictly adheres to Qelya OLED Minimalism (Deep Night Blue canvas, slate elevated cards,
/// crisp 1px borders, Electric Blue / Cyan / Emerald / Amber functional accents, Zero Purple):
/// - `TimerSurfaceView`: Radial glowing `Circle().trim` countdown & stopwatch with `Timer.publish`,
///   presets, Play/Pause/Reset/+1m, and `CoreHaptics` completion pulse.
/// - `MarketsSurfaceView`: Live BTC/ETH/SOL/Or cards with custom `Canvas` sparklines, 24h delta badges,
///   and `EUR / USD` toggle.
/// - `NotesSurfaceView`: Inline capture, animated check-off, pin, and delete persisted in `QelyaLocalStore`.

// MARK: - CoreHaptics Completion Pulse Helper

@MainActor
private enum TimerCompletionHaptics {
    private static var engine: CHHapticEngine?

    static func playCompletionPulse() {
        LiquidTokens.Haptics.success()

        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics else {
            return
        }

        do {
            if engine == nil {
                engine = try CHHapticEngine()
            }
            try engine?.start()

            let pulse1 = CHHapticEvent(
                eventType: .hapticTransient,
                parameters: [
                    CHHapticEventParameter(parameterID: .hapticIntensity, value: 0.78),
                    CHHapticEventParameter(parameterID: .hapticSharpness, value: 0.55)
                ],
                relativeTime: 0.0
            )
            let pulse2 = CHHapticEvent(
                eventType: .hapticTransient,
                parameters: [
                    CHHapticEventParameter(parameterID: .hapticIntensity, value: 0.92),
                    CHHapticEventParameter(parameterID: .hapticSharpness, value: 0.72)
                ],
                relativeTime: 0.16
            )
            let sustain = CHHapticEvent(
                eventType: .hapticContinuous,
                parameters: [
                    CHHapticEventParameter(parameterID: .hapticIntensity, value: 0.45),
                    CHHapticEventParameter(parameterID: .hapticSharpness, value: 0.35)
                ],
                relativeTime: 0.30,
                duration: 0.24
            )

            let pattern = try CHHapticPattern(events: [pulse1, pulse2, sustain], parameters: [])
            let player = try engine?.makePlayer(with: pattern)
            try player?.start(atTime: 0)
        } catch {
            // Fallback already triggered via UINotificationFeedbackGenerator
        }
    }
}

// MARK: - Surface 1: TimerSurfaceView (Countdown / Pomodoro / Stopwatch)

public struct TimerSurfaceView: View {
    @Bindable var store: LiquidCoreStore

    private let ticker = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    private struct TimerPreset: Identifiable {
        let id: String
        let title: String
        let seconds: Int
        let mode: TimerMode
        let label: String
    }

    private let presets: [TimerPreset] = [
        TimerPreset(id: "1m", title: "1 min", seconds: 60, mode: .countdown, label: "Minuteur 1 min"),
        TimerPreset(id: "5m", title: "5 min", seconds: 300, mode: .countdown, label: "Minuteur 5 min"),
        TimerPreset(id: "15m", title: "15 min", seconds: 900, mode: .countdown, label: "Focus 15 min"),
        TimerPreset(id: "25m", title: "Pomodoro", seconds: 1500, mode: .countdown, label: "Pomodoro 25 min"),
        TimerPreset(id: "chrono", title: "Chrono", seconds: 60, mode: .stopwatch, label: "Chronomètre")
    ]

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    private var ringAccent: Color {
        if store.timerState.didComplete {
            return LiquidTokens.Colors.accentFinance
        }
        if store.timerState.mode == .stopwatch {
            return LiquidTokens.Colors.accentAction
        }
        if store.timerState.remainingSeconds <= 15 && store.timerState.remainingSeconds > 0 {
            return LiquidTokens.Colors.accentAlert
        }
        return LiquidTokens.Colors.accentCyan
    }

    private var statusBadgeText: String {
        if store.timerState.didComplete {
            return "TERMINÉ"
        }
        if store.timerState.isRunning {
            return store.timerState.mode == .stopwatch ? "CHRONO ACTIF" : "EN COURS"
        }
        return store.timerState.mode == .stopwatch ? "CHRONO PRÊT" : "EN PAUSE"
    }

    public var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing + 4) {
                // Header
                HStack(alignment: .top, spacing: 12) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text("TEMPS & FOCUS")
                            .font(LiquidTokens.Typography.eyebrow)
                            .tracking(0.8)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)

                        Text(store.timerState.label)
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }

                    Spacer()

                    Text(statusBadgeText)
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(ringAccent)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5)
                        .background(
                            Capsule().fill(ringAccent.opacity(0.14))
                        )
                        .overlay(
                            Capsule().strokeBorder(ringAccent.opacity(0.42), lineWidth: 1)
                        )
                }

                // Glowing Radial Ring (`Circle().trim`)
                ZStack {
                    Circle()
                        .fill(
                            RadialGradient(
                                colors: [
                                    ringAccent.opacity(store.timerState.isRunning ? 0.22 : 0.12),
                                    ringAccent.opacity(0.03),
                                    Color.clear
                                ],
                                center: .center,
                                startRadius: 24,
                                endRadius: 124
                            )
                        )
                        .frame(width: 240, height: 240)

                    // Recessed Track Ring
                    Circle()
                        .stroke(LiquidTokens.Colors.cardElevated, lineWidth: 11)
                        .frame(width: 204, height: 204)

                    // Glowing Active Progress Ring
                    Circle()
                        .trim(from: 0, to: CGFloat(max(0.008, store.timerState.progress)))
                        .stroke(
                            AngularGradient(
                                gradient: Gradient(colors: [
                                    ringAccent.opacity(0.65),
                                    ringAccent,
                                    LiquidTokens.Colors.accentFinance
                                ]),
                                center: .center
                            ),
                            style: StrokeStyle(lineWidth: 11, lineCap: .round)
                        )
                        .frame(width: 204, height: 204)
                        .rotationEffect(.degrees(-90))
                        .shadow(color: ringAccent.opacity(0.45), radius: 12, x: 0, y: 0)
                        .animation(.easeInOut(duration: 0.35), value: store.timerState.progress)

                    // Center Tabular Clock Readout
                    VStack(spacing: 6) {
                        Text(store.timerState.formattedClock)
                            .font(.system(size: 46, weight: .bold, design: .default).monospacedDigit())
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            .contentTransition(.numericText())

                        Text(
                            store.timerState.didComplete
                                ? "Session terminée"
                                : (store.timerState.mode == .stopwatch ? "Chronomètre" : "Compte à rebours")
                        )
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(
                            store.timerState.didComplete
                                ? LiquidTokens.Colors.accentFinance
                                : LiquidTokens.Colors.textSecondary
                        )
                    }
                }
                .frame(maxWidth: .infinity)
                .padding(.vertical, 6)

                // Preset Pills
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(presets) { preset in
                            let isSelected = isPresetActive(preset)
                            Button {
                                withAnimation(LiquidTokens.Motion.microTap) {
                                    store.configureTimer(
                                        seconds: preset.seconds,
                                        label: preset.label,
                                        mode: preset.mode,
                                        autoStart: true
                                    )
                                }
                            } label: {
                                Text(preset.title)
                                    .font(LiquidTokens.Typography.caption.weight(.semibold))
                                    .foregroundStyle(
                                        isSelected
                                            ? LiquidTokens.Colors.canvasBackground
                                            : LiquidTokens.Colors.textPrimary
                                    )
                                    .padding(.horizontal, 13)
                                    .padding(.vertical, 8)
                                    .background(
                                        Capsule().fill(
                                            isSelected
                                                ? ringAccent
                                                : LiquidTokens.Colors.cardElevated
                                        )
                                    )
                                    .overlay(
                                        Capsule().strokeBorder(
                                            isSelected
                                                ? ringAccent
                                                : LiquidTokens.Colors.cardBorder,
                                            lineWidth: 1
                                        )
                                    )
                            }
                            .buttonStyle(.plain)
                        }
                    }
                    .padding(.vertical, 2)
                }

                // Primary Tactile Controls (Reset · Play/Pause · +1 min)
                HStack(spacing: 14) {
                    Button {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            store.resetTimer()
                        }
                    } label: {
                        VStack(spacing: 4) {
                            Image(systemName: "arrow.counterclockwise")
                                .font(.system(size: 16, weight: .semibold))
                            Text("Zéro")
                                .font(LiquidTokens.Typography.monoLabel)
                        }
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        .frame(maxWidth: .infinity)
                        .frame(height: 56)
                        .background(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .fill(LiquidTokens.Colors.cardElevated)
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Réinitialiser le minuteur")

                    Button {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            store.toggleTimerRunning()
                        }
                    } label: {
                        HStack(spacing: 8) {
                            Image(systemName: store.timerState.isRunning ? "pause.fill" : "play.fill")
                                .font(.system(size: 17, weight: .bold))
                            Text(store.timerState.isRunning ? "Pause" : "Lancer")
                                .font(LiquidTokens.Typography.headline)
                        }
                        .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                        .frame(maxWidth: .infinity)
                        .frame(height: 56)
                        .background(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .fill(ringAccent)
                        )
                        .shadow(color: ringAccent.opacity(0.35), radius: 12, x: 0, y: 4)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(store.timerState.isRunning ? "Mettre en pause" : "Lancer le minuteur")

                    Button {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            store.addTimerSeconds(60)
                        }
                    } label: {
                        VStack(spacing: 4) {
                            Image(systemName: "plus")
                                .font(.system(size: 15, weight: .bold))
                            Text("+1 min")
                                .font(LiquidTokens.Typography.monoLabel)
                        }
                        .foregroundStyle(LiquidTokens.Colors.accentCyan)
                        .frame(maxWidth: .infinity)
                        .frame(height: 56)
                        .background(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .fill(LiquidTokens.Colors.accentCyan.opacity(0.12))
                        )
                        .overlay(
                            RoundedRectangle(cornerRadius: 18, style: .continuous)
                                .strokeBorder(LiquidTokens.Colors.accentCyan.opacity(0.38), lineWidth: 1)
                        )
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Ajouter une minute")
                }

                // Whisper-Quiet Contextual Hint
                HStack(spacing: 6) {
                    Image(systemName: "waveform")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentCyan.opacity(0.8))
                    Text("Dites « ajoute 2 min », « pause » ou « pomodoro »")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.82))
                }
                .frame(maxWidth: .infinity, alignment: .center)
                .padding(.top, 2)
            }
            .padding(LiquidTokens.Layout.cardPadding)
            .padding(.bottom, 16)
        }
        .liquidCardSurface(
            cornerRadius: LiquidTokens.Layout.cardCornerRadius,
            borderColor: ringAccent.opacity(0.36)
        )
        .onReceive(ticker) { _ in
            guard store.timerState.isRunning else { return }
            let completed = store.tickTimer()
            if completed {
                TimerCompletionHaptics.playCompletionPulse()
            }
        }
    }

    private func isPresetActive(_ preset: TimerPreset) -> Bool {
        if preset.mode == .stopwatch {
            return store.timerState.mode == .stopwatch
        }
        return store.timerState.mode == .countdown && store.timerState.totalSeconds == preset.seconds
    }
}

// MARK: - Surface 2: MarketsSurfaceView (Live BTC / ETH / SOL / Or + Canvas Sparklines)

public struct MarketsSurfaceView: View {
    @Bindable var store: LiquidCoreStore
    @State private var expandedAssetId: String? = nil

    private static let negativeCoral = Color(hex: 0xF43F5E)

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    private var isLiveFeed: Bool {
        store.marketAssets.contains(where: \.isLive)
    }

    private var positiveCount: Int {
        store.marketAssets.filter { $0.change24hPct >= 0 }.count
    }

    public var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing) {
                // Header + EUR/USD Segmented Toggle
                HStack(alignment: .center, spacing: 10) {
                    VStack(alignment: .leading, spacing: 3) {
                        HStack(spacing: 6) {
                            Circle()
                                .fill(isLiveFeed ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAlert)
                                .frame(width: 6, height: 6)
                            Text(store.marketsLastUpdatedLabel.uppercased())
                                .font(LiquidTokens.Typography.eyebrow)
                                .tracking(0.6)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }
                        Text("Marchés & Actifs")
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }

                    Spacer()

                    // EUR / USD Segmented Capsule
                    HStack(spacing: 2) {
                        currencyPill("EUR")
                        currencyPill("USD")
                    }
                    .padding(3)
                    .background(
                        Capsule().fill(LiquidTokens.Colors.cardElevated)
                    )
                    .overlay(
                        Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
                    )

                    Button {
                        LiquidTokens.Haptics.light()
                        Task { await store.refreshMarkets(forceRefresh: true) }
                    } label: {
                        Group {
                            if store.isMarketsLoading {
                                ProgressView()
                                    .controlSize(.mini)
                                    .tint(LiquidTokens.Colors.accentFinance)
                            } else {
                                Image(systemName: "arrow.clockwise")
                                    .font(.system(size: 13, weight: .semibold))
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            }
                        }
                        .frame(width: 32, height: 32)
                        .background(Circle().fill(LiquidTokens.Colors.cardElevated))
                        .overlay(Circle().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Actualiser les cours")
                }

                // Market Pulse Summary Strip
                HStack(spacing: 10) {
                    Image(systemName: positiveCount >= 2 ? "chart.line.uptrend.xyaxis" : "chart.line.flattrend.xyaxis")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)

                    Text("\(positiveCount)/\(store.marketAssets.count) actifs en hausse sur 24h")
                        .font(LiquidTokens.Typography.caption.weight(.semibold))
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)

                    Spacer()

                    Text(store.marketsCurrency)
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 10)
                .background(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(LiquidTokens.Colors.canvasBackground.opacity(0.68))
                )
                .overlay(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .strokeBorder(LiquidTokens.Colors.cardBorder.opacity(0.75), lineWidth: 1)
                )

                // Asset Cards (BTC, ETH, SOL, Or)
                VStack(spacing: 10) {
                    ForEach(store.marketAssets) { asset in
                        marketAssetCard(asset)
                    }
                }

                // Whisper-Quiet Contextual Hint
                HStack(spacing: 6) {
                    Image(systemName: "sparkles")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentFinance.opacity(0.8))
                    Text("Dites « en USD » ou « en EUR » pour basculer la devise")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.82))
                }
                .frame(maxWidth: .infinity, alignment: .center)
                .padding(.top, 2)
            }
            .padding(LiquidTokens.Layout.cardPadding)
            .padding(.bottom, 16)
        }
        .liquidCardSurface(
            cornerRadius: LiquidTokens.Layout.cardCornerRadius,
            borderColor: LiquidTokens.Colors.accentFinance.opacity(0.36)
        )
        .task {
            await store.refreshMarkets(forceRefresh: false)
        }
    }

    @ViewBuilder
    private func currencyPill(_ code: String) -> some View {
        let active = store.marketsCurrency.uppercased() == code
        Button {
            withAnimation(LiquidTokens.Motion.microTap) {
                store.setMarketsCurrency(code)
            }
        } label: {
            Text(code)
                .font(LiquidTokens.Typography.monoLabel.weight(.bold))
                .foregroundStyle(
                    active ? LiquidTokens.Colors.canvasBackground : LiquidTokens.Colors.textSecondary
                )
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(
                    Capsule().fill(active ? LiquidTokens.Colors.accentFinance : Color.clear)
                )
        }
        .buttonStyle(.plain)
    }

    @ViewBuilder
    private func marketAssetCard(_ asset: MarketAsset) -> some View {
        let isPositive = asset.change24hPct >= 0
        let deltaColor = isPositive ? LiquidTokens.Colors.accentFinance : Self.negativeCoral
        let isExpanded = expandedAssetId == asset.id

        VStack(alignment: .leading, spacing: 10) {
            Button {
                LiquidTokens.Haptics.light()
                withAnimation(LiquidTokens.Motion.microTap) {
                    expandedAssetId = isExpanded ? nil : asset.id
                }
            } label: {
                HStack(spacing: 12) {
                    // Asset Icon Badge
                    ZStack {
                        RoundedRectangle(cornerRadius: 12, style: .continuous)
                            .fill(assetAccent(for: asset.id).opacity(0.16))
                            .frame(width: 42, height: 42)
                        Image(systemName: assetSymbol(for: asset.id))
                            .font(.system(size: 18, weight: .semibold))
                            .foregroundStyle(assetAccent(for: asset.id))
                    }

                    // Name & Category
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 5) {
                            Text(asset.name)
                                .font(LiquidTokens.Typography.headline)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .lineLimit(1)
                            Text(asset.symbol)
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        }
                        Text(asset.category)
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    }

                    Spacer(minLength: 4)

                    // Native Canvas Sparkline
                    MarketSparklineCanvas(
                        points: asset.sparkline,
                        lineColor: deltaColor
                    )
                    .frame(width: 68, height: 30)

                    // Price & 24h Badge
                    VStack(alignment: .trailing, spacing: 3) {
                        Text(asset.formattedPrice(in: store.marketsCurrency))
                            .font(LiquidTokens.Typography.numericBody)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            .contentTransition(.numericText())

                        Text(asset.formattedChange24h)
                            .font(LiquidTokens.Typography.monoLabel.weight(.semibold))
                            .foregroundStyle(deltaColor)
                            .padding(.horizontal, 7)
                            .padding(.vertical, 2)
                            .background(
                                Capsule().fill(deltaColor.opacity(0.14))
                            )
                    }
                }
            }
            .buttonStyle(.plain)

            if isExpanded {
                HStack(spacing: 8) {
                    let altCurrency = store.marketsCurrency == "EUR" ? "USD" : "EUR"
                    Text("Équivalent \(altCurrency) : \(asset.formattedPrice(in: altCurrency))")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)

                    Spacer()

                    Button {
                        Task {
                            await store.submitIntent("note : Suivre \(asset.name) à \(asset.formattedPrice(in: store.marketsCurrency))")
                        }
                    } label: {
                        HStack(spacing: 4) {
                            Image(systemName: "note.text.badge.plus")
                                .font(.system(size: 11, weight: .semibold))
                            Text("Noter ce cours")
                                .font(LiquidTokens.Typography.caption.weight(.semibold))
                        }
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5)
                        .background(
                            Capsule().fill(LiquidTokens.Colors.accentAction.opacity(0.14))
                        )
                    }
                    .buttonStyle(.plain)
                }
                .padding(.top, 2)
                .transition(.opacity.combined(with: .move(edge: .top)))
            }
        }
        .padding(13)
        .background(
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .fill(LiquidTokens.Colors.cardElevated.opacity(0.86))
        )
        .overlay(
            RoundedRectangle(cornerRadius: 18, style: .continuous)
                .strokeBorder(
                    isExpanded ? deltaColor.opacity(0.5) : LiquidTokens.Colors.cardBorder,
                    lineWidth: 1
                )
        )
    }

    private func assetAccent(for id: String) -> Color {
        switch id {
        case "bitcoin": return LiquidTokens.Colors.accentAlert
        case "ethereum": return LiquidTokens.Colors.accentAction
        case "solana": return LiquidTokens.Colors.accentCyan
        case "gold": return LiquidTokens.Colors.accentAlert
        default: return LiquidTokens.Colors.accentFinance
        }
    }

    private func assetSymbol(for id: String) -> String {
        switch id {
        case "bitcoin": return "bitcoinsign.circle.fill"
        case "ethereum": return "diamond.fill"
        case "solana": return "bolt.circle.fill"
        case "gold": return "sparkles"
        default: return "chart.bar.fill"
        }
    }
}

private struct MarketSparklineCanvas: View {
    let points: [Double]
    let lineColor: Color

    var body: some View {
        Canvas { context, size in
            guard points.count >= 2 else { return }
            let minVal = points.min() ?? 0
            let maxVal = points.max() ?? 1
            let span = max(maxVal - minVal, 1e-6)
            let padY: CGFloat = 4
            let usableHeight = max(1, size.height - padY * 2)

            var linePath = Path()
            var fillPath = Path()
            var lastPoint = CGPoint.zero

            for (idx, value) in points.enumerated() {
                let x = size.width * CGFloat(idx) / CGFloat(points.count - 1)
                let normY = (value - minVal) / span
                let y = size.height - padY - CGFloat(normY) * usableHeight
                let pt = CGPoint(x: x, y: y)

                if idx == 0 {
                    linePath.move(to: pt)
                    fillPath.move(to: CGPoint(x: x, y: size.height))
                    fillPath.addLine(to: pt)
                } else {
                    linePath.addLine(to: pt)
                    fillPath.addLine(to: pt)
                }
                lastPoint = pt
            }

            fillPath.addLine(to: CGPoint(x: lastPoint.x, y: size.height))
            fillPath.closeSubpath()

            context.fill(
                fillPath,
                with: .linearGradient(
                    Gradient(colors: [
                        lineColor.opacity(0.28),
                        lineColor.opacity(0.0)
                    ]),
                    startPoint: CGPoint(x: 0, y: 0),
                    endPoint: CGPoint(x: 0, y: size.height)
                )
            )

            context.stroke(
                linePath,
                with: .color(lineColor),
                style: StrokeStyle(lineWidth: 2, lineCap: .round, lineJoin: .round)
            )

            let dotRect = CGRect(x: lastPoint.x - 2.5, y: lastPoint.y - 2.5, width: 5, height: 5)
            context.fill(Path(ellipseIn: dotRect), with: .color(lineColor))
        }
    }
}

// MARK: - Surface 3: NotesSurfaceView (Inline Add · Check-Off · Pin · Delete)

public struct NotesSurfaceView: View {
    @Bindable var store: LiquidCoreStore
    @State private var draftNoteText: String = ""
    @FocusState private var isDraftFocused: Bool

    public init(store: LiquidCoreStore) {
        self.store = store
    }

    private var sortedNotes: [QelyaNote] {
        store.notes.sorted { lhs, rhs in
            if lhs.pinned != rhs.pinned { return lhs.pinned && !rhs.pinned }
            if lhs.done != rhs.done { return !lhs.done && rhs.done }
            return lhs.createdAtEpoch > rhs.createdAtEpoch
        }
    }

    private var activeCount: Int {
        store.notes.filter { !$0.done }.count
    }

    private var pinnedCount: Int {
        store.notes.filter(\.pinned).count
    }

    public var body: some View {
        ScrollView(.vertical, showsIndicators: false) {
            VStack(alignment: .leading, spacing: LiquidTokens.Layout.sectionSpacing) {
                // Header
                HStack(alignment: .top, spacing: 12) {
                    VStack(alignment: .leading, spacing: 3) {
                        Text("MÉMOIRE RAPIDE")
                            .font(LiquidTokens.Typography.eyebrow)
                            .tracking(0.8)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)

                        Text("Mes Notes")
                            .font(LiquidTokens.Typography.cardTitle)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }

                    Spacer()

                    Text("\(activeCount) actives\(pinnedCount > 0 ? " • \(pinnedCount) ★" : "")")
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.accentAlert)
                        .padding(.horizontal, 10)
                        .padding(.vertical, 5)
                        .background(
                            Capsule().fill(LiquidTokens.Colors.accentAlert.opacity(0.14))
                        )
                        .overlay(
                            Capsule().strokeBorder(LiquidTokens.Colors.accentAlert.opacity(0.42), lineWidth: 1)
                        )
                }

                // Inline Quick-Add Composer
                HStack(spacing: 10) {
                    Image(systemName: "square.and.pencil")
                        .font(.system(size: 14, weight: .semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentAlert)

                    TextField(
                        "",
                        text: $draftNoteText,
                        prompt: Text("Nouvelle note…")
                            .font(LiquidTokens.Typography.body)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.8))
                    )
                    .font(LiquidTokens.Typography.body)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    .tint(LiquidTokens.Colors.accentAlert)
                    .focused($isDraftFocused)
                    .submitLabel(.done)
                    .onSubmit {
                        commitDraftNote()
                    }

                    Button {
                        commitDraftNote()
                    } label: {
                        Image(systemName: "plus")
                            .font(.system(size: 14, weight: .bold))
                            .foregroundStyle(
                                draftNoteText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                    ? LiquidTokens.Colors.textSecondary
                                    : LiquidTokens.Colors.canvasBackground
                            )
                            .frame(width: 32, height: 32)
                            .background(
                                Circle().fill(
                                    draftNoteText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
                                        ? LiquidTokens.Colors.cardElevated
                                        : LiquidTokens.Colors.accentAlert
                                )
                            )
                    }
                    .buttonStyle(.plain)
                    .disabled(draftNoteText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
                    .accessibilityLabel("Ajouter cette note")
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .background(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .fill(LiquidTokens.Colors.canvasBackground.opacity(0.75))
                )
                .overlay(
                    RoundedRectangle(cornerRadius: 16, style: .continuous)
                        .strokeBorder(
                            isDraftFocused
                                ? LiquidTokens.Colors.accentAlert.opacity(0.65)
                                : LiquidTokens.Colors.cardBorder,
                            lineWidth: 1
                        )
                )

                // Notes List
                if sortedNotes.isEmpty {
                    VStack(spacing: 10) {
                        Image(systemName: "note.text")
                            .font(.system(size: 28, weight: .light))
                            .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.6))
                        Text("Aucune note pour l'instant")
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        Text("Écrivez ci-dessus ou dites « note : acheter du café »")
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            .multilineTextAlignment(.center)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 28)
                } else {
                    VStack(spacing: 9) {
                        ForEach(sortedNotes) { note in
                            noteRow(note)
                                .transition(.opacity.combined(with: .scale(scale: 0.97)))
                        }
                    }
                    .animation(LiquidTokens.Motion.ephemeralPresent, value: sortedNotes)
                }

                // Whisper-Quiet Contextual Hint
                HStack(spacing: 6) {
                    Image(systemName: "mic.fill")
                        .font(.system(size: 11, weight: .semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentAlert.opacity(0.8))
                    Text("Dites « note : acheter du pain » depuis n'importe quel écran")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.82))
                }
                .frame(maxWidth: .infinity, alignment: .center)
                .padding(.top, 2)
            }
            .padding(LiquidTokens.Layout.cardPadding)
            .padding(.bottom, 16)
        }
        .liquidCardSurface(
            cornerRadius: LiquidTokens.Layout.cardCornerRadius,
            borderColor: LiquidTokens.Colors.accentAlert.opacity(0.36)
        )
    }

    @ViewBuilder
    private func noteRow(_ note: QelyaNote) -> some View {
        HStack(alignment: .center, spacing: 11) {
            // Animated Check-Off Button
            Button {
                withAnimation(LiquidTokens.Motion.microTap) {
                    store.toggleNoteDone(note.id)
                }
            } label: {
                Image(systemName: note.done ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 21, weight: .semibold))
                    .foregroundStyle(
                        note.done
                            ? LiquidTokens.Colors.accentFinance
                            : LiquidTokens.Colors.textSecondary.opacity(0.75)
                    )
                    .scaleEffect(note.done ? 1.06 : 1.0)
                    .animation(LiquidTokens.Motion.microTap, value: note.done)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(note.done ? "Marquer comme à faire" : "Marquer comme terminée")

            // Text & Timestamp
            VStack(alignment: .leading, spacing: 3) {
                Text(note.text)
                    .font(LiquidTokens.Typography.body.weight(note.pinned ? .semibold : .regular))
                    .strikethrough(note.done, color: LiquidTokens.Colors.textSecondary)
                    .foregroundStyle(
                        note.done
                            ? LiquidTokens.Colors.textSecondary.opacity(0.65)
                            : LiquidTokens.Colors.textPrimary
                    )
                    .fixedSize(horizontal: false, vertical: true)

                HStack(spacing: 6) {
                    Text(note.createdAtLabel)
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.75))

                    if note.pinned {
                        Text("ÉPINGLÉE")
                            .font(.system(size: 9, weight: .bold, design: .monospaced))
                            .foregroundStyle(LiquidTokens.Colors.accentAlert)
                    }
                }
            }

            Spacer(minLength: 4)

            // Pin Toggle
            Button {
                withAnimation(LiquidTokens.Motion.microTap) {
                    store.toggleNotePin(note.id)
                }
            } label: {
                Image(systemName: note.pinned ? "pin.fill" : "pin")
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(
                        note.pinned
                            ? LiquidTokens.Colors.accentAlert
                            : LiquidTokens.Colors.textSecondary.opacity(0.65)
                    )
                    .frame(width: 30, height: 30)
                    .background(
                        Circle().fill(
                            note.pinned
                                ? LiquidTokens.Colors.accentAlert.opacity(0.16)
                                : LiquidTokens.Colors.canvasBackground.opacity(0.5)
                        )
                    )
            }
            .buttonStyle(.plain)
            .accessibilityLabel(note.pinned ? "Désépingler la note" : "Épingler la note")

            // Delete
            Button {
                withAnimation(LiquidTokens.Motion.ephemeralDissolve) {
                    store.deleteNote(note.id)
                }
            } label: {
                Image(systemName: "trash")
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(LiquidTokens.Colors.textSecondary.opacity(0.65))
                    .frame(width: 30, height: 30)
                    .background(
                        Circle().fill(LiquidTokens.Colors.canvasBackground.opacity(0.5))
                    )
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Supprimer la note")
        }
        .padding(.horizontal, 13)
        .padding(.vertical, 11)
        .background(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .fill(
                    note.done
                        ? LiquidTokens.Colors.cardElevated.opacity(0.45)
                        : LiquidTokens.Colors.cardElevated.opacity(0.88)
                )
        )
        .overlay(
            RoundedRectangle(cornerRadius: 16, style: .continuous)
                .strokeBorder(
                    note.pinned
                        ? LiquidTokens.Colors.accentAlert.opacity(0.48)
                        : LiquidTokens.Colors.cardBorder,
                    lineWidth: 1
                )
        )
    }

    private func commitDraftNote() {
        let trimmed = draftNoteText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        withAnimation(LiquidTokens.Motion.ephemeralPresent) {
            store.addNote(trimmed)
        }
        draftNoteText = ""
        isDraftFocused = false
    }
}
