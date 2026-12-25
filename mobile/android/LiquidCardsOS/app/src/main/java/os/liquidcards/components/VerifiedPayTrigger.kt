package os.liquidcards.components

import android.content.Context
import android.os.Build
import android.os.VibrationEffect
import android.os.Vibrator
import android.os.VibratorManager
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Fingerprint
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.Shield
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.PaymentSettlementReceipt
import os.liquidcards.core.VerifiedPayTriggerData
import os.liquidcards.design.LiquidTokens
import kotlin.math.max
import kotlin.math.min

sealed interface PayTriggerPhase {
    data object Idle : PayTriggerPhase
    data class Holding(val progress: Float) : PayTriggerPhase
    data object Authenticating : PayTriggerPhase
    data class Settled(val receipt: PaymentSettlementReceipt) : PayTriggerPhase
    data class Failed(val message: String) : PayTriggerPhase
}

/**
 * Locked Zero-Trust System Payment Component (`0x06`).
 *
 * - Displays attested merchant, verified amount, and payment rail in authentic French consumer copy.
 * - Requires continuous >= 800 ms pointer hold with a progressive [VibrationEffect] ramp.
 * - Releasing early cancels cleanly without invoking hardware signing.
 * - Reaching 800 ms triggers a tactile lock-in pulse and executes hardware biometric verification.
 */
@Composable
fun VerifiedPayTrigger(
    data: VerifiedPayTriggerData,
    onAuthorize: suspend (VerifiedPayTriggerData) -> PaymentSettlementReceipt,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val haptics = remember(context) { ProgressiveHoldHaptics(context) }

    var phase by remember(data.challengeId) { mutableStateOf<PayTriggerPhase>(PayTriggerPhase.Idle) }
    var progress by remember(data.challengeId) { mutableFloatStateOf(0f) }
    var holdJob by remember { mutableStateOf<Job?>(null) }

    DisposableEffect(Unit) {
        onDispose {
            holdJob?.cancel()
            haptics.cancel()
        }
    }

    val formattedAmount = remember(data.amountMinor, data.currency) {
        LiquidCurrency.format(data.amountMinor, data.currency)
    }
    val holdMs = data.enforcedHoldDurationMs
    val accentColor = when (phase) {
        is PayTriggerPhase.Failed -> LiquidTokens.Colors.AccentAlert
        else -> LiquidTokens.Colors.AccentFinance
    }
    val isHolding = phase is PayTriggerPhase.Holding

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(LiquidTokens.Colors.CardSurfaceElevated)
            .border(1.dp, accentColor.copy(alpha = 0.45f), RoundedCornerShape(18.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Icon(
                imageVector = Icons.Filled.Shield,
                contentDescription = "Paiement protégé",
                tint = LiquidTokens.Colors.AccentFinance,
                modifier = Modifier.size(18.dp)
            )

            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = data.merchantName,
                    style = LiquidTokens.TypographyTokens.Headline,
                    color = LiquidTokens.Colors.TextPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = "${data.rail} · Montant garanti",
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextSecondary,
                    maxLines = 1
                )
            }

            Text(
                text = formattedAmount,
                style = LiquidTokens.TypographyTokens.CardTitle,
                color = LiquidTokens.Colors.AccentFinance
            )
        }

        val capsuleShape = RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius)
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(56.dp)
                .clip(capsuleShape)
                .background(LiquidTokens.Colors.CanvasBackground)
                .border(
                    width = if (isHolding) 1.5.dp else 1.dp,
                    color = if (isHolding) accentColor else accentColor.copy(alpha = 0.45f),
                    shape = capsuleShape
                )
                .pointerInput(data.challengeId, phase is PayTriggerPhase.Settled, phase is PayTriggerPhase.Authenticating) {
                    if (phase is PayTriggerPhase.Settled || phase is PayTriggerPhase.Authenticating) return@pointerInput
                    awaitEachGesture {
                        awaitFirstDown(requireUnconsumed = false)
                        if (phase is PayTriggerPhase.Settled || phase is PayTriggerPhase.Authenticating) return@awaitEachGesture

                        holdJob?.cancel()
                        val startedAtMs = System.currentTimeMillis()
                        var completed = false

                        holdJob = scope.launch {
                            var lastStep = -1
                            while (isActive) {
                                val elapsed = System.currentTimeMillis() - startedAtMs
                                val frac = min(1f, max(0f, elapsed.toFloat() / holdMs.toFloat()))
                                progress = frac
                                phase = PayTriggerPhase.Holding(frac)

                                val step = (frac * 10f).toInt().coerceIn(0, 9)
                                if (step != lastStep) {
                                    lastStep = step
                                    haptics.pulseRamp(frac)
                                }

                                if (frac >= 1f) {
                                    completed = true
                                    haptics.lockInThump()
                                    phase = PayTriggerPhase.Authenticating
                                    runCatching {
                                        onAuthorize(data)
                                    }.onSuccess { receipt ->
                                        haptics.successConfirmation()
                                        phase = PayTriggerPhase.Settled(receipt)
                                    }.onFailure { err ->
                                        progress = 0f
                                        phase = PayTriggerPhase.Failed(err.message ?: "Validation annulée")
                                    }
                                    break
                                }
                                delay(16L)
                            }
                        }

                        waitForUpOrCancellation()

                        if (!completed) {
                            holdJob?.cancel()
                            holdJob = null
                            haptics.cancel()
                            progress = 0f
                            phase = PayTriggerPhase.Idle
                        }
                    }
                }
        ) {
            val fillFraction = when (phase) {
                is PayTriggerPhase.Holding -> progress
                is PayTriggerPhase.Authenticating, is PayTriggerPhase.Settled -> 1f
                else -> 0f
            }
            Box(
                modifier = Modifier
                    .fillMaxHeight()
                    .fillMaxWidth(fillFraction)
                    .background(accentColor.copy(alpha = if (isHolding || fillFraction >= 1f) 0.28f else 0.12f))
            )

            Row(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Box(
                    modifier = Modifier.size(30.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawCircle(
                            color = LiquidTokens.Colors.CardBorder,
                            style = Stroke(width = 2.5.dp.toPx())
                        )
                        drawArc(
                            color = accentColor,
                            startAngle = -90f,
                            sweepAngle = 360f * fillFraction,
                            useCenter = false,
                            style = Stroke(width = 2.5.dp.toPx(), cap = StrokeCap.Round)
                        )
                    }

                    when (phase) {
                        is PayTriggerPhase.Idle -> Icon(
                            Icons.Filled.Fingerprint,
                            contentDescription = null,
                            tint = accentColor,
                            modifier = Modifier.size(15.dp)
                        )
                        is PayTriggerPhase.Holding -> Icon(
                            Icons.Filled.GraphicEq,
                            contentDescription = null,
                            tint = accentColor,
                            modifier = Modifier.size(15.dp)
                        )
                        is PayTriggerPhase.Authenticating -> CircularProgressIndicator(
                            modifier = Modifier.size(14.dp),
                            color = accentColor,
                            strokeWidth = 2.dp
                        )
                        is PayTriggerPhase.Settled -> Icon(
                            Icons.Filled.Check,
                            contentDescription = null,
                            tint = accentColor,
                            modifier = Modifier.size(15.dp)
                        )
                        is PayTriggerPhase.Failed -> Icon(
                            Icons.Filled.Warning,
                            contentDescription = null,
                            tint = accentColor,
                            modifier = Modifier.size(15.dp)
                        )
                    }
                }

                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = when (val current = phase) {
                            is PayTriggerPhase.Idle -> "Maintenir pour payer $formattedAmount"
                            is PayTriggerPhase.Holding -> "Maintenez encore un instant…"
                            is PayTriggerPhase.Authenticating -> "Vérification biométrique…"
                            is PayTriggerPhase.Settled -> "Paiement confirmé · ${current.receipt.receiptId}"
                            is PayTriggerPhase.Failed -> "Maintenir pour réessayer"
                        },
                        style = LiquidTokens.TypographyTokens.Headline,
                        color = LiquidTokens.Colors.TextPrimary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    Text(
                        text = when (val current = phase) {
                            is PayTriggerPhase.Idle -> "Maintien continu 0,8 s · Protégé par biométrie"
                            is PayTriggerPhase.Holding -> "Confirmation sécurisée en cours"
                            is PayTriggerPhase.Authenticating -> "Validation sur votre appareil"
                            is PayTriggerPhase.Settled -> "Reçu enregistré dans Argent"
                            is PayTriggerPhase.Failed -> current.message
                        },
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextSecondary,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                }

                if (phase is PayTriggerPhase.Holding) {
                    val remaining = max(0L, (holdMs * (1f - progress)).toLong())
                    Spacer(modifier = Modifier.width(4.dp))
                    Text(
                        text = "${remaining} ms",
                        style = LiquidTokens.TypographyTokens.MonoTelemetry,
                        color = LiquidTokens.Colors.AccentFinance
                    )
                }
            }
        }
    }
}

private class ProgressiveHoldHaptics(context: Context) {
    private val vibrator: Vibrator? = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        val manager = context.getSystemService(Context.VIBRATOR_MANAGER_SERVICE) as? VibratorManager
        manager?.defaultVibrator
    } else {
        @Suppress("DEPRECATION")
        context.getSystemService(Context.VIBRATOR_SERVICE) as? Vibrator
    }

    fun pulseRamp(progressFraction: Float) {
        val v = vibrator ?: return
        if (!v.hasVibrator()) return
        val amplitude = (45 + (progressFraction * 195f)).toInt().coerceIn(1, 255)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            v.vibrate(VibrationEffect.createOneShot(22L, amplitude))
        }
    }

    fun lockInThump() {
        val v = vibrator ?: return
        if (!v.hasVibrator()) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            v.vibrate(VibrationEffect.createPredefined(VibrationEffect.EFFECT_HEAVY_CLICK))
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            v.vibrate(VibrationEffect.createOneShot(45L, 255))
        }
    }

    fun successConfirmation() {
        val v = vibrator ?: return
        if (!v.hasVibrator()) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            v.vibrate(
                VibrationEffect.createWaveform(
                    longArrayOf(0L, 25L, 40L, 35L),
                    intArrayOf(0, 140, 0, 230),
                    -1
                )
            )
        }
    }

    fun cancel() {
        vibrator?.cancel()
    }
}
