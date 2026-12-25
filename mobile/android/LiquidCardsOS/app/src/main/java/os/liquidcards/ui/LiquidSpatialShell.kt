package os.liquidcards.ui

import android.content.Intent
import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Apps
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Shield
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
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
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import os.liquidcards.components.SpendingDayPoint
import os.liquidcards.core.LiquidCoreStore
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.LiquidGatewayClient
import os.liquidcards.core.MasterCardKind
import os.liquidcards.core.PaymentSettlementReceipt
import os.liquidcards.core.PermissionStatus
import os.liquidcards.core.QelyaLocalStore
import os.liquidcards.core.RecentTransaction
import os.liquidcards.design.AmbientAuroraBackdrop
import os.liquidcards.design.LiquidCardsTheme
import os.liquidcards.design.LiquidTokens
import os.liquidcards.design.QelyaBrandMark
import os.liquidcards.security.StrongBoxSigner

/**
 * Host [FragmentActivity] supporting BiometricPrompt, CredentialManager Passkeys,
 * CameraX Vision, French Speech Recognition, Persistent Local Vault, and
 * Jetpack Glance Home Screen Widget deep links (`qelya://`, `liquidcards://`).
 */
class LiquidMainActivity : FragmentActivity() {
    private var initialDeepLinkHost by mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        initialDeepLinkHost = intent?.data?.host

        setContent {
            val localStore = remember { QelyaLocalStore(applicationContext) }
            val savedUrl = remember { localStore.loadSnapshot().gatewayUrl }
            val gatewayClient = remember { LiquidGatewayClient(gatewayWsUrl = savedUrl) }
            val store = remember {
                LiquidCoreStore(
                    bridge = gatewayClient,
                    signer = StrongBoxSigner(activityProvider = { this }),
                    localStore = localStore
                )
            }

            DisposableEffect(gatewayClient) {
                onDispose {
                    gatewayClient.disconnect()
                }
            }

            LaunchedEffect(gatewayClient) {
                gatewayClient.isConnected.collect { connected ->
                    store.setGatewayConnected(connected)
                }
            }

            LaunchedEffect(initialDeepLinkHost) {
                when (initialDeepLinkHost) {
                    "vision" -> store.setVisionViewfinderOpen(true)
                    "argent" -> store.setActiveMasterCard(MasterCardKind.VAULT_PAY)
                    "temps" -> store.setActiveMasterCard(MasterCardKind.LIVING_TIMELINE)
                    "projets" -> store.setActiveMasterCard(MasterCardKind.EXECUTION_DECK)
                    "autour" -> store.setActiveMasterCard(MasterCardKind.SPATIAL_RADAR)
                    "omni" -> store.submitTelegraphicIntent("météo paris")
                }
                initialDeepLinkHost = null
            }

            LiquidCardsTheme {
                LiquidSpatialShell(
                    store = store,
                    currentGatewayUrl = gatewayClient.currentGatewayUrl.collectAsStateWithLifecycle().value,
                    onConnectRemoteGateway = { url ->
                        store.saveGatewayUrl(url)
                        gatewayClient.connectTo(url)
                    }
                )
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        initialDeepLinkHost = intent.data?.host
    }
}

/**
 * Root Flagship Consumer Spatial Shell for Qelya v0.5.0 (Android Jetpack Compose).
 *
 * - Dynamic [AmbientAuroraBackdrop] cross-fading to the active pillar's signature accent
 * - Custom Compose Canvas [QelyaBrandMark] header with live status & tactile hub triggers
 * - Collapsible glowing Proactive Sentinel Banner directly under the 4 pillar tabs
 * - Swipeable [MasterDeckPager] with haptic ticks and bottom edge scroll fade
 * - Floating [EphemeralCardStack] with Pin, Share, Voice Mutation, and 21 Primitives
 * - Thumb-zone [OmniInputBar] with Quick Action Chips & French Speech Recognition
 * - Full-screen [VisionViewfinderOverlay], [CardHistoryBottomSheet], and [QelyaOnboardingOverlay]
 */
@Composable
fun LiquidSpatialShell(
    store: LiquidCoreStore,
    currentGatewayUrl: String = "",
    onConnectRemoteGateway: (String) -> Unit = {},
    modifier: Modifier = Modifier
) {
    val uiState by store.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current

    var showQuickPaySheet by remember { mutableStateOf(false) }
    var showVirtualCardSheet by remember { mutableStateOf(false) }
    var selectedReceiptTx by remember { mutableStateOf<RecentTransaction?>(null) }
    var showConnectedAppsSheet by remember { mutableStateOf(false) }
    var showAutonomySheet by remember { mutableStateOf(false) }
    var autonomyInitialTab by remember { mutableIntStateOf(0) }
    var showAuthSheet by remember { mutableStateOf(false) }
    var showHistorySheet by remember { mutableStateOf(false) }
    var replayOnboarding by remember { mutableStateOf(false) }
    var localToastNotice by remember { mutableStateOf<String?>(null) }

    LaunchedEffect(store) {
        store.hydrateFromCore()
    }

    LaunchedEffect(uiState.statusNotice) {
        if (uiState.statusNotice != null) {
            delay(2_800L)
            store.dismissStatusNotice()
        }
    }

    LaunchedEffect(localToastNotice) {
        if (localToastNotice != null) {
            delay(2_400L)
            localToastNotice = null
        }
    }

    val hasEphemeral = uiState.ephemeralStack.isNotEmpty()
    val activeEphemeralCard = uiState.ephemeralStack.lastOrNull()
    val pendingApprovalsCount = uiState.pendingPermissions.count { it.status == PermissionStatus.PENDING }
    val autonomyAlertCount = pendingApprovalsCount + uiState.unreadProactiveCount
    val pinnedHistoryCount = remember(uiState.cardHistory) { uiState.cardHistory.count { it.pinned } }

    val activePillarAccent = pillarAccentFor(uiState.activeMasterCard)

    val deckScale by animateFloatAsState(
        targetValue = if (hasEphemeral) 0.96f else 1.0f,
        animationSpec = LiquidTokens.Motion.ephemeralPresentSpec(),
        label = "masterDeckScale"
    )
    val deckAlpha by animateFloatAsState(
        targetValue = if (hasEphemeral) 0.58f else 1.0f,
        animationSpec = LiquidTokens.Motion.ephemeralPresentSpec(),
        label = "masterDeckAlpha"
    )

    val dockReservedBottom by animateDpAsState(
        targetValue = if (!hasEphemeral && uiState.omniQueryText.isEmpty() && !uiState.isVoiceListening) {
            LiquidTokens.Layout.OmniBarHeight + 54.dp
        } else {
            LiquidTokens.Layout.OmniBarHeight + 20.dp
        },
        label = "dockReservedBottom"
    )

    val spendingPoints = remember(uiState.spendingHistory) {
        uiState.spendingHistory.map { SpendingDayPoint(dayLabel = it.dayLabel, amountMinor = it.amountMinor) }
    }

    val displayedNotice = localToastNotice ?: uiState.statusNotice

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(LiquidTokens.Colors.CanvasBackground)
    ) {
        // Dynamic Ambient OLED Aurora Glow synced to the active pillar
        AmbientAuroraBackdrop(accentColor = activePillarAccent)

        Box(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
        ) {
            // Main Spatial Canvas
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(top = 8.dp, bottom = dockReservedBottom)
                    .scale(deckScale)
                    .alpha(deckAlpha),
                verticalArrangement = Arrangement.spacedBy(9.dp)
            ) {
                // Flagship Top Header with Qelya Concept A Brand Mark & Tactile Action Triggers
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(9.dp)
                    ) {
                        QelyaBrandMark(
                            size = 28.dp,
                            isLive = uiState.isGatewayConnected || uiState.isLiveIntentLoading
                        )
                        Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                            Text(
                                text = "Qelya",
                                style = LiquidTokens.TypographyTokens.Headline,
                                color = LiquidTokens.Colors.TextPrimary
                            )
                            if (uiState.isLiveIntentLoading) {
                                Row(
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                                ) {
                                    CircularProgressIndicator(
                                        modifier = Modifier.size(9.dp),
                                        strokeWidth = 1.5.dp,
                                        color = activePillarAccent
                                    )
                                    Text(
                                        text = uiState.liveIntentStageLabel ?: "Recherche en direct…",
                                        style = LiquidTokens.TypographyTokens.MonoTelemetry,
                                        color = activePillarAccent,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis
                                    )
                                }
                            }
                        }
                    }

                    Spacer(modifier = Modifier.weight(1f))

                    ConsumerHubIconButton(
                        icon = Icons.Filled.History,
                        contentDescription = "Historique & Favoris",
                        badgeCount = pinnedHistoryCount,
                        badgeColor = LiquidTokens.Colors.PillarArgent,
                        hapticsEnabled = uiState.hapticsEnabled,
                        onClick = { showHistorySheet = true }
                    )
                    ConsumerHubIconButton(
                        icon = Icons.Filled.Apps,
                        contentDescription = "Apps Connectées",
                        badgeCount = 0,
                        hapticsEnabled = uiState.hapticsEnabled,
                        onClick = { showConnectedAppsSheet = true }
                    )
                    ConsumerHubIconButton(
                        icon = Icons.Filled.Shield,
                        contentDescription = "Autonomie IA",
                        badgeCount = autonomyAlertCount,
                        badgeColor = LiquidTokens.Colors.AccentAlert,
                        hapticsEnabled = uiState.hapticsEnabled,
                        onClick = {
                            autonomyInitialTab = 0
                            showAutonomySheet = true
                        }
                    )
                    ConsumerHubIconButton(
                        icon = Icons.Filled.Person,
                        contentDescription = "Profil & Réglages",
                        badgeCount = 0,
                        hapticsEnabled = uiState.hapticsEnabled,
                        onClick = { showAuthSheet = true }
                    )
                }

                // Confirmed Payment Toast
                AnimatedVisibility(visible = uiState.lastReceipt != null) {
                    uiState.lastReceipt?.let { receipt ->
                        SettlementToastBanner(
                            receipt = receipt,
                            onDismiss = store::dismissSettlementToast,
                            modifier = Modifier.padding(horizontal = 16.dp)
                        )
                    }
                }

                // Lightweight Consumer Notice Pill (also surfaces copy-to-clipboard toasts)
                AnimatedVisibility(visible = displayedNotice != null) {
                    displayedNotice?.let { notice ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 16.dp)
                                .clip(RoundedCornerShape(12.dp))
                                .background(LiquidTokens.Colors.CardSurfaceElevated)
                                .border(1.dp, activePillarAccent.copy(alpha = 0.45f), RoundedCornerShape(12.dp))
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween
                        ) {
                            Text(
                                text = notice,
                                style = LiquidTokens.TypographyTokens.Caption,
                                color = LiquidTokens.Colors.TextPrimary,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                modifier = Modifier.weight(1f)
                            )
                            Icon(
                                Icons.Filled.Close,
                                contentDescription = "Fermer",
                                tint = LiquidTokens.Colors.TextSecondary,
                                modifier = Modifier
                                    .size(14.dp)
                                    .clickable {
                                        localToastNotice = null
                                        store.dismissStatusNotice()
                                    }
                            )
                        }
                    }
                }

                // 4 Consumer Master Cards (Argent · Temps · Projets · Autour)
                // with Collapsible Proactive Sentinel Banner positioned right under the 4 pillar tabs
                MasterDeckPager(
                    uiState = uiState,
                    spendingSeries = spendingPoints,
                    hapticsEnabled = uiState.hapticsEnabled,
                    onSelectMasterCard = store::setActiveMasterCard,
                    onToggleSubscriptionFreeze = { subId ->
                        scope.launch { store.toggleSubscriptionFreeze(subId) }
                    },
                    onUpdateSubscriptionCap = { subId, capMinor ->
                        scope.launch { store.updateSubscriptionCap(subId, capMinor) }
                    },
                    onOpenQuickPay = { showQuickPaySheet = true },
                    onOpenVirtualCard = { showVirtualCardSheet = true },
                    onCardCopiedNotice = { msg -> localToastNotice = msg },
                    onSelectTransaction = { tx -> selectedReceiptTx = tx },
                    onAddTimelineEvent = { title, timeLabel, location ->
                        scope.launch { store.addTimelineEvent(title, timeLabel, location) }
                    },
                    onSendDelaySms = {
                        scope.launch { store.sendDelaySmsToContact("Camille") }
                    },
                    onToggleProjectCompletion = { prjId ->
                        scope.launch { store.toggleExecutionMicroAction(prjId) }
                    },
                    onAddProject = { title, cat, action, due ->
                        scope.launch { store.addExecutionProject(title, cat, action, due) }
                    },
                    onQuickIntent = { intent ->
                        scope.launch { store.submitTelegraphicIntent(intent) }
                    },
                    sentinelBanner = {
                        ProactivePulseStrip(
                            pulses = uiState.proactivePulses,
                            onAct = { pulseId -> scope.launch { store.actOnProactivePulse(pulseId) } },
                            onSnooze = { pulseId -> scope.launch { store.snoozeProactivePulse(pulseId) } },
                            onDismiss = { pulseId -> scope.launch { store.dismissProactivePulse(pulseId) } }
                        )
                    },
                    modifier = Modifier.weight(1f)
                )
            }

            // Floating Ephemeral Card Stack (21 Atomic Primitives + Pin + Native Share + Voice)
            val activeHistoryEntry = activeEphemeralCard?.let { active ->
                uiState.cardHistory.firstOrNull { it.cardId == active.cardId }
            }
            EphemeralCardStack(
                card = activeEphemeralCard,
                isPinned = activeHistoryEntry?.pinned == true,
                quizBestScore = uiState.quizHighScore.coerceAtLeast(uiState.quizBestStreak),
                onDismiss = store::dismissTopEphemeralCard,
                onTogglePin = { card ->
                    val entry = uiState.cardHistory.firstOrNull { it.cardId == card.cardId }
                    if (entry != null) {
                        store.togglePinHistoryCard(entry.id)
                        localToastNotice = if (entry.pinned) "Carte retirée des favoris" else "Carte épinglée dans vos favoris"
                    }
                },
                exportShareBody = store::exportCardShareText,
                onSelectQuizCategory = { category ->
                    scope.launch { store.launchQuizCategory(category) }
                },
                onQuizCompleted = { score, total, bestStreak ->
                    store.recordQuizResult(score, total, bestStreak)
                },
                onSelectOption = store::selectOption,
                onSelectTimeSlot = store::selectTimeSlot,
                onAdjustSplit = { cardId, nodeId, participantId, newShare ->
                    scope.launch { store.updateSplitParticipant(cardId, nodeId, participantId, newShare) }
                },
                onToggleSubscriptionFreeze = { subId ->
                    scope.launch { store.toggleSubscriptionFreeze(subId) }
                },
                onToggleProjectCompletion = { prjId ->
                    scope.launch { store.toggleExecutionMicroAction(prjId) }
                },
                onResolvePermission = { reqId, decision ->
                    scope.launch { store.resolvePermission(reqId, decision) }
                },
                onAuthorizePayment = { trigger ->
                    store.authorizeAndSettlePayment(trigger)
                },
                onVoiceMutate = { transcript ->
                    scope.launch { store.triggerVoiceMutation(transcript) }
                },
                onActionIntent = { intent ->
                    scope.launch { store.submitTelegraphicIntent(intent) }
                }
            )

            // Bottom Thumb-Zone Omni-Input Bar with Quick Action Chip Strip & French Speech Recognition
            OmniInputBar(
                queryText = uiState.omniQueryText,
                isVisionHolding = uiState.isVisionHolding,
                isVoiceHolding = uiState.isVoiceHolding || uiState.isVoiceListening,
                hasActiveEphemeralCard = hasEphemeral,
                hapticsEnabled = uiState.hapticsEnabled,
                onQueryChange = store::updateOmniQueryText,
                onSubmitQuery = {
                    val query = uiState.omniQueryText
                    scope.launch { store.submitTelegraphicIntent(query) }
                },
                onQuickIntent = { quickQuery ->
                    scope.launch { store.submitTelegraphicIntent(quickQuery) }
                },
                onOpenRoutines = {
                    autonomyInitialTab = 1
                    showAutonomySheet = true
                },
                onOpenHistory = { showHistorySheet = true },
                onOpenVisionViewfinder = { store.setVisionViewfinderOpen(true) },
                onVoiceHoldChanged = { listening ->
                    store.setVoiceListening(listening)
                    store.setVoiceHolding(listening)
                },
                onVoiceTranscript = { spoken ->
                    scope.launch {
                        if (hasEphemeral) {
                            store.triggerVoiceMutation(spoken)
                        } else {
                            store.submitTelegraphicIntent(spoken)
                        }
                    }
                },
                onVoiceReleaseMutate = {
                    val transcript = if (hasEphemeral) "partager équitablement" else "météo paris"
                    scope.launch { store.triggerVoiceMutation(transcript) }
                },
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 10.dp)
            )

            // Full-Screen CameraX Vision Viewfinder (L'Œil)
            AnimatedVisibility(visible = uiState.isVisionViewfinderOpen) {
                VisionViewfinderOverlay(
                    onDismiss = { store.setVisionViewfinderOpen(false) },
                    onCaptureScene = { sceneId, ocrHint ->
                        scope.launch { store.triggerVisionCapture(sceneId, ocrHint) }
                    }
                )
            }
        }

        // First-Launch 3-Slide OLED Onboarding Overlay (skippable, replayable from Profile/Settings)
        AnimatedVisibility(
            visible = !uiState.onboardingCompleted || replayOnboarding,
            enter = fadeIn(),
            exit = fadeOut()
        ) {
            QelyaOnboardingOverlay(
                onFinish = {
                    if (uiState.hapticsEnabled) {
                        haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    }
                    replayOnboarding = false
                    store.setOnboardingCompleted(true)
                }
            )
        }
    }

    // Consumer Modal Bottom Sheets
    if (showQuickPaySheet) {
        QuickPayBottomSheet(
            contacts = uiState.vaultState.quickPayContacts,
            userDisplayName = uiState.authProfile.displayName,
            onDismiss = { showQuickPaySheet = false },
            onPrepareSend = { recipient, amountMinor, note ->
                scope.launch { store.launchP2pTransfer(recipient, amountMinor, note) }
            }
        )
    }

    if (showVirtualCardSheet) {
        VirtualCardModalSheet(
            card = uiState.vaultState.primaryVirtualCard,
            onDismiss = { showVirtualCardSheet = false },
            onToggleFreeze = { scope.launch { store.togglePrimaryCardFreeze() } },
            onGenerateSingleUse = { scope.launch { store.generateSingleUseCard() } }
        )
    }

    selectedReceiptTx?.let { tx ->
        DigitalReceiptBottomSheet(
            transaction = tx,
            onDismiss = { selectedReceiptTx = null }
        )
    }

    if (showConnectedAppsSheet) {
        ConnectedAppsBottomSheet(
            apps = uiState.connectedApps,
            onDismiss = { showConnectedAppsSheet = false },
            onToggleApp = { serverId -> scope.launch { store.toggleConnectedApp(serverId) } },
            onTestAppInCard = { serverId -> scope.launch { store.testConnectedApp(serverId) } },
            onRegisterApp = { name, url, cat -> scope.launch { store.registerConnectedApp(name, url, cat) } }
        )
    }

    if (showAutonomySheet) {
        AutonomyCenterBottomSheet(
            policy = uiState.autonomyPolicy,
            routines = uiState.proactiveRoutines,
            pendingPermissions = uiState.pendingPermissions,
            auditLog = uiState.auditLog,
            initialTab = autonomyInitialTab,
            onDismiss = { showAutonomySheet = false },
            onUpdateGlobalLevel = { lvl -> scope.launch { store.updateGlobalAutonomy(lvl) } },
            onUpdateDomainLevel = { domain, lvl -> scope.launch { store.updateDomainAutonomy(domain, lvl) } },
            onToggleRoutine = { rtId -> scope.launch { store.toggleProactiveRoutine(rtId) } },
            onResolvePermission = { reqId, decision -> scope.launch { store.resolvePermission(reqId, decision) } },
            onUndoAudit = { entryId -> scope.launch { store.undoAuditEntry(entryId) } }
        )
    }

    if (showAuthSheet) {
        AuthPasskeyBottomSheet(
            profile = uiState.authProfile,
            isGatewayConnected = uiState.isGatewayConnected,
            currentGatewayUrl = currentGatewayUrl.ifBlank { uiState.savedGatewayUrl },
            hapticsEnabled = uiState.hapticsEnabled,
            onToggleHaptics = store::setHapticsEnabled,
            onReplayOnboarding = { replayOnboarding = true },
            onConnectRemoteGateway = onConnectRemoteGateway,
            onDismiss = { showAuthSheet = false },
            onSelectRegion = { region -> scope.launch { store.updateSovereignRegion(region) } },
            onRegisterPasskey = { deviceName, credId -> scope.launch { store.registerPasskey(deviceName, credId) } },
            onRevokeSession = { sessionId -> scope.launch { store.revokeDeviceSession(sessionId) } }
        )
    }

    if (showHistorySheet) {
        val nowMs = System.currentTimeMillis()
        val historyUiItems = remember(uiState.cardHistory, nowMs) {
            uiState.cardHistory.map { entry ->
                HistoryCardUiItem(
                    id = entry.id,
                    title = entry.title,
                    subtitle = entry.subtitle,
                    query = entry.query,
                    sourceLabel = entry.sourceLabel,
                    timestampLabel = formatRelativeTimeFr(entry.timestampEpochMs, nowMs),
                    pinned = entry.pinned
                )
            }
        }
        CardHistoryBottomSheet(
            entries = historyUiItems,
            onDismiss = { showHistorySheet = false },
            onReopenEntry = { item ->
                scope.launch { store.reopenHistoryEntry(item.id) }
            },
            onTogglePin = { entryId ->
                store.togglePinHistoryCard(entryId)
            }
        )
    }
}

private fun formatRelativeTimeFr(epochMs: Long, nowMs: Long): String {
    val diffSec = ((nowMs - epochMs) / 1_000L).coerceAtLeast(0L)
    return when {
        diffSec < 60L -> "À l'instant"
        diffSec < 3_600L -> "Il y a ${diffSec / 60L} min"
        diffSec < 86_400L -> "Il y a ${diffSec / 3_600L} h"
        else -> "Il y a ${diffSec / 86_400L} j"
    }
}

@Composable
private fun ConsumerHubIconButton(
    icon: ImageVector,
    contentDescription: String,
    badgeCount: Int,
    badgeColor: Color = LiquidTokens.Colors.AccentAlert,
    hapticsEnabled: Boolean = true,
    onClick: () -> Unit
) {
    val haptic = LocalHapticFeedback.current
    Box(
        modifier = Modifier
            .size(36.dp)
            .clip(CircleShape)
            .background(LiquidTokens.Colors.CardSurface.copy(alpha = 0.92f))
            .border(
                width = 1.dp,
                color = if (badgeCount > 0) badgeColor.copy(alpha = 0.55f) else LiquidTokens.Colors.CardBorder,
                shape = CircleShape
            )
            .clickable {
                if (hapticsEnabled) {
                    haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                }
                onClick()
            },
        contentAlignment = Alignment.Center
    ) {
        Icon(
            imageVector = icon,
            contentDescription = contentDescription,
            tint = LiquidTokens.Colors.TextPrimary,
            modifier = Modifier.size(18.dp)
        )
        if (badgeCount > 0) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(4.dp)
                    .size(9.dp)
                    .clip(CircleShape)
                    .background(badgeColor)
                    .border(1.dp, LiquidTokens.Colors.CanvasBackground, CircleShape)
            )
        }
    }
}

@Composable
private fun SettlementToastBanner(
    receipt: PaymentSettlementReceipt,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier
) {
    val shape = RoundedCornerShape(14.dp)
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(LiquidTokens.Colors.CardSurface)
            .border(1.dp, LiquidTokens.Colors.AccentFinance.copy(alpha = 0.6f), shape)
            .padding(horizontal = 12.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Icon(
            Icons.Filled.VerifiedUser,
            contentDescription = null,
            tint = LiquidTokens.Colors.AccentFinance,
            modifier = Modifier.size(18.dp)
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = "Payé ${LiquidCurrency.format(receipt.amountMinor, receipt.currency)} · ${receipt.merchantName}",
                style = LiquidTokens.TypographyTokens.Caption,
                color = LiquidTokens.Colors.TextPrimary,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
            Text(
                text = "Reçu ${receipt.receiptId} enregistré dans Argent",
                style = LiquidTokens.TypographyTokens.Caption,
                color = LiquidTokens.Colors.AccentFinance
            )
        }
        Icon(
            Icons.Filled.Close,
            contentDescription = "Fermer",
            tint = LiquidTokens.Colors.TextSecondary,
            modifier = Modifier
                .size(16.dp)
                .clickable(onClick = onDismiss)
        )
    }
}
