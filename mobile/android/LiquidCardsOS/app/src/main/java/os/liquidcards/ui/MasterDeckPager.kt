package os.liquidcards.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AltRoute
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.CreditCard
import androidx.compose.material.icons.filled.DirectionsWalk
import androidx.compose.material.icons.filled.Group
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Pause
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.RadioButtonUnchecked
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Send
import androidx.compose.material.icons.filled.Sms
import androidx.compose.material.icons.filled.SwapHoriz
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import os.liquidcards.components.SpendingAnalyticsCard
import os.liquidcards.components.SpendingCategorySlice
import os.liquidcards.components.SpendingDayPoint
import os.liquidcards.components.WeatherCanvasIcon
import os.liquidcards.core.ExecutionProjectItem
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.LiquidUiState
import os.liquidcards.core.LivingTimelineState
import os.liquidcards.core.MasterCardKind
import os.liquidcards.core.RecentTransaction
import os.liquidcards.core.SpatialPlaceCategory
import os.liquidcards.core.SpatialRadarState
import os.liquidcards.core.SpatialServicePin
import os.liquidcards.core.VaultDeckState
import os.liquidcards.core.VirtualCardStatus
import os.liquidcards.design.LiquidTokens
import java.util.Locale
import kotlin.math.abs
import kotlin.math.roundToLong

fun pillarAccentFor(kind: MasterCardKind): Color = when (kind) {
    MasterCardKind.VAULT_PAY -> LiquidTokens.Colors.PillarArgent
    MasterCardKind.LIVING_TIMELINE -> LiquidTokens.Colors.PillarTemps
    MasterCardKind.EXECUTION_DECK -> LiquidTokens.Colors.PillarProjets
    MasterCardKind.SPATIAL_RADAR -> LiquidTokens.Colors.PillarAutour
}

/**
 * 4 Flagship Consumer Master Cards (`Argent`, `Temps`, `Projets`, `Autour`)
 * with smooth HorizontalPager spring physics, subtle haptic ticks on snap,
 * collapsible Proactive Sentinel Banner under the pillar tabs, and smooth bottom edge fade.
 */
@Composable
fun MasterDeckPager(
    uiState: LiquidUiState,
    spendingSeries: List<SpendingDayPoint> = emptyList(),
    hapticsEnabled: Boolean = true,
    onSelectMasterCard: (MasterCardKind) -> Unit,
    onToggleSubscriptionFreeze: (String) -> Unit,
    onUpdateSubscriptionCap: (String, Long) -> Unit,
    onOpenQuickPay: () -> Unit,
    onOpenVirtualCard: () -> Unit,
    onCardCopiedNotice: (String) -> Unit = {},
    onSelectTransaction: (RecentTransaction) -> Unit,
    onAddTimelineEvent: (title: String, timeLabel: String, location: String) -> Unit,
    onSendDelaySms: () -> Unit,
    onToggleProjectCompletion: (String) -> Unit,
    onAddProject: (title: String, category: String, nextAction: String, dueHint: String) -> Unit,
    onQuickIntent: (String) -> Unit,
    sentinelBanner: @Composable () -> Unit = {},
    modifier: Modifier = Modifier
) {
    val cards = MasterCardKind.entries
    val pagerState = rememberPagerState(
        initialPage = cards.indexOf(uiState.activeMasterCard).coerceAtLeast(0),
        pageCount = { cards.size }
    )
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current
    var lastSettledPage by remember { mutableIntStateOf(pagerState.settledPage) }

    LaunchedEffect(pagerState.currentPage) {
        onSelectMasterCard(cards[pagerState.currentPage])
    }

    LaunchedEffect(pagerState.settledPage, hapticsEnabled) {
        if (pagerState.settledPage != lastSettledPage) {
            lastSettledPage = pagerState.settledPage
            if (hapticsEnabled) {
                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
            }
        }
    }

    LaunchedEffect(uiState.activeMasterCard) {
        val targetIndex = cards.indexOf(uiState.activeMasterCard)
        if (targetIndex >= 0 && targetIndex != pagerState.currentPage) {
            pagerState.animateScrollToPage(targetIndex)
        }
    }

    Column(
        modifier = modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(9.dp)
    ) {
        // Spatial Deck Pillar Selector (Argent · Temps · Projets · Autour)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(7.dp)
        ) {
            cards.forEachIndexed { index, kind ->
                val isActive = pagerState.currentPage == index
                val dotColor = pillarAccentFor(kind)
                val pillBg by animateColorAsState(
                    targetValue = if (isActive) dotColor.copy(alpha = 0.14f) else Color.Transparent,
                    label = "pillBg"
                )
                val pillBorder by animateColorAsState(
                    targetValue = if (isActive) dotColor.copy(alpha = 0.55f) else Color.Transparent,
                    label = "pillBorder"
                )
                Row(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(pillBg)
                        .border(
                            width = if (isActive) 1.dp else 0.dp,
                            color = pillBorder,
                            shape = CircleShape
                        )
                        .clickable {
                            if (hapticsEnabled) {
                                haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            }
                            scope.launch { pagerState.animateScrollToPage(index) }
                        }
                        .padding(horizontal = if (isActive) 12.dp else 8.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(if (isActive) dotColor else LiquidTokens.Colors.CardBorder)
                    )
                    Text(
                        text = kind.title,
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = if (isActive) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                    )
                }
            }
        }

        // Collapsible Proactive Sentinel Banner right under the 4 pillar tabs
        sentinelBanner()

        HorizontalPager(
            state = pagerState,
            contentPadding = PaddingValues(horizontal = 16.dp),
            pageSpacing = 14.dp,
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
        ) { page ->
            when (cards[page]) {
                MasterCardKind.VAULT_PAY -> ArgentMasterCard(
                    vault = uiState.vaultState,
                    spendingSeries = spendingSeries,
                    onToggleFreeze = onToggleSubscriptionFreeze,
                    onUpdateCap = onUpdateSubscriptionCap,
                    onOpenQuickPay = onOpenQuickPay,
                    onOpenVirtualCard = onOpenVirtualCard,
                    onCardCopiedNotice = onCardCopiedNotice,
                    onSplitBill = { onQuickIntent("partager addition") },
                    onSelectTransaction = onSelectTransaction
                )

                MasterCardKind.LIVING_TIMELINE -> TempsMasterCard(
                    timeline = uiState.timelineState,
                    onTriggerIntent = onQuickIntent,
                    onSendDelaySms = onSendDelaySms,
                    onAddEvent = onAddTimelineEvent
                )

                MasterCardKind.EXECUTION_DECK -> ProjetsMasterCard(
                    projects = uiState.executionProjects,
                    onToggleProject = onToggleProjectCompletion,
                    onAddProject = onAddProject
                )

                MasterCardKind.SPATIAL_RADAR -> AutourMasterCard(
                    radar = uiState.spatialRadar,
                    onLaunchIntent = onQuickIntent
                )
            }
        }
    }
}

// ============================================================================
// Card 1: Argent (Budget Pace Arc + 7-Day Sparkline + 3D Titanium Card + Subscriptions Shield + Digital Receipts)
// ============================================================================

@Composable
fun ArgentMasterCard(
    vault: VaultDeckState,
    spendingSeries: List<SpendingDayPoint>,
    onToggleFreeze: (String) -> Unit,
    onUpdateCap: (String, Long) -> Unit,
    onOpenQuickPay: () -> Unit,
    onOpenVirtualCard: () -> Unit,
    onCardCopiedNotice: (String) -> Unit,
    onSplitBill: () -> Unit,
    onSelectTransaction: (RecentTransaction) -> Unit
) {
    var expandedSubId by remember { mutableStateOf<String?>(null) }

    val activeSubTotal = remember(vault.subscriptions) {
        vault.subscriptions.filter { !it.status.isFrozen }.sumOf { it.amountMinor }.coerceAtLeast(1500L)
    }
    val categorySlices = remember(vault.recentTransactions, activeSubTotal) {
        val outgoing = vault.recentTransactions.filter { it.amountMinor < 0 }
        val dining = outgoing.filter { it.category.contains("Restaur", true) || it.category.contains("Café", true) }
            .sumOf { abs(it.amountMinor) }.coerceAtLeast(6200L)
        val transit = outgoing.filter { it.category.contains("Transport", true) || it.category.contains("Mobilit", true) }
            .sumOf { abs(it.amountMinor) }.coerceAtLeast(3450L)
        val other = outgoing.filterNot {
            it.category.contains("Restaur", true) || it.category.contains("Café", true) ||
                it.category.contains("Transport", true) || it.category.contains("Mobilit", true)
        }.sumOf { abs(it.amountMinor) }.coerceAtLeast(4800L)
        listOf(
            SpendingCategorySlice("Restauration", dining, LiquidTokens.Colors.PillarArgent),
            SpendingCategorySlice("Transports", transit, LiquidTokens.Colors.PillarTemps),
            SpendingCategorySlice("Abonnements", activeSubTotal, LiquidTokens.Colors.PillarProjets),
            SpendingCategorySlice("Courses", other, LiquidTokens.Colors.PillarAutour)
        )
    }

    MasterCardContainer {
        MasterCardHeader(
            eyebrow = MasterCardKind.VAULT_PAY.eyebrow,
            title = MasterCardKind.VAULT_PAY.title,
            badge = "À jour",
            badgeColor = LiquidTokens.Colors.PillarArgent
        )

        // Curved Canvas OLED Budget Pace Arc
        BudgetPaceArcCard(vault = vault)

        // Quick Consumer Money Actions
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            QuickIntentChip(
                label = "Envoyer",
                icon = Icons.Filled.SwapHoriz,
                accent = LiquidTokens.Colors.PillarArgent,
                onClick = onOpenQuickPay,
                modifier = Modifier.weight(1f)
            )
            QuickIntentChip(
                label = "Partager",
                icon = Icons.Filled.Group,
                accent = LiquidTokens.Colors.AccentAction,
                onClick = onSplitBill,
                modifier = Modifier.weight(1f)
            )
            QuickIntentChip(
                label = "Carte",
                icon = Icons.Filled.CreditCard,
                accent = LiquidTokens.Colors.AccentAction,
                onClick = onOpenVirtualCard,
                modifier = Modifier.weight(1f)
            )
        }

        // Interactive 3D-Tilting OLED Titanium Virtual Card (tap to toggle masked/revealed PAN & CVV)
        InteractiveTitaniumVirtualCard(
            card = vault.primaryVirtualCard,
            showFullDetails = false,
            allowInlineReveal = true,
            onClick = onOpenVirtualCard,
            onCopiedFeedback = onCardCopiedNotice
        )

        // Compact 7-Day Spending Sparkline & Category Bar
        SpendingAnalyticsCard(
            dailySeries = spendingSeries,
            categories = categorySlices,
            currency = vault.currency
        )

        // Bouclier Abonnements with Live Cap Slider & Freeze Toggle
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "BOUCLIER ABONNEMENTS",
                style = LiquidTokens.TypographyTokens.Eyebrow,
                color = LiquidTokens.Colors.TextSecondary
            )
            Text(
                text = "${vault.subscriptions.count { it.status.isFrozen }} gelé(s)",
                style = LiquidTokens.TypographyTokens.Caption,
                color = LiquidTokens.Colors.AccentAlert
            )
        }

        vault.subscriptions.forEach { sub ->
            val frozen = sub.status.isFrozen
            val isEditingCap = expandedSubId == sub.id
            val currentCapEuros = when (val st = sub.status) {
                is VirtualCardStatus.Capped -> (st.limitMinor / 100f)
                else -> (sub.amountMinor / 100f) + 5f
            }.coerceIn(5f, 60f)

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clickable { expandedSubId = if (isEditingCap) null else sub.id }
                    ) {
                        Text(
                            text = sub.merchantName,
                            style = LiquidTokens.TypographyTokens.Headline,
                            color = LiquidTokens.Colors.TextPrimary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                        Text(
                            text = "••${sub.virtualCardLast4} · ${sub.renewalDate} · ${sub.status.label}",
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = if (frozen) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.TextSecondary,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }

                    Text(
                        text = LiquidCurrency.format(sub.amountMinor, sub.currency),
                        style = LiquidTokens.TypographyTokens.NumericBody,
                        color = LiquidTokens.Colors.TextPrimary
                    )

                    Box(
                        modifier = Modifier
                            .size(30.dp)
                            .clip(CircleShape)
                            .background(if (isEditingCap) LiquidTokens.Colors.AccentAction.copy(alpha = 0.2f) else LiquidTokens.Colors.CardSurface)
                            .border(1.dp, if (isEditingCap) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardBorder, CircleShape)
                            .clickable { expandedSubId = if (isEditingCap) null else sub.id },
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(Icons.Filled.Tune, contentDescription = "Plafond", tint = LiquidTokens.Colors.TextSecondary, modifier = Modifier.size(15.dp))
                    }

                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(
                                if (frozen) LiquidTokens.Colors.AccentAlert.copy(alpha = 0.22f)
                                else LiquidTokens.Colors.CardSurface
                            )
                            .border(
                                1.dp,
                                if (frozen) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.CardBorder,
                                CircleShape
                            )
                            .clickable { onToggleFreeze(sub.id) }
                            .padding(horizontal = 10.dp, vertical = 6.dp)
                    ) {
                        Text(
                            text = if (frozen) "Activer" else "Geler",
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = if (frozen) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.AccentAlert
                        )
                    }
                }

                AnimatedVisibility(visible = isEditingCap) {
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text("Plafond mensuel carte dédiée", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                            Text("${currentCapEuros.toInt()} €", style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.AccentFinance)
                        }
                        Slider(
                            value = currentCapEuros,
                            onValueChange = { euros ->
                                onUpdateCap(sub.id, (euros.roundToLong() * 100L))
                            },
                            valueRange = 5f..60f,
                            colors = SliderDefaults.colors(
                                thumbColor = LiquidTokens.Colors.AccentFinance,
                                activeTrackColor = LiquidTokens.Colors.AccentFinance,
                                inactiveTrackColor = LiquidTokens.Colors.CardBorder
                            )
                        )
                    }
                }
            }
        }

        // Clickable Recent Transactions -> DigitalReceiptBottomSheet
        Text(
            text = "DERNIÈRES DÉPENSES · APPUYEZ POUR LE REÇU",
            style = LiquidTokens.TypographyTokens.Eyebrow,
            color = LiquidTokens.Colors.TextSecondary
        )

        vault.recentTransactions.forEach { tx ->
            val isIncoming = tx.amountMinor > 0
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
                    .clickable { onSelectTransaction(tx) }
                    .padding(12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(tx.merchantName, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                    Text("${tx.category} · ${tx.timestampLabel}", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                }
                Text(
                    text = (if (isIncoming) "+" else "-") + LiquidCurrency.format(abs(tx.amountMinor), tx.currency),
                    style = LiquidTokens.TypographyTokens.NumericBody,
                    color = if (isIncoming) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary
                )
                Icon(Icons.Filled.ChevronRight, contentDescription = null, tint = LiquidTokens.Colors.TextSecondary, modifier = Modifier.size(16.dp))
            }
        }
    }
}

@Composable
private fun BudgetPaceArcCard(vault: VaultDeckState) {
    val remainingRatio = (vault.remainingToLiveMinor.toFloat() / vault.monthlyBudgetMinor.coerceAtLeast(1L).toFloat()).coerceIn(0f, 1f)
    val monthPaceRatio = (vault.dayOfMonth.toFloat() / vault.daysInMonth.toFloat()).coerceIn(0f, 1f)
    val onTrack = remainingRatio >= (1f - monthPaceRatio) - 0.08f
    val arcColor = if (onTrack) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAlert

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(18.dp))
            .padding(16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(126.dp),
            contentAlignment = Alignment.BottomCenter
        ) {
            Canvas(
                modifier = Modifier
                    .size(width = 230.dp, height = 118.dp)
                    .align(Alignment.TopCenter)
            ) {
                val strokeW = 12.dp.toPx()
                val arcSize = Size(size.width - strokeW, (size.width - strokeW))
                val topLeft = Offset(strokeW / 2f, strokeW / 2f)

                drawArc(
                    color = LiquidTokens.Colors.CardBorder,
                    startAngle = 180f,
                    sweepAngle = 180f,
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = strokeW, cap = StrokeCap.Round)
                )
                drawArc(
                    color = arcColor,
                    startAngle = 180f,
                    sweepAngle = 180f * remainingRatio,
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = strokeW, cap = StrokeCap.Round)
                )
            }

            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                modifier = Modifier.padding(bottom = 2.dp)
            ) {
                Text("RESTE-À-VIVRE", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                Text(
                    text = LiquidCurrency.format(vault.remainingToLiveMinor, vault.currency),
                    style = LiquidTokens.TypographyTokens.HeroMetric,
                    color = arcColor
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Text(
                text = "Compte ${LiquidCurrency.format(vault.checkingBalanceMinor, vault.currency)}",
                style = LiquidTokens.TypographyTokens.Caption,
                color = LiquidTokens.Colors.TextSecondary
            )
            Text(
                text = "Réservé ${LiquidCurrency.format(vault.reservedBudgetMinor, vault.currency)}",
                style = LiquidTokens.TypographyTokens.Caption,
                color = LiquidTokens.Colors.TextSecondary
            )
        }
    }
}

// ============================================================================
// Card 2: Temps (Ambient Weather + Next Moment + RER A SMS Resolution + Add Event Dialog)
// ============================================================================

@Composable
fun TempsMasterCard(
    timeline: LivingTimelineState,
    onTriggerIntent: (String) -> Unit,
    onSendDelaySms: () -> Unit,
    onAddEvent: (title: String, timeLabel: String, location: String) -> Unit
) {
    var showAddDialog by remember { mutableStateOf(false) }
    var newTitle by remember { mutableStateOf("") }
    var newTime by remember { mutableStateOf("18:00") }
    var newLocation by remember { mutableStateOf("") }

    MasterCardContainer {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Top
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(MasterCardKind.LIVING_TIMELINE.eyebrow, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                Text(MasterCardKind.LIVING_TIMELINE.title, style = LiquidTokens.TypographyTokens.CardTitle, color = LiquidTokens.Colors.TextPrimary)
            }
            Row(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.16f))
                    .border(1.dp, LiquidTokens.Colors.AccentAction.copy(alpha = 0.5f), CircleShape)
                    .clickable { showAddDialog = true }
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Icon(Icons.Filled.Add, contentDescription = null, tint = LiquidTokens.Colors.AccentAction, modifier = Modifier.size(14.dp))
                Text("Ajouter un moment", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
            }
        }

        // Ambient Next-Moment + Live Weather Strip
        val nextEvent = timeline.events.firstOrNull()
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(LiquidTokens.Colors.SurfaceInset)
                .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(16.dp))
                .clickable { onTriggerIntent("météo paris") }
                .padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            WeatherCanvasIcon(iconKind = timeline.weather.iconKind, size = 38.dp)
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = "${timeline.weather.tempC}° · ${timeline.weather.conditionLabel}",
                    style = LiquidTokens.TypographyTokens.Headline,
                    color = LiquidTokens.Colors.TextPrimary
                )
                Text(
                    text = if (nextEvent != null) "Prochain : ${nextEvent.timeLabel} · ${nextEvent.title}" else timeline.weather.rainHint,
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextSecondary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
            }
            Text(timeline.currentTimeLabel, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.AccentAction)
        }

        // RER A Delay Resolution Card + Sent SMS Preview Pill
        timeline.activeDelaySummary?.let { summary ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .background(LiquidTokens.Colors.AccentAlert.copy(alpha = 0.11f))
                    .border(1.dp, LiquidTokens.Colors.AccentAlert.copy(alpha = 0.55f), RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Icon(Icons.Filled.Warning, contentDescription = null, tint = LiquidTokens.Colors.AccentAlert, modifier = Modifier.size(16.dp))
                    Text(
                        text = "TRAJET AJUSTÉ · MARGE +${timeline.dynamicMarginMinutes} MIN",
                        style = LiquidTokens.TypographyTokens.Eyebrow,
                        color = LiquidTokens.Colors.AccentAlert
                    )
                }

                Text(text = summary, style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextPrimary)

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(10.dp))
                            .background(LiquidTokens.Colors.AccentAlert.copy(alpha = 0.24f))
                            .border(1.dp, LiquidTokens.Colors.AccentAlert, RoundedCornerShape(10.dp))
                            .clickable { onTriggerIntent("rer itinéraire") }
                            .padding(horizontal = 10.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center
                    ) {
                        Icon(Icons.Filled.AltRoute, contentDescription = null, tint = LiquidTokens.Colors.TextPrimary, modifier = Modifier.size(15.dp))
                        Spacer(modifier = Modifier.width(5.dp))
                        Text("Ligne 14", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
                    }

                    Row(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(10.dp))
                            .background(LiquidTokens.Colors.CardSurface)
                            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(10.dp))
                            .clickable(onClick = onSendDelaySms)
                            .padding(horizontal = 10.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.Center
                    ) {
                        Icon(Icons.Filled.Sms, contentDescription = null, tint = LiquidTokens.Colors.AccentFinance, modifier = Modifier.size(15.dp))
                        Spacer(modifier = Modifier.width(5.dp))
                        Text("Prévenir Camille", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
                    }
                }

                // Sent SMS Confirmation Preview Pill
                AnimatedVisibility(visible = timeline.smsSentPreview != null) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(10.dp))
                            .background(LiquidTokens.Colors.AccentFinance.copy(alpha = 0.16f))
                            .border(1.dp, LiquidTokens.Colors.AccentFinance.copy(alpha = 0.5f), RoundedCornerShape(10.dp))
                            .padding(10.dp),
                        verticalAlignment = Alignment.Top,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(Icons.Filled.Check, contentDescription = null, tint = LiquidTokens.Colors.AccentFinance, modifier = Modifier.size(15.dp))
                        Text(
                            text = timeline.smsSentPreview ?: "",
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextPrimary
                        )
                    }
                }
            }
        }

        // Chronological Events
        timeline.events.forEach { event ->
            val accent = LiquidTokens.Colors.accentFor(event.status)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .padding(12.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Column(modifier = Modifier.width(54.dp)) {
                    Text(event.timeLabel, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary)
                    Text("+${event.transitMarginMin} min", style = LiquidTokens.TypographyTokens.Caption, color = accent)
                }
                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(4.dp)
                ) {
                    Text(event.title, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                    Text(event.location, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                    event.correctiveAction?.let { actionLabel ->
                        Box(
                            modifier = Modifier
                                .padding(top = 2.dp)
                                .clip(CircleShape)
                                .background(accent.copy(alpha = 0.16f))
                                .clickable {
                                    val query = if (actionLabel.contains("partag", ignoreCase = true)) {
                                        "partager addition"
                                    } else {
                                        "rer itinéraire"
                                    }
                                    onTriggerIntent(query)
                                }
                                .padding(horizontal = 10.dp, vertical = 4.dp)
                        ) {
                            Text(actionLabel, style = LiquidTokens.TypographyTokens.Caption, color = accent)
                        }
                    }
                }
            }
        }
    }

    if (showAddDialog) {
        AlertDialog(
            onDismissRequest = { showAddDialog = false },
            containerColor = LiquidTokens.Colors.CardSurface,
            titleContentColor = LiquidTokens.Colors.TextPrimary,
            textContentColor = LiquidTokens.Colors.TextPrimary,
            title = { Text("Ajouter un moment") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OledDialogTextField(value = newTitle, onValueChange = { newTitle = it }, label = "Titre (ex : Café avec Sofia)")
                    OledDialogTextField(value = newTime, onValueChange = { newTime = it }, label = "Heure (ex : 18:00)")
                    OledDialogTextField(value = newLocation, onValueChange = { newLocation = it }, label = "Lieu (ex : République)")
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        if (newTitle.isNotBlank()) {
                            onAddEvent(newTitle, newTime, newLocation)
                            newTitle = ""
                            newLocation = ""
                            showAddDialog = false
                        }
                    }
                ) {
                    Text("Ajouter", color = LiquidTokens.Colors.AccentFinance)
                }
            },
            dismissButton = {
                TextButton(onClick = { showAddDialog = false }) {
                    Text("Annuler", color = LiquidTokens.Colors.TextSecondary)
                }
            }
        )
    }
}

// ============================================================================
// Card 3: Projets (Radial Progress Rings + Live 15-min Focus Sprint Timer + New Project Dialog)
// ============================================================================

@Composable
fun ProjetsMasterCard(
    projects: List<ExecutionProjectItem>,
    onToggleProject: (String) -> Unit,
    onAddProject: (title: String, category: String, nextAction: String, dueHint: String) -> Unit
) {
    var sprintSecondsLeft by remember { mutableIntStateOf(15 * 60) }
    var sprintRunning by remember { mutableStateOf(false) }
    var focusedProjectId by remember(projects) { mutableStateOf(projects.firstOrNull()?.id) }
    var showAddDialog by remember { mutableStateOf(false) }
    var newTitle by remember { mutableStateOf("") }
    var newCategory by remember { mutableStateOf("Personnel") }
    var newAction by remember { mutableStateOf("") }

    LaunchedEffect(sprintRunning) {
        while (sprintRunning && sprintSecondsLeft > 0) {
            delay(1_000L)
            sprintSecondsLeft -= 1
        }
        if (sprintSecondsLeft == 0) {
            sprintRunning = false
        }
    }

    val focusedProject = projects.find { it.id == focusedProjectId } ?: projects.firstOrNull()
    val minutes = sprintSecondsLeft / 60
    val seconds = sprintSecondsLeft % 60
    val sprintProgress = 1f - (sprintSecondsLeft.toFloat() / (15f * 60f))

    MasterCardContainer {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Top
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(MasterCardKind.EXECUTION_DECK.eyebrow, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                Text(MasterCardKind.EXECUTION_DECK.title, style = LiquidTokens.TypographyTokens.CardTitle, color = LiquidTokens.Colors.TextPrimary)
            }
            Row(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.16f))
                    .border(1.dp, LiquidTokens.Colors.AccentAction.copy(alpha = 0.5f), CircleShape)
                    .clickable { showAddDialog = true }
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Icon(Icons.Filled.Add, contentDescription = null, tint = LiquidTokens.Colors.AccentAction, modifier = Modifier.size(14.dp))
                Text("Nouveau projet", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
            }
        }

        // Built-in Live 15-min Focus Sprint Timer
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(18.dp))
                .background(LiquidTokens.Colors.SurfaceInset)
                .border(
                    1.dp,
                    if (sprintRunning) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.CardBorder,
                    RoundedCornerShape(18.dp)
                )
                .padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Box(modifier = Modifier.size(64.dp), contentAlignment = Alignment.Center) {
                Canvas(modifier = Modifier.fillMaxSize()) {
                    drawCircle(
                        color = LiquidTokens.Colors.CardBorder,
                        style = Stroke(width = 5.dp.toPx())
                    )
                    drawArc(
                        color = if (sprintRunning) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAction,
                        startAngle = -90f,
                        sweepAngle = 360f * sprintProgress.coerceIn(0.04f, 1f),
                        useCenter = false,
                        style = Stroke(width = 5.dp.toPx(), cap = StrokeCap.Round)
                    )
                }
                Text(
                    text = String.format(Locale.FRANCE, "%02d:%02d", minutes, seconds),
                    style = LiquidTokens.TypographyTokens.NumericBody,
                    color = LiquidTokens.Colors.TextPrimary
                )
            }

            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text("SPRINT FOCUS · 15 MIN", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.AccentAction)
                Text(
                    text = focusedProject?.title ?: "Session libre",
                    style = LiquidTokens.TypographyTokens.Headline,
                    color = LiquidTokens.Colors.TextPrimary,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Text(
                    text = if (sprintRunning) "En cours · Notifications silencieuses" else "Un seul pas concret, sans distraction",
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextSecondary
                )
            }

            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .background(if (sprintRunning) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.AccentFinance)
                        .clickable { sprintRunning = !sprintRunning },
                    contentAlignment = Alignment.Center
                ) {
                    Icon(
                        imageVector = if (sprintRunning) Icons.Filled.Pause else Icons.Filled.PlayArrow,
                        contentDescription = if (sprintRunning) "Pause" else "Démarrer",
                        tint = LiquidTokens.Colors.CanvasBackground,
                        modifier = Modifier.size(20.dp)
                    )
                }
                Box(
                    modifier = Modifier
                        .size(36.dp)
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.CardSurface)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                        .clickable {
                            sprintRunning = false
                            sprintSecondsLeft = 15 * 60
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Icon(Icons.Filled.Refresh, contentDescription = "Réinitialiser", tint = LiquidTokens.Colors.TextSecondary, modifier = Modifier.size(16.dp))
                }
            }
        }

        // Consumer Projects with Radial Canvas Progress Rings
        projects.forEach { project ->
            val ringColor = if (project.completed) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAction
            val isFocused = project.id == focusedProject?.id

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(
                        1.dp,
                        if (isFocused) LiquidTokens.Colors.AccentAction.copy(alpha = 0.55f) else LiquidTokens.Colors.CardBorder,
                        RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius)
                    )
                    .clickable { focusedProjectId = project.id }
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp)
                ) {
                    // Radial Canvas Progress Ring
                    Box(modifier = Modifier.size(46.dp), contentAlignment = Alignment.Center) {
                        Canvas(modifier = Modifier.fillMaxSize()) {
                            drawCircle(color = LiquidTokens.Colors.CardBorder, style = Stroke(width = 4.dp.toPx()))
                            drawArc(
                                color = ringColor,
                                startAngle = -90f,
                                sweepAngle = 360f * (project.progressPct / 100f).coerceIn(0f, 1f),
                                useCenter = false,
                                style = Stroke(width = 4.dp.toPx(), cap = StrokeCap.Round)
                            )
                        }
                        Text("${project.progressPct}%", style = LiquidTokens.TypographyTokens.MonoTelemetry, color = LiquidTokens.Colors.TextPrimary)
                    }

                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(6.dp)
                        ) {
                            Text(project.title, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                            Text(
                                text = project.category,
                                style = LiquidTokens.TypographyTokens.MonoTelemetry,
                                color = LiquidTokens.Colors.AccentAction,
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.14f))
                                    .padding(horizontal = 7.dp, vertical = 2.dp)
                            )
                        }
                        Text(project.dueHint, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                    }
                }

                // Single Concrete Micro-Action Checkbox
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(LiquidTokens.Colors.CardSurface)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
                        .clickable { onToggleProject(project.id) }
                        .padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Icon(
                        imageVector = if (project.completed) Icons.Filled.CheckCircle else Icons.Filled.RadioButtonUnchecked,
                        contentDescription = null,
                        tint = ringColor,
                        modifier = Modifier.size(19.dp)
                    )
                    Text(
                        text = project.nextMicroAction,
                        style = LiquidTokens.TypographyTokens.Body.copy(
                            textDecoration = if (project.completed) TextDecoration.LineThrough else TextDecoration.None
                        ),
                        color = if (project.completed) LiquidTokens.Colors.TextSecondary else LiquidTokens.Colors.TextPrimary
                    )
                }
            }
        }
    }

    if (showAddDialog) {
        AlertDialog(
            onDismissRequest = { showAddDialog = false },
            containerColor = LiquidTokens.Colors.CardSurface,
            titleContentColor = LiquidTokens.Colors.TextPrimary,
            textContentColor = LiquidTokens.Colors.TextPrimary,
            title = { Text("Nouveau projet") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    OledDialogTextField(value = newTitle, onValueChange = { newTitle = it }, label = "Nom du projet (ex : Appartement)")
                    OledDialogTextField(value = newCategory, onValueChange = { newCategory = it }, label = "Catégorie (Voyage, Sport, Maison…)")
                    OledDialogTextField(value = newAction, onValueChange = { newAction = it }, label = "Première micro-action concrète")
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        if (newTitle.isNotBlank()) {
                            onAddProject(newTitle, newCategory, newAction, "Cette semaine")
                            newTitle = ""
                            newAction = ""
                            showAddDialog = false
                        }
                    }
                ) {
                    Text("Créer", color = LiquidTokens.Colors.AccentFinance)
                }
            },
            dismissButton = {
                TextButton(onClick = { showAddDialog = false }) {
                    Text("Annuler", color = LiquidTokens.Colors.TextSecondary)
                }
            }
        )
    }
}

// ============================================================================
// Card 4: Autour (Interactive Dark OLED Paris Marais Map + Category Filters + Floating Pin Preview + Live Transit + Home)
// ============================================================================

@Composable
fun AutourMasterCard(
    radar: SpatialRadarState,
    onLaunchIntent: (String) -> Unit
) {
    var selectedCategory by remember { mutableStateOf(SpatialPlaceCategory.ALL) }
    var selectedPin by remember(radar.pins) { mutableStateOf<SpatialServicePin?>(radar.pins.firstOrNull()) }

    val filteredPins = remember(radar.pins, selectedCategory) {
        if (selectedCategory == SpatialPlaceCategory.ALL) radar.pins
        else radar.pins.filter { it.category == selectedCategory }
    }

    MasterCardContainer {
        MasterCardHeader(
            eyebrow = MasterCardKind.SPATIAL_RADAR.eyebrow,
            title = MasterCardKind.SPATIAL_RADAR.title,
            badge = "${filteredPins.size} lieux",
            badgeColor = LiquidTokens.Colors.AccentAction
        )

        // Category Filter Chips (Tout / Manger / Transports / Boutiques)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            SpatialPlaceCategory.entries.forEach { cat ->
                val active = selectedCategory == cat
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (active) LiquidTokens.Colors.AccentAction.copy(alpha = 0.22f) else LiquidTokens.Colors.SurfaceInset)
                        .border(1.dp, if (active) LiquidTokens.Colors.AccentAction else LiquidTokens.Colors.CardBorder, CircleShape)
                        .clickable {
                            selectedCategory = cat
                            selectedPin = if (cat == SpatialPlaceCategory.ALL) radar.pins.firstOrNull()
                            else radar.pins.firstOrNull { it.category == cat }
                        }
                        .padding(horizontal = 12.dp, vertical = 6.dp)
                ) {
                    Text(
                        text = cat.label,
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = if (active) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                    )
                }
            }
        }

        // Interactive Dark OLED Paris Marais Canvas Map
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxWidth()
                .height(216.dp)
                .clip(RoundedCornerShape(18.dp))
                .background(LiquidTokens.Colors.CanvasBackground)
                .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(18.dp))
        ) {
            val mapW = maxWidth
            val mapH = maxHeight

            Canvas(modifier = Modifier.fillMaxSize()) {
                // Architectural Marais street grid
                val streets = listOf(0.22f, 0.45f, 0.68f, 0.85f)
                streets.forEach { frac ->
                    drawLine(
                        color = LiquidTokens.Colors.CardBorder.copy(alpha = 0.45f),
                        start = Offset(size.width * frac, 0f),
                        end = Offset(size.width * (frac - 0.06f), size.height),
                        strokeWidth = 1.2.dp.toPx()
                    )
                    drawLine(
                        color = LiquidTokens.Colors.CardBorder.copy(alpha = 0.45f),
                        start = Offset(0f, size.height * frac),
                        end = Offset(size.width, size.height * (frac + 0.04f)),
                        strokeWidth = 1.2.dp.toPx()
                    )
                }

                // Stylized Seine River curve at bottom
                val seine = Path().apply {
                    moveTo(0f, size.height * 0.84f)
                    quadraticTo(size.width * 0.48f, size.height * 0.96f, size.width, size.height * 0.80f)
                }
                drawPath(
                    path = seine,
                    color = LiquidTokens.Colors.AccentAction.copy(alpha = 0.25f),
                    style = Stroke(width = 14.dp.toPx(), cap = StrokeCap.Round)
                )

                // User location pulse (Place des Vosges / Marais center)
                val userCenter = Offset(size.width * 0.48f, size.height * 0.52f)
                drawCircle(color = LiquidTokens.Colors.AccentAction.copy(alpha = 0.20f), radius = 22.dp.toPx(), center = userCenter)
                drawCircle(color = LiquidTokens.Colors.AccentAction, radius = 6.dp.toPx(), center = userCenter)
                drawCircle(color = LiquidTokens.Colors.TextPrimary, radius = 2.5.dp.toPx(), center = userCenter)
            }

            // Clickable Place Pins
            filteredPins.forEach { pin ->
                val isSelected = selectedPin?.id == pin.id
                val pinAccent = if (pin.highlight) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAction
                Row(
                    modifier = Modifier
                        .offset(
                            x = (mapW * pin.mapX - 46.dp).coerceIn(8.dp, mapW - 110.dp),
                            y = (mapH * pin.mapY - 14.dp).coerceIn(8.dp, mapH - 74.dp)
                        )
                        .clip(CircleShape)
                        .background(if (isSelected) pinAccent else LiquidTokens.Colors.CardSurface.copy(alpha = 0.95f))
                        .border(1.dp, pinAccent, CircleShape)
                        .clickable { selectedPin = pin }
                        .padding(horizontal = 9.dp, vertical = 5.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(6.dp)
                            .clip(CircleShape)
                            .background(if (isSelected) LiquidTokens.Colors.CanvasBackground else pinAccent)
                    )
                    Text(
                        text = pin.name.substringBefore(" "),
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = if (isSelected) LiquidTokens.Colors.CanvasBackground else LiquidTokens.Colors.TextPrimary
                    )
                }
            }

            // Floating Place Preview Card inside Map
            selectedPin?.let { activePin ->
                Row(
                    modifier = Modifier
                        .align(Alignment.BottomCenter)
                        .fillMaxWidth()
                        .padding(10.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(LiquidTokens.Colors.CardSurfaceElevated.copy(alpha = 0.96f))
                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
                        .clickable { onLaunchIntent(activePin.launchIntent) }
                        .padding(horizontal = 12.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(activePin.name, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            Icon(Icons.Filled.DirectionsWalk, contentDescription = null, tint = LiquidTokens.Colors.AccentAction, modifier = Modifier.size(13.dp))
                            Text(
                                text = "${activePin.etaMinutes} min · ${activePin.categoryLabel} · ${activePin.priceHint}",
                                style = LiquidTokens.TypographyTokens.Caption,
                                color = LiquidTokens.Colors.TextSecondary
                            )
                        }
                    }
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.AccentAction)
                            .padding(horizontal = 10.dp, vertical = 6.dp)
                    ) {
                        Text("Ouvrir", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
                    }
                }
            }
        }

        // Live Transit Rows
        Text("TRANSPORTS EN DIRECT", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
        radar.transitNearby.forEach { transit ->
            val badgeColor = if (transit.isDelayed) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.AccentFinance
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.SurfaceInset)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
                    .clickable { onLaunchIntent("rer itinéraire") }
                    .padding(12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .background(badgeColor.copy(alpha = 0.18f))
                        .border(1.dp, badgeColor.copy(alpha = 0.55f), RoundedCornerShape(8.dp))
                        .padding(horizontal = 8.dp, vertical = 5.dp)
                ) {
                    Text(transit.line, style = LiquidTokens.TypographyTokens.Caption, color = badgeColor)
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(transit.station, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                    Text("Direction ${transit.direction}", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                }
                Column(horizontalAlignment = Alignment.End) {
                    Text("${transit.etaMinutes} min", style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary)
                    Text(transit.statusLabel, style = LiquidTokens.TypographyTokens.Caption, color = badgeColor)
                }
            }
        }

        // Rentrer chez moi Action Card
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.14f))
                .border(1.dp, LiquidTokens.Colors.AccentAction.copy(alpha = 0.5f), RoundedCornerShape(16.dp))
                .clickable { onLaunchIntent(radar.returnRoute.launchIntent) }
                .padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(38.dp)
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.AccentAction),
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Filled.Home, contentDescription = null, tint = LiquidTokens.Colors.TextPrimary, modifier = Modifier.size(19.dp))
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(radar.returnRoute.destinationLabel, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                Text(radar.returnRoute.modeLabel, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
            }
            Text("${radar.returnRoute.etaMinutes} min", style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.AccentAction)
        }
    }
}

// ============================================================================
// Shared Card Chrome & OLED Dialog TextField
// ============================================================================

@Composable
private fun MasterCardContainer(content: @Composable () -> Unit) {
    val shape = RoundedCornerShape(LiquidTokens.Layout.CardCornerRadius)
    val scrollState = rememberScrollState()
    val topFadeAlpha by animateFloatAsState(
        targetValue = if (scrollState.canScrollBackward) 1f else 0f,
        label = "masterCardTopFade"
    )
    val bottomFadeAlpha by animateFloatAsState(
        targetValue = if (scrollState.canScrollForward) 1f else 0f,
        label = "masterCardBottomFade"
    )

    Box(
        modifier = Modifier
            .fillMaxSize()
            .clip(shape)
            .background(LiquidTokens.Colors.CardSurface)
            .border(LiquidTokens.Layout.BorderWidth, LiquidTokens.Colors.CardBorder, shape)
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(scrollState)
                .padding(
                    start = LiquidTokens.Layout.CardPadding,
                    end = LiquidTokens.Layout.CardPadding,
                    top = LiquidTokens.Layout.CardPadding,
                    bottom = 14.dp
                ),
            verticalArrangement = Arrangement.spacedBy(LiquidTokens.Layout.SectionSpacing)
        ) {
            content()
            Spacer(modifier = Modifier.height(34.dp))
        }

        // Smooth VisionOS-style top edge fade gradient when scrolled down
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

        // Smooth VisionOS-style bottom edge fade gradient so rows never clip abruptly
        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .height(40.dp)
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

@Composable
private fun MasterCardHeader(
    eyebrow: String,
    title: String,
    badge: String,
    badgeColor: Color
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.Top
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(eyebrow, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
            Text(title, style = LiquidTokens.TypographyTokens.CardTitle, color = LiquidTokens.Colors.TextPrimary)
        }
        Box(
            modifier = Modifier
                .clip(CircleShape)
                .background(badgeColor.copy(alpha = 0.14f))
                .border(1.dp, badgeColor.copy(alpha = 0.45f), CircleShape)
                .padding(horizontal = 9.dp, vertical = 4.dp)
        ) {
            Text(badge, style = LiquidTokens.TypographyTokens.Caption, color = badgeColor)
        }
    }
}

@Composable
private fun QuickIntentChip(
    label: String,
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    accent: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(LiquidTokens.Layout.InnerCornerRadius))
            .clickable(onClick = onClick)
            .padding(horizontal = 10.dp, vertical = 11.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center
    ) {
        Icon(icon, contentDescription = null, tint = accent, modifier = Modifier.size(16.dp))
        Spacer(modifier = Modifier.width(6.dp))
        Text(label, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary, maxLines = 1)
    }
}

@Composable
private fun OledDialogTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        singleLine = true,
        colors = OutlinedTextFieldDefaults.colors(
            focusedTextColor = LiquidTokens.Colors.TextPrimary,
            unfocusedTextColor = LiquidTokens.Colors.TextPrimary,
            focusedBorderColor = LiquidTokens.Colors.AccentAction,
            unfocusedBorderColor = LiquidTokens.Colors.CardBorder,
            focusedLabelColor = LiquidTokens.Colors.AccentAction,
            unfocusedLabelColor = LiquidTokens.Colors.TextSecondary
        ),
        modifier = Modifier.fillMaxWidth()
    )
}
