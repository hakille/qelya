package os.liquidcards.ui

import android.app.Activity
import android.content.Intent
import android.speech.RecognizerIntent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowUpward
import androidx.compose.material.icons.filled.CenterFocusWeak
import androidx.compose.material.icons.filled.Mic
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import os.liquidcards.design.LiquidTokens

/**
 * Reusable French Android Speech Recognition launcher shared between the
 * center [os.liquidcards.design.QelyaLivingOrb] and the bottom [OmniInputBar] mic trigger.
 */
@Composable
fun rememberFrenchVoiceLauncher(
    hapticsEnabled: Boolean,
    onListeningChanged: (Boolean) -> Unit,
    onTranscript: (String) -> Unit,
    onUnavailableFallback: () -> Unit
): () -> Unit {
    val haptic = LocalHapticFeedback.current
    val speechLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult()
    ) { result ->
        onListeningChanged(false)
        if (result.resultCode == Activity.RESULT_OK) {
            val matches = result.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)
            val spoken = matches?.firstOrNull()?.trim()
            if (!spoken.isNullOrBlank()) {
                onTranscript(spoken)
            }
        }
    }

    return {
        if (hapticsEnabled) {
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        }
        val speechIntent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, "fr-FR")
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_PREFERENCE, "fr-FR")
            putExtra(RecognizerIntent.EXTRA_PROMPT, "Parlez à Qelya…")
        }
        onListeningChanged(true)
        runCatching {
            speechLauncher.launch(speechIntent)
        }.onFailure {
            onListeningChanged(false)
            onUnavailableFallback()
        }
    }
}

/**
 * Floating Zero-Chrome Obsidian Glass Input Dock for Qelya v0.6.0.
 *
 * - ZERO suggestion chips, ZERO clutter
 * - Left: subtle circular L'Œil camera button (CameraX visual scan)
 * - Center: clean minimalist input with non-truncating `"Dis Qelya…"` placeholder
 * - Right: circular Microphone button (real French `RecognizerIntent` with animated waveform
 *   when listening) smoothly morphing into an Emerald Send (`↑`) button as soon as text is typed
 */
@Composable
fun OmniInputBar(
    queryText: String,
    isVisionActive: Boolean,
    isVoiceListening: Boolean,
    hapticsEnabled: Boolean = true,
    onQueryChange: (String) -> Unit,
    onSubmitQuery: () -> Unit,
    onOpenVisionViewfinder: () -> Unit,
    onMicClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current
    val hasQuery = queryText.isNotBlank()

    val capsuleBorderColor by animateColorAsState(
        targetValue = when {
            isVoiceListening -> LiquidTokens.Colors.OrbCyan.copy(alpha = 0.65f)
            hasQuery -> LiquidTokens.Colors.AccentFinance.copy(alpha = 0.55f)
            else -> Color(0xFF23304A).copy(alpha = 0.85f)
        },
        animationSpec = tween(durationMillis = 260),
        label = "omniCapsuleBorder"
    )

    val capsuleShape = RoundedCornerShape(32.dp)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 18.dp)
            .height(58.dp)
            .clip(capsuleShape)
            .background(
                Brush.verticalGradient(
                    colors = listOf(
                        Color(0xEB141C2E),
                        Color(0xF50E1525)
                    )
                )
            )
            .border(1.dp, capsuleBorderColor, capsuleShape)
            .padding(horizontal = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        // Left: Subtle Circular L'Œil Camera Button
        Box(
            modifier = Modifier
                .size(42.dp)
                .clip(CircleShape)
                .background(
                    if (isVisionActive) LiquidTokens.Colors.AccentFinance
                    else Color(0xFF192338).copy(alpha = 0.90f)
                )
                .border(
                    width = 1.dp,
                    color = if (isVisionActive) LiquidTokens.Colors.AccentFinance
                    else Color(0xFF283652).copy(alpha = 0.8f),
                    shape = CircleShape
                )
                .clickable {
                    if (hapticsEnabled) {
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                    }
                    onOpenVisionViewfinder()
                },
            contentAlignment = Alignment.Center
        ) {
            Icon(
                imageVector = Icons.Filled.CenterFocusWeak,
                contentDescription = "L'Œil Caméra",
                tint = if (isVisionActive) LiquidTokens.Colors.CanvasBackgroundDeep
                else LiquidTokens.Colors.TextWhisper,
                modifier = Modifier.size(19.dp)
            )
        }

        // Center: Clean Minimalist Input with Non-Truncating "Dis Qelya…" Placeholder
        Box(
            modifier = Modifier
                .weight(1f)
                .padding(horizontal = 4.dp),
            contentAlignment = Alignment.CenterStart
        ) {
            if (queryText.isEmpty()) {
                Text(
                    text = if (isVoiceListening) "Je vous écoute…" else "Dis Qelya…",
                    style = LiquidTokens.TypographyTokens.Body.copy(
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Normal
                    ),
                    color = if (isVoiceListening) LiquidTokens.Colors.OrbCyan else LiquidTokens.Colors.TextWhisper,
                    maxLines = 1,
                    softWrap = false
                )
            }
            BasicTextField(
                value = queryText,
                onValueChange = onQueryChange,
                singleLine = true,
                textStyle = LiquidTokens.TypographyTokens.Body.copy(
                    fontSize = 15.sp,
                    color = LiquidTokens.Colors.TextPrimary
                ),
                cursorBrush = SolidColor(LiquidTokens.Colors.OrbCyan),
                keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                keyboardActions = KeyboardActions(
                    onSend = {
                        if (queryText.isNotBlank()) {
                            onSubmitQuery()
                        }
                    }
                ),
                modifier = Modifier.fillMaxWidth()
            )
        }

        // Right: Circular Microphone Button that smoothly morphs into Emerald Send (↑) when typing
        AnimatedContent(
            targetState = hasQuery,
            transitionSpec = {
                (fadeIn(tween(180)) + scaleIn(initialScale = 0.82f, animationSpec = tween(220))) togetherWith
                    (fadeOut(tween(140)) + scaleOut(targetScale = 0.82f, animationSpec = tween(180)))
            },
            label = "micToSendMorph"
        ) { showSend ->
            if (showSend) {
                Box(
                    modifier = Modifier
                        .size(42.dp)
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.AccentFinance)
                        .clickable {
                            if (hapticsEnabled) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                            onSubmitQuery()
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = Icons.Filled.ArrowUpward,
                        contentDescription = "Envoyer",
                        tint = LiquidTokens.Colors.CanvasBackgroundDeep,
                        modifier = Modifier.size(20.dp)
                    )
                }
            } else {
                Box(
                    modifier = Modifier
                        .size(42.dp)
                        .clip(CircleShape)
                        .background(
                            if (isVoiceListening) LiquidTokens.Colors.OrbCyan
                            else Color(0xFF192338).copy(alpha = 0.90f)
                        )
                        .border(
                            width = 1.dp,
                            color = if (isVoiceListening) LiquidTokens.Colors.OrbCyan
                            else Color(0xFF283652).copy(alpha = 0.8f),
                            shape = CircleShape
                        )
                        .clickable(onClick = onMicClick),
                    contentAlignment = Alignment.Center
                ) {
                    if (isVoiceListening) {
                        VoicePulseWaveform(
                            accent = LiquidTokens.Colors.CanvasBackgroundDeep,
                            barCount = 3
                        )
                    } else {
                        Icon(
                            imageVector = Icons.Filled.Mic,
                            contentDescription = "Parler à Qelya",
                            tint = LiquidTokens.Colors.OrbCyan,
                            modifier = Modifier.size(19.dp)
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun VoicePulseWaveform(
    accent: Color,
    barCount: Int = 3
) {
    val transition = rememberInfiniteTransition(label = "voiceWave")
    val phaseA by transition.animateFloat(
        initialValue = 0.28f,
        targetValue = 1.0f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 380, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "waveA"
    )
    val phaseB by transition.animateFloat(
        initialValue = 0.96f,
        targetValue = 0.30f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 480, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "waveB"
    )

    Canvas(modifier = Modifier.size(width = 18.dp, height = 16.dp)) {
        val barW = size.width / (barCount * 1.9f)
        val gap = (size.width - barW * barCount) / (barCount - 1).coerceAtLeast(1)
        for (i in 0 until barCount) {
            val hFrac = when (i % 3) {
                0 -> phaseA
                1 -> phaseB
                else -> (phaseA + phaseB) * 0.58f
            }.coerceIn(0.28f, 1f)
            val barH = size.height * hFrac
            val top = (size.height - barH) * 0.5f
            val left = i * (barW + gap)
            drawRoundRect(
                color = accent,
                topLeft = Offset(left, top),
                size = Size(barW, barH),
                cornerRadius = CornerRadius(barW * 0.5f, barW * 0.5f)
            )
        }
    }
}
