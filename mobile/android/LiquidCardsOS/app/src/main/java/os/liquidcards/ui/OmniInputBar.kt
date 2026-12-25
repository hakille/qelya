package os.liquidcards.ui

import android.app.Activity
import android.content.Intent
import android.speech.RecognizerIntent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import os.liquidcards.design.LiquidTokens

private data class QuickDockChip(
    val id: String,
    val label: String,
    val intentQuery: String? = null
)

private val RotatingPlaceholders = listOf(
    "Dis Qelya… météo, calcul, savoir",
    "Dis Qelya… météo à Paris",
    "Dis Qelya… simuler un prêt",
    "Dis Qelya… qui est Marie Curie",
    "Dis Qelya… convertir 150 USD"
)

private val QuickDockChips = listOf(
    QuickDockChip("meteo", "☀️ Météo", "météo paris"),
    QuickDockChip("calcul", "🧮 Calcul", "convertir 150 USD en EUR"),
    QuickDockChip("savoir", "🌍 Savoir", "qui est marie curie"),
    QuickDockChip("quiz", "🎯 Quiz", "quiz culture"),
    QuickDockChip("routines", "⚡ Routines", null),
    QuickDockChip("historique", "🕒 Historique", null)
)

/**
 * Persistent Bottom Thumb-Zone Omni-Input Dock for Qelya v0.5.0.
 *
 * - Single-row scrollable Quick Action Chip Strip (`☀️ Météo`, `🧮 Calcul`, `🌍 Savoir`, `🎯 Quiz`, `⚡ Routines`, `🕒 Historique`)
 * - Crisp rotating non-truncating French placeholders cycling every 5s
 * - Real Android French Speech Recognition (`RecognizerIntent.ACTION_RECOGNIZE_SPEECH`)
 *   with animated pulsing waveform + graceful fallback when unavailable
 * - Direct L'Œil Camera Vision trigger
 */
@Composable
fun OmniInputBar(
    queryText: String,
    isVisionHolding: Boolean,
    isVoiceHolding: Boolean,
    hasActiveEphemeralCard: Boolean,
    hapticsEnabled: Boolean = true,
    onQueryChange: (String) -> Unit,
    onSubmitQuery: () -> Unit,
    onQuickIntent: (String) -> Unit = {},
    onOpenRoutines: () -> Unit = {},
    onOpenHistory: () -> Unit = {},
    onOpenVisionViewfinder: () -> Unit,
    onVoiceHoldChanged: (Boolean) -> Unit,
    onVoiceTranscript: (String) -> Unit = {},
    onVoiceReleaseMutate: () -> Unit = {},
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current
    var placeholderIndex by remember { mutableIntStateOf(0) }
    var isVoiceListening by remember { mutableStateOf(false) }

    // Rotate concise non-truncating placeholders every 5 seconds when input is empty
    LaunchedEffect(queryText.isEmpty()) {
        if (queryText.isEmpty()) {
            while (true) {
                delay(5_000L)
                placeholderIndex = (placeholderIndex + 1) % RotatingPlaceholders.size
            }
        }
    }

    val speechLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.StartActivityForResult()
    ) { result ->
        isVoiceListening = false
        onVoiceHoldChanged(false)
        if (result.resultCode == Activity.RESULT_OK) {
            val matches = result.data?.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS)
            val spoken = matches?.firstOrNull()?.trim()
            if (!spoken.isNullOrBlank()) {
                onVoiceTranscript(spoken)
            }
        }
    }

    fun launchFrenchSpeechRecognition() {
        if (hapticsEnabled) {
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        }
        val speechIntent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, "fr-FR")
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_PREFERENCE, "fr-FR")
            putExtra(RecognizerIntent.EXTRA_PROMPT, "Parlez à Qelya…")
        }
        isVoiceListening = true
        onVoiceHoldChanged(true)
        runCatching {
            speechLauncher.launch(speechIntent)
        }.onFailure {
            // Graceful fallback on devices/emulators without Google Speech Services
            isVoiceListening = false
            onVoiceHoldChanged(false)
            onVoiceReleaseMutate()
        }
    }

    val listeningActive = isVoiceListening || isVoiceHolding

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 14.dp),
        verticalArrangement = Arrangement.spacedBy(7.dp)
    ) {
        // Active Voice / Vision Listening Banner with Pulsing Waveform
        AnimatedVisibility(visible = isVisionHolding || listeningActive) {
            val activeAccent = if (isVisionHolding) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAction
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.CardSurface)
                    .border(1.dp, activeAccent, RoundedCornerShape(14.dp))
                    .padding(horizontal = 14.dp, vertical = 9.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                VoicePulseWaveform(accent = activeAccent)
                Text(
                    text = when {
                        isVisionHolding -> "L'Œil actif — Analyse en cours"
                        hasActiveEphemeralCard -> "Écoute vocale française — Ajustez la carte…"
                        else -> "Écoute vocale française — Parlez à Qelya…"
                    },
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
        }

        // Single-Row Scrollable Quick Action Chip Strip (hidden while typing or when ephemeral card is open)
        AnimatedVisibility(visible = !hasActiveEphemeralCard && queryText.isEmpty() && !listeningActive) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(7.dp)
            ) {
                QuickDockChips.forEach { chip ->
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.CardSurface.copy(alpha = 0.94f))
                            .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                            .clickable {
                                if (hapticsEnabled) {
                                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                }
                                when (chip.id) {
                                    "routines" -> onOpenRoutines()
                                    "historique" -> onOpenHistory()
                                    else -> chip.intentQuery?.let(onQuickIntent)
                                }
                            }
                            .padding(horizontal = 11.dp, vertical = 6.dp)
                    ) {
                        Text(
                            text = chip.label,
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextPrimary,
                            maxLines = 1
                        )
                    }
                }
            }
        }

        // Bottom Thumb Capsule
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .height(LiquidTokens.Layout.OmniBarHeight)
                .clip(RoundedCornerShape(30.dp))
                .background(LiquidTokens.Colors.CardSurface)
                .border(LiquidTokens.Layout.BorderWidth, LiquidTokens.Colors.CardBorder, RoundedCornerShape(30.dp))
                .padding(horizontal = 9.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            // L'Œil Instant Camera Vision Button
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(CircleShape)
                    .background(
                        if (isVisionHolding) LiquidTokens.Colors.AccentFinance
                        else LiquidTokens.Colors.CardSurfaceElevated
                    )
                    .border(
                        1.dp,
                        if (isVisionHolding) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.CardBorder,
                        CircleShape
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
                    contentDescription = "L'Œil Vision Caméra",
                    tint = if (isVisionHolding) LiquidTokens.Colors.CanvasBackground else LiquidTokens.Colors.AccentFinance,
                    modifier = Modifier.size(20.dp)
                )
            }

            // Telegraphic Text Input Capsule with Animated Non-Truncating Placeholder
            Row(
                modifier = Modifier
                    .weight(1f)
                    .height(42.dp)
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                    .padding(horizontal = 12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Box(
                    modifier = Modifier.weight(1f),
                    contentAlignment = Alignment.CenterStart
                ) {
                    if (queryText.isEmpty()) {
                        AnimatedContent(
                            targetState = RotatingPlaceholders[placeholderIndex],
                            transitionSpec = {
                                (fadeIn(tween(260)) + slideInVertically { it / 3 }) togetherWith
                                    (fadeOut(tween(200)) + slideOutVertically { -it / 3 })
                            },
                            label = "omniPlaceholder"
                        ) { hint ->
                            Text(
                                text = hint,
                                style = LiquidTokens.TypographyTokens.Body.copy(fontSize = 13.sp),
                                color = LiquidTokens.Colors.TextSecondary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                    BasicTextField(
                        value = queryText,
                        onValueChange = onQueryChange,
                        singleLine = true,
                        textStyle = LiquidTokens.TypographyTokens.Body.copy(
                            fontSize = 13.5.sp,
                            color = LiquidTokens.Colors.TextPrimary
                        ),
                        cursorBrush = SolidColor(LiquidTokens.Colors.AccentAction),
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                        keyboardActions = KeyboardActions(onSend = { onSubmitQuery() }),
                        modifier = Modifier.fillMaxWidth()
                    )
                }

                if (queryText.isNotBlank()) {
                    Box(
                        modifier = Modifier
                            .size(28.dp)
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.AccentAction)
                            .clickable(onClick = onSubmitQuery),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            Icons.Filled.ArrowUpward,
                            contentDescription = "Envoyer",
                            tint = LiquidTokens.Colors.TextPrimary,
                            modifier = Modifier.size(16.dp)
                        )
                    }
                }
            }

            // Real French Speech Recognition Button with Animated Pulsing Waveform
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(CircleShape)
                    .background(
                        if (listeningActive) LiquidTokens.Colors.AccentAction
                        else LiquidTokens.Colors.CardSurfaceElevated
                    )
                    .border(
                        1.dp,
                        if (listeningActive) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardBorder,
                        CircleShape
                    )
                    .clickable { launchFrenchSpeechRecognition() },
                contentAlignment = Alignment.Center
            ) {
                if (listeningActive) {
                    VoicePulseWaveform(
                        accent = LiquidTokens.Colors.CanvasBackground,
                        barCount = 3,
                        compact = true
                    )
                } else {
                    Icon(
                        imageVector = Icons.Filled.Mic,
                        contentDescription = "Dictée vocale française",
                        tint = LiquidTokens.Colors.AccentAction,
                        modifier = Modifier.size(20.dp)
                    )
                }
            }
        }
    }
}

@Composable
private fun VoicePulseWaveform(
    accent: androidx.compose.ui.graphics.Color,
    barCount: Int = 5,
    compact: Boolean = false
) {
    val transition = rememberInfiniteTransition(label = "voiceWave")
    val phaseA by transition.animateFloat(
        initialValue = 0.25f,
        targetValue = 1.0f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 420, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "waveA"
    )
    val phaseB by transition.animateFloat(
        initialValue = 0.95f,
        targetValue = 0.30f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 520, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "waveB"
    )

    val widthDp = if (compact) 18.dp else 26.dp
    val heightDp = if (compact) 16.dp else 18.dp

    Canvas(modifier = Modifier.size(width = widthDp, height = heightDp)) {
        val barW = size.width / (barCount * 1.9f)
        val gap = (size.width - barW * barCount) / (barCount - 1).coerceAtLeast(1)
        for (i in 0 until barCount) {
            val hFrac = when (i % 3) {
                0 -> phaseA
                1 -> phaseB
                else -> (phaseA + phaseB) * 0.55f
            }.coerceIn(0.25f, 1f)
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
