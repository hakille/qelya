package os.liquidcards.design

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.SpringSpec
import androidx.compose.animation.core.spring
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Semantic functional tones enforced across Liquid Cards OS.
 * Strict OLED Minimalism — zero purple, zero decorative gradients.
 */
enum class SemanticTone {
    NEUTRAL,
    ACTION,
    FINANCE,
    ALERT
}

/**
 * Canonical Liquid Cards OS Design System tokens.
 * Exact OLED palette:
 * - `#0A0F1D` Canvas Background
 * - `#151D2F` Card Surface
 * - `#1B253B` Elevated Card Surface
 * - `#26324D` Hairline Border
 * - `#F8FAFC` Primary Text
 * - `#94A3B8` Secondary Text
 * - `#3B82F6` Electric Blue (Actions & Spatial)
 * - `#10B981` Emerald (Finance & Verified Confirmations)
 * - `#F59E0B` Amber (Alerts & Warnings)
 */
object LiquidTokens {
    object Colors {
        /** Deepest OLED Obsidian Void background (`#060913`) */
        val CanvasBackgroundDeep = Color(0xFF060913)

        /** Deep Night Blue canvas background (`#0A0F1D`) */
        val CanvasBackground = Color(0xFF0A0F1D)

        /** Primary card surface (`#151D2F`) */
        val CardSurface = Color(0xFF151D2F)

        /** Elevated surface for active controls, pills & bottom sheets (`#1B253B`) */
        val CardSurfaceElevated = Color(0xFF1B253B)

        /** Crisp 1px hairline border (`#26324D`) */
        val CardBorder = Color(0xFF26324D)

        /** Primary optical white text (`#F8FAFC`) */
        val TextPrimary = Color(0xFFF8FAFC)

        /** Secondary metadata & captions (`#94A3B8`) */
        val TextSecondary = Color(0xFF94A3B8)

        /** Restrained whisper copy for the Living Void (`#8FA2BE`) */
        val TextWhisper = Color(0xFF8FA2BE)

        /** Living Orb procedural caustics palette */
        val OrbSapphire = Color(0xFF2563EB)
        val OrbCyan = Color(0xFF38BDF8)
        val OrbEmerald = Color(0xFF10B981)

        /** Functional Accent: Electric Blue (`#3B82F6`) — primary actions & spatial */
        val AccentAction = Color(0xFF3B82F6)

        /** Functional Accent: Emerald (`#10B981`) — financial verification & confirmations */
        val AccentFinance = Color(0xFF10B981)

        /** Functional Accent: Amber (`#F59E0B`) — subscription warnings & transit alerts */
        val AccentAlert = Color(0xFFF59E0B)

        /** Pillar signature accents for ambient OLED aurora & active deck pills */
        val PillarArgent = Color(0xFF10B981)   // Emerald
        val PillarTemps = Color(0xFF38BDF8)    // Cyan
        val PillarProjets = Color(0xFFA78BFA)  // Violet
        val PillarAutour = Color(0xFFF59E0B)   // Amber

        /** v0.7.0 Living Surface accents (Markets Coral/Gold, Notes Indigo) */
        val MarketCoral = Color(0xFFFB7185)
        val MarketGold = Color(0xFFFBBF24)
        val NotesIndigo = Color(0xFF818CF8)

        /** Inset container fill derived from CanvasBackground */
        val SurfaceInset = Color(0xCC0A0F1D)

        /** OLED scrim beneath floating cards and overlays */
        val OverlayScrim = Color(0xCC0A0F1D)

        fun accentFor(tone: SemanticTone): Color = when (tone) {
            SemanticTone.NEUTRAL -> TextSecondary
            SemanticTone.ACTION -> AccentAction
            SemanticTone.FINANCE -> AccentFinance
            SemanticTone.ALERT -> AccentAlert
        }
    }

    object TypographyTokens {
        val HeroMetric = TextStyle(
            fontFamily = FontFamily.SansSerif,
            fontWeight = FontWeight.Bold,
            fontSize = 34.sp,
            lineHeight = 40.sp,
            fontFeatureSettings = "tnum"
        )

        val CardTitle = TextStyle(
            fontFamily = FontFamily.SansSerif,
            fontWeight = FontWeight.SemiBold,
            fontSize = 20.sp,
            lineHeight = 26.sp
        )

        val Headline = TextStyle(
            fontFamily = FontFamily.SansSerif,
            fontWeight = FontWeight.SemiBold,
            fontSize = 15.sp,
            lineHeight = 21.sp
        )

        val Body = TextStyle(
            fontFamily = FontFamily.SansSerif,
            fontWeight = FontWeight.Normal,
            fontSize = 14.sp,
            lineHeight = 20.sp
        )

        val NumericBody = TextStyle(
            fontFamily = FontFamily.SansSerif,
            fontWeight = FontWeight.SemiBold,
            fontSize = 15.sp,
            lineHeight = 20.sp,
            fontFeatureSettings = "tnum"
        )

        val MonoTelemetry = TextStyle(
            fontFamily = FontFamily.SansSerif,
            fontWeight = FontWeight.SemiBold,
            fontSize = 11.sp,
            lineHeight = 15.sp,
            letterSpacing = 0.3.sp,
            fontFeatureSettings = "tnum"
        )

        val Eyebrow = TextStyle(
            fontFamily = FontFamily.SansSerif,
            fontWeight = FontWeight.Bold,
            fontSize = 11.sp,
            lineHeight = 14.sp,
            letterSpacing = 0.7.sp
        )

        val Caption = TextStyle(
            fontFamily = FontFamily.SansSerif,
            fontWeight = FontWeight.Medium,
            fontSize = 12.sp,
            lineHeight = 16.sp,
            fontFeatureSettings = "tnum"
        )
    }

    object Layout {
        val CardCornerRadius = 24.dp
        val InnerCornerRadius = 16.dp
        val BorderWidth = 1.dp
        val CardPadding = 18.dp
        val SectionSpacing = 14.dp
        val ItemSpacing = 10.dp
        val OmniBarHeight = 60.dp
    }

    object Motion {
        fun <T> masterSnapSpec(): SpringSpec<T> = spring(
            dampingRatio = 0.86f,
            stiffness = Spring.StiffnessMediumLow
        )

        fun <T> ephemeralPresentSpec(): SpringSpec<T> = spring(
            dampingRatio = 0.82f,
            stiffness = Spring.StiffnessMedium
        )

        fun <T> microTapSpec(): SpringSpec<T> = spring(
            dampingRatio = 0.78f,
            stiffness = Spring.StiffnessHigh
        )
    }

    object Security {
        const val MINIMUM_PAY_HOLD_DURATION_MS: Long = 800L
        const val TX_DOMAIN_SEPARATOR: String = "LIQUID_CARDS_OS_TX_V1"
    }
}

private val LiquidOledColorScheme = darkColorScheme(
    primary = LiquidTokens.Colors.AccentAction,
    onPrimary = LiquidTokens.Colors.TextPrimary,
    secondary = LiquidTokens.Colors.AccentFinance,
    onSecondary = LiquidTokens.Colors.CanvasBackground,
    tertiary = LiquidTokens.Colors.AccentAlert,
    onTertiary = LiquidTokens.Colors.CanvasBackground,
    background = LiquidTokens.Colors.CanvasBackground,
    onBackground = LiquidTokens.Colors.TextPrimary,
    surface = LiquidTokens.Colors.CardSurface,
    onSurface = LiquidTokens.Colors.TextPrimary,
    surfaceVariant = LiquidTokens.Colors.CardSurfaceElevated,
    onSurfaceVariant = LiquidTokens.Colors.TextSecondary,
    outline = LiquidTokens.Colors.CardBorder,
    error = LiquidTokens.Colors.AccentAlert,
    onError = LiquidTokens.Colors.CanvasBackground
)

private val LiquidMaterialTypography = Typography(
    displaySmall = LiquidTokens.TypographyTokens.HeroMetric,
    headlineSmall = LiquidTokens.TypographyTokens.CardTitle,
    titleMedium = LiquidTokens.TypographyTokens.Headline,
    bodyMedium = LiquidTokens.TypographyTokens.Body,
    labelMedium = LiquidTokens.TypographyTokens.Caption,
    labelSmall = LiquidTokens.TypographyTokens.MonoTelemetry
)

@Composable
fun LiquidCardsTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = LiquidOledColorScheme,
        typography = LiquidMaterialTypography,
        content = content
    )
}
