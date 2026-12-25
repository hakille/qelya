package os.liquidcards.ui

import android.content.Intent
import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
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
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Shield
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import os.liquidcards.core.LiquidCoreStore
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.LiquidGatewayClient
import os.liquidcards.core.MasterCardKind
import os.liquidcards.core.PaymentSettlementReceipt
import os.liquidcards.core.PermissionStatus
import os.liquidcards.core.RecentTransaction
import os.liquidcards.design.LiquidCardsTheme
import os.liquidcards.design.LiquidTokens
import os.liquidcards.security.StrongBoxSigner

/**
 * Host [FragmentActivity] supporting BiometricPrompt, CredentialManager Passkeys,
 * CameraX Vision, and Jetpack Glance Home Screen Widget deep links (`liquidcards://`).
 */
class LiquidMainActivity : FragmentActivity() {
    private var initialDeepLinkHost by mutableStateOf<String?>(null)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        initialDeepLinkHost = intent?.data?.host

        setContent {
            val gatewayClient = remember { LiquidGatewayClient(gatewayWsUrl = "") }
            val store = remember {
                LiquidCoreStore(
                    bridge = gatewayClient,
                    signer = StrongBoxSigner(activityProvider = { this })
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
                    "omni" -> store.updateOmniQueryText("météo paris")
                }
                initialDeepLinkHost = null
            }

            LiquidCardsTheme {
                LiquidSpatialShell(
                    store = store,
                    currentGatewayUrl = gatewayClient.currentGatewayUrl.collectAsStateWithLifecycle().value,
                    onConnectRemoteGateway = { url -> gatewayClient.connectTo(url) }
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
 * Root Consumer Spatial Shell for Qelya (Android Jetpack Compose).
 *
 * Strict OLED Minimalism (`#0A0F1D`, `#151D2F`, `#1B253B`, `#26324D`):
 * - Clean top consumer header with Apps Connectées, Autonomie IA, and Compte & Passkeys hubs
 * - Ambient [ProactivePulseStrip] above the 4 flagship Master Cards (`Argent`, `Temps`, `Projets`, `Autour`)
 * - Floating [EphemeralCardStack] supporting all 21 Atomic Primitives + Voice Mutation
 * - Bottom thumb-zone [OmniInputBar] + full-screen [VisionViewfinderOverlay]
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

    var showQuickPaySheet by remember { mutableStateOf(false) }
    var showVirtualCardSheet by remember { mutableStateOf(false) }
    var selectedReceiptTx by remember { mutableStateOf<RecentTransaction?>(null) }
    var showConnectedAppsSheet by remember { mutableStateOf(false) }
    var showAutonomySheet by remember { mutableStateOf(false) }
    var showAuthSheet by remember { mutableStateOf(false) }

    LaunchedEffect(store) {
        store.hydrateFromCore()
    }

    LaunchedEffect(uiState.statusNotice) {
        if (uiState.statusNotice != null) {
            delay(2_800L)
            store.dismissStatusNotice()
        }
    }

    val hasEphemeral = uiState.ephemeralStack.isNotEmpty()
    val pendingApprovalsCount = uiState.pendingPermissions.count { it.status == PermissionStatus.PENDING }

    val deckScale by animateFloatAsState(
        targetValue = if (hasEphemeral) 0.96f else 1.0f,
        animationSpec = LiquidTokens.Motion.ephemeralPresentSpec(),
        label = "masterDeckScale"
    )
    val deckAlpha by animateFloatAsState(
        targetValue = if (hasEphemeral) 0.62f else 1.0f,
        animationSpec = LiquidTokens.Motion.ephemeralPresentSpec(),
        label = "masterDeckAlpha"
    )

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(LiquidTokens.Colors.CanvasBackground)
            .statusBarsPadding()
            .navigationBarsPadding()
    ) {
        // Main Spatial Canvas
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(top = 8.dp, bottom = LiquidTokens.Layout.OmniBarHeight + 18.dp)
                .scale(deckScale)
                .alpha(deckAlpha),
            verticalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            // Minimal Consumer Header + Hub Triggers (Apps Connectées, Autonomie IA, Compte & Passkeys)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(9.dp)
                            .clip(CircleShape)
                            .background(
                                if (uiState.isGatewayConnected) LiquidTokens.Colors.AccentFinance
                                else LiquidTokens.Colors.AccentAction
                            )
                    )
                    Text(
                        text = "Qelya",
                        style = LiquidTokens.TypographyTokens.Headline,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                }

                Spacer(modifier = Modifier.weight(1f))

                ConsumerHubIconButton(
                    icon = Icons.Filled.Apps,
                    contentDescription = "Apps Connectées",
                    badgeCount = 0,
                    onClick = { showConnectedAppsSheet = true }
                )
                ConsumerHubIconButton(
                    icon = Icons.Filled.Shield,
                    contentDescription = "Autonomie IA",
                    badgeCount = pendingApprovalsCount,
                    onClick = { showAutonomySheet = true }
                )
                ConsumerHubIconButton(
                    icon = Icons.Filled.Person,
                    contentDescription = "Compte & Passkeys",
                    badgeCount = 0,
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

            // Lightweight Consumer Notice Pill
            AnimatedVisibility(visible = uiState.statusNotice != null) {
                uiState.statusNotice?.let { notice ->
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(LiquidTokens.Colors.CardSurfaceElevated)
                            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
                            .padding(horizontal = 12.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Text(notice, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
                        Icon(
                            Icons.Filled.Close,
                            contentDescription = "Fermer",
                            tint = LiquidTokens.Colors.TextSecondary,
                            modifier = Modifier
                                .size(14.dp)
                                .clickable { store.dismissStatusNotice() }
                        )
                    }
                }
            }

            // Meta Muse-Inspired Proactive Pulse Strip above Master Deck
            ProactivePulseStrip(
                pulses = uiState.proactivePulses,
                onAct = { pulseId -> scope.launch { store.actOnProactivePulse(pulseId) } },
                onSnooze = { pulseId -> scope.launch { store.snoozeProactivePulse(pulseId) } },
                onDismiss = { pulseId -> scope.launch { store.dismissProactivePulse(pulseId) } }
            )

            // 4 Consumer Master Cards (Argent · Temps · Projets · Autour)
            MasterDeckPager(
                uiState = uiState,
                onSelectMasterCard = store::setActiveMasterCard,
                onToggleSubscriptionFreeze = { subId ->
                    scope.launch { store.toggleSubscriptionFreeze(subId) }
                },
                onUpdateSubscriptionCap = { subId, capMinor ->
                    scope.launch { store.updateSubscriptionCap(subId, capMinor) }
                },
                onOpenQuickPay = { showQuickPaySheet = true },
                onOpenVirtualCard = { showVirtualCardSheet = true },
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
                modifier = Modifier.weight(1f)
            )
        }

        // Floating Ephemeral Card Stack (21 Atomic Primitives)
        EphemeralCardStack(
            card = uiState.ephemeralStack.lastOrNull(),
            onDismiss = store::dismissTopEphemeralCard,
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

        // Bottom Thumb-Zone Omni-Input Bar
        OmniInputBar(
            queryText = uiState.omniQueryText,
            isVisionHolding = uiState.isVisionHolding,
            isVoiceHolding = uiState.isVoiceHolding,
            hasActiveEphemeralCard = hasEphemeral,
            onQueryChange = store::updateOmniQueryText,
            onSubmitQuery = {
                val query = uiState.omniQueryText
                scope.launch { store.submitTelegraphicIntent(query) }
            },
            onOpenVisionViewfinder = { store.setVisionViewfinderOpen(true) },
            onVoiceHoldChanged = store::setVoiceHolding,
            onVoiceReleaseMutate = {
                val transcript = if (hasEphemeral) {
                    "partager équitablement"
                } else {
                    "météo paris"
                }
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
            currentGatewayUrl = currentGatewayUrl,
            onConnectRemoteGateway = onConnectRemoteGateway,
            onDismiss = { showAuthSheet = false },
            onSelectRegion = { region -> scope.launch { store.updateSovereignRegion(region) } },
            onRegisterPasskey = { deviceName, credId -> scope.launch { store.registerPasskey(deviceName, credId) } },
            onRevokeSession = { sessionId -> scope.launch { store.revokeDeviceSession(sessionId) } }
        )
    }
}

@Composable
private fun ConsumerHubIconButton(
    icon: ImageVector,
    contentDescription: String,
    badgeCount: Int,
    onClick: () -> Unit
) {
    Box(
        modifier = Modifier
            .size(36.dp)
            .clip(CircleShape)
            .background(LiquidTokens.Colors.CardSurface)
            .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
            .clickable(onClick = onClick),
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
                    .background(LiquidTokens.Colors.AccentAlert)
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
