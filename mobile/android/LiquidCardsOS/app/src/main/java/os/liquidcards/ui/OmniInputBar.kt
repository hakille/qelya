package os.liquidcards.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.waitForUpOrCancellation
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import os.liquidcards.design.LiquidTokens

/**
 * Persistent Bottom Thumb-Zone Omni-Input Bar.
 *
 * Three zero-friction multimodal controls:
 * 1. L'Œil Camera Vision (tap to open full viewfinder, or press-and-hold instant scan)
 * 2. Instant Telegraphic Text Search
 * 3. Direct Voice Mutation (press-and-hold live adjustment)
 */
@Composable
fun OmniInputBar(
    queryText: String,
    isVisionHolding: Boolean,
    isVoiceHolding: Boolean,
    hasActiveEphemeralCard: Boolean,
    onQueryChange: (String) -> Unit,
    onSubmitQuery: () -> Unit,
    onOpenVisionViewfinder: () -> Unit,
    onVoiceHoldChanged: (Boolean) -> Unit,
    onVoiceReleaseMutate: () -> Unit,
    modifier: Modifier = Modifier
) {
    val haptic = LocalHapticFeedback.current

    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        AnimatedVisibility(visible = isVisionHolding || isVoiceHolding) {
            val activeAccent = if (isVisionHolding) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAction
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.CardSurface)
                    .border(1.dp, activeAccent, RoundedCornerShape(14.dp))
                    .padding(horizontal = 14.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(8.dp)
                        .clip(CircleShape)
                        .background(activeAccent)
                )
                Text(
                    text = when {
                        isVisionHolding -> "L'Œil actif — Relâchez pour analyser"
                        hasActiveEphemeralCard -> "Écoute vocale — Relâchez pour ajuster la carte"
                        else -> "Écoute vocale — Relâchez pour ouvrir votre carte"
                    },
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextPrimary
                )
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
                .padding(horizontal = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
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
                        haptic.performHapticFeedback(HapticFeedbackType.LongPress)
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

            // Telegraphic Text Input Capsule
            Row(
                modifier = Modifier
                    .weight(1f)
                    .height(42.dp)
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                    .padding(horizontal = 13.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                Box(
                    modifier = Modifier.weight(1f),
                    contentAlignment = Alignment.CenterStart
                ) {
                    if (queryText.isEmpty()) {
                        Text(
                            text = "Dis Qelya… (météo, prêt, Macron, Tokyo)",
                            style = LiquidTokens.TypographyTokens.Body,
                            color = LiquidTokens.Colors.TextSecondary,
                            maxLines = 1
                        )
                    }
                    BasicTextField(
                        value = queryText,
                        onValueChange = onQueryChange,
                        singleLine = true,
                        textStyle = LiquidTokens.TypographyTokens.Body.copy(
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

            // Direct Voice Mutation Hold Button
            Box(
                modifier = Modifier
                    .size(42.dp)
                    .clip(CircleShape)
                    .background(
                        if (isVoiceHolding) LiquidTokens.Colors.AccentAction
                        else LiquidTokens.Colors.CardSurfaceElevated
                    )
                    .border(
                        1.dp,
                        if (isVoiceHolding) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardBorder,
                        CircleShape
                    )
                    .pointerInput(Unit) {
                        awaitEachGesture {
                            awaitFirstDown(requireUnconsumed = false)
                            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
                            onVoiceHoldChanged(true)
                            waitForUpOrCancellation()
                            onVoiceHoldChanged(false)
                            onVoiceReleaseMutate()
                        }
                    },
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Filled.GraphicEq,
                    contentDescription = "Commande vocale",
                    tint = if (isVoiceHolding) LiquidTokens.Colors.CanvasBackground else LiquidTokens.Colors.AccentAction,
                    modifier = Modifier.size(20.dp)
                )
            }
        }
    }
}
