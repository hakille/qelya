package os.liquidcards.ui

import android.content.Intent
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.DirectionsWalk
import androidx.compose.material.icons.filled.Bookmark
import androidx.compose.material.icons.filled.BookmarkBorder
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.GraphicEq
import androidx.compose.material.icons.filled.Mic
import androidx.compose.material.icons.filled.RadioButtonUnchecked
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Verified
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import os.liquidcards.components.CalculatorInteractiveCard
import os.liquidcards.components.KnowledgeEditorialCard
import os.liquidcards.components.PermissionGateCardComposable
import os.liquidcards.components.ProjectMicroActionPrimitiveView
import os.liquidcards.components.QrPayBadgePrimitiveView
import os.liquidcards.components.QuizInteractiveCard
import os.liquidcards.components.StructuredDataTable
import os.liquidcards.components.SubscriptionGuardPrimitiveView
import os.liquidcards.components.TimelineStreamPrimitiveView
import os.liquidcards.components.VerifiedPayTrigger
import os.liquidcards.components.WeatherWidgetCard
import os.liquidcards.core.ActionChipItem
import os.liquidcards.core.AlertBannerData
import os.liquidcards.core.EphemeralCard
import os.liquidcards.core.FilteredListData
import os.liquidcards.core.HeaderStatData
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.OptionSelectorData
import os.liquidcards.core.PaymentSettlementReceipt
import os.liquidcards.core.PermissionDecision
import os.liquidcards.core.PriceComparatorData
import os.liquidcards.core.PrimitiveNode
import os.liquidcards.core.ProgressSkeletonData
import os.liquidcards.core.QuizCategory
import os.liquidcards.core.SpatialMiniMapData
import os.liquidcards.core.SplitAllocatorData
import os.liquidcards.core.TimeSlotPickerData
import os.liquidcards.core.VerifiedPayTriggerData
import os.liquidcards.design.LiquidTokens
import os.liquidcards.design.SemanticTone
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Floating Ephemeral Card Stack rendering all 21 Atomic Primitives (`0x01..=0x15`).
 *
 * - Zero developer jargon — pure authentic French consumer copy.
 * - Direct Voice Mutation via Android [SpeechRecognizer] + contextual French chips.
 * - Smooth spring swipe-left gesture to dissolve back into the Master Deck.
 */
@Composable
fun EphemeralCardStack(
    card: EphemeralCard?,
    isPinned: Boolean = false,
    quizBestScore: Int = 0,
    onDismiss: () -> Unit,
    onTogglePin: ((EphemeralCard) -> Unit)? = null,
    exportShareBody: ((EphemeralCard) -> String)? = null,
    onSelectQuizCategory: ((QuizCategory) -> Unit)? = null,
    onQuizCompleted: ((score: Int, total: Int, bestStreakInRun: Int) -> Unit)? = null,
    onSelectOption: (cardId: Long, nodeId: String, optionId: String) -> Unit,
    onSelectTimeSlot: (cardId: Long, nodeId: String, slotId: String) -> Unit,
    onAdjustSplit: (cardId: Long, nodeId: String, participantId: String, newShareMinor: Long) -> Unit,
    onToggleSubscriptionFreeze: (subscriptionId: String) -> Unit,
    onToggleProjectCompletion: (projectId: String) -> Unit,
    onResolvePermission: (requestId: String, decision: PermissionDecision) -> Unit,
    onAuthorizePayment: suspend (VerifiedPayTriggerData) -> PaymentSettlementReceipt,
    onVoiceMutate: (transcript: String) -> Unit,
    onActionIntent: (String) -> Unit,
    modifier: Modifier = Modifier
) {
    if (card == null) return

    val context = LocalContext.current
    var isListeningSpeech by remember(card.cardId) { mutableStateOf(false) }
    var speechHint by remember(card.cardId) { mutableStateOf<String?>(null) }

    val speechRecognizer = remember(context) {
        if (SpeechRecognizer.isRecognitionAvailable(context)) {
            runCatching { SpeechRecognizer.createSpeechRecognizer(context) }.getOrNull()
        } else null
    }

    DisposableEffect(speechRecognizer) {
        onDispose {
            runCatching { speechRecognizer?.destroy() }
        }
    }

    fun startDirectVoiceMutation() {
        val sr = speechRecognizer
        if (sr == null) {
            val defaultChip = card.suggestedVoiceMutations.firstOrNull() ?: "Partager équitablement"
            onVoiceMutate(defaultChip)
            return
        }
        isListeningSpeech = true
        speechHint = "Parlez pour ajuster cette carte…"
        sr.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(params: Bundle?) = Unit
            override fun onBeginningOfSpeech() = Unit
            override fun onRmsChanged(rmsdB: Float) = Unit
            override fun onBufferReceived(buffer: ByteArray?) = Unit
            override fun onEndOfSpeech() {
                isListeningSpeech = false
            }
            override fun onError(error: Int) {
                isListeningSpeech = false
                speechHint = null
            }
            override fun onResults(results: Bundle?) {
                isListeningSpeech = false
                speechHint = null
                val spoken = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()
                if (!spoken.isNullOrBlank()) {
                    onVoiceMutate(spoken)
                }
            }
            override fun onPartialResults(partialResults: Bundle?) {
                val partial = partialResults?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()
                if (!partial.isNullOrBlank()) {
                    speechHint = "« $partial »"
                }
            }
            override fun onEvent(eventType: Int, params: Bundle?) = Unit
        })
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, "fr-FR")
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
        }
        runCatching { sr.startListening(intent) }.onFailure {
            isListeningSpeech = false
            speechHint = null
            val fallbackCmd = card.suggestedVoiceMutations.firstOrNull() ?: "Partager équitablement"
            onVoiceMutate(fallbackCmd)
        }
    }

    var dragOffsetX by remember(card.cardId) { mutableFloatStateOf(0f) }
    val animatedOffsetX by animateFloatAsState(
        targetValue = dragOffsetX,
        animationSpec = LiquidTokens.Motion.ephemeralPresentSpec(),
        label = "ephemeralSwipeX"
    )
    val cardAlpha = max(0.25f, 1f - abs(min(0f, animatedOffsetX)) / 520f)
    val accentColor = LiquidTokens.Colors.accentFor(card.tone)
    val cardShape = RoundedCornerShape(LiquidTokens.Layout.CardCornerRadius)

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(LiquidTokens.Colors.OverlayScrim)
            .clickable(onClick = onDismiss)
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(start = 14.dp, end = 14.dp, top = 12.dp, bottom = 84.dp)
                .offset { IntOffset(animatedOffsetX.roundToInt(), 0) }
                .alpha(cardAlpha)
                .clip(cardShape)
                .background(LiquidTokens.Colors.CardSurface)
                .border(1.dp, accentColor.copy(alpha = 0.45f), cardShape)
                .clickable(enabled = false) {}
                .pointerInput(card.cardId) {
                    detectHorizontalDragGestures(
                        onDragEnd = {
                            if (dragOffsetX < -180f) {
                                dragOffsetX = 0f
                                onDismiss()
                            } else {
                                dragOffsetX = 0f
                            }
                        },
                        onDragCancel = { dragOffsetX = 0f },
                        onHorizontalDrag = { _, dragAmount ->
                            val next = dragOffsetX + dragAmount
                            if (next <= 0f) {
                                dragOffsetX = next
                            }
                        }
                    )
                }
        ) {
            // Card Header
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp, vertical = 15.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(7.dp)
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(accentColor)
                        )
                        Text(
                            text = card.sourceLabel.uppercase(),
                            style = LiquidTokens.TypographyTokens.Eyebrow,
                            color = LiquidTokens.Colors.TextSecondary
                        )
                    }
                    Text(
                        text = card.title,
                        style = LiquidTokens.TypographyTokens.CardTitle,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                    if (card.subtitle.isNotBlank()) {
                        Text(
                            text = card.subtitle,
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextSecondary
                        )
                    }
                }

                // Pin / Favorite Toggle
                if (onTogglePin != null) {
                    Box(
                        modifier = Modifier
                            .size(32.dp)
                            .clip(CircleShape)
                            .background(
                                if (isPinned) LiquidTokens.Colors.PillarArgent.copy(alpha = 0.18f)
                                else LiquidTokens.Colors.CardSurfaceElevated
                            )
                            .border(
                                1.dp,
                                if (isPinned) LiquidTokens.Colors.PillarArgent else LiquidTokens.Colors.CardBorder,
                                CircleShape
                            )
                            .clickable { onTogglePin(card) },
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = if (isPinned) Icons.Filled.Bookmark else Icons.Filled.BookmarkBorder,
                            contentDescription = if (isPinned) "Désépingler" else "Épingler",
                            tint = if (isPinned) LiquidTokens.Colors.PillarArgent else LiquidTokens.Colors.TextSecondary,
                            modifier = Modifier.size(16.dp)
                        )
                    }
                }

                // Native Android Share Button
                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.CardSurfaceElevated)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                        .clickable {
                            shareQelyaText(
                                context = context,
                                title = card.title,
                                body = exportShareBody?.invoke(card) ?: card.subtitle.ifBlank { card.sourceLabel }
                            )
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = Icons.Filled.Share,
                        contentDescription = "Partager",
                        tint = LiquidTokens.Colors.TextPrimary,
                        modifier = Modifier.size(15.dp)
                    )
                }

                // Direct Voice Mutation Trigger on Card
                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .clip(CircleShape)
                        .background(if (isListeningSpeech) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardSurfaceElevated)
                        .border(
                            1.dp,
                            if (isListeningSpeech) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardBorder,
                            CircleShape
                        )
                        .clickable {
                            if (isListeningSpeech) {
                                runCatching { speechRecognizer?.stopListening() }
                                isListeningSpeech = false
                                speechHint = null
                            } else {
                                startDirectVoiceMutation()
                            }
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = if (isListeningSpeech) Icons.Filled.GraphicEq else Icons.Filled.Mic,
                        contentDescription = "Ajuster à la voix",
                        tint = if (isListeningSpeech) LiquidTokens.Colors.CanvasBackground else LiquidTokens.Colors.AccentAction,
                        modifier = Modifier.size(16.dp)
                    )
                }

                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.SurfaceInset)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                        .clickable(onClick = onDismiss),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        Icons.Filled.Close,
                        contentDescription = "Fermer la carte",
                        tint = LiquidTokens.Colors.TextSecondary,
                        modifier = Modifier.size(15.dp)
                    )
                }
            }

            // Live Speech Feedback or Contextual French Voice Chips
            val mutationChips = card.suggestedVoiceMutations.ifEmpty {
                listOf("Partager équitablement", "Moins cher", "Voir la météo")
            }
            if (speechHint != null) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 18.dp)
                        .padding(bottom = 10.dp)
                        .clip(RoundedCornerShape(10.dp))
                        .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.16f))
                        .border(1.dp, LiquidTokens.Colors.AccentAction, RoundedCornerShape(10.dp))
                        .padding(horizontal = 12.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(Icons.Filled.GraphicEq, contentDescription = null, tint = LiquidTokens.Colors.AccentAction, modifier = Modifier.size(15.dp))
                    Text(speechHint ?: "", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
                }
            } else {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .horizontalScroll(rememberScrollState())
                        .padding(horizontal = 18.dp)
                        .padding(bottom = 12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    mutationChips.forEach { chip ->
                        Row(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(LiquidTokens.Colors.CardSurfaceElevated)
                                .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                                .clickable { onVoiceMutate(chip) }
                                .padding(horizontal = 10.dp, vertical = 5.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(5.dp)
                        ) {
                            Icon(Icons.Filled.Mic, contentDescription = null, tint = LiquidTokens.Colors.AccentAction, modifier = Modifier.size(12.dp))
                            Text(chip, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
                        }
                    }
                }
            }

            HorizontalDivider(color = LiquidTokens.Colors.CardBorder, thickness = 1.dp)

            // Scrollable Primitive Body with Smooth Bottom Edge Fade
            val bodyScroll = rememberScrollState()
            Box(modifier = Modifier.fillMaxSize()) {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(bodyScroll)
                        .padding(start = 18.dp, end = 18.dp, top = 16.dp, bottom = 36.dp),
                    verticalArrangement = Arrangement.spacedBy(LiquidTokens.Layout.SectionSpacing)
                ) {
                    card.nodes.forEach { node ->
                        when (node) {
                            is PrimitiveNode.HeaderStat -> HeaderStatView(node.data)
                            is PrimitiveNode.SpatialMiniMap -> SpatialMiniMapView(node.data)
                            is PrimitiveNode.OptionSelector -> OptionSelectorView(
                                data = node.data,
                                onSelect = { optId -> onSelectOption(card.cardId, node.id, optId) }
                            )
                            is PrimitiveNode.SplitAllocator -> SplitAllocatorView(
                                data = node.data,
                                onAdjust = { participantId, newShare ->
                                    onAdjustSplit(card.cardId, node.id, participantId, newShare)
                                }
                            )
                            is PrimitiveNode.TimeSlotPicker -> TimeSlotPickerView(
                                data = node.data,
                                onSelectSlot = { slotId -> onSelectTimeSlot(card.cardId, node.id, slotId) }
                            )
                            is PrimitiveNode.VerifiedPayTrigger -> VerifiedPayTrigger(
                                data = node.data,
                                onAuthorize = onAuthorizePayment
                            )
                            is PrimitiveNode.SubscriptionGuard -> SubscriptionGuardPrimitiveView(
                                data = node.data,
                                onToggleFreeze = onToggleSubscriptionFreeze
                            )
                            is PrimitiveNode.TimelineStream -> TimelineStreamPrimitiveView(node.data)
                            is PrimitiveNode.ProjectMicroAction -> ProjectMicroActionPrimitiveView(
                                data = node.data,
                                onToggleProject = onToggleProjectCompletion
                            )
                            is PrimitiveNode.PriceComparator -> PriceComparatorView(node.data)
                            is PrimitiveNode.FilteredList -> FilteredListView(node.data)
                            is PrimitiveNode.QrPayBadge -> QrPayBadgePrimitiveView(node.data)
                            is PrimitiveNode.AlertBanner -> AlertBannerView(node.data, onActionIntent)
                            is PrimitiveNode.ProgressSkeleton -> ProgressSkeletonView(node.data)
                            is PrimitiveNode.ActionChipRow -> ActionChipRowView(node.chips, onActionIntent)
                            is PrimitiveNode.WeatherWidget -> WeatherWidgetCard(node.data)
                            is PrimitiveNode.CalculatorCard -> CalculatorInteractiveCard(node.data)
                            is PrimitiveNode.QuizCard -> QuizInteractiveCard(
                                data = node.data,
                                onActionIntent = onActionIntent,
                                bestScore = quizBestScore,
                                onSelectQuizCategory = onSelectQuizCategory,
                                onQuizCompleted = onQuizCompleted
                            )
                            is PrimitiveNode.KnowledgeCard -> KnowledgeEditorialCard(node.data)
                            is PrimitiveNode.DataTable -> StructuredDataTable(node.data)
                            is PrimitiveNode.PermissionGateCard -> PermissionGateCardComposable(
                                data = node.data,
                                onResolve = onResolvePermission
                            )
                        }
                    }

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(top = 4.dp),
                        horizontalArrangement = Arrangement.Center,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = null,
                            tint = LiquidTokens.Colors.TextSecondary.copy(alpha = 0.7f),
                            modifier = Modifier.size(13.dp)
                        )
                        Spacer(modifier = Modifier.size(6.dp))
                        Text(
                            text = "Glissez vers la gauche pour fermer",
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextSecondary.copy(alpha = 0.8f)
                        )
                    }
                }

                // Smooth VisionOS-style bottom edge fade gradient
                if (bodyScroll.canScrollForward) {
                    Box(
                        modifier = Modifier
                            .align(Alignment.BottomCenter)
                            .fillMaxWidth()
                            .height(32.dp)
                            .background(
                                androidx.compose.ui.graphics.Brush.verticalGradient(
                                    colors = listOf(
                                        androidx.compose.ui.graphics.Color.Transparent,
                                        LiquidTokens.Colors.CardSurface
                                    )
                                )
                            )
                    )
                }
            }
        }
    }
}

// MARK: - 0x01 HeaderStat

@Composable
private fun HeaderStatView(data: HeaderStatData) {
    val accent = LiquidTokens.Colors.accentFor(data.tone)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
            .background(LiquidTokens.Colors.SurfaceInset)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(data.title, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
            Row(
                verticalAlignment = Alignment.Bottom,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(data.value, style = LiquidTokens.TypographyTokens.HeroMetric, color = accent)
                Text(
                    data.unit,
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextSecondary,
                    modifier = Modifier.padding(bottom = 6.dp)
                )
            }
        }
        data.deltaBadge?.let { badge ->
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(accent.copy(alpha = 0.16f))
                    .padding(horizontal = 10.dp, vertical = 5.dp)
            ) {
                Text(badge, style = LiquidTokens.TypographyTokens.Caption, color = accent)
            }
        }
    }
}

// MARK: - 0x02 SpatialMiniMap

@Composable
private fun SpatialMiniMapView(data: SpatialMiniMapData) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(126.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(LiquidTokens.Colors.CanvasBackground)
                .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val path = Path().apply {
                    moveTo(size.width * 0.16f, size.height * 0.72f)
                    quadraticTo(
                        size.width * 0.48f,
                        size.height * 0.62f,
                        size.width * 0.78f,
                        size.height * 0.34f
                    )
                }
                drawPath(
                    path = path,
                    color = LiquidTokens.Colors.AccentAction,
                    style = Stroke(
                        width = 2.5.dp.toPx(),
                        cap = StrokeCap.Round,
                        pathEffect = PathEffect.dashPathEffect(floatArrayOf(12f, 8f), 0f)
                    )
                )
                drawCircle(
                    color = LiquidTokens.Colors.TextPrimary,
                    radius = 4.dp.toPx(),
                    center = Offset(size.width * 0.16f, size.height * 0.72f)
                )
            }

            data.markers.forEachIndexed { idx, marker ->
                val align = when (idx % 3) {
                    0 -> Alignment.TopEnd
                    1 -> Alignment.Center
                    else -> Alignment.TopStart
                }
                Box(
                    modifier = Modifier
                        .align(align)
                        .padding(12.dp)
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.CardSurface)
                        .border(
                            1.dp,
                            if (marker.highlight) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.CardBorder,
                            CircleShape
                        )
                        .padding(horizontal = 9.dp, vertical = 4.dp)
                ) {
                    Text(
                        text = "${marker.priceLabel} · ${marker.etaMin} min",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                }
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Icon(
                Icons.AutoMirrored.Filled.DirectionsWalk,
                contentDescription = null,
                tint = LiquidTokens.Colors.AccentAction,
                modifier = Modifier.size(15.dp)
            )
            Text(
                text = data.routeLabel,
                style = LiquidTokens.TypographyTokens.Caption,
                color = LiquidTokens.Colors.TextSecondary,
                modifier = Modifier.weight(1f)
            )
        }
    }
}

// MARK: - 0x03 OptionSelector

@Composable
private fun OptionSelectorView(
    data: OptionSelectorData,
    onSelect: (String) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(data.prompt, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
        data.options.forEach { option ->
            val selected = option.id == data.selectedId
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .background(
                        if (selected) LiquidTokens.Colors.AccentAction.copy(alpha = 0.14f)
                        else LiquidTokens.Colors.SurfaceInset
                    )
                    .border(
                        1.dp,
                        if (selected) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardBorder,
                        RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius)
                    )
                    .clickable { onSelect(option.id) }
                    .padding(12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = if (selected) Icons.Filled.CheckCircle else Icons.Filled.RadioButtonUnchecked,
                    contentDescription = null,
                    tint = if (selected) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.TextSecondary,
                    modifier = Modifier.size(18.dp)
                )
                Column(modifier = Modifier.weight(1f)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(option.title, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                        option.badge?.let { badge ->
                            Text(
                                text = badge,
                                style = LiquidTokens.TypographyTokens.Caption,
                                color = LiquidTokens.Colors.AccentAction,
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.16f))
                                    .padding(horizontal = 7.dp, vertical = 2.dp)
                            )
                        }
                    }
                    Text(
                        text = "${option.subtitle} · ${option.metric}",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextSecondary
                    )
                }
                Text(
                    text = LiquidCurrency.format(option.priceMinor, option.currency),
                    style = LiquidTokens.TypographyTokens.NumericBody,
                    color = if (selected) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary
                )
            }
        }
    }
}

// MARK: - 0x04 SplitAllocator

@Composable
private fun SplitAllocatorView(
    data: SplitAllocatorData,
    onAdjust: (participantId: String, newShareMinor: Long) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("RÉPARTITION AU CENTIME PRÈS", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
            Text(
                text = if (data.isExactSumValid) "Total exact" else "Ajustement…",
                style = LiquidTokens.TypographyTokens.Caption,
                color = if (data.isExactSumValid) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAlert
            )
        }

        data.participants.forEach { participant ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(participant.name, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                        if (participant.paid) {
                            Text("Organisateur", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.AccentFinance)
                        }
                    }
                    Text(
                        text = LiquidCurrency.format(participant.shareMinor, data.currency),
                        style = LiquidTokens.TypographyTokens.NumericBody,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    SplitStepButton("-2 €") { onAdjust(participant.id, max(0L, participant.shareMinor - 200L)) }
                    val ratio = if (data.totalMinor > 0L) (participant.shareMinor.toFloat() / data.totalMinor.toFloat()).coerceIn(0f, 1f) else 0f
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .height(6.dp)
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.CardBorder)
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth(ratio)
                                .height(6.dp)
                                .clip(CircleShape)
                                .background(LiquidTokens.Colors.AccentFinance)
                        )
                    }
                    SplitStepButton("+2 €") { onAdjust(participant.id, min(data.totalMinor, participant.shareMinor + 200L)) }
                }
            }
        }
    }
}

@Composable
private fun SplitStepButton(label: String, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(LiquidTokens.Colors.CardSurface)
            .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 5.dp)
    ) {
        Text(label, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
    }
}

// MARK: - 0x05 TimeSlotPicker

@Composable
private fun TimeSlotPickerView(
    data: TimeSlotPickerData,
    onSelectSlot: (String) -> Unit
) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(data.dateLabel, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            data.slots.forEach { slot ->
                val selected = slot.id == data.selectedSlotId
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(12.dp))
                        .background(
                            if (selected) LiquidTokens.Colors.AccentAction.copy(alpha = 0.18f)
                            else LiquidTokens.Colors.SurfaceInset
                        )
                        .border(
                            1.dp,
                            if (selected) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardBorder,
                            RoundedCornerShape(12.dp)
                        )
                        .clickable { onSelectSlot(slot.id) }
                        .padding(vertical = 10.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(slot.timeLabel, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary)
                    Text(
                        text = slot.marginLabel,
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = when {
                            slot.conflict -> LiquidTokens.Colors.AccentAlert
                            slot.recommended -> LiquidTokens.Colors.AccentFinance
                            else -> LiquidTokens.Colors.TextSecondary
                        }
                    )
                }
            }
        }
    }
}

// MARK: - 0x0A PriceComparator

@Composable
private fun PriceComparatorView(data: PriceComparatorData) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
            .background(LiquidTokens.Colors.SurfaceInset)
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column {
                Text(data.productName, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                Text("Meilleure offre : ${data.merchantOnline}", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
            }
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.AccentFinance.copy(alpha = 0.16f))
                    .padding(horizontal = 9.dp, vertical = 4.dp)
            ) {
                Text(
                    text = "-${LiquidCurrency.format(data.savingsMinor, data.currency)}",
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.AccentFinance
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Bottom
        ) {
            Column {
                Text("PRIX EN MAGASIN", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                Text(
                    text = LiquidCurrency.format(data.storePriceMinor, data.currency),
                    style = LiquidTokens.TypographyTokens.NumericBody.copy(textDecoration = TextDecoration.LineThrough),
                    color = LiquidTokens.Colors.AccentAlert
                )
            }
            Column(horizontalAlignment = Alignment.End) {
                Text("MEILLEUR PRIX", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                Text(
                    text = LiquidCurrency.format(data.bestOnlineMinor, data.currency),
                    style = LiquidTokens.TypographyTokens.CardTitle,
                    color = LiquidTokens.Colors.AccentFinance
                )
            }
        }

        if (data.priceHistory.isNotEmpty()) {
            val maxP = data.priceHistory.maxOf { it.priceMinor }
            val minP = data.priceHistory.minOf { it.priceMinor }
            val span = max(1L, maxP - minP)

            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.Bottom
            ) {
                data.priceHistory.forEach { pt ->
                    val norm = ((pt.priceMinor - minP).toFloat() / span.toFloat()).coerceIn(0f, 1f)
                    Column(
                        modifier = Modifier.weight(1f),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .height((16 + norm * 34).dp)
                                .clip(RoundedCornerShape(4.dp))
                                .background(
                                    if (pt.priceMinor == data.bestOnlineMinor) LiquidTokens.Colors.AccentFinance
                                    else LiquidTokens.Colors.AccentAction.copy(alpha = 0.55f)
                                )
                        )
                        Text(pt.dateLabel, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                    }
                }
            }
        }
    }
}

// MARK: - 0x0B FilteredList

@Composable
private fun FilteredListView(data: FilteredListData) {
    var selectedTag by remember(data.heading) { mutableStateOf<String?>(null) }
    val filteredItems = remember(data.items, selectedTag) {
        val tag = selectedTag
        if (tag == null) data.items else data.items.filter { tag in it.tags }
    }

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(data.heading, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            FilterPill("Tout", selectedTag == null) { selectedTag = null }
            data.filterTags.forEach { tag ->
                FilterPill(tag, selectedTag == tag) {
                    selectedTag = if (selectedTag == tag) null else tag
                }
            }
        }

        filteredItems.forEach { item ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .padding(10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(7.dp)
                        .clip(CircleShape)
                        .background(
                            if (item.compatible) LiquidTokens.Colors.AccentFinance
                            else LiquidTokens.Colors.AccentAlert
                        )
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(item.title, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                    Text(item.subtitle, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                }
                Text(
                    text = item.priceLabel,
                    style = LiquidTokens.TypographyTokens.NumericBody,
                    color = if (item.compatible) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextSecondary
                )
            }
        }
    }
}

@Composable
private fun FilterPill(label: String, active: Boolean, onClick: () -> Unit) {
    Box(
        modifier = Modifier
            .clip(CircleShape)
            .background(
                if (active) LiquidTokens.Colors.AccentAction.copy(alpha = 0.28f)
                else LiquidTokens.Colors.SurfaceInset
            )
            .border(
                1.dp,
                if (active) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardBorder,
                CircleShape
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 5.dp)
    ) {
        Text(
            text = label,
            style = LiquidTokens.TypographyTokens.Caption,
            color = if (active) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
        )
    }
}

// MARK: - 0x0D AlertBanner

@Composable
private fun AlertBannerView(data: AlertBannerData, onActionIntent: (String) -> Unit) {
    val accent = LiquidTokens.Colors.accentFor(data.tone)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
            .background(accent.copy(alpha = 0.11f))
            .border(1.dp, accent.copy(alpha = 0.5f), RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            Icon(
                imageVector = if (data.tone == SemanticTone.FINANCE) Icons.Filled.Verified else Icons.Filled.Warning,
                contentDescription = null,
                tint = accent,
                modifier = Modifier.size(16.dp)
            )
            Text(data.title, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
        }
        Text(data.message, style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextPrimary)

        val label = data.actionLabel
        val intent = data.actionIntent
        if (label != null && intent != null) {
            Box(
                modifier = Modifier
                    .padding(top = 2.dp)
                    .clip(CircleShape)
                    .background(accent.copy(alpha = 0.22f))
                    .border(1.dp, accent, CircleShape)
                    .clickable { onActionIntent(intent) }
                    .padding(horizontal = 12.dp, vertical = 6.dp)
            ) {
                Text(label, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
            }
        }
    }
}

// MARK: - 0x0E ProgressSkeleton

@Composable
private fun ProgressSkeletonView(data: ProgressSkeletonData) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(data.stageLabel, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
            Text("${data.progressPct} %", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.AccentFinance)
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(4.dp)
                .clip(CircleShape)
                .background(LiquidTokens.Colors.CardBorder)
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth((data.progressPct / 100f).coerceIn(0f, 1f))
                    .height(4.dp)
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.AccentFinance)
            )
        }
    }
}

// MARK: - 0x0F ActionChipRow

@Composable
private fun ActionChipRowView(chips: List<ActionChipItem>, onActionIntent: (String) -> Unit) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        chips.forEach { chip ->
            val accent = LiquidTokens.Colors.accentFor(chip.tone)
            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(accent.copy(alpha = 0.16f))
                    .border(1.dp, accent.copy(alpha = 0.55f), CircleShape)
                    .clickable { onActionIntent(chip.intentCommand) }
                    .padding(horizontal = 12.dp, vertical = 7.dp)
            ) {
                Text(chip.label, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
            }
        }
    }
}
