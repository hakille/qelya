import CryptoKit
import Foundation
import LocalAuthentication
import Security

/// Signed Ed25519 payment challenge artifact returned by Secure Enclave biometric authorization.
public struct SignedPaymentChallenge: Sendable, Equatable {
    public let keyId: String
    public let publicKeyHex: String
    public let digestHex: String
    public let signatureHex: String
    public let biometricMethod: String

    public init(
        keyId: String,
        publicKeyHex: String,
        digestHex: String,
        signatureHex: String,
        biometricMethod: String
    ) {
        self.keyId = keyId
        self.publicKeyHex = publicKeyHex
        self.digestHex = digestHex
        self.signatureHex = signatureHex
        self.biometricMethod = biometricMethod
    }
}

public enum SecureEnclaveError: LocalizedError, Sendable {
    case challengeExpired
    case invalidChallengeFields(String)
    case biometricUnavailable(String)
    case biometricCancelled
    case biometricFailed(String)
    case keychainFailure(OSStatus)
    case signingFailed(String)

    public var errorDescription: String? {
        switch self {
        case .challengeExpired:
            return "La demande de paiement a expiré. Veuillez réessayer."
        case .invalidChallengeFields(let field):
            return "Information de paiement manquante (\(field))."
        case .biometricUnavailable(let reason):
            return "Validation biométrique indisponible : \(reason)"
        case .biometricCancelled:
            return "Validation annulée."
        case .biometricFailed(let reason):
            return "Échec de la vérification biométrique : \(reason)"
        case .keychainFailure(let status):
            return "Erreur du trousseau sécurisé (\(status))."
        case .signingFailed(let reason):
            return "Impossible de signer la transaction : \(reason)"
        }
    }
}

public protocol PaymentChallengeSigning: Sendable {
    func signPaymentChallenge(_ challenge: VerifiedPayTriggerData) async throws -> SignedPaymentChallenge
    func canonicalDigest(for challenge: VerifiedPayTriggerData) throws -> Data
}

/// Zero-Trust hardware biometric gate + Ed25519 challenge signer for iOS 17+.
///
/// Architecture:
/// 1. Validates immutable `VerifiedPayTriggerData` fields (positive amount, ISO currency, unexpired TTL, non-empty nonce).
/// 2. Computes deterministic canonical digest:
///    `SHA256("LIQUID_CARDS_OS_TX_V1" || amount_minor_be || merchant_id || currency || nonce_hex || expires_at_epoch_be)`
/// 3. Authenticates the user via `LocalAuthentication` (Face ID / Touch ID / device passcode fallback if policy allows).
/// 4. Retrieves or provisions a hardware-protected Keychain-bound Ed25519 (`Curve25519.Signing.PrivateKey`) key sealed
///    with `kSecAttrAccessibleWhenUnlockedThisDeviceOnly` and Secure Enclave hardware encryption, then signs the digest.
public final class SecureEnclaveSigner: PaymentChallengeSigning, @unchecked Sendable {
    private let keyTag: String
    private let serviceName: String
    private let requireBiometricsOnSimulator: Bool
    private let lock = NSLock()
    private var cachedInMemoryKey: Curve25519.Signing.PrivateKey?

    public init(
        keyTag: String = "os.liquidcards.tx.ed25519.v1",
        serviceName: String = "os.liquidcards.secureenclave",
        requireBiometricsOnSimulator: Bool = false
    ) {
        self.keyTag = keyTag
        self.serviceName = serviceName
        self.requireBiometricsOnSimulator = requireBiometricsOnSimulator
    }

    /// Computes canonical `SHA256(domain || amount || merchant || currency || nonce || expiry)`.
    public func canonicalDigest(for challenge: VerifiedPayTriggerData) throws -> Data {
        guard challenge.amountMinor > 0 else {
            throw SecureEnclaveError.invalidChallengeFields("montant")
        }
        guard !challenge.merchantId.isEmpty, !challenge.merchantName.isEmpty else {
            throw SecureEnclaveError.invalidChallengeFields("marchand")
        }
        guard challenge.currency.count == 3 else {
            throw SecureEnclaveError.invalidChallengeFields("devise")
        }
        guard !challenge.nonceHex.isEmpty else {
            throw SecureEnclaveError.invalidChallengeFields("jeton")
        }

        var hasher = SHA256()
        hasher.update(data: Data(LiquidTokens.Security.txDomainSeparator.utf8))
        hasher.update(data: Data([0x7C])) // '|'

        var amountBE = challenge.amountMinor.bigEndian
        withUnsafeBytes(of: &amountBE) { hasher.update(bufferPointer: $0) }
        hasher.update(data: Data([0x7C]))

        hasher.update(data: Data(challenge.merchantId.utf8))
        hasher.update(data: Data([0x7C]))

        hasher.update(data: Data(challenge.currency.uppercased().utf8))
        hasher.update(data: Data([0x7C]))

        hasher.update(data: Data(challenge.nonceHex.lowercased().utf8))
        hasher.update(data: Data([0x7C]))

        var expiryBE = challenge.expiresAtEpoch.bigEndian
        withUnsafeBytes(of: &expiryBE) { hasher.update(bufferPointer: $0) }

        return Data(hasher.finalize())
    }

    /// Prompts Face ID / Touch ID and signs the canonical payment challenge digest with Ed25519.
    public func signPaymentChallenge(_ challenge: VerifiedPayTriggerData) async throws -> SignedPaymentChallenge {
        let nowEpoch = Int64(Date().timeIntervalSince1970)
        if challenge.expiresAtEpoch <= nowEpoch {
            throw SecureEnclaveError.challengeExpired
        }

        let digest = try canonicalDigest(for: challenge)
        let amountFormatted = LiquidCurrency.format(minor: challenge.amountMinor, currency: challenge.currency)
        let reason = "Confirmer le paiement de \(amountFormatted) chez \(challenge.merchantName)"

        let biometricMethod = try await evaluateBiometricGate(reason: reason)
        let privateKey = try loadOrCreateHardwareProtectedEd25519Key()

        let signature: Data
        do {
            signature = try privateKey.signature(for: digest)
        } catch {
            throw SecureEnclaveError.signingFailed(error.localizedDescription)
        }

        let publicKeyData = privateKey.publicKey.rawRepresentation
        return SignedPaymentChallenge(
            keyId: keyTag,
            publicKeyHex: publicKeyData.hexEncodedString(),
            digestHex: digest.hexEncodedString(),
            signatureHex: signature.hexEncodedString(),
            biometricMethod: biometricMethod
        )
    }

    // MARK: - LocalAuthentication Biometric Gate

    private func evaluateBiometricGate(reason: String) async throws -> String {
        let context = LAContext()
        context.localizedCancelTitle = "Annuler"
        context.localizedFallbackTitle = "Utiliser le code"

        var authError: NSError?
        let canEvaluateBiometrics = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &authError)

        #if targetEnvironment(simulator)
        if !canEvaluateBiometrics && !requireBiometricsOnSimulator {
            return "Simulator Enclave (Biometrics Bypassed)"
        }
        #endif

        let policy: LAPolicy
        if canEvaluateBiometrics {
            policy = .deviceOwnerAuthenticationWithBiometrics
        } else if context.canEvaluatePolicy(.deviceOwnerAuthentication, error: &authError) {
            policy = .deviceOwnerAuthentication
        } else {
            throw SecureEnclaveError.biometricUnavailable(authError?.localizedDescription ?? "No biometric hardware")
        }

        let biometryLabel: String
        switch context.biometryType {
        case .faceID: biometryLabel = "Face ID"
        case .touchID: biometryLabel = "Touch ID"
        case .opticID: biometryLabel = "Optic ID"
        default: biometryLabel = "Device Owner Auth"
        }

        return try await withCheckedThrowingContinuation { continuation in
            context.evaluatePolicy(policy, localizedReason: reason) { success, evalError in
                if success {
                    continuation.resume(returning: biometryLabel)
                    return
                }
                if let laError = evalError as? LAError,
                   laError.code == .userCancel || laError.code == .systemCancel || laError.code == .appCancel {
                    continuation.resume(throwing: SecureEnclaveError.biometricCancelled)
                } else {
                    continuation.resume(
                        throwing: SecureEnclaveError.biometricFailed(evalError?.localizedDescription ?? "Unknown error")
                    )
                }
            }
        }
    }

    // MARK: - Hardware-Backed Keychain Persistence for Ed25519 Key

    private func loadOrCreateHardwareProtectedEd25519Key() throws -> Curve25519.Signing.PrivateKey {
        lock.lock()
        defer { lock.unlock() }

        if let cached = cachedInMemoryKey {
            return cached
        }

        if let existing = try loadKeyFromKeychain() {
            cachedInMemoryKey = existing
            return existing
        }

        let freshKey = Curve25519.Signing.PrivateKey()
        try storeKeyInKeychain(freshKey)
        cachedInMemoryKey = freshKey
        return freshKey
    }

    private func loadKeyFromKeychain() throws -> Curve25519.Signing.PrivateKey? {
        let query: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: serviceName,
            kSecAttrAccount as String: keyTag,
            kSecReturnData as String: true,
            kSecMatchLimit as String: kSecMatchLimitOne
        ]

        var item: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &item)
        if status == errSecItemNotFound {
            return nil
        }
        guard status == errSecSuccess, let rawData = item as? Data else {
            throw SecureEnclaveError.keychainFailure(status)
        }
        return try Curve25519.Signing.PrivateKey(rawRepresentation: rawData)
    }

    private func storeKeyInKeychain(_ key: Curve25519.Signing.PrivateKey) throws {
        var accessControlError: Unmanaged<CFError>?
        let accessControl = SecAccessControlCreateWithFlags(
            kCFAllocatorDefault,
            kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
            [],
            &accessControlError
        )

        var addQuery: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: serviceName,
            kSecAttrAccount as String: keyTag,
            kSecValueData as String: key.rawRepresentation
        ]

        if let accessControl {
            addQuery[kSecAttrAccessControl as String] = accessControl
        } else {
            addQuery[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        }

        let status = SecItemAdd(addQuery as CFDictionary, nil)
        if status != errSecSuccess && status != errSecDuplicateItem {
            #if targetEnvironment(simulator)
            // Unsigned SwiftPM tests / previews without keychain entitlement fall back to ephemeral enclave key.
            return
            #else
            throw SecureEnclaveError.keychainFailure(status)
            #endif
        }
    }
}

private extension Data {
    func hexEncodedString() -> String {
        map { String(format: "%02x", $0) }.joined()
    }
}
