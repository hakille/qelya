import Foundation
import Observation

// MARK: - Binary Wire Frame Models (Internal Protocol Layer)

/// Binary wire frame opcodes (`0x01..=0x05`).
public enum LcbpOpCode: UInt8, Codable, Sendable {
    case cardInit = 0x01
    case componentPatch = 0x02
    case actionBind = 0x03
    case txChallenge = 0x04
    case cardClose = 0x05
}

/// Binary wire frame envelope aligned with gateway `/ws/lcbp` framing.
public struct LcbpFrameEnvelope: Codable, Sendable, Equatable {
    public let magic: UInt8
    public let version: UInt8
    public let opCode: LcbpOpCode
    public let cardId: UInt64
    public let frameSeq: UInt32
    public let payload: Data
    public let authTag: Data

    public init(
        magic: UInt8 = 0x4C,
        version: UInt8 = 0x01,
        opCode: LcbpOpCode,
        cardId: UInt64,
        frameSeq: UInt32,
        payload: Data,
        authTag: Data = Data(repeating: 0, count: 16)
    ) {
        self.magic = magic
        self.version = version
        self.opCode = opCode
        self.cardId = cardId
        self.frameSeq = frameSeq
        self.payload = payload
        self.authTag = authTag
    }
}

// MARK: - Master Deck Domain Models (French Flagship Consumer Copy)

public enum MasterCardKind: String, CaseIterable, Identifiable, Codable, Sendable {
    case vaultPay = "vault_pay"
    case livingTimeline = "living_timeline"
    case executionDeck = "execution_deck"
    case spatialRadar = "spatial_radar"

    public var id: String { rawValue }

    public var title: String {
        switch self {
        case .vaultPay: return "Argent"
        case .livingTimeline: return "Temps"
        case .executionDeck: return "Projets"
        case .spatialRadar: return "Autour"
        }
    }

    public var eyebrow: String {
        switch self {
        case .vaultPay: return "COMPTE & CARTES"
        case .livingTimeline: return "AUJOURD’HUI"
        case .executionDeck: return "CAP & FOCUS"
        case .spatialRadar: return "PARIS • MARAIS"
        }
    }

    public var iconName: String {
        switch self {
        case .vaultPay: return "creditcard.fill"
        case .livingTimeline: return "clock.fill"
        case .executionDeck: return "target"
        case .spatialRadar: return "location.fill"
        }
    }
}

public enum VirtualCardStatus: Codable, Sendable, Equatable {
    case active
    case capped(limitMinor: Int64)
    case frozen

    public var label: String {
        switch self {
        case .active: return "Active"
        case .capped(let limit): return "Plafond \(LiquidCurrency.format(minor: limit, currency: "EUR"))"
        case .frozen: return "Gelée"
        }
    }

    public var isFrozen: Bool {
        if case .frozen = self { return true }
        return false
    }

    public var capLimitMinor: Int64? {
        if case .capped(let limit) = self { return limit }
        return nil
    }
}

public struct SubscriptionRecord: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let merchantId: String
    public let merchantName: String
    public let category: String
    public let amountMinor: Int64
    public let currency: String
    public let renewalDate: String
    public let virtualCardLast4: String
    public var status: VirtualCardStatus

    public init(
        id: String,
        merchantId: String,
        merchantName: String,
        category: String,
        amountMinor: Int64,
        currency: String,
        renewalDate: String,
        virtualCardLast4: String,
        status: VirtualCardStatus
    ) {
        self.id = id
        self.merchantId = merchantId
        self.merchantName = merchantName
        self.category = category
        self.amountMinor = amountMinor
        self.currency = currency
        self.renewalDate = renewalDate
        self.virtualCardLast4 = virtualCardLast4
        self.status = status
    }
}

public struct RecentTransaction: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let merchantName: String
    public let amountMinor: Int64
    public let currency: String
    public let timestampLabel: String
    public let category: String
    public let location: String
    public let paymentMethod: String

    public init(
        id: String,
        merchantName: String,
        amountMinor: Int64,
        currency: String,
        timestampLabel: String,
        category: String,
        location: String = "Paris",
        paymentMethod: String = "Carte Titane ••7741"
    ) {
        self.id = id
        self.merchantName = merchantName
        self.amountMinor = amountMinor
        self.currency = currency
        self.timestampLabel = timestampLabel
        self.category = category
        self.location = location
        self.paymentMethod = paymentMethod
    }
}

public struct QuickPayContact: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let name: String
    public let initials: String
    public let handle: String
    public let tone: SemanticTone

    public init(id: String, name: String, initials: String, handle: String, tone: SemanticTone) {
        self.id = id
        self.name = name
        self.initials = initials
        self.handle = handle
        self.tone = tone
    }
}

public struct VaultDeckState: Codable, Sendable, Equatable {
    public var checkingBalanceMinor: Int64
    public var reservedBudgetMinor: Int64
    public var monthlyBudgetMinor: Int64
    public var currency: String
    public var subscriptions: [SubscriptionRecord]
    public var recentTransactions: [RecentTransaction]
    public var activeSingleUseCardMask: String
    public var primaryCardFrozen: Bool
    public var cardHolderName: String

    public var remainingToLiveMinor: Int64 {
        max(0, checkingBalanceMinor - reservedBudgetMinor)
    }

    public var budgetPaceProgress: Double {
        guard monthlyBudgetMinor > 0 else { return 0 }
        let ratio = Double(remainingToLiveMinor) / Double(monthlyBudgetMinor)
        return min(1.0, max(0.05, ratio))
    }

    public init(
        checkingBalanceMinor: Int64,
        reservedBudgetMinor: Int64,
        monthlyBudgetMinor: Int64 = 150_000,
        currency: String,
        subscriptions: [SubscriptionRecord],
        recentTransactions: [RecentTransaction] = [],
        activeSingleUseCardMask: String = "4532 •••• •••• 7741",
        primaryCardFrozen: Bool = false,
        cardHolderName: String = "ALEX MOREAU"
    ) {
        self.checkingBalanceMinor = checkingBalanceMinor
        self.reservedBudgetMinor = reservedBudgetMinor
        self.monthlyBudgetMinor = monthlyBudgetMinor
        self.currency = currency
        self.subscriptions = subscriptions
        self.recentTransactions = recentTransactions
        self.activeSingleUseCardMask = activeSingleUseCardMask
        self.primaryCardFrozen = primaryCardFrozen
        self.cardHolderName = cardHolderName
    }
}

public struct TimelineEventItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let timeLabel: String
    public let title: String
    public let location: String
    public let transitMarginMin: Int
    public let status: SemanticTone
    public let correctiveAction: String?
    public var isCompleted: Bool

    public init(
        id: String,
        timeLabel: String,
        title: String,
        location: String,
        transitMarginMin: Int,
        status: SemanticTone,
        correctiveAction: String?,
        isCompleted: Bool = false
    ) {
        self.id = id
        self.timeLabel = timeLabel
        self.title = title
        self.location = location
        self.transitMarginMin = transitMarginMin
        self.status = status
        self.correctiveAction = correctiveAction
        self.isCompleted = isCompleted
    }
}

public struct LivingTimelineState: Codable, Sendable, Equatable {
    public var currentTimeLabel: String
    public var weatherStripSummary: String
    public var weatherTempC: Int
    public var weatherIcon: String
    public var activeDelaySummary: String?
    public var dynamicMarginMinutes: Int
    public var sentMessagePreview: String?
    public var events: [TimelineEventItem]

    public init(
        currentTimeLabel: String,
        weatherStripSummary: String = "Éclaircies puis averses à 17h",
        weatherTempC: Int = 14,
        weatherIcon: String = "cloud.sun.fill",
        activeDelaySummary: String?,
        dynamicMarginMinutes: Int,
        sentMessagePreview: String? = nil,
        events: [TimelineEventItem]
    ) {
        self.currentTimeLabel = currentTimeLabel
        self.weatherStripSummary = weatherStripSummary
        self.weatherTempC = weatherTempC
        self.weatherIcon = weatherIcon
        self.activeDelaySummary = activeDelaySummary
        self.dynamicMarginMinutes = dynamicMarginMinutes
        self.sentMessagePreview = sentMessagePreview
        self.events = events
    }
}

public struct ExecutionProjectItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let title: String
    public let category: String
    public var progressPct: Int
    public let nextMicroAction: String
    public let dueHint: String
    public var completed: Bool

    public init(
        id: String,
        title: String,
        category: String,
        progressPct: Int,
        nextMicroAction: String,
        dueHint: String,
        completed: Bool
    ) {
        self.id = id
        self.title = title
        self.category = category
        self.progressPct = progressPct
        self.nextMicroAction = nextMicroAction
        self.dueHint = dueHint
        self.completed = completed
    }
}

public struct TransitNearbyItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let line: String
    public let station: String
    public let etaMinutes: Int
    public let statusLabel: String
    public let tone: SemanticTone

    public init(
        id: String,
        line: String,
        station: String,
        etaMinutes: Int,
        statusLabel: String,
        tone: SemanticTone
    ) {
        self.id = id
        self.line = line
        self.station = station
        self.etaMinutes = etaMinutes
        self.statusLabel = statusLabel
        self.tone = tone
    }
}

public struct SpatialServicePin: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let serviceId: String
    public let name: String
    public let category: String
    public let address: String
    public let lat: Double
    public let lng: Double
    public let etaMinutes: Int
    public let priceHint: String
    public let highlight: Bool
    public let launchIntent: String
    public let mapX: Double
    public let mapY: Double

    public init(
        id: String,
        serviceId: String,
        name: String,
        category: String,
        address: String = "Le Marais, Paris 4e",
        lat: Double,
        lng: Double,
        etaMinutes: Int,
        priceHint: String,
        highlight: Bool,
        launchIntent: String,
        mapX: Double = 0.5,
        mapY: Double = 0.5
    ) {
        self.id = id
        self.serviceId = serviceId
        self.name = name
        self.category = category
        self.address = address
        self.lat = lat
        self.lng = lng
        self.etaMinutes = etaMinutes
        self.priceHint = priceHint
        self.highlight = highlight
        self.launchIntent = launchIntent
        self.mapX = mapX
        self.mapY = mapY
    }
}

// MARK: - 21 Atomic Pre-Verified Primitives (`0x01..=0x15`)

/// `0x01` Primary KPI / header statistic.
public struct HeaderStatData: Codable, Sendable, Equatable {
    public let title: String
    public let value: String
    public let unit: String
    public let deltaBadge: String?
    public let tone: SemanticTone

    public init(title: String, value: String, unit: String, deltaBadge: String?, tone: SemanticTone) {
        self.title = title
        self.value = value
        self.unit = unit
        self.deltaBadge = deltaBadge
        self.tone = tone
    }
}

/// WGS84 point inside `SpatialMiniMapData`.
public struct GeoPoint: Codable, Sendable, Equatable {
    public let lat: Double
    public let lng: Double

    public init(lat: Double, lng: Double) {
        self.lat = lat
        self.lng = lng
    }
}

public struct SpatialMapMarker: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let label: String
    public let lat: Double
    public let lng: Double
    public let etaMin: Int
    public let priceLabel: String
    public let highlight: Bool

    public init(id: String, label: String, lat: Double, lng: Double, etaMin: Int, priceLabel: String, highlight: Bool) {
        self.id = id
        self.label = label
        self.lat = lat
        self.lng = lng
        self.etaMin = etaMin
        self.priceLabel = priceLabel
        self.highlight = highlight
    }
}

/// `0x02` Compact spatial mini-map with route polyline and markers.
public struct SpatialMiniMapData: Codable, Sendable, Equatable {
    public let centerLat: Double
    public let centerLng: Double
    public let zoom: Double
    public let routeLabel: String
    public let routePolyline: [GeoPoint]
    public let markers: [SpatialMapMarker]

    public init(
        centerLat: Double,
        centerLng: Double,
        zoom: Double,
        routeLabel: String,
        routePolyline: [GeoPoint] = [],
        markers: [SpatialMapMarker]
    ) {
        self.centerLat = centerLat
        self.centerLng = centerLng
        self.zoom = zoom
        self.routeLabel = routeLabel
        self.routePolyline = routePolyline
        self.markers = markers
    }
}

public struct SelectableOption: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let title: String
    public let subtitle: String
    public let badge: String?
    public let metric: String
    public let priceMinor: Int64
    public let currency: String

    public init(id: String, title: String, subtitle: String, badge: String?, metric: String, priceMinor: Int64, currency: String) {
        self.id = id
        self.title = title
        self.subtitle = subtitle
        self.badge = badge
        self.metric = metric
        self.priceMinor = priceMinor
        self.currency = currency
    }
}

/// `0x03` 2..=4 comparable options selector.
public struct OptionSelectorData: Codable, Sendable, Equatable {
    public let prompt: String
    public var selectedId: String
    public let options: [SelectableOption]

    public init(prompt: String, selectedId: String, options: [SelectableOption]) {
        self.prompt = prompt
        self.selectedId = selectedId
        self.options = options
    }
}

public struct SplitParticipant: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let name: String
    public var shareMinor: Int64
    public var locked: Bool
    public let paid: Bool

    public init(id: String, name: String, shareMinor: Int64, locked: Bool, paid: Bool) {
        self.id = id
        self.name = name
        self.shareMinor = shareMinor
        self.locked = locked
        self.paid = paid
    }
}

/// `0x04` Cent-exact bill/expense split allocator.
public struct SplitAllocatorData: Codable, Sendable, Equatable {
    public let totalMinor: Int64
    public let currency: String
    public var participants: [SplitParticipant]

    public var isExactSumValid: Bool {
        participants.reduce(0) { $0 + $1.shareMinor } == totalMinor
    }

    public init(totalMinor: Int64, currency: String, participants: [SplitParticipant]) {
        self.totalMinor = totalMinor
        self.currency = currency
        self.participants = participants
    }
}

public struct TimeSlotItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let timeLabel: String
    public let marginLabel: String
    public let conflict: Bool
    public let recommended: Bool

    public init(id: String, timeLabel: String, marginLabel: String, conflict: Bool, recommended: Bool) {
        self.id = id
        self.timeLabel = timeLabel
        self.marginLabel = marginLabel
        self.conflict = conflict
        self.recommended = recommended
    }
}

/// `0x05` Interactive schedule time slot picker.
public struct TimeSlotPickerData: Codable, Sendable, Equatable {
    public let dateLabel: String
    public var selectedSlotId: String
    public let slots: [TimeSlotItem]

    public init(dateLabel: String, selectedSlotId: String, slots: [TimeSlotItem]) {
        self.dateLabel = dateLabel
        self.selectedSlotId = selectedSlotId
        self.slots = slots
    }
}

/// `0x06` Locked Zero-Trust Payment Trigger Component.
public struct VerifiedPayTriggerData: Codable, Sendable, Equatable {
    public let challengeId: String
    public let merchantId: String
    public let merchantName: String
    public let amountMinor: Int64
    public let currency: String
    public let nonceHex: String
    public let expiresAtEpoch: Int64
    public let serverAttestationHex: String
    public let holdDurationMs: Int
    public let rail: String

    /// Enforces the mandatory minimum 800 ms continuous press hold.
    public var enforcedHoldDurationMs: Int {
        max(holdDurationMs, LiquidTokens.Security.minimumPayHoldDurationMs)
    }

    public var shortNonceDigest: String {
        let prefix = nonceHex.prefix(8)
        let suffix = nonceHex.suffix(4)
        return "\(prefix)…\(suffix)"
    }

    public init(
        challengeId: String,
        merchantId: String,
        merchantName: String,
        amountMinor: Int64,
        currency: String,
        nonceHex: String,
        expiresAtEpoch: Int64,
        serverAttestationHex: String,
        holdDurationMs: Int,
        rail: String
    ) {
        self.challengeId = challengeId
        self.merchantId = merchantId
        self.merchantName = merchantName
        self.amountMinor = amountMinor
        self.currency = currency
        self.nonceHex = nonceHex
        self.expiresAtEpoch = expiresAtEpoch
        self.serverAttestationHex = serverAttestationHex
        self.holdDurationMs = holdDurationMs
        self.rail = rail
    }
}

/// `0x07` Recurring subscription monitor card node.
public struct SubscriptionGuardData: Codable, Sendable, Equatable {
    public let subscriptionId: String
    public let merchantName: String
    public let category: String
    public let amountMinor: Int64
    public let currency: String
    public let renewalDate: String
    public let virtualCardLast4: String
    public var status: VirtualCardStatus

    public init(
        subscriptionId: String,
        merchantName: String,
        category: String,
        amountMinor: Int64,
        currency: String,
        renewalDate: String,
        virtualCardLast4: String,
        status: VirtualCardStatus
    ) {
        self.subscriptionId = subscriptionId
        self.merchantName = merchantName
        self.category = category
        self.amountMinor = amountMinor
        self.currency = currency
        self.renewalDate = renewalDate
        self.virtualCardLast4 = virtualCardLast4
        self.status = status
    }
}

/// `0x08` Chronological timeline stream node.
public struct TimelineStreamData: Codable, Sendable, Equatable {
    public let currentTimeLabel: String
    public let delayAlert: String?
    public let events: [TimelineEventItem]

    public init(currentTimeLabel: String, delayAlert: String?, events: [TimelineEventItem]) {
        self.currentTimeLabel = currentTimeLabel
        self.delayAlert = delayAlert
        self.events = events
    }
}

/// `0x09` Project progress and concrete micro-action node.
public struct ProjectMicroActionData: Codable, Sendable, Equatable {
    public let projectId: String
    public let title: String
    public let category: String
    public let progressPct: Int
    public let nextAction: String
    public let dueHint: String?
    public var completed: Bool

    public init(
        projectId: String,
        title: String,
        category: String,
        progressPct: Int,
        nextAction: String,
        dueHint: String?,
        completed: Bool
    ) {
        self.projectId = projectId
        self.title = title
        self.category = category
        self.progressPct = progressPct
        self.nextAction = nextAction
        self.dueHint = dueHint
        self.completed = completed
    }
}

public struct PriceHistoryPoint: Identifiable, Codable, Sendable, Equatable {
    public var id: String { dateLabel }
    public let dateLabel: String
    public let priceMinor: Int64

    public init(dateLabel: String, priceMinor: Int64) {
        self.dateLabel = dateLabel
        self.priceMinor = priceMinor
    }
}

/// `0x0A` Retail vs online price comparator.
public struct PriceComparatorData: Codable, Sendable, Equatable {
    public let productName: String
    public let storePriceMinor: Int64
    public let bestOnlineMinor: Int64
    public let currency: String
    public let merchantOnline: String
    public let priceHistory: [PriceHistoryPoint]
    public let singleUseCardReady: Bool

    public var savingsMinor: Int64 {
        max(0, storePriceMinor - bestOnlineMinor)
    }

    public init(
        productName: String,
        storePriceMinor: Int64,
        bestOnlineMinor: Int64,
        currency: String,
        merchantOnline: String,
        priceHistory: [PriceHistoryPoint],
        singleUseCardReady: Bool
    ) {
        self.productName = productName
        self.storePriceMinor = storePriceMinor
        self.bestOnlineMinor = bestOnlineMinor
        self.currency = currency
        self.merchantOnline = merchantOnline
        self.priceHistory = priceHistory
        self.singleUseCardReady = singleUseCardReady
    }
}

public struct FilteredListItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let title: String
    public let subtitle: String
    public let priceLabel: String
    public let tags: [String]
    public let compatible: Bool

    public init(id: String, title: String, subtitle: String, priceLabel: String, tags: [String], compatible: Bool) {
        self.id = id
        self.title = title
        self.subtitle = subtitle
        self.priceLabel = priceLabel
        self.tags = tags
        self.compatible = compatible
    }
}

/// `0x0B` Tag-filterable item list.
public struct FilteredListData: Codable, Sendable, Equatable {
    public let heading: String
    public let filterTags: [String]
    public let items: [FilteredListItem]

    public init(heading: String, filterTags: [String], items: [FilteredListItem]) {
        self.heading = heading
        self.filterTags = filterTags
        self.items = items
    }
}

/// `0x0C` QR / NFC payment or share badge.
public struct QrPayBadgeData: Codable, Sendable, Equatable {
    public let label: String
    public let payload: String
    public let shareUrl: String?
    public let nfcReady: Bool
    public let amountMinor: Int64?
    public let currency: String?

    public init(label: String, payload: String, shareUrl: String?, nfcReady: Bool, amountMinor: Int64?, currency: String?) {
        self.label = label
        self.payload = payload
        self.shareUrl = shareUrl
        self.nfcReady = nfcReady
        self.amountMinor = amountMinor
        self.currency = currency
    }
}

/// `0x0D` Semantic alert banner.
public struct AlertBannerData: Codable, Sendable, Equatable {
    public let tone: SemanticTone
    public let title: String
    public let message: String
    public let actionLabel: String?
    public let actionIntent: String?

    public init(tone: SemanticTone, title: String, message: String, actionLabel: String?, actionIntent: String?) {
        self.tone = tone
        self.title = title
        self.message = message
        self.actionLabel = actionLabel
        self.actionIntent = actionIntent
    }
}

/// `0x0E` Progressive loading skeleton.
public struct ProgressSkeletonData: Codable, Sendable, Equatable {
    public let stageLabel: String
    public let progressPct: Int
    public let estimatedMs: Int

    public init(stageLabel: String, progressPct: Int, estimatedMs: Int) {
        self.stageLabel = stageLabel
        self.progressPct = progressPct
        self.estimatedMs = estimatedMs
    }
}

/// Single quick-action chip inside `0x0F`.
public struct ActionChipItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let label: String
    public let intentCommand: String
    public let tone: SemanticTone

    public init(id: String, label: String, intentCommand: String, tone: SemanticTone) {
        self.id = id
        self.label = label
        self.intentCommand = intentCommand
        self.tone = tone
    }
}

// MARK: - 6 New Rich Consumer Primitives (`0x10..=0x15`)

public struct HourlyWeatherItem: Identifiable, Codable, Sendable, Equatable {
    public var id: String { hour }
    public let hour: String
    public let tempC: Int
    public let precipPct: Int

    public init(hour: String, tempC: Int, precipPct: Int) {
        self.hour = hour
        self.tempC = tempC
        self.precipPct = precipPct
    }
}

public struct DailyWeatherItem: Identifiable, Codable, Sendable, Equatable {
    public var id: String { day }
    public let day: String
    public let iconKind: String
    public let lowC: Int
    public let highC: Int
    public let precipPct: Int

    public init(day: String, iconKind: String, lowC: Int, highC: Int, precipPct: Int) {
        self.day = day
        self.iconKind = iconKind
        self.lowC = lowC
        self.highC = highC
        self.precipPct = precipPct
    }
}

/// `0x10` Rich weather widget.
public struct WeatherWidgetData: Codable, Sendable, Equatable {
    public let city: String
    public let country: String
    public let condition: String
    public let iconKind: String
    public let tempC: Int
    public let feelsLikeC: Int
    public let humidityPct: Int
    public let windKmh: Int
    public let uvIndex: Int
    public let advice: String
    public let hourly: [HourlyWeatherItem]
    public let daily: [DailyWeatherItem]

    public init(
        city: String,
        country: String,
        condition: String,
        iconKind: String,
        tempC: Int,
        feelsLikeC: Int,
        humidityPct: Int,
        windKmh: Int,
        uvIndex: Int,
        advice: String,
        hourly: [HourlyWeatherItem],
        daily: [DailyWeatherItem]
    ) {
        self.city = city
        self.country = country
        self.condition = condition
        self.iconKind = iconKind
        self.tempC = tempC
        self.feelsLikeC = feelsLikeC
        self.humidityPct = humidityPct
        self.windKmh = windKmh
        self.uvIndex = uvIndex
        self.advice = advice
        self.hourly = hourly
        self.daily = daily
    }
}

public struct CalcSliderItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let label: String
    public var value: Double
    public let min: Double
    public let max: Double
    public let step: Double
    public let unit: String

    public init(id: String, label: String, value: Double, min: Double, max: Double, step: Double, unit: String) {
        self.id = id
        self.label = label
        self.value = value
        self.min = min
        self.max = max
        self.step = step
        self.unit = unit
    }
}

/// `0x11` Interactive calculator & simulation card.
public struct CalculatorCardData: Codable, Sendable, Equatable {
    public let title: String
    public let expression: String
    public let resultDisplay: String
    public let unit: String?
    public let mode: String // "loan" | "currency" | "vat" | "arithmetic"
    public let formulaSteps: [String]
    public let sliders: [CalcSliderItem]

    public init(
        title: String,
        expression: String,
        resultDisplay: String,
        unit: String?,
        mode: String,
        formulaSteps: [String],
        sliders: [CalcSliderItem]
    ) {
        self.title = title
        self.expression = expression
        self.resultDisplay = resultDisplay
        self.unit = unit
        self.mode = mode
        self.formulaSteps = formulaSteps
        self.sliders = sliders
    }
}

public struct QuizOptionItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let label: String
    public let detail: String?

    public init(id: String, label: String, detail: String? = nil) {
        self.id = id
        self.label = label
        self.detail = detail
    }
}

public struct QuizQuestionItem: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let prompt: String
    public let options: [QuizOptionItem]
    public let correctOptionId: String?
    public let explanation: String

    public init(id: String, prompt: String, options: [QuizOptionItem], correctOptionId: String?, explanation: String) {
        self.id = id
        self.prompt = prompt
        self.options = options
        self.correctOptionId = correctOptionId
        self.explanation = explanation
    }
}

/// `0x12` Interactive quiz or guided decision questionnaire.
public struct QuizCardData: Codable, Sendable, Equatable {
    public let topic: String
    public let mode: String // "trivia" | "guided_choice"
    public let intro: String
    public let questions: [QuizQuestionItem]

    public init(topic: String, mode: String, intro: String, questions: [QuizQuestionItem]) {
        self.topic = topic
        self.mode = mode
        self.intro = intro
        self.questions = questions
    }
}

public struct KeyFactItem: Identifiable, Codable, Sendable, Equatable {
    public var id: String { label }
    public let label: String
    public let value: String

    public init(label: String, value: String) {
        self.label = label
        self.value = value
    }
}

public struct KnowledgeSectionItem: Identifiable, Codable, Sendable, Equatable {
    public var id: String { heading }
    public let heading: String
    public let body: String

    public init(heading: String, body: String) {
        self.heading = heading
        self.body = body
    }
}

public struct KnowledgeSourceItem: Identifiable, Codable, Sendable, Equatable {
    public var id: String { "\(title)-\(domain)" }
    public let title: String
    public let domain: String

    public init(title: String, domain: String) {
        self.title = title
        self.domain = domain
    }
}

/// `0x13` Editorial knowledge / entity card.
public struct KnowledgeCardData: Codable, Sendable, Equatable {
    public let entityTitle: String
    public let categoryBadge: String
    public let subtitle: String
    public let summary: String
    public let imageKey: String?
    public let keyFacts: [KeyFactItem]
    public let sections: [KnowledgeSectionItem]
    public let sources: [KnowledgeSourceItem]

    public init(
        entityTitle: String,
        categoryBadge: String,
        subtitle: String,
        summary: String,
        imageKey: String?,
        keyFacts: [KeyFactItem],
        sections: [KnowledgeSectionItem],
        sources: [KnowledgeSourceItem]
    ) {
        self.entityTitle = entityTitle
        self.categoryBadge = categoryBadge
        self.subtitle = subtitle
        self.summary = summary
        self.imageKey = imageKey
        self.keyFacts = keyFacts
        self.sections = sections
        self.sources = sources
    }
}

/// `0x14` Structured tabular data comparison.
public struct DataTableData: Codable, Sendable, Equatable {
    public let caption: String
    public let columns: [String]
    public let rows: [[String]]
    public let highlightRow: Int?

    public init(caption: String, columns: [String], rows: [[String]], highlightRow: Int?) {
        self.caption = caption
        self.columns = columns
        self.rows = rows
        self.highlightRow = highlightRow
    }
}

/// `0x15` Explainable AI autonomy & permission gate card.
public struct PermissionGateCardData: Codable, Sendable, Equatable {
    public let requestId: String
    public let domain: String
    public let appName: String
    public let actionTitle: String
    public let reasoning: String
    public let impactSummary: String
    public let riskLevel: String
    public let reversible: Bool
    public let dataAccessed: [String]
    public let currentAutonomyLevel: Int
    public var status: String
    public let actionCommand: String

    public init(
        requestId: String,
        domain: String,
        appName: String,
        actionTitle: String,
        reasoning: String,
        impactSummary: String,
        riskLevel: String,
        reversible: Bool,
        dataAccessed: [String],
        currentAutonomyLevel: Int,
        status: String,
        actionCommand: String
    ) {
        self.requestId = requestId
        self.domain = domain
        self.appName = appName
        self.actionTitle = actionTitle
        self.reasoning = reasoning
        self.impactSummary = impactSummary
        self.riskLevel = riskLevel
        self.reversible = reversible
        self.dataAccessed = dataAccessed
        self.currentAutonomyLevel = currentAutonomyLevel
        self.status = status
        self.actionCommand = actionCommand
    }
}

/// All 21 Atomic Pre-Verified UI Primitives (`0x01..=0x15`).
public enum PrimitiveNode: Identifiable, Codable, Sendable, Equatable {
    case headerStat(id: String, HeaderStatData)
    case spatialMiniMap(id: String, SpatialMiniMapData)
    case optionSelector(id: String, OptionSelectorData)
    case splitAllocator(id: String, SplitAllocatorData)
    case timeSlotPicker(id: String, TimeSlotPickerData)
    case verifiedPayTrigger(id: String, VerifiedPayTriggerData)
    case subscriptionGuard(id: String, SubscriptionGuardData)
    case timelineStream(id: String, TimelineStreamData)
    case projectMicroAction(id: String, ProjectMicroActionData)
    case priceComparator(id: String, PriceComparatorData)
    case filteredList(id: String, FilteredListData)
    case qrPayBadge(id: String, QrPayBadgeData)
    case alertBanner(id: String, AlertBannerData)
    case progressSkeleton(id: String, ProgressSkeletonData)
    case actionChipRow(id: String, [ActionChipItem])
    case weatherWidget(id: String, WeatherWidgetData)
    case calculatorCard(id: String, CalculatorCardData)
    case quizCard(id: String, QuizCardData)
    case knowledgeCard(id: String, KnowledgeCardData)
    case dataTable(id: String, DataTableData)
    case permissionGateCard(id: String, PermissionGateCardData)

    public var id: String {
        switch self {
        case .headerStat(let id, _),
             .spatialMiniMap(let id, _),
             .optionSelector(let id, _),
             .splitAllocator(let id, _),
             .timeSlotPicker(let id, _),
             .verifiedPayTrigger(let id, _),
             .subscriptionGuard(let id, _),
             .timelineStream(let id, _),
             .projectMicroAction(let id, _),
             .priceComparator(let id, _),
             .filteredList(let id, _),
             .qrPayBadge(let id, _),
             .alertBanner(let id, _),
             .progressSkeleton(let id, _),
             .actionChipRow(let id, _),
             .weatherWidget(let id, _),
             .calculatorCard(let id, _),
             .quizCard(let id, _),
             .knowledgeCard(let id, _),
             .dataTable(let id, _),
             .permissionGateCard(let id, _):
            return id
        }
    }

    public var binaryTag: UInt8 {
        switch self {
        case .headerStat: return 0x01
        case .spatialMiniMap: return 0x02
        case .optionSelector: return 0x03
        case .splitAllocator: return 0x04
        case .timeSlotPicker: return 0x05
        case .verifiedPayTrigger: return 0x06
        case .subscriptionGuard: return 0x07
        case .timelineStream: return 0x08
        case .projectMicroAction: return 0x09
        case .priceComparator: return 0x0A
        case .filteredList: return 0x0B
        case .qrPayBadge: return 0x0C
        case .alertBanner: return 0x0D
        case .progressSkeleton: return 0x0E
        case .actionChipRow: return 0x0F
        case .weatherWidget: return 0x10
        case .calculatorCard: return 0x11
        case .quizCard: return 0x12
        case .knowledgeCard: return 0x13
        case .dataTable: return 0x14
        case .permissionGateCard: return 0x15
        }
    }
}

public struct EphemeralCard: Identifiable, Codable, Sendable, Equatable {
    public let cardId: UInt64
    public let title: String
    public let subtitle: String
    public let sourceServiceId: String
    public let tone: SemanticTone
    public var nodes: [PrimitiveNode]
    public let latencyMs: Int

    public var id: UInt64 { cardId }

    public init(
        cardId: UInt64,
        title: String,
        subtitle: String,
        sourceServiceId: String,
        tone: SemanticTone,
        nodes: [PrimitiveNode],
        latencyMs: Int
    ) {
        self.cardId = cardId
        self.title = title
        self.subtitle = subtitle
        self.sourceServiceId = sourceServiceId
        self.tone = tone
        self.nodes = nodes
        self.latencyMs = latencyMs
    }
}

public struct PaymentSettlementReceipt: Codable, Sendable, Equatable {
    public let receiptId: String
    public let challengeId: String
    public let merchantName: String
    public let amountMinor: Int64
    public let currency: String
    public let settledAtEpoch: Int64
    public let signaturePreviewHex: String
    public let rail: String

    public init(
        receiptId: String,
        challengeId: String,
        merchantName: String,
        amountMinor: Int64,
        currency: String,
        settledAtEpoch: Int64,
        signaturePreviewHex: String,
        rail: String
    ) {
        self.receiptId = receiptId
        self.challengeId = challengeId
        self.merchantName = merchantName
        self.amountMinor = amountMinor
        self.currency = currency
        self.settledAtEpoch = settledAtEpoch
        self.signaturePreviewHex = signaturePreviewHex
        self.rail = rail
    }
}

// MARK: - Proactive Sentinel, AI Autonomy & Audit Log Models

public enum AutonomyLevel: Int, CaseIterable, Codable, Sendable, Identifiable {
    case observer = 0
    case askEveryTime = 1
    case autoSafe = 2
    case autoTrusted = 3

    public var id: Int { rawValue }

    public var shortLabel: String {
        switch self {
        case .observer: return "Observation"
        case .askEveryTime: return "Validation"
        case .autoSafe: return "Encadrée"
        case .autoTrusted: return "Proactive"
        }
    }

    public var titleFR: String {
        switch self {
        case .observer: return "Observation seule"
        case .askEveryTime: return "Validation systématique (recommandé)"
        case .autoSafe: return "Autonomie encadrée"
        case .autoTrusted: return "Pilote proactif"
        }
    }

    public var descriptionFR: String {
        switch self {
        case .observer:
            return "L'assistant analyse votre contexte et propose des cartes sans jamais modifier vos données."
        case .askEveryTime:
            return "Chaque action passe par une carte d'approbation transparente avant exécution."
        case .autoSafe:
            return "Les actions sûres et réversibles s'exécutent automatiquement ; les actions sensibles demandent votre accord."
        case .autoTrusted:
            return "Exécution proactive avec bouton Annuler immédiat. Les paiements restent toujours protégés."
        }
    }

    public var iconName: String {
        switch self {
        case .observer: return "eye.fill"
        case .askEveryTime: return "checkmark.shield.fill"
        case .autoSafe: return "slider.horizontal.3"
        case .autoTrusted: return "bolt.fill"
        }
    }
}

public enum AutonomyDomain: String, CaseIterable, Codable, Sendable, Identifiable {
    case finances
    case agenda
    case messages
    case appsMcp = "apps_mcp"
    case proactive

    public var id: String { rawValue }

    public var labelFR: String {
        switch self {
        case .finances: return "Finances"
        case .agenda: return "Agenda"
        case .messages: return "Messages"
        case .appsMcp: return "Apps connectées"
        case .proactive: return "Sentinelle proactive"
        }
    }

    public var iconName: String {
        switch self {
        case .finances: return "creditcard.fill"
        case .agenda: return "calendar"
        case .messages: return "bubble.left.and.bubble.right.fill"
        case .appsMcp: return "square.grid.2x2.fill"
        case .proactive: return "sparkles"
        }
    }
}

public struct AutonomyPolicy: Codable, Sendable, Equatable {
    public var globalLevel: AutonomyLevel
    public var domainLevels: [AutonomyDomain: AutonomyLevel]

    public init(
        globalLevel: AutonomyLevel = .askEveryTime,
        domainLevels: [AutonomyDomain: AutonomyLevel] = [
            .finances: .askEveryTime,
            .agenda: .askEveryTime,
            .messages: .askEveryTime,
            .appsMcp: .autoSafe,
            .proactive: .autoSafe
        ]
    ) {
        self.globalLevel = globalLevel
        self.domainLevels = domainLevels
    }

    public func effectiveLevel(for domain: AutonomyDomain) -> AutonomyLevel {
        domainLevels[domain] ?? globalLevel
    }
}

public enum PermissionDecision: String, Codable, Sendable {
    case approveOnce = "approve_once"
    case approveAlwaysDomain = "approve_always_domain"
    case deny = "deny"
}

public struct ProactivePulse: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let title: String
    public let summary: String
    public let suggestedActionLabel: String
    public let sourceApp: String
    public let domain: AutonomyDomain
    public let riskLevel: String // "low" | "moderate" | "high"
    public let reversible: Bool
    public let dataAccessed: [String]
    public let actionCommand: String
    public let reasoning: String
    public let impactSummary: String
    public var status: String // "active" | "snoozed" | "dismissed" | "awaiting_permission" | "executed"
    public let priority: Int

    public init(
        id: String,
        title: String,
        summary: String,
        suggestedActionLabel: String,
        sourceApp: String,
        domain: AutonomyDomain,
        riskLevel: String,
        reversible: Bool,
        dataAccessed: [String],
        actionCommand: String,
        reasoning: String,
        impactSummary: String,
        status: String = "active",
        priority: Int = 1
    ) {
        self.id = id
        self.title = title
        self.summary = summary
        self.suggestedActionLabel = suggestedActionLabel
        self.sourceApp = sourceApp
        self.domain = domain
        self.riskLevel = riskLevel
        self.reversible = reversible
        self.dataAccessed = dataAccessed
        self.actionCommand = actionCommand
        self.reasoning = reasoning
        self.impactSummary = impactSummary
        self.status = status
        self.priority = priority
    }
}

public struct ProactiveRoutine: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let title: String
    public let scheduleHint: String
    public let description: String
    public let domain: AutonomyDomain
    public var enabled: Bool

    public init(
        id: String,
        title: String,
        scheduleHint: String,
        description: String,
        domain: AutonomyDomain,
        enabled: Bool = true
    ) {
        self.id = id
        self.title = title
        self.scheduleHint = scheduleHint
        self.description = description
        self.domain = domain
        self.enabled = enabled
    }
}

public struct PermissionRequest: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let domain: AutonomyDomain
    public let appName: String
    public let actionTitle: String
    public let reasoning: String
    public let impactSummary: String
    public let riskLevel: String
    public let reversible: Bool
    public let dataAccessed: [String]
    public var status: String
    public let actionCommand: String

    public init(
        id: String,
        domain: AutonomyDomain,
        appName: String,
        actionTitle: String,
        reasoning: String,
        impactSummary: String,
        riskLevel: String,
        reversible: Bool,
        dataAccessed: [String],
        status: String = "pending",
        actionCommand: String
    ) {
        self.id = id
        self.domain = domain
        self.appName = appName
        self.actionTitle = actionTitle
        self.reasoning = reasoning
        self.impactSummary = impactSummary
        self.riskLevel = riskLevel
        self.reversible = reversible
        self.dataAccessed = dataAccessed
        self.status = status
        self.actionCommand = actionCommand
    }
}

public struct AuditLogEntry: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let timestampLabel: String
    public let domain: AutonomyDomain
    public let appName: String
    public let actionTitle: String
    public let actionCommand: String
    public let autonomyLevel: AutonomyLevel
    public var outcome: String
    public var canUndo: Bool
    public var rolledBack: Bool

    public init(
        id: String,
        timestampLabel: String,
        domain: AutonomyDomain,
        appName: String,
        actionTitle: String,
        actionCommand: String,
        autonomyLevel: AutonomyLevel,
        outcome: String,
        canUndo: Bool,
        rolledBack: Bool = false
    ) {
        self.id = id
        self.timestampLabel = timestampLabel
        self.domain = domain
        self.appName = appName
        self.actionTitle = actionTitle
        self.actionCommand = actionCommand
        self.autonomyLevel = autonomyLevel
        self.outcome = outcome
        self.canUndo = canUndo
        self.rolledBack = rolledBack
    }
}

// MARK: - Connected Apps Models (6 Built-in Consumer Services)

public struct McpToolSpec: Identifiable, Codable, Sendable, Equatable {
    public var id: String { name }
    public let name: String
    public let description: String
    public let isWrite: Bool

    public init(name: String, description: String, isWrite: Bool = false) {
        self.name = name
        self.description = description
        self.isWrite = isWrite
    }
}

public struct McpAppServer: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let name: String
    public let category: String
    public let description: String
    public let endpointUrl: String
    public var connected: Bool
    public let builtin: Bool
    public let iconName: String
    public let accentTone: SemanticTone
    public let scopes: [String]
    public let tools: [McpToolSpec]
    public let sampleIntent: String
    public var callCount: Int

    public init(
        id: String,
        name: String,
        category: String,
        description: String,
        endpointUrl: String,
        connected: Bool,
        builtin: Bool,
        iconName: String,
        accentTone: SemanticTone,
        scopes: [String],
        tools: [McpToolSpec],
        sampleIntent: String,
        callCount: Int = 0
    ) {
        self.id = id
        self.name = name
        self.category = category
        self.description = description
        self.endpointUrl = endpointUrl
        self.connected = connected
        self.builtin = builtin
        self.iconName = iconName
        self.accentTone = accentTone
        self.scopes = scopes
        self.tools = tools
        self.sampleIntent = sampleIntent
        self.callCount = callCount
    }
}

// MARK: - Auth, Passkeys & Sovereign Region Models

public enum SovereignRegion: String, CaseIterable, Codable, Sendable, Identifiable {
    case europeParis = "eu-west-paris"
    case americaNewYork = "us-east-virginia"
    case asiaTokyo = "ap-northeast-tokyo"
    case africaDakar = "af-west-dakar"

    public var id: String { rawValue }

    public var titleFR: String {
        switch self {
        case .europeParis: return "Europe · Paris"
        case .americaNewYork: return "Amérique · New York"
        case .asiaTokyo: return "Asie · Tokyo"
        case .africaDakar: return "Afrique · Dakar"
        }
    }

    public var complianceBadge: String {
        switch self {
        case .europeParis: return "RGPD · UE"
        case .americaNewYork: return "SOC 2 · US"
        case .asiaTokyo: return "APPI · JP"
        case .africaDakar: return "CDP · SN"
        }
    }

    public var defaultCurrency: String {
        switch self {
        case .europeParis: return "EUR"
        case .americaNewYork: return "USD"
        case .asiaTokyo: return "JPY"
        case .africaDakar: return "XOF"
        }
    }

    public var defaultLocale: String {
        switch self {
        case .europeParis: return "fr-FR"
        case .americaNewYork: return "en-US"
        case .asiaTokyo: return "ja-JP"
        case .africaDakar: return "fr-SN"
        }
    }
}

public struct AuthUserProfile: Codable, Sendable, Equatable {
    public let userId: String
    public var email: String
    public var displayName: String
    public var region: SovereignRegion
    public var locale: String
    public var currency: String
    public var planLabel: String

    public init(
        userId: String,
        email: String,
        displayName: String,
        region: SovereignRegion,
        locale: String,
        currency: String,
        planLabel: String = "Qelya Pro"
    ) {
        self.userId = userId
        self.email = email
        self.displayName = displayName
        self.region = region
        self.locale = locale
        self.currency = currency
        self.planLabel = planLabel
    }
}

public struct PasskeyRecord: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let deviceName: String
    public let createdLabel: String
    public let lastUsedLabel: String
    public let isHardwareBacked: Bool

    public init(id: String, deviceName: String, createdLabel: String, lastUsedLabel: String, isHardwareBacked: Bool = true) {
        self.id = id
        self.deviceName = deviceName
        self.createdLabel = createdLabel
        self.lastUsedLabel = lastUsedLabel
        self.isHardwareBacked = isHardwareBacked
    }
}

public struct SessionRecord: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let deviceLabel: String
    public let authMethod: String
    public let regionLabel: String
    public let lastSeenLabel: String
    public let isCurrent: Bool

    public init(
        id: String,
        deviceLabel: String,
        authMethod: String,
        regionLabel: String,
        lastSeenLabel: String,
        isCurrent: Bool
    ) {
        self.id = id
        self.deviceLabel = deviceLabel
        self.authMethod = authMethod
        self.regionLabel = regionLabel
        self.lastSeenLabel = lastSeenLabel
        self.isCurrent = isCurrent
    }
}

// MARK: - Vision Scene Presets & Focus Sprint

public struct VisionScenePreset: Identifiable, Sendable, Equatable {
    public let id: String
    public let title: String
    public let subtitle: String
    public let iconName: String
    public let accentTone: SemanticTone
    public let ocrHint: String

    public init(id: String, title: String, subtitle: String, iconName: String, accentTone: SemanticTone, ocrHint: String) {
        self.id = id
        self.title = title
        self.subtitle = subtitle
        self.iconName = iconName
        self.accentTone = accentTone
        self.ocrHint = ocrHint
    }

    public static let defaults: [VisionScenePreset] = [
        VisionScenePreset(
            id: "headphones",
            title: "Casque audio",
            subtitle: "Comparer prix magasin vs en ligne",
            iconName: "headphones",
            accentTone: .finance,
            ocrHint: "Sony WH-1000XM5 • 349,00 € • Magasin"
        ),
        VisionScenePreset(
            id: "invoice",
            title: "Note / Facture",
            subtitle: "Partager au centime près",
            iconName: "doc.text.viewfinder",
            accentTone: .action,
            ocrHint: "Addition Miznon Marais • 84,00 € • 3 convives"
        ),
        VisionScenePreset(
            id: "menu_tokyo",
            title: "Menu japonais",
            subtitle: "Traduire & convertir en €",
            iconName: "character.book.closed.fill",
            accentTone: .alert,
            ocrHint: "Menu Ramen Ichiran Tokyo • 1 280 ¥ • Sans porc"
        ),
        VisionScenePreset(
            id: "poster",
            title: "Affiche concert",
            subtitle: "Ajouter à l'agenda & billets",
            iconName: "ticket.fill",
            accentTone: .action,
            ocrHint: "Concert Philharmonie de Paris • Vendredi 20h30 • 38 €"
        )
    ]
}

public enum OmniInputMode: String, Sendable {
    case telegraphicText
    case visionHold
    case voiceMutationHold
}

public enum GatewayConnectionState: String, Sendable, Equatable {
    case connected
    case reconnecting
    case offlineLocal

    public var labelFR: String {
        switch self {
        case .connected: return "Connecté en direct"
        case .reconnecting: return "Reconnexion…"
        case .offlineLocal: return "Mode autonome"
        }
    }
}

// MARK: - Core Bridge Protocol

public protocol LiquidCoreBridgeProtocol: Sendable {
    func bootstrapVaultState() async throws -> VaultDeckState
    func bootstrapTimelineState() async throws -> LivingTimelineState
    func bootstrapExecutionProjects() async throws -> [ExecutionProjectItem]
    func bootstrapSpatialPins() async throws -> [SpatialServicePin]
    func bootstrapTransitNearby() async throws -> [TransitNearbyItem]

    func dispatchTelegraphicIntent(query: String, activeCardId: UInt64?) async throws -> EphemeralCard
    func dispatchVisionCapture(ocrHint: String) async throws -> EphemeralCard
    func dispatchVoiceMutation(transcript: String, targetCardId: UInt64?) async throws -> EphemeralCard
    func dispatchLcbpFrame(_ frame: LcbpFrameEnvelope) async throws -> EphemeralCard?

    func updateSubscriptionStatus(subscriptionId: String, status: VirtualCardStatus) async throws -> SubscriptionRecord
    func toggleProjectCompletion(projectId: String) async throws -> ExecutionProjectItem
    func addExecutionProject(title: String, category: String, nextAction: String, dueHint: String) async throws -> ExecutionProjectItem
    func addTimelineEvent(timeLabel: String, title: String, location: String) async throws -> TimelineEventItem
    func rebalanceSplit(cardId: UInt64, participantId: String, newShareMinor: Int64) async throws -> SplitAllocatorData
    func createP2pPaymentCard(recipientName: String, amountMinor: Int64, memo: String) async throws -> EphemeralCard

    func submitSignedPayment(
        challenge: VerifiedPayTriggerData,
        devicePublicKeyHex: String,
        signatureHex: String,
        idempotencyKey: String
    ) async throws -> PaymentSettlementReceipt
}

// MARK: - Formatting Helper (French Consumer Currency)

public enum LiquidCurrency {
    public static func format(minor: Int64, currency: String) -> String {
        let sign = minor < 0 ? "-" : ""
        let absMinor = abs(minor)
        let whole = absMinor / 100
        let cents = absMinor % 100
        let wholeFormatted = formatThousands(whole)
        switch currency.uppercased() {
        case "EUR":
            return String(format: "%@%@,%02lld €", sign, wholeFormatted, cents)
        case "USD":
            return String(format: "%@$%@.%02lld", sign, wholeFormatted, cents)
        case "GBP":
            return String(format: "%@£%@.%02lld", sign, wholeFormatted, cents)
        case "JPY":
            return "\(sign)\(formatThousands(absMinor)) ¥"
        case "XOF":
            return "\(sign)\(formatThousands(absMinor)) FCFA"
        default:
            return String(format: "%@%@,%02lld %@", sign, wholeFormatted, cents, currency.uppercased())
        }
    }

    private static func formatThousands(_ value: Int64) -> String {
        let raw = String(value)
        guard raw.count > 3 else { return raw }
        var result = ""
        for (index, char) in raw.reversed().enumerated() {
            if index > 0 && index % 3 == 0 {
                result.append("\u{202F}")
            }
            result.append(char)
        }
        return String(result.reversed())
    }
}

// MARK: - v0.7.0 Living Intelligence Domain Models (Notes, Markets, Timer)

public struct QelyaNote: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public var text: String
    public var done: Bool
    public var pinned: Bool
    public let createdAtLabel: String
    public let createdAtEpoch: Int64

    public init(
        id: String = "note_\(UUID().uuidString.prefix(8).lowercased())",
        text: String,
        done: Bool = false,
        pinned: Bool = false,
        createdAtLabel: String = "À l'instant",
        createdAtEpoch: Int64 = Int64(Date().timeIntervalSince1970)
    ) {
        self.id = id
        self.text = text
        self.done = done
        self.pinned = pinned
        self.createdAtLabel = createdAtLabel
        self.createdAtEpoch = createdAtEpoch
    }
}

public struct MarketAsset: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let symbol: String
    public let name: String
    public let category: String
    public let priceEur: Double
    public let priceUsd: Double
    public let change24hPct: Double
    public let sparkline: [Double]
    public let isLive: Bool

    public init(
        id: String,
        symbol: String,
        name: String,
        category: String,
        priceEur: Double,
        priceUsd: Double,
        change24hPct: Double,
        sparkline: [Double],
        isLive: Bool
    ) {
        self.id = id
        self.symbol = symbol
        self.name = name
        self.category = category
        self.priceEur = priceEur
        self.priceUsd = priceUsd
        self.change24hPct = change24hPct
        self.sparkline = sparkline
        self.isLive = isLive
    }

    public func price(in currency: String) -> Double {
        currency.uppercased() == "USD" ? priceUsd : priceEur
    }

    public func formattedPrice(in currency: String) -> String {
        let upper = currency.uppercased()
        let value = price(in: upper)
        let minor = Int64(round(value * 100.0))
        return LiquidCurrency.format(minor: minor, currency: upper)
    }

    public var formattedChange24h: String {
        let prefix = change24hPct >= 0 ? "+" : ""
        let raw = String(format: "%.2f", change24hPct).replacingOccurrences(of: ".", with: ",")
        return "\(prefix)\(raw) %"
    }
}

public enum TimerMode: String, Codable, Sendable, Equatable {
    case countdown
    case stopwatch
}

public struct TimerUiState: Codable, Sendable, Equatable {
    public var label: String
    public var mode: TimerMode
    public var totalSeconds: Int
    public var remainingSeconds: Int
    public var elapsedSeconds: Int
    public var isRunning: Bool
    public var didComplete: Bool

    public init(
        label: String = "Minuteur 5 min",
        mode: TimerMode = .countdown,
        totalSeconds: Int = 300,
        remainingSeconds: Int = 300,
        elapsedSeconds: Int = 0,
        isRunning: Bool = false,
        didComplete: Bool = false
    ) {
        self.label = label
        self.mode = mode
        self.totalSeconds = max(1, totalSeconds)
        self.remainingSeconds = max(0, remainingSeconds)
        self.elapsedSeconds = max(0, elapsedSeconds)
        self.isRunning = isRunning
        self.didComplete = didComplete
    }

    public var progress: Double {
        switch mode {
        case .countdown:
            guard totalSeconds > 0 else { return 0 }
            return min(1.0, max(0.0, Double(remainingSeconds) / Double(totalSeconds)))
        case .stopwatch:
            let cycle = elapsedSeconds % 60
            return Double(cycle) / 60.0
        }
    }

    public var displaySeconds: Int {
        mode == .countdown ? remainingSeconds : elapsedSeconds
    }

    public var formattedClock: String {
        let secs = max(0, displaySeconds)
        let hours = secs / 3600
        let minutes = (secs % 3600) / 60
        let remainder = secs % 60
        if hours > 0 {
            return String(format: "%d:%02d:%02d", hours, minutes, remainder)
        }
        return String(format: "%02d:%02d", minutes, remainder)
    }
}

// MARK: - Pure Intent-First Active Surface Model (v0.7.0)

/// Represents the single materialized surface on the Qelya Zero-Chrome spatial canvas.
/// Launch always begins in `.empty` — surfaces materialize solely from user intent.
public enum ActiveSurface: Equatable, Sendable {
    case empty
    case bank
    case timeline
    case projects
    case nearby
    case timer(initialSeconds: Int, label: String)
    case markets
    case notes
    case generated(EphemeralCard)

    public var isEmpty: Bool {
        if case .empty = self { return true }
        return false
    }

    public var transitionKey: String {
        switch self {
        case .empty:
            return "surface.empty"
        case .bank:
            return "surface.bank"
        case .timeline:
            return "surface.timeline"
        case .projects:
            return "surface.projects"
        case .nearby:
            return "surface.nearby"
        case .timer:
            return "surface.timer"
        case .markets:
            return "surface.markets"
        case .notes:
            return "surface.notes"
        case .generated(let card):
            return "surface.generated.\(card.cardId)"
        }
    }
}

// MARK: - @Observable Reactive State Store

@MainActor
@Observable
public final class LiquidCoreStore {
    // Pure Intent-First Zero-Chrome Canvas State (v0.7.0)
    public var activeSurface: ActiveSurface = .empty
    public var surfaceHistory: [ActiveSurface] = []
    public var lastUserPrompt: String? = nil
    public var isIntentLoading: Bool = false

    // Domain Data Backing On-Demand Surfaces
    public var activeMasterCard: MasterCardKind = .vaultPay
    public var vaultState: VaultDeckState
    public var timelineState: LivingTimelineState
    public var executionProjects: [ExecutionProjectItem]
    public var spatialPins: [SpatialServicePin]
    public var transitNearby: [TransitNearbyItem]
    public var quickPayContacts: [QuickPayContact]

    // v0.7.0 Living Intelligence Surfaces State (Timer, Live Markets, Persistent Notes)
    public var timerState: TimerUiState = TimerUiState()
    public var marketAssets: [MarketAsset] = QelyaLiveDataService.fallbackMarketAssets()
    public var marketsCurrency: String = "EUR"
    public var isMarketsLoading: Bool = false
    public var marketsLastUpdatedLabel: String = "Aperçu hors-ligne"
    public var notes: [QelyaNote] = []

    // Layer B — Ephemeral Stack (Synchronized with `.generated(EphemeralCard)`)
    public var ephemeralStack: [EphemeralCard] = []

    // Proactive Sentinel, Connected Apps, Autonomy & Auth
    public var proactivePulses: [ProactivePulse]
    public var proactiveRoutines: [ProactiveRoutine]
    public var autonomyPolicy: AutonomyPolicy
    public var pendingPermissions: [PermissionRequest]
    public var auditLog: [AuditLogEntry]
    public var connectedApps: [McpAppServer]
    public var userProfile: AuthUserProfile
    public var passkeys: [PasskeyRecord]
    public var sessions: [SessionRecord]

    // Focus Sprint 15-min Timer
    public var focusSprintTotalSeconds: Int = 15 * 60
    public var focusSprintRemainingSeconds: Int = 15 * 60
    public var focusSprintRunning: Bool = false
    public var focusSprintEndDate: Date? = nil
    public var focusSprintProjectTitle: String = "Voyage à Tokyo"

    // Contextual Sheets Presentation (Zero Forced Modals)
    public var showQuickPaySheet: Bool = false
    public var selectedReceiptTransaction: RecentTransaction? = nil
    public var showConnectedAppsSheet: Bool = false
    public var showAutonomySheet: Bool = false
    public var autonomyInitialTabRaw: String = "Politique"
    public var showAuthPasskeySheet: Bool = false
    public var showVisionViewfinderSheet: Bool = false
    public var showOnboardingSheet: Bool = false
    public var showCardHistorySheet: Bool = false

    // Persisted Consumer State (History, Quiz Streak, Onboarding, Gateway)
    public var cardHistory: [SavedCardRecord] = []
    public var quizStreak: Int = 0
    public var quizBestScore: Int = 0
    public var onboardingCompleted: Bool = true
    public var hasCompletedOnboarding: Bool {
        get { onboardingCompleted }
        set { onboardingCompleted = newValue }
    }
    public var gatewayURLString: String = QelyaLocalStore.defaultGatewayURL

    // Omni-Input & Gateway Connectivity
    public var omniQueryText: String = ""
    public var activeInputMode: OmniInputMode = .telegraphicText
    public var isVisionHolding: Bool = false
    public var isVoiceHolding: Bool = false
    public var connectionState: GatewayConnectionState = .offlineLocal
    public var lastDispatchLatencyMs: Int = 14
    public var lastReceipt: PaymentSettlementReceipt?
    public var lastBannerToast: String?
    public var lastErrorMessage: String?
    public var lastFrameSeq: UInt32 = 0

    private let bridge: any LiquidCoreBridgeProtocol
    public let signer: any PaymentChallengeSigning
    private let localStore: QelyaLocalStore
    private var gatewayClient: LiquidGatewayClient?
    private var focusTimerTask: Task<Void, Never>?
    private var hasHydratedPersistence: Bool = false

    public init(
        bridge: any LiquidCoreBridgeProtocol = LocalLiquidCoreBridge(),
        signer: any PaymentChallengeSigning = SecureEnclaveSigner(),
        gatewayURL: URL? = nil,
        localStore: QelyaLocalStore = QelyaLocalStore()
    ) {
        self.bridge = bridge
        self.signer = signer
        self.localStore = localStore
        self.activeSurface = .empty
        self.surfaceHistory = []
        self.lastUserPrompt = nil
        self.onboardingCompleted = true
        self.showOnboardingSheet = false
        self.vaultState = LocalLiquidCoreBridge.defaultVaultState()
        self.timelineState = LocalLiquidCoreBridge.defaultTimelineState()
        self.executionProjects = LocalLiquidCoreBridge.defaultExecutionProjects()
        self.spatialPins = LocalLiquidCoreBridge.defaultSpatialPins()
        self.transitNearby = LocalLiquidCoreBridge.defaultTransitNearby()
        self.quickPayContacts = LocalLiquidCoreBridge.defaultQuickPayContacts()
        self.notes = LocalLiquidCoreBridge.defaultNotes()
        self.proactivePulses = LocalLiquidCoreBridge.defaultProactivePulses()
        self.proactiveRoutines = LocalLiquidCoreBridge.defaultProactiveRoutines()
        self.autonomyPolicy = AutonomyPolicy()
        self.pendingPermissions = LocalLiquidCoreBridge.defaultPendingPermissions()
        self.auditLog = LocalLiquidCoreBridge.defaultAuditLog()
        self.connectedApps = LocalLiquidCoreBridge.defaultConnectedApps()
        self.userProfile = LocalLiquidCoreBridge.defaultUserProfile()
        self.passkeys = LocalLiquidCoreBridge.defaultPasskeys()
        self.sessions = LocalLiquidCoreBridge.defaultSessions()

        if let snapshot = localStore.loadSnapshot() {
            applyPersistedSnapshot(snapshot)
            self.hasHydratedPersistence = true
        } else if let storedNotes = localStore.loadNotes(), !storedNotes.isEmpty {
            self.notes = storedNotes
        }

        if let gatewayURL {
            self.gatewayURLString = gatewayURL.absoluteString
            self.gatewayClient = LiquidGatewayClient(url: gatewayURL)
        } else if let persistedURL = URL(string: self.gatewayURLString),
                  self.gatewayURLString != QelyaLocalStore.defaultGatewayURL {
            self.gatewayClient = LiquidGatewayClient(url: persistedURL)
        }
    }

    public func hydrateFromCore() async {
        if let gatewayClient {
            await gatewayClient.connect(
                onStateChange: { [weak self] state in
                    Task { @MainActor in
                        self?.connectionState = state
                    }
                },
                onFrameReceived: { [weak self] envelope in
                    Task { @MainActor in
                        await self?.receiveLcbpFrame(envelope)
                    }
                }
            )
        }

        do {
            async let vault = bridge.bootstrapVaultState()
            async let timeline = bridge.bootstrapTimelineState()
            async let projects = bridge.bootstrapExecutionProjects()
            async let pins = bridge.bootstrapSpatialPins()
            async let transit = bridge.bootstrapTransitNearby()

            let bootstrappedVault = try await vault
            if !hasHydratedPersistence {
                self.vaultState = bootstrappedVault
            }
            self.timelineState = try await timeline
            self.executionProjects = try await projects
            self.spatialPins = try await pins
            self.transitNearby = try await transit
            self.lastErrorMessage = nil
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public var activeProactivePulses: [ProactivePulse] {
        proactivePulses.filter { $0.status == "active" || $0.status == "awaiting_permission" }
    }

    public var pendingPermissionCount: Int {
        pendingPermissions.filter { $0.status == "pending" }.count
    }

    public var pinnedCardsCount: Int {
        cardHistory.filter(\.isPinned).count
    }

    public var frozenSubscriptionsMonthlyMinor: Int64 {
        vaultState.subscriptions
            .filter { $0.status.isFrozen }
            .reduce(0) { $0 + $1.amountMinor }
    }

    /// Computes compact 7-day spending trend synced with live recent transactions & frozen subscriptions.
    public func weeklySpendingPoints() -> [DailySpendPoint] {
        let baseDays: [(String, Int64)] = [
            ("Lun", 2_450),
            ("Mar", 1_890),
            ("Mer", 3_120),
            ("Jeu", 1_420),
            ("Ven", 2_980),
            ("Sam", 2_150),
            ("Dim", 680)
        ]
        let extraToday = vaultState.recentTransactions
            .filter { $0.timestampLabel.lowercased().contains("instant") }
            .reduce(Int64(0)) { $0 + $1.amountMinor }
        let savingsFactor = max(0.75, 1.0 - (Double(frozenSubscriptionsMonthlyMinor) / 40_000.0))

        return baseDays.enumerated().map { idx, item in
            if idx == baseDays.count - 1 {
                return DailySpendPoint(dayLabel: item.0, amountMinor: item.1 + extraToday)
            }
            let adjusted = Int64(round(Double(item.1) * savingsFactor))
            return DailySpendPoint(dayLabel: item.0, amountMinor: adjusted)
        }
    }

    // MARK: - Pure Intent-First Surface Navigation & Dispatch (v0.7.0)

    /// Dissolves all materialized surfaces cleanly back to the Pure Empty Void.
    public func clearSurface() {
        activeSurface = .empty
        ephemeralStack.removeAll()
        surfaceHistory.removeAll()
        lastUserPrompt = nil
        omniQueryText = ""
        isIntentLoading = false
        lastErrorMessage = nil
    }

    /// Pops the previous surface from history, or returns smoothly to `.empty` when history is empty.
    public func navigateBackSurface() {
        guard let previous = surfaceHistory.popLast() else {
            clearSurface()
            return
        }
        applyActiveSurface(previous, recordHistory: false, prompt: nil)
    }

    /// Transitions directly to a specific materialized surface, pushing any previous non-empty surface onto history.
    public func openSurface(_ surface: ActiveSurface, prompt: String? = nil) {
        if surface.isEmpty {
            clearSurface()
            return
        }
        applyActiveSurface(surface, recordHistory: true, prompt: prompt)
    }

    // MARK: - v0.7.0 Living Intelligence Actions (Timer, Live Markets, Persistent Notes)

    public func configureTimer(
        seconds: Int,
        label: String,
        mode: TimerMode = .countdown,
        autoStart: Bool = true
    ) {
        let clamped = max(1, seconds)
        timerState = TimerUiState(
            label: label,
            mode: mode,
            totalSeconds: clamped,
            remainingSeconds: mode == .countdown ? clamped : 0,
            elapsedSeconds: 0,
            isRunning: autoStart,
            didComplete: false
        )
        LiquidTokens.Haptics.light()
    }

    public func toggleTimerRunning() {
        if timerState.mode == .countdown && timerState.remainingSeconds <= 0 {
            timerState.remainingSeconds = timerState.totalSeconds
            timerState.didComplete = false
        }
        timerState.isRunning.toggle()
        if timerState.isRunning {
            timerState.didComplete = false
        }
        LiquidTokens.Haptics.medium()
    }

    public func resetTimer() {
        timerState.isRunning = false
        timerState.didComplete = false
        if timerState.mode == .countdown {
            timerState.remainingSeconds = timerState.totalSeconds
        } else {
            timerState.elapsedSeconds = 0
        }
        LiquidTokens.Haptics.light()
    }

    public func addTimerSeconds(_ deltaSeconds: Int) {
        guard deltaSeconds > 0 else { return }
        if timerState.mode == .stopwatch {
            timerState.mode = .countdown
            timerState.totalSeconds = deltaSeconds
            timerState.remainingSeconds = deltaSeconds
            timerState.isRunning = true
            timerState.didComplete = false
        } else {
            timerState.totalSeconds += deltaSeconds
            timerState.remainingSeconds += deltaSeconds
            timerState.didComplete = false
        }
        LiquidTokens.Haptics.light()
    }

    /// Advances the active timer by 1 second. Returns `true` on the exact tick when countdown finishes.
    @discardableResult
    public func tickTimer() -> Bool {
        guard timerState.isRunning else { return false }
        switch timerState.mode {
        case .countdown:
            if timerState.remainingSeconds > 1 {
                timerState.remainingSeconds -= 1
                return false
            } else {
                timerState.remainingSeconds = 0
                timerState.isRunning = false
                timerState.didComplete = true
                showToast("\(timerState.label) terminé !")
                return true
            }
        case .stopwatch:
            timerState.elapsedSeconds += 1
            return false
        }
    }

    public func setMarketsCurrency(_ currency: String) {
        let upper = currency.uppercased() == "USD" ? "USD" : "EUR"
        guard marketsCurrency != upper else { return }
        marketsCurrency = upper
        persistLocalState()
        LiquidTokens.Haptics.light()
        showToast("Marchés affichés en \(upper)")
    }

    public func refreshMarkets(forceRefresh: Bool = false) async {
        isMarketsLoading = true
        defer { isMarketsLoading = false }
        let fetched = await QelyaLiveDataService.shared.fetchLiveMarkets(forceRefresh: forceRefresh)
        marketAssets = fetched
        let isLive = fetched.contains(where: \.isLive)
        marketsLastUpdatedLabel = isLive
            ? "En direct • \(currentClockLabel())"
            : "Aperçu hors-ligne"
    }

    public func addNote(_ rawText: String, pinned: Bool = false) {
        let cleaned = rawText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !cleaned.isEmpty else { return }
        let note = QelyaNote(
            text: cleaned,
            done: false,
            pinned: pinned,
            createdAtLabel: currentClockLabel()
        )
        notes.insert(note, at: 0)
        persistLocalState()
        LiquidTokens.Haptics.success()
        showToast("Note enregistrée")
    }

    public func toggleNoteDone(_ noteId: String) {
        guard let idx = notes.firstIndex(where: { $0.id == noteId }) else { return }
        notes[idx].done.toggle()
        persistLocalState()
        LiquidTokens.Haptics.light()
    }

    public func toggleNotePin(_ noteId: String) {
        guard let idx = notes.firstIndex(where: { $0.id == noteId }) else { return }
        notes[idx].pinned.toggle()
        persistLocalState()
        LiquidTokens.Haptics.medium()
    }

    public func deleteNote(_ noteId: String) {
        notes.removeAll { $0.id == noteId }
        persistLocalState()
        LiquidTokens.Haptics.light()
    }

    /// Primary natural-language French/English intent router for the Zero-Chrome Canvas.
    public func submitIntent(_ rawQuery: String) async {
        let trimmed = rawQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }

        let normalized = Self.normalizeIntentText(trimmed)

        // 0. Contextual Follow-Ups & Instant Note Capture
        if await handleContextualFollowUp(raw: trimmed, normalized: normalized) {
            return
        }

        // 1. Dissolve / Empty Canvas Intents
        if Self.matchesClearIntent(normalized) {
            LiquidTokens.Haptics.light()
            clearSurface()
            return
        }

        // 2. v0.7.0 First-Class Interactive Surfaces (Timer, Markets, Notes)
        if let timerSpec = Self.parseTimerIntent(raw: trimmed, normalized: normalized) {
            omniQueryText = ""
            lastErrorMessage = nil
            configureTimer(
                seconds: timerSpec.seconds,
                label: timerSpec.label,
                mode: timerSpec.mode,
                autoStart: true
            )
            openSurface(.timer(initialSeconds: timerSpec.seconds, label: timerSpec.label), prompt: trimmed)
            return
        }

        if Self.matchesMarketsIntent(normalized) {
            omniQueryText = ""
            lastErrorMessage = nil
            if normalized.contains("usd") || normalized.contains("dollar") {
                marketsCurrency = "USD"
            } else if normalized.contains("eur") || normalized.contains("euro") {
                marketsCurrency = "EUR"
            }
            LiquidTokens.Haptics.light()
            openSurface(.markets, prompt: trimmed)
            await refreshMarkets(forceRefresh: false)
            return
        }

        if Self.matchesNotesOpenIntent(normalized) {
            omniQueryText = ""
            lastErrorMessage = nil
            LiquidTokens.Haptics.light()
            openSurface(.notes, prompt: trimmed)
            return
        }

        // 3. Direct On-Demand Pillar Surfaces (Bank, Timeline, Projects, Nearby)
        //    Skip if query is explicitly an arithmetic/FX/weather/quiz/knowledge/news/translator/travel/recipe/split/P2P command.
        if !Self.prefersGeneratedSurface(raw: trimmed, normalized: normalized) {
            if Self.matchesBankIntent(normalized) {
                omniQueryText = ""
                lastErrorMessage = nil
                LiquidTokens.Haptics.light()
                openSurface(.bank, prompt: trimmed)
                return
            }

            if Self.matchesTimelineIntent(normalized) {
                omniQueryText = ""
                lastErrorMessage = nil
                LiquidTokens.Haptics.light()
                openSurface(.timeline, prompt: trimmed)
                return
            }

            if Self.matchesProjectsIntent(normalized) {
                omniQueryText = ""
                lastErrorMessage = nil
                LiquidTokens.Haptics.light()
                openSurface(.projects, prompt: trimmed)
                return
            }

            if Self.matchesNearbyIntent(normalized) {
                omniQueryText = ""
                lastErrorMessage = nil
                LiquidTokens.Haptics.light()
                openSurface(.nearby, prompt: trimmed)
                return
            }
        }

        // 4. Generative Ephemeral Surface (Weather, Calculator/FX/Loan/Tip, News, Translator, Travel, Recipe, Knowledge, Quiz, Payment, Split)
        await dispatchGeneratedCardIntent(trimmed)
    }

    private func dispatchGeneratedCardIntent(_ query: String) async {
        let startedAt = ContinuousClock.now
        isIntentLoading = true
        lastUserPrompt = query
        defer { isIntentLoading = false }

        do {
            let card = try await bridge.dispatchTelegraphicIntent(
                query: query,
                activeCardId: activeGeneratedCardId
            )
            let elapsed = ContinuousClock.now - startedAt
            let ms = max(
                1,
                Int(elapsed.components.seconds * 1000 + elapsed.components.attoseconds / 1_000_000_000_000_000)
            )
            self.lastDispatchLatencyMs = min(ms, card.latencyMs)
            self.omniQueryText = ""
            self.lastErrorMessage = nil
            self.pushOrReplaceEphemeralCard(card, query: query)
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    /// Handles smart contextual follow-ups on the active surface plus instant `"note : ..."` capture from anywhere.
    private func handleContextualFollowUp(raw: String, normalized: String) async -> Bool {
        // Instant Note Capture from ANY surface ("note : acheter du café", "noter rappeler Camille")
        if let capturedNote = Self.extractInstantNoteCapture(raw: raw, normalized: normalized) {
            omniQueryText = ""
            lastErrorMessage = nil
            addNote(capturedNote)
            if case .notes = activeSurface {
                lastUserPrompt = raw
            } else {
                openSurface(.notes, prompt: raw)
            }
            return true
        }

        switch activeSurface {
        case .generated(let card) where card.sourceServiceId == "service.weather":
            if let followUpCity = Self.extractWeatherFollowUpCity(raw: raw, normalized: normalized) {
                await dispatchGeneratedCardIntent("météo \(followUpCity)")
                return true
            }

        case .timer:
            if let delta = Self.extractTimerAddSeconds(normalized: normalized) {
                omniQueryText = ""
                lastErrorMessage = nil
                addTimerSeconds(delta)
                let label = delta >= 60 ? "+\(delta / 60) min ajoutées" : "+\(delta) s ajoutées"
                showToast(label)
                return true
            }
            if normalized == "pause" || normalized == "stop" || normalized == "arrete" || normalized == "arreter" {
                omniQueryText = ""
                timerState.isRunning = false
                LiquidTokens.Haptics.light()
                showToast("Minuteur en pause")
                return true
            }
            if normalized == "reprends" || normalized == "reprendre" || normalized == "play" || normalized == "lance" || normalized == "demarre" {
                omniQueryText = ""
                if !timerState.isRunning {
                    toggleTimerRunning()
                }
                showToast("Minuteur relancé")
                return true
            }
            if normalized == "reset" || normalized == "reinitialise" || normalized == "reinitialiser" || normalized == "remise a zero" {
                omniQueryText = ""
                resetTimer()
                showToast("Minuteur réinitialisé")
                return true
            }

        case .markets:
            if normalized == "en usd" || normalized == "en dollars" || normalized == "en dollar" || normalized == "usd" || normalized == "$" {
                omniQueryText = ""
                setMarketsCurrency("USD")
                return true
            }
            if normalized == "en eur" || normalized == "en euros" || normalized == "en euro" || normalized == "eur" || normalized == "€" {
                omniQueryText = ""
                setMarketsCurrency("EUR")
                return true
            }
            if normalized.contains("actualis") || normalized.contains("rafraich") || normalized == "refresh" {
                omniQueryText = ""
                await refreshMarkets(forceRefresh: true)
                showToast("Cours actualisés")
                return true
            }

        case .notes:
            if let addedNote = Self.extractActiveNotesAppend(raw: raw, normalized: normalized) {
                omniQueryText = ""
                addNote(addedNote)
                return true
            }

        case .bank:
            if normalized.contains("gele") || normalized.contains("geler") || normalized.contains("bloque") {
                if normalized.contains("netflix"), let sub = vaultState.subscriptions.first(where: { $0.id == "sub_netflix" }) {
                    omniQueryText = ""
                    await toggleSubscriptionFreeze(subscriptionId: sub.id)
                    showToast("Statut Netflix mis à jour")
                    return true
                }
                if normalized.contains("spotify"), let sub = vaultState.subscriptions.first(where: { $0.id == "sub_spotify" }) {
                    omniQueryText = ""
                    await toggleSubscriptionFreeze(subscriptionId: sub.id)
                    showToast("Statut Spotify mis à jour")
                    return true
                }
                if normalized.contains("carte") || normalized.contains("titane") {
                    omniQueryText = ""
                    togglePrimaryCardFreeze()
                    return true
                }
            }

        default:
            break
        }

        return false
    }

    /// Backward-compatible alias delegating directly to `submitIntent(_:)`.
    public func submitTelegraphicIntent(_ rawQuery: String) async {
        await submitIntent(rawQuery)
    }

    public func triggerVisionCapture(ocrHint: String = "Sony WH-1000XM5 • 349,00 € • Magasin") async {
        isIntentLoading = true
        defer { isIntentLoading = false }
        do {
            let card = try await bridge.dispatchVisionCapture(ocrHint: ocrHint)
            self.lastDispatchLatencyMs = card.latencyMs
            self.lastErrorMessage = nil
            self.showVisionViewfinderSheet = false
            self.pushOrReplaceEphemeralCard(card, query: "L'Œil • \(ocrHint)")
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public func triggerVoiceMutation(transcript: String) async {
        let trimmed = transcript.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }

        let normalized = Self.normalizeIntentText(trimmed)
        if await handleContextualFollowUp(raw: trimmed, normalized: normalized) {
            return
        }
        if Self.matchesClearIntent(normalized)
            || Self.parseTimerIntent(raw: trimmed, normalized: normalized) != nil
            || Self.matchesMarketsIntent(normalized)
            || Self.matchesNotesOpenIntent(normalized)
            || (!Self.prefersGeneratedSurface(raw: trimmed, normalized: normalized)
                && (Self.matchesBankIntent(normalized)
                    || Self.matchesTimelineIntent(normalized)
                    || Self.matchesProjectsIntent(normalized)
                    || Self.matchesNearbyIntent(normalized))) {
            await submitIntent(trimmed)
            return
        }

        isIntentLoading = true
        defer { isIntentLoading = false }
        do {
            let card = try await bridge.dispatchVoiceMutation(
                transcript: trimmed,
                targetCardId: activeGeneratedCardId
            )
            self.lastDispatchLatencyMs = card.latencyMs
            self.lastErrorMessage = nil
            self.pushOrReplaceEphemeralCard(card, query: trimmed)
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public func receiveLcbpFrame(_ frame: LcbpFrameEnvelope) async {
        self.lastFrameSeq = frame.frameSeq
        if frame.opCode == .cardClose {
            ephemeralStack.removeAll { $0.cardId == frame.cardId }
            if case .generated(let current) = activeSurface, current.cardId == frame.cardId {
                navigateBackSurface()
            }
            return
        }
        do {
            if let card = try await bridge.dispatchLcbpFrame(frame) {
                self.pushOrReplaceEphemeralCard(card, query: card.title)
            }
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public func dismissTopEphemeralCard() {
        if !ephemeralStack.isEmpty {
            ephemeralStack.removeLast()
        }
        navigateBackSurface()
    }

    private var activeGeneratedCardId: UInt64? {
        if case .generated(let card) = activeSurface {
            return card.cardId
        }
        return ephemeralStack.last?.cardId
    }

    private func applyActiveSurface(_ next: ActiveSurface, recordHistory: Bool, prompt: String?) {
        if recordHistory && !activeSurface.isEmpty && activeSurface != next {
            surfaceHistory.append(activeSurface)
            if surfaceHistory.count > 8 {
                surfaceHistory.removeFirst(surfaceHistory.count - 8)
            }
        }

        activeSurface = next
        if let prompt {
            lastUserPrompt = prompt
        } else if next.isEmpty {
            lastUserPrompt = nil
        }

        switch next {
        case .empty:
            ephemeralStack.removeAll()
        case .bank:
            activeMasterCard = .vaultPay
            ephemeralStack.removeAll()
        case .timeline:
            activeMasterCard = .livingTimeline
            ephemeralStack.removeAll()
        case .projects:
            activeMasterCard = .executionDeck
            ephemeralStack.removeAll()
        case .nearby:
            activeMasterCard = .spatialRadar
            ephemeralStack.removeAll()
        case .timer, .markets, .notes:
            ephemeralStack.removeAll()
        case .generated(let card):
            if let idx = ephemeralStack.firstIndex(where: { $0.cardId == card.cardId }) {
                ephemeralStack[idx] = card
            } else {
                ephemeralStack = [card]
            }
        }
    }

    private func syncActiveGeneratedSurface(cardId: UInt64) {
        guard let updated = ephemeralStack.first(where: { $0.cardId == cardId }) else { return }
        if case .generated(let current) = activeSurface, current.cardId == cardId {
            activeSurface = .generated(updated)
        }
    }

    // MARK: - Natural Intent Classifiers (French + English)

    private static func normalizeIntentText(_ raw: String) -> String {
        raw.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "fr_FR"))
            .replacingOccurrences(of: "’", with: "'")
            .trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static func matchesAny(_ normalized: String, keywords: [String]) -> Bool {
        keywords.contains { normalized.contains($0) }
    }

    private static func matchesClearIntent(_ normalized: String) -> Bool {
        let exact: Set<String> = [
            "efface", "effacer", "ferme", "fermer", "vide", "vider",
            "accueil", "rien", "retour au calme", "clear", "close", "home", "reset"
        ]
        if exact.contains(normalized) { return true }
        return matchesAny(normalized, keywords: [
            "efface l'ecran", "effacer l'ecran", "vide l'ecran", "vider l'ecran",
            "ferme tout", "fermer tout", "retour accueil", "retour au calme",
            "nettoie l'ecran", "ecran vide"
        ])
    }

    private static func extractInstantNoteCapture(raw: String, normalized: String) -> String? {
        let prefixes = [
            "note :", "note:", "noter :", "noter:", "noter ",
            "ajoute une note :", "ajoute une note:", "ajouter une note :",
            "prends note :", "prends note:", "prends en note ",
            "pense-bete :", "pense bete :"
        ]
        for prefix in prefixes {
            if normalized.hasPrefix(prefix) {
                let dropCount = min(raw.count, prefix.count)
                let remainder = String(raw.dropFirst(dropCount))
                    .trimmingCharacters(in: CharacterSet(charactersIn: " :-•").union(.whitespacesAndNewlines))
                if !remainder.isEmpty {
                    return remainder
                }
            }
        }
        return nil
    }

    private static func extractActiveNotesAppend(raw: String, normalized: String) -> String? {
        let prefixes = ["ajoute ", "ajouter ", "nouvelle note ", "add "]
        for prefix in prefixes {
            if normalized.hasPrefix(prefix) {
                let dropCount = min(raw.count, prefix.count)
                let remainder = String(raw.dropFirst(dropCount))
                    .trimmingCharacters(in: CharacterSet(charactersIn: " :-•").union(.whitespacesAndNewlines))
                if !remainder.isEmpty {
                    return remainder
                }
            }
        }
        return nil
    }

    private static func extractWeatherFollowUpCity(raw: String, normalized: String) -> String? {
        let isFollowUp = normalized.hasPrefix("et a ")
            || normalized.hasPrefix("et au ")
            || normalized.hasPrefix("et en ")
            || normalized.hasPrefix("et pour ")
            || normalized.hasPrefix("et demain a ")
            || normalized.hasPrefix("a ")
            || (raw.hasSuffix("?") && normalized.split(separator: " ").count <= 3)
        guard isFollowUp else { return nil }

        let stopWords: Set<String> = ["et", "a", "au", "en", "pour", "demain", "aujourd'hui", "meteo", "temps"]
        let cityTokens = raw
            .replacingOccurrences(of: "?", with: "")
            .split(separator: " ")
            .map(String.init)
            .filter { token in
                let normToken = normalizeIntentText(token)
                return !stopWords.contains(normToken) && !normToken.isEmpty
            }
        let city = cityTokens.joined(separator: " ").trimmingCharacters(in: .whitespacesAndNewlines)
        return city.count >= 2 ? city : nil
    }

    private static func extractTimerAddSeconds(normalized: String) -> Int? {
        guard normalized.contains("ajoute") || normalized.contains("rajoute") || normalized.contains("plus") || normalized.hasPrefix("+") else {
            return nil
        }
        let amount = Int(round(QelyaCalculatorEngine.extractFirstNumber(from: normalized) ?? 1))
        guard amount > 0 else { return nil }
        if normalized.contains("sec") || normalized.hasSuffix("s") {
            return amount
        }
        return amount * 60
    }

    private static func parseTimerIntent(raw: String, normalized: String) -> (seconds: Int, label: String, mode: TimerMode)? {
        if normalized.contains("chrono") || normalized.contains("stopwatch") {
            return (60, "Chronomètre", .stopwatch)
        }
        if normalized.contains("pomodoro") {
            return (25 * 60, "Pomodoro 25 min", .countdown)
        }
        let isTimer = matchesAny(normalized, keywords: [
            "minuteur", "timer", "compte a rebours", "countdown", "alarme dans", "rappelle-moi dans"
        ])
        guard isTimer else { return nil }

        let value = Int(round(QelyaCalculatorEngine.extractFirstNumber(from: raw) ?? 5))
        let clampedValue = max(1, value)
        if normalized.contains("heure") || normalized.contains(" h") {
            let secs = clampedValue * 3600
            return (secs, "Minuteur \(clampedValue) h", .countdown)
        }
        if normalized.contains("sec") || normalized.hasSuffix("s") && !normalized.contains("minutes") {
            return (clampedValue, "Minuteur \(clampedValue) s", .countdown)
        }
        let secs = clampedValue * 60
        return (secs, "Minuteur \(clampedValue) min", .countdown)
    }

    private static func matchesMarketsIntent(_ normalized: String) -> Bool {
        matchesAny(normalized, keywords: [
            "bitcoin", "btc", "ethereum", "eth", "solana", "sol",
            "crypto", "marches", "marche crypto", "bourse", "cours de l'or",
            "cours bitcoin", "markets", "gold price"
        ])
    }

    private static func matchesNotesOpenIntent(_ normalized: String) -> Bool {
        if normalized.contains("partag") || normalized.contains("addition") || normalized.contains("facture") || normalized.contains("restaurant") {
            return false
        }
        return normalized == "notes"
            || normalized == "note"
            || matchesAny(normalized, keywords: [
                "mes notes", "bloc-notes", "bloc notes", "pense-bete", "pense bete",
                "liste de courses", "ma liste", "my notes"
            ])
    }

    private static func prefersGeneratedSurface(raw: String, normalized: String) -> Bool {
        if QelyaCalculatorEngine.evaluateArithmetic(raw) != nil || QelyaCalculatorEngine.parseFxQuery(raw) != nil {
            return true
        }
        if matchesAny(normalized, keywords: [
            "meteo", "weather", "pluie", "quel temps", "temps qu'il fait",
            "quiz", "teste-moi", "teste moi", "question",
            "pret", "tva", "pourboire", "calcul", "simul", "convertir", "devise",
            "qui est", "c'est quoi", "explique", "savoir", "wikip", "encyclop", "histoire",
            "partag", "addition", "split", "compar", "sony", "casque",
            "rer", "ligne 14", "metro", "rentrer chez moi", "trajet",
            "autoris", "permission", "spotify", "musique",
            "actualite", "news", "infos", "journal", "titres du jour",
            "tradui", "comment dit-on", "comment dit on", "translate",
            "en anglais", "en japonais", "en espagnol", "en allemand", "en italien",
            "itineraire", "week-end", "weekend", "sejour", "3 jours", "visiter", "voyage a",
            "recette", "cuisiner", "comment faire", "ingredients", "carbonara", "risotto", "ramen", "crepes", "tiramisu", "guacamole"
        ]) {
            return true
        }
        let hasAmount = QelyaCalculatorEngine.extractFirstNumber(from: raw) != nil
        if hasAmount && (normalized.contains("envoyer") || normalized.contains("payer") || normalized.contains("virement") || normalized.contains("send") || normalized.contains("pay")) {
            return true
        }
        return false
    }

    private static func matchesBankIntent(_ normalized: String) -> Bool {
        if normalized.contains("carte locale") || normalized.contains("carte marais") || normalized.contains("sur la carte") {
            return false
        }
        return matchesAny(normalized, keywords: [
            "compte en banque", "mon compte", "ma banque", "banque",
            "solde", "argent", "budget", "reste a vivre",
            "ma carte", "carte bancaire", "carte virtuelle", "titane", " cb", "cb ",
            "abonnements", "abonnement", "depenses", "finances", "portefeuille",
            "bank", "balance", "credit card", "subscriptions", "wallet"
        ]) || normalized == "cb" || normalized == "carte"
    }

    private static func matchesTimelineIntent(_ normalized: String) -> Bool {
        return matchesAny(normalized, keywords: [
            "agenda", "calendrier", "planning", "emploi du temps",
            "rendez-vous", "rdv", "focus", "journee", "programme",
            "mon temps", "timeline", "schedule", "calendar"
        ])
    }

    private static func matchesProjectsIntent(_ normalized: String) -> Bool {
        return matchesAny(normalized, keywords: [
            "projets", "projet", "mes projets", "taches", "tache", "mes taches",
            "todo", "to-do", "objectifs", "objectif", "roadmap", "lancement",
            "projects", "tasks"
        ])
    }

    private static func matchesNearbyIntent(_ normalized: String) -> Bool {
        return matchesAny(normalized, keywords: [
            "autour de moi", "autour", "a proximite", "proximite",
            "lieux", "ou manger", "cafe", "restaurant", "quartier",
            "carte locale", "carte marais", "nearby", "places", "coffee"
        ])
    }

    // MARK: - Vault, QuickPay & Subscriptions

    public func togglePrimaryCardFreeze() {
        vaultState.primaryCardFrozen.toggle()
        persistLocalState()
        LiquidTokens.Haptics.medium()
        showToast(vaultState.primaryCardFrozen ? "Carte Titane gelée instantanément" : "Carte Titane réactivée")
    }

    public func toggleSubscriptionFreeze(subscriptionId: String) async {
        guard let existing = vaultState.subscriptions.first(where: { $0.id == subscriptionId }) else { return }
        let nextStatus: VirtualCardStatus = existing.status.isFrozen ? .active : .frozen
        do {
            let updated = try await bridge.updateSubscriptionStatus(subscriptionId: subscriptionId, status: nextStatus)
            if let idx = vaultState.subscriptions.firstIndex(where: { $0.id == subscriptionId }) {
                vaultState.subscriptions[idx] = updated
            }
            persistLocalState()
            LiquidTokens.Haptics.light()
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public func capSubscription(subscriptionId: String, limitMinor: Int64) async {
        do {
            let updated = try await bridge.updateSubscriptionStatus(
                subscriptionId: subscriptionId,
                status: .capped(limitMinor: limitMinor)
            )
            if let idx = vaultState.subscriptions.firstIndex(where: { $0.id == subscriptionId }) {
                vaultState.subscriptions[idx] = updated
            }
            persistLocalState()
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public func initiateQuickPay(recipientName: String, amountMinor: Int64, memo: String) async {
        do {
            let card = try await bridge.createP2pPaymentCard(
                recipientName: recipientName,
                amountMinor: amountMinor,
                memo: memo
            )
            self.showQuickPaySheet = false
            self.pushOrReplaceEphemeralCard(card)
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    // MARK: - Timeline & Projects & Focus Timer

    public func sendRerDelayMessageToCamille() {
        let msg = "Salut Camille, mon RER A a 12 min de retard à Châtelet — j'arrive vers 12h55 !"
        timelineState.sentMessagePreview = msg
        LiquidTokens.Haptics.success()
        appendAuditEntry(
            domain: .messages,
            appName: "Messages",
            actionTitle: "Message de retard envoyé à Camille",
            actionCommand: "notify camille rer a",
            outcome: "Envoyé",
            canUndo: false
        )
        showToast("Message envoyé à Camille")
    }

    public func addTimelineEvent(timeLabel: String, title: String, location: String) async {
        do {
            let item = try await bridge.addTimelineEvent(timeLabel: timeLabel, title: title, location: location)
            timelineState.events.append(item)
            timelineState.events.sort { $0.timeLabel < $1.timeLabel }
            LiquidTokens.Haptics.success()
            showToast("Moment ajouté à l'agenda")
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public func toggleExecutionMicroAction(projectId: String) async {
        do {
            let updated = try await bridge.toggleProjectCompletion(projectId: projectId)
            if let idx = executionProjects.firstIndex(where: { $0.id == projectId }) {
                executionProjects[idx] = updated
            }
            LiquidTokens.Haptics.medium()
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public func addExecutionProject(title: String, category: String, nextAction: String, dueHint: String) async {
        do {
            let item = try await bridge.addExecutionProject(
                title: title,
                category: category,
                nextAction: nextAction,
                dueHint: dueHint
            )
            executionProjects.insert(item, at: 0)
            LiquidTokens.Haptics.success()
            showToast("Projet « \(title) » créé")
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    public func startOrPauseFocusSprint(projectTitle: String? = nil) {
        if let projectTitle {
            focusSprintProjectTitle = projectTitle
        }
        if focusSprintRunning {
            focusSprintRunning = false
            focusSprintEndDate = nil
            focusTimerTask?.cancel()
            focusTimerTask = nil
            LiquidTokens.Haptics.light()
            LiquidLiveActivityManager.shared.endActiveActivity()
        } else {
            if focusSprintRemainingSeconds <= 0 {
                focusSprintRemainingSeconds = focusSprintTotalSeconds
            }
            focusSprintRunning = true
            let endDate = Date().addingTimeInterval(TimeInterval(focusSprintRemainingSeconds))
            focusSprintEndDate = endDate
            LiquidTokens.Haptics.medium()
            LiquidLiveActivityManager.shared.startFocusSprint(
                projectTitle: focusSprintProjectTitle,
                endDate: endDate
            )
            focusTimerTask?.cancel()
            focusTimerTask = Task { @MainActor [weak self] in
                while let self, self.focusSprintRunning && !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(1))
                    guard self.focusSprintRunning, !Task.isCancelled else { break }
                    if self.focusSprintRemainingSeconds > 0 {
                        self.focusSprintRemainingSeconds -= 1
                    }
                    if self.focusSprintRemainingSeconds <= 0 {
                        self.focusSprintRunning = false
                        self.focusSprintEndDate = nil
                        LiquidTokens.Haptics.success()
                        LiquidLiveActivityManager.shared.endActiveActivity()
                        self.showToast("Session Focus 15 min terminée !")
                        break
                    }
                }
            }
        }
    }

    public func resetFocusSprint() {
        focusSprintRunning = false
        focusSprintEndDate = nil
        focusTimerTask?.cancel()
        focusTimerTask = nil
        focusSprintRemainingSeconds = focusSprintTotalSeconds
        LiquidLiveActivityManager.shared.endActiveActivity()
    }

    // MARK: - Ephemeral Card Interactive Mutations

    public func selectOption(cardId: UInt64, nodeId: String, optionId: String) {
        guard let cardIdx = ephemeralStack.firstIndex(where: { $0.cardId == cardId }) else { return }
        for nodeIdx in ephemeralStack[cardIdx].nodes.indices {
            if case .optionSelector(let id, var data) = ephemeralStack[cardIdx].nodes[nodeIdx], id == nodeId {
                data.selectedId = optionId
                ephemeralStack[cardIdx].nodes[nodeIdx] = .optionSelector(id: id, data)

                if let selected = data.options.first(where: { $0.id == optionId }) {
                    updatePayTriggerForSelection(cardIdx: cardIdx, option: selected)
                }
                break
            }
        }
        syncActiveGeneratedSurface(cardId: cardId)
    }

    public func selectTimeSlot(cardId: UInt64, nodeId: String, slotId: String) {
        guard let cardIdx = ephemeralStack.firstIndex(where: { $0.cardId == cardId }) else { return }
        for nodeIdx in ephemeralStack[cardIdx].nodes.indices {
            if case .timeSlotPicker(let id, var data) = ephemeralStack[cardIdx].nodes[nodeIdx], id == nodeId {
                data.selectedSlotId = slotId
                ephemeralStack[cardIdx].nodes[nodeIdx] = .timeSlotPicker(id: id, data)
                break
            }
        }
        syncActiveGeneratedSurface(cardId: cardId)
    }

    public func updateSplitParticipant(cardId: UInt64, nodeId: String, participantId: String, newShareMinor: Int64) async {
        guard let cardIdx = ephemeralStack.firstIndex(where: { $0.cardId == cardId }) else { return }
        do {
            let rebalanced = try await bridge.rebalanceSplit(
                cardId: cardId,
                participantId: participantId,
                newShareMinor: newShareMinor
            )
            for nodeIdx in ephemeralStack[cardIdx].nodes.indices {
                if case .splitAllocator(let id, _) = ephemeralStack[cardIdx].nodes[nodeIdx], id == nodeId {
                    ephemeralStack[cardIdx].nodes[nodeIdx] = .splitAllocator(id: id, rebalanced)
                    break
                }
            }
            syncActiveGeneratedSurface(cardId: cardId)
        } catch {
            self.lastErrorMessage = error.localizedDescription
        }
    }

    /// Executes the Zero-Trust hardware biometric signature + ledger settlement flow.
    public func authorizeAndSettlePayment(trigger: VerifiedPayTriggerData) async throws -> PaymentSettlementReceipt {
        let signed = try await signer.signPaymentChallenge(trigger)
        let idempotencyKey = "idem_\(trigger.challengeId)_\(trigger.nonceHex.prefix(8))"
        let receipt = try await bridge.submitSignedPayment(
            challenge: trigger,
            devicePublicKeyHex: signed.publicKeyHex,
            signatureHex: signed.signatureHex,
            idempotencyKey: idempotencyKey
        )
        self.lastReceipt = receipt
        self.vaultState.checkingBalanceMinor = max(0, self.vaultState.checkingBalanceMinor - trigger.amountMinor)
        let newTx = RecentTransaction(
            id: receipt.receiptId,
            merchantName: trigger.merchantName,
            amountMinor: trigger.amountMinor,
            currency: trigger.currency,
            timestampLabel: "À l'instant",
            category: "Paiement",
            location: "Paris",
            paymentMethod: trigger.rail == "ApplePay" ? "Apple Pay • Face ID" : "Carte virtuelle 1x"
        )
        self.vaultState.recentTransactions.insert(newTx, at: 0)
        self.lastErrorMessage = nil
        persistLocalState()
        LiquidLiveActivityManager.shared.startBudgetPaymentStatus(
            merchantOrLabel: trigger.merchantName,
            amountFormatted: LiquidCurrency.format(minor: trigger.amountMinor, currency: trigger.currency),
            remainingBudgetFormatted: LiquidCurrency.format(
                minor: vaultState.remainingToLiveMinor,
                currency: vaultState.currency
            ),
            progress: vaultState.budgetPaceProgress
        )
        return receipt
    }

    // MARK: - Proactive Pulses, Autonomy Gate & Audit Undo

    public func actOnProactivePulse(_ pulseId: String) async {
        guard let idx = proactivePulses.firstIndex(where: { $0.id == pulseId }) else { return }
        let pulse = proactivePulses[idx]
        let level = autonomyPolicy.effectiveLevel(for: pulse.domain)

        if level == .observer || level == .askEveryTime || pulse.riskLevel == "high" {
            proactivePulses[idx].status = "awaiting_permission"
            let reqId = "perm_\(pulse.id)"
            if !pendingPermissions.contains(where: { $0.id == reqId }) {
                pendingPermissions.insert(
                    PermissionRequest(
                        id: reqId,
                        domain: pulse.domain,
                        appName: pulse.sourceApp,
                        actionTitle: pulse.title,
                        reasoning: pulse.reasoning,
                        impactSummary: pulse.impactSummary,
                        riskLevel: pulse.riskLevel,
                        reversible: pulse.reversible,
                        dataAccessed: pulse.dataAccessed,
                        status: "pending",
                        actionCommand: pulse.actionCommand
                    ),
                    at: 0
                )
            }
            let gateCard = EphemeralCard(
                cardId: UInt64.random(in: 50_000...99_999),
                title: "Autorisation demandée",
                subtitle: "\(pulse.sourceApp) • Contrôle transparent",
                sourceServiceId: "proactive.gate",
                tone: .alert,
                nodes: [
                    .permissionGateCard(
                        id: "gate_\(pulse.id)",
                        PermissionGateCardData(
                            requestId: reqId,
                            domain: pulse.domain.rawValue,
                            appName: pulse.sourceApp,
                            actionTitle: pulse.title,
                            reasoning: pulse.reasoning,
                            impactSummary: pulse.impactSummary,
                            riskLevel: pulse.riskLevel,
                            reversible: pulse.reversible,
                            dataAccessed: pulse.dataAccessed,
                            currentAutonomyLevel: level.rawValue,
                            status: "pending",
                            actionCommand: pulse.actionCommand
                        )
                    )
                ],
                latencyMs: 9
            )
            pushOrReplaceEphemeralCard(gateCard, query: pulse.title)
        } else {
            proactivePulses[idx].status = "executed"
            appendAuditEntry(
                domain: pulse.domain,
                appName: pulse.sourceApp,
                actionTitle: pulse.title,
                actionCommand: pulse.actionCommand,
                outcome: "Exécuté automatiquement",
                canUndo: pulse.reversible
            )
            await submitTelegraphicIntent(pulse.actionCommand)
        }
    }

    public func snoozeProactivePulse(_ pulseId: String) {
        guard let idx = proactivePulses.firstIndex(where: { $0.id == pulseId }) else { return }
        proactivePulses[idx].status = "snoozed"
        LiquidTokens.Haptics.light()
        showToast("Suggestion reportée de 30 min")
    }

    public func dismissProactivePulse(_ pulseId: String) {
        guard let idx = proactivePulses.firstIndex(where: { $0.id == pulseId }) else { return }
        proactivePulses[idx].status = "dismissed"
        LiquidTokens.Haptics.light()
    }

    public func resolvePermission(requestId: String, decision: PermissionDecision) async {
        var resolvedCommand: String?
        var resolvedDomain: AutonomyDomain = .proactive
        var resolvedApp = "Assistant"
        var resolvedTitle = "Action autorisée"
        var reversible = true

        if let idx = pendingPermissions.firstIndex(where: { $0.id == requestId }) {
            resolvedCommand = pendingPermissions[idx].actionCommand
            resolvedDomain = pendingPermissions[idx].domain
            resolvedApp = pendingPermissions[idx].appName
            resolvedTitle = pendingPermissions[idx].actionTitle
            reversible = pendingPermissions[idx].reversible
            switch decision {
            case .approveOnce:
                pendingPermissions[idx].status = "approved_once"
            case .approveAlwaysDomain:
                pendingPermissions[idx].status = "approved_always"
                autonomyPolicy.domainLevels[resolvedDomain] = .autoSafe
                persistLocalState()
            case .deny:
                pendingPermissions[idx].status = "denied"
            }
        }

        // Update any open PermissionGateCard node
        for cardIdx in ephemeralStack.indices {
            var didMutateCard = false
            for nodeIdx in ephemeralStack[cardIdx].nodes.indices {
                if case .permissionGateCard(let id, var gate) = ephemeralStack[cardIdx].nodes[nodeIdx],
                   gate.requestId == requestId {
                    gate.status = decision == .deny ? "denied" : (decision == .approveAlwaysDomain ? "approved_always" : "approved_once")
                    ephemeralStack[cardIdx].nodes[nodeIdx] = .permissionGateCard(id: id, gate)
                    resolvedCommand = resolvedCommand ?? gate.actionCommand
                    resolvedApp = gate.appName
                    resolvedTitle = gate.actionTitle
                    didMutateCard = true
                }
            }
            if didMutateCard {
                syncActiveGeneratedSurface(cardId: ephemeralStack[cardIdx].cardId)
            }
        }

        let outcomeText: String
        switch decision {
        case .approveOnce: outcomeText = "Autorisé une fois"
        case .approveAlwaysDomain: outcomeText = "Toujours autorisé (\(resolvedDomain.labelFR))"
        case .deny: outcomeText = "Refusé par l'utilisateur"
        }

        appendAuditEntry(
            domain: resolvedDomain,
            appName: resolvedApp,
            actionTitle: resolvedTitle,
            actionCommand: resolvedCommand ?? "",
            outcome: outcomeText,
            canUndo: decision != .deny && reversible
        )

        if decision == .deny {
            LiquidTokens.Haptics.light()
            showToast("Action refusée")
        } else {
            LiquidTokens.Haptics.success()
            showToast(decision == .approveAlwaysDomain ? "Autorisé pour \(resolvedDomain.labelFR)" : "Action autorisée")
            if let cmd = resolvedCommand, !cmd.isEmpty {
                await submitTelegraphicIntent(cmd)
            }
        }
    }

    public func updateGlobalAutonomy(_ level: AutonomyLevel) {
        autonomyPolicy.globalLevel = level
        persistLocalState()
        LiquidTokens.Haptics.light()
        showToast("Autonomie globale : \(level.shortLabel)")
    }

    public func updateDomainAutonomy(_ domain: AutonomyDomain, level: AutonomyLevel) {
        autonomyPolicy.domainLevels[domain] = level
        persistLocalState()
        LiquidTokens.Haptics.light()
    }

    public func toggleProactiveRoutine(_ routineId: String) {
        guard let idx = proactiveRoutines.firstIndex(where: { $0.id == routineId }) else { return }
        proactiveRoutines[idx].enabled.toggle()
        persistLocalState()
        LiquidTokens.Haptics.light()
    }

    public func addCustomRoutine(
        title: String,
        scheduleHint: String,
        description: String,
        domain: AutonomyDomain
    ) {
        let trimmed = title.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return }
        let routine = ProactiveRoutine(
            id: "rt_custom_\(UUID().uuidString.prefix(6).lowercased())",
            title: trimmed,
            scheduleHint: scheduleHint.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "Quotidien • 09:00" : scheduleHint,
            description: description.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "Routine personnalisée Qelya." : description,
            domain: domain,
            enabled: true
        )
        proactiveRoutines.insert(routine, at: 0)
        persistLocalState()
        LiquidTokens.Haptics.success()
        showToast("Routine « \(trimmed) » ajoutée")
    }

    public func openRoutinesCenter() {
        autonomyInitialTabRaw = "Routines"
        showAutonomySheet = true
    }

    public func openAutonomyCenter() {
        autonomyInitialTabRaw = "Politique"
        showAutonomySheet = true
    }

    public func undoAuditEntry(_ auditId: String) {
        guard let idx = auditLog.firstIndex(where: { $0.id == auditId }) else { return }
        guard auditLog[idx].canUndo && !auditLog[idx].rolledBack else { return }
        auditLog[idx].rolledBack = true
        auditLog[idx].canUndo = false
        auditLog[idx].outcome = "Annulé"
        LiquidTokens.Haptics.medium()
        showToast("Action annulée proprement")
    }

    // MARK: - Card History, Favorites, Quiz Streak & Onboarding

    public func isCardPinned(_ cardId: UInt64) -> Bool {
        cardHistory.first(where: { $0.card.cardId == cardId })?.isPinned ?? false
    }

    public func togglePinCard(_ cardId: UInt64) {
        if let idx = cardHistory.firstIndex(where: { $0.card.cardId == cardId }) {
            cardHistory[idx].isPinned.toggle()
            let pinned = cardHistory[idx].isPinned
            persistLocalState()
            LiquidTokens.Haptics.medium()
            showToast(pinned ? "Carte épinglée dans vos favoris" : "Carte retirée des favoris")
            return
        }
        if let active = ephemeralStack.first(where: { $0.cardId == cardId }) {
            let record = SavedCardRecord(
                query: active.title,
                timestampLabel: currentClockLabel(),
                isPinned: true,
                card: active
            )
            cardHistory.insert(record, at: 0)
            persistLocalState()
            LiquidTokens.Haptics.medium()
            showToast("Carte épinglée dans vos favoris")
        }
    }

    public func reopenSavedCard(_ record: SavedCardRecord) {
        showCardHistorySheet = false
        LiquidTokens.Haptics.light()
        pushOrReplaceEphemeralCard(record.card, query: nil)
    }

    public func removeSavedCard(_ recordId: String) {
        cardHistory.removeAll { $0.id == recordId }
        persistLocalState()
        LiquidTokens.Haptics.light()
    }

    public func clearUnpinnedHistory() {
        cardHistory.removeAll { !$0.isPinned }
        persistLocalState()
        LiquidTokens.Haptics.light()
        showToast("Historique récent effacé")
    }

    public func recordQuizResult(score: Int, total: Int) {
        guard total > 0 else { return }
        let ratio = Double(score) / Double(total)
        if ratio >= 0.65 {
            quizStreak += 1
        } else {
            quizStreak = 0
        }
        quizBestScore = max(quizBestScore, score)
        persistLocalState()
    }

    public func completeOnboarding() {
        hasCompletedOnboarding = true
        showOnboardingSheet = false
        persistLocalState()
        LiquidTokens.Haptics.success()
    }

    public func updateGatewayURL(_ rawURL: String) {
        let trimmed = rawURL.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, let url = URL(string: trimmed) else {
            showToast("Adresse de synchronisation invalide")
            return
        }
        gatewayURLString = trimmed
        persistLocalState()
        let oldClient = gatewayClient
        let newClient = LiquidGatewayClient(url: url)
        gatewayClient = newClient
        Task {
            await oldClient?.disconnect()
            await newClient.connect(
                onStateChange: { [weak self] state in
                    Task { @MainActor in
                        self?.connectionState = state
                    }
                },
                onFrameReceived: { [weak self] envelope in
                    Task { @MainActor in
                        await self?.receiveLcbpFrame(envelope)
                    }
                }
            )
        }
        LiquidTokens.Haptics.medium()
        showToast("Serveur mis à jour")
    }

    // MARK: - Connected Apps & Auth / Passkeys

    public func toggleConnectedApp(_ appId: String) {
        guard let idx = connectedApps.firstIndex(where: { $0.id == appId }) else { return }
        connectedApps[idx].connected.toggle()
        LiquidTokens.Haptics.light()
    }

    public func testConnectedAppInCard(_ app: McpAppServer) async {
        if let idx = connectedApps.firstIndex(where: { $0.id == app.id }) {
            connectedApps[idx].callCount += 1
        }
        showConnectedAppsSheet = false
        await submitTelegraphicIntent(app.sampleIntent)
    }

    public func registerExternalApp(name: String, endpointUrl: String, category: String) {
        let trimmedName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmedName.isEmpty else { return }
        let app = McpAppServer(
            id: "ext_\(UUID().uuidString.prefix(6).lowercased())",
            name: trimmedName,
            category: category,
            description: "Application connectée personnalisée (\(endpointUrl))",
            endpointUrl: endpointUrl,
            connected: true,
            builtin: false,
            iconName: "app.connected.to.app.below.fill",
            accentTone: .action,
            scopes: ["Lecture sécurisée"],
            tools: [McpToolSpec(name: "consulter", description: "Récupérer des informations en carte")],
            sampleIntent: "résumé \(trimmedName)",
            callCount: 0
        )
        connectedApps.append(app)
        LiquidTokens.Haptics.success()
        showToast("\(trimmedName) connectée")
    }

    public func updateSovereignRegion(_ region: SovereignRegion) {
        userProfile.region = region
        userProfile.locale = region.defaultLocale
        userProfile.currency = region.defaultCurrency
        LiquidTokens.Haptics.medium()
        showToast("Données hébergées : \(region.titleFR)")
    }

    public func addPasskey(deviceName: String) {
        let clean = deviceName.trimmingCharacters(in: .whitespacesAndNewlines)
        let label = clean.isEmpty ? "Cet iPhone" : clean
        let pk = PasskeyRecord(
            id: "pk_\(UUID().uuidString.prefix(8).lowercased())",
            deviceName: label,
            createdLabel: "Aujourd'hui",
            lastUsedLabel: "À l'instant",
            isHardwareBacked: true
        )
        passkeys.insert(pk, at: 0)
        LiquidTokens.Haptics.success()
        showToast("Passkey enregistrée sur \(label)")
    }

    public func revokeSession(_ sessionId: String) {
        sessions.removeAll { $0.id == sessionId && !$0.isCurrent }
        LiquidTokens.Haptics.light()
        showToast("Session révoquée")
    }

    // MARK: - Persistence & Helpers

    private func persistLocalState() {
        let frozenIds = vaultState.subscriptions
            .filter { $0.status.isFrozen }
            .map(\.id)
        var caps: [String: Int64] = [:]
        for sub in vaultState.subscriptions {
            if let limit = sub.status.capLimitMinor {
                caps[sub.id] = limit
            }
        }
        let snapshot = QelyaPersistedSnapshot(
            checkingBalanceMinor: vaultState.checkingBalanceMinor,
            primaryCardFrozen: vaultState.primaryCardFrozen,
            recentTransactions: Array(vaultState.recentTransactions.prefix(20)),
            frozenSubscriptionIds: frozenIds,
            subscriptionCaps: caps,
            customRoutines: proactiveRoutines,
            autonomyPolicy: autonomyPolicy,
            cardHistory: Array(cardHistory.prefix(30)),
            quizStreak: quizStreak,
            quizBestScore: quizBestScore,
            hasCompletedOnboarding: hasCompletedOnboarding,
            gatewayURLString: gatewayURLString,
            notes: Array(notes.prefix(80)),
            marketsCurrency: marketsCurrency
        )
        localStore.saveSnapshot(snapshot)
    }

    private func applyPersistedSnapshot(_ snapshot: QelyaPersistedSnapshot) {
        vaultState.checkingBalanceMinor = snapshot.checkingBalanceMinor
        vaultState.primaryCardFrozen = snapshot.primaryCardFrozen
        if !snapshot.recentTransactions.isEmpty {
            vaultState.recentTransactions = snapshot.recentTransactions
        }
        let frozenSet = Set(snapshot.frozenSubscriptionIds)
        for idx in vaultState.subscriptions.indices {
            let subId = vaultState.subscriptions[idx].id
            if frozenSet.contains(subId) {
                vaultState.subscriptions[idx].status = .frozen
            } else if let cap = snapshot.subscriptionCaps[subId] {
                vaultState.subscriptions[idx].status = .capped(limitMinor: cap)
            } else {
                vaultState.subscriptions[idx].status = .active
            }
        }
        if !snapshot.customRoutines.isEmpty {
            proactiveRoutines = snapshot.customRoutines
        }
        autonomyPolicy = snapshot.autonomyPolicy
        cardHistory = snapshot.cardHistory
        quizStreak = snapshot.quizStreak
        quizBestScore = snapshot.quizBestScore
        onboardingCompleted = true
        showOnboardingSheet = false
        if !snapshot.gatewayURLString.isEmpty {
            gatewayURLString = snapshot.gatewayURLString
        }
        if !snapshot.notes.isEmpty {
            notes = snapshot.notes
        } else if let storedNotes = localStore.loadNotes(), !storedNotes.isEmpty {
            notes = storedNotes
        }
        marketsCurrency = snapshot.marketsCurrency.uppercased() == "USD" ? "USD" : "EUR"
    }

    public func showToast(_ message: String) {
        lastBannerToast = message
        Task { @MainActor [weak self] in
            try? await Task.sleep(for: .seconds(3.2))
            if self?.lastBannerToast == message {
                self?.lastBannerToast = nil
            }
        }
    }

    private func currentClockLabel() -> String {
        let formatter = DateFormatter()
        formatter.dateFormat = "HH:mm"
        return formatter.string(from: Date())
    }

    private func appendAuditEntry(
        domain: AutonomyDomain,
        appName: String,
        actionTitle: String,
        actionCommand: String,
        outcome: String,
        canUndo: Bool
    ) {
        let entry = AuditLogEntry(
            id: "aud_\(UUID().uuidString.prefix(8).lowercased())",
            timestampLabel: currentClockLabel(),
            domain: domain,
            appName: appName,
            actionTitle: actionTitle,
            actionCommand: actionCommand,
            autonomyLevel: autonomyPolicy.effectiveLevel(for: domain),
            outcome: outcome,
            canUndo: canUndo,
            rolledBack: false
        )
        auditLog.insert(entry, at: 0)
    }

    private func pushOrReplaceEphemeralCard(_ card: EphemeralCard, query: String? = nil) {
        let isSameCard: Bool
        if case .generated(let current) = activeSurface, current.cardId == card.cardId {
            isSameCard = true
        } else {
            isSameCard = false
        }

        applyActiveSurface(.generated(card), recordHistory: !isSameCard, prompt: query)

        if let query {
            let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
            let existingPinned = cardHistory.first(where: { $0.card.cardId == card.cardId })?.isPinned ?? false
            cardHistory.removeAll { $0.card.cardId == card.cardId }
            let record = SavedCardRecord(
                query: trimmed.isEmpty ? card.title : trimmed,
                timestampLabel: currentClockLabel(),
                isPinned: existingPinned,
                card: card
            )
            cardHistory.insert(record, at: 0)
            if cardHistory.count > 30 {
                let pinned = cardHistory.filter(\.isPinned)
                let unpinned = cardHistory.filter { !$0.isPinned }.prefix(max(0, 30 - pinned.count))
                cardHistory = (pinned + unpinned).sorted { $0.createdAtEpoch > $1.createdAtEpoch }
            }
            persistLocalState()
        }
    }

    private func updatePayTriggerForSelection(cardIdx: Int, option: SelectableOption) {
        for nodeIdx in ephemeralStack[cardIdx].nodes.indices {
            if case .verifiedPayTrigger(let id, let existing) = ephemeralStack[cardIdx].nodes[nodeIdx] {
                let updated = VerifiedPayTriggerData(
                    challengeId: "chg_\(option.id)_\(existing.challengeId.suffix(4))",
                    merchantId: "mch_\(option.id)",
                    merchantName: option.title,
                    amountMinor: option.priceMinor,
                    currency: option.currency,
                    nonceHex: existing.nonceHex,
                    expiresAtEpoch: existing.expiresAtEpoch,
                    serverAttestationHex: existing.serverAttestationHex,
                    holdDurationMs: existing.enforcedHoldDurationMs,
                    rail: existing.rail
                )
                ephemeralStack[cardIdx].nodes[nodeIdx] = .verifiedPayTrigger(id: id, updated)
            }
        }
    }
}

// MARK: - Deterministic Local Engine (Offline & Zero-Latency Runtime)

public actor LocalLiquidCoreBridge: LiquidCoreBridgeProtocol {
    private var vault: VaultDeckState
    private var timeline: LivingTimelineState
    private var projects: [ExecutionProjectItem]
    private var pins: [SpatialServicePin]
    private var transit: [TransitNearbyItem]
    private var splitStore: [UInt64: SplitAllocatorData] = [:]
    private var settledIdempotency: [String: PaymentSettlementReceipt] = [:]
    private var nextCardId: UInt64 = 1001

    public init() {
        self.vault = Self.defaultVaultState()
        self.timeline = Self.defaultTimelineState()
        self.projects = Self.defaultExecutionProjects()
        self.pins = Self.defaultSpatialPins()
        self.transit = Self.defaultTransitNearby()
    }

    public func bootstrapVaultState() async throws -> VaultDeckState { vault }
    public func bootstrapTimelineState() async throws -> LivingTimelineState { timeline }
    public func bootstrapExecutionProjects() async throws -> [ExecutionProjectItem] { projects }
    public func bootstrapSpatialPins() async throws -> [SpatialServicePin] { pins }
    public func bootstrapTransitNearby() async throws -> [TransitNearbyItem] { transit }

    public func dispatchTelegraphicIntent(query: String, activeCardId: UInt64?) async throws -> EphemeralCard {
        let lower = query.lowercased()
        let cardId = nextCardId
        nextCardId += 1

        // 1. Weather Widget (`0x10`) — Live Open-Meteo with instant deterministic fallback
        if lower.contains("météo") || lower.contains("meteo") || lower.contains("pluie") || lower.contains("weather") || lower.contains("quel temps") || lower.contains("temps qu'il fait") || lower.contains("temps à") || lower.contains("temps a ") {
            let liveWeather = await QelyaLiveDataService.shared.fetchLiveWeather(cityQuery: query)
            let isTokyo = lower.contains("tokyo")
            let weatherData = liveWeather ?? WeatherWidgetData(
                city: isTokyo ? "Tokyo" : "Paris",
                country: isTokyo ? "Japon" : "France",
                condition: isTokyo ? "Ciel dégagé" : "Éclaircies puis averses",
                iconKind: isTokyo ? "sun.max.fill" : "cloud.sun.rain.fill",
                tempC: isTokyo ? 19 : 14,
                feelsLikeC: isTokyo ? 18 : 12,
                humidityPct: isTokyo ? 52 : 71,
                windKmh: isTokyo ? 11 : 18,
                uvIndex: isTokyo ? 6 : 3,
                advice: isTokyo
                    ? "Journée lumineuse idéale pour Shibuya et Asakusa. Veste légère le soir."
                    : "Averses attendues vers 17h sur Le Marais — prenez un parapluie compact avant de sortir.",
                hourly: [
                    HourlyWeatherItem(hour: "13h", tempC: isTokyo ? 19 : 14, precipPct: 10),
                    HourlyWeatherItem(hour: "15h", tempC: isTokyo ? 21 : 15, precipPct: 20),
                    HourlyWeatherItem(hour: "17h", tempC: isTokyo ? 18 : 13, precipPct: isTokyo ? 5 : 75),
                    HourlyWeatherItem(hour: "19h", tempC: isTokyo ? 16 : 11, precipPct: isTokyo ? 5 : 60),
                    HourlyWeatherItem(hour: "21h", tempC: isTokyo ? 14 : 10, precipPct: 15),
                    HourlyWeatherItem(hour: "23h", tempC: isTokyo ? 13 : 9, precipPct: 10)
                ],
                daily: [
                    DailyWeatherItem(day: "Auj.", iconKind: "cloud.sun.rain.fill", lowC: 9, highC: 15, precipPct: 75),
                    DailyWeatherItem(day: "Sam.", iconKind: "sun.max.fill", lowC: 8, highC: 17, precipPct: 10),
                    DailyWeatherItem(day: "Dim.", iconKind: "cloud.sun.fill", lowC: 10, highC: 16, precipPct: 20),
                    DailyWeatherItem(day: "Lun.", iconKind: "cloud.rain.fill", lowC: 9, highC: 13, precipPct: 80),
                    DailyWeatherItem(day: "Mar.", iconKind: "sun.max.fill", lowC: 11, highC: 18, precipPct: 5)
                ]
            )
            return EphemeralCard(
                cardId: cardId,
                title: "Météo à \(weatherData.city)",
                subtitle: liveWeather != nil
                    ? "En direct • Prévisions heure par heure & 5 jours"
                    : "Prévisions heure par heure • 5 jours",
                sourceServiceId: "service.weather",
                tone: .action,
                nodes: [
                    .weatherWidget(id: "weather_\(cardId)", weatherData),
                    .actionChipRow(id: "chips_w_\(cardId)", [
                        ActionChipItem(id: "c1", label: "Météo Tokyo", intentCommand: "météo tokyo", tone: .action),
                        ActionChipItem(id: "c2", label: "Météo Lyon", intentCommand: "météo lyon", tone: .action),
                        ActionChipItem(id: "c3", label: "Déjeuner abrité", intentCommand: "déjeuner marais", tone: .finance)
                    ])
                ],
                latencyMs: liveWeather != nil ? 42 : 12
            )
        }

        // 2. Interactive Calculator (`0x11`) — Safe Arithmetic, Live Frankfurter ECB FX, Tip, Loan & VAT
        let arithmeticResult = QelyaCalculatorEngine.evaluateArithmetic(query)
        let fxMatch = QelyaCalculatorEngine.parseFxQuery(query)
        if arithmeticResult != nil || fxMatch != nil || lower.contains("prêt") || lower.contains("pret") || lower.contains("simul") || lower.contains("calcul") || lower.contains("tva") || lower.contains("pourboire") || lower.contains("tip") {
            let calcData: CalculatorCardData
            let subtitle: String

            if let exactMath = arithmeticResult {
                let formatted = abs(exactMath - round(exactMath)) < 1e-6
                    ? String(format: "%.0f", round(exactMath))
                    : String(format: "%.2f", exactMath).replacingOccurrences(of: ".", with: ",")
                calcData = CalculatorCardData(
                    title: "Calculatrice instantanée",
                    expression: query,
                    resultDisplay: formatted,
                    unit: nil,
                    mode: "arithmetic",
                    formulaSteps: [
                        "Expression évaluée : \(query)",
                        "Priorité des opérations et parenthèses respectée",
                        "Résultat exact prêt à copier"
                    ],
                    sliders: []
                )
                subtitle = "Calcul exact hors-ligne"
            } else if let fx = fxMatch {
                let quote = await QelyaLiveDataService.shared.fetchExchangeRate(
                    from: fx.fromCurrency,
                    to: fx.toCurrency
                )
                let converted = fx.amount * quote.rate
                let convertedDisplay = QelyaCalculatorEngine.formatCurrencyAmount(converted, code: quote.target)
                let baseDisplay = QelyaCalculatorEngine.formatCurrencyAmount(fx.amount, code: quote.base)
                let minRate = max(0.01, quote.rate * 0.85)
                let maxRate = max(minRate + 0.1, quote.rate * 1.15)
                let rateStep = quote.rate >= 50 ? 0.5 : 0.01
                let maxAmount = max(3000.0, fx.amount * 2.5)
                calcData = CalculatorCardData(
                    title: "Convertisseur \(quote.base) → \(quote.target)",
                    expression: "\(baseDisplay) × \(String(format: quote.rate >= 50 ? "%.2f" : "%.4f", quote.rate))",
                    resultDisplay: convertedDisplay,
                    unit: quote.target,
                    mode: "currency",
                    formulaSteps: [
                        "\(quote.isLive ? "Taux BCE en direct" : "Taux de référence") (\(quote.dateLabel)) : 1 \(quote.base) = \(String(format: quote.rate >= 50 ? "%.2f" : "%.4f", quote.rate)) \(quote.target)",
                        "Frais carte Qelya : 0,00 € (sans majoration)",
                        "Ajustez les curseurs pour simuler un autre montant"
                    ],
                    sliders: [
                        CalcSliderItem(id: "amount", label: "Montant en \(quote.base)", value: fx.amount, min: 10, max: maxAmount, step: 10, unit: quote.base),
                        CalcSliderItem(id: "rate", label: "Taux \(quote.base)/\(quote.target)", value: quote.rate, min: minRate, max: maxRate, step: rateStep, unit: quote.target)
                    ]
                )
                subtitle = quote.isLive ? "Taux BCE en direct • \(quote.dateLabel)" : "Simulation de change instantanée"
            } else if lower.contains("pourboire") || lower.contains("tip") {
                let bill = QelyaCalculatorEngine.extractFirstNumber(from: query) ?? 86
                let totalWithTip = bill * 1.10
                calcData = CalculatorCardData(
                    title: "Calculatrice de pourboire",
                    expression: "\(Int(round(bill))) € + 10 % de pourboire",
                    resultDisplay: QelyaCalculatorEngine.formatCurrencyAmount(totalWithTip, code: "EUR"),
                    unit: "total",
                    mode: "vat",
                    formulaSteps: [
                        "Addition de base : \(QelyaCalculatorEngine.formatCurrencyAmount(bill, code: "EUR"))",
                        "Pourboire suggéré (10 %) : \(QelyaCalculatorEngine.formatCurrencyAmount(bill * 0.10, code: "EUR"))",
                        "Ajustez le pourcentage avec les curseurs"
                    ],
                    sliders: [
                        CalcSliderItem(id: "ht", label: "Addition", value: min(1000, max(10, bill)), min: 10, max: 1000, step: 2, unit: "€"),
                        CalcSliderItem(id: "vat", label: "Pourboire", value: 10, min: 0, max: 25, step: 1, unit: "%")
                    ]
                )
                subtitle = "Calcul interactif en temps réel"
            } else if lower.contains("tva") {
                let initialHt = QelyaCalculatorEngine.extractFirstNumber(from: query) ?? 1200
                calcData = CalculatorCardData(
                    title: "Calculatrice TVA (HT → TTC)",
                    expression: "\(Int(round(initialHt))) € HT + 20 % TVA",
                    resultDisplay: QelyaCalculatorEngine.formatCurrencyAmount(initialHt * 1.2, code: "EUR"),
                    unit: "TTC",
                    mode: "vat",
                    formulaSteps: [
                        "Montant hors taxe (HT) saisi",
                        "Montant de TVA calculé au taux sélectionné",
                        "Total TTC prêt à facturer"
                    ],
                    sliders: [
                        CalcSliderItem(id: "ht", label: "Montant HT", value: min(10000, max(50, initialHt)), min: 50, max: 10000, step: 50, unit: "€"),
                        CalcSliderItem(id: "vat", label: "Taux de TVA", value: 20, min: 5.5, max: 20, step: 0.5, unit: "%")
                    ]
                )
                subtitle = "Simulation interactive en temps réel"
            } else {
                let principal = QelyaCalculatorEngine.extractFirstNumber(from: query).flatMap { $0 >= 10_000 ? $0 : nil } ?? 250_000
                calcData = CalculatorCardData(
                    title: "Simulateur de prêt immobilier",
                    expression: "\(Int(round(principal))) € sur 20 ans à 3,4 %",
                    resultDisplay: "1 437 € / mois",
                    unit: "mensualité",
                    mode: "loan",
                    formulaSteps: [
                        "Formule d'amortissement constant : M = C × (t / (1 − (1 + t)^−n))",
                        "Taux mensuel périodique appliqué sur la durée choisie",
                        "Coût total des intérêts recalculé en temps réel"
                    ],
                    sliders: [
                        CalcSliderItem(id: "principal", label: "Capital emprunté", value: min(600_000, max(50_000, principal)), min: 50_000, max: 600_000, step: 5_000, unit: "€"),
                        CalcSliderItem(id: "rate", label: "Taux annuel", value: 3.4, min: 1.0, max: 6.5, step: 0.1, unit: "%"),
                        CalcSliderItem(id: "years", label: "Durée", value: 20, min: 5, max: 25, step: 1, unit: "ans")
                    ]
                )
                subtitle = "Simulation interactive en temps réel"
            }

            return EphemeralCard(
                cardId: cardId,
                title: calcData.title,
                subtitle: subtitle,
                sourceServiceId: "service.calculator",
                tone: .finance,
                nodes: [
                    .calculatorCard(id: "calc_\(cardId)", calcData),
                    .actionChipRow(id: "chips_calc_\(cardId)", [
                        ActionChipItem(id: "cc1", label: "250 EUR → USD", intentCommand: "250 EUR en USD", tone: .action),
                        ActionChipItem(id: "cc2", label: "Convertir JPY", intentCommand: "convertir 250 eur en jpy", tone: .action),
                        ActionChipItem(id: "cc3", label: "Calcul TVA", intentCommand: "calcul tva", tone: .finance)
                    ])
                ],
                latencyMs: 11
            )
        }

        // 2b. Direct P2P Payment / Transfer Intent with Amount (e.g. "envoyer 25€ à Camille", "payer 48€")
        if let amountValue = QelyaCalculatorEngine.extractFirstNumber(from: query),
           (lower.contains("envoyer") || lower.contains("payer") || lower.contains("virement") || lower.contains("send") || lower.contains("pay")) {
            let minor = max(100, Int64(round(amountValue * 100.0)))
            let knownNames = ["Camille", "Léo", "Inès", "Thomas", "Sarah", "Marc"]
            let recipient = knownNames.first { lower.contains($0.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "fr_FR"))) } ?? "Camille"
            return try await createP2pPaymentCard(
                recipientName: recipient,
                amountMinor: minor,
                memo: query
            )
        }

        // 2c. Live News Briefing (`0x01` + `0x13` + `0x0B` + `0x0F`) — Franceinfo RSS + instant editorial fallback
        if lower.contains("actualit") || lower.contains("news") || lower.contains("infos") || lower.contains("journal") || lower.contains("titres du jour") {
            let articles = await QelyaLiveDataService.shared.fetchLiveNews(topic: query)
            let isLive = articles.contains(where: \.isLive)
            let lead = articles.first ?? QelyaLiveDataService.fallbackNewsArticles()[0]
            let listItems = articles.map { article in
                FilteredListItem(
                    id: article.id,
                    title: article.title,
                    subtitle: article.summary,
                    priceLabel: article.publishedLabel,
                    tags: [article.category, article.source],
                    compatible: true
                )
            }
            let categories = Array(Set(articles.map(\.category))).sorted()
            return EphemeralCard(
                cardId: cardId,
                title: "Actualités du jour",
                subtitle: isLive ? "Franceinfo en direct • \(articles.count) titres vérifiés" : "Édition du jour • Synthèse hors-ligne",
                sourceServiceId: "service.news",
                tone: .action,
                nodes: [
                    .headerStat(id: "stat_news_\(cardId)", HeaderStatData(
                        title: isLive ? "ÉDITION EN DIRECT" : "ÉDITION DU JOUR",
                        value: "\(articles.count) titres",
                        unit: "Franceinfo • Synthèse",
                        deltaBadge: isLive ? "DIRECT" : "HORS-LIGNE",
                        tone: isLive ? .finance : .action
                    )),
                    .knowledgeCard(id: "lead_news_\(cardId)", KnowledgeCardData(
                        entityTitle: lead.title,
                        categoryBadge: lead.category.uppercased(),
                        subtitle: "\(lead.source) • \(lead.publishedLabel)",
                        summary: lead.summary,
                        imageKey: nil,
                        keyFacts: [
                            KeyFactItem(label: "Source", value: lead.source),
                            KeyFactItem(label: "Rubrique", value: lead.category),
                            KeyFactItem(label: "Statut", value: isLive ? "En direct" : "Synthèse locale"),
                            KeyFactItem(label: "Titres", value: "\(articles.count) dépêches")
                        ],
                        sections: [],
                        sources: [
                            KnowledgeSourceItem(title: "Franceinfo — Titres en direct", domain: "francetvinfo.fr")
                        ]
                    )),
                    .filteredList(id: "list_news_\(cardId)", FilteredListData(
                        heading: "FIL D'ACTUALITÉ",
                        filterTags: categories.isEmpty ? ["France", "Monde", "Économie", "Tech"] : categories,
                        items: listItems
                    )),
                    .actionChipRow(id: "chips_news_\(cardId)", [
                        ActionChipItem(id: "cn1", label: "Marchés & Crypto", intentCommand: "marchés", tone: .finance),
                        ActionChipItem(id: "cn2", label: "Météo Paris", intentCommand: "météo paris", tone: .action),
                        ActionChipItem(id: "cn3", label: "Actualités Tech", intentCommand: "actualités tech", tone: .action)
                    ])
                ],
                latencyMs: isLive ? 48 : 12
            )
        }

        // 2d. Live Translator (`0x01` + `0x13` + `0x0F`) — MyMemory + deterministic phrasebook fallback
        if lower.contains("tradui") || lower.contains("comment dit-on") || lower.contains("comment dit on") || lower.contains("translate")
            || lower.contains("en anglais") || lower.contains("en japonais") || lower.contains("en espagnol")
            || lower.contains("en allemand") || lower.contains("en italien") {
            let parsed = Self.parseTranslationRequest(query: query)
            let result = await QelyaLiveDataService.shared.fetchLiveTranslation(
                text: parsed.text,
                sourceLang: parsed.sourceLang,
                targetLang: parsed.targetLang
            )
            var sections: [KnowledgeSectionItem] = [
                KnowledgeSectionItem(
                    heading: "Texte d'origine (\(QelyaLiveDataService.languageDisplayNameFR(code: result.sourceLang)))",
                    body: "« \(result.sourceText) »"
                )
            ]
            if let hint = result.pronunciationHint, !hint.isEmpty {
                sections.append(KnowledgeSectionItem(
                    heading: "Prononciation & conseil",
                    body: hint
                ))
            }
            return EphemeralCard(
                cardId: cardId,
                title: "Traduction • \(result.targetLangLabel)",
                subtitle: result.isLive ? "Traduction en direct" : "Traduction instantanée hors-ligne",
                sourceServiceId: "service.translator",
                tone: .action,
                nodes: [
                    .headerStat(id: "stat_tr_\(cardId)", HeaderStatData(
                        title: "\(result.sourceLang.uppercased()) → \(result.targetLang.uppercased())",
                        value: result.translatedText,
                        unit: result.targetLangLabel,
                        deltaBadge: result.isLive ? "EN DIRECT" : "HORS-LIGNE",
                        tone: result.isLive ? .finance : .action
                    )),
                    .knowledgeCard(id: "know_tr_\(cardId)", KnowledgeCardData(
                        entityTitle: result.translatedText,
                        categoryBadge: "TRADUCTEUR • \(result.targetLangLabel.uppercased())",
                        subtitle: "De « \(result.sourceText) »",
                        summary: result.pronunciationHint ?? "Formulation naturelle prête à utiliser à l'oral ou par message.",
                        imageKey: nil,
                        keyFacts: [
                            KeyFactItem(label: "Source", value: QelyaLiveDataService.languageDisplayNameFR(code: result.sourceLang)),
                            KeyFactItem(label: "Cible", value: result.targetLangLabel),
                            KeyFactItem(label: "Registre", value: "Naturel & poli"),
                            KeyFactItem(label: "Mode", value: result.isLive ? "Direct" : "Autonome")
                        ],
                        sections: sections,
                        sources: [
                            KnowledgeSourceItem(title: "Traduction instantanée Qelya", domain: "qelya.app")
                        ]
                    )),
                    .actionChipRow(id: "chips_tr_\(cardId)", [
                        ActionChipItem(id: "tr_en", label: "En anglais", intentCommand: "traduis \(result.sourceText) en anglais", tone: .action),
                        ActionChipItem(id: "tr_ja", label: "En japonais", intentCommand: "traduis \(result.sourceText) en japonais", tone: .finance),
                        ActionChipItem(id: "tr_es", label: "En espagnol", intentCommand: "traduis \(result.sourceText) en espagnol", tone: .action)
                    ])
                ],
                latencyMs: result.isLive ? 44 : 9
            )
        }

        // 2e. Travel Itinerary (`0x01` + `0x13` + `0x14` + `0x0F`)
        if lower.contains("itinéraire") || lower.contains("itineraire") || lower.contains("week-end") || lower.contains("weekend")
            || lower.contains("séjour") || lower.contains("sejour") || lower.contains("3 jours") || lower.contains("visiter")
            || lower.contains("voyage à") || lower.contains("voyage a") {
            let plan = Self.buildTravelItinerary(for: query)
            return EphemeralCard(
                cardId: cardId,
                title: "Itinéraire • \(plan.destination)",
                subtitle: "\(plan.durationLabel) • Programme sur mesure",
                sourceServiceId: "service.travel",
                tone: .action,
                nodes: [
                    .headerStat(id: "stat_trv_\(cardId)", HeaderStatData(
                        title: plan.destination.uppercased(),
                        value: plan.durationLabel,
                        unit: "Budget moyen \(plan.budgetHint)",
                        deltaBadge: plan.bestSeason,
                        tone: .action
                    )),
                    .knowledgeCard(id: "know_trv_\(cardId)", KnowledgeCardData(
                        entityTitle: "\(plan.destination) — Carnet de route",
                        categoryBadge: "VOYAGE • \(plan.country.uppercased())",
                        subtitle: plan.tagline,
                        summary: plan.overview,
                        imageKey: plan.destination.lowercased(),
                        keyFacts: [
                            KeyFactItem(label: "Durée", value: plan.durationLabel),
                            KeyFactItem(label: "Budget/jour", value: plan.budgetHint),
                            KeyFactItem(label: "Devise", value: plan.currencyHint),
                            KeyFactItem(label: "Mobilité", value: plan.transitTip)
                        ],
                        sections: [
                            KnowledgeSectionItem(heading: "Conseil local", body: plan.localTip)
                        ],
                        sources: [
                            KnowledgeSourceItem(title: "Guide Voyage Qelya — \(plan.destination)", domain: "qelya.app")
                        ]
                    )),
                    .dataTable(id: "tbl_trv_\(cardId)", DataTableData(
                        caption: "Programme jour par jour — \(plan.destination)",
                        columns: ["Jour", "Matin", "Après-midi", "Soirée"],
                        rows: plan.dayRows,
                        highlightRow: 0
                    )),
                    .actionChipRow(id: "chips_trv_\(cardId)", [
                        ActionChipItem(id: "tv1", label: "Météo \(plan.destination)", intentCommand: "météo \(plan.destination)", tone: .action),
                        ActionChipItem(id: "tv2", label: "Note : Valise \(plan.destination)", intentCommand: "note : Préparer valise \(plan.destination)", tone: .finance),
                        ActionChipItem(id: "tv3", label: "Convertir devises", intentCommand: "250 EUR en \(plan.currencyCode)", tone: .action)
                    ])
                ],
                latencyMs: 14
            )
        }

        // 2f. Recipe Card (`0x01` + `0x0B` + `0x13` + `0x0F`) with 1-tap Cooking Timer launch
        if lower.contains("recette") || lower.contains("cuisiner") || lower.contains("ingrédients") || lower.contains("ingredients")
            || lower.contains("carbonara") || lower.contains("risotto") || lower.contains("ramen")
            || lower.contains("crêpes") || lower.contains("crepes") || lower.contains("tiramisu") || lower.contains("guacamole") {
            let recipe = Self.buildRecipeCard(for: query)
            return EphemeralCard(
                cardId: cardId,
                title: recipe.title,
                subtitle: "\(recipe.prepTime) • \(recipe.servings) • \(recipe.difficulty)",
                sourceServiceId: "service.recipe",
                tone: .finance,
                nodes: [
                    .headerStat(id: "stat_rec_\(cardId)", HeaderStatData(
                        title: "TEMPS TOTAL",
                        value: recipe.prepTime,
                        unit: recipe.servings,
                        deltaBadge: recipe.difficulty.uppercased(),
                        tone: .finance
                    )),
                    .filteredList(id: "ing_rec_\(cardId)", FilteredListData(
                        heading: "INGRÉDIENTS",
                        filterTags: ["Essentiel", "Frais", "Épicerie"],
                        items: recipe.ingredients
                    )),
                    .knowledgeCard(id: "steps_rec_\(cardId)", KnowledgeCardData(
                        entityTitle: "Préparation étape par étape",
                        categoryBadge: "CUISINE",
                        subtitle: recipe.chefNote,
                        summary: recipe.summary,
                        imageKey: nil,
                        keyFacts: [
                            KeyFactItem(label: "Cuisson", value: "\(recipe.cookMinutes) min"),
                            KeyFactItem(label: "Portions", value: recipe.servings),
                            KeyFactItem(label: "Niveau", value: recipe.difficulty),
                            KeyFactItem(label: "Astuce", value: "Feu doux")
                        ],
                        sections: recipe.steps,
                        sources: [
                            KnowledgeSourceItem(title: "Carnet Culinaire Qelya", domain: "qelya.app")
                        ]
                    )),
                    .actionChipRow(id: "chips_rec_\(cardId)", [
                        ActionChipItem(id: "rc1", label: "Minuteur \(recipe.cookMinutes) min", intentCommand: "minuteur \(recipe.cookMinutes) min", tone: .finance),
                        ActionChipItem(id: "rc2", label: "Ajouter aux notes", intentCommand: "note : Courses \(recipe.title)", tone: .action)
                    ])
                ],
                latencyMs: 13
            )
        }

        // 3. Interactive Quiz (`0x12`)
        if lower.contains("quiz") || lower.contains("teste-moi") || lower.contains("teste moi") || lower.contains("question") || lower.contains("choisir") || lower.contains("guide") {
            let isGuided = lower.contains("choisir") || lower.contains("guide")
            return EphemeralCard(
                cardId: cardId,
                title: isGuided ? "Guide rapide — Quartier à Tokyo" : "Quiz express — Tokyo & Japon",
                subtitle: isGuided ? "Recommandation personnalisée en 2 étapes" : "3 questions interactives pour préparer votre voyage",
                sourceServiceId: "service.quiz",
                tone: .action,
                nodes: [
                    .quizCard(
                        id: "quiz_\(cardId)",
                        QuizCardData(
                            topic: isGuided ? "Quel quartier choisir à Tokyo ?" : "Culture & voyage à Tokyo",
                            mode: isGuided ? "guided_choice" : "trivia",
                            intro: isGuided
                                ? "Répondez selon votre style de séjour pour trouver le quartier idéal."
                                : "Testez vos repères avant le départ d'avril.",
                            questions: isGuided ? [
                                QuizQuestionItem(
                                    id: "g1",
                                    prompt: "Quelle ambiance recherchez-vous en priorité ?",
                                    options: [
                                        QuizOptionItem(id: "a", label: "Design, cafés & rues calmes", detail: "Daikanyama / Nakameguro"),
                                        QuizOptionItem(id: "b", label: "Énergie urbaine & gastronomie tardive", detail: "Shibuya / Shinjuku"),
                                        QuizOptionItem(id: "c", label: "Temples & artisanat traditionnel", detail: "Asakusa / Yanaka")
                                    ],
                                    correctOptionId: nil,
                                    explanation: "Excellent choix : Nakameguro et Daikanyama offrent un accès direct en 10 min à Shibuya tout en restant paisibles."
                                ),
                                QuizQuestionItem(
                                    id: "g2",
                                    prompt: "Quel budget hôtel visez-vous par nuit ?",
                                    options: [
                                        QuizOptionItem(id: "a", label: "110 – 160 €", detail: "Boutique-hôtel minimaliste"),
                                        QuizOptionItem(id: "b", label: "170 – 260 €", detail: "Design & vue panoramique"),
                                        QuizOptionItem(id: "c", label: "Ryokan traditionnel", detail: "Expérience onsen incluse")
                                    ],
                                    correctOptionId: nil,
                                    explanation: "Nous recommandons un boutique-hôtel à Nakameguro proche de la ligne Hibiya."
                                )
                            ] : [
                                QuizQuestionItem(
                                    id: "q1",
                                    prompt: "Quelle carte sans contact s'ajoute directement dans Apple Cartes pour le métro de Tokyo ?",
                                    options: [
                                        QuizOptionItem(id: "a", label: "Suica / PASMO"),
                                        QuizOptionItem(id: "b", label: "Navigo Tokyo"),
                                        QuizOptionItem(id: "c", label: "Oyster Japan")
                                    ],
                                    correctOptionId: "a",
                                    explanation: "Suica et PASMO se rechargent directement via Apple Pay dans Cartes iOS sans guichet."
                                ),
                                QuizQuestionItem(
                                    id: "q2",
                                    prompt: "Quel train relie Tokyo à Kyoto en 2h10 environ ?",
                                    options: [
                                        QuizOptionItem(id: "a", label: "Shinkansen Nozomi"),
                                        QuizOptionItem(id: "b", label: "Yamanote Express"),
                                        QuizOptionItem(id: "c", label: "Narita Liner")
                                    ],
                                    correctOptionId: "a",
                                    explanation: "Le Shinkansen Nozomi sur la ligne Tokaido relie Tokyo Station à Kyoto en 2h08."
                                ),
                                QuizQuestionItem(
                                    id: "q3",
                                    prompt: "Quelle période offre la pleine floraison des cerisiers (Sakura) à Tokyo ?",
                                    options: [
                                        QuizOptionItem(id: "a", label: "Fin mars – début avril"),
                                        QuizOptionItem(id: "b", label: "Fin mai – juin"),
                                        QuizOptionItem(id: "c", label: "Novembre")
                                    ],
                                    correctOptionId: "a",
                                    explanation: "Le pic de floraison à Tokyo se situe habituellement entre le 28 mars et le 6 avril."
                                )
                            ]
                        )
                    )
                ],
                latencyMs: 11
            )
        }

        // 4. Knowledge Card (`0x13`) + DataTable (`0x14`) — Live French Wikipedia with deterministic fallback
        if lower.contains("tokyo") || lower.contains("savoir") || lower.contains("paris") || lower.contains("histoire") || lower.contains("encyclop") || lower.contains("wikip") || lower.contains("qui est") || lower.contains("c'est quoi") || lower.contains("c’est quoi") || lower.contains("explique") || lower.contains("vol") || lower.contains("tableau") {
            let isVol = lower.contains("vol")
            let liveWiki: KnowledgeCardData? = isVol
                ? nil
                : await QelyaLiveDataService.shared.fetchFrenchWikipediaSummary(topic: query)

            if let liveWiki {
                var nodes: [PrimitiveNode] = [
                    .knowledgeCard(id: "know_\(cardId)", liveWiki),
                    .actionChipRow(id: "chips_k_\(cardId)", [
                        ActionChipItem(id: "ck1", label: "Savoir Kyoto", intentCommand: "savoir Kyoto", tone: .action),
                        ActionChipItem(id: "ck2", label: "Quiz Tokyo", intentCommand: "quiz tokyo", tone: .finance)
                    ])
                ]
                if lower.contains("tokyo") {
                    nodes.append(
                        .dataTable(
                            id: "table_\(cardId)",
                            DataTableData(
                                caption: "Comparatif vols directs Paris → Tokyo (Avril)",
                                columns: ["Compagnie", "Aéroport", "Durée", "Tarif A/R"],
                                rows: [
                                    ["Japan Airlines", "Haneda (HND)", "13h35", "890 €"],
                                    ["Air France", "Haneda (HND)", "13h45", "945 €"],
                                    ["ANA", "Haneda (HND)", "13h40", "920 €"]
                                ],
                                highlightRow: 0
                            )
                        )
                    )
                }
                return EphemeralCard(
                    cardId: cardId,
                    title: liveWiki.entityTitle,
                    subtitle: "Synthèse vérifiée en direct • Wikipédia",
                    sourceServiceId: "service.knowledge",
                    tone: .action,
                    nodes: nodes,
                    latencyMs: 38
                )
            }

            return EphemeralCard(
                cardId: cardId,
                title: isVol ? "Vols Paris → Tokyo" : "Tokyo — Guide essentiel",
                subtitle: isVol ? "Comparatif direct • Avril" : "Fiche vérifiée • Culture & repères",
                sourceServiceId: "service.knowledge",
                tone: .action,
                nodes: [
                    .knowledgeCard(
                        id: "know_\(cardId)",
                        KnowledgeCardData(
                            entityTitle: isVol ? "Liaison Paris CDG → Tokyo" : "Tokyo",
                            categoryBadge: isVol ? "VOYAGE" : "CAPITALE • JAPON",
                            subtitle: isVol ? "Vols directs vers Haneda & Narita" : "Métropole de design, gastronomie et traditions séculaires",
                            summary: isVol
                                ? "Les vols directs Air France, JAL et ANA relient Paris CDG à Tokyo-Haneda en environ 13h40. L'aéroport de Haneda offre un accès au centre en 25 minutes."
                                : "Capitale du Japon et plus grande aire urbaine au monde, Tokyo marie quartiers historiques comme Asakusa et architecture contemporaine à Shibuya, Aoyama et Ginza.",
                            imageKey: "tokyo",
                            keyFacts: [
                                KeyFactItem(label: "Décalage", value: "+7h (avril)"),
                                KeyFactItem(label: "Devise", value: "Yen (1 € ≈ 162 ¥)"),
                                KeyFactItem(label: "Climat avril", value: "12° – 20 °C"),
                                KeyFactItem(label: "Aéroport", value: "Haneda (25 min)")
                            ],
                            sections: [
                                KnowledgeSectionItem(
                                    heading: "Transports & paiements sur place",
                                    body: "Ajoutez une carte Suica dans Apple Cartes avant l'atterrissage. Les paiements sans contact fonctionnent dans la quasi-totalité des commerces, konbini et restaurants."
                                ),
                                KnowledgeSectionItem(
                                    heading: "Quartiers incontournables",
                                    body: "Daikanyama pour les librairies et cafés, Shibuya et Omotesando pour le design, Yanaka et Asakusa pour l'architecture traditionnelle."
                                )
                            ],
                            sources: [
                                KnowledgeSourceItem(title: "Office du Tourisme du Japon", domain: "japan.travel"),
                                KnowledgeSourceItem(title: "JR East Rail Guide", domain: "jreast.co.jp")
                            ]
                        )
                    ),
                    .dataTable(
                        id: "table_\(cardId)",
                        DataTableData(
                            caption: "Comparatif vols directs Paris → Tokyo (Avril)",
                            columns: ["Compagnie", "Aéroport", "Durée", "Tarif A/R"],
                            rows: [
                                ["Japan Airlines", "Haneda (HND)", "13h35", "890 €"],
                                ["Air France", "Haneda (HND)", "13h45", "945 €"],
                                ["ANA", "Haneda (HND)", "13h40", "920 €"]
                            ],
                            highlightRow: 0
                        )
                    )
                ],
                latencyMs: 16
            )
        }

        // 5. Permission Gate Card (`0x15`)
        if lower.contains("autoris") || lower.contains("permission") || lower.contains("valider") || lower.contains("google") || lower.contains("gmail") {
            return EphemeralCard(
                cardId: cardId,
                title: "Approbation transparente",
                subtitle: "Google Calendar & Gmail • Contrôle IA",
                sourceServiceId: "service.autonomy",
                tone: .alert,
                nodes: [
                    .permissionGateCard(
                        id: "perm_\(cardId)",
                        PermissionGateCardData(
                            requestId: "perm_demo_\(cardId)",
                            domain: AutonomyDomain.agenda.rawValue,
                            appName: "Google Calendar & Gmail",
                            actionTitle: "Décaler le déjeuner avec Camille à 13h00",
                            reasoning: "Le RER A affiche +12 min de retard entre Châtelet et Nation. Décaler de 15 min préserve votre sérénité sans conflit avec votre réunion de 15h00.",
                            impactSummary: "Met à jour l'invitation agenda et envoie une notification polie à Camille.",
                            riskLevel: "low",
                            reversible: true,
                            dataAccessed: ["Agenda d'aujourd'hui", "Contact Camille", "Trafic RER A"],
                            currentAutonomyLevel: 1,
                            status: "pending",
                            actionCommand: "rer trajet ligne 14"
                        )
                    )
                ],
                latencyMs: 10
            )
        }

        // 6. Split Bill (`0x04` + `0x06` + `0x0C`)
        if lower.contains("split") || lower.contains("partag") || lower.contains("note") || lower.contains("addition") {
            let split = SplitAllocatorData(
                totalMinor: 8400,
                currency: "EUR",
                participants: [
                    SplitParticipant(id: "p_you", name: "Vous (Hôte)", shareMinor: 2800, locked: false, paid: true),
                    SplitParticipant(id: "p_camille", name: "Camille", shareMinor: 2800, locked: false, paid: false),
                    SplitParticipant(id: "p_leo", name: "Léo", shareMinor: 2800, locked: false, paid: false)
                ]
            )
            splitStore[cardId] = split
            return EphemeralCard(
                cardId: cardId,
                title: "Partage d'addition",
                subtitle: "Miznon Marais • Calcul exact au centime",
                sourceServiceId: "service.bistro",
                tone: .finance,
                nodes: [
                    .headerStat(id: "stat_split", HeaderStatData(
                        title: "TOTAL ADDITION",
                        value: "84,00 €",
                        unit: "3 convives",
                        deltaBadge: "EXACT",
                        tone: .finance
                    )),
                    .splitAllocator(id: "split_main", split),
                    .qrPayBadge(id: "qr_split", QrPayBadgeData(
                        label: "Lien de remboursement",
                        payload: "https://qelya.pay/split/\(cardId)",
                        shareUrl: "https://qelya.pay/split/\(cardId)",
                        nfcReady: true,
                        amountMinor: 2800,
                        currency: "EUR"
                    )),
                    .verifiedPayTrigger(id: "pay_split", makePayTrigger(
                        challengeId: "chg_split_\(cardId)",
                        merchantId: "mch_miznon_marais",
                        merchantName: "Miznon Marais (Votre part)",
                        amountMinor: 2800,
                        currency: "EUR",
                        rail: "ApplePay"
                    ))
                ],
                latencyMs: 14
            )
        }

        // 7. Transit / RER / Home route
        if lower.contains("rer") || lower.contains("train") || lower.contains("metro") || lower.contains("métro") || lower.contains("retard") || lower.contains("trajet") || lower.contains("rentrer") {
            let isHome = lower.contains("rentrer")
            return EphemeralCard(
                cardId: cardId,
                title: isHome ? "Rentrer chez moi" : "Itinéraire & Ticket",
                subtitle: isHome ? "14 Rue de Turenne • Paris 4e" : "Contournement Ligne 14 • Trafic en direct",
                sourceServiceId: "service.transit",
                tone: isHome ? .action : .alert,
                nodes: [
                    .alertBanner(id: "alert_rer", AlertBannerData(
                        tone: isHome ? .finance : .alert,
                        title: isHome ? "Trajet fluide • 11 min à pied" : "RER A ralenti (+12 min)",
                        message: isHome
                            ? "Itinéraire direct via Rue des Francs-Bourgeois ou Bus 96 dans 3 min."
                            : "Incident de signalisation à Châtelet. Prenez la Ligne 14 pour conserver 8 min de marge.",
                        actionLabel: isHome ? nil : "Prévenir Camille",
                        actionIntent: isHome ? nil : "autoriser décaler déjeuner camille"
                    )),
                    .timeSlotPicker(id: "slots_transit", TimeSlotPickerData(
                        dateLabel: isHome ? "DÉPARTS PROCHAINS" : "AUJOURD'HUI • LIGNE 14",
                        selectedSlotId: "slot_1308",
                        slots: [
                            TimeSlotItem(id: "slot_1302", timeLabel: "12:24", marginLabel: "+2m juste", conflict: true, recommended: false),
                            TimeSlotItem(id: "slot_1308", timeLabel: "12:29", marginLabel: "+8m serein", conflict: false, recommended: true),
                            TimeSlotItem(id: "slot_1316", timeLabel: "12:35", marginLabel: "+14m large", conflict: false, recommended: false)
                        ]
                    )),
                    .verifiedPayTrigger(id: "pay_navigo", makePayTrigger(
                        challengeId: "chg_navigo_\(cardId)",
                        merchantId: "mch_idfm_navigo",
                        merchantName: "IDF Mobilités — Ticket t+",
                        amountMinor: 215,
                        currency: "EUR",
                        rail: "ApplePay"
                    ))
                ],
                latencyMs: 15
            )
        }

        // 8. Price comparator / Vision
        if lower.contains("prix") || lower.contains("sony") || lower.contains("compar") || lower.contains("casque") {
            return try await dispatchVisionCapture(ocrHint: query)
        }

        // 9. Spotify / Music card
        if lower.contains("spotify") || lower.contains("musique") || lower.contains("focus") {
            return EphemeralCard(
                cardId: cardId,
                title: "Ambiance Focus",
                subtitle: "Spotify & Musique • Session 15 min",
                sourceServiceId: "service.spotify",
                tone: .finance,
                nodes: [
                    .headerStat(id: "stat_music", HeaderStatData(
                        title: "PLAYLIST ACTIVE",
                        value: "Deep Focus",
                        unit: "68 BPM • Instrumental",
                        deltaBadge: "PRÊT",
                        tone: .finance
                    )),
                    .filteredList(id: "list_tracks", FilteredListData(
                        heading: "SÉLECTION RECOMMANDÉE",
                        filterTags: ["Calme", "Piano", "Lo-Fi"],
                        items: [
                            FilteredListItem(id: "m1", title: "Tokyo Rain Acoustics", subtitle: "Nils Frahm & Ambient", priceLabel: "42 min", tags: ["Calme", "Piano"], compatible: true),
                            FilteredListItem(id: "m2", title: "Marais Morning Lo-Fi", subtitle: "Sélection sans paroles", priceLabel: "55 min", tags: ["Lo-Fi", "Calme"], compatible: true)
                        ]
                    ))
                ],
                latencyMs: 11
            )
        }

        // Default: Marais Quick Lunch (`0x01`, `0x02`, `0x03`, `0x06`)
        return EphemeralCard(
            cardId: cardId,
            title: "Déjeuner dans le Marais",
            subtitle: "3 adresses vérifiées • Sous 16 €",
            sourceServiceId: "service.bistro",
            tone: .action,
            nodes: [
                .headerStat(id: "stat_budget", HeaderStatData(
                    title: "BUDGET DÉJEUNER",
                    value: "16,00 €",
                    unit: "≤ 8 min à pied",
                    deltaBadge: "DANS LE BUDGET",
                    tone: .finance
                )),
                .spatialMiniMap(id: "map_marais", SpatialMiniMapData(
                    centerLat: 48.8575,
                    centerLng: 2.3584,
                    zoom: 15.5,
                    routeLabel: "4 min à pied • Rue des Écouffes",
                    markers: [
                        SpatialMapMarker(id: "miznon", label: "Miznon Marais", lat: 48.8576, lng: 2.3589, etaMin: 4, priceLabel: "14,00 €", highlight: true),
                        SpatialMapMarker(id: "soba", label: "L'Atelier Soba", lat: 48.8592, lng: 2.3556, etaMin: 6, priceLabel: "15,00 €", highlight: false),
                        SpatialMapMarker(id: "belair", label: "Bistro Bel Air", lat: 48.8559, lng: 2.3612, etaMin: 8, priceLabel: "16,00 €", highlight: false)
                    ]
                )),
                .optionSelector(id: "opt_lunch", OptionSelectorData(
                    prompt: "CHOISIR UNE ADRESSE",
                    selectedId: "miznon",
                    options: [
                        SelectableOption(id: "miznon", title: "Miznon Marais", subtitle: "Pita chou-fleur rôti • Végétarien", badge: "4 MIN", metric: "Sans attente", priceMinor: 1400, currency: "EUR"),
                        SelectableOption(id: "soba", title: "L'Atelier Soba", subtitle: "Soba au sarrasin • Sans gluten", badge: "6 MIN", metric: "2 places", priceMinor: 1500, currency: "EUR"),
                        SelectableOption(id: "belair", title: "Bistro Bel Air", subtitle: "Plat du jour • Service rapide", badge: "8 MIN", metric: "Terrasse", priceMinor: 1600, currency: "EUR")
                    ]
                )),
                .verifiedPayTrigger(id: "pay_lunch", makePayTrigger(
                    challengeId: "chg_lunch_\(cardId)",
                    merchantId: "mch_miznon",
                    merchantName: "Miznon Marais",
                    amountMinor: 1400,
                    currency: "EUR",
                    rail: "ApplePay"
                ))
            ],
            latencyMs: 14
        )
    }

    public func dispatchVisionCapture(ocrHint: String) async throws -> EphemeralCard {
        let lower = ocrHint.lowercased()
        let cardId = nextCardId
        nextCardId += 1

        if lower.contains("addition") || lower.contains("facture") || lower.contains("84") {
            return try await dispatchTelegraphicIntent(query: "partager addition 84€", activeCardId: nil)
        }

        if lower.contains("japonais") || lower.contains("ramen") || lower.contains("¥") || lower.contains("tokyo") {
            return EphemeralCard(
                cardId: cardId,
                title: "Traduction & Prix • Menu Tokyo",
                subtitle: "L'Œil • Conversion instantanée en €",
                sourceServiceId: "service.vision",
                tone: .alert,
                nodes: [
                    .headerStat(id: "stat_jp", HeaderStatData(
                        title: "PLAT DÉTECTÉ",
                        value: "7,88 €",
                        unit: "1 280 ¥ • Taux réel",
                        deltaBadge: "SANS ARACHIDES",
                        tone: .finance
                    )),
                    .filteredList(id: "list_menu", FilteredListData(
                        heading: "PLATS TRADUITS DU MENU",
                        filterTags: ["Végétarien", "Sans porc", "Populaire"],
                        items: [
                            FilteredListItem(id: "jp1", title: "Ramen Yuzu Shio", subtitle: "Bouillon clair agrumes & légumes", priceLabel: "7,88 €", tags: ["Végétarien", "Sans porc", "Populaire"], compatible: true),
                            FilteredListItem(id: "jp2", title: "Gyoza aux légumes grillés", subtitle: "6 pièces • Sauce soja douce", priceLabel: "3,95 €", tags: ["Végétarien", "Sans porc"], compatible: true),
                            FilteredListItem(id: "jp3", title: "Tonkotsu Classique", subtitle: "Bouillon de porc mijoté 18h", priceLabel: "8,50 €", tags: ["Populaire"], compatible: false)
                        ]
                    ))
                ],
                latencyMs: 22
            )
        }

        if lower.contains("concert") || lower.contains("philharmonie") || lower.contains("affiche") {
            return EphemeralCard(
                cardId: cardId,
                title: "Philharmonie de Paris",
                subtitle: "Affiche reconnue • Vendredi 20h30",
                sourceServiceId: "service.vision",
                tone: .action,
                nodes: [
                    .headerStat(id: "stat_evt", HeaderStatData(
                        title: "SOIRÉE SYMPHONIQUE",
                        value: "38,00 €",
                        unit: "Catégorie 2 • Disponible",
                        deltaBadge: "AGENDA LIBRE",
                        tone: .action
                    )),
                    .timeSlotPicker(id: "slot_evt", TimeSlotPickerData(
                        dateLabel: "SÉANCES DISPONIBLES",
                        selectedSlotId: "ev1",
                        slots: [
                            TimeSlotItem(id: "ev1", timeLabel: "Ven. 20:30", marginLabel: "Libre", conflict: false, recommended: true),
                            TimeSlotItem(id: "ev2", timeLabel: "Sam. 19:00", marginLabel: "Libre", conflict: false, recommended: false)
                        ]
                    )),
                    .verifiedPayTrigger(id: "pay_evt", makePayTrigger(
                        challengeId: "chg_evt_\(cardId)",
                        merchantId: "mch_philharmonie",
                        merchantName: "Philharmonie de Paris",
                        amountMinor: 3800,
                        currency: "EUR",
                        rail: "ApplePay"
                    ))
                ],
                latencyMs: 19
            )
        }

        return EphemeralCard(
            cardId: cardId,
            title: "Comparateur L'Œil",
            subtitle: "Prix vérifié chez 3 marchands",
            sourceServiceId: "service.price",
            tone: .finance,
            nodes: [
                .priceComparator(id: "cmp_sony", PriceComparatorData(
                    productName: "Sony WH-1000XM5",
                    storePriceMinor: 34900,
                    bestOnlineMinor: 28900,
                    currency: "EUR",
                    merchantOnline: "Boulanger Direct",
                    priceHistory: [
                        PriceHistoryPoint(dateLabel: "Juil", priceMinor: 35900),
                        PriceHistoryPoint(dateLabel: "Août", priceMinor: 34900),
                        PriceHistoryPoint(dateLabel: "Sept", priceMinor: 32900),
                        PriceHistoryPoint(dateLabel: "Oct", priceMinor: 31900),
                        PriceHistoryPoint(dateLabel: "Nov", priceMinor: 29900),
                        PriceHistoryPoint(dateLabel: "Déc", priceMinor: 28900)
                    ],
                    singleUseCardReady: true
                )),
                .filteredList(id: "list_offers", FilteredListData(
                    heading: "OFFRES VÉRIFIÉES",
                    filterTags: ["En stock", "Retrait 1h", "Carte 1x"],
                    items: [
                        FilteredListItem(id: "o1", title: "Boulanger Opéra", subtitle: "Retrait 1h • Carte à usage unique prête", priceLabel: "289,00 €", tags: ["En stock", "Retrait 1h", "Carte 1x"], compatible: true),
                        FilteredListItem(id: "o2", title: "Darty République", subtitle: "Disponible aujourd'hui", priceLabel: "299,00 €", tags: ["En stock"], compatible: true),
                        FilteredListItem(id: "o3", title: "Étiquette scannée", subtitle: ocrHint, priceLabel: "349,00 €", tags: ["Prix élevé"], compatible: false)
                    ]
                )),
                .verifiedPayTrigger(id: "pay_oracle", makePayTrigger(
                    challengeId: "chg_oracle_\(cardId)",
                    merchantId: "mch_boulanger_opera",
                    merchantName: "Boulanger Direct (Carte 1x)",
                    amountMinor: 28900,
                    currency: "EUR",
                    rail: "VirtualCard"
                ))
            ],
            latencyMs: 24
        )
    }

    public func dispatchVoiceMutation(transcript: String, targetCardId: UInt64?) async throws -> EphemeralCard {
        if let targetId = targetCardId, var split = splitStore[targetId] {
            let equal = split.totalMinor / Int64(max(1, split.participants.count))
            let remainder = split.totalMinor - (equal * Int64(split.participants.count))
            for idx in split.participants.indices {
                split.participants[idx].shareMinor = equal + (idx == 0 ? remainder : 0)
                split.participants[idx].locked = false
            }
            splitStore[targetId] = split
            return EphemeralCard(
                cardId: targetId,
                title: "Partage d'addition mis à jour",
                subtitle: "Commande vocale : « \(transcript) »",
                sourceServiceId: "service.bistro",
                tone: .finance,
                nodes: [
                    .alertBanner(id: "voice_ok", AlertBannerData(
                        tone: .finance,
                        title: "Répartition ajustée par la voix",
                        message: "\(LiquidCurrency.format(minor: split.totalMinor, currency: split.currency)) répartis équitablement entre \(split.participants.count) convives.",
                        actionLabel: nil,
                        actionIntent: nil
                    )),
                    .splitAllocator(id: "split_main", split),
                    .verifiedPayTrigger(id: "pay_split", makePayTrigger(
                        challengeId: "chg_split_v_\(targetId)",
                        merchantId: "mch_miznon_marais",
                        merchantName: "Miznon Marais (Votre part)",
                        amountMinor: split.participants.first?.shareMinor ?? equal,
                        currency: split.currency,
                        rail: "ApplePay"
                    ))
                ],
                latencyMs: 14
            )
        }
        return try await dispatchTelegraphicIntent(query: transcript, activeCardId: targetCardId)
    }

    public func dispatchLcbpFrame(_ frame: LcbpFrameEnvelope) async throws -> EphemeralCard? {
        switch frame.opCode {
        case .cardInit, .componentPatch:
            let query = String(data: frame.payload, encoding: .utf8) ?? "déjeuner marais"
            return try await dispatchTelegraphicIntent(query: query, activeCardId: frame.cardId)
        case .txChallenge:
            return EphemeralCard(
                cardId: frame.cardId,
                title: "Confirmation de paiement",
                subtitle: "Demande vérifiée prête à signer",
                sourceServiceId: "service.pay",
                tone: .finance,
                nodes: [
                    .verifiedPayTrigger(id: "pay_frame", makePayTrigger(
                        challengeId: "chg_frame_\(frame.cardId)",
                        merchantId: "mch_verified",
                        merchantName: "Marchand vérifié",
                        amountMinor: 1400,
                        currency: "EUR",
                        rail: "ApplePay"
                    ))
                ],
                latencyMs: 9
            )
        case .actionBind, .cardClose:
            return nil
        }
    }

    public func updateSubscriptionStatus(subscriptionId: String, status: VirtualCardStatus) async throws -> SubscriptionRecord {
        guard let idx = vault.subscriptions.firstIndex(where: { $0.id == subscriptionId }) else {
            throw NSError(domain: "LiquidCoreBridge", code: 404, userInfo: [NSLocalizedDescriptionKey: "Abonnement introuvable"])
        }
        vault.subscriptions[idx].status = status
        return vault.subscriptions[idx]
    }

    public func toggleProjectCompletion(projectId: String) async throws -> ExecutionProjectItem {
        guard let idx = projects.firstIndex(where: { $0.id == projectId }) else {
            throw NSError(domain: "LiquidCoreBridge", code: 404, userInfo: [NSLocalizedDescriptionKey: "Projet introuvable"])
        }
        projects[idx].completed.toggle()
        projects[idx].progressPct = projects[idx].completed ? 100 : min(85, max(25, projects[idx].progressPct))
        return projects[idx]
    }

    public func addExecutionProject(title: String, category: String, nextAction: String, dueHint: String) async throws -> ExecutionProjectItem {
        let item = ExecutionProjectItem(
            id: "prj_\(UUID().uuidString.prefix(6).lowercased())",
            title: title,
            category: category,
            progressPct: 10,
            nextMicroAction: nextAction,
            dueHint: dueHint.isEmpty ? "Cette semaine" : dueHint,
            completed: false
        )
        projects.insert(item, at: 0)
        return item
    }

    public func addTimelineEvent(timeLabel: String, title: String, location: String) async throws -> TimelineEventItem {
        let item = TimelineEventItem(
            id: "evt_\(UUID().uuidString.prefix(6).lowercased())",
            timeLabel: timeLabel,
            title: title,
            location: location.isEmpty ? "Paris" : location,
            transitMarginMin: 12,
            status: .action,
            correctiveAction: nil
        )
        timeline.events.append(item)
        return item
    }

    public func rebalanceSplit(cardId: UInt64, participantId: String, newShareMinor: Int64) async throws -> SplitAllocatorData {
        guard var split = splitStore[cardId],
              let targetIdx = split.participants.firstIndex(where: { $0.id == participantId }) else {
            throw NSError(domain: "LiquidCoreBridge", code: 404, userInfo: [NSLocalizedDescriptionKey: "Répartition introuvable"])
        }

        let clampedTarget = min(max(0, newShareMinor), split.totalMinor)
        split.participants[targetIdx].shareMinor = clampedTarget
        split.participants[targetIdx].locked = true

        let otherIndices = split.participants.indices.filter { $0 != targetIdx }
        let remaining = split.totalMinor - clampedTarget
        if !otherIndices.isEmpty {
            let base = remaining / Int64(otherIndices.count)
            let rem = remaining - (base * Int64(otherIndices.count))
            for (offset, idx) in otherIndices.enumerated() {
                split.participants[idx].shareMinor = base + (offset == 0 ? rem : 0)
            }
        }
        splitStore[cardId] = split
        return split
    }

    public func createP2pPaymentCard(recipientName: String, amountMinor: Int64, memo: String) async throws -> EphemeralCard {
        let cardId = nextCardId
        nextCardId += 1
        let cleanMemo = memo.trimmingCharacters(in: .whitespacesAndNewlines)
        return EphemeralCard(
            cardId: cardId,
            title: "Virement vers \(recipientName)",
            subtitle: cleanMemo.isEmpty ? "Transfert instantané sans frais" : cleanMemo,
            sourceServiceId: "service.p2p",
            tone: .finance,
            nodes: [
                .headerStat(id: "stat_p2p", HeaderStatData(
                    title: "ENVOI INSTANTANÉ",
                    value: LiquidCurrency.format(minor: amountMinor, currency: "EUR"),
                    unit: "vers \(recipientName)",
                    deltaBadge: "0 € FRAIS",
                    tone: .finance
                )),
                .verifiedPayTrigger(id: "pay_p2p", makePayTrigger(
                    challengeId: "chg_p2p_\(cardId)",
                    merchantId: "p2p_\(recipientName.lowercased())",
                    merchantName: recipientName,
                    amountMinor: amountMinor,
                    currency: "EUR",
                    rail: "ApplePay"
                ))
            ],
            latencyMs: 8
        )
    }

    public func submitSignedPayment(
        challenge: VerifiedPayTriggerData,
        devicePublicKeyHex: String,
        signatureHex: String,
        idempotencyKey: String
    ) async throws -> PaymentSettlementReceipt {
        if let existing = settledIdempotency[idempotencyKey] {
            return existing
        }
        guard !devicePublicKeyHex.isEmpty, signatureHex.count >= 64 else {
            throw NSError(domain: "LiquidCoreBridge", code: 401, userInfo: [NSLocalizedDescriptionKey: "Signature biométrique invalide"])
        }
        let receipt = PaymentSettlementReceipt(
            receiptId: "rcpt_\(UUID().uuidString.prefix(8).lowercased())",
            challengeId: challenge.challengeId,
            merchantName: challenge.merchantName,
            amountMinor: challenge.amountMinor,
            currency: challenge.currency,
            settledAtEpoch: Int64(Date().timeIntervalSince1970),
            signaturePreviewHex: String(signatureHex.prefix(16)),
            rail: challenge.rail
        )
        vault.checkingBalanceMinor = max(0, vault.checkingBalanceMinor - challenge.amountMinor)
        settledIdempotency[idempotencyKey] = receipt
        return receipt
    }

    private func makePayTrigger(
        challengeId: String,
        merchantId: String,
        merchantName: String,
        amountMinor: Int64,
        currency: String,
        rail: String
    ) -> VerifiedPayTriggerData {
        let nonceBytes = (0..<16).map { _ in UInt8.random(in: 0...255) }
        let nonceHex = nonceBytes.map { String(format: "%02x", $0) }.joined()
        return VerifiedPayTriggerData(
            challengeId: challengeId,
            merchantId: merchantId,
            merchantName: merchantName,
            amountMinor: amountMinor,
            currency: currency,
            nonceHex: nonceHex,
            expiresAtEpoch: Int64(Date().timeIntervalSince1970) + 180,
            serverAttestationHex: "srv_att_7f91c20e4a88b1d5",
            holdDurationMs: 800,
            rail: rail
        )
    }

    // MARK: - Default French Consumer Seed Data

    public static func defaultVaultState() -> VaultDeckState {
        VaultDeckState(
            checkingBalanceMinor: 184_250,
            reservedBudgetMinor: 55_810,
            monthlyBudgetMinor: 150_000,
            currency: "EUR",
            subscriptions: [
                SubscriptionRecord(id: "sub_netflix", merchantId: "mch_netflix", merchantName: "Netflix Standard", category: "Streaming", amountMinor: 1349, currency: "EUR", renewalDate: "04 janv.", virtualCardLast4: "4829", status: .active),
                SubscriptionRecord(id: "sub_spotify", merchantId: "mch_spotify", merchantName: "Spotify Duo", category: "Audio", amountMinor: 1499, currency: "EUR", renewalDate: "09 janv.", virtualCardLast4: "7190", status: .capped(limitMinor: 1500)),
                SubscriptionRecord(id: "sub_navigo", merchantId: "mch_idfm", merchantName: "Navigo Liberté+", category: "Mobilité", amountMinor: 8640, currency: "EUR", renewalDate: "01 janv.", virtualCardLast4: "2041", status: .active),
                SubscriptionRecord(id: "sub_icloud", merchantId: "mch_icloud", merchantName: "iCloud+ 200 Go", category: "Stockage", amountMinor: 299, currency: "EUR", renewalDate: "14 janv.", virtualCardLast4: "9304", status: .frozen)
            ],
            recentTransactions: [
                RecentTransaction(id: "tx_01", merchantName: "Boulangerie Poilâne", amountMinor: 680, currency: "EUR", timestampLabel: "Aujourd'hui • 08:42", category: "Quotidien", location: "Rue du Cherche-Midi, Paris", paymentMethod: "Apple Pay • Face ID"),
                RecentTransaction(id: "tx_02", merchantName: "Café Kitsuné Marais", amountMinor: 550, currency: "EUR", timestampLabel: "Hier • 16:15", category: "Restauration", location: "Rue des Archives, Paris", paymentMethod: "Carte Titane ••7741"),
                RecentTransaction(id: "tx_03", merchantName: "IDF Mobilités", amountMinor: 430, currency: "EUR", timestampLabel: "23 déc. • 19:08", category: "Transports", location: "Station Saint-Paul, Paris", paymentMethod: "Apple Pay • Express"),
                RecentTransaction(id: "tx_04", merchantName: "Librairie OFR", amountMinor: 2450, currency: "EUR", timestampLabel: "22 déc. • 14:20", category: "Boutique", location: "Rue Dupetit-Thouars, Paris", paymentMethod: "Carte Titane ••7741")
            ],
            activeSingleUseCardMask: "4532 •••• •••• 7741",
            primaryCardFrozen: false,
            cardHolderName: "ALEX MOREAU"
        )
    }

    public static func defaultQuickPayContacts() -> [QuickPayContact] {
        [
            QuickPayContact(id: "c_camille", name: "Camille", initials: "CL", handle: "@camille.l", tone: .action),
            QuickPayContact(id: "c_leo", name: "Léo", initials: "LM", handle: "@leo.m", tone: .finance),
            QuickPayContact(id: "c_sofia", name: "Sofia", initials: "SB", handle: "@sofia.b", tone: .alert),
            QuickPayContact(id: "c_youssef", name: "Youssef", initials: "YK", handle: "@youssef.k", tone: .action)
        ]
    }

    public static func defaultTimelineState() -> LivingTimelineState {
        LivingTimelineState(
            currentTimeLabel: "12:14",
            weatherStripSummary: "Éclaircies • Averses à 17h",
            weatherTempC: 14,
            weatherIcon: "cloud.sun.fill",
            activeDelaySummary: "RER A ralenti (+12 min entre Châtelet et Nation) — marge recalculée automatiquement.",
            dynamicMarginMinutes: 4,
            sentMessagePreview: nil,
            events: [
                TimelineEventItem(
                    id: "evt_morning",
                    timeLabel: "09:30",
                    title: "Point café & priorités du matin",
                    location: "Atelier République • Paris 11e",
                    transitMarginMin: 15,
                    status: .finance,
                    correctiveAction: nil,
                    isCompleted: true
                ),
                TimelineEventItem(
                    id: "evt_lunch",
                    timeLabel: "12:45",
                    title: "Déjeuner avec Camille",
                    location: "Bistro des Archives • Marais",
                    transitMarginMin: 4,
                    status: .alert,
                    correctiveAction: "Prévenir Camille"
                ),
                TimelineEventItem(
                    id: "evt_review",
                    timeLabel: "15:00",
                    title: "Présentation maquette — Studio Design",
                    location: "Studio Rue de Turenne",
                    transitMarginMin: 18,
                    status: .action,
                    correctiveAction: nil
                ),
                TimelineEventItem(
                    id: "evt_train",
                    timeLabel: "18:05",
                    title: "TGV INOUI 6625 → Lyon",
                    location: "Paris Gare de Lyon • Hall 2",
                    transitMarginMin: 22,
                    status: .action,
                    correctiveAction: "Itinéraire Ligne 14"
                )
            ]
        )
    }

    public static func defaultExecutionProjects() -> [ExecutionProjectItem] {
        [
            ExecutionProjectItem(
                id: "prj_tokyo",
                title: "Voyage à Tokyo",
                category: "Voyage",
                progressPct: 45,
                nextMicroAction: "Réserver le JR Pass 7 jours (284 €)",
                dueHint: "Avril",
                completed: false
            ),
            ExecutionProjectItem(
                id: "prj_studio",
                title: "Studio Design",
                category: "Travail",
                progressPct: 72,
                nextMicroAction: "Valider la maquette finale avec Camille",
                dueHint: "Dans 3 jours",
                completed: false
            ),
            ExecutionProjectItem(
                id: "prj_marathon",
                title: "Semi-Marathon",
                category: "Sport",
                progressPct: 60,
                nextMicroAction: "Sortie tempo 8 km le long du Canal Saint-Martin",
                dueHint: "Jeu. • 07:30",
                completed: false
            ),
            ExecutionProjectItem(
                id: "prj_passport",
                title: "Passeport",
                category: "Démarches",
                progressPct: 85,
                nextMicroAction: "Récupérer le nouveau titre en mairie du 4e",
                dueHint: "Vendredi",
                completed: false
            )
        ]
    }

    public static func defaultSpatialPins() -> [SpatialServicePin] {
        [
            SpatialServicePin(
                id: "pin_miznon",
                serviceId: "bistro_express",
                name: "Miznon Marais",
                category: "Manger",
                address: "22 Rue des Écouffes, Paris 4e",
                lat: 48.8576,
                lng: 2.3589,
                etaMinutes: 4,
                priceHint: "14,00 €",
                highlight: true,
                launchIntent: "déjeuner marais < 16€",
                mapX: 0.64,
                mapY: 0.34
            ),
            SpatialServicePin(
                id: "pin_kitsune",
                serviceId: "cafe_marais",
                name: "Café Kitsuné",
                category: "Manger",
                address: "30 Rue du Vertbois, Paris 3e",
                lat: 48.8650,
                lng: 2.3592,
                etaMinutes: 5,
                priceHint: "5,50 €",
                highlight: false,
                launchIntent: "déjeuner marais",
                mapX: 0.32,
                mapY: 0.28
            ),
            SpatialServicePin(
                id: "pin_saintpaul",
                serviceId: "transit_live",
                name: "Métro Saint-Paul (L1)",
                category: "Transports",
                address: "Rue de Rivoli, Paris 4e",
                lat: 48.8551,
                lng: 2.3608,
                etaMinutes: 3,
                priceHint: "2,15 €",
                highlight: false,
                launchIntent: "rer trajet ticket",
                mapX: 0.72,
                mapY: 0.72
            ),
            SpatialServicePin(
                id: "pin_boulanger",
                serviceId: "price_oracle",
                name: "Concept Store Merci",
                category: "Boutiques",
                address: "111 Bd Beaumarchais, Paris 3e",
                lat: 48.8608,
                lng: 2.3669,
                etaMinutes: 7,
                priceHint: "289,00 €",
                highlight: false,
                launchIntent: "comparer prix sony xm5",
                mapX: 0.26,
                mapY: 0.66
            )
        ]
    }

    public static func defaultTransitNearby() -> [TransitNearbyItem] {
        [
            TransitNearbyItem(id: "tr_l1", line: "M1", station: "Saint-Paul • Dir. La Défense", etaMinutes: 2, statusLabel: "Trafic fluide", tone: .finance),
            TransitNearbyItem(id: "tr_l14", line: "M14", station: "Châtelet • Dir. Olympiades", etaMinutes: 4, statusLabel: "Recommandé", tone: .action),
            TransitNearbyItem(id: "tr_rera", line: "RER A", station: "Châtelet – Les Halles", etaMinutes: 14, statusLabel: "Retard +12 min", tone: .alert)
        ]
    }

    public static func defaultProactivePulses() -> [ProactivePulse] {
        [
            ProactivePulse(
                id: "pulse_rain",
                title: "Averses prévues à 17h sur Le Marais",
                summary: "75 % de risque de pluie avant votre départ pour Gare de Lyon. Consultez la courbe horaire.",
                suggestedActionLabel: "Voir la météo",
                sourceApp: "Météo Mondiale",
                domain: .proactive,
                riskLevel: "low",
                reversible: true,
                dataAccessed: ["Position approximative (Paris 4e)", "Agenda de l'après-midi"],
                actionCommand: "météo paris",
                reasoning: "Une pluie modérée coïncide avec votre trajet vers Gare de Lyon à 17h30.",
                impactSummary: "Ouvre la carte météo détaillée sans modifier vos données.",
                priority: 1
            ),
            ProactivePulse(
                id: "pulse_rer",
                title: "RER A +12 min — prévenir Camille ?",
                summary: "Votre marge pour le déjeuner de 12h45 tombe à 4 min. Un message est prêt à partir.",
                suggestedActionLabel: "Vérifier & valider",
                sourceApp: "Google Calendar & Gmail",
                domain: .messages,
                riskLevel: "moderate",
                reversible: true,
                dataAccessed: ["Événement 12h45", "Trafic RER A", "Contact Camille"],
                actionCommand: "autoriser décaler déjeuner camille",
                reasoning: "L'incident à Châtelet risque de vous faire arriver à 12h55 au Bistro des Archives.",
                impactSummary: "Demande votre confirmation explicite avant d'envoyer le message.",
                priority: 2
            ),
            ProactivePulse(
                id: "pulse_tokyo",
                title: "Baisse de prix vols Paris → Tokyo",
                summary: "Japan Airlines passe à 890 € A/R direct pour avril (−110 € sur 30 jours).",
                suggestedActionLabel: "Comparer les vols",
                sourceApp: "Vols & Voyages",
                domain: .appsMcp,
                riskLevel: "low",
                reversible: true,
                dataAccessed: ["Projet Voyage à Tokyo (Avril)"],
                actionCommand: "vols paris tokyo",
                reasoning: "Correspond à votre projet actif « Voyage à Tokyo » prévu en avril.",
                impactSummary: "Affiche le comparatif en lecture seule, aucun achat déclenché.",
                priority: 3
            )
        ]
    }

    public static func defaultProactiveRoutines() -> [ProactiveRoutine] {
        [
            ProactiveRoutine(
                id: "rt_morning",
                title: "Briefing transport & météo",
                scheduleHint: "Lun.–Ven. • 08:00",
                description: "Vérifie le trafic RER/Métro et la pluie avant votre premier rendez-vous.",
                domain: .agenda,
                enabled: true
            ),
            ProactiveRoutine(
                id: "rt_subguard",
                title: "Veille hausses d'abonnements",
                scheduleHint: "Continu",
                description: "Alerte immédiatement si un abonnement tente de dépasser son plafond mensuel.",
                domain: .finances,
                enabled: true
            ),
            ProactiveRoutine(
                id: "rt_tokyo",
                title: "Suivi tarifs Voyage à Tokyo",
                scheduleHint: "Quotidien • 12:00",
                description: "Signale les baisses sur les vols directs vers Haneda et le taux EUR/JPY.",
                domain: .appsMcp,
                enabled: true
            )
        ]
    }

    public static func defaultPendingPermissions() -> [PermissionRequest] {
        [
            PermissionRequest(
                id: "perm_camille_1",
                domain: .agenda,
                appName: "Google Calendar & Gmail",
                actionTitle: "Décaler le déjeuner de 15 min avec Camille",
                reasoning: "Le RER A affiche +12 min de retard à Châtelet.",
                impactSummary: "Propose 13h00 au lieu de 12h45 et notifie Camille.",
                riskLevel: "low",
                reversible: true,
                dataAccessed: ["Agenda du jour", "Trafic RER A"],
                status: "pending",
                actionCommand: "rer trajet ligne 14"
            )
        ]
    }

    public static func defaultAuditLog() -> [AuditLogEntry] {
        [
            AuditLogEntry(
                id: "aud_1",
                timestampLabel: "12:10",
                domain: .proactive,
                appName: "Météo Mondiale",
                actionTitle: "Alerte pluie 17h préparée",
                actionCommand: "météo paris",
                autonomyLevel: .autoSafe,
                outcome: "Suggestion affichée",
                canUndo: true,
                rolledBack: false
            ),
            AuditLogEntry(
                id: "aud_2",
                timestampLabel: "09:15",
                domain: .finances,
                appName: "Bouclier Abonnements",
                actionTitle: "Plafond Spotify Duo vérifié (15,00 €)",
                actionCommand: "check spotify cap",
                autonomyLevel: .askEveryTime,
                outcome: "Conforme",
                canUndo: false,
                rolledBack: false
            )
        ]
    }

    public static func defaultConnectedApps() -> [McpAppServer] {
        [
            McpAppServer(
                id: "app_google",
                name: "Google Calendar & Gmail",
                category: "Productivité",
                description: "Agenda synchronisé, créneaux libres et brouillons de messages.",
                endpointUrl: "https://connect.qelya.app/google",
                connected: true,
                builtin: true,
                iconName: "envelope.badge.fill",
                accentTone: .action,
                scopes: ["Agenda (lecture)", "Brouillons"],
                tools: [
                    McpToolSpec(name: "créneaux_libres", description: "Lire les disponibilités du jour"),
                    McpToolSpec(name: "préparer_message", description: "Préparer un message à valider", isWrite: true)
                ],
                sampleIntent: "autoriser décaler déjeuner camille",
                callCount: 12
            ),
            McpAppServer(
                id: "app_weather",
                name: "Météo Mondiale",
                category: "Météo",
                description: "Prévisions heure par heure, radar de pluie et conseils tenues.",
                endpointUrl: "https://connect.qelya.app/weather",
                connected: true,
                builtin: true,
                iconName: "cloud.sun.rain.fill",
                accentTone: .alert,
                scopes: ["Ville actuelle"],
                tools: [
                    McpToolSpec(name: "prévisions_5j", description: "Températures horaires et 5 jours")
                ],
                sampleIntent: "météo paris",
                callCount: 24
            ),
            McpAppServer(
                id: "app_knowledge",
                name: "Encyclopédie & Savoir",
                category: "Recherche",
                description: "Fiches éditoriales vérifiées, faits clés et quiz culturels.",
                endpointUrl: "https://connect.qelya.app/knowledge",
                connected: true,
                builtin: true,
                iconName: "book.closed.fill",
                accentTone: .action,
                scopes: ["Lecture publique"],
                tools: [
                    McpToolSpec(name: "fiche_savoir", description: "Synthèse structurée avec sources"),
                    McpToolSpec(name: "quiz_express", description: "Générer un quiz interactif")
                ],
                sampleIntent: "savoir tokyo",
                callCount: 9
            ),
            McpAppServer(
                id: "app_flights",
                name: "Vols & Voyages",
                category: "Voyage",
                description: "Suivi tarifaire des vols directs, trains et hôtels sélectionnés.",
                endpointUrl: "https://connect.qelya.app/travel",
                connected: true,
                builtin: true,
                iconName: "airplane",
                accentTone: .action,
                scopes: ["Projets de voyage"],
                tools: [
                    McpToolSpec(name: "comparer_vols", description: "Tableau des meilleurs tarifs directs")
                ],
                sampleIntent: "vols paris tokyo",
                callCount: 7
            ),
            McpAppServer(
                id: "app_finance",
                name: "Finances & Change",
                category: "Finances",
                description: "Taux de change interbancaires en direct et simulateurs de prêt.",
                endpointUrl: "https://connect.qelya.app/finance",
                connected: true,
                builtin: true,
                iconName: "eurosign.arrow.circlepath",
                accentTone: .finance,
                scopes: ["Taux en direct"],
                tools: [
                    McpToolSpec(name: "convertir_devises", description: "Conversion sans frais cachés"),
                    McpToolSpec(name: "simuler_prêt", description: "Calculateur interactif de mensualités")
                ],
                sampleIntent: "simulateur prêt immobilier",
                callCount: 15
            ),
            McpAppServer(
                id: "app_spotify",
                name: "Spotify & Musique",
                category: "Musique",
                description: "Playlists Focus 15 min et ambiance adaptée à votre rythme.",
                endpointUrl: "https://connect.qelya.app/spotify",
                connected: false,
                builtin: true,
                iconName: "music.note.list",
                accentTone: .finance,
                scopes: ["Playlists", "Lecture"],
                tools: [
                    McpToolSpec(name: "playlist_focus", description: "Lancer une ambiance instrumentale")
                ],
                sampleIntent: "spotify focus",
                callCount: 3
            )
        ]
    }

    public static func defaultUserProfile() -> AuthUserProfile {
        AuthUserProfile(
            userId: "usr_alex_moreau",
            email: "alex@qelya.app",
            displayName: "Alex Moreau",
            region: .europeParis,
            locale: "fr-FR",
            currency: "EUR",
            planLabel: "Qelya Pro"
        )
    }

    public static func defaultPasskeys() -> [PasskeyRecord] {
        [
            PasskeyRecord(id: "pk_iphone", deviceName: "iPhone 16 Pro (Face ID)", createdLabel: "12 nov. 2026", lastUsedLabel: "Aujourd'hui • 08:30"),
            PasskeyRecord(id: "pk_macbook", deviceName: "MacBook Air M3 (Touch ID)", createdLabel: "03 déc. 2026", lastUsedLabel: "Hier • 21:14")
        ]
    }

    public static func defaultSessions() -> [SessionRecord] {
        [
            SessionRecord(id: "sess_ios", deviceLabel: "iPhone 16 Pro • iOS", authMethod: "Passkey Face ID", regionLabel: "Europe · Paris", lastSeenLabel: "Actif maintenant", isCurrent: true),
            SessionRecord(id: "sess_web", deviceLabel: "Safari • macOS", authMethod: "Passkey Touch ID", regionLabel: "Europe · Paris", lastSeenLabel: "Il y a 2 h", isCurrent: false)
        ]
    }

    public static func defaultNotes() -> [QelyaNote] {
        [
            QelyaNote(
                id: "note_tokyo_pass",
                text: "Ajouter la carte Suica dans Apple Cartes avant le vol Tokyo",
                done: false,
                pinned: true,
                createdAtLabel: "09:15",
                createdAtEpoch: Int64(Date().timeIntervalSince1970) - 7200
            ),
            QelyaNote(
                id: "note_coffee",
                text: "Acheter du café en grains chez Lomi (Marais)",
                done: false,
                pinned: false,
                createdAtLabel: "11:40",
                createdAtEpoch: Int64(Date().timeIntervalSince1970) - 3600
            ),
            QelyaNote(
                id: "note_passport",
                text: "Vérifier le créneau mairie du 4e pour le passeport",
                done: true,
                pinned: false,
                createdAtLabel: "Hier",
                createdAtEpoch: Int64(Date().timeIntervalSince1970) - 86400
            )
        ]
    }

    // MARK: - v0.7.0 Structured Content Builders (Translator, Travel Itinerary, Recipe)

    private static func parseTranslationRequest(query: String) -> (text: String, sourceLang: String, targetLang: String) {
        let lower = query.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "fr_FR"))
        let langPairs: [(tokens: [String], code: String)] = [
            (["en japonais", "japonais", "japanese"], "ja"),
            (["en espagnol", "espagnol", "spanish"], "es"),
            (["en allemand", "allemand", "german"], "de"),
            (["en italien", "italien", "italian"], "it"),
            (["en portugais", "portugais", "portuguese"], "pt"),
            (["en francais", "francais", "french"], "fr"),
            (["en anglais", "anglais", "english"], "en")
        ]

        var targetLang = "en"
        for pair in langPairs {
            if pair.tokens.contains(where: { lower.contains($0) }) {
                targetLang = pair.code
                break
            }
        }
        let sourceLang = targetLang == "fr" ? "en" : "fr"

        var cleaned = query
        let stripPatterns = [
            "traduis-moi", "traduis moi", "traduis", "traduire",
            "comment dit-on", "comment dit on", "translate",
            "en japonais", "en espagnol", "en allemand", "en italien",
            "en portugais", "en français", "en francais", "en anglais",
            "to japanese", "to spanish", "to french", "to english"
        ]
        for pattern in stripPatterns {
            cleaned = cleaned.replacingOccurrences(of: pattern, with: "", options: [.caseInsensitive, .diacriticInsensitive])
        }
        cleaned = cleaned
            .trimmingCharacters(in: CharacterSet(charactersIn: " :«»\"'?").union(.whitespacesAndNewlines))
        if cleaned.isEmpty {
            cleaned = "Bonjour, l'addition s'il vous plaît"
        }
        return (cleaned, sourceLang, targetLang)
    }

    private struct TravelPlanDraft {
        let destination: String
        let country: String
        let durationLabel: String
        let budgetHint: String
        let bestSeason: String
        let currencyHint: String
        let currencyCode: String
        let transitTip: String
        let tagline: String
        let overview: String
        let localTip: String
        let dayRows: [[String]]
    }

    private static func buildTravelItinerary(for query: String) -> TravelPlanDraft {
        let lower = query.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "fr_FR"))

        if lower.contains("kyoto") {
            return TravelPlanDraft(
                destination: "Kyoto",
                country: "Japon",
                durationLabel: "3 jours",
                budgetHint: "135 €/j",
                bestSeason: "AVRIL • SAKURA",
                currencyHint: "Yen (JPY)",
                currencyCode: "JPY",
                transitTip: "Bus & Métro IC",
                tagline: "Temples zen, ruelles de Gion et forêts de bambous",
                overview: "Un itinéraire fluide équilibrant sanctuaires emblématiques au lever du jour et quartiers artisanaux calmes l'après-midi.",
                localTip: "Commencez Fushimi Inari avant 7h30 pour profiter des torii dans le calme absolu.",
                dayRows: [
                    ["Jour 1", "Fushimi Inari tôt", "Kiyomizu-dera & Higashiyama", "Dîner à Pontocho"],
                    ["Jour 2", "Bambouseraie Arashiyama", "Pavillon d'Or & jardin Ryoan-ji", "Balade crépuscule Gion"],
                    ["Jour 3", "Chemin de la Philosophie", "Marché Nishiki & matcha Uji", "Shinkansen retour"]
                ]
            )
        }
        if lower.contains("rome") || lower.contains("roma") {
            return TravelPlanDraft(
                destination: "Rome",
                country: "Italie",
                durationLabel: "3 jours",
                budgetHint: "120 €/j",
                bestSeason: "PRINTEMPS",
                currencyHint: "Euro (EUR)",
                currencyCode: "USD",
                transitTip: "À pied + Métro A/B",
                tagline: "Rome antique, piazzas baroques et trattorias du Trastevere",
                overview: "Un week-end prolongé pensé par quartiers contigus pour tout explorer à pied sans précipitation.",
                localTip: "Réservez la Galerie Borghèse 48h à l'avance ; les créneaux de 9h sont les plus sereins.",
                dayRows: [
                    ["Jour 1", "Colisée & Forum Romain", "Capitole & Panthéon", "Trattoria à Trastevere"],
                    ["Jour 2", "Musées du Vatican tôt", "Château Saint-Ange & Navona", "Aperitivo Campo de' Fiori"],
                    ["Jour 3", "Galerie Borghèse", "Fontaine de Trevi & Monti", "Gelato artisanal & départ"]
                ]
            )
        }
        if lower.contains("lisbonne") || lower.contains("lisbon") {
            return TravelPlanDraft(
                destination: "Lisbonne",
                country: "Portugal",
                durationLabel: "3 jours",
                budgetHint: "105 €/j",
                bestSeason: "DOUX TOUTE L'ANNÉE",
                currencyHint: "Euro (EUR)",
                currencyCode: "USD",
                transitTip: "Tram 28 & Carte Viva",
                tagline: "Miradouros lumineux, azulejos et brise atlantique",
                overview: "Entre collines historiques de l'Alfama, design contemporain à LX Factory et échappée vers Belém.",
                localTip: "Prenez le ferry Cais do Sodré → Cacilhas au coucher du soleil pour la meilleure vue sur le Tage.",
                dayRows: [
                    ["Jour 1", "Alfama & Château São Jorge", "Baixa & Chiado", "Fado intimiste"],
                    ["Jour 2", "Tour de Belém & Pastéis", "LX Factory & docks", "Coucher de soleil Miradouro"],
                    ["Jour 3", "Excursion Sintra", "Palais de Pena", "Dîner fruits de mer"]
                ]
            )
        }

        let destination: String
        if lower.contains("tokyo") {
            destination = "Tokyo"
        } else if lower.contains("lyon") {
            destination = "Lyon"
        } else if lower.contains("barcelone") {
            destination = "Barcelone"
        } else if lower.contains("new york") {
            destination = "New York"
        } else {
            destination = "Tokyo"
        }

        return TravelPlanDraft(
            destination: destination,
            country: destination == "Tokyo" ? "Japon" : (destination == "Lyon" ? "France" : "Escapade"),
            durationLabel: "3 jours",
            budgetHint: destination == "Lyon" ? "95 €/j" : "145 €/j",
            bestSeason: "IDÉAL",
            currencyHint: destination == "Tokyo" ? "Yen (JPY)" : "Euro (EUR)",
            currencyCode: destination == "Tokyo" ? "JPY" : "USD",
            transitTip: destination == "Tokyo" ? "Suica Apple Cartes" : "Transports sans contact",
            tagline: "Architecture, gastronomie locale et quartiers emblématiques",
            overview: "Un programme équilibré par zones géographiques pour optimiser vos trajets et garder de vraies plages libres.",
            localTip: "Gardez les matinées pour les lieux majeurs et explorez les cafés indépendants en fin d'après-midi.",
            dayRows: [
                ["Jour 1", "Quartier historique & café", "Musée majeur & promenade", "Table locale recommandée"],
                ["Jour 2", "Marché matinal", "Quartier design & boutiques", "Vue panoramique le soir"],
                ["Jour 3", "Parc & pause calme", "Dernières adresses", "Transfert retour serein"]
            ]
        )
    }

    private struct RecipeDraft {
        let title: String
        let prepTime: String
        let cookMinutes: Int
        let servings: String
        let difficulty: String
        let chefNote: String
        let summary: String
        let ingredients: [FilteredListItem]
        let steps: [KnowledgeSectionItem]
    }

    private static func buildRecipeCard(for query: String) -> RecipeDraft {
        let lower = query.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "fr_FR"))

        if lower.contains("risotto") {
            return RecipeDraft(
                title: "Risotto crémeux aux champignons",
                prepTime: "30 min",
                cookMinutes: 18,
                servings: "2 personnes",
                difficulty: "Facile",
                chefNote: "Bouillon bien chaud versé louche par louche",
                summary: "Un risotto nacré au riz Carnaroli, parfumé aux champignons poêlés et lié hors du feu au parmesan.",
                ingredients: [
                    FilteredListItem(id: "r1", title: "Riz Arborio ou Carnaroli", subtitle: "Grain riche en amidon", priceLabel: "180 g", tags: ["Essentiel", "Épicerie"], compatible: true),
                    FilteredListItem(id: "r2", title: "Champignons de Paris ou cèpes", subtitle: "Émincés finement", priceLabel: "250 g", tags: ["Essentiel", "Frais"], compatible: true),
                    FilteredListItem(id: "r3", title: "Bouillon de légumes chaud", subtitle: "Maintenu frémissant", priceLabel: "750 ml", tags: ["Essentiel"], compatible: true),
                    FilteredListItem(id: "r4", title: "Parmesan fraîchement râpé & beurre", subtitle: "Pour la mantecatura finale", priceLabel: "50 g", tags: ["Frais"], compatible: true)
                ],
                steps: [
                    KnowledgeSectionItem(heading: "1. Saisir & nacrer (5 min)", body: "Poêlez les champignons à feu vif puis réservez. Faites revenir une échalote ciselée et nacrez le riz 2 min."),
                    KnowledgeSectionItem(heading: "2. Cuisson progressive (18 min)", body: "Déglacez au vin blanc puis ajoutez le bouillon chaud louche après louche en remuant régulièrement."),
                    KnowledgeSectionItem(heading: "3. Finition crémeuse (2 min)", body: "Hors du feu, incorporez beurre froid, parmesan et champignons. Laissez reposer 1 min à couvert.")
                ]
            )
        }

        if lower.contains("ramen") {
            return RecipeDraft(
                title: "Ramen Shoyu express maison",
                prepTime: "25 min",
                cookMinutes: 12,
                servings: "2 bols",
                difficulty: "Facile",
                chefNote: "Œuf mollet 6 min 30 exactement dans l'eau bouillante",
                summary: "Un bouillon umami parfumé au gingembre, ail et sauce soja douce, garni de nouilles fraîches et cébette.",
                ingredients: [
                    FilteredListItem(id: "rm1", title: "Nouilles ramen fraîches", subtitle: "Cuisson rapide 2–3 min", priceLabel: "200 g", tags: ["Essentiel", "Épicerie"], compatible: true),
                    FilteredListItem(id: "rm2", title: "Bouillon dashi ou volaille", subtitle: "Base aromatique claire", priceLabel: "800 ml", tags: ["Essentiel"], compatible: true),
                    FilteredListItem(id: "rm3", title: "Sauce soja, mirin & gingembre", subtitle: "Assaisonnement shoyu", priceLabel: "3 c.s.", tags: ["Épicerie"], compatible: true),
                    FilteredListItem(id: "rm4", title: "Œufs fermiers & cébette", subtitle: "Garniture fraîche", priceLabel: "2 pcs", tags: ["Frais"], compatible: true)
                ],
                steps: [
                    KnowledgeSectionItem(heading: "1. Infuser le bouillon (12 min)", body: "Faites frémir le bouillon avec ail écrasé, tranches de gingembre, sauce soja et une pointe d'huile de sésame."),
                    KnowledgeSectionItem(heading: "2. Œufs mollets (6 min 30)", body: "Plongez les œufs 6 min 30 dans l'eau bouillante puis refroidissez aussitôt dans l'eau glacée."),
                    KnowledgeSectionItem(heading: "3. Dressage immédiat", body: "Cuisez les nouilles à part, versez le bouillon brûlant et ajoutez œufs coupés, cébette et algue nori.")
                ]
            )
        }

        if lower.contains("crêp") || lower.contains("crep") {
            return RecipeDraft(
                title: "Crêpes légères bretonnes",
                prepTime: "20 min",
                cookMinutes: 15,
                servings: "12 crêpes",
                difficulty: "Très facile",
                chefNote: "Poêle bien chaude légèrement huilée au papier absorbant",
                summary: "Une pâte fluide et soyeuse sans grumeaux, parfumée à la vanille ou à la fleur d'oranger.",
                ingredients: [
                    FilteredListItem(id: "cr1", title: "Farine T45", subtitle: "Tamisée", priceLabel: "250 g", tags: ["Essentiel", "Épicerie"], compatible: true),
                    FilteredListItem(id: "cr2", title: "Œufs entiers", subtitle: "À température ambiante", priceLabel: "3 pcs", tags: ["Essentiel", "Frais"], compatible: true),
                    FilteredListItem(id: "cr3", title: "Lait demi-écrémé", subtitle: "Versé progressivement", priceLabel: "500 ml", tags: ["Essentiel", "Frais"], compatible: true),
                    FilteredListItem(id: "cr4", title: "Beurre fondu & pincée de sel", subtitle: "Souplesse à la cuisson", priceLabel: "40 g", tags: ["Frais"], compatible: true)
                ],
                steps: [
                    KnowledgeSectionItem(heading: "1. Mélanger la pâte (5 min)", body: "Creusez un puits dans la farine, ajoutez les œufs puis délayez progressivement avec le lait et le beurre fondu."),
                    KnowledgeSectionItem(heading: "2. Cuisson fine (15 min)", body: "Versez une petite louche sur poêle chaude, saisissez 1 min par face jusqu'à dorure légère.")
                ]
            )
        }

        // Default flagship recipe: Authentic Carbonara
        return RecipeDraft(
            title: "Pâtes Carbonara authentiques",
            prepTime: "20 min",
            cookMinutes: 10,
            servings: "2 personnes",
            difficulty: "Facile",
            chefNote: "Émulsion hors du feu avec un peu d'eau de cuisson des pâtes",
            summary: "La vraie recette romaine sans crème : guanciale croustillant, jaunes d'œufs, pecorino affiné et poivre noir fraîchement concassé.",
            ingredients: [
                FilteredListItem(id: "c1", title: "Spaghetti ou Rigatoni", subtitle: "Cuisson al dente", priceLabel: "200 g", tags: ["Essentiel", "Épicerie"], compatible: true),
                FilteredListItem(id: "c2", title: "Guanciale ou pancetta", subtitle: "Coupé en lardons épais", priceLabel: "120 g", tags: ["Essentiel", "Frais"], compatible: true),
                FilteredListItem(id: "c3", title: "Jaunes d'œufs + 1 œuf entier", subtitle: "Fermiers", priceLabel: "3 pcs", tags: ["Essentiel", "Frais"], compatible: true),
                FilteredListItem(id: "c4", title: "Pecorino Romano & poivre noir", subtitle: "Finement râpé", priceLabel: "70 g", tags: ["Frais", "Épicerie"], compatible: true)
            ],
            steps: [
                KnowledgeSectionItem(heading: "1. Cuire les pâtes (10 min)", body: "Plongez les pâtes dans un grand volume d'eau salée et conservez une tasse d'eau de cuisson amidonnée."),
                KnowledgeSectionItem(heading: "2. Dorer le guanciale (5 min)", body: "Faites suer le guanciale à feu moyen sans matière grasse jusqu'à ce qu'il soit doré et croustillant."),
                KnowledgeSectionItem(heading: "3. Émulsionner hors du feu (2 min)", body: "Mélangez jaunes, pecorino et poivre. Ajoutez les pâtes chaudes hors du feu avec un filet d'eau de cuisson pour obtenir une crème nappante.")
            ]
        )
    }
}
