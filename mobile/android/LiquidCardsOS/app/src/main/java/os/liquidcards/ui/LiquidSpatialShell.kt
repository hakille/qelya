package os.liquidcards.ui

import android.content.Intent
import android.os.Bundle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import os.liquidcards.components.SpendingDayPoint
import os.liquidcards.core.ActiveSurface
import os.liquidcards.core.EphemeralCard
import os.liquidcards.core.LiquidCoreStore
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.LiquidGatewayClient
import os.liquidcards.core.PaymentSettlementReceipt
import os.liquidcards.core.PrimitiveNode
import os.liquidcards.core.QelyaLocalStore
import os.liquidcards.core.RecentTransaction
import os.liquidcards.design.AmbientAuroraBackdrop
import os.liquidcards.design.LiquidCardsTheme
import os.liquidcards.design.LiquidTokens
import os.liquidcards.design.QelyaBrandMark
import os.liquidcards.design.QelyaLivingOrb
import os.liquidcards.design.SemanticTone
import os.liquidcards.security.StrongBoxSigner

/**
 * Host [FragmentActivity] supporting BiometricPrompt, CameraX Vision,
 * French Speech Recognition, Persistent Local Vault, and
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
                    "argent" -> store.openSurface(ActiveSurface.Bank)
                    "temps" -> store.openSurface(ActiveSurface.Timeline)
                    "projets" -> store.openSurface(ActiveSurface.Projects)
                    "autour" -> store.openSurface(ActiveSurface.Nearby)
                    "timer", "minuteur" -> store.openSurface(ActiveSurface.Timer())
                    "markets", "marches" -> store.openSurface(ActiveSurface.Markets)
                    "notes" -> store.openSurface(ActiveSurface.Notes)
                    "omni" -> store.clearSurface()
                }
                initialDeepLinkHost = null
            }

            LiquidCardsTheme {
                LiquidSpatialShell(store = store)
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        initialDeepLinkHost = intent.data?.host
    }
}

/**
 * Root Flagship Zero-Chrome Pure Intent Canvas for Qelya v0.7.0 (Android Jetpack Compose).
 *
 * - Default state (`ActiveSurface.Empty`): serene obsidian Living Void featuring the
 *   procedural [QelyaLivingOrb] and a single understated French whisper line — zero cards,
 *   zero tabs, zero top-right hub icons, zero bottom chips, zero onboarding modals.
 * - Materialized state (`Bank`, `Timeline`, `Projects`, `Nearby`, `Timer`, `Markets`, `Notes`, `Generated`):
 *   fluid spring scale/fade transition directly into the generous center canvas with a subtle
 *   prompt echo pill and whisper-quiet top-right `←` / `✕` dissolution controls.
 * - Floating obsidian glass [OmniInputBar] capsule at bottom with L'Œil camera trigger,
 *   `"Dis Qelya…"` input, and French Voice Mic morphing smoothly into Emerald Send (`↑`).
 */
@Composable
fun LiquidSpatialShell(
    store: LiquidCoreStore,
    modifier: Modifier = Modifier
) {
    val uiState by store.state.collectAsStateWithLifecycle()
    val scope = rememberCoroutineScope()
    val haptic = LocalHapticFeedback.current

    var showQuickPaySheet by remember { mutableStateOf(false) }
    var showVirtualCardSheet by remember { mutableStateOf(false) }
    var selectedReceiptTx by remember { mutableStateOf<RecentTransaction?>(null) }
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

    val activeSurface = uiState.activeSurface
    val isCalmVoid = activeSurface is ActiveSurface.Empty
    val isListening = uiState.isVoiceListening || uiState.isVoiceHolding
    val surfaceAccent = surfaceAccentFor(activeSurface)
    val secondaryAuroraAccent = secondaryAuroraAccentFor(activeSurface)

    // System back button gracefully steps back through materialized surfaces before exiting
    BackHandler(enabled = !isCalmVoid) {
        if (uiState.surfaceHistory.isNotEmpty()) {
            store.navigateBackSurface()
        } else {
            store.clearSurface()
        }
    }

    // Shared French speech recognition launcher for both the Living Orb and bottom Mic button
    val launchFrenchVoice = rememberFrenchVoiceLauncher(
        hapticsEnabled = uiState.hapticsEnabled,
        onListeningChanged = { listening ->
            store.setVoiceListening(listening)
            store.setVoiceHolding(listening)
        },
        onTranscript = { spoken ->
            scope.launch { store.submitIntent(spoken) }
        },
        onUnavailableFallback = {
            localToastNotice = "Dictée vocale indisponible — écrivez votre demande"
        }
    )

    val spendingPoints = remember(uiState.spendingHistory) {
        uiState.spendingHistory.map { SpendingDayPoint(dayLabel = it.dayLabel, amountMinor = it.amountMinor) }
    }

    val displayedNotice = localToastNotice ?: uiState.statusNotice

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(LiquidTokens.Colors.CanvasBackgroundDeep)
    ) {
        // Adaptive Ambient OLED Aurora Background
        AmbientAuroraBackdrop(
            accentColor = surfaceAccent,
            isCalmVoid = isCalmVoid,
            secondaryAccentColor = secondaryAuroraAccent
        )

        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .imePadding()
        ) {
            // 1. Serene Minimalist Top Bar (Generous Vertical Breathing Room)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 10.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    QelyaBrandMark(
                        size = 26.dp,
                        isLive = uiState.isGatewayConnected || uiState.isLiveIntentLoading,
                        animateShimmer = true
                    )
                    Text(
                        text = "Qelya",
                        style = LiquidTokens.TypographyTokens.Headline.copy(
                            fontSize = 17.sp,
                            fontWeight = FontWeight.SemiBold,
                            letterSpacing = 0.2.sp
                        ),
                        color = LiquidTokens.Colors.TextPrimary
                    )
                }

                Spacer(modifier = Modifier.weight(1f))

                // Right side: COMPLETELY EMPTY in Living Void; fades in subtle ← / ✕ only when materialized
                AnimatedVisibility(
                    visible = !isCalmVoid,
                    enter = fadeIn(tween(240)) + scaleIn(initialScale = 0.88f, animationSpec = tween(240)),
                    exit = fadeOut(tween(180)) + scaleOut(targetScale = 0.88f, animationSpec = tween(180))
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        if (uiState.surfaceHistory.isNotEmpty()) {
                            WhisperHeaderPillButton(
                                icon = Icons.AutoMirrored.Filled.ArrowBack,
                                contentDescription = "Vue précédente",
                                hapticsEnabled = uiState.hapticsEnabled,
                                onClick = store::navigateBackSurface
                            )
                        }
                        WhisperHeaderPillButton(
                            icon = Icons.Filled.Close,
                            contentDescription = "Fermer",
                            hapticsEnabled = uiState.hapticsEnabled,
                            onClick = store::clearSurface
                        )
                    }
                }
            }

            // Confirmed Payment Toast (appears only right after biometric payment confirmation)
            AnimatedVisibility(visible = uiState.lastReceipt != null) {
                uiState.lastReceipt?.let { receipt ->
                    SettlementToastBanner(
                        receipt = receipt,
                        onDismiss = store::dismissSettlementToast,
                        modifier = Modifier.padding(horizontal = 18.dp, vertical = 4.dp)
                    )
                }
            }

            // Lightweight transient feedback pill (e.g., PAN copied or mic unavailable)
            AnimatedVisibility(visible = displayedNotice != null) {
                displayedNotice?.let { notice ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 18.dp, vertical = 4.dp)
                            .clip(RoundedCornerShape(14.dp))
                            .background(LiquidTokens.Colors.CardSurfaceElevated.copy(alpha = 0.90f))
                            .border(1.dp, surfaceAccent.copy(alpha = 0.35f), RoundedCornerShape(14.dp))
                            .padding(horizontal = 14.dp, vertical = 9.dp),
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

            // 2. Generous Center Canvas (Fluid Spring + Scale/Fade Surface Materialization)
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
            ) {
                AnimatedContent(
                    targetState = activeSurface,
                    transitionSpec = {
                        val enterSpec = spring<Float>(
                            dampingRatio = 0.86f,
                            stiffness = Spring.StiffnessMediumLow
                        )
                        (fadeIn(tween(300)) + scaleIn(initialScale = 0.95f, animationSpec = enterSpec)) togetherWith
                            (fadeOut(tween(200)) + scaleOut(targetScale = 0.96f, animationSpec = tween(200)))
                    },
                    contentKey = { surface ->
                        when (surface) {
                            ActiveSurface.Empty -> "empty"
                            ActiveSurface.Bank -> "bank"
                            ActiveSurface.Timeline -> "timeline"
                            ActiveSurface.Projects -> "projects"
                            ActiveSurface.Nearby -> "nearby"
                            is ActiveSurface.Timer -> "timer"
                            ActiveSurface.Markets -> "markets"
                            ActiveSurface.Notes -> "notes"
                            is ActiveSurface.Generated -> "generated_${surface.card.cardId}"
                        }
                    },
                    label = "activeSurfaceCanvas",
                    modifier = Modifier.fillMaxSize()
                ) { surface ->
                    when (surface) {
                        ActiveSurface.Empty -> {
                            LivingVoidPresence(
                                isListening = isListening,
                                isLoading = uiState.isLiveIntentLoading,
                                loadingLabel = uiState.liveIntentStageLabel,
                                hapticsEnabled = uiState.hapticsEnabled,
                                onOrbClick = launchFrenchVoice
                            )
                        }

                        ActiveSurface.Bank,
                        ActiveSurface.Timeline,
                        ActiveSurface.Projects,
                        ActiveSurface.Nearby,
                        is ActiveSurface.Timer,
                        ActiveSurface.Markets,
                        ActiveSurface.Notes,
                        is ActiveSurface.Generated -> {
                            Column(
                                modifier = Modifier
                                    .fillMaxSize()
                                    .padding(horizontal = 16.dp, vertical = 4.dp),
                                verticalArrangement = Arrangement.spacedBy(10.dp)
                            ) {
                                // Subtle Intent Echo Pill connecting the user's request to the materialized view
                                uiState.lastUserPrompt?.takeIf { it.isNotBlank() }?.let { prompt ->
                                    IntentEchoPill(
                                        prompt = prompt,
                                        accentColor = surfaceAccent
                                    )
                                }

                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxWidth()
                                ) {
                                    when (surface) {
                                        ActiveSurface.Bank -> ArgentMasterCard(
                                            vault = uiState.vaultState,
                                            spendingSeries = spendingPoints,
                                            onToggleFreeze = { subId ->
                                                scope.launch { store.toggleSubscriptionFreeze(subId) }
                                            },
                                            onUpdateCap = { subId, capMinor ->
                                                scope.launch { store.updateSubscriptionCap(subId, capMinor) }
                                            },
                                            onOpenQuickPay = { showQuickPaySheet = true },
                                            onOpenVirtualCard = { showVirtualCardSheet = true },
                                            onCardCopiedNotice = { msg -> localToastNotice = msg },
                                            onSplitBill = {
                                                scope.launch { store.submitIntent("partager addition") }
                                            },
                                            onSelectTransaction = { tx -> selectedReceiptTx = tx }
                                        )

                                        ActiveSurface.Timeline -> TempsMasterCard(
                                            timeline = uiState.timelineState,
                                            onTriggerIntent = { intent ->
                                                scope.launch { store.submitIntent(intent) }
                                            },
                                            onSendDelaySms = {
                                                scope.launch { store.sendDelaySmsToContact("Camille") }
                                            },
                                            onAddEvent = { title, timeLabel, location ->
                                                scope.launch { store.addTimelineEvent(title, timeLabel, location) }
                                            }
                                        )

                                        ActiveSurface.Projects -> ProjetsMasterCard(
                                            projects = uiState.executionProjects,
                                            onToggleProject = { prjId ->
                                                scope.launch { store.toggleExecutionMicroAction(prjId) }
                                            },
                                            onAddProject = { title, cat, action, due ->
                                                scope.launch { store.addExecutionProject(title, cat, action, due) }
                                            }
                                        )

                                        ActiveSurface.Nearby -> AutourMasterCard(
                                            radar = uiState.spatialRadar,
                                            onLaunchIntent = { intent ->
                                                scope.launch { store.submitIntent(intent) }
                                            }
                                        )

                                        is ActiveSurface.Timer -> TimerSurfaceView(
                                            timer = uiState.timerState,
                                            hapticsEnabled = uiState.hapticsEnabled,
                                            onToggleRun = store::startOrPauseTimer,
                                            onReset = store::resetTimer,
                                            onAddSeconds = store::addTimerSeconds,
                                            onSelectPreset = store::selectTimerPreset,
                                            onStartStopwatch = { store.startStopwatch() }
                                        )

                                        ActiveSurface.Markets -> MarketsSurfaceView(
                                            assets = uiState.marketAssets,
                                            currency = uiState.marketsCurrency,
                                            isLoading = uiState.isMarketsLoading,
                                            lastUpdatedLabel = uiState.marketsLastUpdatedLabel,
                                            hapticsEnabled = uiState.hapticsEnabled,
                                            onSelectCurrency = store::setMarketsCurrency,
                                            onRefresh = {
                                                scope.launch { store.refreshMarkets(forceRefresh = true) }
                                            }
                                        )

                                        ActiveSurface.Notes -> NotesSurfaceView(
                                            notes = uiState.notes,
                                            hapticsEnabled = uiState.hapticsEnabled,
                                            onAddNote = store::addNote,
                                            onToggleDone = store::toggleNoteDone,
                                            onTogglePin = store::toggleNotePin,
                                            onDeleteNote = store::deleteNote
                                        )

                                        is ActiveSurface.Generated -> MaterializedGeneratedSurface(
                                            card = surface.card,
                                            quizBestScore = uiState.quizHighScore.coerceAtLeast(uiState.quizBestStreak),
                                            onDismiss = {
                                                if (uiState.surfaceHistory.isNotEmpty()) {
                                                    store.navigateBackSurface()
                                                } else {
                                                    store.clearSurface()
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
                                                scope.launch { store.submitIntent(intent) }
                                            }
                                        )

                                        ActiveSurface.Empty -> Unit
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 3. Bottom Floating Obsidian Glass Input Dock (Generous Space, ZERO Suggestion Chips!)
            OmniInputBar(
                queryText = uiState.omniQueryText,
                isVisionActive = uiState.isVisionHolding || uiState.isVisionViewfinderOpen,
                isVoiceListening = isListening,
                hapticsEnabled = uiState.hapticsEnabled,
                onQueryChange = store::updateOmniQueryText,
                onSubmitQuery = {
                    val query = uiState.omniQueryText.trim()
                    if (query.isNotEmpty()) {
                        if (uiState.hapticsEnabled) {
                            haptic.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                        }
                        scope.launch { store.submitIntent(query) }
                    }
                },
                onOpenVisionViewfinder = { store.setVisionViewfinderOpen(true) },
                onMicClick = launchFrenchVoice,
                modifier = Modifier.padding(top = 12.dp, bottom = 14.dp)
            )
        }

        // Full-Screen CameraX Vision Viewfinder (L'Œil)
        AnimatedVisibility(
            visible = uiState.isVisionViewfinderOpen,
            enter = fadeIn(tween(220)),
            exit = fadeOut(tween(180))
        ) {
            VisionViewfinderOverlay(
                onDismiss = { store.setVisionViewfinderOpen(false) },
                onCaptureScene = { sceneId, ocrHint ->
                    scope.launch { store.triggerVisionCapture(sceneId, ocrHint) }
                }
            )
        }
    }

    // Bank Contextual Sub-Sheets (only open when user taps Envoyer / Carte / Transaction inside ActiveSurface.Bank)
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
}

/**
 * The Living Void — centered procedural [QelyaLivingOrb] + single understated French whisper line
 * (morphing smoothly into a live stage caption while fetching live internet data).
 * Zero cards, zero widgets, zero chips, zero clutter.
 */
@Composable
private fun LivingVoidPresence(
    isListening: Boolean,
    isLoading: Boolean,
    loadingLabel: String?,
    hapticsEnabled: Boolean,
    onOrbClick: () -> Unit
) {
    val whisperLine = when {
        isListening -> "Je vous écoute…"
        isLoading -> loadingLabel?.takeIf { it.isNotBlank() } ?: "Création de l'interface…"
        else -> "Parlez ou écrivez pour afficher votre espace"
    }

    val stagePulseTransition = rememberInfiniteTransition(label = "voidStagePulse")
    val stageDotAlpha by stagePulseTransition.animateFloat(
        initialValue = 0.35f,
        targetValue = 1.0f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 820, easing = FastOutSlowInEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "voidStageDotAlpha"
    )

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 28.dp),
        contentAlignment = Alignment.Center
    ) {
        val responsiveOrbSize = minOf(maxWidth * 0.68f, maxHeight * 0.52f, 232.dp).coerceAtLeast(168.dp)
        val isCompactHeight = maxHeight < 420.dp

        Column(
            modifier = Modifier.fillMaxWidth(),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            QelyaLivingOrb(
                isListening = isListening,
                isLoading = isLoading,
                hapticsEnabled = hapticsEnabled,
                onClick = onOrbClick,
                size = responsiveOrbSize
            )

            Spacer(modifier = Modifier.height(if (isCompactHeight) 18.dp else 28.dp))

            AnimatedContent(
                targetState = Triple(whisperLine, isLoading, isListening),
                transitionSpec = {
                    fadeIn(tween(260)) togetherWith fadeOut(tween(180))
                },
                label = "livingVoidWhisper"
            ) { (text, loading, listening) ->
                if (loading) {
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(Color(0xB811192B))
                            .border(1.dp, LiquidTokens.Colors.OrbCyan.copy(alpha = 0.36f), CircleShape)
                            .padding(horizontal = 14.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Box(
                            modifier = Modifier
                                .size(7.dp)
                                .clip(CircleShape)
                                .background(LiquidTokens.Colors.OrbCyan.copy(alpha = stageDotAlpha))
                        )
                        Text(
                            text = text,
                            style = LiquidTokens.TypographyTokens.Body.copy(
                                fontSize = 14.sp,
                                lineHeight = 20.sp,
                                fontWeight = FontWeight.Medium
                            ),
                            color = LiquidTokens.Colors.OrbCyan,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                } else {
                    Text(
                        text = text,
                        style = LiquidTokens.TypographyTokens.Body.copy(
                            fontSize = 15.sp,
                            lineHeight = 22.sp,
                            fontWeight = FontWeight.Medium
                        ),
                        color = if (listening) LiquidTokens.Colors.OrbCyan else LiquidTokens.Colors.TextWhisper,
                        textAlign = TextAlign.Center
                    )
                }
            }
        }
    }
}

@Composable
private fun IntentEchoPill(
    prompt: String,
    accentColor: Color
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.Center
    ) {
        Box(
            modifier = Modifier
                .clip(CircleShape)
                .background(Color(0xB811192B))
                .border(1.dp, accentColor.copy(alpha = 0.24f), CircleShape)
                .padding(horizontal = 13.dp, vertical = 5.dp)
        ) {
            Text(
                text = "« $prompt »",
                style = LiquidTokens.TypographyTokens.Caption.copy(fontSize = 12.sp),
                color = LiquidTokens.Colors.TextWhisper,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

@Composable
private fun WhisperHeaderPillButton(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    contentDescription: String,
    hapticsEnabled: Boolean,
    onClick: () -> Unit
) {
    val haptic = LocalHapticFeedback.current
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(CircleShape)
            .background(Color(0x99141C2E))
            .border(1.dp, Color(0xFF283652).copy(alpha = 0.65f), CircleShape)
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
            tint = LiquidTokens.Colors.TextWhisper,
            modifier = Modifier.size(16.dp)
        )
    }
}

private fun surfaceAccentFor(surface: ActiveSurface): Color = when (surface) {
    ActiveSurface.Empty -> LiquidTokens.Colors.OrbSapphire
    ActiveSurface.Bank -> LiquidTokens.Colors.PillarArgent
    ActiveSurface.Timeline -> LiquidTokens.Colors.PillarTemps
    ActiveSurface.Projects -> LiquidTokens.Colors.PillarProjets
    ActiveSurface.Nearby -> LiquidTokens.Colors.PillarAutour
    is ActiveSurface.Timer -> LiquidTokens.Colors.PillarTemps
    ActiveSurface.Markets -> LiquidTokens.Colors.PillarArgent
    ActiveSurface.Notes -> LiquidTokens.Colors.PillarProjets
    is ActiveSurface.Generated -> generatedAccentFor(surface.card)
}

private fun secondaryAuroraAccentFor(surface: ActiveSurface): Color = when (surface) {
    ActiveSurface.Markets -> LiquidTokens.Colors.MarketGold
    ActiveSurface.Notes -> LiquidTokens.Colors.NotesIndigo
    is ActiveSurface.Timer -> LiquidTokens.Colors.AccentFinance
    else -> LiquidTokens.Colors.OrbSapphire
}

private fun generatedAccentFor(card: EphemeralCard): Color {
    val hasWeather = card.nodes.any { it is PrimitiveNode.WeatherWidget }
    val hasQuiz = card.nodes.any { it is PrimitiveNode.QuizCard }
    val hasPay = card.nodes.any { it is PrimitiveNode.VerifiedPayTrigger }
    return when {
        hasWeather -> LiquidTokens.Colors.PillarTemps
        hasQuiz -> LiquidTokens.Colors.PillarProjets
        hasPay || card.tone == SemanticTone.FINANCE -> LiquidTokens.Colors.PillarArgent
        card.tone == SemanticTone.ALERT -> LiquidTokens.Colors.PillarAutour
        else -> LiquidTokens.Colors.AccentAction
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
                text = "Reçu ${receipt.receiptId} enregistré dans votre compte",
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
