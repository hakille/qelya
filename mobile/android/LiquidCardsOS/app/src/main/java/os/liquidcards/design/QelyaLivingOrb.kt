package os.liquidcards.design

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/**
 * Qelya v0.6.0 Flagship Procedural Living Orb.
 *
 * Pure Jetpack Compose [Canvas] luminous presence rendered in the optical center of the
 * Zero-Chrome Living Void (zero external bitmaps):
 * - Multi-layered soft breathing aura halo (Deep Sapphire `#2563EB` -> Liquid Cyan `#38BDF8` -> subtle Emerald `#10B981` caustics)
 * - Counter-rotating fluid interference caustic rings
 * - Luminous obsidian-glass core sphere with orbiting internal caustics & VisionOS specular crescent
 * - Gently breathes at rest (`0.96f..1.04f`) and shifts into energetic radial ripples while
 *   voice-listening or materializing an interface
 * - Directly interactive: tapping triggers French voice dictation with subtle haptic feedback
 */
@Composable
fun QelyaLivingOrb(
    isListening: Boolean,
    isLoading: Boolean,
    hapticsEnabled: Boolean = true,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    size: Dp = 232.dp
) {
    val haptic = LocalHapticFeedback.current
    val interactionSource = remember { MutableInteractionSource() }
    val isPressed by interactionSource.collectIsPressedAsState()
    val isEnergetic = isListening || isLoading

    val infiniteTransition = rememberInfiniteTransition(label = "qelyaLivingOrb")

    // Gentle resting breath (0.96f..1.04f)
    val restBreath by infiniteTransition.animateFloat(
        initialValue = 0.96f,
        targetValue = 1.04f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 4200, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "orbRestBreath"
    )

    // Energetic faster breath when listening or generating
    val activePulse by infiniteTransition.animateFloat(
        initialValue = 0.95f,
        targetValue = 1.09f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 820, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "orbActivePulse"
    )

    // Primary orbital rotation for caustic interference rings
    val orbitAngleSlow by infiniteTransition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 15000, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "orbOrbitSlow"
    )

    // Counter-rotating faster orbital angle
    val orbitAngleFast by infiniteTransition.animateFloat(
        initialValue = 360f,
        targetValue = 0f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 5200, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "orbOrbitFast"
    )

    // Continuous ripple phase (0f..1f) for energetic concentric waves
    val ripplePhase by infiniteTransition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1450, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "orbRipplePhase"
    )

    // Smooth energy factor blending resting serenity -> active ripples
    val energyLevel by animateFloatAsState(
        targetValue = if (isEnergetic) 1f else 0f,
        animationSpec = tween(durationMillis = 420, easing = FastOutSlowInEasing),
        label = "orbEnergyLevel"
    )

    val pressScale by animateFloatAsState(
        targetValue = if (isPressed) 0.93f else 1f,
        animationSpec = spring(
            dampingRatio = Spring.DampingRatioMediumBouncy,
            stiffness = Spring.StiffnessMedium
        ),
        label = "orbPressScale"
    )

    val currentBreath = restBreath * (1f - energyLevel) + activePulse * energyLevel

    Box(
        modifier = modifier
            .size(size)
            .scale(pressScale)
            .semantics {
                contentDescription = "Parler à Qelya"
                role = Role.Button
            }
            .clickable(
                interactionSource = interactionSource,
                indication = null
            ) {
                if (hapticsEnabled) {
                    haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                }
                onClick()
            },
        contentAlignment = Alignment.Center
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val cx = this.size.width * 0.5f
            val cy = this.size.height * 0.5f
            val center = Offset(cx, cy)
            val minDim = minOf(this.size.width, this.size.height)
            val coreRadius = minDim * 0.275f * currentBreath

            val sapphire = LiquidTokens.Colors.OrbSapphire
            val cyan = LiquidTokens.Colors.OrbCyan
            val emerald = LiquidTokens.Colors.OrbEmerald

            val angleDeg = if (isEnergetic) orbitAngleFast else orbitAngleSlow
            val rad = (orbitAngleSlow * PI / 180.0).toFloat()
            val fastRad = (orbitAngleFast * PI / 180.0).toFloat()

            // 1. Wide Deep Atmospheric Aura Halo (Sapphire -> Cyan -> Emerald)
            val outerAuraRadius = minDim * (0.49f + 0.05f * energyLevel) * currentBreath
            drawCircle(
                brush = Brush.radialGradient(
                    colorStops = arrayOf(
                        0.0f to cyan.copy(alpha = 0.24f + 0.14f * energyLevel),
                        0.38f to sapphire.copy(alpha = 0.18f + 0.10f * energyLevel),
                        0.70f to emerald.copy(alpha = 0.08f + 0.06f * energyLevel),
                        1.0f to Color.Transparent
                    ),
                    center = center,
                    radius = outerAuraRadius
                ),
                radius = outerAuraRadius,
                center = center
            )

            // 2. Energetic Concentric Radial Ripples (Voice Listening / Live Intent Loading)
            if (energyLevel > 0.02f) {
                for (ringIndex in 0..2) {
                    val staggered = (ripplePhase + ringIndex / 3f) % 1f
                    val rippleRadius = coreRadius * (1.02f + staggered * 0.88f)
                    val fadeCurve = (1f - staggered) * (1f - staggered)
                    val rippleColor = when (ringIndex) {
                        0 -> cyan
                        1 -> emerald
                        else -> sapphire
                    }
                    drawCircle(
                        color = rippleColor.copy(alpha = fadeCurve * 0.52f * energyLevel),
                        radius = rippleRadius,
                        center = center,
                        style = Stroke(width = (2.4f - staggered * 1.4f).dp.toPx().coerceAtLeast(1f))
                    )
                }
            } else {
                // Whisper-soft ambient orbital guide ring at rest
                drawCircle(
                    color = cyan.copy(alpha = 0.08f),
                    radius = coreRadius * 1.38f,
                    center = center,
                    style = Stroke(width = 1.dp.toPx())
                )
            }

            // 3. Rotating Fluid Interference Caustic Rings
            val ringRadiusA = coreRadius * 1.18f
            rotate(degrees = angleDeg, pivot = center) {
                drawOval(
                    brush = Brush.sweepGradient(
                        colors = listOf(
                            Color.Transparent,
                            sapphire.copy(alpha = 0.55f + 0.25f * energyLevel),
                            cyan.copy(alpha = 0.80f),
                            Color(0x99F8FAFC),
                            emerald.copy(alpha = 0.52f),
                            Color.Transparent
                        ),
                        center = center
                    ),
                    topLeft = Offset(cx - ringRadiusA, cy - ringRadiusA * 0.86f),
                    size = Size(ringRadiusA * 2f, ringRadiusA * 1.72f),
                    style = Stroke(
                        width = (1.6f + 0.7f * energyLevel).dp.toPx(),
                        cap = StrokeCap.Round
                    )
                )
            }

            val ringRadiusB = coreRadius * 1.10f
            rotate(degrees = -orbitAngleSlow * 1.35f + 48f, pivot = center) {
                drawOval(
                    brush = Brush.sweepGradient(
                        colors = listOf(
                            Color.Transparent,
                            emerald.copy(alpha = 0.62f + 0.22f * energyLevel),
                            cyan.copy(alpha = 0.48f),
                            Color.Transparent,
                            sapphire.copy(alpha = 0.42f),
                            Color.Transparent
                        ),
                        center = center
                    ),
                    topLeft = Offset(cx - ringRadiusB * 0.88f, cy - ringRadiusB),
                    size = Size(ringRadiusB * 1.76f, ringRadiusB * 2f),
                    style = Stroke(
                        width = (1.3f + 0.5f * energyLevel).dp.toPx(),
                        cap = StrokeCap.Round
                    )
                )
            }

            // 4. Luminous Obsidian-Glass Core Sphere
            drawCircle(
                brush = Brush.radialGradient(
                    colorStops = arrayOf(
                        0.0f to Color(0xFF13264D),
                        0.55f to Color(0xFF0C1833),
                        0.88f to Color(0xFF070E20),
                        1.0f to Color(0xFF050A17)
                    ),
                    center = Offset(cx - coreRadius * 0.18f, cy - coreRadius * 0.22f),
                    radius = coreRadius * 1.15f
                ),
                radius = coreRadius,
                center = center
            )

            // 5. Internal Orbiting Liquid Caustic Clouds (Sapphire/Cyan + Emerald)
            val causticOffsetA = Offset(
                x = cx + cos(rad) * coreRadius * 0.28f,
                y = cy + sin(rad * 1.3f) * coreRadius * 0.26f
            )
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        cyan.copy(alpha = 0.68f + 0.18f * energyLevel),
                        sapphire.copy(alpha = 0.36f),
                        Color.Transparent
                    ),
                    center = causticOffsetA,
                    radius = coreRadius * 0.82f
                ),
                radius = coreRadius * 0.96f,
                center = center
            )

            val causticOffsetB = Offset(
                x = cx + cos(fastRad + 2.1f) * coreRadius * 0.30f,
                y = cy + sin(fastRad + 1.1f) * coreRadius * 0.28f
            )
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        emerald.copy(alpha = 0.50f + 0.22f * energyLevel),
                        cyan.copy(alpha = 0.18f),
                        Color.Transparent
                    ),
                    center = causticOffsetB,
                    radius = coreRadius * 0.72f
                ),
                radius = coreRadius * 0.96f,
                center = center
            )

            // Soft inner core bloom
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        Color(0x99F8FAFC).copy(alpha = 0.36f + 0.22f * energyLevel),
                        cyan.copy(alpha = 0.16f),
                        Color.Transparent
                    ),
                    center = Offset(cx - coreRadius * 0.16f, cy - coreRadius * 0.18f),
                    radius = coreRadius * 0.56f
                ),
                radius = coreRadius * 0.62f,
                center = center
            )

            // 6. VisionOS-Grade Top-Left Specular Glass Crescent & Precision Rim
            val specularCenter = Offset(cx - coreRadius * 0.30f, cy - coreRadius * 0.34f)
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        Color(0x88F8FAFC),
                        Color(0x18F8FAFC),
                        Color.Transparent
                    ),
                    center = specularCenter,
                    radius = coreRadius * 0.42f
                ),
                radius = coreRadius * 0.42f,
                center = specularCenter
            )

            // Delicate iridescent glass rim
            drawCircle(
                brush = Brush.linearGradient(
                    colors = listOf(
                        Color(0x70F8FAFC),
                        cyan.copy(alpha = 0.42f),
                        sapphire.copy(alpha = 0.26f),
                        emerald.copy(alpha = 0.46f)
                    ),
                    start = Offset(cx - coreRadius, cy - coreRadius),
                    end = Offset(cx + coreRadius, cy + coreRadius)
                ),
                radius = coreRadius,
                center = center,
                style = Stroke(width = 1.25.dp.toPx())
            )
        }
    }
}
