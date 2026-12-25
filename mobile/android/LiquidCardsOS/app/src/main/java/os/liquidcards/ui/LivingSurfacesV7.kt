package os.liquidcards.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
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
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.PushPin
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Replay
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import os.liquidcards.core.MarketAsset
import os.liquidcards.core.QelyaNote
import os.liquidcards.core.TimerUiState
import os.liquidcards.design.LiquidTokens
import java.text.NumberFormat
import java.util.Locale
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.sin

// ============================================================================
// 1. Native Interactive Timer & Pomodoro Surface (Apple Watch Ultra × VisionOS)
// ============================================================================

private data class TimerPresetChip(
    val label: String,
    val seconds: Int,
    val title: String,
    val isStopwatch: Boolean = false
)

private val DefaultTimerPresets = listOf(
    TimerPresetChip("1 min", 60, "Minuteur 1 min"),
    TimerPresetChip("5 min", 300, "Minuteur 5 min"),
    TimerPresetChip("15 min", 900, "Minuteur 15 min"),
    TimerPresetChip("Pomodoro 25m", 1500, "Pomodoro"),
    TimerPresetChip("Chrono", 0, "Chronomètre", isStopwatch = true)
)

/**
 * Qelya v0.7.0 Native Interactive Timer & Pomodoro Surface.
 *
 * Crafted in an Apple Watch Ultra × VisionOS OLED aesthetic:
 * - Precision 60-tick bezel dial + custom Compose [Canvas] glowing circular progress ring
 *   (emerald -> cyan -> amber in final 30s) with smooth animated sweep & luminous comet tip
 * - Crisp tabular countdown (`05:00`) with zero layout jitter
 * - Horizontally scrollable preset quick pills (`1 min`, `5 min`, `15 min`, `Pomodoro 25m`, `Chrono`)
 * - Tactile Play/Pause primary emerald pill, Reset & `+1 min` obsidian glass buttons
 * - Celebratory dual-pulse haptic vibration on countdown completion
 */
@Composable
fun TimerSurfaceView(
    timer: TimerUiState,
    hapticsEnabled: Boolean = true,
    onToggleRun: () -> Unit,
    onReset: () -> Unit,
    onAddSeconds: (Int) -> Unit,
    onSelectPreset: (seconds: Int, label: String) -> Unit,
    onStartStopwatch: () -> Unit,
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current

    // Celebratory double-pulse haptic feedback when countdown reaches zero
    var wasCompleted by remember { mutableStateOf(timer.completed) }
    LaunchedEffect(timer.completed, hapticsEnabled) {
        if (timer.completed && !wasCompleted && hapticsEnabled) {
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
            delay(170L)
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        }
        wasCompleted = timer.completed
    }

    val isFinalThirty = !timer.isStopwatch && !timer.completed && timer.remainingSeconds in 1..30
    val rawProgress = when {
        timer.completed -> 1f
        timer.isStopwatch -> ((timer.remainingSeconds % 60).toFloat() / 60f)
        else -> (timer.remainingSeconds.toFloat() / timer.totalSeconds.coerceAtLeast(1).toFloat()).coerceIn(0f, 1f)
    }

    val animatedSweepProgress by animateFloatAsState(
        targetValue = rawProgress,
        animationSpec = tween(durationMillis = 420, easing = FastOutSlowInEasing),
        label = "timerRingSweep"
    )

    val ringPrimaryColor by animateColorAsState(
        targetValue = when {
            timer.completed -> LiquidTokens.Colors.AccentFinance
            isFinalThirty -> LiquidTokens.Colors.AccentAlert
            timer.isStopwatch -> LiquidTokens.Colors.PillarTemps
            rawProgress > 0.5f -> LiquidTokens.Colors.AccentFinance
            else -> LiquidTokens.Colors.PillarTemps
        },
        animationSpec = tween(durationMillis = 480, easing = FastOutSlowInEasing),
        label = "timerRingPrimary"
    )

    val ringSecondaryColor by animateColorAsState(
        targetValue = when {
            timer.completed -> LiquidTokens.Colors.OrbCyan
            isFinalThirty -> LiquidTokens.Colors.MarketGold
            timer.isStopwatch -> LiquidTokens.Colors.AccentFinance
            rawProgress > 0.5f -> LiquidTokens.Colors.PillarTemps
            else -> LiquidTokens.Colors.AccentAction
        },
        animationSpec = tween(durationMillis = 480, easing = FastOutSlowInEasing),
        label = "timerRingSecondary"
    )

    val pulseTransition = rememberInfiniteTransition(label = "timerGlowPulse")
    val ambientGlow by pulseTransition.animateFloat(
        initialValue = 0.72f,
        targetValue = 1.0f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = if (isFinalThirty) 700 else 1900, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "timerAmbientGlow"
    )

    val statusBadgeText = when {
        timer.completed -> "Terminé"
        timer.isRunning && timer.isStopwatch -> "Chrono actif"
        timer.isRunning -> "En cours"
        timer.isStopwatch && timer.remainingSeconds > 0 -> "En pause"
        timer.remainingSeconds < timer.totalSeconds -> "En pause"
        else -> "Prêt"
    }

    LivingSurfaceContainer(
        borderAccent = ringPrimaryColor.copy(alpha = 0.34f),
        modifier = modifier
    ) {
        // Header Row
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Top
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(3.dp)
            ) {
                Text(
                    text = if (timer.isStopwatch) "CHRONOMÈTRE" else "TEMPS ACTIF",
                    style = LiquidTokens.TypographyTokens.Eyebrow,
                    color = LiquidTokens.Colors.TextSecondary
                )
                Text(
                    text = timer.label.ifBlank { if (timer.isStopwatch) "Chronomètre" else "Minuteur" },
                    style = LiquidTokens.TypographyTokens.CardTitle,
                    color = LiquidTokens.Colors.TextPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            Spacer(modifier = Modifier.width(10.dp))

            Row(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(ringPrimaryColor.copy(alpha = 0.14f))
                    .border(1.dp, ringPrimaryColor.copy(alpha = 0.45f), CircleShape)
                    .padding(horizontal = 10.dp, vertical = 5.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(6.dp)
                        .clip(CircleShape)
                        .background(
                            ringPrimaryColor.copy(
                                alpha = if (timer.isRunning || timer.completed) ambientGlow else 0.7f
                            )
                        )
                )
                Text(
                    text = statusBadgeText,
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = ringPrimaryColor
                )
            }
        }

        // Precision Glowing Circular Dial (Responsive for 360dp phones)
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 4.dp),
            contentAlignment = Alignment.Center
        ) {
            val isCompact = maxWidth < 316.dp
            val dialSize = minOf(maxWidth - 16.dp, 236.dp).coerceAtLeast(184.dp)
            val clockFontSize = when {
                timer.remainingSeconds >= 3600 && isCompact -> 34.sp
                timer.remainingSeconds >= 3600 -> 38.sp
                isCompact -> 42.sp
                else -> 48.sp
            }

            Box(
                modifier = Modifier.size(dialSize),
                contentAlignment = Alignment.Center
            ) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    val cx = size.width * 0.5f
                    val cy = size.height * 0.5f
                    val center = Offset(cx, cy)
                    val outerRadius = minOf(size.width, size.height) * 0.48f
                    val ringRadius = outerRadius * 0.84f
                    val strokePx = (if (isCompact) 9.5.dp else 11.dp).toPx()

                    // Soft radial halo behind dial
                    drawCircle(
                        brush = Brush.radialGradient(
                            colors = listOf(
                                ringPrimaryColor.copy(alpha = (if (timer.isRunning || timer.completed) 0.16f else 0.08f) * ambientGlow),
                                ringSecondaryColor.copy(alpha = 0.04f),
                                Color.Transparent
                            ),
                            center = center,
                            radius = outerRadius * 1.06f
                        ),
                        radius = outerRadius * 1.06f,
                        center = center
                    )

                    // Apple Watch Ultra style 60-tick precision bezel
                    for (tick in 0 until 60) {
                        val isCardinal = tick % 5 == 0
                        val angleRad = ((tick * 6f) - 90f) * PI / 180.0
                        val cosA = cos(angleRad).toFloat()
                        val sinA = sin(angleRad).toFloat()
                        val tickOuter = outerRadius
                        val tickInner = outerRadius - (if (isCardinal) 7.dp else 3.5.dp).toPx()
                        val tickFraction = tick / 60f
                        val isLit = tickFraction <= animatedSweepProgress && animatedSweepProgress > 0.001f
                        drawLine(
                            color = when {
                                isLit && isCardinal -> ringPrimaryColor.copy(alpha = 0.85f)
                                isLit -> ringSecondaryColor.copy(alpha = 0.45f)
                                isCardinal -> Color(0xFF334466).copy(alpha = 0.70f)
                                else -> Color(0xFF23304A).copy(alpha = 0.55f)
                            },
                            start = Offset(cx + cosA * tickInner, cy + sinA * tickInner),
                            end = Offset(cx + cosA * tickOuter, cy + sinA * tickOuter),
                            strokeWidth = (if (isCardinal) 1.7.dp else 1.dp).toPx(),
                            cap = StrokeCap.Round
                        )
                    }

                    // Recessed obsidian track ring
                    drawCircle(
                        color = Color(0xFF0B1222),
                        radius = ringRadius,
                        center = center,
                        style = Stroke(width = strokePx)
                    )
                    drawCircle(
                        color = LiquidTokens.Colors.CardBorder.copy(alpha = 0.55f),
                        radius = ringRadius,
                        center = center,
                        style = Stroke(width = 1.dp.toPx())
                    )

                    // Sweep progress arc
                    val sweepDeg = (animatedSweepProgress * 360f).coerceIn(0f, 360f)
                    if (sweepDeg > 0.5f) {
                        val arcTopLeft = Offset(cx - ringRadius, cy - ringRadius)
                        val arcSize = Size(ringRadius * 2f, ringRadius * 2f)

                        // Outer luminous bloom stroke
                        drawArc(
                            brush = Brush.sweepGradient(
                                colors = listOf(
                                    ringPrimaryColor.copy(alpha = 0.34f * ambientGlow),
                                    ringSecondaryColor.copy(alpha = 0.28f * ambientGlow),
                                    ringPrimaryColor.copy(alpha = 0.34f * ambientGlow)
                                ),
                                center = center
                            ),
                            startAngle = -90f,
                            sweepAngle = sweepDeg,
                            useCenter = false,
                            topLeft = arcTopLeft,
                            size = arcSize,
                            style = Stroke(width = strokePx + 7.dp.toPx(), cap = StrokeCap.Round)
                        )

                        // Crisp glowing main arc
                        drawArc(
                            brush = Brush.linearGradient(
                                colors = listOf(ringPrimaryColor, ringSecondaryColor),
                                start = Offset(cx, cy - ringRadius),
                                end = Offset(cx, cy + ringRadius)
                            ),
                            startAngle = -90f,
                            sweepAngle = sweepDeg,
                            useCenter = false,
                            topLeft = arcTopLeft,
                            size = arcSize,
                            style = Stroke(width = strokePx, cap = StrokeCap.Round)
                        )

                        // Specular tip beacon at leading edge
                        val tipAngleRad = ((sweepDeg - 90f) * PI / 180.0).toFloat()
                        val tipCenter = Offset(
                            x = cx + cos(tipAngleRad) * ringRadius,
                            y = cy + sin(tipAngleRad) * ringRadius
                        )
                        drawCircle(
                            color = Color(0xFFF8FAFC).copy(alpha = 0.92f),
                            radius = (strokePx * 0.30f).coerceAtLeast(2.5f),
                            center = tipCenter
                        )
                    }
                }

                // Centered Tabular Countdown Display
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(
                        text = formatTimerClock(timer.remainingSeconds),
                        style = LiquidTokens.TypographyTokens.HeroMetric.copy(
                            fontSize = clockFontSize,
                            lineHeight = clockFontSize * 1.1f,
                            fontWeight = FontWeight.Bold,
                            letterSpacing = (-0.5).sp
                        ),
                        color = if (timer.completed) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary,
                        maxLines = 1
                    )
                    Text(
                        text = when {
                            timer.completed -> "Temps écoulé !"
                            timer.isStopwatch -> "Temps écoulé"
                            else -> "sur ${formatTimerClock(timer.totalSeconds)}"
                        },
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = if (isFinalThirty) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.TextWhisper
                    )
                }
            }
        }

        // Preset Quick Pills (Smooth horizontal scroll -> zero clipping on 360dp phones)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            DefaultTimerPresets.forEach { preset ->
                val isSelected = if (preset.isStopwatch) {
                    timer.isStopwatch
                } else {
                    !timer.isStopwatch && timer.totalSeconds == preset.seconds
                }
                val bg by animateColorAsState(
                    targetValue = if (isSelected) ringPrimaryColor.copy(alpha = 0.18f) else LiquidTokens.Colors.SurfaceInset,
                    label = "presetBg"
                )
                val border by animateColorAsState(
                    targetValue = if (isSelected) ringPrimaryColor.copy(alpha = 0.65f) else LiquidTokens.Colors.CardBorder,
                    label = "presetBorder"
                )

                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(bg)
                        .border(1.dp, border, CircleShape)
                        .clickable {
                            if (hapticsEnabled) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                            if (preset.isStopwatch) {
                                onStartStopwatch()
                            } else {
                                onSelectPreset(preset.seconds, preset.title)
                            }
                        }
                        .padding(horizontal = 13.dp, vertical = 8.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = preset.label,
                        style = LiquidTokens.TypographyTokens.Caption.copy(
                            fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Medium
                        ),
                        color = if (isSelected) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary,
                        maxLines = 1
                    )
                }
            }
        }

        // Primary Tactile Controls Row (Reset · Play/Pause Emerald Pill · +1 min)
        val playInteraction = remember { MutableInteractionSource() }
        val isPlayPressed by playInteraction.collectIsPressedAsState()
        val playScale by animateFloatAsState(
            targetValue = if (isPlayPressed) 0.95f else 1f,
            animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMedium),
            label = "timerPlayScale"
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            // Reset Glass Button
            Row(
                modifier = Modifier
                    .height(50.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(18.dp))
                    .clickable {
                        if (hapticsEnabled) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        onReset()
                    }
                    .padding(horizontal = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center
            ) {
                Icon(
                    imageVector = Icons.Filled.Replay,
                    contentDescription = "Réinitialiser",
                    tint = LiquidTokens.Colors.TextPrimary,
                    modifier = Modifier.size(18.dp)
                )
            }

            // Primary Emerald Play / Pause Pill
            val primaryLabel = when {
                timer.completed -> "Relancer"
                timer.isRunning -> "Pause"
                timer.isStopwatch && timer.remainingSeconds > 0 -> "Reprendre"
                !timer.isStopwatch && timer.remainingSeconds < timer.totalSeconds -> "Reprendre"
                else -> "Démarrer"
            }

            Row(
                modifier = Modifier
                    .weight(1f)
                    .height(50.dp)
                    .scale(playScale)
                    .clip(RoundedCornerShape(18.dp))
                    .background(
                        if (timer.isRunning) {
                            Brush.horizontalGradient(
                                colors = listOf(
                                    LiquidTokens.Colors.AccentFinance.copy(alpha = 0.24f),
                                    LiquidTokens.Colors.PillarTemps.copy(alpha = 0.20f)
                                )
                            )
                        } else {
                            Brush.horizontalGradient(
                                colors = listOf(
                                    Color(0xFF10B981),
                                    Color(0xFF059669)
                                )
                            )
                        }
                    )
                    .border(
                        width = 1.dp,
                        color = if (timer.isRunning) LiquidTokens.Colors.AccentFinance.copy(alpha = 0.65f)
                        else Color(0x66F8FAFC),
                        shape = RoundedCornerShape(18.dp)
                    )
                    .clickable(
                        interactionSource = playInteraction,
                        indication = null
                    ) {
                        if (hapticsEnabled) {
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                        }
                        if (timer.completed) {
                            onReset()
                            onToggleRun()
                        } else {
                            onToggleRun()
                        }
                    }
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center
            ) {
                Icon(
                    imageVector = if (timer.isRunning) Icons.Filled.Pause else Icons.Filled.PlayArrow,
                    contentDescription = primaryLabel,
                    tint = if (timer.isRunning) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.CanvasBackgroundDeep,
                    modifier = Modifier.size(20.dp)
                )
                Spacer(modifier = Modifier.width(6.dp))
                Text(
                    text = primaryLabel,
                    style = LiquidTokens.TypographyTokens.Headline.copy(fontWeight = FontWeight.SemiBold),
                    color = if (timer.isRunning) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.CanvasBackgroundDeep,
                    maxLines = 1
                )
            }

            // +1 min Glass Button
            val canAddMinute = !timer.isStopwatch
            Box(
                modifier = Modifier
                    .height(50.dp)
                    .clip(RoundedCornerShape(18.dp))
                    .background(LiquidTokens.Colors.SurfaceInset.copy(alpha = if (canAddMinute) 1f else 0.45f))
                    .border(
                        1.dp,
                        if (canAddMinute) LiquidTokens.Colors.CardBorder else LiquidTokens.Colors.CardBorder.copy(alpha = 0.4f),
                        RoundedCornerShape(18.dp)
                    )
                    .clickable(enabled = canAddMinute) {
                        if (hapticsEnabled) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        onAddSeconds(60)
                    }
                    .padding(horizontal = 14.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = "+1 min",
                    style = LiquidTokens.TypographyTokens.NumericBody.copy(fontSize = 13.sp),
                    color = if (canAddMinute) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary.copy(alpha = 0.45f),
                    maxLines = 1
                )
            }
        }
    }
}

private fun formatTimerClock(totalSeconds: Int): String {
    val safe = totalSeconds.coerceAtLeast(0)
    val hours = safe / 3600
    val minutes = (safe % 3600) / 60
    val seconds = safe % 60
    return if (hours > 0) {
        String.format(Locale.FRANCE, "%d:%02d:%02d", hours, minutes, seconds)
    } else {
        String.format(Locale.FRANCE, "%02d:%02d", minutes, seconds)
    }
}

// ============================================================================
// 2. Native Live Crypto & Markets Surface
// ============================================================================

/**
 * Qelya v0.7.0 Native Live Crypto & Markets Surface.
 *
 * - Crisp header (`"Marchés en direct"`, animated live pulse dot, `EUR / USD` switcher pill, refresh button)
 * - OLED glass asset cards for BTC, ETH, SOL, and Or (XAU) with live tabular prices,
 *   emerald/coral 24h `%` badges, and smooth custom Compose [Canvas] sparkline curves
 * - Smooth edge-fade scroll polish & zero visual clipping on 360dp screens
 */
@Composable
fun MarketsSurfaceView(
    assets: List<MarketAsset>,
    currency: String,
    isLoading: Boolean,
    lastUpdatedLabel: String,
    hapticsEnabled: Boolean = true,
    onSelectCurrency: (String) -> Unit,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current
    val isLiveFeed = assets.any { it.isLive }

    val pulseTransition = rememberInfiniteTransition(label = "marketsLivePulse")
    val liveDotAlpha by pulseTransition.animateFloat(
        initialValue = 0.40f,
        targetValue = 1.0f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 1200, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "marketsDotAlpha"
    )
    val refreshAngle by pulseTransition.animateFloat(
        initialValue = 0f,
        targetValue = 360f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 900, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "marketsRefreshSpin"
    )

    LivingSurfaceContainer(
        borderAccent = LiquidTokens.Colors.PillarArgent.copy(alpha = 0.30f),
        modifier = modifier
    ) {
        // Crisp Header: Title + Live Pulse Dot + EUR/USD Switcher + Refresh (360dp-safe)
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp)
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(
                                (if (isLiveFeed) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.MarketGold)
                                    .copy(alpha = liveDotAlpha)
                            )
                    )
                    Text(
                        text = if (isLiveFeed) "TEMPS RÉEL" else "COURS INDICATIFS",
                        style = LiquidTokens.TypographyTokens.Eyebrow,
                        color = if (isLiveFeed) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.MarketGold,
                        maxLines = 1
                    )
                }
                Text(
                    text = "Marchés en direct",
                    style = LiquidTokens.TypographyTokens.CardTitle.copy(fontSize = 18.sp, lineHeight = 23.sp),
                    color = LiquidTokens.Colors.TextPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            // Segmented EUR / USD Currency Switcher Pill
            Row(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                    .padding(2.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(2.dp)
            ) {
                listOf("EUR", "USD").forEach { code ->
                    val active = currency.equals(code, ignoreCase = true)
                    val bg by animateColorAsState(
                        targetValue = if (active) LiquidTokens.Colors.AccentFinance.copy(alpha = 0.22f) else Color.Transparent,
                        label = "currencyBg"
                    )
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(bg)
                            .border(
                                width = if (active) 1.dp else 0.dp,
                                color = if (active) LiquidTokens.Colors.AccentFinance.copy(alpha = 0.55f) else Color.Transparent,
                                shape = CircleShape
                            )
                            .clickable {
                                if (!active) {
                                    if (hapticsEnabled) {
                                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                    }
                                    onSelectCurrency(code)
                                }
                            }
                            .padding(horizontal = 8.dp, vertical = 5.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = code,
                            style = LiquidTokens.TypographyTokens.Caption.copy(
                                fontSize = 11.sp,
                                fontWeight = if (active) FontWeight.Bold else FontWeight.Medium
                            ),
                            color = if (active) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                        )
                    }
                }
            }

            // Refresh Glass Button
            Box(
                modifier = Modifier
                    .size(32.dp)
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                    .clickable(enabled = !isLoading) {
                        if (hapticsEnabled) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        onRefresh()
                    },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Filled.Refresh,
                    contentDescription = "Actualiser les marchés",
                    tint = if (isLoading) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary,
                    modifier = Modifier
                        .size(15.dp)
                        .rotate(if (isLoading) refreshAngle else 0f)
                )
            }
        }

        // Subtle French status caption
        Text(
            text = if (isLoading) "Actualisation des cours…" else lastUpdatedLabel.ifBlank { "Cours de référence" },
            style = LiquidTokens.TypographyTokens.Caption,
            color = LiquidTokens.Colors.TextWhisper,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis
        )

        // Glass Asset Cards
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            assets.forEach { asset ->
                MarketAssetGlassCard(
                    asset = asset,
                    currency = currency
                )
            }
        }
    }
}

@Composable
private fun MarketAssetGlassCard(
    asset: MarketAsset,
    currency: String
) {
    val isPositive = asset.change24hPct >= 0.0
    val trendColor = if (isPositive) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.MarketCoral
    val assetAccent = marketAssetAccent(asset.symbol)
    val price = if (currency.equals("USD", ignoreCase = true)) asset.priceUsd else asset.priceEur
    val cardShape = RoundedCornerShape(18.dp)

    BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
        val isCompact = maxWidth < 306.dp
        val medallionSize = if (isCompact) 34.dp else 38.dp
        val sparkWidth = if (isCompact) 50.dp else 64.dp
        val cardHorizontalPadding = if (isCompact) 11.dp else 13.dp
        val itemGap = if (isCompact) 8.dp else 10.dp

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(cardShape)
                .background(
                    Brush.verticalGradient(
                        colors = listOf(
                            Color(0xFF121B2E),
                            Color(0xFF0E1626)
                        )
                    )
                )
                .border(1.dp, LiquidTokens.Colors.CardBorder.copy(alpha = 0.85f), cardShape)
                .padding(horizontal = cardHorizontalPadding, vertical = 13.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(itemGap)
        ) {
            // Signature Asset Medallion
            Box(
                modifier = Modifier
                    .size(medallionSize)
                    .clip(CircleShape)
                    .background(assetAccent.copy(alpha = 0.16f))
                    .border(1.dp, assetAccent.copy(alpha = 0.45f), CircleShape),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = marketAssetGlyph(asset.symbol),
                    style = LiquidTokens.TypographyTokens.Headline.copy(
                        fontSize = if (isCompact) 14.sp else 15.sp,
                        fontWeight = FontWeight.Bold
                    ),
                    color = assetAccent
                )
            }

            // Symbol & Name
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(2.dp)
            ) {
                Text(
                    text = asset.symbol,
                    style = LiquidTokens.TypographyTokens.Headline.copy(fontSize = if (isCompact) 14.sp else 15.sp),
                    color = LiquidTokens.Colors.TextPrimary,
                    maxLines = 1
                )
                Text(
                    text = asset.name,
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }

            // Smooth Custom Compose Canvas Sparkline Curve
            MarketSparklineCanvas(
                points = asset.sparkline,
                strokeColor = trendColor,
                modifier = Modifier
                    .width(sparkWidth)
                    .height(30.dp)
            )

            // Tabular Live Price + 24h Badge
            Column(
                horizontalAlignment = Alignment.End,
                verticalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                AnimatedContent(
                    targetState = formatMarketPrice(price, currency),
                    transitionSpec = { fadeIn(tween(200)) togetherWith fadeOut(tween(150)) },
                    label = "assetPriceTransition"
                ) { formattedPrice ->
                    Text(
                        text = formattedPrice,
                        style = LiquidTokens.TypographyTokens.NumericBody.copy(
                            fontSize = if (isCompact) 13.5.sp else 14.sp,
                            fontWeight = FontWeight.SemiBold
                        ),
                        color = LiquidTokens.Colors.TextPrimary,
                        maxLines = 1
                    )
                }

                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(trendColor.copy(alpha = 0.15f))
                        .border(1.dp, trendColor.copy(alpha = 0.35f), CircleShape)
                        .padding(horizontal = 7.dp, vertical = 2.dp)
                ) {
                    Text(
                        text = formatMarketPercent(asset.change24hPct),
                        style = LiquidTokens.TypographyTokens.MonoTelemetry.copy(fontSize = 11.sp),
                        color = trendColor,
                        maxLines = 1
                    )
                }
            }
        }
    }
}

@Composable
private fun MarketSparklineCanvas(
    points: List<Float>,
    strokeColor: Color,
    modifier: Modifier = Modifier
) {
    Canvas(modifier = modifier) {
        val safePoints = if (points.size >= 2) points else listOf(1f, 1.01f, 1f)
        val minVal = safePoints.minOrNull() ?: 0f
        val maxVal = safePoints.maxOrNull() ?: 1f
        val range = (maxVal - minVal).takeIf { it > 0.0001f } ?: 1f

        val padY = 4.dp.toPx()
        val padX = 3.dp.toPx()
        val usableW = (size.width - padX * 2f).coerceAtLeast(1f)
        val usableH = (size.height - padY * 2f).coerceAtLeast(1f)
        val stepX = usableW / (safePoints.size - 1).coerceAtLeast(1)

        val coords = safePoints.mapIndexed { index, value ->
            val norm = (value - minVal) / range
            Offset(
                x = padX + index * stepX,
                y = padY + (1f - norm) * usableH
            )
        }

        val linePath = Path().apply {
            moveTo(coords.first().x, coords.first().y)
            for (i in 0 until coords.lastIndex) {
                val p0 = coords[i]
                val p1 = coords[i + 1]
                val midX = (p0.x + p1.x) * 0.5f
                cubicTo(midX, p0.y, midX, p1.y, p1.x, p1.y)
            }
        }

        val fillPath = Path().apply {
            addPath(linePath)
            lineTo(coords.last().x, size.height)
            lineTo(coords.first().x, size.height)
            close()
        }

        drawPath(
            path = fillPath,
            brush = Brush.verticalGradient(
                colors = listOf(
                    strokeColor.copy(alpha = 0.24f),
                    Color.Transparent
                ),
                startY = padY,
                endY = size.height
            )
        )

        drawPath(
            path = linePath,
            color = strokeColor,
            style = Stroke(
                width = 2.dp.toPx(),
                cap = StrokeCap.Round,
                join = StrokeJoin.Round
            )
        )

        // Subtle luminous end-point dot
        val lastPt = coords.last()
        drawCircle(
            color = strokeColor.copy(alpha = 0.32f),
            radius = 4.dp.toPx(),
            center = lastPt
        )
        drawCircle(
            color = strokeColor,
            radius = 2.dp.toPx(),
            center = lastPt
        )
    }
}

private fun marketAssetAccent(symbol: String): Color = when (symbol.uppercase(Locale.ROOT)) {
    "BTC" -> LiquidTokens.Colors.AccentAlert
    "ETH" -> LiquidTokens.Colors.NotesIndigo
    "SOL" -> LiquidTokens.Colors.AccentFinance
    "XAU" -> LiquidTokens.Colors.MarketGold
    else -> LiquidTokens.Colors.PillarTemps
}

private fun marketAssetGlyph(symbol: String): String = when (symbol.uppercase(Locale.ROOT)) {
    "BTC" -> "₿"
    "ETH" -> "Ξ"
    "SOL" -> "◎"
    "XAU" -> "Au"
    else -> symbol.take(2).uppercase(Locale.ROOT)
}

private fun formatMarketPrice(value: Double, currency: String): String {
    val isUsd = currency.equals("USD", ignoreCase = true)
    val nf = NumberFormat.getNumberInstance(Locale.FRANCE).apply {
        val decimals = if (abs(value) >= 1000.0) 0 else 2
        minimumFractionDigits = decimals
        maximumFractionDigits = decimals
    }
    val formatted = nf.format(value)
    return if (isUsd) "$$formatted" else "$formatted €"
}

private fun formatMarketPercent(deltaPct: Double): String {
    val sign = if (deltaPct >= 0.0) "+" else "−"
    val formatted = String.format(Locale.FRANCE, "%.1f", abs(deltaPct))
    return "$sign$formatted %"
}

// ============================================================================
// 3. Native Persistent Smart Notes Surface
// ============================================================================

/**
 * Qelya v0.7.0 Native Persistent Smart Notes Surface.
 *
 * - Clean inline quick-add obsidian glass field at the top (`"Nouvelle note…"` + `+`)
 * - Dedicated pinned notes section (`ÉPINGLÉES`) + regular notes section
 * - Interactive tap-to-check animated strikethrough & subtle dim
 * - Tactile pin toggle and delete action — pure OLED glass cards with generous breathing space
 */
@Composable
fun NotesSurfaceView(
    notes: List<QelyaNote>,
    hapticsEnabled: Boolean = true,
    onAddNote: (String) -> Unit,
    onToggleDone: (String) -> Unit,
    onTogglePin: (String) -> Unit,
    onDeleteNote: (String) -> Unit,
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current
    var draftText by remember { mutableStateOf("") }

    fun submitDraft() {
        val clean = draftText.trim()
        if (clean.isNotEmpty()) {
            if (hapticsEnabled) {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            }
            onAddNote(clean)
            draftText = ""
        }
    }

    val pinnedNotes = remember(notes) { notes.filter { it.pinned } }
    val regularNotes = remember(notes) { notes.filterNot { it.pinned } }
    val remainingCount = remember(notes) { notes.count { !it.done } }

    LivingSurfaceContainer(
        borderAccent = LiquidTokens.Colors.PillarProjets.copy(alpha = 0.34f),
        modifier = modifier
    ) {
        // Header Row
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Top
        ) {
            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(3.dp)
            ) {
                Text(
                    text = "MÉMOIRE RAPIDE",
                    style = LiquidTokens.TypographyTokens.Eyebrow,
                    color = LiquidTokens.Colors.PillarProjets
                )
                Text(
                    text = "Mes notes",
                    style = LiquidTokens.TypographyTokens.CardTitle,
                    color = LiquidTokens.Colors.TextPrimary
                )
            }

            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.PillarProjets.copy(alpha = 0.14f))
                    .border(1.dp, LiquidTokens.Colors.PillarProjets.copy(alpha = 0.45f), CircleShape)
                    .padding(horizontal = 10.dp, vertical = 5.dp)
            ) {
                val badgeLabel = when {
                    notes.isEmpty() -> "Vide"
                    remainingCount == 0 -> "Tout fait"
                    remainingCount == 1 -> "1 active"
                    else -> "$remainingCount actives"
                }
                Text(
                    text = badgeLabel,
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.PillarProjets
                )
            }
        }

        // Inline Quick-Add Glass Field ("Nouvelle note…" + "+")
        val hasDraft = draftText.isNotBlank()
        val addBorder by animateColorAsState(
            targetValue = if (hasDraft) LiquidTokens.Colors.PillarProjets.copy(alpha = 0.65f)
            else LiquidTokens.Colors.CardBorder,
            label = "noteDraftBorder"
        )
        val inputShape = RoundedCornerShape(18.dp)

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(inputShape)
                .background(LiquidTokens.Colors.SurfaceInset)
                .border(1.dp, addBorder, inputShape)
                .padding(start = 14.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Box(
                modifier = Modifier.weight(1f),
                contentAlignment = Alignment.CenterStart
            ) {
                if (draftText.isEmpty()) {
                    Text(
                        text = "Nouvelle note…",
                        style = LiquidTokens.TypographyTokens.Body,
                        color = LiquidTokens.Colors.TextWhisper,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }
                BasicTextField(
                    value = draftText,
                    onValueChange = { draftText = it },
                    singleLine = true,
                    textStyle = LiquidTokens.TypographyTokens.Body.copy(
                        color = LiquidTokens.Colors.TextPrimary
                    ),
                    cursorBrush = SolidColor(LiquidTokens.Colors.PillarProjets),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Done),
                    keyboardActions = KeyboardActions(onDone = { submitDraft() }),
                    modifier = Modifier.fillMaxWidth()
                )
            }

            Box(
                modifier = Modifier
                    .size(36.dp)
                    .clip(CircleShape)
                    .background(
                        if (hasDraft) LiquidTokens.Colors.PillarProjets
                        else LiquidTokens.Colors.CardSurfaceElevated
                    )
                    .border(
                        1.dp,
                        if (hasDraft) Color(0x55F8FAFC) else LiquidTokens.Colors.CardBorder,
                        CircleShape
                    )
                    .semantics {
                        contentDescription = "Ajouter une note"
                        role = Role.Button
                    }
                    .clickable(enabled = hasDraft) { submitDraft() },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Filled.Add,
                    contentDescription = "Ajouter",
                    tint = if (hasDraft) LiquidTokens.Colors.CanvasBackgroundDeep else LiquidTokens.Colors.TextSecondary,
                    modifier = Modifier.size(18.dp)
                )
            }
        }

        // Empty State or Note Lists
        if (notes.isEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(18.dp))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder.copy(alpha = 0.7f), RoundedCornerShape(18.dp))
                    .padding(horizontal = 20.dp, vertical = 26.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Text(
                    text = "Aucune note pour l'instant",
                    style = LiquidTokens.TypographyTokens.Headline,
                    color = LiquidTokens.Colors.TextPrimary,
                    textAlign = TextAlign.Center
                )
                Text(
                    text = "Ajoutez une idée ci-dessus ou dites « Note : acheter du café ».",
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextWhisper,
                    textAlign = TextAlign.Center
                )
            }
        } else {
            if (pinnedNotes.isNotEmpty()) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                    modifier = Modifier.padding(top = 2.dp)
                ) {
                    Icon(
                        imageVector = Icons.Filled.PushPin,
                        contentDescription = null,
                        tint = LiquidTokens.Colors.MarketGold,
                        modifier = Modifier.size(12.dp)
                    )
                    Text(
                        text = "ÉPINGLÉES",
                        style = LiquidTokens.TypographyTokens.Eyebrow,
                        color = LiquidTokens.Colors.MarketGold
                    )
                }

                Column(
                    modifier = Modifier.fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(9.dp)
                ) {
                    pinnedNotes.forEach { note ->
                        SmartNoteGlassCard(
                            note = note,
                            hapticsEnabled = hapticsEnabled,
                            onToggleDone = { onToggleDone(note.id) },
                            onTogglePin = { onTogglePin(note.id) },
                            onDelete = { onDeleteNote(note.id) }
                        )
                    }
                }
            }

            if (regularNotes.isNotEmpty()) {
                if (pinnedNotes.isNotEmpty()) {
                    Text(
                        text = "AUTRES NOTES",
                        style = LiquidTokens.TypographyTokens.Eyebrow,
                        color = LiquidTokens.Colors.TextSecondary,
                        modifier = Modifier.padding(top = 4.dp)
                    )
                }

                Column(
                    modifier = Modifier.fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(9.dp)
                ) {
                    regularNotes.forEach { note ->
                        SmartNoteGlassCard(
                            note = note,
                            hapticsEnabled = hapticsEnabled,
                            onToggleDone = { onToggleDone(note.id) },
                            onTogglePin = { onTogglePin(note.id) },
                            onDelete = { onDeleteNote(note.id) }
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun SmartNoteGlassCard(
    note: QelyaNote,
    hapticsEnabled: Boolean,
    onToggleDone: () -> Unit,
    onTogglePin: () -> Unit,
    onDelete: () -> Unit
) {
    val haptic = LocalHapticFeedback.current
    val contentAlpha by animateFloatAsState(
        targetValue = if (note.done) 0.50f else 1f,
        animationSpec = tween(durationMillis = 240, easing = FastOutSlowInEasing),
        label = "noteDoneAlpha"
    )
    val checkFill by animateColorAsState(
        targetValue = if (note.done) LiquidTokens.Colors.AccentFinance else Color.Transparent,
        animationSpec = tween(durationMillis = 220),
        label = "noteCheckFill"
    )
    val checkBorder by animateColorAsState(
        targetValue = when {
            note.done -> LiquidTokens.Colors.AccentFinance
            note.pinned -> LiquidTokens.Colors.MarketGold.copy(alpha = 0.65f)
            else -> LiquidTokens.Colors.TextSecondary.copy(alpha = 0.55f)
        },
        animationSpec = tween(durationMillis = 220),
        label = "noteCheckBorder"
    )
    val cardBorder by animateColorAsState(
        targetValue = if (note.pinned && !note.done) LiquidTokens.Colors.PillarProjets.copy(alpha = 0.42f)
        else LiquidTokens.Colors.CardBorder.copy(alpha = 0.85f),
        animationSpec = tween(durationMillis = 240),
        label = "noteCardBorder"
    )

    val cardShape = RoundedCornerShape(16.dp)

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(cardShape)
            .background(
                if (note.pinned) Color(0xFF151E34) else Color(0xFF10182A)
            )
            .border(1.dp, cardBorder, cardShape)
            .clickable {
                if (hapticsEnabled) {
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                }
                onToggleDone()
            }
            .padding(horizontal = 13.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(11.dp)
    ) {
        // Animated Check Circle
        Box(
            modifier = Modifier
                .size(22.dp)
                .clip(CircleShape)
                .background(checkFill)
                .border(1.5.dp, checkBorder, CircleShape),
            contentAlignment = Alignment.Center
        ) {
            if (note.done) {
                Icon(
                    imageVector = Icons.Filled.Check,
                    contentDescription = "Terminée",
                    tint = LiquidTokens.Colors.CanvasBackgroundDeep,
                    modifier = Modifier.size(14.dp)
                )
            }
        }

        // Note Text with Smooth Animated Strikethrough & Dim
        Text(
            text = note.text,
            style = LiquidTokens.TypographyTokens.Body.copy(
                fontWeight = if (note.pinned && !note.done) FontWeight.Medium else FontWeight.Normal,
                textDecoration = if (note.done) TextDecoration.LineThrough else TextDecoration.None
            ),
            color = LiquidTokens.Colors.TextPrimary,
            modifier = Modifier
                .weight(1f)
                .alpha(contentAlpha)
        )

        // Pin Toggle Button
        Box(
            modifier = Modifier
                .size(30.dp)
                .clip(CircleShape)
                .background(
                    if (note.pinned) LiquidTokens.Colors.MarketGold.copy(alpha = 0.16f)
                    else Color.Transparent
                )
                .clickable {
                    if (hapticsEnabled) {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    }
                    onTogglePin()
                },
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = if (note.pinned) Icons.Filled.PushPin else Icons.Outlined.PushPin,
                contentDescription = if (note.pinned) "Désépingler" else "Épingler",
                tint = if (note.pinned) LiquidTokens.Colors.MarketGold else LiquidTokens.Colors.TextSecondary.copy(alpha = 0.72f),
                modifier = Modifier.size(15.dp)
            )
        }

        // Delete Action Button
        Box(
            modifier = Modifier
                .size(30.dp)
                .clip(CircleShape)
                .clickable {
                    if (hapticsEnabled) {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    }
                    onDelete()
                },
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = Icons.Filled.DeleteOutline,
                contentDescription = "Supprimer",
                tint = LiquidTokens.Colors.MarketCoral.copy(alpha = 0.80f),
                modifier = Modifier.size(16.dp)
            )
        }
    }
}

// ============================================================================
// Shared VisionOS Glass Container with Top + Bottom Edge-Fade Scroll Polish
// ============================================================================

@Composable
private fun LivingSurfaceContainer(
    borderAccent: Color,
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit
) {
    val shape = RoundedCornerShape(LiquidTokens.Layout.CardCornerRadius)
    val scrollState = rememberScrollState()
    val topFadeAlpha by animateFloatAsState(
        targetValue = if (scrollState.canScrollBackward) 1f else 0f,
        animationSpec = tween(durationMillis = 200),
        label = "livingSurfaceTopFade"
    )
    val bottomFadeAlpha by animateFloatAsState(
        targetValue = if (scrollState.canScrollForward) 1f else 0f,
        animationSpec = tween(durationMillis = 200),
        label = "livingSurfaceBottomFade"
    )

    Box(
        modifier = modifier
            .fillMaxSize()
            .clip(shape)
            .background(LiquidTokens.Colors.CardSurface.copy(alpha = 0.95f))
            .border(LiquidTokens.Layout.BorderWidth, borderAccent, shape)
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(scrollState)
                .padding(
                    start = LiquidTokens.Layout.CardPadding,
                    end = LiquidTokens.Layout.CardPadding,
                    top = LiquidTokens.Layout.CardPadding,
                    bottom = 16.dp
                ),
            verticalArrangement = Arrangement.spacedBy(LiquidTokens.Layout.SectionSpacing)
        ) {
            content()
            Spacer(modifier = Modifier.height(28.dp))
        }

        // Smooth Top Edge Fade Gradient
        Box(
            modifier = Modifier
                .align(Alignment.TopCenter)
                .fillMaxWidth()
                .height(26.dp)
                .alpha(topFadeAlpha)
                .background(
                    Brush.verticalGradient(
                        colors = listOf(
                            LiquidTokens.Colors.CardSurface,
                            LiquidTokens.Colors.CardSurface.copy(alpha = 0.72f),
                            Color.Transparent
                        )
                    )
                )
        )

        // Smooth Bottom Edge Fade Gradient
        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .height(42.dp)
                .alpha(bottomFadeAlpha)
                .background(
                    Brush.verticalGradient(
                        colors = listOf(
                            Color.Transparent,
                            LiquidTokens.Colors.CardSurface.copy(alpha = 0.88f),
                            LiquidTokens.Colors.CardSurface
                        )
                    )
                )
        )
    }
}
