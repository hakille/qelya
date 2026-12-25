import CoreImage
import CoreImage.CIFilterBuiltins
import SwiftUI
import UIKit

// MARK: - 0x10 WeatherWidgetView

public struct WeatherWidgetView: View {
    public let data: WeatherWidgetData

    public init(data: WeatherWidgetData) {
        self.data = data
    }

    private var weatherSymbol: String {
        switch data.iconKind {
        case "sun.max.fill", "sun": return "sun.max.fill"
        case "cloud.sun.fill", "partly_cloudy": return "cloud.sun.fill"
        case "cloud.sun.rain.fill", "rain_sun": return "cloud.sun.rain.fill"
        case "cloud.rain.fill", "rain": return "cloud.rain.fill"
        case "cloud.fill", "cloudy": return "cloud.fill"
        case "snowflake", "snow": return "snowflake"
        default: return "cloud.sun.fill"
        }
    }

    private var iconAccent: Color {
        if weatherSymbol.contains("sun") && !weatherSymbol.contains("rain") {
            return LiquidTokens.Colors.accentAlert
        }
        return LiquidTokens.Colors.accentAction
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            // Top Hero Row
            HStack(alignment: .top, spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text("\(data.city) • \(data.country)")
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    HStack(alignment: .firstTextBaseline, spacing: 6) {
                        Text("\(data.tempC)°")
                            .font(LiquidTokens.Typography.heroMetric)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        Text("Ressenti \(data.feelsLikeC)°")
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    }
                    Text(data.condition)
                        .font(LiquidTokens.Typography.headline)
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }

                Spacer()

                ZStack {
                    Circle()
                        .fill(iconAccent.opacity(0.16))
                        .frame(width: 56, height: 56)
                    Image(systemName: weatherSymbol)
                        .font(.system(size: 26, weight: .semibold))
                        .foregroundStyle(iconAccent)
                }
            }

            // Metrics Strip (Humidity, Wind, UV)
            HStack(spacing: 8) {
                metricPill(icon: "humidity.fill", label: "Humidité", value: "\(data.humidityPct) %")
                metricPill(icon: "wind", label: "Vent", value: "\(data.windKmh) km/h")
                metricPill(icon: "sun.max.fill", label: "UV", value: "\(data.uvIndex)")
            }

            // Custom SwiftUI Path Hourly Sparkline
            if data.hourly.count >= 2 {
                VStack(alignment: .leading, spacing: 8) {
                    Text("COURBE HORAIRE")
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)

                    HourlySparklineView(hourly: data.hourly)
                        .frame(height: 86)

                    HStack(spacing: 0) {
                        ForEach(data.hourly) { slot in
                            VStack(spacing: 2) {
                                Text("\(slot.tempC)°")
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                Text(slot.hour)
                                    .font(LiquidTokens.Typography.monoLabel)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                if slot.precipPct >= 20 {
                                    Text("\(slot.precipPct)%")
                                        .font(LiquidTokens.Typography.monoLabel)
                                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                                }
                            }
                            .frame(maxWidth: .infinity)
                        }
                    }
                }
                .padding(12)
                .background(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(LiquidTokens.Colors.canvasBackground.opacity(0.7))
                )
            }

            // 5-Day Range Bars
            if !data.daily.isEmpty {
                let globalMin = data.daily.map(\.lowC).min() ?? 0
                let globalMax = max(globalMin + 1, data.daily.map(\.highC).max() ?? 20)
                let span = Double(globalMax - globalMin)

                VStack(alignment: .leading, spacing: 8) {
                    Text("PRÉVISIONS 5 JOURS")
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)

                    ForEach(data.daily) { day in
                        HStack(spacing: 10) {
                            Text(day.day)
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .frame(width: 36, alignment: .leading)

                            Image(systemName: day.iconKind)
                                .font(.system(size: 13, weight: .semibold))
                                .foregroundStyle(
                                    day.iconKind.contains("sun") && !day.iconKind.contains("rain")
                                        ? LiquidTokens.Colors.accentAlert
                                        : LiquidTokens.Colors.accentAction
                                )
                                .frame(width: 20)

                            Text("\(day.lowC)°")
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                .frame(width: 26, alignment: .trailing)

                            GeometryReader { geo in
                                let startFrac = CGFloat(Double(day.lowC - globalMin) / span)
                                let endFrac = CGFloat(Double(day.highC - globalMin) / span)
                                let barWidth = max(10, geo.size.width * (endFrac - startFrac))
                                ZStack(alignment: .leading) {
                                    Capsule()
                                        .fill(LiquidTokens.Colors.cardBorder)
                                    Capsule()
                                        .fill(
                                            LinearGradient(
                                                colors: [LiquidTokens.Colors.accentAction, LiquidTokens.Colors.accentFinance],
                                                startPoint: .leading,
                                                endPoint: .trailing
                                            )
                                        )
                                        .frame(width: barWidth)
                                        .offset(x: geo.size.width * startFrac)
                                }
                            }
                            .frame(height: 6)

                            Text("\(day.highC)°")
                                .font(LiquidTokens.Typography.monoLabel)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                .frame(width: 26, alignment: .trailing)
                        }
                    }
                }
                .padding(12)
                .background(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(LiquidTokens.Colors.canvasBackground.opacity(0.7))
                )
            }

            // Rain / Outfit Advice Banner
            if !data.advice.isEmpty {
                HStack(alignment: .top, spacing: 9) {
                    Image(systemName: "umbrella.fill")
                        .font(.system(size: 13, weight: .semibold))
                        .foregroundStyle(LiquidTokens.Colors.accentAlert)
                        .padding(.top, 2)
                    Text(data.advice)
                        .font(LiquidTokens.Typography.body)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                }
                .padding(12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(LiquidTokens.Colors.accentAlert.opacity(0.10))
                )
                .overlay(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .strokeBorder(LiquidTokens.Colors.accentAlert.opacity(0.42), lineWidth: 1)
                )
            }
        }
        .padding(14)
        .liquidCardSurface(cornerRadius: 18, fillColor: LiquidTokens.Colors.cardElevated)
    }

    @ViewBuilder
    private func metricPill(icon: String, label: String, value: String) -> some View {
        HStack(spacing: 6) {
            Image(systemName: icon)
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(LiquidTokens.Colors.accentAction)
            VStack(alignment: .leading, spacing: 1) {
                Text(label)
                    .font(.system(size: 10, weight: .medium))
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                Text(value)
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, 10)
        .padding(.vertical, 8)
        .background(
            RoundedRectangle(cornerRadius: 12, style: .continuous)
                .fill(LiquidTokens.Colors.canvasBackground.opacity(0.7))
        )
    }
}

private struct HourlySparklineView: View {
    let hourly: [HourlyWeatherItem]

    var body: some View {
        GeometryReader { geo in
            let temps = hourly.map { Double($0.tempC) }
            let minT = (temps.min() ?? 0) - 1.5
            let maxT = (temps.max() ?? 20) + 1.5
            let span = max(1.0, maxT - minT)
            let count = hourly.count

            let points: [CGPoint] = hourly.enumerated().map { idx, item in
                let x = count > 1 ? geo.size.width * (CGFloat(idx) / CGFloat(count - 1)) : geo.size.width * 0.5
                let norm = (Double(item.tempC) - minT) / span
                let y = geo.size.height * (1.0 - CGFloat(norm))
                return CGPoint(x: x, y: min(geo.size.height - 8, max(8, y)))
            }

            ZStack {
                // Area Fill under Sparkline
                Path { path in
                    guard let first = points.first, let last = points.last else { return }
                    path.move(to: CGPoint(x: first.x, y: geo.size.height))
                    path.addLine(to: first)
                    for idx in 1..<points.count {
                        let prev = points[idx - 1]
                        let curr = points[idx]
                        let midX = (prev.x + curr.x) / 2
                        path.addCurve(
                            to: curr,
                            control1: CGPoint(x: midX, y: prev.y),
                            control2: CGPoint(x: midX, y: curr.y)
                        )
                    }
                    path.addLine(to: CGPoint(x: last.x, y: geo.size.height))
                    path.closeSubpath()
                }
                .fill(
                    LinearGradient(
                        colors: [LiquidTokens.Colors.accentAction.opacity(0.32), LiquidTokens.Colors.accentAction.opacity(0.0)],
                        startPoint: .top,
                        endPoint: .bottom
                    )
                )

                // Smooth Sparkline Stroke
                Path { path in
                    guard let first = points.first else { return }
                    path.move(to: first)
                    for idx in 1..<points.count {
                        let prev = points[idx - 1]
                        let curr = points[idx]
                        let midX = (prev.x + curr.x) / 2
                        path.addCurve(
                            to: curr,
                            control1: CGPoint(x: midX, y: prev.y),
                            control2: CGPoint(x: midX, y: curr.y)
                        )
                    }
                }
                .stroke(
                    LiquidTokens.Colors.accentAction,
                    style: StrokeStyle(lineWidth: 2.5, lineCap: .round, lineJoin: .round)
                )

                // Data Nodes
                ForEach(Array(points.enumerated()), id: \.offset) { idx, pt in
                    Circle()
                        .fill(hourly[idx].precipPct >= 50 ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.textPrimary)
                        .frame(width: 6, height: 6)
                        .position(pt)
                }
            }
        }
    }
}

// MARK: - 0x11 CalculatorCardView

public struct CalculatorCardView: View {
    public let data: CalculatorCardData
    @State private var sliderValues: [String: Double]
    @State private var copied: Bool = false
    @State private var showFormula: Bool = false

    public init(data: CalculatorCardData) {
        self.data = data
        var initial: [String: Double] = [:]
        for slider in data.sliders {
            initial[slider.id] = slider.value
        }
        _sliderValues = State(initialValue: initial)
    }

    private var computedOutput: (headline: String, secondary: String, copyValue: String) {
        let mode = data.mode.lowercased()
        if mode == "loan" {
            let principal = sliderValues["principal"] ?? data.sliders.first?.value ?? 250_000
            let annualRate = sliderValues["rate"] ?? (data.sliders.count > 1 ? data.sliders[1].value : 3.4)
            let years = max(1, sliderValues["years"] ?? (data.sliders.count > 2 ? data.sliders[2].value : 20))
            let months = years * 12.0
            let monthlyRate = (annualRate / 100.0) / 12.0
            let monthlyPayment: Double
            if monthlyRate > 0 {
                monthlyPayment = principal * (monthlyRate / (1.0 - pow(1.0 + monthlyRate, -months)))
            } else {
                monthlyPayment = principal / months
            }
            let totalCost = max(0, (monthlyPayment * months) - principal)
            let monthlyFormatted = LiquidCurrency.format(minor: Int64(round(monthlyPayment * 100)), currency: "EUR")
            let interestFormatted = LiquidCurrency.format(minor: Int64(round(totalCost * 100)), currency: "EUR")
            return (
                headline: "\(monthlyFormatted) / mois",
                secondary: "Intérêts totaux : \(interestFormatted) sur \(Int(years)) ans",
                copyValue: "\(monthlyFormatted) / mois"
            )
        } else if mode == "currency" {
            let amount = sliderValues["amount"] ?? data.sliders.first?.value ?? 250
            let rate = sliderValues["rate"] ?? (data.sliders.count > 1 ? data.sliders[1].value : 162.4)
            let baseCode = data.sliders.first?.unit ?? "EUR"
            let targetCode = data.unit ?? "JPY"
            let converted = amount * rate
            let targetDisplay = QelyaCalculatorEngine.formatCurrencyAmount(converted, code: targetCode)
            let baseDisplay = QelyaCalculatorEngine.formatCurrencyAmount(amount, code: baseCode)
            let rateFormatted = rate >= 50 ? String(format: "%.2f", rate) : String(format: "%.4f", rate)
            return (
                headline: targetDisplay,
                secondary: "\(baseDisplay) au taux de \(rateFormatted) \(targetCode)/\(baseCode)",
                copyValue: targetDisplay
            )
        } else if mode == "vat" {
            let ht = sliderValues["ht"] ?? data.sliders.first?.value ?? 1200
            let vatPct = sliderValues["vat"] ?? (data.sliders.count > 1 ? data.sliders[1].value : 20)
            let vatAmount = ht * (vatPct / 100.0)
            let ttc = ht + vatAmount
            let ttcStr = LiquidCurrency.format(minor: Int64(round(ttc * 100)), currency: "EUR")
            let vatStr = LiquidCurrency.format(minor: Int64(round(vatAmount * 100)), currency: "EUR")
            return (
                headline: "\(ttcStr) TTC",
                secondary: "Dont TVA (\(String(format: "%.1f", vatPct)) %) : \(vatStr)",
                copyValue: ttcStr
            )
        }
        return (
            headline: data.resultDisplay,
            secondary: data.expression,
            copyValue: data.resultDisplay
        )
    }

    public var body: some View {
        let output = computedOutput
        VStack(alignment: .leading, spacing: 14) {
            HStack(alignment: .top) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(data.title.uppercased())
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    Text(output.headline)
                        .font(LiquidTokens.Typography.displayMetric)
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                    Text(output.secondary)
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                }

                Spacer()

                Button {
                    UIPasteboard.general.string = output.copyValue
                    LiquidTokens.Haptics.light()
                    withAnimation(LiquidTokens.Motion.microTap) {
                        copied = true
                    }
                    Task { @MainActor in
                        try? await Task.sleep(for: .seconds(1.8))
                        copied = false
                    }
                } label: {
                    HStack(spacing: 4) {
                        Image(systemName: copied ? "checkmark" : "doc.on.doc")
                        Text(copied ? "Copié" : "Copier")
                    }
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(copied ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.textPrimary)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                    .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                }
                .buttonStyle(.plain)
            }

            // Live Interactive Sliders
            if !data.sliders.isEmpty {
                VStack(spacing: 12) {
                    ForEach(data.sliders) { slider in
                        let current = sliderValues[slider.id] ?? slider.value
                        VStack(alignment: .leading, spacing: 4) {
                            HStack {
                                Text(slider.label)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                Spacer()
                                Text(formatSliderValue(current, step: slider.step, unit: slider.unit))
                                    .font(LiquidTokens.Typography.numericBody)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            }
                            Slider(
                                value: Binding(
                                    get: { sliderValues[slider.id] ?? slider.value },
                                    set: { sliderValues[slider.id] = $0 }
                                ),
                                in: slider.min...slider.max,
                                step: slider.step
                            )
                            .tint(LiquidTokens.Colors.accentFinance)
                        }
                    }
                }
                .padding(12)
                .background(
                    RoundedRectangle(cornerRadius: LiquidTokens.Layout.innerCornerRadius, style: .continuous)
                        .fill(LiquidTokens.Colors.canvasBackground.opacity(0.75))
                )
            }

            // Collapsible Formula Breakdown
            if !data.formulaSteps.isEmpty {
                DisclosureGroup(isExpanded: $showFormula) {
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(data.formulaSteps.enumerated()), id: \.offset) { idx, step in
                            HStack(alignment: .top, spacing: 8) {
                                Text("\(idx + 1).")
                                    .font(LiquidTokens.Typography.monoLabel)
                                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                                Text(step)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            }
                        }
                    }
                    .padding(.top, 6)
                } label: {
                    Text("Détail du calcul")
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                }
                .tint(LiquidTokens.Colors.accentAction)
            }
        }
        .padding(14)
        .liquidCardSurface(cornerRadius: 18, fillColor: LiquidTokens.Colors.cardElevated)
    }

    private func formatSliderValue(_ val: Double, step: Double, unit: String) -> String {
        if step >= 1 {
            return "\(Int(round(val))) \(unit)"
        }
        if step < 0.05 {
            return String(format: "%.3f %@", val, unit)
        }
        return String(format: "%.1f %@", val, unit)
    }
}

// MARK: - 0x12 QuizCardView

public struct QuizCardView: View {
    public let data: QuizCardData
    public let currentStreak: Int
    public let onCompleted: ((Int, Int) -> Void)?

    @State private var currentIndex: Int = 0
    @State private var selectedByQuestion: [String: String] = [:]
    @State private var finished: Bool = false

    public init(
        data: QuizCardData,
        currentStreak: Int = 0,
        onCompleted: ((Int, Int) -> Void)? = nil
    ) {
        self.data = data
        self.currentStreak = currentStreak
        self.onCompleted = onCompleted
    }

    private var isGuidedChoice: Bool {
        data.mode.lowercased() == "guided_choice"
    }

    private var totalQuestions: Int {
        max(1, data.questions.count)
    }

    private var correctCount: Int {
        data.questions.reduce(0) { acc, question in
            guard let correct = question.correctOptionId else { return acc }
            return acc + (selectedByQuestion[question.id] == correct ? 1 : 0)
        }
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text(isGuidedChoice ? "GUIDE INTERACTIF" : "QUIZ EXPRESS")
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                    Text(data.topic)
                        .font(LiquidTokens.Typography.headline)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                }
                Spacer()
                if !isGuidedChoice && currentStreak > 0 {
                    HStack(spacing: 4) {
                        Image(systemName: "flame.fill")
                            .font(.system(size: 10, weight: .bold))
                        Text("\(currentStreak)")
                            .font(LiquidTokens.Typography.monoLabel)
                    }
                    .foregroundStyle(LiquidTokens.Colors.accentAlert)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(Capsule().fill(LiquidTokens.Colors.accentAlert.opacity(0.16)))
                }
                if !finished {
                    Text("\(currentIndex + 1)/\(totalQuestions)")
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                }
            }

            // Progress Bar
            GeometryReader { geo in
                let fraction = finished
                    ? 1.0
                    : Double(currentIndex + (selectedByQuestion[data.questions[safe: currentIndex]?.id ?? ""] != nil ? 1 : 0)) / Double(totalQuestions)
                ZStack(alignment: .leading) {
                    Capsule().fill(LiquidTokens.Colors.cardBorder)
                    Capsule()
                        .fill(LiquidTokens.Colors.accentAction)
                        .frame(width: geo.size.width * CGFloat(min(1.0, max(0.08, fraction))))
                        .animation(LiquidTokens.Motion.microTap, value: fraction)
                }
            }
            .frame(height: 5)

            if finished {
                summaryView
            } else if let question = data.questions[safe: currentIndex] {
                questionView(question)
            }
        }
        .padding(14)
        .liquidCardSurface(cornerRadius: 18, fillColor: LiquidTokens.Colors.cardElevated)
    }

    @ViewBuilder
    private func questionView(_ question: QuizQuestionItem) -> some View {
        let chosenId = selectedByQuestion[question.id]

        VStack(alignment: .leading, spacing: 10) {
            Text(question.prompt)
                .font(LiquidTokens.Typography.headline)
                .foregroundStyle(LiquidTokens.Colors.textPrimary)

            ForEach(question.options) { option in
                let isSelected = chosenId == option.id
                let isCorrect = !isGuidedChoice && question.correctOptionId == option.id
                let showResult = chosenId != nil

                let borderColor: Color = {
                    guard showResult else { return LiquidTokens.Colors.cardBorder }
                    if isGuidedChoice {
                        return isSelected ? LiquidTokens.Colors.accentAction : LiquidTokens.Colors.cardBorder
                    }
                    if isCorrect { return LiquidTokens.Colors.accentFinance }
                    if isSelected { return LiquidTokens.Colors.accentAlert }
                    return LiquidTokens.Colors.cardBorder
                }()

                let fillColor: Color = {
                    guard showResult else { return LiquidTokens.Colors.canvasBackground.opacity(0.75) }
                    if isGuidedChoice {
                        return isSelected ? LiquidTokens.Colors.accentAction.opacity(0.16) : LiquidTokens.Colors.canvasBackground.opacity(0.6)
                    }
                    if isCorrect { return LiquidTokens.Colors.accentFinance.opacity(0.16) }
                    if isSelected { return LiquidTokens.Colors.accentAlert.opacity(0.16) }
                    return LiquidTokens.Colors.canvasBackground.opacity(0.55)
                }()

                Button {
                    guard chosenId == nil else { return }
                    withAnimation(LiquidTokens.Motion.microTap) {
                        selectedByQuestion[question.id] = option.id
                    }
                    if isGuidedChoice || option.id == question.correctOptionId {
                        LiquidTokens.Haptics.success()
                    } else {
                        LiquidTokens.Haptics.warning()
                    }
                } label: {
                    HStack(spacing: 10) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(option.label)
                                .font(LiquidTokens.Typography.body.weight(.semibold))
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            if let detail = option.detail {
                                Text(detail)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            }
                        }
                        Spacer()
                        if showResult {
                            if isGuidedChoice && isSelected {
                                Image(systemName: "checkmark.circle.fill")
                                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                            } else if !isGuidedChoice && isCorrect {
                                Image(systemName: "checkmark.circle.fill")
                                    .foregroundStyle(LiquidTokens.Colors.accentFinance)
                            } else if !isGuidedChoice && isSelected {
                                Image(systemName: "xmark.circle.fill")
                                    .foregroundStyle(LiquidTokens.Colors.accentAlert)
                            }
                        }
                    }
                    .padding(12)
                    .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(fillColor))
                    .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(borderColor, lineWidth: 1))
                }
                .buttonStyle(.plain)
            }

            if chosenId != nil {
                VStack(alignment: .leading, spacing: 8) {
                    Text(question.explanation)
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        .padding(10)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .background(
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .fill(LiquidTokens.Colors.accentAction.opacity(0.12))
                        )

                    Button {
                        withAnimation(LiquidTokens.Motion.microTap) {
                            if currentIndex + 1 < data.questions.count {
                                currentIndex += 1
                            } else {
                                finished = true
                                if !isGuidedChoice {
                                    onCompleted?(correctCount, totalQuestions)
                                }
                            }
                        }
                    } label: {
                        Text(currentIndex + 1 < data.questions.count ? "Question suivante" : "Voir le résultat")
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 11)
                            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(LiquidTokens.Colors.accentAction))
                    }
                    .buttonStyle(.plain)
                }
            }
        }
    }

    @ViewBuilder
    private var summaryView: some View {
        let scoreRatio = isGuidedChoice ? 1.0 : Double(correctCount) / Double(totalQuestions)
        VStack(spacing: 12) {
            ZStack {
                Circle()
                    .stroke(LiquidTokens.Colors.cardBorder, lineWidth: 8)
                    .frame(width: 84, height: 84)
                Circle()
                    .trim(from: 0, to: scoreRatio)
                    .stroke(
                        scoreRatio >= 0.65 ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAlert,
                        style: StrokeStyle(lineWidth: 8, lineCap: .round)
                    )
                    .rotationEffect(.degrees(-90))
                    .frame(width: 84, height: 84)

                VStack(spacing: 1) {
                    Text(isGuidedChoice ? "Prêt" : "\(correctCount)/\(totalQuestions)")
                        .font(LiquidTokens.Typography.cardTitle.monospacedDigit())
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    Text(isGuidedChoice ? "Profil" : "Score")
                        .font(.system(size: 10, weight: .semibold))
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                }
            }

            Text(
                isGuidedChoice
                    ? "Recommandation prête : Daikanyama & Nakameguro correspondent parfaitement à vos critères."
                    : (correctCount == totalQuestions
                        ? "Parfait ! Vous maîtrisez tous les repères essentiels."
                        : "Bien joué ! Vous pouvez relancer le quiz pour viser le sans-faute.")
            )
            .font(LiquidTokens.Typography.body)
            .foregroundStyle(LiquidTokens.Colors.textSecondary)
            .multilineTextAlignment(.center)

            Button {
                withAnimation(LiquidTokens.Motion.microTap) {
                    currentIndex = 0
                    selectedByQuestion.removeAll()
                    finished = false
                }
            } label: {
                Text("Recommencer")
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                    .background(Capsule().fill(LiquidTokens.Colors.accentAction.opacity(0.16)))
            }
            .buttonStyle(.plain)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 6)
    }
}

// MARK: - 0x13 KnowledgeCardView

public struct KnowledgeCardView: View {
    public let data: KnowledgeCardData
    @State private var expandedSectionIds: Set<String> = []

    public init(data: KnowledgeCardData) {
        self.data = data
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            // Editorial 16:9 Gradient & Vector Artwork Header
            ZStack(alignment: .bottomLeading) {
                LinearGradient(
                    colors: [
                        Color(hex: 0x10203E),
                        LiquidTokens.Colors.accentAction.opacity(0.35),
                        LiquidTokens.Colors.canvasBackground
                    ],
                    startPoint: .topTrailing,
                    endPoint: .bottomLeading
                )

                // Stylized minimalist OLED skyline / horizon vector art
                Canvas { ctx, size in
                    // Horizon glow arc
                    let sunRect = CGRect(x: size.width * 0.68, y: size.height * 0.14, width: 54, height: 54)
                    ctx.fill(Path(ellipseIn: sunRect), with: .color(LiquidTokens.Colors.accentAlert.opacity(0.28)))
                    ctx.stroke(Path(ellipseIn: sunRect), with: .color(LiquidTokens.Colors.accentAlert.opacity(0.7)), lineWidth: 1)

                    // Minimalist silhouette ridge
                    var ridge = Path()
                    ridge.move(to: CGPoint(x: 0, y: size.height * 0.85))
                    ridge.addLine(to: CGPoint(x: size.width * 0.28, y: size.height * 0.56))
                    ridge.addLine(to: CGPoint(x: size.width * 0.45, y: size.height * 0.72))
                    ridge.addLine(to: CGPoint(x: size.width * 0.66, y: size.height * 0.42))
                    ridge.addLine(to: CGPoint(x: size.width * 0.85, y: size.height * 0.64))
                    ridge.addLine(to: CGPoint(x: size.width, y: size.height * 0.55))
                    ridge.addLine(to: CGPoint(x: size.width, y: size.height))
                    ridge.addLine(to: CGPoint(x: 0, y: size.height))
                    ridge.closeSubpath()
                    ctx.fill(ridge, with: .color(LiquidTokens.Colors.canvasBackground.opacity(0.72)))
                }

                VStack(alignment: .leading, spacing: 4) {
                    Text(data.categoryBadge)
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 3)
                        .background(Capsule().fill(LiquidTokens.Colors.canvasBackground.opacity(0.85)))
                    Text(data.entityTitle)
                        .font(LiquidTokens.Typography.cardTitle)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    Text(data.subtitle)
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                }
                .padding(14)
            }
            .aspectRatio(16.0 / 9.0, contentMode: .fit)
            .clipShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
            .overlay(
                RoundedRectangle(cornerRadius: 14, style: .continuous)
                    .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
            )

            // Summary
            Text(data.summary)
                .font(LiquidTokens.Typography.body)
                .foregroundStyle(LiquidTokens.Colors.textPrimary)

            // 2-Column Faits clés
            if !data.keyFacts.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    Text("FAITS CLÉS")
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)

                    LazyVGrid(columns: [GridItem(.flexible(), spacing: 8), GridItem(.flexible(), spacing: 8)], spacing: 8) {
                        ForEach(data.keyFacts) { fact in
                            VStack(alignment: .leading, spacing: 3) {
                                Text(fact.label)
                                    .font(.system(size: 11, weight: .medium))
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                Text(fact.value)
                                    .font(LiquidTokens.Typography.numericBody)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                    .lineLimit(1)
                            }
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(10)
                            .background(
                                RoundedRectangle(cornerRadius: 12, style: .continuous)
                                    .fill(LiquidTokens.Colors.canvasBackground.opacity(0.75))
                            )
                        }
                    }
                }
            }

            // Expandable Sections (`DisclosureGroup`)
            if !data.sections.isEmpty {
                VStack(spacing: 8) {
                    ForEach(data.sections) { section in
                        DisclosureGroup(
                            isExpanded: Binding(
                                get: { expandedSectionIds.contains(section.id) },
                                set: { isOpen in
                                    if isOpen {
                                        expandedSectionIds.insert(section.id)
                                    } else {
                                        expandedSectionIds.remove(section.id)
                                    }
                                }
                            )
                        ) {
                            Text(section.body)
                                .font(LiquidTokens.Typography.body)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(.top, 6)
                        } label: {
                            Text(section.heading)
                                .font(LiquidTokens.Typography.headline)
                                .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        }
                        .tint(LiquidTokens.Colors.accentAction)
                        .padding(12)
                        .background(
                            RoundedRectangle(cornerRadius: 12, style: .continuous)
                                .fill(LiquidTokens.Colors.canvasBackground.opacity(0.7))
                        )
                    }
                }
            }

            // Verified Source Pills
            if !data.sources.isEmpty {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 8) {
                        ForEach(data.sources) { src in
                            HStack(spacing: 5) {
                                Image(systemName: "checkmark.seal.fill")
                                    .font(.system(size: 10))
                                    .foregroundStyle(LiquidTokens.Colors.accentFinance)
                                Text(src.title)
                                    .font(LiquidTokens.Typography.caption)
                                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                                Text("• \(src.domain)")
                                    .font(LiquidTokens.Typography.monoLabel)
                                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            }
                            .padding(.horizontal, 10)
                            .padding(.vertical, 6)
                            .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                            .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                        }
                    }
                }
            }
        }
        .padding(14)
        .liquidCardSurface(cornerRadius: 18, fillColor: LiquidTokens.Colors.cardElevated)
    }
}

// MARK: - 0x14 DataTableView

public struct DataTableView: View {
    public let data: DataTableData

    public init(data: DataTableData) {
        self.data = data
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(data.caption.uppercased())
                .font(LiquidTokens.Typography.eyebrow)
                .foregroundStyle(LiquidTokens.Colors.textSecondary)

            ScrollView(.horizontal, showsIndicators: false) {
                VStack(alignment: .leading, spacing: 0) {
                    // Header Row
                    HStack(spacing: 0) {
                        ForEach(Array(data.columns.enumerated()), id: \.offset) { idx, column in
                            Text(column)
                                .font(LiquidTokens.Typography.eyebrow)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                                .frame(width: idx == 0 ? 126 : 96, alignment: idx == 0 ? .leading : .trailing)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 9)
                        }
                    }
                    .background(LiquidTokens.Colors.canvasBackground)

                    // Data Rows
                    ForEach(Array(data.rows.enumerated()), id: \.offset) { rowIdx, row in
                        let isHighlighted = data.highlightRow == rowIdx
                        Divider().overlay(LiquidTokens.Colors.cardBorder)
                        HStack(spacing: 0) {
                            ForEach(Array(row.enumerated()), id: \.offset) { colIdx, cell in
                                Text(cell)
                                    .font(colIdx == 0 ? LiquidTokens.Typography.body.weight(.semibold) : LiquidTokens.Typography.numericBody)
                                    .foregroundStyle(
                                        isHighlighted && colIdx == row.count - 1
                                            ? LiquidTokens.Colors.accentFinance
                                            : LiquidTokens.Colors.textPrimary
                                    )
                                    .frame(width: colIdx == 0 ? 126 : 96, alignment: colIdx == 0 ? .leading : .trailing)
                                    .padding(.horizontal, 10)
                                    .padding(.vertical, 10)
                            }
                        }
                        .background(
                            isHighlighted
                                ? LiquidTokens.Colors.accentFinance.opacity(0.10)
                                : Color.clear
                        )
                    }
                }
                .clipShape(RoundedRectangle(cornerRadius: 12, style: .continuous))
                .overlay(
                    RoundedRectangle(cornerRadius: 12, style: .continuous)
                        .strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1)
                )
            }
        }
        .padding(14)
        .liquidCardSurface(cornerRadius: 18, fillColor: LiquidTokens.Colors.cardElevated)
    }
}

// MARK: - 0x15 PermissionGateCardView

public struct PermissionGateCardView: View {
    public let data: PermissionGateCardData
    public let onResolve: (PermissionDecision) -> Void

    public init(data: PermissionGateCardData, onResolve: @escaping (PermissionDecision) -> Void) {
        self.data = data
        self.onResolve = onResolve
    }

    private var isResolved: Bool {
        data.status != "pending"
    }

    private var riskColor: Color {
        switch data.riskLevel.lowercased() {
        case "high": return LiquidTokens.Colors.accentAlert
        case "moderate": return LiquidTokens.Colors.accentAction
        default: return LiquidTokens.Colors.accentFinance
        }
    }

    private var riskLabelFR: String {
        switch data.riskLevel.lowercased() {
        case "high": return "Risque élevé"
        case "moderate": return "Risque modéré"
        default: return "Risque faible"
        }
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 8) {
                Image(systemName: "hand.raised.fill")
                    .font(.system(size: 14, weight: .semibold))
                    .foregroundStyle(LiquidTokens.Colors.accentAlert)
                Text(data.appName)
                    .font(LiquidTokens.Typography.eyebrow)
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                Spacer()
                Text(data.reversible ? "Réversible" : "Irréversible")
                    .font(LiquidTokens.Typography.monoLabel)
                    .foregroundStyle(data.reversible ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAlert)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3)
                    .background(Capsule().fill((data.reversible ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAlert).opacity(0.16)))
            }

            VStack(alignment: .leading, spacing: 8) {
                explainRow(label: "ACTION", value: data.actionTitle, bold: true)
                explainRow(label: "POURQUOI", value: data.reasoning, bold: false)
                explainRow(label: "IMPACT", value: data.impactSummary, bold: false)
            }
            .padding(12)
            .background(
                RoundedRectangle(cornerRadius: 12, style: .continuous)
                    .fill(LiquidTokens.Colors.canvasBackground.opacity(0.75))
            )

            // Data Accessed Chips + Risk Badge
            HStack(spacing: 6) {
                Text(riskLabelFR)
                    .font(LiquidTokens.Typography.monoLabel)
                    .foregroundStyle(riskColor)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 4)
                    .background(Capsule().fill(riskColor.opacity(0.14)))

                ForEach(data.dataAccessed.prefix(2), id: \.self) { datum in
                    Text(datum)
                        .font(LiquidTokens.Typography.monoLabel)
                        .foregroundStyle(LiquidTokens.Colors.textSecondary)
                        .lineLimit(1)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 4)
                        .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                }
            }

            if isResolved {
                HStack(spacing: 8) {
                    Image(systemName: data.status == "denied" ? "xmark.circle.fill" : "checkmark.seal.fill")
                        .foregroundStyle(data.status == "denied" ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.accentFinance)
                    Text(
                        data.status == "denied"
                            ? "Action refusée"
                            : (data.status == "approved_always" ? "Toujours autorisé pour ce domaine" : "Autorisée une fois")
                    )
                    .font(LiquidTokens.Typography.headline)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                }
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(LiquidTokens.Colors.canvasBackground))
            } else {
                VStack(spacing: 8) {
                    HStack(spacing: 8) {
                        Button {
                            onResolve(.approveOnce)
                        } label: {
                            Text("Autoriser une fois")
                                .font(LiquidTokens.Typography.caption.weight(.bold))
                                .foregroundStyle(LiquidTokens.Colors.canvasBackground)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 11)
                                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(LiquidTokens.Colors.accentFinance))
                        }
                        .buttonStyle(.plain)

                        Button {
                            onResolve(.approveAlwaysDomain)
                        } label: {
                            Text("Toujours autoriser")
                                .font(LiquidTokens.Typography.caption.weight(.bold))
                                .foregroundStyle(LiquidTokens.Colors.accentAction)
                                .frame(maxWidth: .infinity)
                                .padding(.vertical, 11)
                                .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(LiquidTokens.Colors.accentAction.opacity(0.16)))
                                .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(LiquidTokens.Colors.accentAction.opacity(0.5), lineWidth: 1))
                        }
                        .buttonStyle(.plain)
                    }

                    Button {
                        onResolve(.deny)
                    } label: {
                        Text("Refuser")
                            .font(LiquidTokens.Typography.caption.weight(.semibold))
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 9)
                            .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(LiquidTokens.Colors.canvasBackground))
                            .overlay(RoundedRectangle(cornerRadius: 12, style: .continuous).strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding(14)
        .liquidCardSurface(cornerRadius: 18, borderColor: LiquidTokens.Colors.accentAlert.opacity(0.45), fillColor: LiquidTokens.Colors.cardElevated)
    }

    @ViewBuilder
    private func explainRow(label: String, value: String, bold: Bool) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label)
                .font(.system(size: 10, weight: .bold))
                .foregroundStyle(LiquidTokens.Colors.textSecondary)
            Text(value)
                .font(bold ? LiquidTokens.Typography.headline : LiquidTokens.Typography.body)
                .foregroundStyle(bold ? LiquidTokens.Colors.textPrimary : LiquidTokens.Colors.textSecondary)
        }
    }
}

// MARK: - Additional Atomic Primitives (`0x07`, `0x08`, `0x09`, `0x0C`)

public struct QrPayBadgePrimitiveView: View {
    public let data: QrPayBadgeData
    @State private var copiedLink: Bool = false

    public init(data: QrPayBadgeData) {
        self.data = data
    }

    public var body: some View {
        HStack(spacing: 14) {
            if let qrImage = LiquidQRCodeGenerator.generate(from: data.payload) {
                Image(uiImage: qrImage)
                    .interpolation(.none)
                    .resizable()
                    .scaledToFit()
                    .frame(width: 72, height: 72)
                    .padding(6)
                    .background(RoundedRectangle(cornerRadius: 12, style: .continuous).fill(LiquidTokens.Colors.textPrimary))
            }

            VStack(alignment: .leading, spacing: 5) {
                Text(data.label)
                    .font(LiquidTokens.Typography.headline)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)

                if let amount = data.amountMinor, let currency = data.currency {
                    Text(LiquidCurrency.format(minor: amount, currency: currency))
                        .font(LiquidTokens.Typography.numericBody)
                        .foregroundStyle(LiquidTokens.Colors.accentFinance)
                }

                HStack(spacing: 6) {
                    if data.nfcReady {
                        Label("NFC prêt", systemImage: "wave.3.right")
                            .font(LiquidTokens.Typography.monoLabel)
                            .foregroundStyle(LiquidTokens.Colors.accentAction)
                    }
                    Button {
                        UIPasteboard.general.string = data.shareUrl ?? data.payload
                        LiquidTokens.Haptics.light()
                        copiedLink = true
                    } label: {
                        Text(copiedLink ? "Lien copié" : "Copier le lien")
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            .padding(.horizontal, 9)
                            .padding(.vertical, 4)
                            .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                            .overlay(Capsule().strokeBorder(LiquidTokens.Colors.cardBorder, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                }
            }
            Spacer()
        }
        .padding(12)
        .liquidCardSurface(cornerRadius: 16, fillColor: LiquidTokens.Colors.cardElevated)
    }
}

public struct SubscriptionGuardPrimitiveView: View {
    public let data: SubscriptionGuardData
    public let onToggleFreeze: () -> Void

    public init(data: SubscriptionGuardData, onToggleFreeze: @escaping () -> Void) {
        self.data = data
        self.onToggleFreeze = onToggleFreeze
    }

    public var body: some View {
        HStack(spacing: 10) {
            VStack(alignment: .leading, spacing: 3) {
                Text(data.merchantName)
                    .font(LiquidTokens.Typography.headline)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                Text("Carte ••\(data.virtualCardLast4) • \(data.renewalDate) • \(data.status.label)")
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(data.status.isFrozen ? LiquidTokens.Colors.accentAlert : LiquidTokens.Colors.textSecondary)
            }
            Spacer()
            Text(LiquidCurrency.format(minor: data.amountMinor, currency: data.currency))
                .font(LiquidTokens.Typography.numericBody)
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
            Button(action: onToggleFreeze) {
                Text(data.status.isFrozen ? "Réactiver" : "Geler")
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(data.status.isFrozen ? LiquidTokens.Colors.textPrimary : LiquidTokens.Colors.accentAlert)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 6)
                    .background(Capsule().fill(LiquidTokens.Colors.canvasBackground))
                    .overlay(Capsule().strokeBorder(LiquidTokens.Colors.accentAlert.opacity(0.6), lineWidth: 1))
            }
            .buttonStyle(.plain)
        }
        .padding(12)
        .liquidCardSurface(cornerRadius: 14, fillColor: LiquidTokens.Colors.cardElevated)
    }
}

public struct TimelineStreamPrimitiveView: View {
    public let data: TimelineStreamData

    public init(data: TimelineStreamData) {
        self.data = data
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let delay = data.delayAlert {
                HStack(spacing: 6) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(LiquidTokens.Colors.accentAlert)
                    Text(delay)
                        .font(LiquidTokens.Typography.caption)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                }
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 10).fill(LiquidTokens.Colors.accentAlert.opacity(0.12)))
            }
            ForEach(data.events) { evt in
                HStack(spacing: 10) {
                    Text(evt.timeLabel)
                        .font(LiquidTokens.Typography.numericBody)
                        .foregroundStyle(LiquidTokens.Colors.accentAction)
                        .frame(width: 48, alignment: .leading)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(evt.title)
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        Text(evt.location)
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    }
                    Spacer()
                }
                .padding(10)
                .background(RoundedRectangle(cornerRadius: 12).fill(LiquidTokens.Colors.canvasBackground.opacity(0.75)))
            }
        }
        .padding(12)
        .liquidCardSurface(cornerRadius: 16, fillColor: LiquidTokens.Colors.cardElevated)
    }
}

public struct ProjectMicroActionPrimitiveView: View {
    public let data: ProjectMicroActionData
    public let onToggle: () -> Void

    public init(data: ProjectMicroActionData, onToggle: @escaping () -> Void) {
        self.data = data
        self.onToggle = onToggle
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(data.category.uppercased())
                    .font(LiquidTokens.Typography.eyebrow)
                    .foregroundStyle(LiquidTokens.Colors.accentAction)
                Spacer()
                Text("\(data.progressPct) %")
                    .font(LiquidTokens.Typography.monoLabel)
                    .foregroundStyle(LiquidTokens.Colors.accentFinance)
            }
            Text(data.title)
                .font(LiquidTokens.Typography.headline)
                .foregroundStyle(LiquidTokens.Colors.textPrimary)
            Button(action: onToggle) {
                HStack(spacing: 8) {
                    Image(systemName: data.completed ? "checkmark.circle.fill" : "circle")
                        .foregroundStyle(data.completed ? LiquidTokens.Colors.accentFinance : LiquidTokens.Colors.accentAction)
                    Text(data.nextAction)
                        .font(LiquidTokens.Typography.body)
                        .foregroundStyle(LiquidTokens.Colors.textPrimary)
                        .strikethrough(data.completed)
                    Spacer()
                }
            }
            .buttonStyle(.plain)
        }
        .padding(12)
        .liquidCardSurface(cornerRadius: 16, fillColor: LiquidTokens.Colors.cardElevated)
    }
}

// MARK: - CoreImage QR Code Generator

public enum LiquidQRCodeGenerator {
    public static func generate(from string: String) -> UIImage? {
        let context = CIContext()
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(string.utf8)
        filter.correctionLevel = "M"
        guard let outputImage = filter.outputImage else { return nil }
        let transform = CGAffineTransform(scaleX: 8, y: 8)
        let scaled = outputImage.transformed(by: transform)
        guard let cgImage = context.createCGImage(scaled, from: scaled.extent) else { return nil }
        return UIImage(cgImage: cgImage)
    }
}

private extension Array {
    subscript(safe index: Int) -> Element? {
        indices.contains(index) ? self[index] : nil
    }
}
