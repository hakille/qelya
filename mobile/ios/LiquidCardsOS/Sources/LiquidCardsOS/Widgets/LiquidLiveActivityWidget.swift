import Foundation
import SwiftUI

#if canImport(ActivityKit) && canImport(WidgetKit)
import ActivityKit
import WidgetKit

// MARK: - Live Activity Attributes (`ActivityKit`)

public enum LiquidLiveActivityMode: String, Codable, Hashable, Sendable {
    case focusSprint
    case transitAlert
    case proactivePulse
}

@available(iOS 17.0, *)
public struct LiquidActivityAttributes: ActivityAttributes {
    public struct ContentState: Codable, Hashable, Sendable {
        public var mode: LiquidLiveActivityMode
        public var title: String
        public var subtitle: String
        public var metricBadge: String
        public var toneRaw: String // "action" | "finance" | "alert"
        public var endDate: Date?
        public var progress: Double

        public init(
            mode: LiquidLiveActivityMode,
            title: String,
            subtitle: String,
            metricBadge: String,
            toneRaw: String,
            endDate: Date? = nil,
            progress: Double = 0.0
        ) {
            self.mode = mode
            self.title = title
            self.subtitle = subtitle
            self.metricBadge = metricBadge
            self.toneRaw = toneRaw
            self.endDate = endDate
            self.progress = progress
        }
    }

    public var sessionId: String
    public var categoryLabel: String

    public init(sessionId: String, categoryLabel: String) {
        self.sessionId = sessionId
        self.categoryLabel = categoryLabel
    }
}

// MARK: - Dynamic Island & Lock Screen Live Activity Widget (`WidgetKit`)

@available(iOS 17.0, *)
public struct LiquidLiveActivityWidget: Widget {
    public init() {}

    public var body: some WidgetConfiguration {
        ActivityConfiguration(for: LiquidActivityAttributes.self) { context in
            // Lock Screen / StandBy OLED Live Activity Banner
            lockScreenView(context: context)
                .activityBackgroundTint(LiquidTokens.Colors.canvasBackground)
                .activitySystemActionForegroundColor(LiquidTokens.Colors.textPrimary)
        } dynamicIsland: { context in
            let accent = accentColor(for: context.state.toneRaw)

            return DynamicIsland {
                // Expanded Dynamic Island
                DynamicIslandExpandedRegion(.leading) {
                    HStack(spacing: 6) {
                        Image(systemName: iconName(for: context.state.mode))
                            .font(.system(size: 15, weight: .semibold))
                            .foregroundStyle(accent)
                        Text(context.attributes.categoryLabel)
                            .font(LiquidTokens.Typography.eyebrow)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    }
                    .padding(.leading, 4)
                }

                DynamicIslandExpandedRegion(.trailing) {
                    Group {
                        if let endDate = context.state.endDate, context.state.mode == .focusSprint {
                            Text(timerInterval: Date.now...max(Date.now, endDate), countsDown: true)
                                .font(LiquidTokens.Typography.numericBody)
                                .foregroundStyle(accent)
                                .frame(minWidth: 48, alignment: .trailing)
                        } else {
                            Text(context.state.metricBadge)
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(accent)
                                .padding(.horizontal, 8)
                                .padding(.vertical, 3)
                                .background(Capsule().fill(accent.opacity(0.18)))
                        }
                    }
                    .padding(.trailing, 4)
                }

                DynamicIslandExpandedRegion(.center) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(context.state.title)
                            .font(LiquidTokens.Typography.headline)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                            .lineLimit(1)
                        Text(context.state.subtitle)
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            .lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }

                DynamicIslandExpandedRegion(.bottom) {
                    VStack(spacing: 6) {
                        GeometryReader { geo in
                            ZStack(alignment: .leading) {
                                Capsule().fill(LiquidTokens.Colors.cardBorder)
                                Capsule()
                                    .fill(accent)
                                    .frame(width: geo.size.width * CGFloat(min(1.0, max(0.08, context.state.progress))))
                            }
                        }
                        .frame(height: 5)

                        HStack {
                            Text(footerHint(for: context.state.mode))
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(LiquidTokens.Colors.textSecondary)
                            Spacer()
                            Text("Ouvrir")
                                .font(LiquidTokens.Typography.caption)
                                .foregroundStyle(accent)
                        }
                    }
                    .padding(.horizontal, 4)
                    .padding(.top, 4)
                }
            } compactLeading: {
                Image(systemName: iconName(for: context.state.mode))
                    .font(.system(size: 13, weight: .bold))
                    .foregroundStyle(accent)
                    .padding(.leading, 4)
            } compactTrailing: {
                if let endDate = context.state.endDate, context.state.mode == .focusSprint {
                    Text(timerInterval: Date.now...max(Date.now, endDate), countsDown: true)
                        .font(.system(size: 12, weight: .semibold).monospacedDigit())
                        .foregroundStyle(accent)
                        .frame(maxWidth: 44)
                } else {
                    Text(context.state.metricBadge)
                        .font(.system(size: 11, weight: .bold).monospacedDigit())
                        .foregroundStyle(accent)
                }
            } minimal: {
                Image(systemName: iconName(for: context.state.mode))
                    .font(.system(size: 12, weight: .bold))
                    .foregroundStyle(accent)
            }
            .keylineTint(accent)
        }
    }

    @ViewBuilder
    private func lockScreenView(context: ActivityViewContext<LiquidActivityAttributes>) -> some View {
        let accent = accentColor(for: context.state.toneRaw)

        HStack(spacing: 12) {
            ZStack {
                Circle()
                    .fill(accent.opacity(0.18))
                    .frame(width: 42, height: 42)
                Image(systemName: iconName(for: context.state.mode))
                    .font(.system(size: 18, weight: .semibold))
                    .foregroundStyle(accent)
            }

            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(context.attributes.categoryLabel.uppercased())
                        .font(LiquidTokens.Typography.eyebrow)
                        .foregroundStyle(accent)
                    Spacer()
                    if let endDate = context.state.endDate, context.state.mode == .focusSprint {
                        Text(timerInterval: Date.now...max(Date.now, endDate), countsDown: true)
                            .font(LiquidTokens.Typography.numericBody)
                            .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    } else {
                        Text(context.state.metricBadge)
                            .font(LiquidTokens.Typography.caption)
                            .foregroundStyle(accent)
                    }
                }

                Text(context.state.title)
                    .font(LiquidTokens.Typography.headline)
                    .foregroundStyle(LiquidTokens.Colors.textPrimary)
                    .lineLimit(1)

                Text(context.state.subtitle)
                    .font(LiquidTokens.Typography.caption)
                    .foregroundStyle(LiquidTokens.Colors.textSecondary)
                    .lineLimit(1)
            }
        }
        .padding(16)
        .background(LiquidTokens.Colors.cardSurface)
    }

    private func iconName(for mode: LiquidLiveActivityMode) -> String {
        switch mode {
        case .focusSprint: return "timer"
        case .transitAlert: return "tram.fill"
        case .proactivePulse: return "sparkles"
        }
    }

    private func accentColor(for toneRaw: String) -> Color {
        switch toneRaw {
        case "finance": return LiquidTokens.Colors.accentFinance
        case "alert": return LiquidTokens.Colors.accentAlert
        default: return LiquidTokens.Colors.accentAction
        }
    }

    private func footerHint(for mode: LiquidLiveActivityMode) -> String {
        switch mode {
        case .focusSprint: return "Session Focus 15 min active"
        case .transitAlert: return "Alternative Ligne 14 prête"
        case .proactivePulse: return "Suggestion proactive prête"
        }
    }
}
#endif

// MARK: - Live Activity Lifecycle Coordinator

@MainActor
public final class LiquidLiveActivityManager {
    public static let shared = LiquidLiveActivityManager()

    #if canImport(ActivityKit) && canImport(WidgetKit)
    private var activeActivity: Activity<LiquidActivityAttributes>?
    #endif

    private init() {}

    public func startFocusSprint(projectTitle: String, endDate: Date) {
        #if canImport(ActivityKit) && canImport(WidgetKit)
        guard ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        endActiveActivity()

        let attributes = LiquidActivityAttributes(
            sessionId: "focus_\(UUID().uuidString.prefix(6))",
            categoryLabel: "Focus 15 min"
        )
        let state = LiquidActivityAttributes.ContentState(
            mode: .focusSprint,
            title: projectTitle,
            subtitle: "Concentration sans distraction",
            metricBadge: "15:00",
            toneRaw: "action",
            endDate: endDate,
            progress: 0.15
        )
        let content = ActivityContent(state: state, staleDate: endDate)
        activeActivity = try? Activity<LiquidActivityAttributes>.request(
            attributes: attributes,
            content: content,
            pushType: nil
        )
        #endif
    }

    public func startTransitAlert(lineSummary: String, marginMinutes: Int) {
        #if canImport(ActivityKit) && canImport(WidgetKit)
        guard ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        endActiveActivity()

        let attributes = LiquidActivityAttributes(
            sessionId: "transit_\(UUID().uuidString.prefix(6))",
            categoryLabel: "Alerte Trajet"
        )
        let state = LiquidActivityAttributes.ContentState(
            mode: .transitAlert,
            title: lineSummary,
            subtitle: "Basculer sur Ligne 14 pour garder votre marge",
            metricBadge: "+\(marginMinutes) min",
            toneRaw: "alert",
            endDate: nil,
            progress: 0.72
        )
        let content = ActivityContent(state: state, staleDate: Date().addingTimeInterval(1800))
        activeActivity = try? Activity<LiquidActivityAttributes>.request(
            attributes: attributes,
            content: content,
            pushType: nil
        )
        #endif
    }

    public func startProactivePulse(title: String, sourceApp: String) {
        #if canImport(ActivityKit) && canImport(WidgetKit)
        guard ActivityAuthorizationInfo().areActivitiesEnabled else { return }
        endActiveActivity()

        let attributes = LiquidActivityAttributes(
            sessionId: "pulse_\(UUID().uuidString.prefix(6))",
            categoryLabel: sourceApp
        )
        let state = LiquidActivityAttributes.ContentState(
            mode: .proactivePulse,
            title: title,
            subtitle: "Touchez pour ouvrir la carte",
            metricBadge: "Prêt",
            toneRaw: "finance",
            endDate: nil,
            progress: 0.50
        )
        let content = ActivityContent(state: state, staleDate: Date().addingTimeInterval(1200))
        activeActivity = try? Activity<LiquidActivityAttributes>.request(
            attributes: attributes,
            content: content,
            pushType: nil
        )
        #endif
    }

    public func endActiveActivity() {
        #if canImport(ActivityKit) && canImport(WidgetKit)
        guard let activity = activeActivity else { return }
        activeActivity = nil
        Task {
            await activity.end(nil, dismissalPolicy: .immediate)
        }
        #endif
    }
}
