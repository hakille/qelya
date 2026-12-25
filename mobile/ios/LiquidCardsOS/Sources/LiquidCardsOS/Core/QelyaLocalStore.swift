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
        gatewayURLString: String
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
    }
}

// MARK: - QelyaLocalStore (`UserDefaults` JSON Persistence Engine)

/// Local persistence store saving Qelya v0.5.0 state cleanly to `UserDefaults` as versioned JSON:
/// balance, transactions, frozen/capped subscriptions, routines, autonomy policy,
/// recent & pinned card history, quiz streak, onboarding flag, and gateway URL.
@MainActor
public final class QelyaLocalStore {
    public static let defaultStorageKey = "app.qelya.ios.v050.persisted_state"
    public static let defaultGatewayURL = "ws://127.0.0.1:8080/ws/lcbp"

    private let defaults: UserDefaults
    private let storageKey: String
    private let encoder: JSONEncoder
    private let decoder: JSONDecoder

    public init(
        defaults: UserDefaults = .standard,
        storageKey: String = QelyaLocalStore.defaultStorageKey
    ) {
        self.defaults = defaults
        self.storageKey = storageKey
        self.encoder = JSONEncoder()
        self.decoder = JSONDecoder()
    }

    public func loadSnapshot() -> QelyaPersistedSnapshot? {
        guard let data = defaults.data(forKey: storageKey) else { return nil }
        return try? decoder.decode(QelyaPersistedSnapshot.self, from: data)
    }

    public func saveSnapshot(_ snapshot: QelyaPersistedSnapshot) {
        guard let encoded = try? encoder.encode(snapshot) else { return }
        defaults.set(encoded, forKey: storageKey)
    }

    public func clearAll() {
        defaults.removeObject(forKey: storageKey)
    }
}
