import SwiftUI

/// Procedural liquid breathing aurora sphere for Qelya v0.6.0 Empty Resting State.
///
/// Built with SwiftUI 17+ `TimelineView(.animation)` + `Canvas` (120Hz ProMotion smooth):
/// - Strictly OLED Deep Night Blue palette (Sapphire `#3B82F6`, Cyan `#06B6D4`, Emerald `#10B981`, Optical White `#F8FAFC`)
/// - Zero purple accents
/// - Reacts fluidly to `isListening` (live voice waveform rings & heightened emerald-cyan resonance)
///   and `isThinking` (swift orbital shimmer during intent materialization)
/// - Tappable to trigger French voice dictation immediately
public struct QelyaLivingOrbView: View {
    public let isListening: Bool
    public let isThinking: Bool
    public let size: CGFloat
    public let onTap: () -> Void

    @State private var isPressed: Bool = false

    public init(
        isListening: Bool,
        isThinking: Bool = false,
        size: CGFloat = 176,
        onTap: @escaping () -> Void
    ) {
        self.isListening = isListening
        self.isThinking = isThinking
        self.size = size
        self.onTap = onTap
    }

    public var body: some View {
        Button {
            LiquidTokens.Haptics.medium()
            onTap()
        } label: {
            TimelineView(.animation) { timeline in
                let t = timeline.date.timeIntervalSinceReferenceDate
                Canvas { context, canvasSize in
                    drawLivingOrb(in: &context, size: canvasSize, time: t)
                }
                .frame(width: size * 1.55, height: size * 1.55)
            }
            .scaleEffect(isPressed ? 0.94 : (isListening ? 1.05 : 1.0))
            .animation(LiquidTokens.Motion.ephemeralPresent, value: isListening)
            .animation(LiquidTokens.Motion.microTap, value: isPressed)
            .contentShape(Circle().inset(by: size * 0.2))
        }
        .buttonStyle(.plain)
        .simultaneousGesture(
            DragGesture(minimumDistance: 0)
                .onChanged { _ in
                    if !isPressed { isPressed = true }
                }
                .onEnded { _ in
                    isPressed = false
                }
        )
        .accessibilityLabel(
            isListening
                ? "Qelya vous écoute. Touchez pour arrêter l'écoute."
                : "Qelya. Touchez l'orbe pour parler."
        )
        .accessibilityAddTraits(.isButton)
    }

    private func drawLivingOrb(in context: inout GraphicsContext, size canvasSize: CGSize, time: TimeInterval) {
        let center = CGPoint(x: canvasSize.width * 0.5, y: canvasSize.height * 0.5)
        let speed: Double = isListening ? 2.4 : (isThinking ? 3.2 : 0.72)
        let phase = time * speed

        let breathe = 1.0 + sin(phase * 0.9) * (isListening ? 0.065 : 0.032)
        let coreRadius = (self.size * 0.48) * CGFloat(breathe)

        // 1. Deep Ambient Outer Aurora Halo
        let haloRadius = coreRadius * CGFloat(isListening ? 1.78 : 1.56)
        let primaryGlow = isListening
            ? LiquidTokens.Colors.accentFinance
            : (isThinking ? LiquidTokens.Colors.accentCyan : LiquidTokens.Colors.accentAction)
        let secondaryGlow = isListening
            ? LiquidTokens.Colors.accentCyan
            : LiquidTokens.Colors.accentFinance

        let haloRect = CGRect(
            x: center.x - haloRadius,
            y: center.y - haloRadius,
            width: haloRadius * 2,
            height: haloRadius * 2
        )
        context.fill(
            Path(ellipseIn: haloRect),
            with: .radialGradient(
                Gradient(stops: [
                    .init(color: primaryGlow.opacity(isListening ? 0.34 : 0.22), location: 0.0),
                    .init(color: secondaryGlow.opacity(isListening ? 0.16 : 0.09), location: 0.48),
                    .init(color: Color.clear, location: 1.0)
                ]),
                center: center,
                startRadius: coreRadius * 0.2,
                endRadius: haloRadius
            )
        )

        // 2. Reactive Concentric Listening / Thinking Pulse Waves
        if isListening || isThinking {
            let waveCount = isListening ? 3 : 2
            for idx in 0..<waveCount {
                let rawProgress = (time * (isListening ? 0.78 : 1.05) + Double(idx) / Double(waveCount))
                    .truncatingRemainder(dividingBy: 1.0)
                let waveRadius = coreRadius * (1.02 + CGFloat(rawProgress) * 0.62)
                let opacity = (1.0 - rawProgress) * (isListening ? 0.42 : 0.28)
                let waveRect = CGRect(
                    x: center.x - waveRadius,
                    y: center.y - waveRadius,
                    width: waveRadius * 2,
                    height: waveRadius * 2
                )
                context.stroke(
                    Path(ellipseIn: waveRect),
                    with: .color(primaryGlow.opacity(opacity)),
                    style: StrokeStyle(lineWidth: 1.4)
                )
            }
        }

        // 3. Dark Obsidian Glass Core Sphere
        let sphereRect = CGRect(
            x: center.x - coreRadius,
            y: center.y - coreRadius,
            width: coreRadius * 2,
            height: coreRadius * 2
        )
        let spherePath = Path(ellipseIn: sphereRect)
        context.fill(
            spherePath,
            with: .radialGradient(
                Gradient(stops: [
                    .init(color: Color(hex: 0x162542), location: 0.0),
                    .init(color: Color(hex: 0x0E172C), location: 0.62),
                    .init(color: Color(hex: 0x070C17), location: 1.0)
                ]),
                center: CGPoint(x: center.x - coreRadius * 0.22, y: center.y - coreRadius * 0.24),
                startRadius: 2,
                endRadius: coreRadius * 1.1
            )
        )

        // 4. Clipped Internal Liquid Aurora Clouds (3 Harmonic Orbiting Lobes)
        context.drawLayer { layer in
            layer.clip(to: spherePath)
            layer.blendMode = .screen

            let lobes: [(color: Color, angleOffset: Double, orbitFrac: CGFloat, radiusFrac: CGFloat, alpha: Double)] = [
                (
                    LiquidTokens.Colors.accentAction,
                    0.0,
                    0.34,
                    0.78,
                    isListening ? 0.72 : 0.62
                ),
                (
                    LiquidTokens.Colors.accentCyan,
                    2.15,
                    0.32,
                    0.72,
                    isListening ? 0.78 : 0.56
                ),
                (
                    LiquidTokens.Colors.accentFinance,
                    4.25,
                    0.36,
                    0.70,
                    isListening ? 0.85 : 0.52
                )
            ]

            for (index, lobe) in lobes.enumerated() {
                let angle = phase * (0.75 + Double(index) * 0.22) + lobe.angleOffset
                let wobble = sin(phase * 1.3 + Double(index) * 1.7) * 0.08
                let orbitR = coreRadius * (lobe.orbitFrac + CGFloat(wobble))
                let lobeCenter = CGPoint(
                    x: center.x + CGFloat(cos(angle)) * orbitR,
                    y: center.y + CGFloat(sin(angle * 0.88)) * orbitR
                )
                let lobeRadius = coreRadius * lobe.radiusFrac
                let lobeRect = CGRect(
                    x: lobeCenter.x - lobeRadius,
                    y: lobeCenter.y - lobeRadius,
                    width: lobeRadius * 2,
                    height: lobeRadius * 2
                )
                layer.fill(
                    Path(ellipseIn: lobeRect),
                    with: .radialGradient(
                        Gradient(colors: [
                            lobe.color.opacity(lobe.alpha),
                            lobe.color.opacity(lobe.alpha * 0.28),
                            Color.clear
                        ]),
                        center: lobeCenter,
                        startRadius: 1,
                        endRadius: lobeRadius
                    )
                )
            }

            // Fluid Silk Ribbon Wave Inside Core
            let ribbonPath = organicWavePath(
                center: center,
                radius: coreRadius * 0.62,
                phase: phase,
                amplitude: isListening ? 0.16 : 0.09
            )
            layer.stroke(
                ribbonPath,
                with: .linearGradient(
                    Gradient(colors: [
                        LiquidTokens.Colors.textPrimary.opacity(0.45),
                        LiquidTokens.Colors.accentCyan.opacity(0.65),
                        LiquidTokens.Colors.accentFinance.opacity(0.55)
                    ]),
                    startPoint: CGPoint(x: center.x - coreRadius, y: center.y - coreRadius * 0.4),
                    endPoint: CGPoint(x: center.x + coreRadius, y: center.y + coreRadius * 0.4)
                ),
                style: StrokeStyle(lineWidth: isListening ? 2.2 : 1.5, lineCap: .round, lineJoin: .round)
            )
        }

        // 5. Luminous Inner Nucleus
        let nucleusRadius = coreRadius * CGFloat(isListening ? 0.24 : 0.17)
        let nucleusCenter = CGPoint(
            x: center.x + CGFloat(cos(phase * 0.6)) * coreRadius * 0.05,
            y: center.y + CGFloat(sin(phase * 0.7)) * coreRadius * 0.05
        )
        let nucleusRect = CGRect(
            x: nucleusCenter.x - nucleusRadius,
            y: nucleusCenter.y - nucleusRadius,
            width: nucleusRadius * 2,
            height: nucleusRadius * 2
        )
        context.fill(
            Path(ellipseIn: nucleusRect),
            with: .radialGradient(
                Gradient(colors: [
                    LiquidTokens.Colors.textPrimary.opacity(isListening ? 0.85 : 0.52),
                    LiquidTokens.Colors.accentCyan.opacity(0.24),
                    Color.clear
                ]),
                center: nucleusCenter,
                startRadius: 0,
                endRadius: nucleusRadius
            )
        )

        // 6. Specular Top-Left Glass Highlight Arc
        let glintRadius = coreRadius * 0.88
        var glintPath = Path()
        glintPath.addArc(
            center: center,
            radius: glintRadius,
            startAngle: .degrees(205),
            endAngle: .degrees(315),
            clockwise: false
        )
        context.stroke(
            glintPath,
            with: .linearGradient(
                Gradient(colors: [
                    Color.clear,
                    LiquidTokens.Colors.textPrimary.opacity(0.36),
                    Color.clear
                ]),
                startPoint: CGPoint(x: center.x - glintRadius, y: center.y - glintRadius),
                endPoint: CGPoint(x: center.x + glintRadius, y: center.y - glintRadius * 0.2)
            ),
            style: StrokeStyle(lineWidth: 1.4, lineCap: .round)
        )

        // 7. Precision 1px Hairline Glass Rim
        context.stroke(
            spherePath,
            with: .linearGradient(
                Gradient(colors: [
                    LiquidTokens.Colors.textPrimary.opacity(isListening ? 0.48 : 0.24),
                    primaryGlow.opacity(isListening ? 0.72 : 0.36),
                    secondaryGlow.opacity(0.28)
                ]),
                startPoint: CGPoint(x: center.x - coreRadius, y: center.y - coreRadius),
                endPoint: CGPoint(x: center.x + coreRadius, y: center.y + coreRadius)
            ),
            style: StrokeStyle(lineWidth: isListening ? 1.5 : 1.0)
        )
    }

    private func organicWavePath(
        center: CGPoint,
        radius: CGFloat,
        phase: Double,
        amplitude: Double
    ) -> Path {
        let steps = 48
        var path = Path()
        for step in 0...steps {
            let theta = (Double(step) / Double(steps)) * (Double.pi * 2.0)
            let harmonic =
                sin(theta * 3.0 + phase * 1.4) * amplitude +
                cos(theta * 2.0 - phase * 0.9) * (amplitude * 0.65)
            let r = radius * CGFloat(1.0 + harmonic)
            let pt = CGPoint(
                x: center.x + CGFloat(cos(theta)) * r,
                y: center.y + CGFloat(sin(theta)) * r
            )
            if step == 0 {
                path.move(to: pt)
            } else {
                path.addLine(to: pt)
            }
        }
        path.closeSubpath()
        return path
    }
}
