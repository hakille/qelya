import SwiftUI

// MARK: - Concept A Native SwiftUI Brand Emblem (`QelyaMarkView`)

/// Native SwiftUI vector rendering of the Qelya Concept A folded-card emblem.
/// Two geometric glass planes folding into a luminous sapphire-to-emerald horizon
/// (`#3B82F6` → `#25A3C7` → `#10B981`) with a specular `#F8FAFC` crease on OLED dark canvas.
public struct QelyaMarkView: View {
    public let size: CGFloat

    public init(size: CGFloat = 22) {
        self.size = size
    }

    public var body: some View {
        Canvas { context, canvasSize in
            let scaleX = canvasSize.width / 32.0
            let scaleY = canvasSize.height / 32.0

            func pt(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
                CGPoint(x: x * scaleX, y: y * scaleY)
            }

            // 1. Rear folded sapphire plane
            var rear = Path()
            rear.move(to: pt(5.5, 11.2))
            rear.addCurve(
                to: pt(8.7, 8.0),
                control1: pt(5.5, 9.43),
                control2: pt(6.93, 8.0)
            )
            rear.addLine(to: pt(21.2, 8.0))
            rear.addCurve(
                to: pt(24.02, 9.74),
                control1: pt(22.4, 8.0),
                control2: pt(23.48, 8.67)
            )
            rear.addLine(to: pt(26.5, 14.6))
            rear.addLine(to: pt(11.2, 19.5))
            rear.addLine(to: pt(5.5, 16.2))
            rear.closeSubpath()

            let rearGradient = Gradient(colors: [
                Color(hex: 0x1E3A5F),
                Color(hex: 0x3B82F6).opacity(0.68)
            ])
            context.fill(
                rear,
                with: .linearGradient(
                    rearGradient,
                    startPoint: pt(4, 6),
                    endPoint: pt(26, 26)
                )
            )
            context.stroke(
                rear,
                with: .color(Color(hex: 0x60A5FA).opacity(0.45)),
                style: StrokeStyle(lineWidth: max(0.8, 1.0 * scaleX), lineJoin: .round)
            )

            // 2. Luminous front folded plane (Sapphire Blue -> Cyan -> Emerald)
            var front = Path()
            front.move(to: pt(5.5, 16.2))
            front.addLine(to: pt(15.4, 11.4))
            front.addCurve(
                to: pt(18.06, 11.48),
                control1: pt(16.25, 10.99),
                control2: pt(17.24, 11.02)
            )
            front.addLine(to: pt(26.5, 16.2))
            front.addLine(to: pt(26.5, 21.2))
            front.addCurve(
                to: pt(23.3, 24.4),
                control1: pt(26.5, 22.97),
                control2: pt(25.07, 24.4)
            )
            front.addLine(to: pt(8.7, 24.4))
            front.addCurve(
                to: pt(5.5, 21.2),
                control1: pt(6.93, 24.4),
                control2: pt(5.5, 22.97)
            )
            front.closeSubpath()

            let frontGradient = Gradient(stops: [
                .init(color: Color(hex: 0x3B82F6), location: 0.0),
                .init(color: Color(hex: 0x25A3C7), location: 0.56),
                .init(color: Color(hex: 0x10B981), location: 1.0)
            ])
            context.fill(
                front,
                with: .linearGradient(
                    frontGradient,
                    startPoint: pt(5, 11),
                    endPoint: pt(28, 25)
                )
            )

            // 3. Specular horizon fold crease
            var crease = Path()
            crease.move(to: pt(6.4, 16.25))
            crease.addLine(to: pt(15.55, 11.82))
            crease.addCurve(
                to: pt(17.9, 11.89),
                control1: pt(16.3, 11.46),
                control2: pt(17.18, 11.49)
            )
            crease.addLine(to: pt(25.6, 16.22))

            context.stroke(
                crease,
                with: .color(LiquidTokens.Colors.textPrimary.opacity(0.85)),
                style: StrokeStyle(
                    lineWidth: max(0.9, 1.25 * scaleX),
                    lineCap: .round,
                    lineJoin: .round
                )
            )

            // 4. Precision settlement dot
            let dotRadius = 1.65 * scaleX
            let dotCenter = pt(22.1, 20.4)
            let dotRect = CGRect(
                x: dotCenter.x - dotRadius,
                y: dotCenter.y - dotRadius,
                width: dotRadius * 2,
                height: dotRadius * 2
            )
            context.fill(
                Path(ellipseIn: dotRect),
                with: .color(LiquidTokens.Colors.textPrimary.opacity(0.95))
            )
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }
}

// MARK: - 7-Day Spending Sparkline (`Canvas`) for Argent Master Card

public struct DailySpendPoint: Identifiable, Sendable, Equatable {
    public var id: String { dayLabel }
    public let dayLabel: String
    public let amountMinor: Int64

    public init(dayLabel: String, amountMinor: Int64) {
        self.dayLabel = dayLabel
        self.amountMinor = amountMinor
    }
}

/// Compact 7-day OLED spending sparkline rendered with SwiftUI `Canvas`.
/// Smooth Bezier curve + translucent emerald-to-blue area fill + interactive day selection.
public struct SpendingSparklineCardView: View {
    public let points: [DailySpendPoint]
    public let currency: String
    public let frozenSavingsMinor: Int64

    @State private var selectedIndex: Int? = nil

    public init(
        points: [DailySpendPoint],
        currency: String,
        frozenSavingsMinor: Int64
    ) {
        self.points = points
        self.currency = currency
        self.frozenSavingsMinor = frozenSavingsMinor
    }

    private var weeklyTotalMinor: Int64 {
        points.reduce(0) { $0 + $1.amountMinor }
    }

    private var activePoint: DailySpendPoint? {
        guard let idx = selectedIndex, points.indices.contains(idx) else { return nil }
        return points[idx]
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("DÉPENSES 7 JOURS")
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)

                    if let picked = activePoint {
                        Text("\(picked.dayLabel) • \(LiquidCurrency.format(minor: picked.amountMinor, currency: currency))")
                            .font(LiquidTokens.Typography.headline.monospacedDigit())
                            .foregroundStyle(LiquidTokens.Colors.accentFinance)
                    } else {
                        Text(LiquidCurrency.format(minor: weeklyTotalMinor, currency: currency))
                            .font(LiquidTokens.Typography.headline.monospacedDigit())
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    }
                }

                Spacer()

                if frozenSavingsMinor > 0 {
                    Text("-\(LiquidCurrency.format(minor: frozenSavingsMinor, currency: currency)) gelés")
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(Capsule().fill(LiquidTokens.Colors.accentFinance.opacity(0.14)))
                } else {
                    Text("Rythme stable")
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(Capsule().fill(LiquidTokens.Colors.accentAction.opacity(0.14)))
                }
            }

            // Crisp Canvas Bezier Sparkline
            Canvas { context, size in
                guard points.count >= 2 else { return }
                let values = points.map { Double($0.amountMinor) }
                let minVal = max(0.0, (values.min() ?? 0.0) * 0.75)
                let maxVal = max(minVal + 500.0, (values.max() ?? 1000.0) * 1.12)
                let span = max(1.0, maxVal - minVal)

                let coords: [CGPoint] = values.enumerated().map { idx, val in
                    let x = size.width * (CGFloat(idx) / CGFloat(values.count - 1))
                    let norm = (val - minVal) / span
                    let y = size.height - 8 - (size.height - 16) * CGFloat(norm)
                    return CGPoint(x: x, y: y)
                }

                // Subtle horizontal baseline grid
                for frac: CGFloat in [0.25, 0.65] {
                    let y = size.height * frac
                    var grid = Path()
                    grid.move(to: CGPoint(x: 0, y: y))
                    grid.addLine(to: CGPoint(x: size.width, y: y))
                    context.stroke(
                        grid,
                        with: .color(LiquidTokens.Colors.cardBorder.opacity(0.45)),
                        style: StrokeStyle(lineWidth: 0.75, dash: [3, 4])
                    )
                }

                // Smooth area fill
                var fillPath = Path()
                fillPath.move(to: CGPoint(x: coords[0].x, y: size.height))
                fillPath.addLine(to: coords[0])
                for idx in 1..<coords.count {
                    let prev = coords[idx - 1]
                    let curr = coords[idx]
                    let midX = (prev.x + curr.x) * 0.5
                    fillPath.addCurve(
                        to: curr,
                        control1: CGPoint(x: midX, y: prev.y),
                        control2: CGPoint(x: midX, y: curr.y)
                    )
                }
                fillPath.addLine(to: CGPoint(x: coords[coords.count - 1].x, y: size.height))
                fillPath.closeSubpath()

                context.fill(
                    fillPath,
                    with: .linearGradient(
                        Gradient(colors: [
                            LiquidTokens.Colors.accentFinance.opacity(0.32),
                            LiquidTokens.Colors.accentAction.opacity(0.08),
                            Color.clear
                        ]),
                        startPoint: CGPoint(x: 0, y: 0),
                        endPoint: CGPoint(x: 0, y: size.height)
                    )
                )

                // Smooth emerald-to-blue curve stroke
                var strokePath = Path()
                strokePath.move(to: coords[0])
                for idx in 1..<coords.count {
                    let prev = coords[idx - 1]
                    let curr = coords[idx]
                    let midX = (prev.x + curr.x) * 0.5
                    strokePath.addCurve(
                        to: curr,
                        control1: CGPoint(x: midX, y: prev.y),
                        control2: CGPoint(x: midX, y: curr.y)
                    )
                }

                context.stroke(
                    strokePath,
                    with: .linearGradient(
                        Gradient(colors: [LiquidTokens.Colors.accentAction, LiquidTokens.Colors.accentFinance]),
                        startPoint: CGPoint(x: 0, y: 0),
                        endPoint: CGPoint(x: size.width, y: 0)
                    ),
                    style: StrokeStyle(lineWidth: 2.2, lineCap: .round, lineJoin: .round)
                )

                // Data points
                let highlightIdx = selectedIndex ?? (coords.count - 1)
                for (idx, pt) in coords.enumerated() {
                    let isActive = idx == highlightIdx
                    let radius: CGFloat = isActive ? 4.2 : 2.3
                    if isActive {
                        let glowRect = CGRect(x: pt.x - 8, y: pt.y - 8, width: 16, height: 16)
                        context.fill(
                            Path(ellipseIn: glowRect),
                            with: .color(LiquidTokens.Colors.accentFinance.opacity(0.28))
                        )
                    }
                    let dotRect = CGRect(x: pt.x - radius, y: pt.y - radius, width: radius * 2, height: radius * 2)
                    context.fill(
                        Path(ellipseIn: dotRect),
                        with: .color(isActive ? LiquidTokens.Colors.textPrimary : LiquidTokens.Colors.accentFinance)
                    )
                }
            }
            .frame(height: 64)

            // Interactive 7-day selector strip
            HStack(spacing: 0) {
                ForEach(Array(points.enumerated()), id: \.element.id) { idx, pt in
                    let isSelected = selectedIndex == idx
                    Button {
                        LiquidTokens.Haptics.light()
                        withAnimation(LiquidTokens.Motion.microTap) {
                            selectedIndex = isSelected ? nil : idx
                        }
                    } label: {
                        Text(pt.dayLabel)
                            .font(LiquidTokens.Typography.monoLabel)
                            .foregroundStyle(isSelected ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textSecondary)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 3)
                            .background(
                                Capsule().fill(isSelected ? LiquidTokens.Colors.accentFinance.opacity(0.14) : Color.clear)
                            )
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
                .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
        )
    }
}
