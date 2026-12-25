import SwiftUI
import UIKit

/// Canonical Liquid Cards OS Design System tokens.
/// Strictly adheres to OLED Minimalism:
/// Deep Night Blue canvas (`#0A0F1D`), elevated slate surfaces (`#151D2F`, `#1B253B`),
/// crisp 1px hairline borders (`#26324D`), optical white typography (`#F8FAFC`),
/// slate metadata (`#94A3B8`), and functional accents only (Electric Blue, Emerald, Amber).
/// Zero purple accents anywhere.
public enum LiquidTokens {

    // MARK: - Palette (Strict OLED Minimalism — Zero Purple)

    public enum Colors {
        /// Deep Night Blue canvas background (`#0A0F1D`)
        public static let canvasBackground = Color(hex: 0x0A0F1D)

        /// Primary card surface (`#151D2F`)
        public static let cardSurface = Color(hex: 0x151D2F)

        /// Elevated inner card / control surface (`#1B253B`)
        public static let cardElevated = Color(hex: 0x1B253B)

        /// Crisp 1px card border (`#26324D`)
        public static let cardBorder = Color(hex: 0x26324D)

        /// Primary optical white text (`#F8FAFC`)
        public static let textPrimary = Color(hex: 0xF8FAFC)

        /// Secondary metadata & captions (`#94A3B8`)
        public static let textSecondary = Color(hex: 0x94A3B8)

        /// Functional Accent: Electric Blue (`#3B82F6`) — primary actions & intelligence
        public static let accentAction = Color(hex: 0x3B82F6)

        /// Functional Accent: Emerald (`#10B981`) — financial verification & confirmations
        public static let accentFinance = Color(hex: 0x10B981)

        /// Functional Accent: Amber (`#F59E0B`) — alerts, warnings & delays
        public static let accentAlert = Color(hex: 0xF59E0B)

        /// Functional Accent: Cyan (`#06B6D4`) — ambient Temps / schedule glow
        public static let accentCyan = Color(hex: 0x06B6D4)

        /// Subtle inset track for meters, pills, and input capsules
        public static let surfaceInset = Color(hex: 0x1B253B).opacity(0.72)

        /// Translucent OLED scrim behind overlays
        public static let overlayScrim = Color(hex: 0x0A0F1D).opacity(0.80)

        /// Dynamic ambient OLED aurora tint synced to the active pillar (Zero Purple).
        public static func auroraTint(for pillar: MasterCardKind) -> Color {
            switch pillar {
            case .vaultPay:
                return accentFinance
            case .livingTimeline:
                return accentCyan
            case .executionDeck:
                return accentAction
            case .spatialRadar:
                return accentAlert
            }
        }

        /// Dynamic ambient OLED aurora tint synced to the materialized surface (Zero Purple).
        public static func auroraTint(for surface: ActiveSurface) -> Color {
            switch surface {
            case .empty:
                return accentAction
            case .bank:
                return accentFinance
            case .timeline:
                return accentCyan
            case .projects:
                return accentAction
            case .nearby:
                return accentAlert
            case .timer:
                return accentCyan
            case .markets:
                return accentFinance
            case .notes:
                return accentAlert
            case .generated(let card):
                return accent(for: card.tone)
            }
        }

        /// Resolves a semantic tone to its exact functional accent color.
        public static func accent(for tone: SemanticTone) -> Color {
            switch tone {
            case .neutral:
                return textSecondary
            case .action:
                return accentAction
            case .finance:
                return accentFinance
            case .alert:
                return accentAlert
            }
        }
    }

    // MARK: - Brand Metadata

    public enum Brand {
        public static let name: String = "Qelya"
        public static let version: String = "0.7.0"
        public static let taglineFR: String = "Votre quotidien, sans friction"
    }

    // MARK: - Typography (SF Pro + Monospaced Digits)

    public enum Typography {
        /// Hero financial or KPI figure with strict tabular monospaced digits.
        public static let heroMetric = Font.system(size: 36, weight: .bold, design: .default).monospacedDigit()

        /// Large secondary metric (weather temp, focus timer, calculator output).
        public static let displayMetric = Font.system(size: 28, weight: .bold, design: .default).monospacedDigit()

        /// Section / Card display title.
        public static let cardTitle = Font.system(size: 20, weight: .semibold, design: .default)

        /// Sub-header or emphasized row title.
        public static let headline = Font.system(size: 16, weight: .semibold, design: .default)

        /// Standard body text.
        public static let body = Font.system(size: 14, weight: .regular, design: .default)

        /// Tabular numeric body (prices, ETAs, margins, balances).
        public static let numericBody = Font.system(size: 15, weight: .semibold, design: .default).monospacedDigit()

        /// Monospaced compact label for numeric figures, masks, and timers.
        public static let monoLabel = Font.system(size: 11, weight: .medium, design: .monospaced)

        /// Backward-compatible alias for compact monospaced labels.
        public static let monoTelemetry = monoLabel

        /// Compact uppercase eyebrow label.
        public static let eyebrow = Font.system(size: 11, weight: .bold, design: .default)

        /// Secondary metadata caption.
        public static let caption = Font.system(size: 12, weight: .medium, design: .default).monospacedDigit()
    }

    // MARK: - Geometry & Spacing

    public enum Layout {
        public static let cardCornerRadius: CGFloat = 24
        public static let innerCornerRadius: CGFloat = 14
        public static let pillCornerRadius: CGFloat = 999
        public static let borderWidth: CGFloat = 1
        public static let cardPadding: CGFloat = 20
        public static let sectionSpacing: CGFloat = 14
        public static let itemSpacing: CGFloat = 10
        public static let omniBarHeight: CGFloat = 60
    }

    // MARK: - 120Hz ProMotion Spring Curves

    public enum Motion {
        /// Master Deck horizontal card snapping physics (120Hz crisp settle).
        public static let masterSnap = Animation.spring(response: 0.32, dampingFraction: 0.86, blendDuration: 0.08)

        /// Ephemeral Card elevation & spatial morph.
        public static let ephemeralPresent = Animation.spring(response: 0.36, dampingFraction: 0.82, blendDuration: 0.1)

        /// Swipe-left dissolve back into the Master Deck.
        public static let ephemeralDissolve = Animation.spring(response: 0.28, dampingFraction: 0.90, blendDuration: 0.05)

        /// Micro-interaction feedback (toggles, chips, split rebalance).
        public static let microTap = Animation.spring(response: 0.22, dampingFraction: 0.78, blendDuration: 0.04)

        /// Continuous 800ms payment hold progress animation tick.
        public static let holdTick = Animation.linear(duration: 0.016)
    }

    // MARK: - Security Constants

    public enum Security {
        /// Mandatory minimum hold duration (800 ms) for payment confirmation.
        public static let minimumPayHoldDurationMs: Int = 800

        /// Canonical cryptographic domain separator shared with gateway signer.
        public static let txDomainSeparator: String = "LIQUID_CARDS_OS_TX_V1"
    }

    // MARK: - Tactile Haptics

    @MainActor
    public enum Haptics {
        public static func light() {
            UIImpactFeedbackGenerator(style: .light).impactOccurred()
        }

        public static func medium() {
            UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        }

        public static func rigid() {
            UIImpactFeedbackGenerator(style: .rigid).impactOccurred()
        }

        public static func success() {
            UINotificationFeedbackGenerator().notificationOccurred(.success)
        }

        public static func warning() {
            UINotificationFeedbackGenerator().notificationOccurred(.warning)
        }

        public static func error() {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
        }
    }
}

// MARK: - Semantic Tone

public enum SemanticTone: String, Codable, Sendable, CaseIterable {
    case neutral
    case action
    case finance
    case alert

    public init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        let raw = (try? container.decode(String.self))?.lowercased() ?? "neutral"
        switch raw {
        case "action": self = .action
        case "finance": self = .finance
        case "alert": self = .alert
        default: self = .neutral
        }
    }
}

// MARK: - Color Hex Helper

public extension Color {
    init(hex: UInt32, alpha: Double = 1.0) {
        let red = Double((hex >> 16) & 0xFF) / 255.0
        let green = Double((hex >> 8) & 0xFF) / 255.0
        let blue = Double(hex & 0xFF) / 255.0
        self.init(.sRGB, red: red, green: green, blue: blue, opacity: alpha)
    }
}

// MARK: - Reusable Surface Modifier

public struct LiquidCardSurfaceModifier: ViewModifier {
    let cornerRadius: CGFloat
    let borderColor: Color
    let fillColor: Color

    public init(
        cornerRadius: CGFloat = LiquidTokens.Layout.cardCornerRadius,
        borderColor: Color = LiquidTokens.Colors.cardBorder,
        fillColor: Color = LiquidTokens.Colors.cardSurface
    ) {
        self.cornerRadius = cornerRadius
        self.borderColor = borderColor
        self.fillColor = fillColor
    }

    public func body(content: Content) -> some View {
        content
            .background(
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .fill(fillColor)
            )
            .overlay(
                RoundedRectangle(cornerRadius: cornerRadius, style: .continuous)
                    .strokeBorder(borderColor, lineWidth: LiquidTokens.Layout.borderWidth)
            )
    }
}

public extension View {
    func liquidCardSurface(
        cornerRadius: CGFloat = LiquidTokens.Layout.cardCornerRadius,
        borderColor: Color = LiquidTokens.Colors.cardBorder,
        fillColor: Color = LiquidTokens.Colors.cardSurface
    ) -> some View {
        modifier(LiquidCardSurfaceModifier(
            cornerRadius: cornerRadius,
            borderColor: borderColor,
            fillColor: fillColor
        ))
    }
}
