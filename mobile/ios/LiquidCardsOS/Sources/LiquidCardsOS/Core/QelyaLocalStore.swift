import Foundation

// MARK: - Saved & Pinned Card History Model

public struct SavedCardRecord: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let query: String
    public let createdAtEpoch: Int64
    public let timestampLabel: String
    public var isPinned: Bool
    public let card: EphemeralCard

    public init(
        id: String = "hist_\(UUID().uuidString.prefix(8).lowercased())",
        query: String,
        createdAtEpoch: Int64 = Int64(Date().timeIntervalSince1970),
        timestampLabel: String,
        isPinned: Bool = false,
        card: EphemeralCard
    ) {
        self.id = id
        self.query = query
        self.createdAtEpoch = createdAtEpoch
        self.timestampLabel = timestampLabel
        self.isPinned = isPinned
        self.card = card
    }
}

// MARK: - Persisted Local Snapshot (`UserDefaults` JSON)

public struct QelyaPersistedSnapshot: Codable, Sendable, Equatable {
    public var checkingBalanceMinor: Int64
    public var primaryCardFrozen: Bool
    public var recentTransactions: [RecentTransaction]
    public var frozenSubscriptionIds: [String]
    public var subscriptionCaps: [String: Int64]
    public var customRoutines: [ProactiveRoutine]
    public var autonomyPolicy: AutonomyPolicy
    public var cardHistory: [SavedCardRecord]
    public var quizStreak: Int
    public var quizBestScore: Int
    public var hasCompletedOnboarding: Bool
    public var gatewayURLString: String
    public var notes: [QelyaNote]
    public var marketsCurrency: String

    public init(
        checkingBalanceMinor: Int64,
        primaryCardFrozen: Bool,
        recentTransactions: [RecentTransaction],
        frozenSubscriptionIds: [String],
        subscriptionCaps: [String: Int64],
        customRoutines: [ProactiveRoutine],
        autonomyPolicy: AutonomyPolicy,
        cardHistory: [SavedCardRecord],
        quizStreak: Int,
        quizBestScore: Int,
        hasCompletedOnboarding: Bool,
        gatewayURLString: String,
        notes: [QelyaNote] = [],
        marketsCurrency: String = "EUR"
    ) {
        self.checkingBalanceMinor = checkingBalanceMinor
        self.primaryCardFrozen = primaryCardFrozen
        self.recentTransactions = recentTransactions
        self.frozenSubscriptionIds = frozenSubscriptionIds
        self.subscriptionCaps = subscriptionCaps
        self.customRoutines = customRoutines
        self.autonomyPolicy = autonomyPolicy
        self.cardHistory = cardHistory
        self.quizStreak = quizStreak
        self.quizBestScore = quizBestScore
        self.hasCompletedOnboarding = hasCompletedOnboarding
        self.gatewayURLString = gatewayURLString
        self.notes = notes
        self.marketsCurrency = marketsCurrency
    }

    private enum CodingKeys: String, CodingKey {
        case checkingBalanceMinor
        case primaryCardFrozen
        case recentTransactions
        case frozenSubscriptionIds
        case subscriptionCaps
        case customRoutines
        case autonomyPolicy
        case cardHistory
        case quizStreak
        case quizBestScore
        case hasCompletedOnboarding
        case gatewayURLString
        case notes
        case marketsCurrency
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.checkingBalanceMinor = try container.decode(Int64.self, forKey: .checkingBalanceMinor)
        self.primaryCardFrozen = try container.decode(Bool.self, forKey: .primaryCardFrozen)
        self.recentTransactions = try container.decode([RecentTransaction].self, forKey: .recentTransactions)
        self.frozenSubscriptionIds = try container.decode([String].self, forKey: .frozenSubscriptionIds)
        self.subscriptionCaps = try container.decode([String: Int64].self, forKey: .subscriptionCaps)
        self.customRoutines = try container.decode([ProactiveRoutine].self, forKey: .customRoutines)
        self.autonomyPolicy = try container.decode(AutonomyPolicy.self, forKey: .autonomyPolicy)
        self.cardHistory = try container.decode([SavedCardRecord].self, forKey: .cardHistory)
        self.quizStreak = try container.decode(Int.self, forKey: .quizStreak)
        self.quizBestScore = try container.decode(Int.self, forKey: .quizBestScore)
        self.hasCompletedOnboarding = try container.decode(Bool.self, forKey: .hasCompletedOnboarding)
        self.gatewayURLString = try container.decode(String.self, forKey: .gatewayURLString)
        self.notes = try container.decodeIfPresent([QelyaNote].self, forKey: .notes) ?? []
        self.marketsCurrency = try container.decodeIfPresent(String.self, forKey: .marketsCurrency) ?? "EUR"
    }
}

// MARK: - QelyaLocalStore (`UserDefaults` JSON Persistence Engine)

/// Local persistence store saving Qelya v0.7.0 state cleanly to `UserDefaults` as versioned JSON:
/// balance, transactions, frozen/capped subscriptions, routines, autonomy policy,
/// recent & pinned card history, quiz streak, smart notes, markets currency, and gateway URL.
@MainActor
public final class QelyaLocalStore {
    public static let defaultStorageKey = "app.qelya.ios.v070.persisted_state"
    public static let legacyStorageKey = "app.qelya.ios.v050.persisted_state"
    public static let notesStorageKey = "app.qelya.ios.v070.notes"
    public static let defaultGatewayURL = "ws://127.0.0.1:8080/ws/lcbp"

    private let defaults: UserDefaults
    private let storageKey: String
    private let notesKey: String
    private let encoder: JSONEncoder
    private let decoder: JSONDecoder

    public init(
        defaults: UserDefaults = .standard,
        storageKey: String = QelyaLocalStore.defaultStorageKey,
        notesKey: String = QelyaLocalStore.notesStorageKey
    ) {
        self.defaults = defaults
        self.storageKey = storageKey
        self.notesKey = notesKey
        self.encoder = JSONEncoder()
        self.decoder = JSONDecoder()
    }

    public func loadSnapshot() -> QelyaPersistedSnapshot? {
        if let data = defaults.data(forKey: storageKey),
           let snapshot = try? decoder.decode(QelyaPersistedSnapshot.self, from: data) {
            return snapshot
        }
        if let legacyData = defaults.data(forKey: Self.legacyStorageKey),
           let legacySnapshot = try? decoder.decode(QelyaPersistedSnapshot.self, from: legacyData) {
            return legacySnapshot
        }
        return nil
    }

    public func saveSnapshot(_ snapshot: QelyaPersistedSnapshot) {
        guard let encoded = try? encoder.encode(snapshot) else { return }
        defaults.set(encoded, forKey: storageKey)
        saveNotes(snapshot.notes)
    }

    public func loadNotes() -> [QelyaNote]? {
        guard let data = defaults.data(forKey: notesKey) else { return nil }
        return try? decoder.decode([QelyaNote].self, from: data)
    }

    public func saveNotes(_ notes: [QelyaNote]) {
        guard let encoded = try? encoder.encode(notes) else { return }
        defaults.set(encoded, forKey: notesKey)
    }

    public func clearAll() {
        defaults.removeObject(forKey: storageKey)
        defaults.removeObject(forKey: Self.legacyStorageKey)
        defaults.removeObject(forKey: notesKey)
    }
}
