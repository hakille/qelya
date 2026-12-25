import CoreHaptics
import SwiftUI
import UIKit

/// Locked Zero-Trust System Payment Component (`0x06`).
///
/// Immutable contract:
/// - Renders attested `merchantName` and `amountMinor` with zero developer jargon.
/// - Enforces a continuous **>= 800 ms** press hold with a progressive CoreHaptics (`CHHapticEngine`) intensity/sharpness ramp.
/// - Releasing before 800 ms cancels cleanly and resets progress without invoking biometric signing.
/// - Crossing 800 ms triggers a tactile lock-in thump and invokes `onAuthorize(trigger)` (Face ID / Touch ID).
public struct VerifiedPayTriggerView: View {
    public enum TriggerPhase: Equatable {
        case idle
        case holding(progress: Double)
        case authenticating
        case settled(PaymentSettlementReceipt)
        case failed(String)
    }

    public let data: VerifiedPayTriggerData
    public let onAuthorize: (VerifiedPayTriggerData) async throws -> PaymentSettlementReceipt

    @State private var phase: TriggerPhase = .idle
    @State private var holdTask: Task<Void, Never>?
    @State private var isPressing: Bool = false
    @State private var hapticEngine: CHHapticEngine?
    @State private var continuousPlayer: CHHapticAdvancedPatternPlayer?

    public init(
        data: VerifiedPayTriggerData,
        onAuthorize: @escaping (VerifiedPayTriggerData) async throws -> PaymentSettlementReceipt
    ) {
        self.data = data
        self.onAuthorize = onAuthorize
    }

    private var formattedAmount: String {
        LiquidCurrency.format(minor: data.amountMinor, currency: data.currency)
    }

    private var currentProgress: Double {
        switch phase {
        case .holding(let p): return p
        case .authenticating, .settled: return 1.0
        case .idle, .failed: return 0.0
        }
    }

    private var accentColor: Color {
        switch phase {
        case .idle, .holding, .authenticating, .settled:
            return LiquidTokens.Colors.accentFinance
        case .failed:
            return LiquidTokens.Colors.accentAlert
        }
    }

    private var railConsumerLabel: String {
        switch data.rail.lowercased() {
        case "applepay": return "Apple Pay • Face ID"
        case "virtualcard", "virtualcardbaas": return "Carte virtuelle 1x"
        default: return "Paiement protégé"
        }
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            // Immutable Attested Header Row
            HStack(alignment: .center, spacing: 10) {
                Image(systemName: "lock.shield.fill")
                    .font(.system(size: 15, weight: .semibold))
                    .foregroundStyle(LiquidTokens.Colors.accentFinance)

                VStack(alignment: .leading, spacing: 2) {
                    Text(data.merchantName)
                        .font(LiquidTokens.Typography.headline)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        .lineLimit(1)

                    Text("Marchand vérifié • \(railConsumerLabel)")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                }

                Spacer(minLength: 8)

                Text(formattedAmount)
                    .font(LiquidTokens.Typography.cardTitle.monospacedDigit())
                    .foregroundStyle(LiquidTokens.Colors.accentFinance)
            }

            // Interactive 800ms Continuous Hold Capsule
            GeometryReader { geo in
                ZStack(alignment: .leading) {
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(LiquidTokens.Colors.canvasBackground)

                    // Animated Fill Bar
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(accentColor.opacity(isPressing || currentProgress >= 1.0 ? 0.30 : 0.14))
                        .frame(width: max(0, geo.size.width * currentProgress))
                        .animation(LiquidTokens.Motion.holdTick, value: currentProgress)

                    // Foreground Ring + Label
                    HStack(spacing: 12) {
                        ZStack {
                            Circle()
                                .stroke(LiquidTokens.Colors.cardBorder, lineWidth: 2.5)
                                .frame(width: 28, height: 28)

                            Circle()
                                .trim(from: 0, to: currentProgress)
                                .stroke(
                                    accentColor,
                                    style: StrokeStyle(lineWidth: 2.5, lineCap: .round)
                                )
                                .rotationEffect(.degrees(-90))
                                .frame(width: 28, height: 28)
                                .animation(LiquidTokens.Motion.holdTick, value: currentProgress)

                            statusIcon
                                .font(.system(size: 12, weight: .bold))
                                .foregroundStyle(accentColor)
                        }

                        VStack(alignment: .leading, spacing: 1) {
                            Text(primaryButtonTitle)
                                .font(LiquidTokens.Typography.headline)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .lineLimit(1)

                            Text(secondaryButtonSubtitle)
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                .lineLimit(1)
                        }

                        Spacer()

                        if case .holding(let progress) = phase {
                            let remaining = max(0.0, Double(data.enforcedHoldDurationMs) * (1.0 - progress) / 1000.0)
                            Text(String(format: "%.1f s", remaining))
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.accentFinance)
                        }
                    }
                    .padding(.horizontal, 14)
                }
                .overlay(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .strokeBorder(
                            isPressing ? accentColor : accentColor.opacity(0.45),
                            lineWidth: isPressing ? 1.5 : LiquidTokens.Layout.borderWidth
                        )
                )
                .contentShape(Rectangle())
                .gesture(
                    DragGesture(minimumDistance: 0)
                        .onChanged { _ in
                            if !isPressing {
                                beginHoldSequence()
                            }
                        }
                        .onEnded { _ in
                            if isPressing {
                                cancelHoldIfIncomplete()
                            }
                        }
                )
            }
            .frame(height: 58)
        }
        .padding(14)
        .liquidCardSurface(
            cornerRadius: 18,
            borderColor: accentColor.opacity(0.45),
            fillColor: LiquidTokens.Colors.cardElevated
        )
        .onAppear {
            prepareHapticEngine()
        }
        .onDisappear {
            holdTask?.cancel()
            stopContinuousHaptics()
            hapticEngine?.stop(completionHandler: nil)
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Paiement sécurisé pour \(data.merchantName), \(formattedAmount). Maintenez appuyé pour confirmer avec Face ID.")
    }

    @ViewBuilder
    private var statusIcon: some View {
        switch phase {
        case .idle:
            Image(systemName: "faceid")
        case .holding:
            Image(systemName: "waveform.path")
        case .authenticating:
            ProgressView()
                .controlSize(.mini)
                .tint(LiquidTokens.Colors.accentFinance)
        case .settled:
            Image(systemName: "checkmark")
        case .failed:
            Image(systemName: "exclamationmark.triangle.fill")
        }
    }

    private var primaryButtonTitle: String {
        switch phase {
        case .idle:
            return "Maintenir pour payer \(formattedAmount)"
        case .holding:
            return "Continuez à maintenir…"
        case .authenticating:
            return "Validation Face ID en cours…"
        case .settled:
            return "Paiement confirmé"
        case .failed:
            return "Maintenir pour réessayer"
        }
    }

    private var secondaryButtonSubtitle: String {
        switch phase {
        case .idle:
            return "Pression continue 0,8 s • Protection biométrique"
        case .holding:
            return "Armement sécurisé actif"
        case .authenticating:
            return "Confirmation matérielle Face ID / Touch ID"
        case .settled(let receipt):
            return "\(receipt.merchantName) • Reçu enregistré"
        case .failed(let message):
            return message
        }
    }

    // MARK: - 800ms Hold State Machine

    private func beginHoldSequence() {
        switch phase {
        case .authenticating, .settled:
            return
        case .idle, .holding, .failed:
            break
        }

        isPressing = true
        phase = .holding(progress: 0.0)
        startProgressiveHapticRamp(durationMs: data.enforcedHoldDurationMs)

        let totalMs = Double(data.enforcedHoldDurationMs)
        let startedAt = ContinuousClock.now

        holdTask?.cancel()
        holdTask = Task { @MainActor in
            while !Task.isCancelled && isPressing {
                let elapsed = ContinuousClock.now - startedAt
                let elapsedMs = Double(elapsed.components.seconds) * 1000.0
                    + Double(elapsed.components.attoseconds) / 1_000_000_000_000_000.0
                let progress = min(1.0, max(0.0, elapsedMs / totalMs))
                phase = .holding(progress: progress)

                if progress >= 1.0 {
                    isPressing = false
                    stopContinuousHaptics()
                    triggerBiometricLockInHaptic()
                    await executeBiometricAuthorization()
                    return
                }
                try? await Task.sleep(for: .milliseconds(16))
            }
        }
    }

    private func cancelHoldIfIncomplete() {
        isPressing = false
        if case .holding(let p) = phase, p < 1.0 {
            holdTask?.cancel()
            holdTask = nil
            stopContinuousHaptics()
            withAnimation(LiquidTokens.Motion.microTap) {
                phase = .idle
            }
            LiquidTokens.Haptics.light()
        }
    }

    @MainActor
    private func executeBiometricAuthorization() async {
        phase = .authenticating
        do {
            let receipt = try await onAuthorize(data)
            withAnimation(LiquidTokens.Motion.microTap) {
                phase = .settled(receipt)
            }
            LiquidTokens.Haptics.success()
        } catch {
            withAnimation(LiquidTokens.Motion.microTap) {
                phase = .failed(error.localizedDescription)
            }
            LiquidTokens.Haptics.error()
        }
    }

    // MARK: - CoreHaptics Progressive Ramp (`CHHapticEngine`)

    private func prepareHapticEngine() {
        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics else { return }
        do {
            let engine = try CHHapticEngine()
            engine.playsHapticsOnly = true
            engine.resetHandler = { [weak engine] in
                try? engine?.start()
            }
            try engine.start()
            hapticEngine = engine
        } catch {
            hapticEngine = nil
        }
    }

    private func startProgressiveHapticRamp(durationMs: Int) {
        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics, let engine = hapticEngine else {
            LiquidTokens.Haptics.medium()
            return
        }

        let duration = TimeInterval(durationMs) / 1000.0
        do {
            try engine.start()
            let continuousEvent = CHHapticEvent(
                eventType: .hapticContinuous,
                parameters: [
                    CHHapticEventParameter(parameterID: .hapticIntensity, value: 0.25),
                    CHHapticEventParameter(parameterID: .hapticSharpness, value: 0.20)
                ],
                relativeTime: 0,
                duration: duration
            )

            let intensityCurve = CHHapticParameterCurve(
                parameterID: .hapticIntensityControl,
                controlPoints: [
                    CHHapticParameterCurve.ControlPoint(relativeTime: 0.0, value: 0.25),
                    CHHapticParameterCurve.ControlPoint(relativeTime: duration * 0.5, value: 0.60),
                    CHHapticParameterCurve.ControlPoint(relativeTime: duration, value: 1.0)
                ],
                relativeTime: 0
            )

            let sharpnessCurve = CHHapticParameterCurve(
                parameterID: .hapticSharpnessControl,
                controlPoints: [
                    CHHapticParameterCurve.ControlPoint(relativeTime: 0.0, value: 0.20),
                    CHHapticParameterCurve.ControlPoint(relativeTime: duration, value: 0.92)
                ],
                relativeTime: 0
            )

            let pattern = try CHHapticPattern(
                events: [continuousEvent],
                parameterCurves: [intensityCurve, sharpnessCurve]
            )
            let player = try engine.makeAdvancedPlayer(with: pattern)
            continuousPlayer = player
            try player.start(atTime: CHHapticTimeImmediate)
        } catch {
            LiquidTokens.Haptics.rigid()
        }
    }

    private func stopContinuousHaptics() {
        try? continuousPlayer?.stop(atTime: CHHapticTimeImmediate)
        continuousPlayer = nil
    }

    private func triggerBiometricLockInHaptic() {
        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics, let engine = hapticEngine else {
            UIImpactFeedbackGenerator(style: .heavy).impactOccurred(intensity: 1.0)
            return
        }

        do {
            let lockThump = CHHapticEvent(
                eventType: .hapticTransient,
                parameters: [
                    CHHapticEventParameter(parameterID: .hapticIntensity, value: 1.0),
                    CHHapticEventParameter(parameterID: .hapticSharpness, value: 0.95)
                ],
                relativeTime: 0
            )
            let pattern = try CHHapticPattern(events: [lockThump], parameters: [])
            let player = try engine.makePlayer(with: pattern)
            try player.start(atTime: CHHapticTimeImmediate)
        } catch {
            UIImpactFeedbackGenerator(style: .heavy).impactOccurred(intensity: 1.0)
        }
    }
}
