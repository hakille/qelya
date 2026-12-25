package os.liquidcards.core

import android.content.Context
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import os.liquidcards.design.LiquidTokens
import os.liquidcards.design.SemanticTone
import os.liquidcards.security.PaymentChallengeSigner
import java.security.SecureRandom
import java.text.NumberFormat
import java.util.Locale
import java.util.UUID
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

// MARK: - Internal Wire Framing Envelope (Protocol Layer)

enum class LcbpOpCode(val code: Byte) {
    CARD_INIT(0x01),
    COMPONENT_PATCH(0x02),
    ACTION_BIND(0x03),
    TX_CHALLENGE(0x04),
    CARD_CLOSE(0x05)
}

data class LcbpFrameEnvelope(
    val magic: Byte = 0x4C,
    val version: Byte = 0x01,
    val opCode: LcbpOpCode,
    val cardId: Long,
    val frameSeq: Int,
    val payload: ByteArray,
    val authTag: ByteArray = ByteArray(16)
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is LcbpFrameEnvelope) return false
        return magic == other.magic &&
            version == other.version &&
            opCode == other.opCode &&
            cardId == other.cardId &&
            frameSeq == other.frameSeq &&
            payload.contentEquals(other.payload) &&
            authTag.contentEquals(other.authTag)
    }

    override fun hashCode(): Int {
        var result = magic.toInt()
        result = 31 * result + version.toInt()
        result = 31 * result + opCode.hashCode()
        result = 31 * result + cardId.hashCode()
        result = 31 * result + frameSeq
        result = 31 * result + payload.contentHashCode()
        result = 31 * result + authTag.contentHashCode()
        return result
    }
}

// MARK: - Consumer Master Deck Domain Models

enum class MasterCardKind(val title: String, val eyebrow: String) {
    VAULT_PAY("Argent", "BUDGET & CARTES"),
    LIVING_TIMELINE("Temps", "JOURNÉE EN DIRECT"),
    EXECUTION_DECK("Projets", "PROCHAINES ÉTAPES"),
    SPATIAL_RADAR("Autour", "PARIS · LE MARAIS")
}

sealed interface VirtualCardStatus {
    data object Active : VirtualCardStatus
    data class Capped(val limitMinor: Long) : VirtualCardStatus
    data object Frozen : VirtualCardStatus

    val isFrozen: Boolean get() = this is Frozen

    val label: String
        get() = when (this) {
            is Active -> "Active"
            is Capped -> "Plafond ${LiquidCurrency.format(limitMinor, "EUR")}"
            is Frozen -> "Gelée"
        }
}

data class SubscriptionRecord(
    val id: String,
    val merchantId: String,
    val merchantName: String,
    val category: String,
    val amountMinor: Long,
    val currency: String,
    val renewalDate: String,
    val virtualCardLast4: String,
    val status: VirtualCardStatus
)

data class RecentTransaction(
    val id: String,
    val merchantName: String,
    val amountMinor: Long,
    val currency: String,
    val timestampLabel: String,
    val category: String,
    val cardLast4: String = "7741",
    val location: String = "Paris",
    val items: List<Pair<String, Long>> = emptyList()
)

data class SingleUseVirtualCard(
    val cardId: String,
    val holderName: String,
    val merchantName: String,
    val maskedPan: String,
    val fullPan: String,
    val cvv: String,
    val expiry: String,
    val exactAmountMinor: Long,
    val currency: String,
    val isFrozen: Boolean = false
)

data class QuickPayContact(
    val id: String,
    val name: String,
    val handle: String,
    val initials: String
)

data class VaultDeckState(
    val checkingBalanceMinor: Long,
    val reservedBudgetMinor: Long,
    val monthlyBudgetMinor: Long = 220_000L,
    val dayOfMonth: Int = 18,
    val daysInMonth: Int = 31,
    val currency: String,
    val subscriptions: List<SubscriptionRecord>,
    val recentTransactions: List<RecentTransaction>,
    val primaryVirtualCard: SingleUseVirtualCard,
    val quickPayContacts: List<QuickPayContact>
) {
    val remainingToLiveMinor: Long
        get() = max(0L, checkingBalanceMinor - reservedBudgetMinor)
}

data class TimelineWeatherSnapshot(
    val tempC: Int,
    val conditionLabel: String,
    val iconKind: String,
    val rainHint: String
)

data class TimelineEventItem(
    val id: String,
    val timeLabel: String,
    val title: String,
    val location: String,
    val transitMarginMin: Int,
    val status: SemanticTone,
    val correctiveAction: String?
)

data class LivingTimelineState(
    val currentTimeLabel: String,
    val activeDelaySummary: String?,
    val dynamicMarginMinutes: Int,
    val smsSentPreview: String? = null,
    val weather: TimelineWeatherSnapshot,
    val events: List<TimelineEventItem>
)

data class ExecutionProjectItem(
    val id: String,
    val title: String,
    val category: String,
    val progressPct: Int,
    val nextMicroAction: String,
    val dueHint: String,
    val completed: Boolean
)

enum class SpatialPlaceCategory(val label: String) {
    ALL("Tout"),
    DINING("Manger"),
    TRANSIT("Transports"),
    SHOPS("Boutiques")
}

data class TransitNearbyItem(
    val id: String,
    val line: String,
    val station: String,
    val direction: String,
    val etaMinutes: Int,
    val isDelayed: Boolean = false,
    val statusLabel: String = "À l'heure"
)

data class ReturnRouteInfo(
    val destinationLabel: String,
    val etaMinutes: Int,
    val modeLabel: String,
    val launchIntent: String
)

data class SpatialServicePin(
    val id: String,
    val serviceId: String,
    val name: String,
    val category: SpatialPlaceCategory,
    val categoryLabel: String,
    val lat: Double,
    val lng: Double,
    val mapX: Float,
    val mapY: Float,
    val etaMinutes: Int,
    val priceHint: String,
    val highlight: Boolean,
    val launchIntent: String
)

data class SpatialRadarState(
    val neighborhoodLabel: String,
    val pins: List<SpatialServicePin>,
    val transitNearby: List<TransitNearbyItem>,
    val returnRoute: ReturnRouteInfo
)

// MARK: - 21 Atomic Pre-Verified Primitives (`0x01..=0x15`)

data class HeaderStatData(
    val title: String,
    val value: String,
    val unit: String,
    val deltaBadge: String?,
    val tone: SemanticTone
)

data class SpatialMapMarker(
    val id: String,
    val label: String,
    val lat: Double,
    val lng: Double,
    val etaMin: Int,
    val priceLabel: String,
    val highlight: Boolean
)

data class SpatialMiniMapData(
    val centerLat: Double,
    val centerLng: Double,
    val zoom: Double,
    val routeLabel: String,
    val markers: List<SpatialMapMarker>
)

data class SelectableOption(
    val id: String,
    val title: String,
    val subtitle: String,
    val badge: String?,
    val metric: String,
    val priceMinor: Long,
    val currency: String
)

data class OptionSelectorData(
    val prompt: String,
    val selectedId: String,
    val options: List<SelectableOption>
)

data class SplitParticipant(
    val id: String,
    val name: String,
    val shareMinor: Long,
    val locked: Boolean,
    val paid: Boolean
)

data class SplitAllocatorData(
    val totalMinor: Long,
    val currency: String,
    val participants: List<SplitParticipant>
) {
    val isExactSumValid: Boolean
        get() = participants.sumOf { it.shareMinor } == totalMinor
}

data class TimeSlotItem(
    val id: String,
    val timeLabel: String,
    val marginLabel: String,
    val conflict: Boolean,
    val recommended: Boolean
)

data class TimeSlotPickerData(
    val dateLabel: String,
    val selectedSlotId: String,
    val slots: List<TimeSlotItem>
)

/**
 * Locked Zero-Trust Payment Trigger (`0x06`).
 * Immutable merchant, verified amount, currency, and cryptographic challenge.
 */
data class VerifiedPayTriggerData(
    val challengeId: String,
    val merchantId: String,
    val merchantName: String,
    val amountMinor: Long,
    val currency: String,
    val nonceHex: String,
    val expiresAtEpoch: Long,
    val serverAttestationHex: String,
    val holdDurationMs: Long,
    val rail: String
) {
    val enforcedHoldDurationMs: Long
        get() = max(holdDurationMs, LiquidTokens.Security.MINIMUM_PAY_HOLD_DURATION_MS)

    val shortNonceDigest: String
        get() = "${nonceHex.take(6)}…${nonceHex.takeLast(4)}"
}

/** `0x07` SubscriptionGuard */
data class SubscriptionGuardData(
    val subscriptionId: String,
    val merchantName: String,
    val category: String,
    val amountMinor: Long,
    val currency: String,
    val renewalDate: String,
    val virtualCardLast4: String,
    val status: VirtualCardStatus
)

/** `0x08` TimelineStream */
data class TimelineStreamData(
    val currentTimeLabel: String,
    val delayAlert: String?,
    val events: List<TimelineEventItem>
)

/** `0x09` ProjectMicroAction */
data class ProjectMicroActionData(
    val projectId: String,
    val title: String,
    val category: String,
    val progressPct: Int,
    val nextAction: String,
    val dueHint: String?,
    val completed: Boolean
)

/** `0x0A` PriceComparator */
data class PriceHistoryPoint(
    val dateLabel: String,
    val priceMinor: Long
)

data class PriceComparatorData(
    val productName: String,
    val storePriceMinor: Long,
    val bestOnlineMinor: Long,
    val currency: String,
    val merchantOnline: String,
    val priceHistory: List<PriceHistoryPoint>,
    val singleUseCardReady: Boolean
) {
    val savingsMinor: Long
        get() = max(0L, storePriceMinor - bestOnlineMinor)
}

/** `0x0B` FilteredList */
data class FilteredListItem(
    val id: String,
    val title: String,
    val subtitle: String,
    val priceLabel: String,
    val tags: List<String>,
    val compatible: Boolean
)

data class FilteredListData(
    val heading: String,
    val filterTags: List<String>,
    val items: List<FilteredListItem>
)

/** `0x0C` QrPayBadge */
data class QrPayBadgeData(
    val label: String,
    val payload: String,
    val shareUrl: String?,
    val nfcReady: Boolean,
    val amountMinor: Long?,
    val currency: String?
)

/** `0x0D` AlertBanner */
data class AlertBannerData(
    val tone: SemanticTone,
    val title: String,
    val message: String,
    val actionLabel: String?,
    val actionIntent: String?
)

/** `0x0E` ProgressSkeleton */
data class ProgressSkeletonData(
    val stageLabel: String,
    val progressPct: Int,
    val estimatedMs: Int
)

/** `0x0F` ActionChipRow */
data class ActionChipItem(
    val id: String,
    val label: String,
    val intentCommand: String,
    val tone: SemanticTone
)

/** `0x10` WeatherWidget */
data class HourlyWeather(
    val hour: String,
    val tempC: Int,
    val precipPct: Int
)

data class DailyWeather(
    val day: String,
    val iconKind: String,
    val lowC: Int,
    val highC: Int,
    val precipPct: Int
)

data class WeatherWidgetData(
    val city: String,
    val country: String,
    val condition: String,
    val iconKind: String,
    val tempC: Int,
    val feelsLikeC: Int,
    val humidityPct: Int,
    val windKmh: Int,
    val uvIndex: Int,
    val advice: String,
    val hourly: List<HourlyWeather>,
    val daily: List<DailyWeather>,
    val sourceBadge: String = "Qelya · Hors ligne",
    val isLiveSource: Boolean = false
)

/** `0x11` CalculatorCard */
data class CalcSlider(
    val id: String,
    val label: String,
    val value: Double,
    val min: Double,
    val max: Double,
    val step: Double,
    val unit: String
)

data class CalculatorCardData(
    val title: String,
    val expression: String,
    val resultDisplay: String,
    val unit: String?,
    val mode: String,
    val formulaSteps: List<String>,
    val sliders: List<CalcSlider>,
    val sourceBadge: String = "Calculateur Qelya",
    val isLiveSource: Boolean = false,
    val fxRatesSummary: List<Pair<String, String>> = emptyList()
)

/** `0x12` QuizCard */
data class QuizOption(
    val id: String,
    val label: String,
    val detail: String? = null
)

data class QuizQuestion(
    val id: String,
    val prompt: String,
    val options: List<QuizOption>,
    val correctOptionId: String? = null,
    val explanation: String
)

data class QuizCardData(
    val topic: String,
    val mode: String, // "quiz" | "guided_choice"
    val intro: String,
    val questions: List<QuizQuestion>,
    val categoryId: String = "all",
    val availableCategories: List<QuizCategory> = QuizCategory.entries
)

/** `0x13` KnowledgeCard */
data class KeyFact(
    val label: String,
    val value: String
)

data class KnowledgeSection(
    val heading: String,
    val body: String
)

data class KnowledgeSource(
    val title: String,
    val domain: String
)

data class KnowledgeCardData(
    val entityTitle: String,
    val categoryBadge: String,
    val subtitle: String,
    val summary: String,
    val imageKey: String?,
    val keyFacts: List<KeyFact>,
    val sections: List<KnowledgeSection>,
    val sources: List<KnowledgeSource>,
    val thumbnailUrl: String? = null,
    val sourceBadge: String = "Qelya · Savoir",
    val isLiveSource: Boolean = false,
    val wikiUrl: String? = null
)

/** `0x14` DataTable */
data class DataTableData(
    val caption: String,
    val columns: List<String>,
    val rows: List<List<String>>,
    val highlightRow: Int? = null
)

/** `0x15` PermissionGateCard */
enum class PermissionDecision(val wireValue: String, val label: String) {
    APPROVE_ONCE("approve_once", "Autoriser une fois"),
    APPROVE_ALWAYS_DOMAIN("approve_always_domain", "Toujours autoriser"),
    DENY("deny", "Refuser")
}

data class PermissionGateCardData(
    val requestId: String,
    val domain: AutonomyDomain,
    val appName: String,
    val actionTitle: String,
    val reasoning: String,
    val impactSummary: String,
    val riskLevel: ActionRiskLevel,
    val reversible: Boolean,
    val dataAccessed: List<String>,
    val currentAutonomyLevel: Int,
    val status: PermissionStatus,
    val actionCommand: String
)

sealed interface PrimitiveNode {
    val id: String

    data class HeaderStat(override val id: String, val data: HeaderStatData) : PrimitiveNode
    data class SpatialMiniMap(override val id: String, val data: SpatialMiniMapData) : PrimitiveNode
    data class OptionSelector(override val id: String, val data: OptionSelectorData) : PrimitiveNode
    data class SplitAllocator(override val id: String, val data: SplitAllocatorData) : PrimitiveNode
    data class TimeSlotPicker(override val id: String, val data: TimeSlotPickerData) : PrimitiveNode
    data class VerifiedPayTrigger(override val id: String, val data: VerifiedPayTriggerData) : PrimitiveNode
    data class SubscriptionGuard(override val id: String, val data: SubscriptionGuardData) : PrimitiveNode
    data class TimelineStream(override val id: String, val data: TimelineStreamData) : PrimitiveNode
    data class ProjectMicroAction(override val id: String, val data: ProjectMicroActionData) : PrimitiveNode
    data class PriceComparator(override val id: String, val data: PriceComparatorData) : PrimitiveNode
    data class FilteredList(override val id: String, val data: FilteredListData) : PrimitiveNode
    data class QrPayBadge(override val id: String, val data: QrPayBadgeData) : PrimitiveNode
    data class AlertBanner(override val id: String, val data: AlertBannerData) : PrimitiveNode
    data class ProgressSkeleton(override val id: String, val data: ProgressSkeletonData) : PrimitiveNode
    data class ActionChipRow(override val id: String, val chips: List<ActionChipItem>) : PrimitiveNode
    data class WeatherWidget(override val id: String, val data: WeatherWidgetData) : PrimitiveNode
    data class CalculatorCard(override val id: String, val data: CalculatorCardData) : PrimitiveNode
    data class QuizCard(override val id: String, val data: QuizCardData) : PrimitiveNode
    data class KnowledgeCard(override val id: String, val data: KnowledgeCardData) : PrimitiveNode
    data class DataTable(override val id: String, val data: DataTableData) : PrimitiveNode
    data class PermissionGateCard(override val id: String, val data: PermissionGateCardData) : PrimitiveNode
}

data class EphemeralCard(
    val cardId: Long,
    val title: String,
    val subtitle: String,
    val sourceLabel: String,
    val tone: SemanticTone,
    val nodes: List<PrimitiveNode>,
    val latencyMs: Int,
    val suggestedVoiceMutations: List<String> = emptyList()
)

data class PaymentSettlementReceipt(
    val receiptId: String,
    val challengeId: String,
    val merchantName: String,
    val amountMinor: Long,
    val currency: String,
    val settledAtEpoch: Long,
    val signaturePreviewHex: String,
    val rail: String
)

// MARK: - Proactive Intelligence, Autonomy IA, Connected Apps & Passkeys

enum class AutonomyDomain(val wireKey: String, val label: String, val subtitle: String) {
    FINANCES("finances", "Finances", "Budgets, alertes, plafonds"),
    AGENDA("agenda", "Agenda", "Rendez-vous, rappels, trajets"),
    MESSAGES("messages", "Messages", "Brouillons et SMS rapides"),
    APPS("apps_mcp", "Apps Connectées", "Outils et services externes"),
    PROACTIVE("proactive", "Suggestions", "Cartes proactives contextuelles");

    companion object {
        fun fromWire(raw: String): AutonomyDomain = when (raw.lowercase(Locale.US)) {
            "finances" -> FINANCES
            "agenda" -> AGENDA
            "messages" -> MESSAGES
            "apps_mcp", "apps" -> APPS
            else -> PROACTIVE
        }
    }
}

enum class AutonomyLevel(val level: Int, val wireName: String, val title: String, val summary: String) {
    OBSERVER(0, "Observer", "Observateur", "Propose uniquement, n'agit jamais seul"),
    ASK_EVERY_TIME(1, "AskEveryTime", "Demander à chaque fois", "Demande votre accord avant toute action"),
    AUTO_SAFE(2, "AutoSafe", "Automatique sûr", "Exécute les actions réversibles, demande le reste"),
    AUTO_TRUSTED(3, "AutoTrusted", "Autonomie confiante", "Agit sur vos routines de confiance (hors paiements)");

    companion object {
        fun fromInt(value: Int): AutonomyLevel = entries.firstOrNull { it.level == value } ?: ASK_EVERY_TIME

        fun fromWire(raw: String): AutonomyLevel = when (raw.lowercase(Locale.US)) {
            "0", "observer" -> OBSERVER
            "1", "askeverytime", "ask_every_time" -> ASK_EVERY_TIME
            "2", "autosafe", "auto_safe" -> AUTO_SAFE
            "3", "autotrusted", "auto_trusted" -> AUTO_TRUSTED
            else -> ASK_EVERY_TIME
        }
    }
}

enum class ActionRiskLevel(val wireValue: String, val label: String) {
    LOW("low", "Faible"),
    MODERATE("moderate", "Modéré"),
    HIGH("high", "Élevé");

    companion object {
        fun fromWire(raw: String): ActionRiskLevel = when (raw.lowercase(Locale.US)) {
            "high" -> HIGH
            "moderate" -> MODERATE
            else -> LOW
        }
    }
}

enum class PermissionStatus(val wireValue: String) {
    PENDING("pending"),
    APPROVED_ONCE("approved_once"),
    APPROVED_ALWAYS("approved_always"),
    DENIED("denied");

    companion object {
        fun fromWire(raw: String): PermissionStatus = when (raw.lowercase(Locale.US)) {
            "approved_once", "approve_once" -> APPROVED_ONCE
            "approved_always", "approve_always_domain" -> APPROVED_ALWAYS
            "denied", "deny" -> DENIED
            else -> PENDING
        }
    }
}

enum class PulseStatus(val wireValue: String) {
    ACTIVE("active"),
    SNOOZED("snoozed"),
    DISMISSED("dismissed"),
    AWAITING_PERMISSION("awaiting_permission"),
    EXECUTED("executed")
}

data class ProactivePulse(
    val pulseId: String,
    val title: String,
    val summary: String,
    val suggestedActionLabel: String,
    val sourceApp: String,
    val domain: AutonomyDomain,
    val risk: ActionRiskLevel,
    val reversible: Boolean,
    val dataAccessed: List<String>,
    val actionCommand: String,
    val reasoning: String,
    val impactSummary: String,
    val status: PulseStatus,
    val priority: Int
)

data class ProactiveRoutine(
    val id: String,
    val title: String,
    val description: String,
    val domain: AutonomyDomain,
    val active: Boolean
)

data class AutonomyPolicy(
    val globalLevel: AutonomyLevel,
    val domainLevels: Map<AutonomyDomain, AutonomyLevel>
) {
    fun levelFor(domain: AutonomyDomain): AutonomyLevel = domainLevels[domain] ?: globalLevel
}

data class PermissionRequest(
    val requestId: String,
    val domain: AutonomyDomain,
    val appName: String,
    val actionTitle: String,
    val reasoning: String,
    val impactSummary: String,
    val riskLevel: ActionRiskLevel,
    val reversible: Boolean,
    val dataAccessed: List<String>,
    val status: PermissionStatus,
    val actionCommand: String
)

data class AuditLogEntry(
    val entryId: String,
    val timestampLabel: String,
    val domain: AutonomyDomain,
    val appName: String,
    val actionTitle: String,
    val outcomeLabel: String,
    val reversible: Boolean,
    val undone: Boolean = false
)

data class McpToolSpec(
    val name: String,
    val label: String,
    val description: String,
    val isWrite: Boolean
)

data class McpAppServer(
    val serverId: String,
    val name: String,
    val category: String,
    val description: String,
    val endpointUrl: String,
    val connected: Boolean,
    val builtin: Boolean,
    val scopes: List<String>,
    val tools: List<McpToolSpec>,
    val sampleIntent: String,
    val callCount: Int = 0
)

enum class SovereignRegion(
    val wireId: String,
    val displayName: String,
    val complianceLabel: String,
    val latencyHint: String
) {
    EUROPE_PARIS("eu-west-paris", "Europe · Paris", "RGPD · Hébergé en France", "8 ms"),
    AMERICA_NEW_YORK("us-east-virginia", "Amérique · New York", "SOC 2 Type II · États-Unis", "24 ms"),
    ASIA_TOKYO("ap-northeast-tokyo", "Asie · Tokyo", "APPI · Japon", "31 ms"),
    AFRICA_DAKAR("af-west-dakar", "Afrique · Dakar", "CDP · Sénégal", "19 ms");

    companion object {
        fun fromWire(raw: String): SovereignRegion =
            entries.firstOrNull { it.wireId.equals(raw, ignoreCase = true) } ?: EUROPE_PARIS
    }
}

data class PasskeyRecord(
    val credentialId: String,
    val deviceName: String,
    val createdAtLabel: String,
    val lastUsedLabel: String,
    val hardwareBacked: Boolean = true
)

data class DeviceSessionRecord(
    val sessionId: String,
    val deviceLabel: String,
    val authMethodLabel: String,
    val region: SovereignRegion,
    val lastSeenLabel: String,
    val isCurrent: Boolean
)

data class AuthUserProfile(
    val userId: String,
    val displayName: String,
    val email: String,
    val region: SovereignRegion,
    val currency: String,
    val passkeys: List<PasskeyRecord>,
    val sessions: List<DeviceSessionRecord>
)

data class VisionScenePreset(
    val sceneId: String,
    val label: String,
    val subtitle: String,
    val ocrHint: String
)

enum class OmniInputMode {
    TELEGRAPHIC_TEXT,
    VISION_HOLD,
    VOICE_MUTATION_HOLD
}

// MARK: - v0.7.0 Pure Intent-First Active Surface, Timer/Markets/Notes & Natural Intent Router

sealed interface ActiveSurface {
    data object Empty : ActiveSurface
    data object Bank : ActiveSurface
    data object Timeline : ActiveSurface
    data object Projects : ActiveSurface
    data object Nearby : ActiveSurface
    data class Timer(val initialSeconds: Int = 300, val label: String = "Minuteur") : ActiveSurface
    data object Markets : ActiveSurface
    data object Notes : ActiveSurface
    data class Generated(val card: EphemeralCard) : ActiveSurface
}

data class TimerUiState(
    val label: String = "Minuteur",
    val totalSeconds: Int = 300,
    val remainingSeconds: Int = 300,
    val isRunning: Boolean = false,
    val isStopwatch: Boolean = false,
    val completed: Boolean = false
)

data class TimerSpec(
    val seconds: Int,
    val label: String,
    val isStopwatch: Boolean = false
)

data class DirectPaymentRequest(
    val recipientName: String,
    val amountMinor: Long,
    val note: String
)

sealed interface IntentRoute {
    data object Clear : IntentRoute
    data class Surface(val surface: ActiveSurface) : IntentRoute
    data object Generated : IntentRoute
}

/**
 * Pure French & English natural intent router for Qelya v0.7.0.
 * Decides in 0ms whether a prompt dissolves the canvas, summons a native OS surface
 * (Bank, Timeline, Projects, Nearby, Timer, Markets, Notes), or runs the live generative card pipeline.
 */
object QelyaIntentRouter {

    private val CLEAR_EXACT_PHRASES: Set<String> = setOf(
        "efface", "effacer", "efface tout", "efface l'écran", "efface l'ecran",
        "ferme", "fermer", "ferme tout", "ferme ça", "ferme ca", "ferme l'écran", "ferme l'ecran",
        "vide", "vider", "vide l'écran", "vide l'ecran", "vider l'écran", "vider l'ecran",
        "écran vide", "ecran vide", "accueil", "retour accueil", "retour à l'accueil", "retour a l'accueil",
        "rien", "plus rien", "retour au calme", "calme", "nettoie", "nettoyer", "nettoie l'écran", "nettoie l'ecran",
        "clear", "clear screen", "close", "close all", "home", "reset", "empty"
    )

    private val CLEAR_PREFIXES: List<String> = listOf(
        "efface ", "effacer ", "ferme ", "fermer ", "vide l'", "vider l'",
        "retour au calme", "retour à l'accueil", "retour a l'accueil", "clear ", "close "
    )

    private val DIRECT_PAYMENT_REGEX = Regex(
        """(?i)\b(?:envoyer|envoie|envoi|virer|vire|virement|payer|paie|paye|transférer|transferer|régler|regler|send|pay)\b.*?(\d+(?:[.,]\d{1,2})?)\s*(?:€|euros?|eur|\$|usd)?(?:\s+(?:à|a|pour|to|chez)\s+([a-zA-ZÀ-ÿ0-9' -]{2,32}))?"""
    )

    private val WORD_CB_REGEX = Regex("""\bcb\b""")
    private val WORD_RDV_REGEX = Regex("""\brdv\b""")
    private val WORD_CARTE_REGEX = Regex("""\bcarte\b""")
    private val WORD_MAP_REGEX = Regex("""\bmap\b""")
    private val WORD_BTC_REGEX = Regex("""\bbtc\b""")
    private val WORD_ETH_REGEX = Regex("""\beth\b""")
    private val WORD_SOL_REGEX = Regex("""\bsol\b""")

    private val HOURS_MIN_COMPACT_REGEX = Regex("""(?i)\b(\d{1,2})\s*(?:h|heure|heures)\s*(\d{1,2})?(?:\s*(?:min|mn|m|minutes?))?\b""")
    private val MIN_SEC_COMPACT_REGEX = Regex("""(?i)\b(\d{1,3})\s*(?:min|mn|minutes?|m)\s*(\d{1,2})(?:\s*(?:sec|s|secondes?))?\b""")
    private val MINUTES_REGEX = Regex("""(?i)\b(\d{1,4})\s*(?:minutes?|mins?|mn|m)\b""")
    private val SECONDS_REGEX = Regex("""(?i)\b(\d{1,5})\s*(?:secondes?|secs?|sec|s)\b""")

    fun parseDurationSeconds(rawText: String): Int? {
        val text = rawText.trim()
        if (text.isEmpty()) return null

        // 1. Hours + optional minutes (e.g. "1h30", "1 h 30", "2 heures", "1h 15 min")
        HOURS_MIN_COMPACT_REGEX.find(text)?.let { match ->
            val h = match.groupValues[1].toIntOrNull() ?: 0
            val m = match.groupValues[2].toIntOrNull() ?: 0
            val total = h * 3600 + m * 60
            if (total > 0) return total.coerceAtMost(86_400)
        }

        // 2. Minutes + seconds (e.g. "2 min 30", "2m30s")
        MIN_SEC_COMPACT_REGEX.find(text)?.let { match ->
            val m = match.groupValues[1].toIntOrNull() ?: 0
            val s = match.groupValues[2].toIntOrNull() ?: 0
            val total = m * 60 + s
            if (total > 0) return total.coerceAtMost(86_400)
        }

        // 3. Explicit minutes and/or seconds
        var total = 0
        MINUTES_REGEX.find(text)?.let { match ->
            total += (match.groupValues[1].toIntOrNull() ?: 0) * 60
        }
        SECONDS_REGEX.find(text)?.let { match ->
            total += match.groupValues[1].toIntOrNull() ?: 0
        }
        if (total > 0) return total.coerceAtMost(86_400)

        return null
    }

    fun parseTimerIntent(rawQuery: String): TimerSpec? {
        val trimmed = rawQuery.trim()
        val lower = trimmed.lowercase(Locale.FRANCE)

        if (lower.contains("pomodoro")) {
            val customSeconds = parseDurationSeconds(trimmed) ?: (25 * 60)
            return TimerSpec(seconds = customSeconds, label = "Pomodoro · Focus", isStopwatch = false)
        }

        if (lower.contains("chronomètre") || lower.contains("chronometre") ||
            lower == "chrono" || lower.startsWith("chrono ") || lower.contains("un chrono") ||
            lower.contains("stopwatch")
        ) {
            return TimerSpec(seconds = 0, label = "Chronomètre", isStopwatch = true)
        }

        val isTimerKeyword = lower.contains("minuteur") || lower.contains("timer") ||
            lower.contains("compte à rebours") || lower.contains("compte a rebours") ||
            lower.contains("minuterie") || lower.startsWith("compte ") && parseDurationSeconds(trimmed) != null

        if (!isTimerKeyword) return null

        val parsedSeconds = parseDurationSeconds(trimmed)
        val seconds = parsedSeconds ?: 300
        val defaultLabel = if (parsedSeconds != null) {
            "Minuteur ${formatCompactDuration(seconds)}"
        } else {
            "Minuteur"
        }

        // Extract optional trailing topic label (e.g. "minuteur 10 min pâtes" -> "Pâtes")
        val stripped = trimmed
            .replace(Regex("""(?i)\b(?:lance|mets|démarre|demarre|ouvre|un|le|de|pour|minuteur|minuterie|timer|compte\s+[àa]\s+rebours)\b"""), " ")
            .replace(HOURS_MIN_COMPACT_REGEX, " ")
            .replace(MIN_SEC_COMPACT_REGEX, " ")
            .replace(MINUTES_REGEX, " ")
            .replace(SECONDS_REGEX, " ")
            .replace(Regex("""[:\-–—]"""), " ")
            .replace(Regex("""\s+"""), " ")
            .trim()

        val label = if (stripped.length >= 2) {
            stripped.replaceFirstChar { it.titlecase(Locale.FRANCE) }
        } else {
            defaultLabel
        }
        return TimerSpec(seconds = seconds, label = label, isStopwatch = false)
    }

    fun parseQuickNoteCapture(rawQuery: String): String? {
        val trimmed = rawQuery.trim()
        val lower = trimmed.lowercase(Locale.FRANCE)

        // Never hijack split-bill queries ("partager la note") or view-notes queries ("mes notes")
        if (lower.contains("partag") || lower.contains("addition") || lower.contains("split")) return null

        val capturePatterns = listOf(
            Regex("""(?i)^note\s*[:\-–]\s*(.+)$"""),
            Regex("""(?i)^(?:note|noter|prends\s+note(?:\s+de)?|prendre\s+note(?:\s+de)?)\s+(.+)$"""),
            Regex("""(?i)^(?:ajoute|ajouter|crée|cree|nouvelle)\s+(?:une\s+)?note\s*[:\-–]?\s*(.+)$"""),
            Regex("""(?i)^(?:pense[- ]b[êe]te|m[ée]mo)\s*[:\-–]\s*(.+)$"""),
            Regex("""(?i)^rappelle[- ]moi\s+(?:de\s+|d')?(.+)$""")
        )
        for (pattern in capturePatterns) {
            val match = pattern.find(trimmed) ?: continue
            val content = match.groupValues[1].trim(' ', '"', '\'', '«', '»', '.')
            val contentLower = content.lowercase(Locale.FRANCE)
            if (content.length >= 2 && contentLower !in setOf("de restaurant", "du restaurant", "resto")) {
                return content.replaceFirstChar { it.titlecase(Locale.FRANCE) }
            }
        }
        return null
    }

    fun parseDirectPaymentIntent(rawQuery: String): DirectPaymentRequest? {
        val trimmed = rawQuery.trim()
        val match = DIRECT_PAYMENT_REGEX.find(trimmed) ?: return null
        val amountDouble = match.groupValues[1].replace(',', '.').toDoubleOrNull() ?: return null
        if (amountDouble <= 0.0 || amountDouble > 100_000.0) return null
        val amountMinor = Math.round(amountDouble * 100.0)
        val rawRecipient = match.groupValues.getOrNull(2)?.trim(' ', '?', '!', '.', ',', ';', ':').orEmpty()
        val recipient = if (rawRecipient.isNotBlank()) {
            rawRecipient.split(Regex("""\s+""")).joinToString(" ") { part ->
                part.replaceFirstChar { it.titlecase(Locale.FRANCE) }
            }
        } else {
            "Paiement rapide"
        }
        val lower = trimmed.lowercase(Locale.FRANCE)
        val note = if (lower.startsWith("payer") || lower.startsWith("paie") || lower.startsWith("paye") || lower.startsWith("régler") || lower.startsWith("regler")) {
            "Paiement instantané Qelya"
        } else {
            "Envoi instantané Qelya"
        }
        return DirectPaymentRequest(
            recipientName = recipient,
            amountMinor = amountMinor,
            note = note
        )
    }

    fun classify(rawQuery: String): IntentRoute {
        val trimmed = rawQuery.trim()
        if (trimmed.isEmpty()) return IntentRoute.Clear

        val lower = trimmed.lowercase(Locale.FRANCE)
        val normalized = lower.trim(' ', '?', '!', '.', ',', ';', ':')

        // 1. Clear / dissolve back to the serene Empty Canvas
        if (normalized in CLEAR_EXACT_PHRASES ||
            (CLEAR_PREFIXES.any { normalized.startsWith(it) } && normalized.length <= 36)
        ) {
            return IntentRoute.Clear
        }

        // 2. Explicit high-priority generative intents (never hijacked by native surfaces)
        if (isWeatherQuery(lower)) return IntentRoute.Generated
        if (isQuizQuery(lower)) return IntentRoute.Generated
        if (isExplicitKnowledgeQuery(lower)) return IntentRoute.Generated
        if (isTranslationQuery(lower)) return IntentRoute.Generated
        if (isNewsQuery(lower)) return IntentRoute.Generated
        if (isRecipeQuery(lower)) return IntentRoute.Generated
        if (isTravelQuery(lower)) return IntentRoute.Generated
        if (parseDirectPaymentIntent(trimmed) != null) return IntentRoute.Generated

        val isBankCardPhrase = lower.contains("carte de crédit") || lower.contains("carte de credit") ||
            lower.contains("carte bancaire") || lower.contains("carte virtuelle") ||
            lower.contains("ma carte") || lower.contains("carte bleue") || lower.contains("carte titane")

        if (!isBankCardPhrase && QelyaMathAndFxEngine.looksLikeCalculationQuery(trimmed)) {
            return IntentRoute.Generated
        }

        if (isSpecializedGeneratedCardQuery(lower)) return IntentRoute.Generated

        // 3. New v0.7.0 Native Interactive Surfaces (Timer, Notes, Markets)
        parseTimerIntent(trimmed)?.let { spec ->
            return IntentRoute.Surface(ActiveSurface.Timer(initialSeconds = spec.seconds, label = spec.label))
        }
        if (parseQuickNoteCapture(trimmed) != null || isNotesSurfaceQuery(lower, normalized)) {
            return IntentRoute.Surface(ActiveSurface.Notes)
        }
        if (isMarketsSurfaceQuery(lower)) {
            return IntentRoute.Surface(ActiveSurface.Markets)
        }

        // 4. Native OS Surfaces (Bank, Timeline, Projects, Nearby)
        if (isBankSurfaceQuery(lower, isBankCardPhrase)) {
            return IntentRoute.Surface(ActiveSurface.Bank)
        }
        if (isTimelineSurfaceQuery(lower)) {
            return IntentRoute.Surface(ActiveSurface.Timeline)
        }
        if (isProjectsSurfaceQuery(lower)) {
            return IntentRoute.Surface(ActiveSurface.Projects)
        }
        if (isNearbySurfaceQuery(lower, normalized)) {
            return IntentRoute.Surface(ActiveSurface.Nearby)
        }

        // 5. Everything else runs through the live generative card pipeline
        return IntentRoute.Generated
    }

    fun isNewsQuery(lower: String): Boolean =
        lower.contains("actualités") || lower.contains("actualites") ||
            lower.contains("actualité") || lower.contains("actualite") ||
            lower == "actus" || lower.startsWith("actus ") || lower == "actu" || lower.startsWith("actu ") ||
            lower == "news" || lower.startsWith("news ") || lower.contains("les news") ||
            lower.contains("quoi de neuf") || lower.contains("franceinfo") ||
            lower.contains("infos du jour") || lower.contains("dernières infos") || lower.contains("dernieres infos")

    fun isTranslationQuery(lower: String): Boolean =
        lower.startsWith("traduis") || lower.startsWith("traduire") || lower.startsWith("traduction") ||
            lower.startsWith("comment dit-on") || lower.startsWith("comment on dit") ||
            lower.startsWith("comment dire") || lower.startsWith("translate ")

    fun isRecipeQuery(lower: String): Boolean =
        lower.contains("recette") || lower.startsWith("comment cuisiner") ||
            lower.startsWith("comment préparer") || lower.startsWith("comment preparer") ||
            lower.contains("carbonara") || lower.contains("thiéboudienne") || lower.contains("thieboudienne") ||
            lower.contains("crêpes") || lower.contains("crepes") || lower.contains("tiramisu") ||
            lower.contains("mafé") || lower.contains("mafe") ||
            (lower.startsWith("comment faire ") && (lower.contains("pâte") || lower.contains("pate") || lower.contains("sauce") || lower.contains("gâteau") || lower.contains("gateau")))

    fun isTravelQuery(lower: String): Boolean {
        if (lower.contains("rer") || lower.contains("métro") || lower.contains("metro") ||
            lower.contains("ligne 14") || lower.contains("rentrer") || lower.contains("choisir un week")
        ) {
            return false
        }
        return lower.contains("voyage à ") || lower.contains("voyage a ") ||
            lower.contains("voyage au ") || lower.contains("voyage en ") ||
            lower.contains("week-end à ") || lower.contains("week-end a ") ||
            lower.contains("weekend à ") || lower.contains("weekend a ") ||
            lower.contains("séjour à ") || lower.contains("sejour à ") ||
            lower.contains("séjour a ") || lower.contains("sejour a ") ||
            lower.startsWith("visiter ") ||
            lower.startsWith("itinéraire ") || lower.startsWith("itineraire ") ||
            lower.startsWith("trip to ")
    }

    private fun isNotesSurfaceQuery(lower: String, normalized: String): Boolean =
        normalized == "notes" || normalized == "mes notes" || normalized == "my notes" ||
            normalized == "bloc-notes" || normalized == "bloc notes" ||
            normalized == "pense-bête" || normalized == "pense-bete" ||
            normalized == "mémo" || normalized == "mémos" || normalized == "memo" || normalized == "memos" ||
            lower.contains("voir mes notes") || lower.contains("ouvrir mes notes") ||
            lower.contains("mes mémos") || lower.contains("mes memos")

    private fun isMarketsSurfaceQuery(lower: String): Boolean =
        lower.contains("crypto") || lower.contains("bitcoin") || WORD_BTC_REGEX.containsMatchIn(lower) ||
            lower.contains("ethereum") || WORD_ETH_REGEX.containsMatchIn(lower) ||
            lower.contains("solana") || WORD_SOL_REGEX.containsMatchIn(lower) ||
            lower.contains("bourse") || lower.contains("marchés") || lower.contains("marches") ||
            lower.contains("markets") || lower.contains("cours du")

    private fun isWeatherQuery(lower: String): Boolean =
        lower.contains("météo") || lower.contains("meteo") || lower.contains("pluie") ||
            lower.contains("quel temps") || lower.startsWith("temps à") || lower.startsWith("temps a") ||
            lower.contains("weather") || lower.contains("température") || lower.contains("temperature")

    private fun isQuizQuery(lower: String): Boolean =
        lower.contains("quiz") || lower.contains("teste-moi") || lower.contains("teste moi") ||
            lower.contains("test de culture") || lower.contains("choisir un week") ||
            (lower.contains("guide") && (lower.contains("week") || lower.contains("choisir")))

    private fun isExplicitKnowledgeQuery(lower: String): Boolean =
        lower.startsWith("qui est") || lower.startsWith("qui était") || lower.startsWith("qui etait") ||
            lower.startsWith("c'est quoi") || lower.startsWith("qu'est-ce") ||
            lower.startsWith("explique") || lower.startsWith("parle-moi") || lower.startsWith("parle moi") ||
            lower.contains("définition") || lower.contains("definition") ||
            lower.contains("wikip") || lower.contains("macron") ||
            lower.contains("champs-élysées") || lower.contains("champs elysees") ||
            lower.contains("champs élysées") || lower.contains("guide tokyo")

    private fun isSpecializedGeneratedCardQuery(lower: String): Boolean =
        lower.contains("partager addition") || lower.contains("partager l'addition") ||
            lower.contains("partager la note") || lower.contains("split") ||
            lower.contains("rer") || lower.contains("métro") || lower.contains("metro") ||
            lower.contains("itinéraire") || lower.contains("itineraire") || lower.contains("rentrer") ||
            lower.contains("tableau") || lower.contains("comparatif") || lower.contains("tgv") ||
            lower.contains("forfait") || lower.contains("sony") || lower.contains("casque") ||
            lower.contains("permission") || lower.contains("autoris") || lower.contains("gmail")

    private fun isBankSurfaceQuery(lower: String, isBankCardPhrase: Boolean): Boolean =
        isBankCardPhrase ||
            lower.contains("compte en banque") || lower.contains("mon compte") ||
            lower.contains("mes comptes") || lower.contains("ma banque") || lower.contains("banque") ||
            lower.contains("solde") || lower.contains("argent") || lower.contains("budget") ||
            lower.contains("reste à vivre") || lower.contains("reste a vivre") ||
            lower.contains("titane") || WORD_CB_REGEX.containsMatchIn(lower) ||
            lower.contains("abonnement") || lower.contains("dépense") || lower.contains("depense") ||
            lower.contains("finance") || lower.contains("portefeuille") ||
            lower.contains("virement") || lower.contains("transaction") ||
            lower.contains("bank") || lower.contains("wallet") || lower.contains("balance") ||
            lower.contains("my card") || lower.contains("spending") || lower.contains("subscription")

    private fun isTimelineSurfaceQuery(lower: String): Boolean =
        lower.contains("agenda") || lower.contains("calendrier") || lower.contains("planning") ||
            lower.contains("emploi du temps") || lower.contains("rendez-vous") ||
            lower.contains("rendez vous") || WORD_RDV_REGEX.containsMatchIn(lower) ||
            lower.contains("focus") || lower.contains("journée") || lower.contains("journee") ||
            lower.contains("programme") || lower.contains("mon temps") ||
            lower.contains("timeline") || lower.contains("schedule") || lower.contains("calendar") ||
            lower.contains("my day") || lower.contains("meetings")

    private fun isProjectsSurfaceQuery(lower: String): Boolean =
        lower.contains("projet") || lower.contains("tâche") || lower.contains("tache") ||
            lower.contains("todo") || lower.contains("to-do") || lower.contains("to do") ||
            lower.contains("objectif") || lower.contains("roadmap") || lower.contains("lancement") ||
            lower.contains("mes actions") || lower.contains("projects") ||
            lower.contains("tasks") || lower.contains("goals")

    private fun isNearbySurfaceQuery(lower: String, normalized: String): Boolean =
        lower.contains("autour") || lower.contains("à proximité") || lower.contains("a proximite") ||
            lower.contains("proximité") || lower.contains("proximite") ||
            lower.contains("lieux") || lower.contains("où manger") || lower.contains("ou manger") ||
            lower.contains("café") || lower.contains("cafe") ||
            lower.contains("restaurant") || lower.contains("resto") ||
            lower.contains("marais") || lower.contains("carte locale") ||
            lower.contains("quartier") || lower.contains("nearby") ||
            lower.contains("around me") || lower.contains("places") ||
            WORD_MAP_REGEX.containsMatchIn(lower) ||
            normalized == "carte" || normalized == "la carte" ||
            lower.contains("voir la carte") || lower.contains("ouvrir la carte") ||
            (WORD_CARTE_REGEX.containsMatchIn(lower) && (lower.contains("paris") || lower.contains("ville") || lower.contains("rue")))

    fun formatCompactDuration(totalSeconds: Int): String {
        val safe = max(0, totalSeconds)
        val hours = safe / 3600
        val mins = (safe % 3600) / 60
        val secs = safe % 60
        return when {
            hours > 0 && mins > 0 -> "${hours}h${mins.toString().padStart(2, '0')}"
            hours > 0 -> "${hours}h"
            mins > 0 && secs > 0 -> "${mins}m${secs.toString().padStart(2, '0')}"
            mins > 0 -> "$mins min"
            else -> "${secs}s"
        }
    }
}

data class LiquidUiState(
    val activeMasterCard: MasterCardKind = MasterCardKind.VAULT_PAY,
    val vaultState: VaultDeckState = LocalLiquidCoreBridge.defaultVaultState(),
    val timelineState: LivingTimelineState = LocalLiquidCoreBridge.defaultTimelineState(),
    val executionProjects: List<ExecutionProjectItem> = LocalLiquidCoreBridge.defaultExecutionProjects(),
    val spatialRadar: SpatialRadarState = LocalLiquidCoreBridge.defaultSpatialRadar(),
    val ephemeralStack: List<EphemeralCard> = emptyList(),
    // v0.6.0 / v0.7.0 Pure Intent-First Zero-Chrome Surface State (MUST launch on Empty + onboardingCompleted = true)
    val activeSurface: ActiveSurface = ActiveSurface.Empty,
    val surfaceHistory: List<ActiveSurface> = emptyList(),
    val lastUserPrompt: String? = null,
    // v0.7.0 Native Interactive Surfaces: Timer, Markets, Notes
    val timerState: TimerUiState = TimerUiState(),
    val marketAssets: List<MarketAsset> = QelyaLiveDataService.offlineFallbackMarkets(),
    val marketsCurrency: String = "EUR",
    val isMarketsLoading: Boolean = false,
    val marketsLastUpdatedLabel: String = "Cours de référence",
    val notes: List<QelyaNote> = QelyaPersistedSnapshot.defaultNotes(),
    val proactivePulses: List<ProactivePulse> = LocalLiquidCoreBridge.defaultProactivePulses(),
    val proactiveRoutines: List<ProactiveRoutine> = LocalLiquidCoreBridge.defaultProactiveRoutines(),
    val autonomyPolicy: AutonomyPolicy = LocalLiquidCoreBridge.defaultAutonomyPolicy(),
    val pendingPermissions: List<PermissionRequest> = LocalLiquidCoreBridge.defaultPendingPermissions(),
    val auditLog: List<AuditLogEntry> = LocalLiquidCoreBridge.defaultAuditLog(),
    val connectedApps: List<McpAppServer> = LocalLiquidCoreBridge.defaultConnectedApps(),
    val authProfile: AuthUserProfile = LocalLiquidCoreBridge.defaultAuthProfile(),
    val omniQueryText: String = "",
    val activeInputMode: OmniInputMode = OmniInputMode.TELEGRAPHIC_TEXT,
    val isVisionHolding: Boolean = false,
    val isVisionViewfinderOpen: Boolean = false,
    val isVoiceHolding: Boolean = false,
    val isGatewayConnected: Boolean = false,
    val lastReceipt: PaymentSettlementReceipt? = null,
    val statusNotice: String? = null,
    val lastErrorMessage: String? = null,
    // v0.5.0 Live Engine, Persistence, Analytics & Onboarding State
    val isLiveIntentLoading: Boolean = false,
    val liveIntentStageLabel: String? = null,
    val spendingHistory: List<SpendingPoint> = QelyaPersistedSnapshot.defaultSpendingHistory(),
    val cardHistory: List<CardHistoryEntry> = emptyList(),
    val quizHighScore: Int = 0,
    val quizCurrentStreak: Int = 0,
    val quizBestStreak: Int = 0,
    val onboardingCompleted: Boolean = true,
    val hapticsEnabled: Boolean = true,
    val savedGatewayUrl: String = "",
    val lastFxDate: String = "Taux de référence",
    val isVoiceListening: Boolean = false
) {
    val activeEphemeralCard: EphemeralCard?
        get() = (activeSurface as? ActiveSurface.Generated)?.card

    val activeTopPulse: ProactivePulse?
        get() = proactivePulses.filter { it.status == PulseStatus.ACTIVE }.minByOrNull { it.priority }

    val unreadProactiveCount: Int
        get() = proactivePulses.count { it.status == PulseStatus.ACTIVE } +
            pendingPermissions.count { it.status == PermissionStatus.PENDING }
}

// MARK: - Core Bridge Contract

interface LiquidCoreBridge {
    suspend fun bootstrapVaultState(): VaultDeckState
    suspend fun bootstrapTimelineState(): LivingTimelineState
    suspend fun bootstrapExecutionProjects(): List<ExecutionProjectItem>
    suspend fun bootstrapSpatialRadar(): SpatialRadarState
    suspend fun bootstrapProactivePulses(): List<ProactivePulse>
    suspend fun bootstrapProactiveRoutines(): List<ProactiveRoutine>
    suspend fun bootstrapAutonomyPolicy(): AutonomyPolicy
    suspend fun bootstrapPendingPermissions(): List<PermissionRequest>
    suspend fun bootstrapAuditLog(): List<AuditLogEntry>
    suspend fun bootstrapConnectedApps(): List<McpAppServer>
    suspend fun bootstrapAuthProfile(): AuthUserProfile

    suspend fun dispatchTelegraphicIntent(query: String, activeCardId: Long?): EphemeralCard
    suspend fun dispatchVisionCapture(sceneId: String, ocrHint: String): EphemeralCard
    suspend fun dispatchVoiceMutation(transcript: String, targetCardId: Long?): EphemeralCard
    suspend fun dispatchLcbpFrame(frame: LcbpFrameEnvelope): EphemeralCard?

    suspend fun updateSubscriptionStatus(subscriptionId: String, status: VirtualCardStatus): SubscriptionRecord
    suspend fun togglePrimaryCardFreeze(): SingleUseVirtualCard
    suspend fun generateSingleUseVirtualCard(merchantName: String, amountMinor: Long): SingleUseVirtualCard
    suspend fun createP2pTransferCard(recipientName: String, amountMinor: Long, note: String): EphemeralCard

    suspend fun addTimelineEvent(title: String, timeLabel: String, location: String): LivingTimelineState
    suspend fun sendDelaySmsResolution(recipient: String): LivingTimelineState

    suspend fun toggleProjectCompletion(projectId: String): ExecutionProjectItem
    suspend fun addExecutionProject(title: String, category: String, nextMicroAction: String, dueHint: String): List<ExecutionProjectItem>

    suspend fun rebalanceSplit(cardId: Long, participantId: String, newShareMinor: Long): SplitAllocatorData

    suspend fun actOnProactivePulse(pulseId: String): Pair<EphemeralCard?, List<ProactivePulse>>
    suspend fun snoozeProactivePulse(pulseId: String): List<ProactivePulse>
    suspend fun dismissProactivePulse(pulseId: String): List<ProactivePulse>
    suspend fun toggleProactiveRoutine(routineId: String): List<ProactiveRoutine>
    suspend fun addProactiveRoutine(title: String, description: String, domain: AutonomyDomain): List<ProactiveRoutine> =
        bootstrapProactiveRoutines()

    suspend fun updateGlobalAutonomy(level: AutonomyLevel): AutonomyPolicy
    suspend fun updateDomainAutonomy(domain: AutonomyDomain, level: AutonomyLevel): AutonomyPolicy
    suspend fun resolvePermission(requestId: String, decision: PermissionDecision): Triple<List<PermissionRequest>, List<AuditLogEntry>, EphemeralCard?>
    suspend fun undoAuditEntry(entryId: String): List<AuditLogEntry>

    suspend fun toggleConnectedApp(serverId: String): List<McpAppServer>
    suspend fun testConnectedApp(serverId: String): EphemeralCard
    suspend fun registerConnectedApp(name: String, endpointUrl: String, category: String): List<McpAppServer>

    suspend fun updateSovereignRegion(region: SovereignRegion): AuthUserProfile
    suspend fun registerPasskey(deviceName: String, credentialId: String): AuthUserProfile
    suspend fun revokeDeviceSession(sessionId: String): AuthUserProfile

    suspend fun submitSignedPayment(
        challenge: VerifiedPayTriggerData,
        devicePublicKeyHex: String,
        signatureHex: String,
        idempotencyKey: String
    ): PaymentSettlementReceipt

    suspend fun dispatchQuizCategory(category: QuizCategory?, shuffle: Boolean = false): EphemeralCard =
        dispatchTelegraphicIntent("quiz ${category?.label.orEmpty()}".trim(), null)

    suspend fun applyPersistedSnapshot(snapshot: QelyaPersistedSnapshot) {}

    fun currentFxSnapshot(): FxRateSnapshot = FxRateSnapshot()

    suspend fun fetchMarkets(forceRefresh: Boolean = false): List<MarketAsset> =
        QelyaLiveDataService.offlineFallbackMarkets()
}

object LiquidCurrency {
    fun format(minor: Long, currency: String): String {
        val sign = if (minor < 0) "-" else ""
        val absMinor = abs(minor)
        val amount = absMinor / 100.0
        val nf = NumberFormat.getNumberInstance(Locale.FRANCE).apply {
            minimumFractionDigits = 2
            maximumFractionDigits = 2
        }
        val formatted = nf.format(amount)
        return when (currency.uppercase(Locale.US)) {
            "EUR" -> "$sign$formatted €"
            "USD" -> "$sign$formatted $"
            "GBP" -> "$sign$formatted £"
            "JPY" -> "$sign${NumberFormat.getIntegerInstance(Locale.FRANCE).format(absMinor / 100L)} ¥"
            else -> "$sign$formatted ${currency.uppercase(Locale.US)}"
        }
    }
}

// MARK: - StateFlow Reactive Store

class LiquidCoreStore(
    private val bridge: LiquidCoreBridge = LocalLiquidCoreBridge(),
    val signer: PaymentChallengeSigner,
    localStore: QelyaLocalStore? = null,
    private val timerScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
) {
    private val _state = MutableStateFlow(LiquidUiState())
    val state: StateFlow<LiquidUiState> = _state.asStateFlow()

    @Volatile
    private var persistentStore: QelyaLocalStore? = localStore

    private val cardCacheByHistoryId = linkedMapOf<String, EphemeralCard>()

    @Volatile
    private var timerJob: Job? = null

    fun attachLocalStore(store: QelyaLocalStore) {
        persistentStore = store
    }

    fun dispose() {
        cancelTimerTicker()
    }

    suspend fun hydrateFromCore() {
        runCatching {
            val saved = persistentStore?.loadSnapshot()
            if (saved != null) {
                bridge.applyPersistedSnapshot(saved)
            }
            val vault = bridge.bootstrapVaultState()
            val timeline = bridge.bootstrapTimelineState()
            val projects = bridge.bootstrapExecutionProjects()
            val radar = bridge.bootstrapSpatialRadar()
            val pulses = bridge.bootstrapProactivePulses()
            val routines = bridge.bootstrapProactiveRoutines()
            val policy = bridge.bootstrapAutonomyPolicy()
            val permissions = bridge.bootstrapPendingPermissions()
            val audit = bridge.bootstrapAuditLog()
            val apps = bridge.bootstrapConnectedApps()
            val auth = bridge.bootstrapAuthProfile()
            val fxDate = saved?.cachedFxDate?.ifBlank { bridge.currentFxSnapshot().date }
                ?: bridge.currentFxSnapshot().date

            _state.update {
                it.copy(
                    vaultState = vault,
                    timelineState = timeline,
                    executionProjects = projects,
                    spatialRadar = radar,
                    proactivePulses = pulses,
                    proactiveRoutines = routines,
                    autonomyPolicy = policy,
                    pendingPermissions = permissions,
                    auditLog = audit,
                    connectedApps = apps,
                    authProfile = auth,
                    spendingHistory = saved?.spendingHistory ?: it.spendingHistory,
                    cardHistory = saved?.cardHistory ?: it.cardHistory,
                    notes = sortNotes(saved?.notes ?: it.notes),
                    quizHighScore = saved?.quizHighScore ?: it.quizHighScore,
                    quizBestStreak = saved?.quizBestStreak ?: it.quizBestStreak,
                    onboardingCompleted = saved?.onboardingCompleted ?: it.onboardingCompleted,
                    hapticsEnabled = saved?.hapticsEnabled ?: it.hapticsEnabled,
                    savedGatewayUrl = saved?.gatewayUrl ?: it.savedGatewayUrl,
                    lastFxDate = fxDate,
                    lastErrorMessage = null
                )
            }
        }.onFailure { err ->
            _state.update { it.copy(lastErrorMessage = err.message) }
        }
    }

    fun setGatewayConnected(connected: Boolean) {
        _state.update { it.copy(isGatewayConnected = connected) }
    }

    fun setActiveMasterCard(kind: MasterCardKind) {
        _state.update { it.copy(activeMasterCard = kind) }
    }

    fun updateOmniQueryText(text: String) {
        _state.update { it.copy(omniQueryText = text) }
    }

    fun setVisionHolding(holding: Boolean) {
        _state.update {
            it.copy(
                isVisionHolding = holding,
                activeInputMode = if (holding) OmniInputMode.VISION_HOLD else OmniInputMode.TELEGRAPHIC_TEXT
            )
        }
    }

    fun setVisionViewfinderOpen(open: Boolean) {
        _state.update { it.copy(isVisionViewfinderOpen = open) }
    }

    fun setVoiceHolding(holding: Boolean) {
        _state.update {
            it.copy(
                isVoiceHolding = holding,
                activeInputMode = if (holding) OmniInputMode.VOICE_MUTATION_HOLD else OmniInputMode.TELEGRAPHIC_TEXT
            )
        }
    }

    fun setVoiceListening(listening: Boolean) {
        _state.update { it.copy(isVoiceListening = listening) }
    }

    fun setOnboardingCompleted(completed: Boolean) {
        _state.update { it.copy(onboardingCompleted = completed) }
        persistCurrentState()
    }

    fun setHapticsEnabled(enabled: Boolean) {
        _state.update {
            it.copy(
                hapticsEnabled = enabled,
                statusNotice = if (enabled) "Retours haptiques activés" else "Retours haptiques désactivés"
            )
        }
        persistCurrentState()
    }

    fun saveGatewayUrl(url: String) {
        val cleaned = url.trim()
        _state.update {
            it.copy(
                savedGatewayUrl = cleaned,
                statusNotice = if (cleaned.isBlank()) "Mode autonome sur appareil" else "Passerelle enregistrée"
            )
        }
        persistCurrentState()
    }

    // MARK: - v0.7.0 Persistent Smart Notes Vault

    fun addNote(text: String) {
        val cleaned = text.trim()
        if (cleaned.isEmpty()) return
        val newNote = QelyaNote(
            id = "note_${UUID.randomUUID().toString().take(8)}",
            text = cleaned,
            done = false,
            pinned = false,
            createdAtMs = System.currentTimeMillis()
        )
        _state.update { current ->
            current.copy(
                notes = sortNotes(listOf(newNote) + current.notes),
                statusNotice = "Note enregistrée"
            )
        }
        persistCurrentState()
    }

    fun toggleNoteDone(id: String) {
        _state.update { current ->
            val updated = current.notes.map { note ->
                if (note.id == id) note.copy(done = !note.done) else note
            }
            current.copy(notes = sortNotes(updated))
        }
        persistCurrentState()
    }

    fun toggleNotePin(id: String) {
        _state.update { current ->
            val updated = current.notes.map { note ->
                if (note.id == id) note.copy(pinned = !note.pinned) else note
            }
            val toggled = updated.find { it.id == id }
            current.copy(
                notes = sortNotes(updated),
                statusNotice = if (toggled?.pinned == true) "Note épinglée" else "Note désépinglée"
            )
        }
        persistCurrentState()
    }

    fun deleteNote(id: String) {
        _state.update { current ->
            current.copy(
                notes = current.notes.filterNot { it.id == id },
                statusNotice = "Note supprimée"
            )
        }
        persistCurrentState()
    }

    private fun sortNotes(notes: List<QelyaNote>): List<QelyaNote> =
        notes.sortedWith(
            compareByDescending<QelyaNote> { it.pinned }
                .thenBy { it.done }
                .thenByDescending { it.createdAtMs }
        )

    // MARK: - v0.7.0 Interactive Timer / Pomodoro / Stopwatch Engine

    fun startOrPauseTimer() {
        val current = _state.value.timerState
        if (current.isRunning) {
            cancelTimerTicker()
            _state.update { it.copy(timerState = it.timerState.copy(isRunning = false)) }
        } else {
            val prepared = if (!current.isStopwatch && current.remainingSeconds <= 0) {
                current.copy(remainingSeconds = max(1, current.totalSeconds), completed = false, isRunning = true)
            } else {
                current.copy(completed = false, isRunning = true)
            }
            _state.update { it.copy(timerState = prepared) }
            startTimerTicker()
        }
    }

    fun resetTimer() {
        cancelTimerTicker()
        _state.update { state ->
            val t = state.timerState
            state.copy(
                timerState = t.copy(
                    remainingSeconds = if (t.isStopwatch) 0 else t.totalSeconds,
                    isRunning = false,
                    completed = false
                )
            )
        }
    }

    fun addTimerSeconds(delta: Int) {
        if (delta == 0) return
        _state.update { state ->
            val t = state.timerState
            val nextRemaining = max(0, t.remainingSeconds + delta)
            val nextTotal = if (!t.isStopwatch) max(t.totalSeconds, nextRemaining) else t.totalSeconds
            val completed = !t.isStopwatch && nextRemaining == 0
            if (completed) cancelTimerTicker()
            state.copy(
                timerState = t.copy(
                    totalSeconds = nextTotal,
                    remainingSeconds = nextRemaining,
                    completed = completed,
                    isRunning = if (completed) false else t.isRunning
                )
            )
        }
    }

    fun selectTimerPreset(seconds: Int, label: String) {
        cancelTimerTicker()
        val safeSeconds = max(1, seconds)
        _state.update { state ->
            state.copy(
                timerState = TimerUiState(
                    label = label.ifBlank { "Minuteur" },
                    totalSeconds = safeSeconds,
                    remainingSeconds = safeSeconds,
                    isRunning = false,
                    isStopwatch = false,
                    completed = false
                )
            )
        }
    }

    fun startStopwatch(label: String = "Chronomètre") {
        cancelTimerTicker()
        _state.update { state ->
            state.copy(
                timerState = TimerUiState(
                    label = label.ifBlank { "Chronomètre" },
                    totalSeconds = 0,
                    remainingSeconds = 0,
                    isRunning = true,
                    isStopwatch = true,
                    completed = false
                )
            )
        }
        startTimerTicker()
    }

    private fun configureAndStartTimer(spec: TimerSpec) {
        cancelTimerTicker()
        val next = if (spec.isStopwatch) {
            TimerUiState(
                label = spec.label,
                totalSeconds = 0,
                remainingSeconds = 0,
                isRunning = true,
                isStopwatch = true,
                completed = false
            )
        } else {
            val safeSeconds = max(1, spec.seconds)
            TimerUiState(
                label = spec.label,
                totalSeconds = safeSeconds,
                remainingSeconds = safeSeconds,
                isRunning = true,
                isStopwatch = false,
                completed = false
            )
        }
        _state.update { it.copy(timerState = next) }
        startTimerTicker()
    }

    private fun startTimerTicker() {
        cancelTimerTicker()
        timerJob = timerScope.launch {
            while (isActive) {
                delay(1000L)
                var finishedLabel: String? = null
                var shouldStop = false
                _state.update { state ->
                    val t = state.timerState
                    if (!t.isRunning) {
                        shouldStop = true
                        state
                    } else if (t.isStopwatch) {
                        state.copy(timerState = t.copy(remainingSeconds = t.remainingSeconds + 1))
                    } else {
                        val next = max(0, t.remainingSeconds - 1)
                        if (next == 0) {
                            shouldStop = true
                            finishedLabel = t.label
                            state.copy(
                                timerState = t.copy(remainingSeconds = 0, isRunning = false, completed = true),
                                statusNotice = "${t.label} terminé !"
                            )
                        } else {
                            state.copy(timerState = t.copy(remainingSeconds = next))
                        }
                    }
                }
                if (shouldStop || finishedLabel != null) break
            }
        }
    }

    private fun cancelTimerTicker() {
        timerJob?.cancel()
        timerJob = null
    }

    // MARK: - v0.7.0 Live Crypto & Markets Surface

    suspend fun refreshMarkets(forceRefresh: Boolean = false) {
        _state.update { it.copy(isMarketsLoading = true) }
        runCatching {
            val assets = bridge.fetchMarkets(forceRefresh)
            val isLive = assets.any { it.isLive }
            _state.update {
                it.copy(
                    marketAssets = assets,
                    isMarketsLoading = false,
                    marketsLastUpdatedLabel = if (isLive) "CoinGecko · En direct" else "Cours de référence · Hors ligne"
                )
            }
        }.onFailure {
            _state.update { it.copy(isMarketsLoading = false) }
        }
    }

    fun setMarketsCurrency(currency: String) {
        val normalized = if (currency.equals("USD", ignoreCase = true)) "USD" else "EUR"
        _state.update {
            it.copy(
                marketsCurrency = normalized,
                statusNotice = if (normalized == "USD") "Marchés affichés en dollars ($)" else "Marchés affichés en euros (€)"
            )
        }
    }

    fun toggleMarketsCurrency() {
        val next = if (_state.value.marketsCurrency == "EUR") "USD" else "EUR"
        setMarketsCurrency(next)
    }

    // MARK: - v0.6.0 / v0.7.0 Pure Intent-First Surface Navigation & Lifecycle

    fun clearSurface() {
        cancelTimerTicker()
        _state.update {
            it.copy(
                activeSurface = ActiveSurface.Empty,
                ephemeralStack = emptyList(),
                surfaceHistory = emptyList(),
                timerState = it.timerState.copy(isRunning = false),
                lastUserPrompt = null,
                omniQueryText = "",
                isLiveIntentLoading = false,
                liveIntentStageLabel = null,
                lastErrorMessage = null
            )
        }
    }

    fun navigateBackSurface() {
        _state.update { current ->
            if (current.surfaceHistory.isEmpty()) {
                cancelTimerTicker()
                current.copy(
                    activeSurface = ActiveSurface.Empty,
                    ephemeralStack = emptyList(),
                    surfaceHistory = emptyList(),
                    timerState = current.timerState.copy(isRunning = false),
                    lastUserPrompt = null,
                    isLiveIntentLoading = false,
                    liveIntentStageLabel = null,
                    lastErrorMessage = null
                )
            } else {
                val previous = current.surfaceHistory.last()
                val remainingHistory = current.surfaceHistory.dropLast(1)
                current.copy(
                    activeSurface = previous,
                    surfaceHistory = remainingHistory,
                    ephemeralStack = if (previous is ActiveSurface.Generated) listOf(previous.card) else emptyList(),
                    activeMasterCard = masterCardFor(previous) ?: current.activeMasterCard,
                    isLiveIntentLoading = false,
                    liveIntentStageLabel = null,
                    lastErrorMessage = null
                )
            }
        }
    }

    fun openSurface(surface: ActiveSurface) {
        if (surface is ActiveSurface.Empty) {
            clearSurface()
            return
        }
        if (surface is ActiveSurface.Timer) {
            val currentTimer = _state.value.timerState
            if (!currentTimer.isRunning) {
                val isStopwatch = surface.initialSeconds <= 0
                _state.update {
                    it.copy(
                        timerState = TimerUiState(
                            label = surface.label,
                            totalSeconds = if (isStopwatch) 0 else surface.initialSeconds,
                            remainingSeconds = if (isStopwatch) 0 else surface.initialSeconds,
                            isRunning = false,
                            isStopwatch = isStopwatch,
                            completed = false
                        )
                    )
                }
            }
        }
        openSurfaceInternal(surface = surface, userPrompt = null, clearQuery = false)
    }

    private fun openSurfaceInternal(
        surface: ActiveSurface,
        userPrompt: String?,
        clearQuery: Boolean
    ) {
        _state.update { current ->
            val sameGeneratedCard = current.activeSurface is ActiveSurface.Generated &&
                surface is ActiveSurface.Generated &&
                current.activeSurface.card.cardId == surface.card.cardId
            val shouldPushHistory = current.activeSurface !is ActiveSurface.Empty &&
                current.activeSurface != surface &&
                !sameGeneratedCard
            val nextHistory = if (shouldPushHistory) {
                (current.surfaceHistory + current.activeSurface).takeLast(MAX_SURFACE_HISTORY)
            } else {
                current.surfaceHistory
            }
            current.copy(
                activeSurface = surface,
                surfaceHistory = nextHistory,
                ephemeralStack = if (surface is ActiveSurface.Generated) listOf(surface.card) else emptyList(),
                activeMasterCard = masterCardFor(surface) ?: current.activeMasterCard,
                lastUserPrompt = userPrompt ?: current.lastUserPrompt,
                omniQueryText = if (clearQuery) "" else current.omniQueryText,
                isLiveIntentLoading = false,
                liveIntentStageLabel = null,
                lastErrorMessage = null
            )
        }
    }

    private fun masterCardFor(surface: ActiveSurface): MasterCardKind? = when (surface) {
        ActiveSurface.Bank -> MasterCardKind.VAULT_PAY
        ActiveSurface.Timeline -> MasterCardKind.LIVING_TIMELINE
        ActiveSurface.Projects -> MasterCardKind.EXECUTION_DECK
        ActiveSurface.Nearby -> MasterCardKind.SPATIAL_RADAR
        ActiveSurface.Empty,
        is ActiveSurface.Timer,
        ActiveSurface.Markets,
        ActiveSurface.Notes,
        is ActiveSurface.Generated -> null
    }

    fun dismissActiveCard() = dismissTopEphemeralCard()

    fun dismissTopEphemeralCard() {
        val current = _state.value
        if (current.activeSurface is ActiveSurface.Generated) {
            navigateBackSurface()
        } else if (current.ephemeralStack.isNotEmpty()) {
            _state.update { it.copy(ephemeralStack = it.ephemeralStack.dropLast(1)) }
        }
    }

    fun dismissSettlementToast() {
        _state.update { it.copy(lastReceipt = null) }
    }

    fun dismissStatusNotice() {
        _state.update { it.copy(statusNotice = null) }
    }

    suspend fun submitIntent(query: String) = submitTelegraphicIntent(query)

    suspend fun submitTelegraphicIntent(rawQuery: String) {
        val trimmed = rawQuery.trim()
        if (trimmed.isEmpty()) return

        // 1. Conversational Follow-Up Context Resolution (checks activeSurface first)
        val followUpOutcome = tryResolveContextualFollowUp(trimmed)
        when (followUpOutcome) {
            ContextualFollowUpOutcome.Handled -> return
            is ContextualFollowUpOutcome.RewriteToQuery -> {
                dispatchGeneratedCardIntent(followUpOutcome.rewrittenQuery, displayPrompt = trimmed)
                return
            }
            ContextualFollowUpOutcome.NotMatched -> Unit
        }

        // 2. Quick Note Capture ("note : acheter du lait", "note rappeler Dr Martin") -> save + open Notes!
        QelyaIntentRouter.parseQuickNoteCapture(trimmed)?.let { noteText ->
            addNote(noteText)
            openSurfaceInternal(
                surface = ActiveSurface.Notes,
                userPrompt = trimmed,
                clearQuery = true
            )
            return
        }

        // 3. Natural Timer / Pomodoro / Stopwatch Capture -> configure, start ticking & open Timer!
        QelyaIntentRouter.parseTimerIntent(trimmed)?.let { spec ->
            configureAndStartTimer(spec)
            openSurfaceInternal(
                surface = ActiveSurface.Timer(initialSeconds = spec.seconds, label = spec.label),
                userPrompt = trimmed,
                clearQuery = true
            )
            return
        }

        // 4. Standard Pure Intent-First Classification
        when (val route = QelyaIntentRouter.classify(trimmed)) {
            IntentRoute.Clear -> {
                clearSurface()
                return
            }
            is IntentRoute.Surface -> {
                openSurfaceInternal(
                    surface = route.surface,
                    userPrompt = trimmed,
                    clearQuery = true
                )
                if (route.surface is ActiveSurface.Markets) {
                    refreshMarkets(forceRefresh = false)
                }
                return
            }
            IntentRoute.Generated -> Unit
        }

        dispatchGeneratedCardIntent(trimmed, displayPrompt = trimmed)
    }

    private sealed interface ContextualFollowUpOutcome {
        data object NotMatched : ContextualFollowUpOutcome
        data object Handled : ContextualFollowUpOutcome
        data class RewriteToQuery(val rewrittenQuery: String) : ContextualFollowUpOutcome
    }

    private suspend fun tryResolveContextualFollowUp(trimmed: String): ContextualFollowUpOutcome {
        val lower = trimmed.lowercase(Locale.FRANCE).trim(' ', '?', '!', '.')
        val currentSurface = _state.value.activeSurface

        // A. Follow-up while on a Weather card: "et à Dakar ?", "et Lyon ?", "à Tokyo ?"
        if (currentSurface is ActiveSurface.Generated &&
            currentSurface.card.nodes.any { it is PrimitiveNode.WeatherWidget }
        ) {
            val weatherFollowUp = Regex("""(?i)^(?:et\s+(?:(?:à|a|pour|dans|demain\s+[àa])\s+)?|(?:à|a)\s+)([a-zA-ZÀ-ÿ' -]{2,32})[?!.]*$""")
                .find(trimmed)
            if (weatherFollowUp != null) {
                val city = weatherFollowUp.groupValues[1].trim()
                if (city.isNotBlank() && city.lowercase(Locale.FRANCE) !in setOf("demain", "ce soir", "plus tard")) {
                    return ContextualFollowUpOutcome.RewriteToQuery("météo $city")
                }
            }
        }

        // B. Follow-up while on ActiveSurface.Timer
        if (currentSurface is ActiveSurface.Timer) {
            if (lower in setOf("pause", "stop", "arrête", "arrete", "suspend", "suspends")) {
                if (_state.value.timerState.isRunning) startOrPauseTimer()
                _state.update { it.copy(omniQueryText = "", lastUserPrompt = trimmed, statusNotice = "Minuteur en pause") }
                return ContextualFollowUpOutcome.Handled
            }
            if (lower in setOf("reprends", "reprendre", "démarre", "demarre", "start", "continue", "go", "play", "relance")) {
                if (!_state.value.timerState.isRunning) startOrPauseTimer()
                _state.update { it.copy(omniQueryText = "", lastUserPrompt = trimmed, statusNotice = "Minuteur relancé") }
                return ContextualFollowUpOutcome.Handled
            }
            if (lower in setOf("reset", "réinitialise", "reinitialise", "remets à zéro", "remets a zero", "recommence")) {
                resetTimer()
                _state.update { it.copy(omniQueryText = "", lastUserPrompt = trimmed, statusNotice = "Minuteur réinitialisé") }
                return ContextualFollowUpOutcome.Handled
            }
            val isAdd = lower.startsWith("ajoute") || lower.startsWith("rajoute") || lower.startsWith("+") || lower.startsWith("plus ")
            val isSub = lower.startsWith("enlève") || lower.startsWith("enleve") || lower.startsWith("retire") || lower.startsWith("-") || lower.startsWith("moins ")
            if (isAdd || isSub) {
                val delta = QelyaIntentRouter.parseDurationSeconds(trimmed)
                if (delta != null && delta > 0) {
                    val signed = if (isSub) -delta else delta
                    addTimerSeconds(signed)
                    val label = QelyaIntentRouter.formatCompactDuration(delta)
                    _state.update {
                        it.copy(
                            omniQueryText = "",
                            lastUserPrompt = trimmed,
                            statusNotice = if (isSub) "-$label sur le minuteur" else "+$label ajoutées au minuteur"
                        )
                    }
                    return ContextualFollowUpOutcome.Handled
                }
            }
        }

        // C. Follow-up while on ActiveSurface.Markets
        if (currentSurface is ActiveSurface.Markets) {
            if (lower in setOf("en dollars", "en dollar", "en usd", "dollars", "dollar", "usd", "$")) {
                setMarketsCurrency("USD")
                _state.update { it.copy(omniQueryText = "", lastUserPrompt = trimmed) }
                return ContextualFollowUpOutcome.Handled
            }
            if (lower in setOf("en euros", "en euro", "en eur", "euros", "euro", "eur", "€")) {
                setMarketsCurrency("EUR")
                _state.update { it.copy(omniQueryText = "", lastUserPrompt = trimmed) }
                return ContextualFollowUpOutcome.Handled
            }
            if (lower in setOf("actualise", "actualiser", "rafraîchis", "rafraichis", "refresh", "mettre à jour", "mets à jour")) {
                _state.update { it.copy(omniQueryText = "", lastUserPrompt = trimmed) }
                refreshMarkets(forceRefresh = true)
                return ContextualFollowUpOutcome.Handled
            }
        }

        // D. Follow-up while on ActiveSurface.Bank ("gèle Netflix", "dégèle Netflix")
        if (currentSurface is ActiveSurface.Bank) {
            val freezeMatch = Regex("""(?i)^(g[èe]le|geler|bloque|bloquer|coupe|couper|freeze)\s+(.+)$""").find(trimmed)
            val unfreezeMatch = Regex("""(?i)^(d[ée]g[èe]le|degeler|d[ée]bloque|debloquer|r[ée]active|reactiver|unfreeze)\s+(.+)$""").find(trimmed)
            val targetName = (freezeMatch ?: unfreezeMatch)?.groupValues?.getOrNull(2)?.trim()
            if (!targetName.isNullOrBlank()) {
                val sub = _state.value.vaultState.subscriptions.firstOrNull { sub ->
                    sub.merchantName.contains(targetName, ignoreCase = true) ||
                        sub.id.contains(targetName.replace(" ", ""), ignoreCase = true)
                }
                if (sub != null) {
                    val targetStatus = if (freezeMatch != null) VirtualCardStatus.Frozen else VirtualCardStatus.Active
                    updateSubscriptionStatus(sub.id, targetStatus)
                    _state.update { it.copy(omniQueryText = "", lastUserPrompt = trimmed) }
                    return ContextualFollowUpOutcome.Handled
                }
            }
        }

        // E. Follow-up while on ActiveSurface.Notes ("ajoute acheter du café", "+ prendre du pain")
        if (currentSurface is ActiveSurface.Notes) {
            val addMatch = Regex("""(?i)^(?:ajoute|ajouter|\+)\s+(.+)$""").find(trimmed)
            if (addMatch != null) {
                val content = addMatch.groupValues[1].trim()
                if (content.length >= 2) {
                    addNote(content.replaceFirstChar { it.titlecase(Locale.FRANCE) })
                    _state.update { it.copy(omniQueryText = "", lastUserPrompt = trimmed) }
                    return ContextualFollowUpOutcome.Handled
                }
            }
        }

        return ContextualFollowUpOutcome.NotMatched
    }

    private suspend fun dispatchGeneratedCardIntent(query: String, displayPrompt: String) {
        _state.update {
            it.copy(
                isLiveIntentLoading = true,
                liveIntentStageLabel = loadingStageForQuery(query),
                lastUserPrompt = displayPrompt,
                lastErrorMessage = null
            )
        }
        runCatching {
            val card = bridge.dispatchTelegraphicIntent(query, _state.value.activeEphemeralCard?.cardId)
            val fxDate = bridge.currentFxSnapshot().date
            _state.update {
                it.copy(
                    isLiveIntentLoading = false,
                    liveIntentStageLabel = null,
                    lastFxDate = fxDate
                )
            }
            pushOrReplaceCard(card, clearQuery = true, recordQuery = query, userPrompt = displayPrompt)
        }.onFailure { err ->
            _state.update {
                it.copy(
                    isLiveIntentLoading = false,
                    liveIntentStageLabel = null,
                    lastErrorMessage = err.message
                )
            }
        }
    }

    suspend fun launchQuizCategory(category: QuizCategory? = null, shuffle: Boolean = true) {
        runCatching {
            val card = bridge.dispatchQuizCategory(category, shuffle)
            val promptLabel = if (category != null) "Quiz · ${category.label}" else "Quiz Qelya"
            pushOrReplaceCard(
                card = card,
                clearQuery = false,
                recordQuery = "quiz ${category?.label ?: "complet"}",
                userPrompt = promptLabel
            )
        }.onFailure { err ->
            _state.update { it.copy(lastErrorMessage = err.message) }
        }
    }

    fun recordQuizAnswer(correct: Boolean) {
        _state.update { current ->
            val nextStreak = if (correct) current.quizCurrentStreak + 1 else 0
            val nextBestStreak = max(current.quizBestStreak, nextStreak)
            current.copy(
                quizCurrentStreak = nextStreak,
                quizBestStreak = nextBestStreak
            )
        }
        persistCurrentState()
    }

    fun recordQuizResult(score: Int, total: Int, bestStreakInRun: Int) {
        _state.update { current ->
            val nextHigh = max(current.quizHighScore, score)
            val nextBestStreak = max(current.quizBestStreak, bestStreakInRun)
            current.copy(
                quizHighScore = nextHigh,
                quizBestStreak = nextBestStreak,
                statusNotice = "Quiz terminé : $score / $total · Meilleure série $nextBestStreak"
            )
        }
        persistCurrentState()
    }

    suspend fun reopenHistoryEntry(entryId: String) {
        val entry = _state.value.cardHistory.find { it.id == entryId } ?: return
        val cached = cardCacheByHistoryId[entryId]
        if (cached != null) {
            pushOrReplaceCard(cached, clearQuery = false, recordQuery = null, userPrompt = entry.query.ifBlank { entry.title })
        } else {
            submitTelegraphicIntent(entry.query.ifBlank { entry.title })
        }
    }

    fun togglePinHistoryCard(entryId: String) {
        _state.update { current ->
            val updated = current.cardHistory.map { entry ->
                if (entry.id == entryId) entry.copy(pinned = !entry.pinned) else entry
            }
            val toggled = updated.find { it.id == entryId }
            current.copy(
                cardHistory = QelyaLocalStore.trimHistory(updated),
                statusNotice = if (toggled?.pinned == true) "Carte épinglée aux favoris" else "Carte retirée des favoris"
            )
        }
        persistCurrentState()
    }

    fun clearCardHistory(keepPinned: Boolean = true) {
        _state.update { current ->
            val next = if (keepPinned) current.cardHistory.filter { it.pinned } else emptyList()
            current.copy(
                cardHistory = next,
                statusNotice = if (keepPinned) "Historique récent effacé" else "Historique effacé"
            )
        }
        persistCurrentState()
    }

    fun spendingCategoryBreakdown(): List<SpendingCategoryBreakdown> =
        QelyaLocalStore.computeCategoryBreakdown(_state.value.spendingHistory)

    fun exportCardShareText(card: EphemeralCard): String {
        val details = buildString {
            appendLine(card.title)
            if (card.subtitle.isNotBlank()) appendLine(card.subtitle)
            card.nodes.forEach { node ->
                when (node) {
                    is PrimitiveNode.WeatherWidget -> appendLine("${node.data.city} : ${node.data.tempC}°C (${node.data.condition})")
                    is PrimitiveNode.CalculatorCard -> appendLine("${node.data.expression} = ${node.data.resultDisplay} ${node.data.unit.orEmpty()}".trim())
                    is PrimitiveNode.KnowledgeCard -> appendLine(node.data.summary)
                    is PrimitiveNode.HeaderStat -> appendLine("${node.data.title} : ${node.data.value} ${node.data.unit}".trim())
                    else -> Unit
                }
            }
            append("Partagé depuis Qelya")
        }
        return details.trim()
    }

    suspend fun analyzeVisionScene(
        sceneId: String = "retail_product",
        ocrHint: String = "Sony WH-1000XM5 · 349,00 € · Magasin"
    ) = triggerVisionCapture(sceneId, ocrHint)

    suspend fun triggerVisionCapture(
        sceneId: String = "retail_product",
        ocrHint: String = "Sony WH-1000XM5 · 349,00 € · Magasin"
    ) {
        runCatching {
            val card = bridge.dispatchVisionCapture(sceneId, ocrHint)
            _state.update { it.copy(isVisionViewfinderOpen = false) }
            pushOrReplaceCard(card, clearQuery = false, recordQuery = ocrHint, userPrompt = "L'Œil · $ocrHint")
        }.onFailure { err ->
            _state.update { it.copy(lastErrorMessage = err.message) }
        }
    }

    suspend fun mutateActiveCard(transcript: String) = triggerVoiceMutation(transcript)

    suspend fun triggerVoiceMutation(transcript: String) {
        val trimmed = transcript.trim()
        if (trimmed.isEmpty()) return
        if (QelyaIntentRouter.classify(trimmed) is IntentRoute.Clear) {
            clearSurface()
            return
        }
        if (_state.value.activeSurface !is ActiveSurface.Generated) {
            submitTelegraphicIntent(trimmed)
            return
        }
        runCatching {
            val card = bridge.dispatchVoiceMutation(trimmed, _state.value.activeEphemeralCard?.cardId)
            pushOrReplaceCard(card, clearQuery = false, recordQuery = trimmed, userPrompt = trimmed)
        }.onFailure { err ->
            _state.update { it.copy(lastErrorMessage = err.message) }
        }
    }

    suspend fun toggleSubscriptionFreeze(subscriptionId: String) {
        val currentSub = _state.value.vaultState.subscriptions.find { it.id == subscriptionId } ?: return
        val nextStatus = if (currentSub.status.isFrozen) VirtualCardStatus.Active else VirtualCardStatus.Frozen
        updateSubscriptionStatus(subscriptionId, nextStatus)
    }

    suspend fun updateSubscriptionCap(subscriptionId: String, capMinor: Long) {
        updateSubscriptionStatus(subscriptionId, VirtualCardStatus.Capped(capMinor))
    }

    private suspend fun updateSubscriptionStatus(subscriptionId: String, status: VirtualCardStatus) {
        runCatching {
            val previousSub = _state.value.vaultState.subscriptions.find { it.id == subscriptionId }
            val updated = bridge.updateSubscriptionStatus(subscriptionId, status)
            val refreshedVault = bridge.bootstrapVaultState()
            _state.update { state ->
                val wasFrozen = previousSub?.status?.isFrozen == true
                val nowFrozen = updated.status.isFrozen
                val nextReserved = if (refreshedVault.reservedBudgetMinor != state.vaultState.reservedBudgetMinor) {
                    refreshedVault.reservedBudgetMinor
                } else {
                    when {
                        !wasFrozen && nowFrozen -> max(0L, state.vaultState.reservedBudgetMinor - updated.amountMinor)
                        wasFrozen && !nowFrozen -> state.vaultState.reservedBudgetMinor + updated.amountMinor
                        else -> state.vaultState.reservedBudgetMinor
                    }
                }
                val notice = when {
                    !wasFrozen && nowFrozen -> "${updated.merchantName} gelé · +${LiquidCurrency.format(updated.amountMinor, updated.currency)} libérés"
                    wasFrozen && !nowFrozen -> "${updated.merchantName} réactivé"
                    else -> "Plafond ${updated.merchantName} mis à jour"
                }
                state.copy(
                    vaultState = state.vaultState.copy(
                        reservedBudgetMinor = nextReserved,
                        subscriptions = state.vaultState.subscriptions.map {
                            if (it.id == subscriptionId) updated else it
                        }
                    ),
                    statusNotice = notice
                )
            }
            persistCurrentState()
        }.onFailure { err ->
            _state.update { it.copy(lastErrorMessage = err.message) }
        }
    }

    suspend fun togglePrimaryCardFreeze() {
        runCatching {
            val updated = bridge.togglePrimaryCardFreeze()
            _state.update { state ->
                state.copy(
                    vaultState = state.vaultState.copy(primaryVirtualCard = updated),
                    statusNotice = if (updated.isFrozen) "Carte virtuelle gelée temporairement" else "Carte virtuelle réactivée"
                )
            }
        }
    }

    suspend fun generateSingleUseCard(merchantName: String = "Achat protégé en ligne", amountMinor: Long = 5000L) {
        runCatching {
            val card = bridge.generateSingleUseVirtualCard(merchantName, amountMinor)
            _state.update { state ->
                state.copy(
                    vaultState = state.vaultState.copy(primaryVirtualCard = card),
                    statusNotice = "Nouvelle carte à usage unique prête"
                )
            }
        }
    }

    suspend fun launchP2pTransfer(recipientName: String, amountMinor: Long, note: String) {
        runCatching {
            val card = bridge.createP2pTransferCard(recipientName, amountMinor, note)
            pushOrReplaceCard(card, clearQuery = false, recordQuery = "Envoyer à $recipientName")
        }.onFailure { err ->
            _state.update { it.copy(lastErrorMessage = err.message) }
        }
    }

    suspend fun addTimelineEvent(title: String, timeLabel: String, location: String) {
        runCatching {
            val updated = bridge.addTimelineEvent(title, timeLabel, location)
            _state.update {
                it.copy(
                    timelineState = updated,
                    statusNotice = "Moment ajouté à votre journée"
                )
            }
        }
    }

    suspend fun sendDelaySmsToContact(recipient: String = "Camille") {
        runCatching {
            val updated = bridge.sendDelaySmsResolution(recipient)
            _state.update {
                it.copy(
                    timelineState = updated,
                    statusNotice = "SMS envoyé à $recipient"
                )
            }
        }
    }

    suspend fun toggleExecutionMicroAction(projectId: String) {
        runCatching {
            val updated = bridge.toggleProjectCompletion(projectId)
            _state.update { state ->
                state.copy(
                    executionProjects = state.executionProjects.map { if (it.id == projectId) updated else it }
                )
            }
        }
    }

    suspend fun addExecutionProject(title: String, category: String, nextAction: String, dueHint: String) {
        runCatching {
            val updated = bridge.addExecutionProject(title, category, nextAction, dueHint)
            _state.update {
                it.copy(
                    executionProjects = updated,
                    statusNotice = "Projet « $title » ajouté"
                )
            }
        }
    }

    fun selectOption(cardId: Long, nodeId: String, optionId: String) {
        _state.update { state ->
            val updatedStack = state.ephemeralStack.map { card ->
                if (card.cardId != cardId) card
                else {
                    var selectedOption: SelectableOption? = null
                    val nodesWithSelection = card.nodes.map { node ->
                        if (node is PrimitiveNode.OptionSelector && node.id == nodeId) {
                            selectedOption = node.data.options.find { it.id == optionId }
                            node.copy(data = node.data.copy(selectedId = optionId))
                        } else node
                    }
                    val finalNodes = selectedOption?.let { opt ->
                        nodesWithSelection.map { node ->
                            if (node is PrimitiveNode.VerifiedPayTrigger) {
                                node.copy(
                                    data = node.data.copy(
                                        challengeId = "chg_${opt.id}_${node.data.challengeId.takeLast(4)}",
                                        merchantId = "mch_${opt.id}",
                                        merchantName = opt.title,
                                        amountMinor = opt.priceMinor,
                                        currency = opt.currency
                                    )
                                )
                            } else node
                        }
                    } ?: nodesWithSelection
                    card.copy(nodes = finalNodes)
                }
            }
            val updatedSurface = syncGeneratedSurface(state.activeSurface, updatedStack)
            state.copy(ephemeralStack = updatedStack, activeSurface = updatedSurface)
        }
    }

    fun selectTimeSlot(cardId: Long, nodeId: String, slotId: String) {
        _state.update { state ->
            val updatedStack = state.ephemeralStack.map { card ->
                if (card.cardId != cardId) card
                else card.copy(
                    nodes = card.nodes.map { node ->
                        if (node is PrimitiveNode.TimeSlotPicker && node.id == nodeId) {
                            node.copy(data = node.data.copy(selectedSlotId = slotId))
                        } else node
                    }
                )
            }
            val updatedSurface = syncGeneratedSurface(state.activeSurface, updatedStack)
            state.copy(ephemeralStack = updatedStack, activeSurface = updatedSurface)
        }
    }

    suspend fun updateSplitParticipant(cardId: Long, nodeId: String, participantId: String, newShareMinor: Long) {
        runCatching {
            val rebalanced = bridge.rebalanceSplit(cardId, participantId, newShareMinor)
            _state.update { state ->
                val updatedStack = state.ephemeralStack.map { card ->
                    if (card.cardId != cardId) card
                    else card.copy(
                        nodes = card.nodes.map { node ->
                            if (node is PrimitiveNode.SplitAllocator && node.id == nodeId) {
                                node.copy(data = rebalanced)
                            } else node
                        }
                    )
                }
                val updatedSurface = syncGeneratedSurface(state.activeSurface, updatedStack)
                state.copy(ephemeralStack = updatedStack, activeSurface = updatedSurface)
            }
        }
    }

    suspend fun actOnProactivePulse(pulseId: String) {
        runCatching {
            val (card, updatedPulses) = bridge.actOnProactivePulse(pulseId)
            _state.update { it.copy(proactivePulses = updatedPulses) }
            if (card != null) {
                pushOrReplaceCard(card, clearQuery = false, recordQuery = card.title)
            }
        }
    }

    suspend fun snoozeProactivePulse(pulseId: String) {
        runCatching {
            val updated = bridge.snoozeProactivePulse(pulseId)
            _state.update { it.copy(proactivePulses = updated, statusNotice = "Rappel reporté de 30 min") }
        }
    }

    suspend fun dismissProactivePulse(pulseId: String) {
        runCatching {
            val updated = bridge.dismissProactivePulse(pulseId)
            _state.update { it.copy(proactivePulses = updated) }
        }
    }

    suspend fun toggleProactiveRoutine(routineId: String) {
        runCatching {
            val updated = bridge.toggleProactiveRoutine(routineId)
            _state.update { it.copy(proactiveRoutines = updated) }
            persistCurrentState()
        }
    }

    suspend fun addCustomRoutine(title: String, description: String, domain: AutonomyDomain) {
        val trimmedTitle = title.trim()
        if (trimmedTitle.isEmpty()) return
        runCatching {
            val updated = bridge.addProactiveRoutine(trimmedTitle, description.trim(), domain)
            _state.update {
                it.copy(
                    proactiveRoutines = updated,
                    statusNotice = "Routine « $trimmedTitle » ajoutée"
                )
            }
            persistCurrentState()
        }
    }

    fun triggerRoutineNotification(context: Context, routineId: String): Boolean {
        val routine = _state.value.proactiveRoutines.find { it.id == routineId } ?: return false
        return QelyaNotificationHelper.postRoutineTriggered(
            context = context,
            routine = routine,
            summary = routine.description
        )
    }

    suspend fun updateGlobalAutonomy(level: AutonomyLevel) {
        runCatching {
            val updated = bridge.updateGlobalAutonomy(level)
            _state.update { it.copy(autonomyPolicy = updated, statusNotice = "Autonomie : ${level.title}") }
            persistCurrentState()
        }
    }

    suspend fun updateDomainAutonomy(domain: AutonomyDomain, level: AutonomyLevel) {
        runCatching {
            val updated = bridge.updateDomainAutonomy(domain, level)
            _state.update { it.copy(autonomyPolicy = updated) }
            persistCurrentState()
        }
    }

    suspend fun resolvePermission(requestId: String, decision: PermissionDecision) {
        runCatching {
            val (nextPerms, nextAudit, followUpCard) = bridge.resolvePermission(requestId, decision)
            val refreshedPolicy = bridge.bootstrapAutonomyPolicy()
            val nextStatus = when (decision) {
                PermissionDecision.APPROVE_ONCE -> PermissionStatus.APPROVED_ONCE
                PermissionDecision.APPROVE_ALWAYS_DOMAIN -> PermissionStatus.APPROVED_ALWAYS
                PermissionDecision.DENY -> PermissionStatus.DENIED
            }
            _state.update { state ->
                val patchedStack = state.ephemeralStack.map { card ->
                    card.copy(
                        nodes = card.nodes.map { node ->
                            if (node is PrimitiveNode.PermissionGateCard && node.data.requestId == requestId) {
                                node.copy(data = node.data.copy(status = nextStatus))
                            } else node
                        }
                    )
                }
                state.copy(
                    autonomyPolicy = refreshedPolicy,
                    pendingPermissions = nextPerms,
                    auditLog = nextAudit,
                    ephemeralStack = patchedStack,
                    activeSurface = syncGeneratedSurface(state.activeSurface, patchedStack),
                    statusNotice = decision.label
                )
            }
            persistCurrentState()
            if (followUpCard != null && decision != PermissionDecision.DENY) {
                pushOrReplaceCard(followUpCard, clearQuery = false, recordQuery = followUpCard.title)
            }
        }
    }

    suspend fun undoAuditEntry(entryId: String) {
        runCatching {
            val updated = bridge.undoAuditEntry(entryId)
            _state.update { it.copy(auditLog = updated, statusNotice = "Action annulée") }
        }
    }

    suspend fun toggleConnectedApp(serverId: String) {
        runCatching {
            val updated = bridge.toggleConnectedApp(serverId)
            _state.update { it.copy(connectedApps = updated) }
            persistCurrentState()
        }
    }

    suspend fun testConnectedApp(serverId: String) {
        runCatching {
            val card = bridge.testConnectedApp(serverId)
            pushOrReplaceCard(card, clearQuery = false, recordQuery = card.title)
        }
    }

    suspend fun registerConnectedApp(name: String, endpointUrl: String, category: String) {
        runCatching {
            val updated = bridge.registerConnectedApp(name, endpointUrl, category)
            _state.update { it.copy(connectedApps = updated, statusNotice = "$name connecté") }
            persistCurrentState()
        }
    }

    suspend fun updateSovereignRegion(region: SovereignRegion) {
        runCatching {
            val updated = bridge.updateSovereignRegion(region)
            _state.update { it.copy(authProfile = updated, statusNotice = "Données hébergées : ${region.displayName}") }
        }
    }

    suspend fun registerPasskey(deviceName: String, credentialId: String) {
        runCatching {
            val updated = bridge.registerPasskey(deviceName, credentialId)
            _state.update { it.copy(authProfile = updated, statusNotice = "Clé d'accès enregistrée") }
        }
    }

    suspend fun revokeDeviceSession(sessionId: String) {
        runCatching {
            val updated = bridge.revokeDeviceSession(sessionId)
            _state.update { it.copy(authProfile = updated, statusNotice = "Appareil déconnecté") }
        }
    }

    suspend fun authorizeAndSettlePayment(trigger: VerifiedPayTriggerData): PaymentSettlementReceipt {
        val signed = signer.signPaymentChallenge(trigger)
        val idempotencyKey = "idem_${trigger.challengeId}_${trigger.nonceHex.take(8)}"
        val receipt = bridge.submitSignedPayment(
            challenge = trigger,
            devicePublicKeyHex = signed.publicKeyHex,
            signatureHex = signed.signatureHex,
            idempotencyKey = idempotencyKey
        )
        _state.update { current ->
            val newTx = RecentTransaction(
                id = receipt.receiptId,
                merchantName = trigger.merchantName,
                amountMinor = -trigger.amountMinor,
                currency = trigger.currency,
                timestampLabel = "À l'instant",
                category = "Paiement vérifié",
                cardLast4 = current.vaultState.primaryVirtualCard.maskedPan.takeLast(4),
                location = "Paris",
                items = listOf(trigger.merchantName to trigger.amountMinor)
            )
            val updatedSpending = current.spendingHistory.toMutableList().apply {
                if (isNotEmpty()) {
                    val last = last()
                    this[lastIndex] = last.copy(amountMinor = last.amountMinor + trigger.amountMinor)
                } else {
                    add(SpendingPoint("Auj.", trigger.amountMinor, "Paiements"))
                }
            }
            current.copy(
                lastReceipt = receipt,
                lastErrorMessage = null,
                spendingHistory = updatedSpending,
                vaultState = current.vaultState.copy(
                    checkingBalanceMinor = max(0L, current.vaultState.checkingBalanceMinor - trigger.amountMinor),
                    recentTransactions = listOf(newTx) + current.vaultState.recentTransactions
                )
            )
        }
        persistCurrentState()
        return receipt
    }

    private fun syncGeneratedSurface(
        currentSurface: ActiveSurface,
        updatedStack: List<EphemeralCard>
    ): ActiveSurface {
        if (currentSurface !is ActiveSurface.Generated) return currentSurface
        val updatedCard = updatedStack.firstOrNull { it.cardId == currentSurface.card.cardId }
            ?: return currentSurface
        return ActiveSurface.Generated(updatedCard)
    }

    private fun pushOrReplaceCard(
        card: EphemeralCard,
        clearQuery: Boolean,
        recordQuery: String? = null,
        userPrompt: String? = null
    ) {
        _state.update { current ->
            val targetSurface = ActiveSurface.Generated(card)
            val sameGeneratedCard = current.activeSurface is ActiveSurface.Generated &&
                current.activeSurface.card.cardId == card.cardId
            val shouldPushHistory = current.activeSurface !is ActiveSurface.Empty &&
                current.activeSurface != targetSurface &&
                !sameGeneratedCard
            val nextSurfaceHistory = if (shouldPushHistory) {
                (current.surfaceHistory + current.activeSurface).takeLast(MAX_SURFACE_HISTORY)
            } else {
                current.surfaceHistory
            }
            val nextHistory = if (recordQuery != null) {
                val entry = CardHistoryEntry(
                    id = "hist_${card.cardId}_${System.currentTimeMillis() % 10_000L}",
                    cardId = card.cardId,
                    title = card.title,
                    subtitle = card.subtitle,
                    sourceLabel = card.sourceLabel,
                    query = recordQuery,
                    tone = card.tone,
                    timestampEpochMs = System.currentTimeMillis(),
                    pinned = false
                )
                val merged = QelyaLocalStore.appendCardHistory(current.cardHistory, entry)
                merged.firstOrNull { it.cardId == card.cardId }?.let { stored ->
                    cardCacheByHistoryId[stored.id] = card
                }
                merged
            } else {
                current.cardHistory
            }
            current.copy(
                activeSurface = targetSurface,
                surfaceHistory = nextSurfaceHistory,
                ephemeralStack = listOf(card),
                cardHistory = nextHistory,
                lastUserPrompt = userPrompt ?: current.lastUserPrompt,
                omniQueryText = if (clearQuery) "" else current.omniQueryText,
                isLiveIntentLoading = false,
                liveIntentStageLabel = null,
                lastErrorMessage = null
            )
        }
        if (recordQuery != null) {
            persistCurrentState()
        }
    }

    private fun persistCurrentState() {
        val store = persistentStore ?: return
        val current = _state.value
        val frozenIds = current.vaultState.subscriptions
            .filter { it.status.isFrozen }
            .map { it.id }
            .toSet()
        val capped = current.vaultState.subscriptions
            .mapNotNull { sub ->
                val status = sub.status
                if (status is VirtualCardStatus.Capped) sub.id to status.limitMinor else null
            }
            .toMap()
        val defaultRoutineIds = LocalLiquidCoreBridge.defaultProactiveRoutines().map { it.id }.toSet()
        val customRoutines = current.proactiveRoutines.filterNot { it.id in defaultRoutineIds }
        val routineStates = current.proactiveRoutines.associate { it.id to it.active }
        val domainLevels = current.autonomyPolicy.domainLevels.mapKeys { it.key.wireKey }.mapValues { it.value.level }
        val appStates = current.connectedApps.associate { it.serverId to it.connected }
        val fx = bridge.currentFxSnapshot()

        store.saveSnapshot(
            QelyaPersistedSnapshot(
                checkingBalanceMinor = current.vaultState.checkingBalanceMinor,
                reservedBudgetMinor = current.vaultState.reservedBudgetMinor,
                frozenSubscriptionIds = frozenIds,
                cappedSubscriptions = capped,
                customRoutines = customRoutines,
                routineActiveStates = routineStates,
                autonomyGlobalLevel = current.autonomyPolicy.globalLevel.level,
                autonomyDomainLevels = domainLevels,
                connectedAppStates = appStates,
                cardHistory = current.cardHistory,
                quizHighScore = current.quizHighScore,
                quizBestStreak = current.quizBestStreak,
                onboardingCompleted = current.onboardingCompleted,
                gatewayUrl = current.savedGatewayUrl,
                hapticsEnabled = current.hapticsEnabled,
                spendingHistory = current.spendingHistory,
                cachedFxRates = if (fx.isLive) fx.rates else emptyMap(),
                cachedFxDate = if (fx.isLive) fx.date else current.lastFxDate,
                notes = current.notes
            )
        )
    }

    private fun loadingStageForQuery(query: String): String {
        val lower = query.lowercase(Locale.FRANCE)
        return when {
            lower.contains("météo") || lower.contains("meteo") || lower.contains("pluie") || lower.contains("weather") -> "Météo en direct…"
            QelyaIntentRouter.isNewsQuery(lower) -> "Actualités Franceinfo…"
            QelyaIntentRouter.isTranslationQuery(lower) -> "Traduction en direct…"
            QelyaIntentRouter.isTravelQuery(lower) -> "Itinéraire & météo en direct…"
            QelyaIntentRouter.isRecipeQuery(lower) -> "Préparation de la recette…"
            lower.contains("usd") || lower.contains("eur") || lower.contains("yen") || lower.contains("devise") || lower.contains("convertir") -> "Taux BCE en direct…"
            lower.startsWith("qui est") || lower.startsWith("c'est quoi") || lower.startsWith("explique") || lower.startsWith("qu'est-ce") -> "Recherche Wikipédia…"
            else -> "Création de l'interface…"
        }
    }

    companion object {
        const val MAX_SURFACE_HISTORY = 8
    }
}

// MARK: - Deterministic Local Consumer Engine (Offline-First Fallback)

class LocalLiquidCoreBridge(
    private val liveData: QelyaLiveDataService = QelyaLiveDataService()
) : LiquidCoreBridge {
    private val mutex = Mutex()
    private val random = SecureRandom()
    private var vault = defaultVaultState()
    private var timeline = defaultTimelineState()
    private var projects = defaultExecutionProjects()
    private var radar = defaultSpatialRadar()
    private var pulses = defaultProactivePulses()
    private var routines = defaultProactiveRoutines()
    private var policy = defaultAutonomyPolicy()
    private var permissions = defaultPendingPermissions()
    private var auditLog = defaultAuditLog()
    private var connectedApps = defaultConnectedApps()
    private var authProfile = defaultAuthProfile()

    private val splitStore = mutableMapOf<Long, SplitAllocatorData>()
    private val receiptsByIdempotency = mutableMapOf<String, PaymentSettlementReceipt>()
    private var nextCardId = 4001L

    override suspend fun bootstrapVaultState(): VaultDeckState = mutex.withLock { vault }
    override suspend fun bootstrapTimelineState(): LivingTimelineState = mutex.withLock { timeline }
    override suspend fun bootstrapExecutionProjects(): List<ExecutionProjectItem> = mutex.withLock { projects }
    override suspend fun bootstrapSpatialRadar(): SpatialRadarState = mutex.withLock { radar }
    override suspend fun bootstrapProactivePulses(): List<ProactivePulse> = mutex.withLock { pulses }
    override suspend fun bootstrapProactiveRoutines(): List<ProactiveRoutine> = mutex.withLock { routines }
    override suspend fun bootstrapAutonomyPolicy(): AutonomyPolicy = mutex.withLock { policy }
    override suspend fun bootstrapPendingPermissions(): List<PermissionRequest> = mutex.withLock { permissions }
    override suspend fun bootstrapAuditLog(): List<AuditLogEntry> = mutex.withLock { auditLog }
    override suspend fun bootstrapConnectedApps(): List<McpAppServer> = mutex.withLock { connectedApps }
    override suspend fun bootstrapAuthProfile(): AuthUserProfile = mutex.withLock { authProfile }

    override fun currentFxSnapshot(): FxRateSnapshot = liveData.currentFxSnapshot()

    override suspend fun fetchMarkets(forceRefresh: Boolean): List<MarketAsset> =
        liveData.fetchLiveMarkets(forceRefresh)

    override suspend fun applyPersistedSnapshot(snapshot: QelyaPersistedSnapshot) = mutex.withLock {
        val hydratedSubs = vault.subscriptions.map { sub ->
            when {
                sub.id in snapshot.frozenSubscriptionIds -> sub.copy(status = VirtualCardStatus.Frozen)
                snapshot.cappedSubscriptions.containsKey(sub.id) ->
                    sub.copy(status = VirtualCardStatus.Capped(snapshot.cappedSubscriptions.getValue(sub.id)))
                else -> sub.copy(status = VirtualCardStatus.Active)
            }
        }
        vault = vault.copy(
            checkingBalanceMinor = snapshot.checkingBalanceMinor,
            reservedBudgetMinor = snapshot.reservedBudgetMinor,
            subscriptions = hydratedSubs
        )

        val mergedRoutines = (defaultProactiveRoutines() + snapshot.customRoutines)
            .distinctBy { it.id }
            .map { rt ->
                val savedActive = snapshot.routineActiveStates[rt.id]
                if (savedActive != null) rt.copy(active = savedActive) else rt
            }
        routines = mergedRoutines

        val domainLevels = policy.domainLevels.toMutableMap()
        snapshot.autonomyDomainLevels.forEach { (wireKey, level) ->
            domainLevels[AutonomyDomain.fromWire(wireKey)] = AutonomyLevel.fromInt(level)
        }
        policy = AutonomyPolicy(
            globalLevel = AutonomyLevel.fromInt(snapshot.autonomyGlobalLevel),
            domainLevels = domainLevels
        )

        if (snapshot.connectedAppStates.isNotEmpty()) {
            connectedApps = connectedApps.map { app ->
                val savedConn = snapshot.connectedAppStates[app.serverId]
                if (savedConn != null) app.copy(connected = savedConn) else app
            }
        }

        if (snapshot.cachedFxRates.isNotEmpty()) {
            liveData.seedCachedFx(snapshot.cachedFxRates, snapshot.cachedFxDate)
        }
    }

    override suspend fun dispatchTelegraphicIntent(query: String, activeCardId: Long?): EphemeralCard {
        val trimmed = query.trim()
        val lower = trimmed.lowercase(Locale.FRANCE)
        val cardId = mutex.withLock { nextCardId++ }

        // 1. Live Weather (Open-Meteo + crisp offline fallback for any city)
        if (lower.contains("météo") || lower.contains("meteo") || lower.contains("pluie") ||
            lower.contains("quel temps") || lower.startsWith("temps à") || lower.startsWith("temps a") ||
            lower.contains("weather")
        ) {
            val startedMs = System.currentTimeMillis()
            val weatherData = liveData.fetchLiveWeather(trimmed)
                ?: QelyaLiveDataService.offlineFallbackWeather(trimmed)
            val elapsed = max(12, (System.currentTimeMillis() - startedMs).toInt())
            return buildWeatherCard(cardId, weatherData, elapsed)
        }

        // 1b. Live Translator (MyMemory API + offline FR↔EN/ES/DE/IT/JA/AR dictionary)
        if (QelyaIntentRouter.isTranslationQuery(lower)) {
            val startedMs = System.currentTimeMillis()
            val translation = liveData.fetchLiveTranslation(trimmed)
            val elapsed = max(12, (System.currentTimeMillis() - startedMs).toInt())
            return buildTranslationCard(cardId, translation, elapsed)
        }

        // 1c. Live French News (Franceinfo RSS + editorial offline fallback)
        if (QelyaIntentRouter.isNewsQuery(lower)) {
            val startedMs = System.currentTimeMillis()
            val headlines = liveData.fetchLiveNews(maxItems = 6)
            val elapsed = max(14, (System.currentTimeMillis() - startedMs).toInt())
            return buildNewsCard(cardId, headlines, elapsed)
        }

        // 1d. Rich Travel Itinerary Card (live Open-Meteo weather + estimated budget + multi-day timeline)
        if (QelyaIntentRouter.isTravelQuery(lower)) {
            val startedMs = System.currentTimeMillis()
            val destination = extractTravelDestination(trimmed)
            val weatherData = liveData.fetchLiveWeather("météo $destination")
                ?: QelyaLiveDataService.offlineFallbackWeather("météo $destination")
            val elapsed = max(16, (System.currentTimeMillis() - startedMs).toInt())
            return buildTravelItineraryCard(cardId, destination, weatherData, elapsed)
        }

        // 1e. Rich Interactive Recipe Card (ingredients + steps + cooking time + one-tap timer chip)
        if (QelyaIntentRouter.isRecipeQuery(lower)) {
            return buildRecipeCard(cardId, trimmed)
        }

        // 2. Live ECB FX & Smart Math / Finance Calculator
        if (QelyaMathAndFxEngine.looksLikeCalculationQuery(trimmed)) {
            val startedMs = System.currentTimeMillis()
            val needsFx = lower.contains("usd") || lower.contains("eur") || lower.contains("gbp") ||
                lower.contains("chf") || lower.contains("jpy") || lower.contains("yen") ||
                lower.contains("xof") || lower.contains("fcfa") || lower.contains("dollar") ||
                lower.contains("devise") || lower.contains("convertir")
            val fxSnapshot = if (needsFx) liveData.fetchLiveFxRates() else liveData.currentFxSnapshot()
            val calcData = QelyaMathAndFxEngine.resolveCalculation(trimmed, fxSnapshot)
            if (calcData != null) {
                val elapsed = max(11, (System.currentTimeMillis() - startedMs).toInt())
                return buildCalculatorCard(cardId, calcData, elapsed)
            }
        }

        // 3. Expanded 5-Category Interactive Quiz & Guided Choice
        if (lower.contains("quiz") || lower.contains("test") || lower.contains("choisir") ||
            (lower.contains("guide") && (lower.contains("week") || lower.contains("choisir")))
        ) {
            val guided = lower.contains("choisir")
            val category = QelyaQuizEngine.detectCategoryFromQuery(trimmed)
            return buildQuizCard(cardId, guided = guided, category = category, shuffle = false)
        }

        // 3b. Direct P2P / Instant Payment commands (e.g., "envoyer 25€ à Camille", "payer 48€")
        QelyaIntentRouter.parseDirectPaymentIntent(trimmed)?.let { payment ->
            return createP2pTransferCard(
                recipientName = payment.recipientName,
                amountMinor = payment.amountMinor,
                note = payment.note
            )
        }

        // 4. Curated Knowledge Profiles (instant & deterministic)
        if (lower.contains("macron") || lower.contains("président") || lower.contains("president") ||
            lower.contains("elysée") || lower.contains("elysee") ||
            lower.contains("champs") || lower.contains("guide tokyo") ||
            (lower.contains("tokyo") && !lower.startsWith("qui est") && !lower.startsWith("c'est quoi") && !lower.startsWith("explique"))
        ) {
            val topic = when {
                lower.contains("macron") || lower.contains("président") || lower.contains("president") ||
                    lower.contains("elysée") || lower.contains("elysee") -> "macron"
                lower.contains("tokyo") -> "tokyo"
                else -> "champs_elysees"
            }
            return buildKnowledgeCard(cardId, topic = topic)
        }

        // 5. Structured Domain Intents (Tables, Permissions, Split, Transit, Price, Subscriptions)
        if (lower.contains("tableau") || lower.contains("comparatif") || lower.contains("forfait") || lower.contains("train")) {
            return buildDataTableCard(cardId)
        }

        if (lower.contains("permission") || lower.contains("autoris") || lower.contains("approb") || lower.contains("mail") || lower.contains("gmail")) {
            return mutex.withLock { buildPermissionCard(cardId) }
        }

        if (lower.contains("split") || lower.contains("partag") || lower.contains("addition") || lower.contains("note")) {
            return mutex.withLock { buildSplitCard(cardId) }
        }

        if (lower.contains("rer") || lower.contains("métro") || lower.contains("metro") || lower.contains("retard") || lower.contains("itinéraire") || lower.contains("rentrer")) {
            return mutex.withLock { buildTransitCard(cardId) }
        }

        if (lower.contains("prix") || lower.contains("sony") || lower.contains("casque") || lower.contains("compare")) {
            return buildVisionCard(cardId, "retail_product", trimmed)
        }

        if (lower.contains("abonnement") || lower.contains("netflix") || lower.contains("spotify")) {
            return mutex.withLock { buildSubscriptionCard(cardId) }
        }

        // 6. Live French Wikipedia Knowledge for ANY question ("Qui est ...", "C'est quoi ...", "Explique ...", etc.)
        val isLunchIntent = lower.contains("déjeuner") || lower.contains("dejeuner") || lower.contains("marais") ||
            lower.contains("manger") || lower.contains("resto") || lower.contains("restaurant") ||
            lower.contains("table") || lower.contains("dîner") || lower.contains("diner")

        val isExplicitKnowledge = lower.startsWith("qui est") || lower.startsWith("qui était") ||
            lower.startsWith("c'est quoi") || lower.startsWith("qu'est-ce") ||
            lower.startsWith("explique") || lower.startsWith("parle-moi") ||
            lower.startsWith("parle moi") || lower.contains("définition") ||
            lower.contains("definition") || lower.contains("savoir") ||
            lower.contains("histoire") || lower.contains("wikip")

        if (!isLunchIntent && (isExplicitKnowledge || trimmed.length >= 3)) {
            val startedMs = System.currentTimeMillis()
            val liveWiki = liveData.fetchLiveWikipedia(trimmed)
            if (liveWiki != null) {
                val elapsed = max(18, (System.currentTimeMillis() - startedMs).toInt())
                return buildLiveKnowledgeCard(cardId, liveWiki, elapsed)
            }
            if (isExplicitKnowledge) {
                val topicLabel = QelyaLiveDataService.extractKnowledgeTopic(trimmed)
                    .replaceFirstChar { it.titlecase(Locale.FRANCE) }
                    .ifBlank { "Savoir Qelya" }
                val fallbackKnowledge = KnowledgeCardData(
                    entityTitle = topicLabel,
                    categoryBadge = "SAVOIR · HORS LIGNE",
                    subtitle = "Fiche prête dès le retour de la connexion",
                    summary = "Qelya n'a pas pu joindre Wikipédia pour « $topicLabel » en mode hors ligne. Vérifiez votre connexion ou explorez nos fiches intégrées.",
                    imageKey = null,
                    keyFacts = listOf(
                        KeyFact("Sujet", topicLabel),
                        KeyFact("Mode", "Hors ligne")
                    ),
                    sections = listOf(
                        KnowledgeSection("Suggestions disponibles hors ligne", "Demandez « Emmanuel Macron », « Champs-Élysées », « Guide Tokyo » ou lancez un quiz interactif.")
                    ),
                    sources = listOf(KnowledgeSource("Qelya Savoir", "qelya.app")),
                    sourceBadge = "Qelya · Hors ligne",
                    isLiveSource = false
                )
                return buildLiveKnowledgeCard(cardId, fallbackKnowledge, 12)
            }
        }

        // Default flagship card: Marais Lunch Finder
        return EphemeralCard(
            cardId = cardId,
            title = "Déjeuner dans le Marais",
            subtitle = "3 tables sélectionnées · moins de 8 min à pied",
            sourceLabel = "Autour de vous",
            tone = SemanticTone.ACTION,
            nodes = listOf(
                PrimitiveNode.HeaderStat(
                    "stat_budget",
                    HeaderStatData("BUDGET REPAS", "16,00 €", "≤ 8 min à pied", "Dans le budget", SemanticTone.FINANCE)
                ),
                PrimitiveNode.SpatialMiniMap(
                    "map_marais",
                    SpatialMiniMapData(
                        centerLat = 48.8575,
                        centerLng = 2.3584,
                        zoom = 15.5,
                        routeLabel = "4 min à pied · Rue des Écouffes",
                        markers = listOf(
                            SpatialMapMarker("miznon", "Miznon Marais", 48.8576, 2.3589, 4, "14,00 €", true),
                            SpatialMapMarker("soba", "L'Atelier Soba", 48.8592, 2.3556, 6, "15,00 €", false),
                            SpatialMapMarker("belair", "Bistro Bel Air", 48.8559, 2.3612, 8, "16,00 €", false)
                        )
                    )
                ),
                PrimitiveNode.OptionSelector(
                    "opt_lunch",
                    OptionSelectorData(
                        prompt = "CHOISIR UNE TABLE",
                        selectedId = "miznon",
                        options = listOf(
                            SelectableOption("miznon", "Miznon Marais", "Pita chou-fleur · Végétarien", "4 min", "Sans attente", 1400L, "EUR"),
                            SelectableOption("soba", "L'Atelier Soba", "Soba sarrasin · Sans gluten", "6 min", "2 places", 1500L, "EUR"),
                            SelectableOption("belair", "Bistro Bel Air", "Plat du jour · Service rapide", "8 min", "Terrasse", 1600L, "EUR")
                        )
                    )
                ),
                PrimitiveNode.VerifiedPayTrigger(
                    "pay_lunch",
                    makePayTrigger("chg_lunch_$cardId", "mch_miznon", "Miznon Marais", 1400L, "EUR", "Google Pay")
                )
            ),
            latencyMs = 19,
            suggestedVoiceMutations = listOf("Version végétarienne", "Moins de 15 €", "Partager à 3")
        )
    }

    override suspend fun dispatchQuizCategory(category: QuizCategory?, shuffle: Boolean): EphemeralCard {
        val cardId = mutex.withLock { nextCardId++ }
        return buildQuizCard(cardId = cardId, guided = false, category = category, shuffle = shuffle)
    }

    override suspend fun dispatchVisionCapture(sceneId: String, ocrHint: String): EphemeralCard = mutex.withLock {
        buildVisionCard(nextCardId++, sceneId, ocrHint)
    }

    override suspend fun dispatchVoiceMutation(transcript: String, targetCardId: Long?): EphemeralCard {
        val mutatedSplit = mutex.withLock {
            val id = targetCardId ?: return@withLock null
            val existing = splitStore[id] ?: return@withLock null
            val count = max(1, existing.participants.size).toLong()
            val equal = existing.totalMinor / count
            val rem = existing.totalMinor - (equal * count)
            val updated = existing.copy(
                participants = existing.participants.mapIndexed { idx, p ->
                    p.copy(shareMinor = equal + if (idx == 0) rem else 0L, locked = false)
                }
            )
            splitStore[id] = updated
            id to updated
        }

        if (mutatedSplit != null) {
            val (cardId, split) = mutatedSplit
            return EphemeralCard(
                cardId = cardId,
                title = "Partage d'addition ajusté",
                subtitle = "« $transcript »",
                sourceLabel = "Modification vocale",
                tone = SemanticTone.FINANCE,
                nodes = listOf(
                    PrimitiveNode.AlertBanner(
                        "voice_ok",
                        AlertBannerData(
                            tone = SemanticTone.FINANCE,
                            title = "Répartition mise à jour",
                            message = "${LiquidCurrency.format(split.totalMinor, split.currency)} répartis équitablement entre ${split.participants.size} personnes.",
                            actionLabel = null,
                            actionIntent = null
                        )
                    ),
                    PrimitiveNode.SplitAllocator("split_main", split),
                    PrimitiveNode.VerifiedPayTrigger(
                        "pay_split",
                        makePayTrigger(
                            "chg_split_v_$cardId",
                            "mch_miznon_marais",
                            "Miznon Marais (Votre part)",
                            split.participants.first().shareMinor,
                            split.currency,
                            "Google Pay"
                        )
                    )
                ),
                latencyMs = 15,
                suggestedVoiceMutations = listOf("Ajouter 5 € de pourboire", "Je paie la moitié")
            )
        }
        return dispatchTelegraphicIntent(transcript, targetCardId)
    }

    override suspend fun dispatchLcbpFrame(frame: LcbpFrameEnvelope): EphemeralCard? {
        return when (frame.opCode) {
            LcbpOpCode.CARD_INIT, LcbpOpCode.COMPONENT_PATCH -> {
                val query = frame.payload.decodeToString().ifBlank { "déjeuner marais" }
                dispatchTelegraphicIntent(query, frame.cardId)
            }
            LcbpOpCode.TX_CHALLENGE -> EphemeralCard(
                cardId = frame.cardId,
                title = "Confirmation de paiement",
                subtitle = "Demande protégée en attente",
                sourceLabel = "Paiement sécurisé",
                tone = SemanticTone.FINANCE,
                nodes = listOf(
                    PrimitiveNode.VerifiedPayTrigger(
                        "pay_challenge",
                        makePayTrigger("chg_live_${frame.cardId}", "mch_verified", "Commerçant vérifié", 1400L, "EUR", "Google Pay")
                    )
                ),
                latencyMs = 11
            )
            LcbpOpCode.ACTION_BIND, LcbpOpCode.CARD_CLOSE -> null
        }
    }

    override suspend fun updateSubscriptionStatus(subscriptionId: String, status: VirtualCardStatus): SubscriptionRecord = mutex.withLock {
        val idx = vault.subscriptions.indexOfFirst { it.id == subscriptionId }
        require(idx >= 0) { "Abonnement introuvable" }
        val previous = vault.subscriptions[idx]
        val updated = previous.copy(status = status)
        val wasFrozen = previous.status.isFrozen
        val nowFrozen = updated.status.isFrozen
        val nextReserved = when {
            !wasFrozen && nowFrozen -> max(0L, vault.reservedBudgetMinor - previous.amountMinor)
            wasFrozen && !nowFrozen -> vault.reservedBudgetMinor + previous.amountMinor
            else -> vault.reservedBudgetMinor
        }
        vault = vault.copy(
            reservedBudgetMinor = nextReserved,
            subscriptions = vault.subscriptions.toMutableList().apply { this[idx] = updated }
        )
        updated
    }

    override suspend fun togglePrimaryCardFreeze(): SingleUseVirtualCard = mutex.withLock {
        val toggled = vault.primaryVirtualCard.copy(isFrozen = !vault.primaryVirtualCard.isFrozen)
        vault = vault.copy(primaryVirtualCard = toggled)
        toggled
    }

    override suspend fun generateSingleUseVirtualCard(merchantName: String, amountMinor: Long): SingleUseVirtualCard = mutex.withLock {
        val last4 = (1000 + random.nextInt(8999)).toString()
        val cvv = (100 + random.nextInt(899)).toString()
        val generated = SingleUseVirtualCard(
            cardId = "vc_${UUID.randomUUID().toString().take(8)}",
            holderName = authProfile.displayName,
            merchantName = merchantName,
            maskedPan = "4532 •••• •••• $last4",
            fullPan = "4532 8914 2204 $last4",
            cvv = cvv,
            expiry = "08/29",
            exactAmountMinor = amountMinor,
            currency = "EUR",
            isFrozen = false
        )
        vault = vault.copy(primaryVirtualCard = generated)
        generated
    }

    override suspend fun createP2pTransferCard(recipientName: String, amountMinor: Long, note: String): EphemeralCard = mutex.withLock {
        val cardId = nextCardId++
        EphemeralCard(
            cardId = cardId,
            title = "Envoyer à $recipientName",
            subtitle = if (note.isBlank()) "Virement instantané sans frais" else "Note : $note",
            sourceLabel = "Argent · Envoi rapide",
            tone = SemanticTone.FINANCE,
            nodes = listOf(
                PrimitiveNode.HeaderStat(
                    "stat_p2p",
                    HeaderStatData("MONTANT", LiquidCurrency.format(amountMinor, "EUR"), "Instantané · 0 € frais", "Vérifié", SemanticTone.FINANCE)
                ),
                PrimitiveNode.VerifiedPayTrigger(
                    "pay_p2p",
                    makePayTrigger("chg_p2p_$cardId", "p2p_${recipientName.lowercase(Locale.FRANCE)}", recipientName, amountMinor, "EUR", "Virement instantané")
                )
            ),
            latencyMs = 12,
            suggestedVoiceMutations = listOf("Arrondir à l'euro supérieur", "Ajouter 5 €")
        )
    }

    override suspend fun addTimelineEvent(title: String, timeLabel: String, location: String): LivingTimelineState = mutex.withLock {
        val item = TimelineEventItem(
            id = "evt_${UUID.randomUUID().toString().take(6)}",
            timeLabel = timeLabel.ifBlank { "17:00" },
            title = title.trim(),
            location = location.ifBlank { "Paris" },
            transitMarginMin = 12,
            status = SemanticTone.ACTION,
            correctiveAction = null
        )
        timeline = timeline.copy(
            events = (timeline.events + item).sortedBy { it.timeLabel }
        )
        timeline
    }

    override suspend fun sendDelaySmsResolution(recipient: String): LivingTimelineState = mutex.withLock {
        timeline = timeline.copy(
            smsSentPreview = "SMS envoyé à $recipient · « RER A perturbé, je passe par la Ligne 14 — j'arrive vers 13h08 ! »"
        )
        timeline
    }

    override suspend fun toggleProjectCompletion(projectId: String): ExecutionProjectItem = mutex.withLock {
        val idx = projects.indexOfFirst { it.id == projectId }
        require(idx >= 0) { "Projet introuvable" }
        val current = projects[idx]
        val nextDone = !current.completed
        val updated = current.copy(
            completed = nextDone,
            progressPct = if (nextDone) 100 else min(85, max(25, current.progressPct - 15))
        )
        projects = projects.toMutableList().apply { this[idx] = updated }
        updated
    }

    override suspend fun addExecutionProject(
        title: String,
        category: String,
        nextMicroAction: String,
        dueHint: String
    ): List<ExecutionProjectItem> = mutex.withLock {
        val created = ExecutionProjectItem(
            id = "prj_${UUID.randomUUID().toString().take(6)}",
            title = title.trim(),
            category = category.ifBlank { "Personnel" },
            progressPct = 15,
            nextMicroAction = nextMicroAction.ifBlank { "Définir la première étape de 15 min" },
            dueHint = dueHint.ifBlank { "Cette semaine" },
            completed = false
        )
        projects = listOf(created) + projects
        projects
    }

    override suspend fun rebalanceSplit(cardId: Long, participantId: String, newShareMinor: Long): SplitAllocatorData = mutex.withLock {
        val current = splitStore[cardId] ?: error("Partage introuvable")
        val targetIdx = current.participants.indexOfFirst { it.id == participantId }
        require(targetIdx >= 0) { "Participant introuvable" }

        val clamped = newShareMinor.coerceIn(0L, current.totalMinor)
        val mutable = current.participants.toMutableList()
        mutable[targetIdx] = mutable[targetIdx].copy(shareMinor = clamped, locked = true)

        val otherIndices = mutable.indices.filter { it != targetIdx }
        val remaining = current.totalMinor - clamped
        if (otherIndices.isNotEmpty()) {
            val base = remaining / otherIndices.size.toLong()
            val rem = remaining - (base * otherIndices.size.toLong())
            otherIndices.forEachIndexed { offset, idx ->
                mutable[idx] = mutable[idx].copy(shareMinor = base + if (offset == 0) rem else 0L)
            }
        }
        val rebalanced = current.copy(participants = mutable)
        splitStore[cardId] = rebalanced
        rebalanced
    }

    override suspend fun actOnProactivePulse(pulseId: String): Pair<EphemeralCard?, List<ProactivePulse>> {
        val pulse = mutex.withLock { pulses.find { it.pulseId == pulseId } } ?: return null to pulses
        val card = if (pulse.risk != ActionRiskLevel.LOW && policy.levelFor(pulse.domain).level < AutonomyLevel.AUTO_SAFE.level) {
            mutex.withLock {
                val cardId = nextCardId++
                EphemeralCard(
                    cardId = cardId,
                    title = "Validation requise",
                    subtitle = pulse.sourceApp,
                    sourceLabel = "Autonomie IA",
                    tone = SemanticTone.ALERT,
                    nodes = listOf(
                        PrimitiveNode.PermissionGateCard(
                            "perm_${pulse.pulseId}",
                            PermissionGateCardData(
                                requestId = "req_${pulse.pulseId}",
                                domain = pulse.domain,
                                appName = pulse.sourceApp,
                                actionTitle = pulse.suggestedActionLabel,
                                reasoning = pulse.reasoning,
                                impactSummary = pulse.impactSummary,
                                riskLevel = pulse.risk,
                                reversible = pulse.reversible,
                                dataAccessed = pulse.dataAccessed,
                                currentAutonomyLevel = policy.levelFor(pulse.domain).level,
                                status = PermissionStatus.PENDING,
                                actionCommand = pulse.actionCommand
                            )
                        )
                    ),
                    latencyMs = 14
                )
            }
        } else {
            dispatchTelegraphicIntent(pulse.actionCommand, null)
        }

        val updatedPulses = mutex.withLock {
            pulses = pulses.map {
                if (it.pulseId == pulseId) it.copy(status = PulseStatus.EXECUTED) else it
            }
            pulses
        }
        return card to updatedPulses
    }

    override suspend fun snoozeProactivePulse(pulseId: String): List<ProactivePulse> = mutex.withLock {
        pulses = pulses.map { if (it.pulseId == pulseId) it.copy(status = PulseStatus.SNOOZED) else it }
        pulses
    }

    override suspend fun dismissProactivePulse(pulseId: String): List<ProactivePulse> = mutex.withLock {
        pulses = pulses.map { if (it.pulseId == pulseId) it.copy(status = PulseStatus.DISMISSED) else it }
        pulses
    }

    override suspend fun toggleProactiveRoutine(routineId: String): List<ProactiveRoutine> = mutex.withLock {
        routines = routines.map { if (it.id == routineId) it.copy(active = !it.active) else it }
        routines
    }

    override suspend fun addProactiveRoutine(
        title: String,
        description: String,
        domain: AutonomyDomain
    ): List<ProactiveRoutine> = mutex.withLock {
        val created = ProactiveRoutine(
            id = "rt_custom_${UUID.randomUUID().toString().take(6)}",
            title = title.trim(),
            description = description.ifBlank { "Routine personnalisée active sur votre appareil." },
            domain = domain,
            active = true
        )
        routines = routines + created
        routines
    }

    override suspend fun updateGlobalAutonomy(level: AutonomyLevel): AutonomyPolicy = mutex.withLock {
        policy = policy.copy(globalLevel = level)
        policy
    }

    override suspend fun updateDomainAutonomy(domain: AutonomyDomain, level: AutonomyLevel): AutonomyPolicy = mutex.withLock {
        policy = policy.copy(domainLevels = policy.domainLevels + (domain to level))
        policy
    }

    override suspend fun resolvePermission(
        requestId: String,
        decision: PermissionDecision
    ): Triple<List<PermissionRequest>, List<AuditLogEntry>, EphemeralCard?> {
        val req = mutex.withLock {
            val found = permissions.find { it.requestId == requestId }
            val nextStatus = when (decision) {
                PermissionDecision.APPROVE_ONCE -> PermissionStatus.APPROVED_ONCE
                PermissionDecision.APPROVE_ALWAYS_DOMAIN -> PermissionStatus.APPROVED_ALWAYS
                PermissionDecision.DENY -> PermissionStatus.DENIED
            }
            permissions = permissions.map {
                if (it.requestId == requestId) it.copy(status = nextStatus) else it
            }
            if (decision == PermissionDecision.APPROVE_ALWAYS_DOMAIN && found != null) {
                policy = policy.copy(domainLevels = policy.domainLevels + (found.domain to AutonomyLevel.AUTO_TRUSTED))
            }
            val logEntry = AuditLogEntry(
                entryId = "aud_${UUID.randomUUID().toString().take(6)}",
                timestampLabel = "À l'instant",
                domain = found?.domain ?: AutonomyDomain.PROACTIVE,
                appName = found?.appName ?: "Assistant",
                actionTitle = found?.actionTitle ?: "Décision de permission",
                outcomeLabel = decision.label,
                reversible = found?.reversible ?: true
            )
            auditLog = listOf(logEntry) + auditLog
            found
        }
        val card = if (req != null && decision != PermissionDecision.DENY) {
            dispatchTelegraphicIntent(req.actionCommand, null)
        } else null
        return Triple(permissions, auditLog, card)
    }

    override suspend fun undoAuditEntry(entryId: String): List<AuditLogEntry> = mutex.withLock {
        auditLog = auditLog.map {
            if (it.entryId == entryId) it.copy(undone = true, outcomeLabel = "Annulée") else it
        }
        auditLog
    }

    override suspend fun toggleConnectedApp(serverId: String): List<McpAppServer> = mutex.withLock {
        connectedApps = connectedApps.map {
            if (it.serverId == serverId) it.copy(connected = !it.connected) else it
        }
        connectedApps
    }

    override suspend fun testConnectedApp(serverId: String): EphemeralCard {
        val app = mutex.withLock {
            connectedApps = connectedApps.map {
                if (it.serverId == serverId) it.copy(callCount = it.callCount + 1) else it
            }
            connectedApps.find { it.serverId == serverId }
        }
        return dispatchTelegraphicIntent(app?.sampleIntent ?: "météo paris", null)
    }

    override suspend fun registerConnectedApp(name: String, endpointUrl: String, category: String): List<McpAppServer> = mutex.withLock {
        val created = McpAppServer(
            serverId = "app_${UUID.randomUUID().toString().take(6)}",
            name = name.trim(),
            category = category.ifBlank { "Productivité" },
            description = "Service connecté personnel · Synchronisation en temps réel",
            endpointUrl = endpointUrl.trim(),
            connected = true,
            builtin = false,
            scopes = listOf("Lecture seule", "Cartes contextuelles"),
            tools = listOf(McpToolSpec("sync", "Aperçu rapide", "Affiche un résumé sous forme de carte", isWrite = false)),
            sampleIntent = "tableau comparatif",
            callCount = 0
        )
        connectedApps = connectedApps + created
        connectedApps
    }

    override suspend fun updateSovereignRegion(region: SovereignRegion): AuthUserProfile = mutex.withLock {
        authProfile = authProfile.copy(region = region)
        authProfile
    }

    override suspend fun registerPasskey(deviceName: String, credentialId: String): AuthUserProfile = mutex.withLock {
        val newPasskey = PasskeyRecord(
            credentialId = credentialId,
            deviceName = deviceName,
            createdAtLabel = "Aujourd'hui",
            lastUsedLabel = "À l'instant",
            hardwareBacked = true
        )
        authProfile = authProfile.copy(passkeys = listOf(newPasskey) + authProfile.passkeys)
        authProfile
    }

    override suspend fun revokeDeviceSession(sessionId: String): AuthUserProfile = mutex.withLock {
        authProfile = authProfile.copy(sessions = authProfile.sessions.filterNot { it.sessionId == sessionId })
        authProfile
    }

    override suspend fun submitSignedPayment(
        challenge: VerifiedPayTriggerData,
        devicePublicKeyHex: String,
        signatureHex: String,
        idempotencyKey: String
    ): PaymentSettlementReceipt = mutex.withLock {
        receiptsByIdempotency[idempotencyKey]?.let { return@withLock it }
        require(devicePublicKeyHex.isNotBlank() && signatureHex.length >= 64) {
            "Signature biométrique invalide"
        }
        val receipt = PaymentSettlementReceipt(
            receiptId = "RECU-${UUID.randomUUID().toString().take(6).uppercase(Locale.US)}",
            challengeId = challenge.challengeId,
            merchantName = challenge.merchantName,
            amountMinor = challenge.amountMinor,
            currency = challenge.currency,
            settledAtEpoch = System.currentTimeMillis() / 1000L,
            signaturePreviewHex = signatureHex.take(12),
            rail = challenge.rail
        )
        vault = vault.copy(checkingBalanceMinor = max(0L, vault.checkingBalanceMinor - challenge.amountMinor))
        receiptsByIdempotency[idempotencyKey] = receipt
        receipt
    }

    // MARK: - Rich Card Builders (All 21 Primitives Covered)

    private fun buildWeatherCard(
        cardId: Long,
        weatherData: WeatherWidgetData,
        latencyMs: Int
    ): EphemeralCard = EphemeralCard(
        cardId = cardId,
        title = "Météo à ${weatherData.city}",
        subtitle = "${weatherData.country} · ${weatherData.condition}",
        sourceLabel = weatherData.sourceBadge,
        tone = SemanticTone.ACTION,
        nodes = listOf(
            PrimitiveNode.WeatherWidget("wx_${weatherData.city.lowercase(Locale.US)}", weatherData),
            PrimitiveNode.ActionChipRow(
                "wx_chips",
                listOf(
                    ActionChipItem("c_dakar", "Météo Dakar", "météo dakar", SemanticTone.ACTION),
                    ActionChipItem("c_tokyo", "Météo Tokyo", "météo tokyo", SemanticTone.ACTION),
                    ActionChipItem("c_rer", "Trafic RER A", "rer itinéraire", SemanticTone.ALERT)
                )
            )
        ),
        latencyMs = latencyMs,
        suggestedVoiceMutations = listOf("Et à Dakar ?", "Et Lyon ?", "Météo à Tokyo")
    )

    private fun buildNewsCard(
        cardId: Long,
        headlines: List<NewsHeadline>,
        latencyMs: Int
    ): EphemeralCard {
        val isLive = headlines.any { it.isLive }
        val sourceLabel = if (isLive) "Franceinfo · En direct" else "Franceinfo · Hors ligne"
        val items = headlines.mapIndexed { idx, item ->
            FilteredListItem(
                id = "news_$idx",
                title = item.title,
                subtitle = item.summary,
                priceLabel = item.publishedAt,
                tags = listOf(if (item.isLive) "En direct" else "Sélection", "Franceinfo"),
                compatible = true
            )
        }
        return EphemeralCard(
            cardId = cardId,
            title = "Actualités à la une",
            subtitle = "${headlines.size} dépêches vérifiées · Franceinfo",
            sourceLabel = sourceLabel,
            tone = SemanticTone.ACTION,
            nodes = listOf(
                PrimitiveNode.HeaderStat(
                    "stat_news",
                    HeaderStatData(
                        title = "FIL D'ACTUALITÉ",
                        value = "${headlines.size} titres",
                        unit = if (isLive) "Flux RSS en direct" else "Édition hors ligne",
                        deltaBadge = if (isLive) "Direct" else "Hors ligne",
                        tone = SemanticTone.ACTION
                    )
                ),
                PrimitiveNode.FilteredList(
                    "list_news",
                    FilteredListData(
                        heading = "DERNIÈRES DÉPÊCHES",
                        filterTags = listOf("En direct", "Franceinfo"),
                        items = items
                    )
                ),
                PrimitiveNode.ActionChipRow(
                    "news_chips",
                    listOf(
                        ActionChipItem("n_wx", "Météo Paris", "météo paris", SemanticTone.ACTION),
                        ActionChipItem("n_mkt", "Marchés Crypto", "marchés crypto", SemanticTone.FINANCE),
                        ActionChipItem("n_quiz", "Quiz Culture G", "quiz culture g", SemanticTone.ACTION)
                    )
                )
            ),
            latencyMs = latencyMs,
            suggestedVoiceMutations = listOf("Météo à Paris", "Marchés crypto", "Quiz actualité")
        )
    }

    private fun buildTranslationCard(
        cardId: Long,
        result: TranslationResult,
        latencyMs: Int
    ): EphemeralCard {
        val sourceBadge = if (result.isLive) "MyMemory · En direct" else "Dictionnaire Qelya · Hors ligne"
        val keyFacts = buildList {
            add(KeyFact("Original", result.sourceText))
            add(KeyFact("Traduction (${result.targetLangLabel})", result.translatedText))
            if (!result.pronunciationHint.isNullOrBlank()) {
                add(KeyFact("Prononciation", result.pronunciationHint))
            }
            add(KeyFact("Paire", "${result.sourceLang.uppercase(Locale.US)} → ${result.targetLang.uppercase(Locale.US)}"))
        }
        val otherTargets = listOf("anglais", "espagnol", "japonais", "arabe", "allemand")
            .filterNot { it.equals(result.targetLangLabel, ignoreCase = true) }
            .take(3)
        val chips = otherTargets.mapIndexed { idx, lang ->
            ActionChipItem(
                id = "tr_$idx",
                label = "En ${lang.replaceFirstChar { it.titlecase(Locale.FRANCE) }}",
                intentCommand = "traduis ${result.sourceText} en $lang",
                tone = SemanticTone.ACTION
            )
        }
        return EphemeralCard(
            cardId = cardId,
            title = "Traduction · ${result.targetLangLabel}",
            subtitle = "« ${result.sourceText} »",
            sourceLabel = sourceBadge,
            tone = SemanticTone.ACTION,
            nodes = listOf(
                PrimitiveNode.HeaderStat(
                    "stat_tr",
                    HeaderStatData(
                        title = result.targetLangLabel.uppercase(Locale.FRANCE),
                        value = result.translatedText,
                        unit = result.pronunciationHint ?: "${result.sourceLang.uppercase(Locale.US)} → ${result.targetLang.uppercase(Locale.US)}",
                        deltaBadge = if (result.isLive) "En direct" else "Hors ligne",
                        tone = SemanticTone.ACTION
                    )
                ),
                PrimitiveNode.KnowledgeCard(
                    "know_tr",
                    KnowledgeCardData(
                        entityTitle = result.translatedText,
                        categoryBadge = "TRADUCTEUR · ${result.targetLangLabel.uppercase(Locale.FRANCE)}",
                        subtitle = "Phrase source : « ${result.sourceText} »",
                        summary = result.pronunciationHint
                            ?: "Traduction instantanée vers ${result.targetLangLabel} prête à partager ou copier.",
                        imageKey = null,
                        keyFacts = keyFacts,
                        sections = listOf(
                            KnowledgeSection(
                                "Usage rapide",
                                "Tapez une autre langue ci-dessous pour traduire immédiatement la même phrase."
                            )
                        ),
                        sources = listOf(KnowledgeSource(sourceBadge, "mymemory.translated.net")),
                        sourceBadge = sourceBadge,
                        isLiveSource = result.isLive
                    )
                ),
                PrimitiveNode.ActionChipRow("tr_chips", chips)
            ),
            latencyMs = latencyMs,
            suggestedVoiceMutations = listOf(
                "Traduis ${result.sourceText} en espagnol",
                "Traduis ${result.sourceText} en japonais"
            )
        )
    }

    private fun extractTravelDestination(rawQuery: String): String {
        var cleaned = rawQuery.trim()
        val prefixes = listOf(
            "voyage à ", "voyage a ", "voyage au ", "voyage en ",
            "week-end à ", "week-end a ", "weekend à ", "weekend a ",
            "séjour à ", "sejour à ", "séjour a ", "sejour a ",
            "itinéraire à ", "itineraire à ", "itinéraire a ", "itineraire a ",
            "itinéraire ", "itineraire ", "visiter ", "trip to "
        )
        val lower = cleaned.lowercase(Locale.FRANCE)
        for (prefix in prefixes) {
            val idx = lower.indexOf(prefix)
            if (idx >= 0) {
                cleaned = cleaned.substring(idx + prefix.length).trim()
                break
            }
        }
        cleaned = cleaned
            .replace(Regex("""(?i)\b(\d+\s*jours?|en\s+\d+\s*jours?|pas\s+cher|famille)\b"""), "")
            .trim(' ', '?', '!', '.', ',', ':', ';')
        return cleaned.ifBlank { "Tokyo" }
            .split(Regex("""\s+"""))
            .joinToString(" ") { part -> part.replaceFirstChar { it.titlecase(Locale.FRANCE) } }
    }

    private data class TravelTemplate(
        val city: String,
        val country: String,
        val durationLabel: String,
        val budgetDisplay: String,
        val budgetDetail: String,
        val currencyChip: String?,
        val days: List<List<String>>
    )

    private fun buildTravelItineraryCard(
        cardId: Long,
        destination: String,
        weatherData: WeatherWidgetData,
        latencyMs: Int
    ): EphemeralCard {
        val key = destination.lowercase(Locale.FRANCE)
        val template = when {
            key.contains("tokyo") -> TravelTemplate(
                city = "Tokyo",
                country = "Japon",
                durationLabel = "3 jours · Essentiel",
                budgetDisplay = "1 450 €",
                budgetDetail = "Vol A/R + Hôtel 3 nuits + Suica & repas",
                currencyChip = "100 EUR en JPY",
                days = listOf(
                    listOf("Jour 1", "Asakusa & Sensō-ji", "Croisière Sumida + Shibuya Sky", "Izakaya à Omoide Yokocho"),
                    listOf("Jour 2", "Sanctuaire Meiji & Harajuku", "Omotesandō & Nezu Museum", "Ramen & vue de nuit à Shinjuku"),
                    listOf("Jour 3", "Marché de Tsukiji", "Jardins impériaux & Ginza", "Dîner sushi comptoir à Daikanyama")
                )
            )
            key.contains("rome") || key.contains("roma") -> TravelTemplate(
                city = "Rome",
                country = "Italie",
                durationLabel = "Week-end · 3 jours",
                budgetDisplay = "540 €",
                budgetDetail = "Vol A/R + Boutique hôtel + Trattorias",
                currencyChip = null,
                days = listOf(
                    listOf("Jour 1", "Colisée & Forum Romain", "Fontaine de Trevi & Panthéon", "Carbonara dans le Trastevere"),
                    listOf("Jour 2", "Vatican & Chapelle Sixtine", "Château Saint-Ange & Piazza Navona", "Aperitivo sur les toits de Monti"),
                    listOf("Jour 3", "Villa Borghèse & Pincio", "Marché Campo de' Fiori", "Gelato artisanal avant le retour")
                )
            )
            key.contains("lisbonne") || key.contains("lisboa") || key.contains("lisbon") -> TravelTemplate(
                city = "Lisbonne",
                country = "Portugal",
                durationLabel = "3 jours · Soleil & Collines",
                budgetDisplay = "490 €",
                budgetDetail = "Vol A/R + Hôtel Baixa + Tram 28 & Pastéis",
                currencyChip = null,
                days = listOf(
                    listOf("Jour 1", "Tram 28 & Alfama", "Château Saint-Georges & Miradouros", "Dîner Fado & poissons grillés"),
                    listOf("Jour 2", "Tour de Belém & Pastéis", "LX Factory & Pont du 25 Avril", "Coucher de soleil au bord du Tage"),
                    listOf("Jour 3", "Chiado & Ascenseur Santa Justa", "Time Out Market & Bairro Alto", "Balade à Príncipe Real")
                )
            )
            key.contains("marrakech") -> TravelTemplate(
                city = "Marrakech",
                country = "Maroc",
                durationLabel = "3 jours · Médina & Atlas",
                budgetDisplay = "520 €",
                budgetDetail = "Vol A/R + Riad Médina + Excursions",
                currencyChip = null,
                days = listOf(
                    listOf("Jour 1", "Jardin Majorelle & Musée YSL", "Souks & Palais de la Bahia", "Dîner rooftop place Jemaa el-Fna"),
                    listOf("Jour 2", "Médersa Ben Youssef", "Hammam traditionnel & thé à la menthe", "Tajine dans le quartier Guéliz"),
                    listOf("Jour 3", "Escapade désert d'Agafay", "Déjeuner panoramique face à l'Atlas", "Derniers achats artisanaux")
                )
            )
            key.contains("dakar") -> TravelTemplate(
                city = "Dakar",
                country = "Sénégal",
                durationLabel = "3 jours · Atlantique & Culture",
                budgetDisplay = "780 €",
                budgetDetail = "Vol A/R + Hôtel Almadies + Île de Gorée",
                currencyChip = "100 EUR en XOF",
                days = listOf(
                    listOf("Jour 1", "Traversée vers l'Île de Gorée", "Maison des Esclaves & ruelles ocre", "Thiéboudienne face à l'océan"),
                    listOf("Jour 2", "Monument de la Renaissance", "Musée des Civilisations Noires", "Coucher de soleil aux Almadies"),
                    listOf("Jour 3", "Marché artisanal de Soumbédioune", "Île de Ngor en pirogue", "Musique live & dîner Corniche")
                )
            )
            else -> TravelTemplate(
                city = destination,
                country = weatherData.country,
                durationLabel = "3 jours · Découverte",
                budgetDisplay = "620 €",
                budgetDetail = "Transport + Hôtel central + Repas estimés",
                currencyChip = null,
                days = listOf(
                    listOf("Jour 1", "Centre historique & monuments clés", "Quartier piéton & cafés locaux", "Dîner spécialité régionale"),
                    listOf("Jour 2", "Musée phare & architecture", "Parc panoramique & marché couvert", "Soirée quartier animé"),
                    listOf("Jour 3", "Balade matinale hors des sentiers", "Boutiques artisanales & brunch", "Retour en fin d'après-midi")
                )
            )
        }

        val chips = buildList {
            add(ActionChipItem("trv_wx", "Météo ${template.city}", "météo ${template.city}", SemanticTone.ACTION))
            if (template.currencyChip != null) {
                add(ActionChipItem("trv_fx", "Convertir devise", template.currencyChip, SemanticTone.FINANCE))
            }
            add(ActionChipItem("trv_note", "Enregistrer en note", "note : Préparer voyage à ${template.city}", SemanticTone.ACTION))
        }

        return EphemeralCard(
            cardId = cardId,
            title = "Voyage à ${template.city}",
            subtitle = "${template.country} · ${template.durationLabel}",
            sourceLabel = if (weatherData.isLiveSource) "Qelya Voyage · Météo en direct" else "Qelya Voyage",
            tone = SemanticTone.ACTION,
            nodes = listOf(
                PrimitiveNode.HeaderStat(
                    "stat_travel",
                    HeaderStatData(
                        title = "BUDGET ESTIMÉ (${template.durationLabel.uppercase(Locale.FRANCE)})",
                        value = template.budgetDisplay,
                        unit = template.budgetDetail,
                        deltaBadge = "${weatherData.tempC}°C sur place",
                        tone = SemanticTone.FINANCE
                    )
                ),
                PrimitiveNode.WeatherWidget("wx_travel", weatherData),
                PrimitiveNode.DataTable(
                    "tbl_travel",
                    DataTableData(
                        caption = "Itinéraire recommandé jour par jour",
                        columns = listOf("Jour", "Matin", "Après-midi", "Soir"),
                        rows = template.days,
                        highlightRow = 0
                    )
                ),
                PrimitiveNode.ActionChipRow("travel_chips", chips)
            ),
            latencyMs = latencyMs,
            suggestedVoiceMutations = listOf(
                "Météo à ${template.city}",
                "Note : réserver vol ${template.city}"
            )
        )
    }

    private data class RecipeSpec(
        val title: String,
        val originBadge: String,
        val totalTimeLabel: String,
        val cookMinutes: Int,
        val servingsLabel: String,
        val ingredients: List<FilteredListItem>,
        val steps: List<List<String>>
    )

    private fun buildRecipeCard(cardId: Long, rawQuery: String): EphemeralCard {
        val lower = rawQuery.lowercase(Locale.FRANCE)
        val recipe = when {
            lower.contains("carbonara") -> RecipeSpec(
                title = "Spaghetti alla Carbonara",
                originBadge = "ITALIE · RECETTE AUTHENTIQUE (SANS CRÈME)",
                totalTimeLabel = "25 min",
                cookMinutes = 11,
                servingsLabel = "4 pers. · Facile",
                ingredients = listOf(
                    FilteredListItem("ing_1", "Spaghetti ou Rigatoni", "Pâtes au bronze al dente", "400 g", listOf("Base"), true),
                    FilteredListItem("ing_2", "Guanciale", "Coupé en lardons épais", "150 g", listOf("Frais"), true),
                    FilteredListItem("ing_3", "Jaunes d'œufs frais", "4 jaunes + 1 œuf entier", "5 pièces", listOf("Frais"), true),
                    FilteredListItem("ing_4", "Pecorino Romano AOP", "Fraîchement râpé fin", "100 g", listOf("Frais"), true),
                    FilteredListItem("ing_5", "Poivre noir concassé", "Torréfié à sec", "2 c. à café", listOf("Épices"), true)
                ),
                steps = listOf(
                    listOf("1 · 4 min", "Saisir le guanciale", "Faire dorer à feu moyen sans huile jusqu'à ce qu'il soit croustillant."),
                    listOf("2 · 3 min", "Crème œufs-pecorino", "Mélanger jaunes, pecorino râpé, poivre concassé et 2 c. à s. d'eau de cuisson."),
                    listOf("3 · 11 min", "Cuire les pâtes", "Cuire al dente dans une eau peu salée (le pecorino et le guanciale salent déjà)."),
                    listOf("4 · 2 min", "Émulsion hors du feu", "Mélanger pâtes, guanciale et crème d'œufs HORS DU FEU avec un peu d'eau amidonnée.")
                )
            )
            lower.contains("thiéboudienne") || lower.contains("thieboudienne") || lower.contains("ceebu") -> RecipeSpec(
                title = "Thiéboudienne (Ceebu Jën)",
                originBadge = "SÉNÉGAL · PLAT NATIONAL",
                totalTimeLabel = "1h15",
                cookMinutes = 45,
                servingsLabel = "6 pers. · Traditionnel",
                ingredients = listOf(
                    FilteredListItem("ing_1", "Mérou ou Thiof frais", "Coupé en gros darnes, farci au roff", "1,2 kg", listOf("Frais"), true),
                    FilteredListItem("ing_2", "Riz brisé parfumé", "Lavé 3 fois puis précuit vapeur", "750 g", listOf("Base"), true),
                    FilteredListItem("ing_3", "Légumes du marché", "Manioc, patate douce, carotte, chou, aubergine", "1,5 kg", listOf("Frais"), true),
                    FilteredListItem("ing_4", "Concentré de tomate & oignons", "Base de la sauce rouge mijotée", "140 g", listOf("Base"), true),
                    FilteredListItem("ing_5", "Roff (persil, ail, piment, yett)", "Farce aromatique & poisson séché", "1 bouquet", listOf("Épices"), true)
                ),
                steps = listOf(
                    listOf("1 · 15 min", "Préparer le roff", "Piler persil, ail, piment et poivre ; inciser le poisson et le farcir généreusement."),
                    listOf("2 · 15 min", "Saisir & sauce tomate", "Dorer le poisson puis faire revenir oignons, concentré de tomate, yett et 1,5 L d'eau."),
                    listOf("3 · 30 min", "Mijoter les légumes", "Ajouter manioc, carottes, chou, patate douce et poisson ; retirer dès qu'ils sont tendres."),
                    listOf("4 · 20 min", "Cuire le riz brisé", "Verser le riz dans le bouillon filtré et cuire à feu doux à couvert jusqu'à absorption.")
                )
            )
            lower.contains("crêpe") || lower.contains("crepe") -> RecipeSpec(
                title = "Crêpes légères maison",
                originBadge = "BRETAGNE · PÂTE INRATABLE",
                totalTimeLabel = "30 min",
                cookMinutes = 15,
                servingsLabel = "15 crêpes · Facile",
                ingredients = listOf(
                    FilteredListItem("ing_1", "Farine de blé T45", "Tamisées pour zéro grumeau", "250 g", listOf("Base"), true),
                    FilteredListItem("ing_2", "Œufs entiers", "À température ambiante", "3 pièces", listOf("Frais"), true),
                    FilteredListItem("ing_3", "Lait demi-écrémé", "Versé progressivement", "50 cl", listOf("Frais"), true),
                    FilteredListItem("ing_4", "Beurre demi-sel fondu", "Pour le moelleux", "40 g", listOf("Frais"), true),
                    FilteredListItem("ing_5", "Vanille ou fleur d'oranger", "Parfum léger + 2 c. à s. sucre", "1 c. à soupe", listOf("Épices"), true)
                ),
                steps = listOf(
                    listOf("1 · 5 min", "Puits de farine", "Mélanger farine et sucre, incorporer les œufs au fouet depuis le centre."),
                    listOf("2 · 5 min", "Délayer au lait", "Verser le lait en filet pour obtenir une pâte fluide, puis ajouter le beurre fondu."),
                    listOf("3 · 15 min", "Repos conseillé", "Laisser reposer la pâte 15 min à température ambiante (optionnel si pressé)."),
                    listOf("4 · 15 min", "Cuisson poêle chaude", "Cuire 1 min par face dans une poêle bien chaude légèrement beurrée.")
                )
            )
            else -> {
                val dishName = rawQuery
                    .replace(Regex("""(?i)\b(?:recette|de|du|des|la|le|l'|comment|cuisiner|préparer|preparer|faire)\b"""), " ")
                    .replace(Regex("""\s+"""), " ")
                    .trim(' ', '?', '!', '.')
                    .replaceFirstChar { it.titlecase(Locale.FRANCE) }
                    .ifBlank { "Plat maison express" }
                RecipeSpec(
                    title = "Recette · $dishName",
                    originBadge = "CUISINE MAISON · ÉQUILIBRÉ",
                    totalTimeLabel = "30 min",
                    cookMinutes = 20,
                    servingsLabel = "4 pers. · Facile",
                    ingredients = listOf(
                        FilteredListItem("ing_1", "Ingrédient principal ($dishName)", "Frais et de saison", "500 g", listOf("Base"), true),
                        FilteredListItem("ing_2", "Oignon, ail & herbes fraîches", "Pour la base aromatique", "1 lot", listOf("Frais"), true),
                        FilteredListItem("ing_3", "Huile d'olive vierge", "Première pression à froid", "2 c. à soupe", listOf("Base"), true),
                        FilteredListItem("ing_4", "Sel, poivre & épices douces", "Ajuster en fin de cuisson", "Au goût", listOf("Épices"), true)
                    ),
                    steps = listOf(
                        listOf("1 · 8 min", "Mise en place", "Laver, découper les ingrédients et ciseler la garniture aromatique."),
                        listOf("2 · 5 min", "Saisir la base", "Faire revenir l'oignon et l'ail à feu moyen dans l'huile d'olive."),
                        listOf("3 · 15 min", "Cuisson douce", "Ajouter les ingrédients principaux et laisser mijoter à couvert."),
                        listOf("4 · 2 min", "Dressage", "Rectifier l'assaisonnement, ajouter les herbes fraîches et servir chaud.")
                    )
                )
            }
        }

        return EphemeralCard(
            cardId = cardId,
            title = recipe.title,
            subtitle = "${recipe.originBadge} · ${recipe.servingsLabel}",
            sourceLabel = "Qelya Cuisine",
            tone = SemanticTone.FINANCE,
            nodes = listOf(
                PrimitiveNode.HeaderStat(
                    "stat_recipe",
                    HeaderStatData(
                        title = "TEMPS TOTAL",
                        value = recipe.totalTimeLabel,
                        unit = recipe.servingsLabel,
                        deltaBadge = "Cuisson ${recipe.cookMinutes} min",
                        tone = SemanticTone.FINANCE
                    )
                ),
                PrimitiveNode.FilteredList(
                    "ing_recipe",
                    FilteredListData(
                        heading = "INGRÉDIENTS (${recipe.ingredients.size})",
                        filterTags = listOf("Base", "Frais", "Épices"),
                        items = recipe.ingredients
                    )
                ),
                PrimitiveNode.DataTable(
                    "steps_recipe",
                    DataTableData(
                        caption = "Étapes de préparation",
                        columns = listOf("Durée", "Étape", "Action"),
                        rows = recipe.steps,
                        highlightRow = 0
                    )
                ),
                PrimitiveNode.ActionChipRow(
                    "recipe_chips",
                    listOf(
                        ActionChipItem(
                            "rcp_timer",
                            "Minuteur ${recipe.cookMinutes} min",
                            "minuteur ${recipe.cookMinutes} min ${recipe.title.substringBefore(' ')}",
                            SemanticTone.ACTION
                        ),
                        ActionChipItem(
                            "rcp_note",
                            "Liste de courses",
                            "note : Courses ${recipe.title}",
                            SemanticTone.FINANCE
                        )
                    )
                )
            ),
            latencyMs = 14,
            suggestedVoiceMutations = listOf(
                "Minuteur ${recipe.cookMinutes} minutes",
                "Note : courses ${recipe.title}"
            )
        )
    }

    private fun buildCalculatorCard(
        cardId: Long,
        calcData: CalculatorCardData,
        latencyMs: Int
    ): EphemeralCard {
        val nodes = buildList {
            add(PrimitiveNode.CalculatorCard("calc_main", calcData))
            if (calcData.mode == "currency" && calcData.fxRatesSummary.isNotEmpty()) {
                add(
                    PrimitiveNode.DataTable(
                        "tbl_fx_live",
                        DataTableData(
                            caption = calcData.sourceBadge,
                            columns = listOf("Paire", "Taux indicatif"),
                            rows = calcData.fxRatesSummary.map { (pair, rate) -> listOf(pair, rate) },
                            highlightRow = 0
                        )
                    )
                )
            }
            add(
                PrimitiveNode.ActionChipRow(
                    "calc_chips",
                    listOf(
                        ActionChipItem("c_fx_usd", "150 USD → EUR", "150 USD en EUR", SemanticTone.FINANCE),
                        ActionChipItem("c_tip", "Pourboire 86€", "pourboire 86€ à 4", SemanticTone.ACTION),
                        ActionChipItem("c_loan", "Prêt 250k€", "prêt 250000 20 ans", SemanticTone.FINANCE)
                    )
                )
            )
        }
        return EphemeralCard(
            cardId = cardId,
            title = calcData.title,
            subtitle = "Ajustez les curseurs pour recalculer instantanément",
            sourceLabel = calcData.sourceBadge,
            tone = SemanticTone.FINANCE,
            nodes = nodes,
            latencyMs = latencyMs,
            suggestedVoiceMutations = listOf("150 USD en EUR", "18% de 640", "Pourboire 86€ à 4")
        )
    }

    private fun buildQuizCard(
        cardId: Long,
        guided: Boolean,
        category: QuizCategory? = null,
        shuffle: Boolean = false
    ): EphemeralCard {
        val quiz = if (guided) {
            QuizCardData(
                topic = "Votre prochain week-end",
                mode = "guided_choice",
                intro = "2 questions rapides pour trouver l'escapade idéale au départ de Paris.",
                questions = listOf(
                    QuizQuestion(
                        id = "q_mood",
                        prompt = "Quelle ambiance vous tente le plus ?",
                        options = listOf(
                            QuizOption("a", "Mer & grand air", "Côte normande ou Bretagne en 2h"),
                            QuizOption("b", "Gastronomie & patrimoine", "Lyon ou Bordeaux en TGV"),
                            QuizOption("c", "Calme & nature", "Forêt de Fontainebleau ou Morvan")
                        ),
                        correctOptionId = null,
                        explanation = "Parfait — nous adaptons les billets de train et hébergements à votre rythme."
                    ),
                    QuizQuestion(
                        id = "q_budget",
                        prompt = "Quel budget total par personne ?",
                        options = listOf(
                            QuizOption("b1", "Moins de 180 €", "Train Ouigo + chambre d'hôtes"),
                            QuizOption("b2", "180 € à 320 €", "TGV Inoui + hôtel boutique"),
                            QuizOption("b3", "Confort libre", "Première classe + table étoilée")
                        ),
                        correctOptionId = null,
                        explanation = "Sélection enregistrée : vos idées de week-end sont prêtes."
                    )
                ),
                categoryId = "guided",
                availableCategories = QuizCategory.entries
            )
        } else {
            QelyaQuizEngine.buildQuizData(
                category = category,
                questionCount = if (category != null) 4 else 5,
                shuffle = shuffle
            )
        }

        val categoryChips = QuizCategory.entries.map { cat ->
            ActionChipItem(
                id = "qcat_${cat.id}",
                label = "${cat.emoji} ${cat.label}",
                intentCommand = "quiz ${cat.label}",
                tone = if (cat == category) SemanticTone.FINANCE else SemanticTone.ACTION
            )
        }

        return EphemeralCard(
            cardId = cardId,
            title = quiz.topic,
            subtitle = if (guided) "Assistant de choix guidé" else "Quiz interactif · ${quiz.questions.size} questions",
            sourceLabel = "Qelya · Quiz",
            tone = SemanticTone.ACTION,
            nodes = listOf(
                PrimitiveNode.QuizCard("quiz_main", quiz),
                PrimitiveNode.ActionChipRow("quiz_cats", categoryChips)
            ),
            latencyMs = 13,
            suggestedVoiceMutations = listOf("Quiz Tech & IA", "Quiz Finance", "Quiz Sciences")
        )
    }

    private fun buildLiveKnowledgeCard(
        cardId: Long,
        knowledge: KnowledgeCardData,
        latencyMs: Int
    ): EphemeralCard = EphemeralCard(
        cardId = cardId,
        title = knowledge.entityTitle,
        subtitle = knowledge.subtitle,
        sourceLabel = knowledge.sourceBadge,
        tone = SemanticTone.ACTION,
        nodes = listOf(
            PrimitiveNode.KnowledgeCard("know_live", knowledge),
            PrimitiveNode.ActionChipRow(
                "know_live_chips",
                listOf(
                    ActionChipItem("kl_quiz", "Lancer un quiz", "quiz culture g", SemanticTone.ACTION),
                    ActionChipItem("kl_wx", "Météo Paris", "météo paris", SemanticTone.FINANCE)
                )
            )
        ),
        latencyMs = latencyMs,
        suggestedVoiceMutations = listOf("Qui est Marie Curie ?", "C'est quoi la photosynthèse ?")
    )

    private fun buildKnowledgeCard(cardId: Long, topic: String): EphemeralCard {
        val knowledge = when (topic) {
            "macron" -> KnowledgeCardData(
                entityTitle = "Emmanuel Macron",
                categoryBadge = "BIOGRAPHIE · FRANCE",
                subtitle = "25e président de la République française",
                summary = "Né le 21 décembre 1977 à Amiens, Emmanuel Macron est élu président de la République française en mai 2017 puis réélu en avril 2022 pour un second quinquennat.",
                imageKey = "macron",
                keyFacts = listOf(
                    KeyFact("Fonction", "Président de la République"),
                    KeyFact("Mandats", "2017–2022 · 2022–2027"),
                    KeyFact("Naissance", "21 déc. 1977 · Amiens"),
                    KeyFact("Résidence", "Palais de l'Élysée, Paris 8e")
                ),
                sections = listOf(
                    KnowledgeSection("Parcours institutionnel", "Inspecteur des finances puis ministre de l'Économie (2014–2016), il fonde le mouvement En Marche en 2016 avant de devenir le plus jeune président de l'histoire de France."),
                    KnowledgeSection("Rôle constitutionnel", "Chef de l'État et chef des armées sous la Ve République, il conduit la diplomatie française et nomme le Premier ministre.")
                ),
                sources = listOf(
                    KnowledgeSource("Présidence de la République", "elysee.fr"),
                    KnowledgeSource("Vie-Publique", "vie-publique.fr")
                )
            )
            "tokyo" -> KnowledgeCardData(
                entityTitle = "Tokyo",
                categoryBadge = "DESTINATION · JAPON",
                subtitle = "Capitale futuriste, sanctuaires apaisés et gastronomie d'exception",
                summary = "Entre l'effervescence de Shibuya, les ruelles artisanales de Yanaka et les jardins impériaux, Tokyo mêle précision moderne et sérénité millénaire.",
                imageKey = "tokyo",
                keyFacts = listOf(
                    KeyFact("Décalage", "+8 h (hiver)"),
                    KeyFact("Devise", "Yen (1 € ≈ 164 ¥)"),
                    KeyFact("Vol direct", "13 h 45 · Paris CDG"),
                    KeyFact("Meilleure saison", "Mars – Mai · Oct – Nov")
                ),
                sections = listOf(
                    KnowledgeSection("Quartiers incontournables", "Shibuya et Harajuku pour le design contemporain, Asakusa pour le temple Sensō-ji, et Daikanyama pour les cafés indépendants."),
                    KnowledgeSection("Transports & Paiement", "La carte Suica couvre 99 % des trajets et petits achats. Prévoyez quelques espèces pour les marchés traditionnels.")
                ),
                sources = listOf(
                    KnowledgeSource("Office du Tourisme du Japon", "japan.travel"),
                    KnowledgeSource("Guide Pratique Tokyo", "gotokyo.org")
                )
            )
            else -> KnowledgeCardData(
                entityTitle = "Avenue des Champs-Élysées",
                categoryBadge = "PATRIMOINE · PARIS",
                subtitle = "De la place de la Concorde à l'Arc de Triomphe",
                summary = "Tracée au XVIIe siècle par André Le Nôtre, l'avenue forme l'axe historique de Paris sur 1,91 km entre jardins classiques, maisons de couture et grands musées.",
                imageKey = "champs_elysees",
                keyFacts = listOf(
                    KeyFact("Longueur", "1 910 mètres"),
                    KeyFact("Largeur", "70 mètres"),
                    KeyFact("Arrondissement", "Paris 8e"),
                    KeyFact("Métro direct", "Lignes 1, 2, 6, 9, 13")
                ),
                sections = listOf(
                    KnowledgeSection("Architecture & Perspective", "L'axe relie la cour du Louvre, l'obélisque de la Concorde, l'Arc de Triomphe et la Grande Arche de La Défense."),
                    KnowledgeSection("Visiter au calme", "Privilégiez la promenade matinale dans les jardins du Petit Palais et du Grand Palais avant 10h30.")
                ),
                sources = listOf(
                    KnowledgeSource("Ville de Paris", "paris.fr"),
                    KnowledgeSource("Centre des Monuments Nationaux", "monuments-nationaux.fr")
                )
            )
        }

        val actionChips = when (topic) {
            "macron" -> listOf(
                ActionChipItem("k_champs", "Champs-Élysées", "champs élysées", SemanticTone.ACTION),
                ActionChipItem("k_wx", "Météo Paris", "météo paris", SemanticTone.FINANCE)
            )
            "tokyo" -> listOf(
                ActionChipItem("k_quiz", "Lancer le quiz", "quiz tokyo", SemanticTone.ACTION),
                ActionChipItem("k_fx", "Convertir € → ¥", "convertir yen", SemanticTone.FINANCE)
            )
            else -> listOf(
                ActionChipItem("k_macron", "Emmanuel Macron", "macron", SemanticTone.ACTION),
                ActionChipItem("k_wx", "Météo Paris", "météo paris", SemanticTone.FINANCE)
            )
        }

        return EphemeralCard(
            cardId = cardId,
            title = knowledge.entityTitle,
            subtitle = "Fiche éditoriale vérifiée",
            sourceLabel = "Qelya · Savoir",
            tone = SemanticTone.ACTION,
            nodes = listOf(
                PrimitiveNode.KnowledgeCard("know_main", knowledge),
                PrimitiveNode.ActionChipRow("know_chips", actionChips)
            ),
            latencyMs = 16,
            suggestedVoiceMutations = listOf("Fiche Champs-Élysées", "Fiche Emmanuel Macron")
        )
    }

    private fun buildDataTableCard(cardId: Long): EphemeralCard = EphemeralCard(
        cardId = cardId,
        title = "Comparatif TGV · Paris → Lyon",
        subtitle = "Départs disponibles aujourd'hui",
        sourceLabel = "SNCF Connect",
        tone = SemanticTone.ACTION,
        nodes = listOf(
            PrimitiveNode.DataTable(
                "tbl_tgv",
                DataTableData(
                    caption = "Meilleurs tarifs du jour",
                    columns = listOf("Départ", "Durée", "Opérateur", "Tarif"),
                    rows = listOf(
                        listOf("14:04", "1h56", "TGV Inoui", "49,00 €"),
                        listOf("15:32", "1h58", "Ouigo Direct", "29,00 €"),
                        listOf("16:58", "1h55", "TGV Inoui", "64,00 €"),
                        listOf("18:10", "2h02", "Frecciarossa", "39,00 €")
                    ),
                    highlightRow = 1
                )
            ),
            PrimitiveNode.VerifiedPayTrigger(
                "pay_tgv",
                makePayTrigger("chg_tgv_$cardId", "mch_sncf", "SNCF Connect · Ouigo 15:32", 2900L, "EUR", "Google Pay")
            )
        ),
        latencyMs = 18,
        suggestedVoiceMutations = listOf("Uniquement première classe", "Départ demain matin")
    )

    private fun buildPermissionCard(cardId: Long): EphemeralCard {
        val pending = permissions.firstOrNull { it.status == PermissionStatus.PENDING }
        val reqId = pending?.requestId ?: "perm_gmail_$cardId"
        return EphemeralCard(
            cardId = cardId,
            title = "Demande d'autorisation IA",
            subtitle = "Vérification transparente avant exécution",
            sourceLabel = "Autonomie IA",
            tone = SemanticTone.ALERT,
            nodes = listOf(
                PrimitiveNode.PermissionGateCard(
                    "gate_main",
                    PermissionGateCardData(
                        requestId = reqId,
                        domain = pending?.domain ?: AutonomyDomain.MESSAGES,
                        appName = pending?.appName ?: "Gmail",
                        actionTitle = pending?.actionTitle ?: "Envoyer le récapitulatif du projet à l'équipe",
                        reasoning = pending?.reasoning ?: "Vous avez terminé l'étape clé « Studio Design ». Un brouillon concis a été préparé pour éviter un oubli.",
                        impactSummary = pending?.impactSummary ?: "Envoie 1 e-mail à Camille et Léo (copie conservée dans Envoyés).",
                        riskLevel = pending?.riskLevel ?: ActionRiskLevel.MODERATE,
                        reversible = false,
                        dataAccessed = pending?.dataAccessed ?: listOf("Contacts récents", "Notes du projet"),
                        currentAutonomyLevel = policy.levelFor(AutonomyDomain.MESSAGES).level,
                        status = PermissionStatus.PENDING,
                        actionCommand = pending?.actionCommand ?: "guide tokyo"
                    )
                )
            ),
            latencyMs = 12
        )
    }

    private fun buildSplitCard(cardId: Long): EphemeralCard {
        val split = SplitAllocatorData(
            totalMinor = 8400L,
            currency = "EUR",
            participants = listOf(
                SplitParticipant("p_you", "Vous", 2800L, locked = false, paid = true),
                SplitParticipant("p_camille", "Camille", 2800L, locked = false, paid = false),
                SplitParticipant("p_leo", "Léo", 2800L, locked = false, paid = false)
            )
        )
        splitStore[cardId] = split
        return EphemeralCard(
            cardId = cardId,
            title = "Partage d'addition",
            subtitle = "Répartition exacte au centime près",
            sourceLabel = "Argent · Partage",
            tone = SemanticTone.FINANCE,
            nodes = listOf(
                PrimitiveNode.HeaderStat(
                    "stat_split",
                    HeaderStatData("TOTAL TABLE", "84,00 €", "3 convives", "Équilibré", SemanticTone.FINANCE)
                ),
                PrimitiveNode.SplitAllocator("split_main", split),
                PrimitiveNode.QrPayBadge(
                    "qr_split",
                    QrPayBadgeData(
                        label = "Lien de remboursement",
                        payload = "qelya://pay/miznon-84",
                        shareUrl = "https://qelya.pay/u/alex",
                        nfcReady = true,
                        amountMinor = 2800L,
                        currency = "EUR"
                    )
                ),
                PrimitiveNode.VerifiedPayTrigger(
                    "pay_split",
                    makePayTrigger("chg_split_$cardId", "mch_miznon_marais", "Miznon Marais (Votre part)", 2800L, "EUR", "Google Pay")
                )
            ),
            latencyMs = 15,
            suggestedVoiceMutations = listOf("Partager équitablement", "Ajouter 4 € de pourboire")
        )
    }

    private fun buildTransitCard(cardId: Long): EphemeralCard = EphemeralCard(
        cardId = cardId,
        title = "Itinéraire Ligne 14 & Ticket",
        subtitle = "Contourne la perturbation RER A à Châtelet",
        sourceLabel = "Transports Paris",
        tone = SemanticTone.ALERT,
        nodes = listOf(
            PrimitiveNode.AlertBanner(
                "alert_rer",
                AlertBannerData(
                    tone = SemanticTone.ALERT,
                    title = "RER A ralenti (+12 min)",
                    message = "Incident de signalisation à Châtelet. La Ligne 14 vous garde +8 min d'avance.",
                    actionLabel = null,
                    actionIntent = null
                )
            ),
            PrimitiveNode.TimeSlotPicker(
                "slots_transit",
                TimeSlotPickerData(
                    dateLabel = "AUJOURD'HUI · GARE DE LYON",
                    selectedSlotId = "slot_1308",
                    slots = listOf(
                        TimeSlotItem("slot_1302", "13:02", "+2 min juste", conflict = true, recommended = false),
                        TimeSlotItem("slot_1308", "13:08", "+8 min sûr", conflict = false, recommended = true),
                        TimeSlotItem("slot_1316", "13:16", "+16 min tard", conflict = false, recommended = false)
                    )
                )
            ),
            PrimitiveNode.TimelineStream(
                "stream_rer",
                TimelineStreamData(
                    currentTimeLabel = timeline.currentTimeLabel,
                    delayAlert = null,
                    events = timeline.events.take(2)
                )
            ),
            PrimitiveNode.VerifiedPayTrigger(
                "pay_navigo",
                makePayTrigger("chg_navigo_$cardId", "mch_idfm_navigo", "Île-de-France Mobilités · Ticket t+", 215L, "EUR", "Google Pay")
            )
        ),
        latencyMs = 16,
        suggestedVoiceMutations = listOf("Prendre un vélo à la place", "Prévenir Camille")
    )

    private fun buildSubscriptionCard(cardId: Long): EphemeralCard {
        val sub = vault.subscriptions.first()
        return EphemeralCard(
            cardId = cardId,
            title = "Bouclier Abonnement",
            subtitle = "Protection par carte dédiée",
            sourceLabel = "Argent · Protection",
            tone = SemanticTone.FINANCE,
            nodes = listOf(
                PrimitiveNode.SubscriptionGuard(
                    "guard_sub",
                    SubscriptionGuardData(
                        subscriptionId = sub.id,
                        merchantName = sub.merchantName,
                        category = sub.category,
                        amountMinor = sub.amountMinor,
                        currency = sub.currency,
                        renewalDate = sub.renewalDate,
                        virtualCardLast4 = sub.virtualCardLast4,
                        status = sub.status
                    )
                ),
                PrimitiveNode.ProjectMicroAction(
                    "proj_sub",
                    ProjectMicroActionData(
                        projectId = projects.first().id,
                        title = projects.first().title,
                        category = projects.first().category,
                        progressPct = projects.first().progressPct,
                        nextAction = projects.first().nextMicroAction,
                        dueHint = projects.first().dueHint,
                        completed = projects.first().completed
                    )
                )
            ),
            latencyMs = 12
        )
    }

    private fun buildVisionCard(cardId: Long, sceneId: String, ocrHint: String): EphemeralCard {
        return when (sceneId) {
            "invoice" -> EphemeralCard(
                cardId = cardId,
                title = "Facture détectée par L'Œil",
                subtitle = "EDF Énergie · Échéance 30 déc.",
                sourceLabel = "L'Œil · Analyse instantanée",
                tone = SemanticTone.FINANCE,
                nodes = listOf(
                    PrimitiveNode.HeaderStat(
                        "stat_inv",
                        HeaderStatData("MONTANT À RÉGLER", "78,40 €", "Échéance 30 déc.", "Conforme", SemanticTone.FINANCE)
                    ),
                    PrimitiveNode.DataTable(
                        "tbl_inv",
                        DataTableData(
                            caption = "Détail extrait de la facture",
                            columns = listOf("Poste", "Montant"),
                            rows = listOf(
                                listOf("Abonnement mensuel", "14,20 €"),
                                listOf("Consommation kWh", "51,13 €"),
                                listOf("TVA & Taxes", "13,07 €")
                            ),
                            highlightRow = null
                        )
                    ),
                    PrimitiveNode.VerifiedPayTrigger(
                        "pay_inv",
                        makePayTrigger("chg_inv_$cardId", "mch_edf", "EDF Énergie France", 7840L, "EUR", "Virement instantané")
                    )
                ),
                latencyMs = 22
            )
            "foreign_menu" -> EphemeralCard(
                cardId = cardId,
                title = "Menu traduit · Izakaya Tokyo",
                subtitle = "Prix convertis en euros · Filtres alimentaires appliqués",
                sourceLabel = "L'Œil · Traduction live",
                tone = SemanticTone.ACTION,
                nodes = listOf(
                    PrimitiveNode.FilteredList(
                        "menu_tokyo",
                        FilteredListData(
                            heading = "PLATS RECOMMANDÉS",
                            filterTags = listOf("Végétarien", "Spécialité", "Sans porc"),
                            items = listOf(
                                FilteredListItem("m1", "Soba au sarrasin glacé", "Zaru Soba · Bouillon dashi léger", "7,90 €", listOf("Végétarien", "Spécialité"), true),
                                FilteredListItem("m2", "Tempura légumes de saison", "Aubergine, patate douce, shiso", "9,40 €", listOf("Végétarien", "Sans porc"), true),
                                FilteredListItem("m3", "Ramen Tonkotsu classique", "Bouillon mijoté 12h", "10,80 €", listOf("Spécialité"), false)
                            )
                        )
                    )
                ),
                latencyMs = 24
            )
            "event_poster" -> EphemeralCard(
                cardId = cardId,
                title = "Affiche détectée · Jazz au Sunset",
                subtitle = "Samedi 20:30 · Rue des Lombards",
                sourceLabel = "L'Œil · Événement",
                tone = SemanticTone.ACTION,
                nodes = listOf(
                    PrimitiveNode.HeaderStat(
                        "stat_evt",
                        HeaderStatData("BILLET STANDARD", "24,00 €", "Samedi 20:30", "Agenda libre", SemanticTone.FINANCE)
                    ),
                    PrimitiveNode.TimeSlotPicker(
                        "slots_evt",
                        TimeSlotPickerData(
                            dateLabel = "SÉANCES DISPONIBLES",
                            selectedSlotId = "set_2030",
                            slots = listOf(
                                TimeSlotItem("set_1900", "19:00", "1er set", conflict = false, recommended = false),
                                TimeSlotItem("set_2030", "20:30", "Idéal", conflict = false, recommended = true),
                                TimeSlotItem("set_2215", "22:15", "Nocturne", conflict = false, recommended = false)
                            )
                        )
                    ),
                    PrimitiveNode.VerifiedPayTrigger(
                        "pay_evt",
                        makePayTrigger("chg_evt_$cardId", "mch_sunset", "Sunset Sunside · 1 place", 2400L, "EUR", "Google Pay")
                    )
                ),
                latencyMs = 20
            )
            else -> EphemeralCard(
                cardId = cardId,
                title = "Comparateur Prix · L'Œil",
                subtitle = "Meilleur tarif vérifié autour de vous",
                sourceLabel = "L'Œil · Prix en direct",
                tone = SemanticTone.FINANCE,
                nodes = listOf(
                    PrimitiveNode.PriceComparator(
                        "cmp_sony",
                        PriceComparatorData(
                            productName = "Sony WH-1000XM5",
                            storePriceMinor = 34900L,
                            bestOnlineMinor = 28900L,
                            currency = "EUR",
                            merchantOnline = "Boulanger Direct",
                            priceHistory = listOf(
                                PriceHistoryPoint("Juil", 35900L),
                                PriceHistoryPoint("Août", 34900L),
                                PriceHistoryPoint("Sept", 32900L),
                                PriceHistoryPoint("Oct", 31900L),
                                PriceHistoryPoint("Nov", 29900L),
                                PriceHistoryPoint("Déc", 28900L)
                            ),
                            singleUseCardReady = true
                        )
                    ),
                    PrimitiveNode.FilteredList(
                        "list_offers",
                        FilteredListData(
                            heading = "OFFRES VÉRIFIÉES",
                            filterTags = listOf("En stock", "Retrait 1h", "Carte 1×"),
                            items = listOf(
                                FilteredListItem("o1", "Boulanger Opéra", "Retrait 1h · Carte 1× prête", "289,00 €", listOf("En stock", "Retrait 1h", "Carte 1×"), true),
                                FilteredListItem("o2", "Darty République", "Disponible aujourd'hui", "299,00 €", listOf("En stock"), true),
                                FilteredListItem("o3", "Étiquette scannée", ocrHint, "349,00 €", listOf("Plus cher"), false)
                            )
                        )
                    ),
                    PrimitiveNode.VerifiedPayTrigger(
                        "pay_oracle",
                        makePayTrigger("chg_oracle_$cardId", "mch_boulanger_opera", "Boulanger Direct (Carte 1×)", 28900L, "EUR", "Carte Virtuelle")
                    )
                ),
                latencyMs = 24
            )
        }
    }

    private fun makePayTrigger(
        challengeId: String,
        merchantId: String,
        merchantName: String,
        amountMinor: Long,
        currency: String,
        rail: String
    ): VerifiedPayTriggerData {
        val bytes = ByteArray(16).also { random.nextBytes(it) }
        val nonceHex = bytes.joinToString("") { "%02x".format(it) }
        return VerifiedPayTriggerData(
            challengeId = challengeId,
            merchantId = merchantId,
            merchantName = merchantName,
            amountMinor = amountMinor,
            currency = currency,
            nonceHex = nonceHex,
            expiresAtEpoch = (System.currentTimeMillis() / 1000L) + 180L,
            serverAttestationHex = "srv_att_7f91c20e4a88b1d5",
            holdDurationMs = LiquidTokens.Security.MINIMUM_PAY_HOLD_DURATION_MS,
            rail = rail
        )
    }

    companion object {
        val visionPresets: List<VisionScenePreset> = listOf(
            VisionScenePreset("retail_product", "Casque audio", "Comparer le prix", "Sony WH-1000XM5 · 349,00 €"),
            VisionScenePreset("invoice", "Facture", "Extraire & payer", "EDF Énergie · 78,40 €"),
            VisionScenePreset("foreign_menu", "Menu Tokyo", "Traduire & filtrer", "Izakaya Shibuya · JPY → EUR"),
            VisionScenePreset("event_poster", "Affiche", "Réserver la séance", "Jazz au Sunset · Sam 20:30")
        )

        fun defaultVaultState(): VaultDeckState = VaultDeckState(
            checkingBalanceMinor = 184_250L,
            reservedBudgetMinor = 55_810L,
            monthlyBudgetMinor = 220_000L,
            dayOfMonth = 18,
            daysInMonth = 31,
            currency = "EUR",
            subscriptions = listOf(
                SubscriptionRecord("sub_netflix", "mch_netflix", "Netflix Standard", "Cinéma", 1799L, "EUR", "02 janv.", "4821", VirtualCardStatus.Active),
                SubscriptionRecord("sub_spotify", "mch_spotify", "Spotify Duo", "Musique", 1499L, "EUR", "05 janv.", "9034", VirtualCardStatus.Active),
                SubscriptionRecord("sub_adobe", "mch_adobe", "Adobe Creative", "Création", 2399L, "EUR", "08 janv.", "1172", VirtualCardStatus.Capped(2500L)),
                SubscriptionRecord("sub_basicfit", "mch_basicfit", "Basic-Fit", "Sport", 2999L, "EUR", "11 janv.", "6610", VirtualCardStatus.Frozen),
                SubscriptionRecord("sub_icloud", "mch_icloud", "Stockage Cloud 200 Go", "Cloud", 299L, "EUR", "14 janv.", "3308", VirtualCardStatus.Active)
            ),
            recentTransactions = listOf(
                RecentTransaction(
                    id = "tx_1",
                    merchantName = "Miznon Marais",
                    amountMinor = -1400L,
                    currency = "EUR",
                    timestampLabel = "Hier · 13:18",
                    category = "Restauration",
                    cardLast4 = "7741",
                    location = "Rue des Écouffes, Paris 4e",
                    items = listOf("Pita chou-fleur rôti" to 1100L, "Limonade maison" to 300L)
                ),
                RecentTransaction(
                    id = "tx_2",
                    merchantName = "SNCF Connect",
                    amountMinor = -2900L,
                    currency = "EUR",
                    timestampLabel = "Lun. · 08:42",
                    category = "Transports",
                    cardLast4 = "7741",
                    location = "Paris Gare de Lyon",
                    items = listOf("TGV Paris → Lyon (2e classe)" to 2900L)
                ),
                RecentTransaction(
                    id = "tx_3",
                    merchantName = "Café Kitsuné",
                    amountMinor = -550L,
                    currency = "EUR",
                    timestampLabel = "Dim. · 10:15",
                    category = "Café",
                    cardLast4 = "7741",
                    location = "Palais Royal, Paris 1er",
                    items = listOf("Matcha Latte avoine" to 550L)
                ),
                RecentTransaction(
                    id = "tx_4",
                    merchantName = "Remboursement Camille",
                    amountMinor = 2800L,
                    currency = "EUR",
                    timestampLabel = "Sam. · 21:04",
                    category = "Entre amis",
                    cardLast4 = "7741",
                    location = "Virement instantané",
                    items = listOf("Part dîner vendredi" to 2800L)
                )
            ),
            primaryVirtualCard = SingleUseVirtualCard(
                cardId = "vc_titanium_01",
                holderName = "Alex Martin",
                merchantName = "Qelya • Carte Virtuelle",
                maskedPan = "4532 •••• •••• 7741",
                fullPan = "4532 8914 2204 7741",
                cvv = "842",
                expiry = "09/28",
                exactAmountMinor = 128_440L,
                currency = "EUR",
                isFrozen = false
            ),
            quickPayContacts = listOf(
                QuickPayContact("c_camille", "Camille", "@camille.m", "CM"),
                QuickPayContact("c_leo", "Léo", "@leo.d", "LD"),
                QuickPayContact("c_sofia", "Sofia", "@sofia.b", "SB"),
                QuickPayContact("c_youssef", "Youssef", "@youssef.k", "YK")
            )
        )

        fun defaultTimelineState(): LivingTimelineState = LivingTimelineState(
            currentTimeLabel = "12:42",
            activeDelaySummary = "RER A ralenti (+12 min) vers Châtelet · Passez par la Ligne 14",
            dynamicMarginMinutes = 6,
            smsSentPreview = null,
            weather = TimelineWeatherSnapshot(
                tempC = 14,
                conditionLabel = "Éclaircies · Averse vers 17h",
                iconKind = "partly_cloudy",
                rainHint = "Parapluie conseillé"
            ),
            events = listOf(
                TimelineEventItem("evt_1", "13:00", "Déjeuner Design", "Station F · Hall Freyssinet", 6, SemanticTone.ALERT, "Itinéraire Ligne 14"),
                TimelineEventItem("evt_2", "15:30", "Point Studio Produit", "Visio · Lien prêt", 18, SemanticTone.ACTION, null),
                TimelineEventItem("evt_3", "19:30", "Dîner avec Camille & Léo", "Miznon · Rue des Écouffes", 14, SemanticTone.FINANCE, "Partager l'addition")
            )
        )

        fun defaultExecutionProjects(): List<ExecutionProjectItem> = listOf(
            ExecutionProjectItem("prj_tokyo", "Voyage à Tokyo", "Voyage", 72, "Réserver le Shinkansen Tokyo → Kyoto", "Vendredi", false),
            ExecutionProjectItem("prj_studio", "Studio Design", "Création", 84, "Valider la palette finale avec Camille", "Aujourd'hui · 17h", false),
            ExecutionProjectItem("prj_run", "Semi-Marathon", "Sport", 55, "Sortie allure 8 km au Canal Saint-Martin", "Demain · 07h30", false),
            ExecutionProjectItem("prj_passport", "Passeport", "Démarches", 40, "Récupérer le timbre fiscal dématérialisé", "Lundi", false)
        )

        fun defaultSpatialRadar(): SpatialRadarState = SpatialRadarState(
            neighborhoodLabel = "Paris · Le Marais",
            pins = listOf(
                SpatialServicePin("pin_miznon", "dining_miznon", "Miznon Marais", SpatialPlaceCategory.DINING, "Restauration", 48.8576, 2.3589, 0.62f, 0.34f, 4, "14,00 €", true, "déjeuner marais"),
                SpatialServicePin("pin_soba", "dining_soba", "L'Atelier Soba", SpatialPlaceCategory.DINING, "Japonais", 48.8592, 2.3556, 0.30f, 0.28f, 6, "15,00 €", false, "déjeuner marais"),
                SpatialServicePin("pin_metro", "transit_stpaul", "Métro Saint-Paul · L1", SpatialPlaceCategory.TRANSIT, "Transports", 48.8552, 2.3608, 0.74f, 0.68f, 3, "2,15 €", false, "rer itinéraire"),
                SpatialServicePin("pin_merci", "shop_merci", "Concept Store Merci", SpatialPlaceCategory.SHOPS, "Boutiques", 48.8606, 2.3666, 0.80f, 0.24f, 8, "Ouvert", false, "comparer prix casque"),
                SpatialServicePin("pin_boulanger", "shop_boulanger", "Boulanger Opéra", SpatialPlaceCategory.SHOPS, "Tech & Audio", 48.8708, 2.3320, 0.22f, 0.64f, 9, "289,00 €", false, "comparer prix sony")
            ),
            transitNearby = listOf(
                TransitNearbyItem("tr_l1", "M1", "Saint-Paul", "La Défense", 2, false, "Fluide"),
                TransitNearbyItem("tr_l14", "M14", "Châtelet", "Olympiades", 3, false, "Recommandé"),
                TransitNearbyItem("tr_rera", "RER A", "Châtelet-Les Halles", "Marne-la-Vallée", 12, true, "+12 min")
            ),
            returnRoute = ReturnRouteInfo(
                destinationLabel = "Rentrer chez moi · Bastille",
                etaMinutes = 14,
                modeLabel = "À pied ou Vélib' · 1,1 km",
                launchIntent = "rer itinéraire"
            )
        )

        fun defaultProactivePulses(): List<ProactivePulse> = listOf(
            ProactivePulse(
                pulseId = "pulse_rain",
                title = "Averse prévue à 17h sur votre retour",
                summary = "La météo prévoit une pluie fine vers la sortie du studio. Voir la fenêtre météo heure par heure.",
                suggestedActionLabel = "Voir la météo",
                sourceApp = "Météo Paris",
                domain = AutonomyDomain.PROACTIVE,
                risk = ActionRiskLevel.LOW,
                reversible = true,
                dataAccessed = listOf("Quartier actuel"),
                actionCommand = "météo paris",
                reasoning = "Averse détectée sur votre créneau de trajet habituel entre 17h et 19h.",
                impactSummary = "Ouvre la carte météo interactive sans aucune action externe.",
                status = PulseStatus.ACTIVE,
                priority = 1
            ),
            ProactivePulse(
                pulseId = "pulse_rer",
                title = "RER A perturbé avant votre déjeuner",
                summary = "Passez par la Ligne 14 pour garder 8 minutes d'avance et réserver votre ticket.",
                suggestedActionLabel = "Ouvrir l'itinéraire",
                sourceApp = "Transports Paris",
                domain = AutonomyDomain.AGENDA,
                risk = ActionRiskLevel.LOW,
                reversible = true,
                dataAccessed = listOf("Agenda du jour", "Trafic en direct"),
                actionCommand = "rer itinéraire",
                reasoning = "Votre rendez-vous de 13h00 risque 12 min de retard sur le RER A.",
                impactSummary = "Affiche les créneaux Ligne 14 sans débiter de paiement.",
                status = PulseStatus.ACTIVE,
                priority = 2
            ),
            ProactivePulse(
                pulseId = "pulse_tokyo_fx",
                title = "Taux Yen favorable pour Tokyo",
                summary = "1 € = 164,20 ¥ aujourd'hui. Simulez votre budget sur place en un geste.",
                suggestedActionLabel = "Simuler le budget",
                sourceApp = "Voyage à Tokyo",
                domain = AutonomyDomain.FINANCES,
                risk = ActionRiskLevel.LOW,
                reversible = true,
                dataAccessed = listOf("Projet Voyage à Tokyo"),
                actionCommand = "convertir yen",
                reasoning = "Le yen est à son meilleur niveau du mois pour votre projet Tokyo.",
                impactSummary = "Ouvre le convertisseur interactif Euro / Yen.",
                status = PulseStatus.ACTIVE,
                priority = 3
            )
        )

        fun defaultProactiveRoutines(): List<ProactiveRoutine> = listOf(
            ProactiveRoutine("rt_1", "Veille trajets du matin", "Compare automatiquement RER, Métro et Vélib' 25 min avant chaque rendez-vous.", AutonomyDomain.AGENDA, true),
            ProactiveRoutine("rt_2", "Bouclier doublons d'abonnements", "Alerte si un renouvellement augmente de tarif ou reste inutilisé 30 jours.", AutonomyDomain.FINANCES, true),
            ProactiveRoutine("rt_3", "Résumé météo du soir", "Suggère parapluie ou veste si la probabilité de pluie dépasse 50 %.", AutonomyDomain.PROACTIVE, true),
            ProactiveRoutine("rt_4", "Brouillons SMS retard", "Prépare un message court à vos contacts dès qu'un transport dépasse 10 min de retard.", AutonomyDomain.MESSAGES, false)
        )

        fun defaultAutonomyPolicy(): AutonomyPolicy = AutonomyPolicy(
            globalLevel = AutonomyLevel.AUTO_SAFE,
            domainLevels = mapOf(
                AutonomyDomain.FINANCES to AutonomyLevel.ASK_EVERY_TIME,
                AutonomyDomain.AGENDA to AutonomyLevel.AUTO_SAFE,
                AutonomyDomain.MESSAGES to AutonomyLevel.ASK_EVERY_TIME,
                AutonomyDomain.APPS to AutonomyLevel.AUTO_SAFE,
                AutonomyDomain.PROACTIVE to AutonomyLevel.AUTO_TRUSTED
            )
        )

        fun defaultPendingPermissions(): List<PermissionRequest> = listOf(
            PermissionRequest(
                requestId = "perm_gmail_recap",
                domain = AutonomyDomain.MESSAGES,
                appName = "Gmail",
                actionTitle = "Envoyer le récapitulatif Studio Design à Camille",
                reasoning = "L'étape de validation visuelle arrive à échéance aujourd'hui à 17h.",
                impactSummary = "Envoie 1 e-mail concis depuis votre adresse principale.",
                riskLevel = ActionRiskLevel.MODERATE,
                reversible = false,
                dataAccessed = listOf("Notes Studio Design", "Contact Camille"),
                status = PermissionStatus.PENDING,
                actionCommand = "guide tokyo"
            )
        )

        fun defaultAuditLog(): List<AuditLogEntry> = listOf(
            AuditLogEntry("aud_1", "12:15", AutonomyDomain.AGENDA, "Google Agenda", "Ajout de la marge +8 min (Ligne 14)", "Exécutée auto", reversible = true),
            AuditLogEntry("aud_2", "10:40", AutonomyDomain.FINANCES, "Bouclier Cartes", "Plafond Adobe vérifié à 25,00 €", "Confirmée", reversible = true),
            AuditLogEntry("aud_3", "Hier", AutonomyDomain.PROACTIVE, "Météo Paris", "Carte pluie préparée avant le retour", "Exécutée auto", reversible = true)
        )

        fun defaultConnectedApps(): List<McpAppServer> = listOf(
            McpAppServer(
                serverId = "app_gcal",
                name = "Google Agenda",
                category = "Temps",
                description = "Synchronise vos rendez-vous, marges de trajet et créneaux libres.",
                endpointUrl = "https://calendar.google.com",
                connected = true,
                builtin = true,
                scopes = listOf("Lire l'agenda", "Proposer un créneau"),
                tools = listOf(
                    McpToolSpec("list_events", "Agenda du jour", "Lit les prochains rendez-vous", false),
                    McpToolSpec("create_event", "Ajouter un moment", "Crée un rendez-vous avec votre accord", true)
                ),
                sampleIntent = "rer itinéraire",
                callCount = 14
            ),
            McpAppServer(
                serverId = "app_gmail",
                name = "Gmail",
                category = "Messages",
                description = "Extrait vos réservations, billets et prépare des réponses courtes.",
                endpointUrl = "https://mail.google.com",
                connected = true,
                builtin = true,
                scopes = listOf("Billets & reçus", "Brouillons"),
                tools = listOf(
                    McpToolSpec("draft_reply", "Préparer un brouillon", "Rédige sans envoyer", false),
                    McpToolSpec("send_mail", "Envoyer un message", "Demande toujours validation", true)
                ),
                sampleIntent = "permission gmail",
                callCount = 7
            ),
            McpAppServer(
                serverId = "app_notion",
                name = "Notion",
                category = "Projets",
                description = "Relie vos listes de voyage et vos notes de projets personnels.",
                endpointUrl = "https://api.notion.com",
                connected = true,
                builtin = true,
                scopes = listOf("Pages projets", "Tâches"),
                tools = listOf(McpToolSpec("project_sync", "Synchroniser une étape", "Met à jour votre progression", true)),
                sampleIntent = "guide tokyo",
                callCount = 9
            ),
            McpAppServer(
                serverId = "app_sncf",
                name = "SNCF Connect",
                category = "Transports",
                description = "Compare les trains en direct et affiche vos billets au bon moment.",
                endpointUrl = "https://sncf-connect.com",
                connected = true,
                builtin = true,
                scopes = listOf("Horaires en direct", "Tarifs TGV"),
                tools = listOf(McpToolSpec("compare_tgv", "Comparer les TGV", "Affiche le tableau des meilleurs tarifs", false)),
                sampleIntent = "tableau comparatif train",
                callCount = 6
            ),
            McpAppServer(
                serverId = "app_spotify",
                name = "Spotify",
                category = "Quotidien",
                description = "Lance votre ambiance Focus pendant vos sprints de 15 minutes.",
                endpointUrl = "https://api.spotify.com",
                connected = false,
                builtin = true,
                scopes = listOf("Lecture en cours", "Playlists Focus"),
                tools = listOf(McpToolSpec("play_focus", "Ambiance Focus", "Démarre une playlist calme", true)),
                sampleIntent = "quiz tokyo",
                callCount = 2
            ),
            McpAppServer(
                serverId = "app_bank",
                name = "Banque & Cartes",
                category = "Argent",
                description = "Reste-à-vivre en direct, reçus détaillés et cartes virtuelles protégées.",
                endpointUrl = "https://vault.qelya.app",
                connected = true,
                builtin = true,
                scopes = listOf("Soldes & reçus", "Cartes virtuelles"),
                tools = listOf(McpToolSpec("split_note", "Partager une addition", "Répartit une note au centime près", false)),
                sampleIntent = "partager addition",
                callCount = 21
            )
        )

        fun defaultAuthProfile(): AuthUserProfile = AuthUserProfile(
            userId = "usr_alex",
            displayName = "Alex Martin",
            email = "alex@qelya.app",
            region = SovereignRegion.EUROPE_PARIS,
            currency = "EUR",
            passkeys = listOf(
                PasskeyRecord("pk_pixel9", "Pixel 9 Pro · Empreinte", "12 nov. 2026", "À l'instant", true),
                PasskeyRecord("pk_macbook", "MacBook Pro · Touch ID", "04 oct. 2026", "Hier · 22:10", true)
            ),
            sessions = listOf(
                DeviceSessionRecord("sess_android", "Pixel 9 Pro (Cet appareil)", "Passkey biométrique", SovereignRegion.EUROPE_PARIS, "Actif maintenant", true),
                DeviceSessionRecord("sess_web", "Chrome · macOS Paris", "Passkey", SovereignRegion.EUROPE_PARIS, "Il y a 2 h", false)
            )
        )
    }
}
