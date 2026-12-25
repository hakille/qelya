package os.liquidcards.design

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/**
 * Qelya Concept A Brand Mark — Folded OLED sapphire-to-emerald glass emblem
 * matching the adaptive launcher icon (`ic_launcher_foreground.xml`), enhanced with
 * an optional subtle status shimmer sweep.
 */
@Composable
fun QelyaBrandMark(
    size: Dp = 28.dp,
    isLive: Boolean = false,
    animateShimmer: Boolean = true,
    modifier: Modifier = Modifier
) {
    val infiniteTransition = rememberInfiniteTransition(label = "qelyaMarkShimmer")
    val shimmerProgress by infiniteTransition.animateFloat(
        initialValue = -0.35f,
        targetValue = 1.35f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 3600, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "shimmerOffset"
    )
    val livePulse by infiniteTransition.animateFloat(
        initialValue = 0.35f,
        targetValue = 0.85f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1800, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "liveGlow"
    )

    Canvas(modifier = modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height

        fun pt(nx: Float, ny: Float): Offset = Offset(w * nx, h * ny)

        // Subtle ambient halo behind the folded mark
        val haloColor = if (isLive) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAction
        drawCircle(
            brush = Brush.radialGradient(
                colors = listOf(
                    haloColor.copy(alpha = if (animateShimmer) 0.22f * livePulse else 0.16f),
                    Color.Transparent
                ),
                center = Offset(w * 0.52f, h * 0.52f),
                radius = w * 0.62f
            ),
            radius = w * 0.62f,
            center = Offset(w * 0.52f, h * 0.52f)
        )

        // Back Folded Sapphire Glass Plane (#60A5FA -> #3B82F6 -> #1D4ED8)
        val backPlane = Path().apply {
            moveTo(w * 0.22f, h * 0.18f)
            lineTo(w * 0.72f, h * 0.08f)
            quadraticTo(w * 0.80f, h * 0.07f, w * 0.80f, h * 0.16f)
            lineTo(w * 0.80f, h * 0.54f)
            quadraticTo(w * 0.80f, h * 0.61f, w * 0.73f, h * 0.63f)
            lineTo(w * 0.23f, h * 0.73f)
            quadraticTo(w * 0.15f, h * 0.74f, w * 0.15f, h * 0.66f)
            lineTo(w * 0.15f, h * 0.27f)
            quadraticTo(w * 0.15f, h * 0.20f, w * 0.22f, h * 0.18f)
            close()
        }
        drawPath(
            path = backPlane,
            brush = Brush.linearGradient(
                colors = listOf(
                    Color(0xFF60A5FA),
                    Color(0xFF3B82F6),
                    Color(0xFF1D4ED8)
                ),
                start = pt(0.15f, 0.10f),
                end = pt(0.80f, 0.72f)
            )
        )
        drawPath(
            path = backPlane,
            color = Color(0x55F8FAFC),
            style = Stroke(width = (w * 0.032f).coerceAtLeast(1f), join = StrokeJoin.Round)
        )

        // Depth shadow separating the two folded card planes
        val shadowPlane = Path().apply {
            moveTo(w * 0.28f, h * 0.38f)
            lineTo(w * 0.80f, h * 0.28f)
            lineTo(w * 0.85f, h * 0.78f)
            lineTo(w * 0.24f, h * 0.90f)
            close()
        }
        drawPath(path = shadowPlane, color = Color(0x660A0F1D))

        // Front Folded Emerald Glass Plane (#34D399 -> #10B981 -> #059669)
        val frontPlane = Path().apply {
            moveTo(w * 0.30f, h * 0.36f)
            lineTo(w * 0.80f, h * 0.26f)
            quadraticTo(w * 0.88f, h * 0.25f, w * 0.88f, h * 0.34f)
            lineTo(w * 0.88f, h * 0.73f)
            quadraticTo(w * 0.88f, h * 0.80f, w * 0.81f, h * 0.82f)
            lineTo(w * 0.31f, h * 0.92f)
            quadraticTo(w * 0.23f, h * 0.93f, w * 0.23f, h * 0.85f)
            lineTo(w * 0.23f, h * 0.45f)
            quadraticTo(w * 0.23f, h * 0.38f, w * 0.30f, h * 0.36f)
            close()
        }
        drawPath(
            path = frontPlane,
            brush = Brush.linearGradient(
                colors = listOf(
                    Color(0xFF34D399),
                    Color(0xFF10B981),
                    Color(0xFF059669)
                ),
                start = pt(0.23f, 0.30f),
                end = pt(0.88f, 0.92f)
            )
        )

        // Upper geometric glass sheen facet
        val facet = Path().apply {
            moveTo(w * 0.30f, h * 0.36f)
            lineTo(w * 0.80f, h * 0.26f)
            quadraticTo(w * 0.88f, h * 0.25f, w * 0.88f, h * 0.34f)
            lineTo(w * 0.88f, h * 0.46f)
            lineTo(w * 0.23f, h * 0.64f)
            lineTo(w * 0.23f, h * 0.45f)
            quadraticTo(w * 0.23f, h * 0.38f, w * 0.30f, h * 0.36f)
            close()
        }
        drawPath(
            path = facet,
            brush = Brush.linearGradient(
                colors = listOf(
                    Color(0x40F8FAFC),
                    Color(0x0CF8FAFC)
                ),
                start = pt(0.23f, 0.26f),
                end = pt(0.88f, 0.64f)
            )
        )

        // Subtle animated specular shimmer band sweeping across the front plane
        if (animateShimmer) {
            val sx = w * shimmerProgress
            drawPath(
                path = frontPlane,
                brush = Brush.linearGradient(
                    colors = listOf(
                        Color.Transparent,
                        Color(0x38F8FAFC),
                        Color.Transparent
                    ),
                    start = Offset(sx - w * 0.25f, 0f),
                    end = Offset(sx + w * 0.25f, h)
                )
            )
        }

        // Precision Qelya fold accent notch
        drawLine(
            color = Color(0xFFF8FAFC),
            start = pt(0.58f, 0.72f),
            end = pt(0.76f, 0.685f),
            strokeWidth = (w * 0.068f).coerceAtLeast(1.8f),
            cap = StrokeCap.Round
        )

        // Specular rim around front emerald plane
        drawPath(
            path = frontPlane,
            color = Color(0x66F8FAFC),
            style = Stroke(width = (w * 0.032f).coerceAtLeast(1f), join = StrokeJoin.Round)
        )
    }
}

/**
 * Dynamic Ambient OLED Aurora Glow positioned behind the Zero-Chrome Canvas.
 * Smoothly transitions between the calm deep obsidian sapphire/emerald breath
 * in the Living Void (`isCalmVoid = true`) and the active materialized surface's
 * signature accent color (Emerald for Bank, Cyan for Timeline/Weather, Violet
 * for Projects/Quiz, Amber for Nearby).
 */
@Composable
fun AmbientAuroraBackdrop(
    accentColor: Color,
    isCalmVoid: Boolean = false,
    secondaryAccentColor: Color = LiquidTokens.Colors.OrbSapphire,
    modifier: Modifier = Modifier
) {
    val animatedAccent by animateColorAsState(
        targetValue = accentColor,
        animationSpec = tween(durationMillis = 620, easing = FastOutSlowInEasing),
        label = "ambientAuroraColor"
    )
    val animatedSecondary by animateColorAsState(
        targetValue = secondaryAccentColor,
        animationSpec = tween(durationMillis = 620, easing = FastOutSlowInEasing),
        label = "ambientAuroraSecondary"
    )
    val breathTransition = rememberInfiniteTransition(label = "ambientAuroraBreath")
    val calmBreath by breathTransition.animateFloat(
        initialValue = 0.85f,
        targetValue = 1.15f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 5600, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "calmBreath"
    )

    Box(modifier = modifier.fillMaxSize()) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            // Pure deep OLED obsidian gradient (#060913 -> #0A0F1D)
            drawRect(
                brush = Brush.verticalGradient(
                    colors = listOf(
                        LiquidTokens.Colors.CanvasBackgroundDeep,
                        Color(0xFF070B16),
                        LiquidTokens.Colors.CanvasBackground
                    )
                )
            )

            if (isCalmVoid) {
                // Ultra-subtle deep sapphire & emerald atmospheric breath in the resting void
                val voidSapphireCenter = Offset(size.width * 0.50f, size.height * 0.44f)
                val voidSapphireRadius = size.width * 0.86f * calmBreath
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(
                            LiquidTokens.Colors.OrbSapphire.copy(alpha = 0.11f),
                            LiquidTokens.Colors.OrbCyan.copy(alpha = 0.04f),
                            Color.Transparent
                        ),
                        center = voidSapphireCenter,
                        radius = voidSapphireRadius
                    ),
                    radius = voidSapphireRadius,
                    center = voidSapphireCenter
                )

                val voidEmeraldCenter = Offset(size.width * 0.58f, size.height * 0.54f)
                val voidEmeraldRadius = size.width * 0.62f * (2f - calmBreath)
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(
                            LiquidTokens.Colors.OrbEmerald.copy(alpha = 0.06f),
                            Color.Transparent
                        ),
                        center = voidEmeraldCenter,
                        radius = voidEmeraldRadius
                    ),
                    radius = voidEmeraldRadius,
                    center = voidEmeraldCenter
                )
            } else {
                val primaryCenter = Offset(size.width * 0.50f, -size.height * 0.04f)
                val primaryRadius = size.width * 0.94f
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(
                            animatedAccent.copy(alpha = 0.21f),
                            animatedAccent.copy(alpha = 0.07f),
                            Color.Transparent
                        ),
                        center = primaryCenter,
                        radius = primaryRadius
                    ),
                    radius = primaryRadius,
                    center = primaryCenter
                )

                // Secondary subtle side sheen for spatial depth (e.g., Gold for Markets, Indigo for Notes)
                val sideCenter = Offset(size.width * 0.86f, size.height * 0.16f)
                val sideRadius = size.width * 0.52f
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(
                            animatedSecondary.copy(alpha = 0.11f),
                            Color.Transparent
                        ),
                        center = sideCenter,
                        radius = sideRadius
                    ),
                    radius = sideRadius,
                    center = sideCenter
                )
            }
        }
    }
}
