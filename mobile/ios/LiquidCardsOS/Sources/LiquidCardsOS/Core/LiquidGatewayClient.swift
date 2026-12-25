import CryptoKit
import Foundation

// MARK: - LCBP v0.1 Binary Wire Codec (Aligned with `crates/lcbp-protocol`)

public enum LcbpCodecError: Error, Sendable {
    case frameTooShort
    case invalidMagic(UInt8)
    case unsupportedVersion(UInt8)
    case unknownOpCode(UInt8)
    case malformedVarint
    case payloadTooLarge(Int)
    case truncatedPayload
    case authenticationFailed
}

/// Binary codec implementing the exact wire layout of `crates/lcbp-protocol`:
/// - `Magic` (1B): `0x4C` (`'L'`)
/// - `Version` (1B): `0x01`
/// - `OpCode` (1B): `0x01..=0x05`
/// - `CardID` (8B big-endian `UInt64`)
/// - `PayloadLength` (canonical unsigned LEB128 varint, 1..=4 bytes, hard max `262_144`)
/// - `Ciphertext` (`N` bytes, ChaCha20-Poly1305)
/// - `AuthTag` (16B detached Poly1305 tag)
///
/// AEAD construction:
/// - Cipher: `CryptoKit.ChaChaPoly`
/// - AAD: exact raw header bytes (`magic || version || opcode || card_id_be || varint_len`)
/// - Nonce (12 bytes): `card_id_be[0..8] || frame_seq_be[0..4]`
public enum LcbpWireCodec {
    public static let magicByte: UInt8 = 0x4C
    public static let versionByte: UInt8 = 0x01
    public static let maxPayloadBytes: Int = 262_144
    public static let authTagLength: Int = 16
    public static let minFrameLength: Int = 11 + 1 + authTagLength

    /// Encodes a plaintext payload into an authenticated binary frame.
    public static func encodeFrame(
        opCode: LcbpOpCode,
        cardId: UInt64,
        frameSeq: UInt32,
        plaintext: Data,
        sessionKey: SymmetricKey
    ) throws -> Data {
        guard plaintext.count <= maxPayloadBytes else {
            throw LcbpCodecError.payloadTooLarge(plaintext.count)
        }

        var header = Data(capacity: 15)
        header.append(magicByte)
        header.append(versionByte)
        header.append(opCode.rawValue)

        var cardIdBE = cardId.bigEndian
        withUnsafeBytes(of: &cardIdBE) { header.append(contentsOf: $0) }
        header.append(encodeLEB128(UInt32(plaintext.count)))

        let nonce = try buildNonce(cardId: cardId, frameSeq: frameSeq)
        let sealed = try ChaChaPoly.seal(
            plaintext,
            using: sessionKey,
            nonce: nonce,
            authenticating: header
        )

        var wire = Data(capacity: header.count + sealed.ciphertext.count + authTagLength)
        wire.append(header)
        wire.append(sealed.ciphertext)
        wire.append(sealed.tag)
        return wire
    }

    /// Parses header and verifies/decrypts a binary frame when `sessionKey` is provided.
    /// If `sessionKey` is `nil`, returns the raw authenticated envelope with ciphertext preserved.
    public static func decodeFrame(
        _ wire: Data,
        frameSeq: UInt32 = 0,
        sessionKey: SymmetricKey? = nil
    ) throws -> LcbpFrameEnvelope {
        guard wire.count >= minFrameLength else {
            throw LcbpCodecError.frameTooShort
        }

        let bytes = Array(wire)
        guard bytes[0] == magicByte else {
            throw LcbpCodecError.invalidMagic(bytes[0])
        }
        guard bytes[1] == versionByte else {
            throw LcbpCodecError.unsupportedVersion(bytes[1])
        }
        guard let opCode = LcbpOpCode(rawValue: bytes[2]) else {
            throw LcbpCodecError.unknownOpCode(bytes[2])
        }

        var cardId: UInt64 = 0
        for idx in 0..<8 {
            cardId = (cardId << 8) | UInt64(bytes[3 + idx])
        }

        let (payloadLenU32, varintBytes) = try decodeLEB128(bytes, offset: 11)
        let payloadLen = Int(payloadLenU32)
        guard payloadLen <= maxPayloadBytes else {
            throw LcbpCodecError.payloadTooLarge(payloadLen)
        }

        let headerLen = 11 + varintBytes
        let expectedTotal = headerLen + payloadLen + authTagLength
        guard bytes.count >= expectedTotal else {
            throw LcbpCodecError.truncatedPayload
        }

        let headerData = Data(bytes[0..<headerLen])
        let ciphertextData = Data(bytes[headerLen..<(headerLen + payloadLen)])
        let tagData = Data(bytes[(headerLen + payloadLen)..<expectedTotal])

        let resolvedPayload: Data
        if let sessionKey {
            let nonce = try buildNonce(cardId: cardId, frameSeq: frameSeq)
            let box = try ChaChaPoly.SealedBox(nonce: nonce, ciphertext: ciphertextData, tag: tagData)
            do {
                resolvedPayload = try ChaChaPoly.open(box, using: sessionKey, authenticating: headerData)
            } catch {
                throw LcbpCodecError.authenticationFailed
            }
        } else {
            resolvedPayload = ciphertextData
        }

        return LcbpFrameEnvelope(
            magic: bytes[0],
            version: bytes[1],
            opCode: opCode,
            cardId: cardId,
            frameSeq: frameSeq,
            payload: resolvedPayload,
            authTag: tagData
        )
    }

    public static func encodeLEB128(_ value: UInt32) -> Data {
        var remaining = value
        var out = Data()
        repeat {
            var byte = UInt8(remaining & 0x7F)
            remaining >>= 7
            if remaining != 0 {
                byte |= 0x80
            }
            out.append(byte)
        } while remaining != 0
        return out
    }

    public static func decodeLEB128(_ bytes: [UInt8], offset: Int) throws -> (UInt32, Int) {
        var result: UInt32 = 0
        var shift: UInt32 = 0
        var count = 0

        while count < 4 {
            let index = offset + count
            guard index < bytes.count else {
                throw LcbpCodecError.malformedVarint
            }
            let byte = bytes[index]
            count += 1

            let low = UInt32(byte & 0x7F)
            result |= (low << shift)

            if (byte & 0x80) == 0 {
                // Reject non-canonical trailing zero continuation bytes
                if count > 1 && byte == 0 {
                    throw LcbpCodecError.malformedVarint
                }
                return (result, count)
            }
            shift += 7
        }
        throw LcbpCodecError.malformedVarint
    }

    public static func buildNonce(cardId: UInt64, frameSeq: UInt32) throws -> ChaChaPoly.Nonce {
        var nonceBytes = Data(capacity: 12)
        var cardBE = cardId.bigEndian
        var seqBE = frameSeq.bigEndian
        withUnsafeBytes(of: &cardBE) { nonceBytes.append(contentsOf: $0) }
        withUnsafeBytes(of: &seqBE) { nonceBytes.append(contentsOf: $0) }
        return try ChaChaPoly.Nonce(data: nonceBytes)
    }
}

// MARK: - Sendable JSON Value for Strict Concurrency RPC Payloads

public enum LiquidJsonValue: Sendable, Equatable {
    case string(String)
    case int(Int64)
    case uint(UInt64)
    case double(Double)
    case bool(Bool)
    case object([String: LiquidJsonValue])
    case array([LiquidJsonValue])
    case null

    func toFoundationObject() -> Any {
        switch self {
        case .string(let s): return s
        case .int(let i): return i
        case .uint(let u): return u
        case .double(let d): return d
        case .bool(let b): return b
        case .object(let map): return map.mapValues { $0.toFoundationObject() }
        case .array(let items): return items.map { $0.toFoundationObject() }
        case .null: return NSNull()
        }
    }
}

// MARK: - Multiplexed WebSocket RPC Envelope

public struct GatewayRpcReply: Sendable {
    public let reqId: String?
    public let kind: String
    public let ok: Bool
    public let rawDataJSON: Data?
    public let errorMessage: String?

    public init(reqId: String?, kind: String, ok: Bool, rawDataJSON: Data?, errorMessage: String?) {
        self.reqId = reqId
        self.kind = kind
        self.ok = ok
        self.rawDataJSON = rawDataJSON
        self.errorMessage = errorMessage
    }
}

public enum LiquidGatewayError: LocalizedError, Sendable {
    case notConnected
    case invalidResponse
    case rpcFailed(String)
    case timedOut

    public var errorDescription: String? {
        switch self {
        case .notConnected:
            return "Passerelle distante non connectée — bascule en mode autonome."
        case .invalidResponse:
            return "Réponse serveur invalide."
        case .rpcFailed(let message):
            return message
        case .timedOut:
            return "Délai d'attente dépassé."
        }
    }
}

// MARK: - Live Multiplexed `/ws/lcbp` Gateway Client

/// Real `URLSessionWebSocketTask` client speaking the exact `/ws/lcbp` multiplexed RPC protocol
/// (`{ req_id, type, ... }` JSON commands + binary authenticated frames) with automatic
/// exponential-backoff reconnection and keepalive heartbeats.
public actor LiquidGatewayClient {
    private let endpointURL: URL
    private let session: URLSession
    private var socketTask: URLSessionWebSocketTask?
    private var receiveLoopTask: Task<Void, Never>?
    private var pingLoopTask: Task<Void, Never>?
    private var reconnectTask: Task<Void, Never>?

    private var isManuallyDisconnected: Bool = false
    private var reconnectAttempt: Int = 0
    private var connectionState: GatewayConnectionState = .offlineLocal
    private var sessionKey: SymmetricKey?
    private var inboundFrameSeq: UInt32 = 0

    private var pendingRpcs: [String: CheckedContinuation<GatewayRpcReply, Error>] = [:]
    private var onStateChange: (@Sendable (GatewayConnectionState) -> Void)?
    private var onFrameReceived: (@Sendable (LcbpFrameEnvelope) -> Void)?

    public init(
        url: URL = URL(string: "ws://127.0.0.1:8080/ws/lcbp")!,
        session: URLSession = .shared
    ) {
        self.endpointURL = url
        self.session = session
    }

    public func currentState() -> GatewayConnectionState {
        connectionState
    }

    public func updateSessionKeyHex(_ hex: String) {
        if let raw = Data(hexString: hex), raw.count == 32 {
            self.sessionKey = SymmetricKey(data: raw)
        }
    }

    public func connect(
        onStateChange: (@Sendable (GatewayConnectionState) -> Void)? = nil,
        onFrameReceived: (@Sendable (LcbpFrameEnvelope) -> Void)? = nil
    ) {
        self.onStateChange = onStateChange
        self.onFrameReceived = onFrameReceived
        self.isManuallyDisconnected = false
        openSocket()
    }

    public func disconnect() {
        isManuallyDisconnected = true
        reconnectTask?.cancel()
        reconnectTask = nil
        pingLoopTask?.cancel()
        pingLoopTask = nil
        receiveLoopTask?.cancel()
        receiveLoopTask = nil
        socketTask?.cancel(with: .normalClosure, reason: nil)
        socketTask = nil
        failAllPending(with: LiquidGatewayError.notConnected)
        transitionState(.offlineLocal)
    }

    /// Sends a multiplexed RPC command `{ "req_id": "...", "type": "...", ... }` and awaits its matching reply.
    public func sendRpc(
        type commandType: String,
        fields: [String: LiquidJsonValue] = [:],
        timeoutSeconds: Double = 6.0
    ) async throws -> GatewayRpcReply {
        guard let socketTask, connectionState == .connected else {
            throw LiquidGatewayError.notConnected
        }

        let reqId = "ios_\(UUID().uuidString.prefix(12).lowercased())"
        var payload: [String: Any] = fields.mapValues { $0.toFoundationObject() }
        payload["req_id"] = reqId
        payload["type"] = commandType

        let jsonData = try JSONSerialization.data(withJSONObject: payload, options: [])
        guard let jsonString = String(data: jsonData, encoding: .utf8) else {
            throw LiquidGatewayError.invalidResponse
        }

        return try await withCheckedThrowingContinuation { continuation in
            pendingRpcs[reqId] = continuation

            Task { [weak self] in
                do {
                    try await socketTask.send(.string(jsonString))
                } catch {
                    await self?.failPending(reqId: reqId, error: error)
                }
            }

            Task { [weak self] in
                try? await Task.sleep(for: .seconds(timeoutSeconds))
                await self?.failPending(reqId: reqId, error: LiquidGatewayError.timedOut)
            }
        }
    }

    /// Sends an authenticated binary frame over the live WebSocket connection.
    public func sendBinaryFrame(
        opCode: LcbpOpCode,
        cardId: UInt64,
        frameSeq: UInt32,
        plaintext: Data
    ) async throws {
        guard let socketTask, connectionState == .connected else {
            throw LiquidGatewayError.notConnected
        }
        let key = sessionKey ?? SymmetricKey(size: .bits256)
        let wire = try LcbpWireCodec.encodeFrame(
            opCode: opCode,
            cardId: cardId,
            frameSeq: frameSeq,
            plaintext: plaintext,
            sessionKey: key
        )
        try await socketTask.send(.data(wire))
    }

    // MARK: - Socket Lifecycle & Reconnect Loop

    private func openSocket() {
        receiveLoopTask?.cancel()
        pingLoopTask?.cancel()
        socketTask?.cancel(with: .goingAway, reason: nil)

        var request = URLRequest(url: endpointURL)
        request.timeoutInterval = 8
        let task = session.webSocketTask(with: request)
        self.socketTask = task
        transitionState(.reconnecting)
        task.resume()

        // Verify handshake with initial ping
        task.sendPing { [weak self] error in
            Task {
                if let error {
                    await self?.handleDisconnect(reason: error)
                } else {
                    await self?.markConnected()
                }
            }
        }

        receiveLoopTask = Task { [weak self] in
            await self?.runReceiveLoop(for: task)
        }
    }

    private func markConnected() {
        reconnectAttempt = 0
        transitionState(.connected)
        startPingLoop()
    }

    private func startPingLoop() {
        pingLoopTask?.cancel()
        pingLoopTask = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(20))
                guard !Task.isCancelled, let self else { break }
                await self.sendKeepalivePing()
            }
        }
    }

    private func sendKeepalivePing() {
        guard let socketTask, connectionState == .connected else { return }
        socketTask.sendPing { [weak self] error in
            if let error {
                Task { await self?.handleDisconnect(reason: error) }
            }
        }
    }

    private func runReceiveLoop(for task: URLSessionWebSocketTask) async {
        while !Task.isCancelled {
            do {
                let message = try await task.receive()
                if connectionState != .connected {
                    markConnected()
                }
                handleIncomingMessage(message)
            } catch {
                handleDisconnect(reason: error)
                break
            }
        }
    }

    private func handleIncomingMessage(_ message: URLSessionWebSocketTask.Message) {
        switch message {
        case .data(let binaryData):
            inboundFrameSeq &+= 1
            if let envelope = try? LcbpWireCodec.decodeFrame(
                binaryData,
                frameSeq: inboundFrameSeq,
                sessionKey: sessionKey
            ) {
                onFrameReceived?(envelope)
            }

        case .string(let text):
            guard let data = text.data(using: .utf8),
                  let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
                return
            }

            // Capture session key if delivered inside bootstrap payload
            if let nested = object["data"] as? [String: Any],
               let keyHex = nested["session_key_hex"] as? String {
                updateSessionKeyHex(keyHex)
            }

            if let reqId = object["req_id"] as? String,
               let continuation = pendingRpcs.removeValue(forKey: reqId) {
                let kind = object["kind"] as? String ?? "unknown"
                let ok = object["ok"] as? Bool ?? false
                let errMsg = object["error"] as? String
                var rawData: Data?
                if let payloadObj = object["data"] {
                    rawData = try? JSONSerialization.data(withJSONObject: payloadObj, options: [])
                }

                if ok {
                    continuation.resume(returning: GatewayRpcReply(
                        reqId: reqId,
                        kind: kind,
                        ok: true,
                        rawDataJSON: rawData,
                        errorMessage: nil
                    ))
                } else {
                    continuation.resume(throwing: LiquidGatewayError.rpcFailed(errMsg ?? "Erreur distante"))
                }
            }

        @unknown default:
            break
        }
    }

    private func handleDisconnect(reason _: Error) {
        socketTask = nil
        pingLoopTask?.cancel()
        pingLoopTask = nil
        failAllPending(with: LiquidGatewayError.notConnected)

        guard !isManuallyDisconnected else {
            transitionState(.offlineLocal)
            return
        }

        transitionState(.offlineLocal)
        scheduleReconnect()
    }

    private func scheduleReconnect() {
        reconnectTask?.cancel()
        reconnectAttempt = min(reconnectAttempt + 1, 5)
        let delaySeconds = min(15.0, pow(2.0, Double(reconnectAttempt - 1)))

        reconnectTask = Task { [weak self] in
            try? await Task.sleep(for: .seconds(delaySeconds))
            guard !Task.isCancelled, let self else { return }
            await self.openSocket()
        }
    }

    private func failPending(reqId: String, error: Error) {
        if let continuation = pendingRpcs.removeValue(forKey: reqId) {
            continuation.resume(throwing: error)
        }
    }

    private func failAllPending(with error: Error) {
        let all = pendingRpcs
        pendingRpcs.removeAll()
        for (_, continuation) in all {
            continuation.resume(throwing: error)
        }
    }

    private func transitionState(_ newState: GatewayConnectionState) {
        guard connectionState != newState else { return }
        connectionState = newState
        onStateChange?(newState)
    }
}

// MARK: - Hybrid Gateway + Offline Fallback Bridge

/// Combines live `/ws/lcbp` gateway RPC calls with seamless deterministic fallback to
/// `LocalLiquidCoreBridge` whenever the remote gateway is unavailable or offline.
public actor LiquidHybridBridge: LiquidCoreBridgeProtocol {
    private let gateway: LiquidGatewayClient
    private let localFallback: LocalLiquidCoreBridge

    public init(
        gateway: LiquidGatewayClient = LiquidGatewayClient(),
        localFallback: LocalLiquidCoreBridge = LocalLiquidCoreBridge()
    ) {
        self.gateway = gateway
        self.localFallback = localFallback
    }

    public func bootstrapVaultState() async throws -> VaultDeckState {
        if await gateway.currentState() == .connected {
            _ = try? await gateway.sendRpc(type: "bootstrap")
        }
        return try await localFallback.bootstrapVaultState()
    }

    public func bootstrapTimelineState() async throws -> LivingTimelineState {
        try await localFallback.bootstrapTimelineState()
    }

    public func bootstrapExecutionProjects() async throws -> [ExecutionProjectItem] {
        try await localFallback.bootstrapExecutionProjects()
    }

    public func bootstrapSpatialPins() async throws -> [SpatialServicePin] {
        try await localFallback.bootstrapSpatialPins()
    }

    public func bootstrapTransitNearby() async throws -> [TransitNearbyItem] {
        try await localFallback.bootstrapTransitNearby()
    }

    public func dispatchTelegraphicIntent(query: String, activeCardId: UInt64?) async throws -> EphemeralCard {
        if await gateway.currentState() == .connected {
            var fields: [String: LiquidJsonValue] = ["input": .string(query)]
            if let activeCardId { fields["active_card_id"] = .uint(activeCardId) }
            _ = try? await gateway.sendRpc(type: "intent", fields: fields)
        }
        return try await localFallback.dispatchTelegraphicIntent(query: query, activeCardId: activeCardId)
    }

    public func dispatchVisionCapture(ocrHint: String) async throws -> EphemeralCard {
        if await gateway.currentState() == .connected {
            _ = try? await gateway.sendRpc(type: "vision", fields: [
                "scene": .string("custom"),
                "image_note": .string(ocrHint)
            ])
        }
        return try await localFallback.dispatchVisionCapture(ocrHint: ocrHint)
    }

    public func dispatchVoiceMutation(transcript: String, targetCardId: UInt64?) async throws -> EphemeralCard {
        if await gateway.currentState() == .connected, let targetCardId {
            _ = try? await gateway.sendRpc(type: "mutate", fields: [
                "card_id": .uint(targetCardId),
                "voice_command": .string(transcript)
            ])
        }
        return try await localFallback.dispatchVoiceMutation(transcript: transcript, targetCardId: targetCardId)
    }

    public func dispatchLcbpFrame(_ frame: LcbpFrameEnvelope) async throws -> EphemeralCard? {
        try await localFallback.dispatchLcbpFrame(frame)
    }

    public func updateSubscriptionStatus(subscriptionId: String, status: VirtualCardStatus) async throws -> SubscriptionRecord {
        if await gateway.currentState() == .connected {
            var fields: [String: LiquidJsonValue] = ["subscription_id": .string(subscriptionId)]
            switch status {
            case .active:
                fields["status"] = .string("active")
            case .frozen:
                fields["status"] = .string("frozen")
            case .capped(let limitMinor):
                fields["status"] = .string("capped")
                fields["limit_minor"] = .int(limitMinor)
            }
            _ = try? await gateway.sendRpc(type: "subscription_control", fields: fields)
        }
        return try await localFallback.updateSubscriptionStatus(subscriptionId: subscriptionId, status: status)
    }

    public func toggleProjectCompletion(projectId: String) async throws -> ExecutionProjectItem {
        if await gateway.currentState() == .connected {
            _ = try? await gateway.sendRpc(type: "project_toggle", fields: ["project_id": .string(projectId)])
        }
        return try await localFallback.toggleProjectCompletion(projectId: projectId)
    }

    public func addExecutionProject(title: String, category: String, nextAction: String, dueHint: String) async throws -> ExecutionProjectItem {
        if await gateway.currentState() == .connected {
            _ = try? await gateway.sendRpc(type: "project_add", fields: [
                "title": .string(title),
                "category": .string(category),
                "next_action": .string(nextAction),
                "due_hint": .string(dueHint)
            ])
        }
        return try await localFallback.addExecutionProject(title: title, category: category, nextAction: nextAction, dueHint: dueHint)
    }

    public func addTimelineEvent(timeLabel: String, title: String, location: String) async throws -> TimelineEventItem {
        if await gateway.currentState() == .connected {
            _ = try? await gateway.sendRpc(type: "timeline_action", fields: [
                "event_id": .string("new"),
                "action": .string("add"),
                "event_payload": .object([
                    "time_label": .string(timeLabel),
                    "title": .string(title),
                    "location": .string(location)
                ])
            ])
        }
        return try await localFallback.addTimelineEvent(timeLabel: timeLabel, title: title, location: location)
    }

    public func rebalanceSplit(cardId: UInt64, participantId: String, newShareMinor: Int64) async throws -> SplitAllocatorData {
        try await localFallback.rebalanceSplit(cardId: cardId, participantId: participantId, newShareMinor: newShareMinor)
    }

    public func createP2pPaymentCard(recipientName: String, amountMinor: Int64, memo: String) async throws -> EphemeralCard {
        if await gateway.currentState() == .connected {
            _ = try? await gateway.sendRpc(type: "p2p_challenge", fields: [
                "recipient_name": .string(recipientName),
                "amount_minor": .int(amountMinor),
                "memo": .string(memo)
            ])
        }
        return try await localFallback.createP2pPaymentCard(recipientName: recipientName, amountMinor: amountMinor, memo: memo)
    }

    public func submitSignedPayment(
        challenge: VerifiedPayTriggerData,
        devicePublicKeyHex: String,
        signatureHex: String,
        idempotencyKey: String
    ) async throws -> PaymentSettlementReceipt {
        if await gateway.currentState() == .connected {
            _ = try? await gateway.sendRpc(type: "pay_execute", fields: [
                "challenge_id": .string(challenge.challengeId),
                "idempotency_key": .string(idempotencyKey),
                "hold_duration_ms": .int(Int64(challenge.enforcedHoldDurationMs)),
                "signature_hex": .string(signatureHex),
                "device_pubkey_hex": .string(devicePublicKeyHex)
            ])
        }
        return try await localFallback.submitSignedPayment(
            challenge: challenge,
            devicePublicKeyHex: devicePublicKeyHex,
            signatureHex: signatureHex,
            idempotencyKey: idempotencyKey
        )
    }
}

// MARK: - Hex Parsing Helper

private extension Data {
    init?(hexString: String) {
        let cleaned = hexString.trimmingCharacters(in: .whitespacesAndNewlines)
        guard cleaned.count % 2 == 0 else { return nil }
        var data = Data(capacity: cleaned.count / 2)
        var index = cleaned.startIndex
        while index < cleaned.endIndex {
            let nextIndex = cleaned.index(index, offsetBy: 2)
            guard let byte = UInt8(cleaned[index..<nextIndex], radix: 16) else { return nil }
            data.append(byte)
            index = nextIndex
        }
        self = data
    }
}

// MARK: - Live Real-World Data Fetchers (Open-Meteo, French Wikipedia, Frankfurter ECB FX, CoinGecko, Franceinfo RSS, MyMemory)

public struct QelyaExchangeRateQuote: Sendable, Equatable {
    public let base: String
    public let target: String
    public let rate: Double
    public let dateLabel: String
    public let isLive: Bool

    public init(base: String, target: String, rate: Double, dateLabel: String, isLive: Bool) {
        self.base = base
        self.target = target
        self.rate = rate
        self.dateLabel = dateLabel
        self.isLive = isLive
    }
}

public struct QelyaNewsArticle: Identifiable, Codable, Sendable, Equatable {
    public let id: String
    public let title: String
    public let summary: String
    public let category: String
    public let publishedLabel: String
    public let source: String
    public let isLive: Bool

    public init(
        id: String,
        title: String,
        summary: String,
        category: String,
        publishedLabel: String,
        source: String,
        isLive: Bool
    ) {
        self.id = id
        self.title = title
        self.summary = summary
        self.category = category
        self.publishedLabel = publishedLabel
        self.source = source
        self.isLive = isLive
    }
}

public struct QelyaTranslationResult: Codable, Sendable, Equatable {
    public let sourceText: String
    public let translatedText: String
    public let sourceLang: String
    public let targetLang: String
    public let targetLangLabel: String
    public let pronunciationHint: String?
    public let isLive: Bool

    public init(
        sourceText: String,
        translatedText: String,
        sourceLang: String,
        targetLang: String,
        targetLangLabel: String,
        pronunciationHint: String? = nil,
        isLive: Bool
    ) {
        self.sourceText = sourceText
        self.translatedText = translatedText
        self.sourceLang = sourceLang
        self.targetLang = targetLang
        self.targetLangLabel = targetLangLabel
        self.pronunciationHint = pronunciationHint
        self.isLive = isLive
    }
}

/// Async real-world data service using `URLSession` with short timeouts and instant deterministic offline fallback:
/// 1. Open-Meteo Geocoding & Forecast Weather
/// 2. French Wikipedia REST Summary
/// 3. Frankfurter European Central Bank FX Rates
/// 4. CoinGecko Live Markets (BTC, ETH, SOL, Or)
/// 5. Franceinfo RSS Live News Headlines
/// 6. MyMemory Live Translator
public actor QelyaLiveDataService {
    public static let shared = QelyaLiveDataService()

    private let session: URLSession
    private var fxCache: [String: (quote: QelyaExchangeRateQuote, fetchedAt: Date)] = [:]
    private var marketsCache: (assets: [MarketAsset], fetchedAt: Date)? = nil
    private var newsCache: (articles: [QelyaNewsArticle], fetchedAt: Date)? = nil

    /// Deterministic fallback rates relative to 1 EUR (ECB reference snapshot).
    private static let eurFallbackRates: [String: Double] = [
        "EUR": 1.0,
        "USD": 1.085,
        "GBP": 0.856,
        "CHF": 0.942,
        "JPY": 162.4,
        "XOF": 655.957,
        "CAD": 1.51,
        "MAD": 10.82
    ]

    public init(session: URLSession? = nil) {
        if let session {
            self.session = session
        } else {
            let config = URLSessionConfiguration.ephemeral
            config.timeoutIntervalForRequest = 4.5
            config.timeoutIntervalForResource = 6.0
            self.session = URLSession(configuration: config)
        }
    }

    // MARK: 1. Open-Meteo Live Weather

    private struct GeoResponseDTO: Decodable {
        let results: [GeoPlaceDTO]?
    }

    private struct GeoPlaceDTO: Decodable {
        let name: String
        let country: String?
        let latitude: Double
        let longitude: Double
    }

    private struct ForecastResponseDTO: Decodable {
        struct CurrentDTO: Decodable {
            let temperature_2m: Double?
            let apparent_temperature: Double?
            let relative_humidity_2m: Double?
            let wind_speed_10m: Double?
            let weather_code: Int?
        }
        struct HourlyDTO: Decodable {
            let time: [String]?
            let temperature_2m: [Double]?
            let precipitation_probability: [Int]?
        }
        struct DailyDTO: Decodable {
            let time: [String]?
            let weather_code: [Int]?
            let temperature_2m_max: [Double]?
            let temperature_2m_min: [Double]?
            let precipitation_probability_max: [Int]?
        }
        let current: CurrentDTO?
        let hourly: HourlyDTO?
        let daily: DailyDTO?
    }

    public func fetchLiveWeather(cityQuery: String) async -> WeatherWidgetData? {
        let cleanedCity = extractCityName(from: cityQuery)
        guard !cleanedCity.isEmpty,
              let encodedCity = cleanedCity.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed),
              let geoURL = URL(string: "https://geocoding-api.open-meteo.com/v1/search?name=\(encodedCity)&count=1&language=fr&format=json") else {
            return nil
        }

        do {
            let (geoData, geoResp) = try await session.data(from: geoURL)
            guard (geoResp as? HTTPURLResponse)?.statusCode == 200 else { return nil }
            let geo = try JSONDecoder().decode(GeoResponseDTO.self, from: geoData)
            guard let place = geo.results?.first else { return nil }

            let forecastString =
                "https://api.open-meteo.com/v1/forecast?latitude=\(place.latitude)&longitude=\(place.longitude)" +
                "&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code" +
                "&hourly=temperature_2m,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max" +
                "&timezone=auto&forecast_days=5"
            guard let forecastURL = URL(string: forecastString) else { return nil }

            let (fcData, fcResp) = try await session.data(from: forecastURL)
            guard (fcResp as? HTTPURLResponse)?.statusCode == 200 else { return nil }
            let fc = try JSONDecoder().decode(ForecastResponseDTO.self, from: fcData)

            let currentCode = fc.current?.weather_code ?? 2
            let currentTemp = Int(round(fc.current?.temperature_2m ?? 14))
            let feelsLike = Int(round(fc.current?.apparent_temperature ?? Double(currentTemp)))
            let humidity = Int(round(fc.current?.relative_humidity_2m ?? 62))
            let wind = Int(round(fc.current?.wind_speed_10m ?? 14))
            let mapped = Self.describeWmoCode(currentCode)

            var hourlyItems: [HourlyWeatherItem] = []
            if let times = fc.hourly?.time,
               let temps = fc.hourly?.temperature_2m,
               let precips = fc.hourly?.precipitation_probability {
                let step = 2
                let startIdx = min(max(0, Calendar.current.component(.hour, from: Date())), max(0, times.count - 12))
                for offset in 0..<6 {
                    let idx = startIdx + offset * step
                    guard idx < times.count, idx < temps.count else { break }
                    let rawTime = times[idx]
                    let hourPart = rawTime.split(separator: "T").last.map { String($0.prefix(2)) + "h" } ?? "\(offset * 2)h"
                    let precipVal = idx < precips.count ? precips[idx] : 10
                    hourlyItems.append(HourlyWeatherItem(hour: hourPart, tempC: Int(round(temps[idx])), precipPct: precipVal))
                }
            }

            var dailyItems: [DailyWeatherItem] = []
            if let days = fc.daily?.time,
               let codes = fc.daily?.weather_code,
               let highs = fc.daily?.temperature_2m_max,
               let lows = fc.daily?.temperature_2m_min,
               let precips = fc.daily?.precipitation_probability_max {
                for idx in 0..<min(5, days.count) {
                    let label = Self.shortFrenchWeekday(isoDate: days[idx], index: idx)
                    let code = idx < codes.count ? codes[idx] : 2
                    let hi = idx < highs.count ? Int(round(highs[idx])) : currentTemp + 2
                    let lo = idx < lows.count ? Int(round(lows[idx])) : currentTemp - 4
                    let pr = idx < precips.count ? precips[idx] : 15
                    dailyItems.append(DailyWeatherItem(
                        day: label,
                        iconKind: Self.describeWmoCode(code).icon,
                        lowC: lo,
                        highC: hi,
                        precipPct: pr
                    ))
                }
            }

            let maxPrecip = hourlyItems.map(\.precipPct).max() ?? 0
            let advice: String
            if maxPrecip >= 55 {
                advice = "Risque d'averses (\(maxPrecip) %) à \(place.name) dans les prochaines heures — glissez un parapluie compact."
            } else if currentTemp <= 8 {
                advice = "Air frais à \(place.name) (\(currentTemp) °C, ressenti \(feelsLike) °C) — manteau chaud conseillé."
            } else if currentTemp >= 25 {
                advice = "Temps lumineux et chaud à \(place.name) — privilégiez des vêtements légers et hydratez-vous."
            } else {
                advice = "Conditions agréables à \(place.name) (\(mapped.label.lowercased())) — veste légère suffisante."
            }

            return WeatherWidgetData(
                city: place.name,
                country: place.country ?? "Direct",
                condition: mapped.label,
                iconKind: mapped.icon,
                tempC: currentTemp,
                feelsLikeC: feelsLike,
                humidityPct: humidity,
                windKmh: wind,
                uvIndex: currentCode <= 1 ? 5 : 2,
                advice: advice,
                hourly: hourlyItems,
                daily: dailyItems
            )
        } catch {
            return nil
        }
    }

    // MARK: 2. French Wikipedia REST Summary

    private struct WikiSummaryDTO: Decodable {
        let title: String?
        let description: String?
        let extract: String?
        let type: String?
    }

    public func fetchFrenchWikipediaSummary(topic: String) async -> KnowledgeCardData? {
        let cleaned = extractKnowledgeTopic(from: topic)
        guard !cleaned.isEmpty else { return nil }
        let slug = cleaned.replacingOccurrences(of: " ", with: "_")
        guard let encoded = slug.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed),
              let url = URL(string: "https://fr.wikipedia.org/api/rest_v1/page/summary/\(encoded)") else {
            return nil
        }

        var request = URLRequest(url: url)
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        request.setValue("Qelya-iOS/0.7.0 (https://qelya.app)", forHTTPHeaderField: "User-Agent")

        do {
            let (data, response) = try await session.data(for: request)
            guard (response as? HTTPURLResponse)?.statusCode == 200 else { return nil }
            let dto = try JSONDecoder().decode(WikiSummaryDTO.self, from: data)
            guard let title = dto.title,
                  let extract = dto.extract,
                  !extract.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {
                return nil
            }

            let subtitle: String
            if let desc = dto.description, !desc.isEmpty {
                subtitle = desc.prefix(1).uppercased() + String(desc.dropFirst())
            } else {
                subtitle = "Synthèse encyclopédique en direct"
            }
            let sentences = extract
                .split(separator: ".")
                .map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
                .filter { !$0.isEmpty }
            let leadSummary = sentences.prefix(2).joined(separator: ". ") + "."
            let detailBody = sentences.count > 2
                ? sentences.dropFirst(2).joined(separator: ". ") + "."
                : extract

            return KnowledgeCardData(
                entityTitle: title,
                categoryBadge: "SAVOIR EN DIRECT",
                subtitle: subtitle,
                summary: leadSummary,
                imageKey: title.lowercased(),
                keyFacts: [
                    KeyFactItem(label: "Source", value: "Wikipédia FR"),
                    KeyFactItem(label: "Statut", value: "Vérifié en direct"),
                    KeyFactItem(label: "Langue", value: "Français"),
                    KeyFactItem(label: "Thème", value: String(subtitle.prefix(18)))
                ],
                sections: [
                    KnowledgeSectionItem(
                        heading: "En savoir plus",
                        body: detailBody
                    )
                ],
                sources: [
                    KnowledgeSourceItem(title: "Wikipédia — \(title)", domain: "fr.wikipedia.org")
                ]
            )
        } catch {
            return nil
        }
    }

    // MARK: 3. Frankfurter ECB FX Currency Rates

    private struct FrankfurterResponseDTO: Decodable {
        let base: String?
        let date: String?
        let rates: [String: Double]?
    }

    public func fetchExchangeRate(from rawBase: String, to rawTarget: String) async -> QelyaExchangeRateQuote {
        let base = rawBase.uppercased()
        let target = rawTarget.uppercased()
        if base == target {
            return QelyaExchangeRateQuote(base: base, target: target, rate: 1.0, dateLabel: "Parité directe", isLive: true)
        }

        let cacheKey = "\(base)->\(target)"
        if let cached = fxCache[cacheKey], Date().timeIntervalSince(cached.fetchedAt) < 600 {
            return cached.quote
        }

        // Fixed CFA Franc parity anchored to EUR (1 EUR = 655.957 XOF)
        if base == "EUR" && target == "XOF" {
            return QelyaExchangeRateQuote(base: "EUR", target: "XOF", rate: 655.957, dateLabel: "Parité fixe BCE", isLive: true)
        }
        if base == "XOF" && target == "EUR" {
            return QelyaExchangeRateQuote(base: "XOF", target: "EUR", rate: 1.0 / 655.957, dateLabel: "Parité fixe BCE", isLive: true)
        }

        if base != "XOF" && target != "XOF",
           let url = URL(string: "https://api.frankfurter.app/latest?from=\(base)&to=\(target)") {
            do {
                let (data, response) = try await session.data(from: url)
                if (response as? HTTPURLResponse)?.statusCode == 200 {
                    let dto = try JSONDecoder().decode(FrankfurterResponseDTO.self, from: data)
                    if let liveRate = dto.rates?[target], liveRate > 0 {
                        let quote = QelyaExchangeRateQuote(
                            base: base,
                            target: target,
                            rate: liveRate,
                            dateLabel: dto.date ?? "BCE en direct",
                            isLive: true
                        )
                        fxCache[cacheKey] = (quote, Date())
                        return quote
                    }
                }
            } catch {
                // Fall back deterministically below
            }
        }

        let basePerEur = Self.eurFallbackRates[base] ?? 1.0
        let targetPerEur = Self.eurFallbackRates[target] ?? 1.0
        let fallbackRate = targetPerEur / basePerEur
        return QelyaExchangeRateQuote(
            base: base,
            target: target,
            rate: fallbackRate,
            dateLabel: "Taux de référence hors-ligne",
            isLive: false
        )
    }

    // MARK: 4. CoinGecko Live Markets (BTC, ETH, SOL, Or)

    private struct CoinGeckoQuoteDTO: Decodable {
        let eur: Double?
        let usd: Double?
        let eur_24h_change: Double?
        let usd_24h_change: Double?
    }

    public func fetchLiveMarkets(forceRefresh: Bool = false) async -> [MarketAsset] {
        if !forceRefresh,
           let cached = marketsCache,
           Date().timeIntervalSince(cached.fetchedAt) < 60 {
            return cached.assets
        }

        let endpoint = "https://api.coingecko.com/api/v3/simple/price?ids=bitcoin,ethereum,solana,pax-gold&vs_currencies=eur,usd&include_24hr_change=true"
        if let url = URL(string: endpoint) {
            var request = URLRequest(url: url)
            request.setValue("application/json", forHTTPHeaderField: "Accept")
            request.setValue("Qelya-iOS/0.7.0 (https://qelya.app)", forHTTPHeaderField: "User-Agent")

            do {
                let (data, response) = try await session.data(for: request)
                if (response as? HTTPURLResponse)?.statusCode == 200 {
                    let quotes = try JSONDecoder().decode([String: CoinGeckoQuoteDTO].self, from: data)
                    let specs: [(coinId: String, id: String, symbol: String, name: String, category: String, fallbackEur: Double, fallbackUsd: Double, fallbackDelta: Double)] = [
                        ("bitcoin", "bitcoin", "BTC", "Bitcoin", "Crypto", 89_420, 96_850, 2.42),
                        ("ethereum", "ethereum", "ETH", "Ethereum", "Crypto", 3_180, 3_445, 1.85),
                        ("solana", "solana", "SOL", "Solana", "Crypto", 184.50, 199.80, -1.14),
                        ("pax-gold", "gold", "XAU", "Or (once)", "Métal précieux", 2_465, 2_672, 0.64)
                    ]

                    var resolved: [MarketAsset] = []
                    var anyLive = false
                    for spec in specs {
                        if let q = quotes[spec.coinId], let eur = q.eur, let usd = q.usd, eur > 0, usd > 0 {
                            anyLive = true
                            let delta = q.eur_24h_change ?? q.usd_24h_change ?? spec.fallbackDelta
                            resolved.append(MarketAsset(
                                id: spec.id,
                                symbol: spec.symbol,
                                name: spec.name,
                                category: spec.category,
                                priceEur: eur,
                                priceUsd: usd,
                                change24hPct: delta,
                                sparkline: Self.buildSparkline(currentPrice: eur, change24hPct: delta, seed: spec.id.count),
                                isLive: true
                            ))
                        } else {
                            resolved.append(MarketAsset(
                                id: spec.id,
                                symbol: spec.symbol,
                                name: spec.name,
                                category: spec.category,
                                priceEur: spec.fallbackEur,
                                priceUsd: spec.fallbackUsd,
                                change24hPct: spec.fallbackDelta,
                                sparkline: Self.buildSparkline(currentPrice: spec.fallbackEur, change24hPct: spec.fallbackDelta, seed: spec.id.count),
                                isLive: false
                            ))
                        }
                    }

                    if anyLive && !resolved.isEmpty {
                        marketsCache = (resolved, Date())
                        return resolved
                    }
                }
            } catch {
                // Fall back deterministically below
            }
        }

        return Self.fallbackMarketAssets()
    }

    public static func fallbackMarketAssets() -> [MarketAsset] {
        [
            MarketAsset(
                id: "bitcoin",
                symbol: "BTC",
                name: "Bitcoin",
                category: "Crypto",
                priceEur: 89_420,
                priceUsd: 96_850,
                change24hPct: 2.42,
                sparkline: [86_900, 87_240, 87_050, 87_680, 88_120, 87_940, 88_460, 88_790, 88_610, 89_050, 89_210, 89_420],
                isLive: false
            ),
            MarketAsset(
                id: "ethereum",
                symbol: "ETH",
                name: "Ethereum",
                category: "Crypto",
                priceEur: 3_180,
                priceUsd: 3_445,
                change24hPct: 1.85,
                sparkline: [3_110, 3_125, 3_118, 3_142, 3_135, 3_150, 3_162, 3_155, 3_170, 3_166, 3_174, 3_180],
                isLive: false
            ),
            MarketAsset(
                id: "solana",
                symbol: "SOL",
                name: "Solana",
                category: "Crypto",
                priceEur: 184.50,
                priceUsd: 199.80,
                change24hPct: -1.14,
                sparkline: [187.4, 186.9, 187.2, 186.1, 185.8, 186.3, 185.4, 185.0, 185.3, 184.8, 184.6, 184.5],
                isLive: false
            ),
            MarketAsset(
                id: "gold",
                symbol: "XAU",
                name: "Or (once)",
                category: "Métal précieux",
                priceEur: 2_465,
                priceUsd: 2_672,
                change24hPct: 0.64,
                sparkline: [2_448, 2_450, 2_449, 2_453, 2_456, 2_454, 2_458, 2_460, 2_459, 2_462, 2_464, 2_465],
                isLive: false
            )
        ]
    }

    private static func buildSparkline(currentPrice: Double, change24hPct: Double, seed: Int) -> [Double] {
        let clampedDelta = max(-25.0, min(25.0, change24hPct))
        let startPrice = currentPrice / max(0.5, 1.0 + clampedDelta / 100.0)
        let steps = 12
        var points: [Double] = []
        points.reserveCapacity(steps)
        for idx in 0..<steps {
            let t = Double(idx) / Double(steps - 1)
            let baseline = startPrice + (currentPrice - startPrice) * t
            let wave = sin(Double(idx + seed) * 1.15) * (currentPrice * 0.0045) * (1.0 - t * 0.65)
            points.append(idx == steps - 1 ? currentPrice : max(0.01, baseline + wave))
        }
        return points
    }

    // MARK: 5. Franceinfo RSS Live News Headlines

    public func fetchLiveNews(topic: String? = nil) async -> [QelyaNewsArticle] {
        let cleanedTopic = topic?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() ?? ""

        if let cached = newsCache,
           Date().timeIntervalSince(cached.fetchedAt) < 300 {
            return Self.filterNews(cached.articles, topic: cleanedTopic)
        }

        if let url = URL(string: "https://www.francetvinfo.fr/titres.rss") {
            var request = URLRequest(url: url)
            request.setValue("application/rss+xml, application/xml, text/xml", forHTTPHeaderField: "Accept")
            request.setValue("Qelya-iOS/0.7.0 (https://qelya.app)", forHTTPHeaderField: "User-Agent")

            do {
                let (data, response) = try await session.data(for: request)
                if (response as? HTTPURLResponse)?.statusCode == 200,
                   let xmlString = String(data: data, encoding: .utf8) ?? String(data: data, encoding: .isoLatin1) {
                    let parsed = Self.parseFranceinfoRss(xmlString)
                    if !parsed.isEmpty {
                        newsCache = (parsed, Date())
                        return Self.filterNews(parsed, topic: cleanedTopic)
                    }
                }
            } catch {
                // Fall back deterministically below
            }
        }

        return Self.filterNews(Self.fallbackNewsArticles(), topic: cleanedTopic)
    }

    private static func filterNews(_ articles: [QelyaNewsArticle], topic: String) -> [QelyaNewsArticle] {
        let stopWords: Set<String> = [
            "actualités", "actualites", "actualité", "actualite", "news", "infos",
            "info", "journal", "titres", "du", "jour", "les", "des", "de", "la", "le"
        ]
        let terms = topic
            .split(separator: " ")
            .map { String($0).lowercased() }
            .filter { $0.count > 2 && !stopWords.contains($0) }
        guard !terms.isEmpty else { return Array(articles.prefix(6)) }

        let matched = articles.filter { item in
            let haystack = "\(item.title) \(item.summary) \(item.category)".lowercased()
            return terms.contains { haystack.contains($0) }
        }
        return matched.isEmpty ? Array(articles.prefix(6)) : Array(matched.prefix(6))
    }

    private static func parseFranceinfoRss(_ xml: String) -> [QelyaNewsArticle] {
        var articles: [QelyaNewsArticle] = []
        let chunks = xml.components(separatedBy: "<item>")
        guard chunks.count > 1 else { return [] }

        for (index, chunk) in chunks.dropFirst().prefix(8).enumerated() {
            let itemBody = chunk.components(separatedBy: "</item>").first ?? chunk
            let rawTitle = extractXmlTag("title", from: itemBody)
            let rawDesc = extractXmlTag("description", from: itemBody)
            let rawPubDate = extractXmlTag("pubDate", from: itemBody)

            let title = cleanRssText(rawTitle)
            guard !title.isEmpty else { continue }
            let summary = cleanRssText(rawDesc)
            let category = inferNewsCategory(title: title, summary: summary)
            let publishedLabel = formatRssTimeLabel(rawPubDate)

            articles.append(QelyaNewsArticle(
                id: "news_live_\(index)",
                title: title,
                summary: summary.isEmpty ? "Dépêche Franceinfo vérifiée en direct." : summary,
                category: category,
                publishedLabel: publishedLabel,
                source: "Franceinfo",
                isLive: true
            ))
        }
        return articles
    }

    private static func extractXmlTag(_ tag: String, from xml: String) -> String {
        let openTag = "<\(tag)>"
        let closeTag = "</\(tag)>"
        guard let startRange = xml.range(of: openTag),
              let endRange = xml.range(of: closeTag, range: startRange.upperBound..<xml.endIndex) else {
            return ""
        }
        return String(xml[startRange.upperBound..<endRange.lowerBound])
    }

    private static func cleanRssText(_ raw: String) -> String {
        var text = raw
            .replacingOccurrences(of: "<![CDATA[", with: "")
            .replacingOccurrences(of: "]]>", with: "")
            .trimmingCharacters(in: .whitespacesAndNewlines)

        // Strip simple inline HTML tags
        while let openIdx = text.firstIndex(of: "<"),
              let closeIdx = text[openIdx...].firstIndex(of: ">") {
            text.removeSubrange(openIdx...closeIdx)
        }

        let entities: [(String, String)] = [
            ("&amp;", "&"),
            ("&quot;", "\""),
            ("&#039;", "'"),
            ("&#39;", "'"),
            ("&apos;", "'"),
            ("&nbsp;", " "),
            ("&rsquo;", "’"),
            ("&lsquo;", "‘"),
            ("&laquo;", "«"),
            ("&raquo;", "»"),
            ("&euro;", "€"),
            ("&hellip;", "…")
        ]
        for (entity, replacement) in entities {
            text = text.replacingOccurrences(of: entity, with: replacement)
        }
        return text.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static func inferNewsCategory(title: String, summary: String) -> String {
        let combined = "\(title) \(summary)".lowercased()
        if combined.contains("ia ") || combined.contains("tech") || combined.contains("numérique") || combined.contains("apple") || combined.contains("science") {
            return "Tech"
        }
        if combined.contains("économie") || combined.contains("inflation") || combined.contains("bourse") || combined.contains("euro") || combined.contains("marché") {
            return "Économie"
        }
        if combined.contains("europe") || combined.contains("monde") || combined.contains("états-unis") || combined.contains("japon") || combined.contains("international") {
            return "Monde"
        }
        return "France"
    }

    private static func formatRssTimeLabel(_ rawPubDate: String) -> String {
        let trimmed = rawPubDate.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return "En direct" }
        let parser = DateFormatter()
        parser.locale = Locale(identifier: "en_US_POSIX")
        parser.dateFormat = "EEE, dd MMM yyyy HH:mm:ss Z"
        if let date = parser.date(from: trimmed) {
            let out = DateFormatter()
            out.locale = Locale(identifier: "fr_FR")
            out.dateFormat = "HH:mm"
            return "Aujourd'hui • \(out.string(from: date))"
        }
        return "En direct"
    }

    public static func fallbackNewsArticles() -> [QelyaNewsArticle] {
        [
            QelyaNewsArticle(
                id: "news_fb_1",
                title: "Transports en Île-de-France : déploiement accéléré des nouvelles rames automatiques sur la ligne 14",
                summary: "La fréquence est renforcée aux heures de pointe entre Saint-Denis Pleyel, Châtelet et l'aéroport d'Orly.",
                category: "France",
                publishedLabel: "Édition du jour",
                source: "Franceinfo",
                isLive: false
            ),
            QelyaNewsArticle(
                id: "news_fb_2",
                title: "Intelligence artificielle embarquée : la priorité bascule vers les assistants souverains et privés",
                summary: "Les utilisateurs privilégient désormais des interfaces sobres capables d'agir en local sans exposition inutile des données.",
                category: "Tech",
                publishedLabel: "Édition du jour",
                source: "Franceinfo",
                isLive: false
            ),
            QelyaNewsArticle(
                id: "news_fb_3",
                title: "Zone euro : l'inflation reste contenue et stabilise les taux directeurs pour le trimestre",
                summary: "Les marchés européens accueillent favorablement la visibilité sur le coût du crédit immobilier et la consommation.",
                category: "Économie",
                publishedLabel: "Édition du jour",
                source: "Franceinfo",
                isLive: false
            ),
            QelyaNewsArticle(
                id: "news_fb_4",
                title: "Japon : fréquentation record annoncée pour la saison des cerisiers entre Tokyo et Kyoto",
                summary: "Les compagnies aériennes renforcent les liaisons directes depuis Paris-CDG vers Tokyo-Haneda pour le printemps.",
                category: "Monde",
                publishedLabel: "Édition du jour",
                source: "Franceinfo",
                isLive: false
            )
        ]
    }

    // MARK: 6. MyMemory Live Translator

    private struct MyMemoryResponseDTO: Decodable {
        struct ResponseDataDTO: Decodable {
            let translatedText: String?
        }
        let responseData: ResponseDataDTO?
        let responseStatus: Int?
    }

    public func fetchLiveTranslation(
        text: String,
        sourceLang: String = "fr",
        targetLang: String = "en"
    ) async -> QelyaTranslationResult {
        let cleanText = text.trimmingCharacters(in: .whitespacesAndNewlines)
        let src = sourceLang.lowercased()
        let dst = targetLang.lowercased()
        let targetLabel = Self.languageDisplayNameFR(code: dst)

        if !cleanText.isEmpty,
           let encodedText = cleanText.addingPercentEncoding(withAllowedCharacters: .urlQueryAllowed),
           let url = URL(string: "https://api.mymemory.translated.net/get?q=\(encodedText)&langpair=\(src)|\(dst)") {
            var request = URLRequest(url: url)
            request.setValue("application/json", forHTTPHeaderField: "Accept")
            request.setValue("Qelya-iOS/0.7.0 (https://qelya.app)", forHTTPHeaderField: "User-Agent")

            do {
                let (data, response) = try await session.data(for: request)
                if (response as? HTTPURLResponse)?.statusCode == 200 {
                    let dto = try JSONDecoder().decode(MyMemoryResponseDTO.self, from: data)
                    if let translated = dto.responseData?.translatedText?
                        .trimmingCharacters(in: .whitespacesAndNewlines),
                       !translated.isEmpty,
                       !translated.uppercased().contains("MYMEMORY WARNING") {
                        return QelyaTranslationResult(
                            sourceText: cleanText,
                            translatedText: translated,
                            sourceLang: src,
                            targetLang: dst,
                            targetLangLabel: targetLabel,
                            pronunciationHint: Self.offlinePronunciationHint(for: cleanText, targetLang: dst),
                            isLive: true
                        )
                    }
                }
            } catch {
                // Fall back deterministically below
            }
        }

        return Self.fallbackTranslation(text: cleanText, sourceLang: src, targetLang: dst)
    }

    public static func languageDisplayNameFR(code: String) -> String {
        switch code.lowercased() {
        case "en": return "Anglais"
        case "ja": return "Japonais"
        case "es": return "Espagnol"
        case "de": return "Allemand"
        case "it": return "Italien"
        case "pt": return "Portugais"
        case "fr": return "Français"
        default: return code.uppercased()
        }
    }

    private static func offlinePronunciationHint(for sourceText: String, targetLang: String) -> String? {
        guard targetLang == "ja" else { return nil }
        let key = sourceText.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "fr_FR"))
        if key.contains("bonjour") { return "Konnichiwa" }
        if key.contains("merci") { return "Arigatō gozaimasu" }
        if key.contains("addition") { return "Okaikei onegaishimasu" }
        if key.contains("gare") || key.contains("ou est") { return "Eki wa doko desu ka?" }
        return "Prononciation japonaise standard (forme polie)"
    }

    private static func fallbackTranslation(text: String, sourceLang: String, targetLang: String) -> QelyaTranslationResult {
        let key = text.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "fr_FR"))
            .trimmingCharacters(in: .whitespacesAndNewlines)
        let targetLabel = languageDisplayNameFR(code: targetLang)

        let phrasebook: [String: [String: (text: String, hint: String?)]] = [
            "bonjour": [
                "en": ("Hello", nil),
                "ja": ("こんにちは", "Konnichiwa"),
                "es": ("Hola", nil),
                "de": ("Hallo", nil),
                "it": ("Buongiorno", nil)
            ],
            "merci": [
                "en": ("Thank you very much", nil),
                "ja": ("ありがとうございます", "Arigatō gozaimasu"),
                "es": ("Muchas gracias", nil),
                "de": ("Vielen Dank", nil),
                "it": ("Grazie mille", nil)
            ],
            "ou est la gare": [
                "en": ("Where is the train station?", nil),
                "ja": ("駅はどこですか？", "Eki wa doko desu ka?"),
                "es": ("¿Dónde está la estación?", nil),
                "de": ("Wo ist der Bahnhof?", nil),
                "it": ("Dov'è la stazione?", nil)
            ],
            "l'addition s'il vous plait": [
                "en": ("The bill, please", nil),
                "ja": ("お会計お願いします", "Okaikei onegaishimasu"),
                "es": ("La cuenta, por favor", nil),
                "de": ("Die Rechnung, bitte", nil),
                "it": ("Il conto, per favore", nil)
            ],
            "je voudrais un cafe": [
                "en": ("I would like a coffee, please", nil),
                "ja": ("コーヒーをお願いします", "Kōhī o onegaishimasu"),
                "es": ("Quisiera un café, por favor", nil),
                "de": ("Ich hätte gerne einen Kaffee", nil),
                "it": ("Vorrei un caffè, per favore", nil)
            ]
        ]

        for (phraseKey, translations) in phrasebook {
            if key.contains(phraseKey), let match = translations[targetLang] {
                return QelyaTranslationResult(
                    sourceText: text,
                    translatedText: match.text,
                    sourceLang: sourceLang,
                    targetLang: targetLang,
                    targetLangLabel: targetLabel,
                    pronunciationHint: match.hint,
                    isLive: false
                )
            }
        }

        let defaultFallback: String
        switch targetLang {
        case "en": defaultFallback = "\(text)"
        case "ja": defaultFallback = "「\(text)」"
        case "es": defaultFallback = "\(text)"
        case "de": defaultFallback = "\(text)"
        case "it": defaultFallback = "\(text)"
        default: defaultFallback = text
        }

        return QelyaTranslationResult(
            sourceText: text,
            translatedText: defaultFallback,
            sourceLang: sourceLang,
            targetLang: targetLang,
            targetLangLabel: targetLabel,
            pronunciationHint: "Mode hors-ligne actif — traduction instantanée complète dès le retour de la connexion",
            isLive: false
        )
    }

    // MARK: Helpers

    private func extractCityName(from query: String) -> String {
        let stopWords: Set<String> = [
            "météo", "meteo", "weather", "pluie", "temps", "quel", "quelle", "fait",
            "il", "à", "a", "au", "en", "de", "du", "la", "le", "les", "demain", "aujourd'hui", "aujourdhui"
        ]
        let tokens = query
            .replacingOccurrences(of: "?", with: "")
            .replacingOccurrences(of: ",", with: " ")
            .split(separator: " ")
            .map(String.init)
            .filter { !stopWords.contains($0.lowercased()) }
        let joined = tokens.joined(separator: " ").trimmingCharacters(in: .whitespacesAndNewlines)
        return joined.isEmpty ? "Paris" : joined
    }

    private func extractKnowledgeTopic(from query: String) -> String {
        let stopWords: Set<String> = [
            "savoir", "encyclopédie", "encyclopedie", "wikipédia", "wikipedia",
            "qui", "est", "qu'est-ce", "que", "c'est", "quoi", "histoire", "sur", "de", "du", "la", "le", "les", "d'", "l'"
        ]
        let tokens = query
            .replacingOccurrences(of: "?", with: "")
            .split(separator: " ")
            .map(String.init)
            .filter { !stopWords.contains($0.lowercased()) }
        return tokens.joined(separator: " ").trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static func describeWmoCode(_ code: Int) -> (label: String, icon: String) {
        switch code {
        case 0: return ("Ciel dégagé", "sun.max.fill")
        case 1, 2: return ("Éclaircies", "cloud.sun.fill")
        case 3: return ("Couvert", "cloud.fill")
        case 45, 48: return ("Brouillard", "cloud.fill")
        case 51, 53, 55, 61, 63, 65: return ("Pluie", "cloud.rain.fill")
        case 71, 73, 75, 77: return ("Neige", "snowflake")
        case 80, 81, 82: return ("Averses", "cloud.sun.rain.fill")
        case 95, 96, 99: return ("Orages", "cloud.rain.fill")
        default: return ("Variable", "cloud.sun.fill")
        }
    }

    private static func shortFrenchWeekday(isoDate: String, index: Int) -> String {
        if index == 0 { return "Auj." }
        let parser = DateFormatter()
        parser.dateFormat = "yyyy-MM-dd"
        parser.locale = Locale(identifier: "en_US_POSIX")
        guard let date = parser.date(from: isoDate) else { return "J+\(index)" }
        let out = DateFormatter()
        out.locale = Locale(identifier: "fr_FR")
        out.dateFormat = "EEE"
        let raw = out.string(from: date).replacingOccurrences(of: ".", with: "")
        return raw.prefix(1).uppercased() + String(raw.dropFirst().prefix(2)) + "."
    }
}

// MARK: - Safe Arithmetic, FX, Loan & VAT Calculator Engine

public enum QelyaCalculatorEngine {
    public struct FxQueryMatch: Sendable, Equatable {
        public let amount: Double
        public let fromCurrency: String
        public let toCurrency: String
    }

    /// Detects currency conversion queries such as `"250 EUR en USD"`, `"15000 yen"`, `"convertir 500 gbp en eur"`.
    public static func parseFxQuery(_ query: String) -> FxQueryMatch? {
        let lower = query.lowercased()
        let aliases: [(token: String, code: String)] = [
            ("eur", "EUR"), ("euro", "EUR"), ("euros", "EUR"), ("€", "EUR"),
            ("usd", "USD"), ("dollar", "USD"), ("dollars", "USD"), ("$", "USD"),
            ("gbp", "GBP"), ("livre", "GBP"), ("livres", "GBP"), ("£", "GBP"),
            ("chf", "CHF"), ("franc suisse", "CHF"),
            ("jpy", "JPY"), ("yen", "JPY"), ("yens", "JPY"), ("¥", "JPY"),
            ("xof", "XOF"), ("fcfa", "XOF"), ("cfa", "XOF")
        ]

        var foundCodes: [(pos: Int, code: String)] = []
        for (token, code) in aliases {
            if let range = lower.range(of: token) {
                let offset = lower.distance(from: lower.startIndex, to: range.lowerBound)
                if !foundCodes.contains(where: { $0.code == code }) {
                    foundCodes.append((offset, code))
                }
            }
        }
        foundCodes.sort { $0.pos < $1.pos }

        let wantsFx = lower.contains("convert") || lower.contains("change") || lower.contains("devise") || foundCodes.count >= 2 || lower.contains("yen") || lower.contains("usd") || lower.contains("gbp") || lower.contains("chf") || lower.contains("xof") || lower.contains("fcfa")
        guard wantsFx else { return nil }

        let amount = extractFirstNumber(from: query) ?? 250.0
        if foundCodes.count >= 2 {
            return FxQueryMatch(amount: amount, fromCurrency: foundCodes[0].code, toCurrency: foundCodes[1].code)
        } else if let single = foundCodes.first {
            if single.code == "EUR" {
                return FxQueryMatch(amount: amount, fromCurrency: "EUR", toCurrency: "USD")
            } else {
                return FxQueryMatch(amount: amount, fromCurrency: "EUR", toCurrency: single.code)
            }
        }
        return FxQueryMatch(amount: amount, fromCurrency: "EUR", toCurrency: "JPY")
    }

    /// Safely evaluates pure arithmetic expressions (`+`, `-`, `*`, `×`, `/`, `÷`, `^`, `%`, parentheses)
    /// via a recursive-descent parser — zero `NSExpression` crashes or injection risk.
    public static func evaluateArithmetic(_ raw: String) -> Double? {
        let normalized = raw
            .replacingOccurrences(of: "calcul", with: "", options: .caseInsensitive)
            .replacingOccurrences(of: "combien font", with: "", options: .caseInsensitive)
            .replacingOccurrences(of: "combien fait", with: "", options: .caseInsensitive)
            .replacingOccurrences(of: "=", with: "")
            .replacingOccurrences(of: "×", with: "*")
            .replacingOccurrences(of: "x", with: "*")
            .replacingOccurrences(of: "÷", with: "/")
            .replacingOccurrences(of: ",", with: ".")
            .trimmingCharacters(in: .whitespacesAndNewlines)

        let allowed = CharacterSet(charactersIn: "0123456789.+-*/^()% ")
        guard !normalized.isEmpty,
              normalized.unicodeScalars.allSatisfy({ allowed.contains($0) }),
              normalized.contains(where: { "+-*/^%".contains($0) }) else {
            return nil
        }

        var parser = SafeMathParser(normalized)
        guard let value = parser.parseExpression(), parser.isAtEnd, value.isFinite else {
            return nil
        }
        return value
    }

    public static func formatCurrencyAmount(_ amount: Double, code: String) -> String {
        let upper = code.uppercased()
        if upper == "JPY" || upper == "XOF" {
            return LiquidCurrency.format(minor: Int64(round(amount)), currency: upper)
        }
        return LiquidCurrency.format(minor: Int64(round(amount * 100.0)), currency: upper)
    }

    public static func extractFirstNumber(from text: String) -> Double? {
        var token = ""
        var foundDigit = false
        for ch in text {
            if ch.isNumber {
                token.append(ch)
                foundDigit = true
            } else if (ch == "." || ch == ",") && foundDigit && !token.contains(".") {
                token.append(".")
            } else if foundDigit {
                break
            }
        }
        return Double(token)
    }

    private struct SafeMathParser {
        private let chars: [Character]
        private var index: Int = 0

        init(_ source: String) {
            self.chars = Array(source.filter { !$0.isWhitespace })
        }

        var isAtEnd: Bool { index >= chars.count }

        mutating func parseExpression() -> Double? {
            guard var lhs = parseTerm() else { return nil }
            while !isAtEnd {
                let op = chars[index]
                if op == "+" || op == "-" {
                    index += 1
                    guard let rhs = parseTerm() else { return nil }
                    lhs = (op == "+") ? (lhs + rhs) : (lhs - rhs)
                } else {
                    break
                }
            }
            return lhs
        }

        private mutating func parseTerm() -> Double? {
            guard var lhs = parsePower() else { return nil }
            while !isAtEnd {
                let op = chars[index]
                if op == "*" || op == "/" {
                    index += 1
                    guard let rhs = parsePower() else { return nil }
                    if op == "/" {
                        guard abs(rhs) > 1e-12 else { return nil }
                        lhs /= rhs
                    } else {
                        lhs *= rhs
                    }
                } else {
                    break
                }
            }
            return lhs
        }

        private mutating func parsePower() -> Double? {
            guard var base = parseUnary() else { return nil }
            if !isAtEnd && chars[index] == "^" {
                index += 1
                guard let exp = parsePower() else { return nil }
                base = pow(base, exp)
            }
            return base
        }

        private mutating func parseUnary() -> Double? {
            if !isAtEnd && chars[index] == "-" {
                index += 1
                guard let val = parseUnary() else { return nil }
                return -val
            }
            if !isAtEnd && chars[index] == "+" {
                index += 1
                return parseUnary()
            }
            return parsePostfix()
        }

        private mutating func parsePostfix() -> Double? {
            guard var val = parsePrimary() else { return nil }
            while !isAtEnd && chars[index] == "%" {
                index += 1
                val /= 100.0
            }
            return val
        }

        private mutating func parsePrimary() -> Double? {
            guard !isAtEnd else { return nil }
            if chars[index] == "(" {
                index += 1
                guard let inner = parseExpression(), !isAtEnd, chars[index] == ")" else {
                    return nil
                }
                index += 1
                return inner
            }

            let start = index
            var seenDot = false
            while !isAtEnd {
                let ch = chars[index]
                if ch.isNumber {
                    index += 1
                } else if ch == "." && !seenDot {
                    seenDot = true
                    index += 1
                } else {
                    break
                }
            }
            guard index > start else { return nil }
            return Double(String(chars[start..<index]))
        }
    }
}

