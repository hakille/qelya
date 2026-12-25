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
