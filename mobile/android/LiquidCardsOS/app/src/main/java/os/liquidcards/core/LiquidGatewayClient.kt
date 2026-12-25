package os.liquidcards.core

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeout
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import org.json.JSONArray
import org.json.JSONObject
import os.liquidcards.design.LiquidTokens
import os.liquidcards.design.SemanticTone
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Locale
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.min

/**
 * Verified binary LCBP v0.1 frame header summary parsed from OkHttp WebSocket `ByteString`.
 */
data class VerifiedWireFrame(
    val valid: Boolean,
    val magic: Int,
    val version: Int,
    val opCode: Int,
    val cardId: Long,
    val payloadLength: Int,
    val totalBytes: Int
)

/**
 * Live Multiplexed OkHttp WebSocket RPC + Binary Wire Client (`/ws/lcbp`).
 *
 * - Correlates concurrent RPC requests via `req_id` and `CompletableDeferred<JSONObject>`.
 * - Verifies incoming binary `ByteString` LCBP v0.1 envelopes (`0x4C`, `0x01`, opCode, u64 cardId,
 *   unsigned LEB128 payload length, ciphertext payload, 16-byte authentication tag).
 * - Automatically reconnects with exponential backoff when the socket drops.
 * - Falls back seamlessly to [fallback] ([LocalLiquidCoreBridge]) so every interaction stays instant
 *   even completely offline.
 */
class LiquidGatewayClient(
    gatewayWsUrl: String = "",
    private val fallback: LocalLiquidCoreBridge = LocalLiquidCoreBridge(),
    private val client: OkHttpClient = defaultOkHttpClient()
) : LiquidCoreBridge {

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val pendingRpcs = ConcurrentHashMap<String, CompletableDeferred<JSONObject>>()
    private val reqSeq = AtomicInteger(0)

    private val _currentGatewayUrl = MutableStateFlow(gatewayWsUrl.trim())
    val currentGatewayUrl: StateFlow<String> = _currentGatewayUrl.asStateFlow()

    private val _isConnected = MutableStateFlow(false)
    val isConnected: StateFlow<Boolean> = _isConnected.asStateFlow()

    private val _verifiedFrameCount = MutableStateFlow(0)
    val verifiedFrameCount: StateFlow<Int> = _verifiedFrameCount.asStateFlow()

    @Volatile
    private var socket: WebSocket? = null

    @Volatile
    private var disposed = false

    @Volatile
    private var openSignal: CompletableDeferred<Boolean>? = null

    private var reconnectJob: Job? = null
    private var reconnectDelayMs: Long = INITIAL_RECONNECT_MS

    fun connectTo(url: String) {
        val cleaned = url.trim()
        reconnectJob?.cancel()
        reconnectJob = null
        socket?.close(1000, "Switching endpoint")
        socket = null
        _isConnected.value = false
        failAllPending("Changement d'adresse distante")
        _currentGatewayUrl.value = cleaned
        if (cleaned.startsWith("ws://") || cleaned.startsWith("wss://")) {
            reconnectDelayMs = INITIAL_RECONNECT_MS
            connect()
        }
    }

    fun connect() {
        if (disposed) return
        val targetUrl = _currentGatewayUrl.value
        if (targetUrl.isBlank() || (!targetUrl.startsWith("ws://") && !targetUrl.startsWith("wss://"))) return
        if (_isConnected.value && socket != null) return

        reconnectJob?.cancel()
        reconnectJob = null

        val signal = CompletableDeferred<Boolean>()
        openSignal = signal

        val request = runCatching {
            Request.Builder().url(targetUrl).build()
        }.getOrNull() ?: return

        socket = client.newWebSocket(request, object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                if (socket !== webSocket) return
                reconnectDelayMs = INITIAL_RECONNECT_MS
                _isConnected.value = true
                signal.complete(true)
            }

            override fun onMessage(webSocket: WebSocket, bytes: ByteString) {
                if (socket !== webSocket) return
                val parsed = parseBinaryWireFrame(bytes.toByteArray())
                if (parsed.valid) {
                    _verifiedFrameCount.value = _verifiedFrameCount.value + 1
                }
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                if (socket !== webSocket) return
                runCatching {
                    val envelope = JSONObject(text)
                    val reqId = envelope.optString("req_id", "")
                    if (reqId.isNotEmpty()) {
                        val deferred = pendingRpcs.remove(reqId) ?: return
                        val ok = envelope.optBoolean("ok", false)
                        if (ok) {
                            val data = envelope.optJSONObject("data") ?: JSONObject()
                            deferred.complete(data)
                        } else {
                            val errMsg = envelope.optString("error", "Échec de la requête distante")
                            deferred.completeExceptionally(IllegalStateException(errMsg))
                        }
                    }
                }
            }

            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                webSocket.close(1000, null)
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                handleDisconnect(webSocket, "Connexion fermée ($code)")
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                handleDisconnect(webSocket, t.message ?: "Mode autonome")
            }
        })
    }

    fun disconnect() {
        disposed = true
        reconnectJob?.cancel()
        reconnectJob = null
        socket?.close(1000, "Client shutdown")
        socket = null
        _isConnected.value = false
        failAllPending("Client déconnecté")
        scope.cancel()
    }

    private fun handleDisconnect(webSocket: WebSocket, reason: String) {
        if (socket !== webSocket) return
        socket = null
        _isConnected.value = false
        openSignal?.complete(false)
        failAllPending(reason)
        scheduleReconnect()
    }

    private fun failAllPending(reason: String) {
        val err = IllegalStateException(reason)
        val keys = pendingRpcs.keys.toList()
        keys.forEach { key ->
            pendingRpcs.remove(key)?.completeExceptionally(err)
        }
    }

    private fun scheduleReconnect() {
        if (disposed || reconnectJob != null || _currentGatewayUrl.value.isBlank()) return
        val waitMs = reconnectDelayMs
        reconnectDelayMs = min(MAX_RECONNECT_MS, (reconnectDelayMs * 1.6).toLong())
        reconnectJob = scope.launch {
            delay(waitMs)
            reconnectJob = null
            if (!disposed && _currentGatewayUrl.value.isNotBlank()) {
                connect()
            }
        }
    }

    suspend fun rpcCall(
        type: String,
        payload: JSONObject = JSONObject(),
        timeoutMs: Long = RPC_TIMEOUT_MS
    ): JSONObject {
        // Fast-fail in 0ms when running standalone/offline so every card & interaction is instantaneous
        val activeSocket = if (_isConnected.value) socket else null
        if (activeSocket == null) {
            throw IllegalStateException("Mode autonome sur appareil")
        }

        val reqId = "qel_${reqSeq.incrementAndGet()}"
        val frame = JSONObject().apply {
            put("req_id", reqId)
            put("type", type)
            val keys = payload.keys()
            while (keys.hasNext()) {
                val key = keys.next()
                put(key, payload.get(key))
            }
        }

        val deferred = CompletableDeferred<JSONObject>()
        pendingRpcs[reqId] = deferred

        val sent = activeSocket.send(frame.toString())
        if (!sent) {
            pendingRpcs.remove(reqId)
            throw IllegalStateException("Envoi distant indisponible")
        }

        return try {
            withTimeout(timeoutMs) { deferred.await() }
        } catch (t: Throwable) {
            pendingRpcs.remove(reqId)
            throw t
        }
    }

    // MARK: - LiquidCoreBridge Live RPC + Offline Fallback

    override suspend fun bootstrapVaultState(): VaultDeckState = fallback.bootstrapVaultState()
    override suspend fun bootstrapTimelineState(): LivingTimelineState = fallback.bootstrapTimelineState()
    override suspend fun bootstrapExecutionProjects(): List<ExecutionProjectItem> = fallback.bootstrapExecutionProjects()
    override suspend fun bootstrapSpatialRadar(): SpatialRadarState = fallback.bootstrapSpatialRadar()
    override suspend fun bootstrapProactivePulses(): List<ProactivePulse> = fallback.bootstrapProactivePulses()
    override suspend fun bootstrapProactiveRoutines(): List<ProactiveRoutine> = fallback.bootstrapProactiveRoutines()
    override suspend fun bootstrapAutonomyPolicy(): AutonomyPolicy = fallback.bootstrapAutonomyPolicy()
    override suspend fun bootstrapPendingPermissions(): List<PermissionRequest> = fallback.bootstrapPendingPermissions()
    override suspend fun bootstrapAuditLog(): List<AuditLogEntry> = fallback.bootstrapAuditLog()
    override suspend fun bootstrapConnectedApps(): List<McpAppServer> = fallback.bootstrapConnectedApps()
    override suspend fun bootstrapAuthProfile(): AuthUserProfile = fallback.bootstrapAuthProfile()

    override suspend fun dispatchTelegraphicIntent(query: String, activeCardId: Long?): EphemeralCard {
        val remote = runCatching {
            val payload = JSONObject().apply {
                put("query", query)
                if (activeCardId != null) put("active_card_id", activeCardId)
            }
            val data = rpcCall("intent", payload)
            val cardJson = data.optJSONObject("card") ?: error("Carte manquante")
            parseCardSchema(cardJson, data.optDouble("latency_ms", 18.0).toInt())
        }.getOrNull()
        return remote ?: fallback.dispatchTelegraphicIntent(query, activeCardId)
    }

    override suspend fun dispatchVisionCapture(sceneId: String, ocrHint: String): EphemeralCard {
        val remote = runCatching {
            val payload = JSONObject().apply {
                put("scene_id", sceneId)
                put("ocr_hint", ocrHint)
            }
            val data = rpcCall("vision", payload)
            val cardJson = data.optJSONObject("card") ?: error("Carte vision manquante")
            parseCardSchema(cardJson, data.optDouble("latency_ms", 22.0).toInt())
        }.getOrNull()
        return remote ?: fallback.dispatchVisionCapture(sceneId, ocrHint)
    }

    override suspend fun dispatchVoiceMutation(transcript: String, targetCardId: Long?): EphemeralCard {
        val remote = runCatching {
            val payload = JSONObject().apply {
                put("command", transcript)
                if (targetCardId != null) put("card_id", targetCardId)
            }
            val data = rpcCall("mutate", payload)
            val cardJson = data.optJSONObject("card") ?: error("Carte mutée manquante")
            parseCardSchema(cardJson, data.optDouble("latency_ms", 16.0).toInt())
        }.getOrNull()
        return remote ?: fallback.dispatchVoiceMutation(transcript, targetCardId)
    }

    override suspend fun dispatchLcbpFrame(frame: LcbpFrameEnvelope): EphemeralCard? =
        fallback.dispatchLcbpFrame(frame)

    override suspend fun updateSubscriptionStatus(subscriptionId: String, status: VirtualCardStatus): SubscriptionRecord {
        runCatching {
            val action = when (status) {
                is VirtualCardStatus.Active -> "unfreeze"
                is VirtualCardStatus.Frozen -> "freeze"
                is VirtualCardStatus.Capped -> "cap"
            }
            val payload = JSONObject().apply {
                put("subscription_id", subscriptionId)
                put("action", action)
                if (status is VirtualCardStatus.Capped) put("limit_minor", status.limitMinor)
            }
            rpcCall("subscription_control", payload)
        }
        return fallback.updateSubscriptionStatus(subscriptionId, status)
    }

    override suspend fun togglePrimaryCardFreeze(): SingleUseVirtualCard = fallback.togglePrimaryCardFreeze()

    override suspend fun generateSingleUseVirtualCard(merchantName: String, amountMinor: Long): SingleUseVirtualCard {
        runCatching {
            rpcCall(
                "single_use_card",
                JSONObject().apply {
                    put("merchant_name", merchantName)
                    put("exact_amount_minor", amountMinor)
                    put("currency", "EUR")
                }
            )
        }
        return fallback.generateSingleUseVirtualCard(merchantName, amountMinor)
    }

    override suspend fun createP2pTransferCard(recipientName: String, amountMinor: Long, note: String): EphemeralCard {
        val remote = runCatching {
            val data = rpcCall(
                "p2p_challenge",
                JSONObject().apply {
                    put("recipient_name", recipientName)
                    put("amount_minor", amountMinor)
                    put("currency", "EUR")
                    put("note", note)
                }
            )
            val cardJson = data.optJSONObject("card") ?: error("Carte P2P manquante")
            parseCardSchema(cardJson, 14)
        }.getOrNull()
        return remote ?: fallback.createP2pTransferCard(recipientName, amountMinor, note)
    }

    override suspend fun addTimelineEvent(title: String, timeLabel: String, location: String): LivingTimelineState {
        runCatching {
            rpcCall(
                "timeline_action",
                JSONObject().apply {
                    put("action", "add")
                    put("title", title)
                    put("time_label", timeLabel)
                    put("location", location)
                }
            )
        }
        return fallback.addTimelineEvent(title, timeLabel, location)
    }

    override suspend fun sendDelaySmsResolution(recipient: String): LivingTimelineState =
        fallback.sendDelaySmsResolution(recipient)

    override suspend fun toggleProjectCompletion(projectId: String): ExecutionProjectItem {
        runCatching {
            rpcCall("project_toggle", JSONObject().apply { put("project_id", projectId) })
        }
        return fallback.toggleProjectCompletion(projectId)
    }

    override suspend fun addExecutionProject(
        title: String,
        category: String,
        nextMicroAction: String,
        dueHint: String
    ): List<ExecutionProjectItem> {
        runCatching {
            rpcCall(
                "project_add",
                JSONObject().apply {
                    put("title", title)
                    put("category", category)
                    put("next_action", nextMicroAction)
                    put("due_hint", dueHint)
                }
            )
        }
        return fallback.addExecutionProject(title, category, nextMicroAction, dueHint)
    }

    override suspend fun rebalanceSplit(cardId: Long, participantId: String, newShareMinor: Long): SplitAllocatorData =
        fallback.rebalanceSplit(cardId, participantId, newShareMinor)

    override suspend fun actOnProactivePulse(pulseId: String): Pair<EphemeralCard?, List<ProactivePulse>> {
        val remoteCard = runCatching {
            val data = rpcCall("proactive_act", JSONObject().apply { put("pulse_id", pulseId) })
            data.optJSONObject("card")?.let { parseCardSchema(it, 15) }
        }.getOrNull()
        val (localCard, updatedPulses) = fallback.actOnProactivePulse(pulseId)
        return (remoteCard ?: localCard) to updatedPulses
    }

    override suspend fun snoozeProactivePulse(pulseId: String): List<ProactivePulse> {
        runCatching {
            rpcCall("proactive_snooze", JSONObject().apply { put("pulse_id", pulseId); put("minutes", 30) })
        }
        return fallback.snoozeProactivePulse(pulseId)
    }

    override suspend fun dismissProactivePulse(pulseId: String): List<ProactivePulse> {
        runCatching {
            rpcCall("proactive_dismiss", JSONObject().apply { put("pulse_id", pulseId) })
        }
        return fallback.dismissProactivePulse(pulseId)
    }

    override suspend fun toggleProactiveRoutine(routineId: String): List<ProactiveRoutine> =
        fallback.toggleProactiveRoutine(routineId)

    override suspend fun addProactiveRoutine(title: String, description: String, domain: AutonomyDomain): List<ProactiveRoutine> =
        fallback.addProactiveRoutine(title, description, domain)

    override suspend fun dispatchQuizCategory(category: QuizCategory?, shuffle: Boolean): EphemeralCard =
        fallback.dispatchQuizCategory(category, shuffle)

    override suspend fun applyPersistedSnapshot(snapshot: QelyaPersistedSnapshot) =
        fallback.applyPersistedSnapshot(snapshot)

    override fun currentFxSnapshot(): FxRateSnapshot = fallback.currentFxSnapshot()

    override suspend fun fetchMarkets(forceRefresh: Boolean): List<MarketAsset> =
        fallback.fetchMarkets(forceRefresh)

    override suspend fun updateGlobalAutonomy(level: AutonomyLevel): AutonomyPolicy {
        runCatching {
            rpcCall("autonomy_update", JSONObject().apply { put("global_level", level.wireName) })
        }
        return fallback.updateGlobalAutonomy(level)
    }

    override suspend fun updateDomainAutonomy(domain: AutonomyDomain, level: AutonomyLevel): AutonomyPolicy {
        runCatching {
            rpcCall(
                "autonomy_update",
                JSONObject().apply {
                    put("domain", domain.wireKey)
                    put("level", level.wireName)
                }
            )
        }
        return fallback.updateDomainAutonomy(domain, level)
    }

    override suspend fun resolvePermission(
        requestId: String,
        decision: PermissionDecision
    ): Triple<List<PermissionRequest>, List<AuditLogEntry>, EphemeralCard?> {
        runCatching {
            rpcCall(
                "permission_resolve",
                JSONObject().apply {
                    put("request_id", requestId)
                    put("decision", decision.wireValue)
                }
            )
        }
        return fallback.resolvePermission(requestId, decision)
    }

    override suspend fun undoAuditEntry(entryId: String): List<AuditLogEntry> {
        runCatching {
            rpcCall("audit_undo", JSONObject().apply { put("entry_id", entryId) })
        }
        return fallback.undoAuditEntry(entryId)
    }

    override suspend fun toggleConnectedApp(serverId: String): List<McpAppServer> {
        runCatching {
            rpcCall("mcp_toggle", JSONObject().apply { put("server_id", serverId) })
        }
        return fallback.toggleConnectedApp(serverId)
    }

    override suspend fun testConnectedApp(serverId: String): EphemeralCard {
        val remote = runCatching {
            val data = rpcCall("mcp_call", JSONObject().apply { put("server_id", serverId) })
            data.optJSONObject("card")?.let { parseCardSchema(it, 17) }
        }.getOrNull()
        return remote ?: fallback.testConnectedApp(serverId)
    }

    override suspend fun registerConnectedApp(name: String, endpointUrl: String, category: String): List<McpAppServer> {
        runCatching {
            rpcCall(
                "mcp_register",
                JSONObject().apply {
                    put("name", name)
                    put("endpoint_url", endpointUrl)
                    put("category", category)
                }
            )
        }
        return fallback.registerConnectedApp(name, endpointUrl, category)
    }

    override suspend fun updateSovereignRegion(region: SovereignRegion): AuthUserProfile {
        runCatching {
            rpcCall("auth_region", JSONObject().apply { put("data_region", region.wireId) })
        }
        return fallback.updateSovereignRegion(region)
    }

    override suspend fun registerPasskey(deviceName: String, credentialId: String): AuthUserProfile {
        runCatching {
            rpcCall(
                "auth_passkey_register",
                JSONObject().apply {
                    put("device_name", deviceName)
                    put("credential_id", credentialId)
                }
            )
        }
        return fallback.registerPasskey(deviceName, credentialId)
    }

    override suspend fun revokeDeviceSession(sessionId: String): AuthUserProfile {
        runCatching {
            rpcCall("auth_revoke_session", JSONObject().apply { put("session_id", sessionId) })
        }
        return fallback.revokeDeviceSession(sessionId)
    }

    override suspend fun submitSignedPayment(
        challenge: VerifiedPayTriggerData,
        devicePublicKeyHex: String,
        signatureHex: String,
        idempotencyKey: String
    ): PaymentSettlementReceipt {
        runCatching {
            rpcCall(
                "pay_execute",
                JSONObject().apply {
                    put("challenge_id", challenge.challengeId)
                    put("merchant_id", challenge.merchantId)
                    put("merchant_name", challenge.merchantName)
                    put("amount_minor", challenge.amountMinor)
                    put("currency", challenge.currency)
                    put("nonce_hex", challenge.nonceHex)
                    put("device_pubkey_hex", devicePublicKeyHex)
                    put("signature_hex", signatureHex)
                    put("idempotency_key", idempotencyKey)
                }
            )
        }
        return fallback.submitSignedPayment(challenge, devicePublicKeyHex, signatureHex, idempotencyKey)
    }

    // MARK: - Complete JSON CardSchema & 21-Primitive Decoder

    private fun parseCardSchema(json: JSONObject, latencyMs: Int): EphemeralCard {
        val cardId = json.optLong("card_id", System.currentTimeMillis() % 100_000L)
        val title = json.optString("title", "Carte Qelya")
        val subtitle = json.optString("subtitle", "")
        val tone = parseTone(json.optString("tone", "action"))
        val nodesArray = json.optJSONArray("nodes") ?: JSONArray()
        val parsedNodes = mutableListOf<PrimitiveNode>()

        for (i in 0 until nodesArray.length()) {
            val wrapper = nodesArray.optJSONObject(i) ?: continue
            parsePrimitiveNode(wrapper, "node_${cardId}_$i")?.let { parsedNodes.add(it) }
        }

        return EphemeralCard(
            cardId = cardId,
            title = title,
            subtitle = subtitle,
            sourceLabel = "En direct",
            tone = tone,
            nodes = parsedNodes,
            latencyMs = latencyMs
        )
    }

    private fun parsePrimitiveNode(wrapper: JSONObject, id: String): PrimitiveNode? {
        val keys = wrapper.keys()
        if (!keys.hasNext()) return null
        val key = keys.next()
        val body = wrapper.optJSONObject(key) ?: return null

        return when (key) {
            "HeaderStat" -> PrimitiveNode.HeaderStat(
                id,
                HeaderStatData(
                    title = body.optString("title", ""),
                    value = body.optString("value", ""),
                    unit = body.optString("unit", ""),
                    deltaBadge = body.optString("delta_badge", "").ifBlank { null },
                    tone = parseTone(body.optString("tone", "action"))
                )
            )
            "SpatialMiniMap" -> {
                val markersJson = body.optJSONArray("markers") ?: JSONArray()
                val markers = List(markersJson.length()) { idx ->
                    val m = markersJson.getJSONObject(idx)
                    SpatialMapMarker(
                        id = m.optString("id", "m_$idx"),
                        label = m.optString("label", ""),
                        lat = m.optDouble("lat", 48.8575),
                        lng = m.optDouble("lng", 2.3584),
                        etaMin = m.optInt("eta_min", 5),
                        priceLabel = m.optString("price_label", ""),
                        highlight = m.optBoolean("highlight", false)
                    )
                }
                PrimitiveNode.SpatialMiniMap(
                    id,
                    SpatialMiniMapData(
                        centerLat = body.optDouble("center_lat", 48.8575),
                        centerLng = body.optDouble("center_lng", 2.3584),
                        zoom = body.optDouble("zoom", 15.0),
                        routeLabel = "Itinéraire piéton à proximité",
                        markers = markers
                    )
                )
            }
            "OptionSelector" -> {
                val optsJson = body.optJSONArray("options") ?: JSONArray()
                val options = List(optsJson.length()) { idx ->
                    val o = optsJson.getJSONObject(idx)
                    SelectableOption(
                        id = o.optString("id", "opt_$idx"),
                        title = o.optString("title", ""),
                        subtitle = o.optString("subtitle", ""),
                        badge = o.optString("badge", "").ifBlank { null },
                        metric = o.optString("metric", ""),
                        priceMinor = o.optLong("price_minor", 0L),
                        currency = o.optString("currency", "EUR")
                    )
                }
                PrimitiveNode.OptionSelector(
                    id,
                    OptionSelectorData(
                        prompt = body.optString("prompt", "Choisir une option"),
                        selectedId = body.optString("selected_id", options.firstOrNull()?.id ?: ""),
                        options = options
                    )
                )
            }
            "SplitAllocator" -> {
                val partsJson = body.optJSONArray("participants") ?: JSONArray()
                val participants = List(partsJson.length()) { idx ->
                    val p = partsJson.getJSONObject(idx)
                    SplitParticipant(
                        id = p.optString("id", "p_$idx"),
                        name = p.optString("name", ""),
                        shareMinor = p.optLong("share_minor", 0L),
                        locked = p.optBoolean("locked", false),
                        paid = p.optBoolean("paid", false)
                    )
                }
                PrimitiveNode.SplitAllocator(
                    id,
                    SplitAllocatorData(
                        totalMinor = body.optLong("total_minor", 0L),
                        currency = body.optString("currency", "EUR"),
                        participants = participants
                    )
                )
            }
            "TimeSlotPicker" -> {
                val slotsJson = body.optJSONArray("slots") ?: JSONArray()
                val slots = List(slotsJson.length()) { idx ->
                    val s = slotsJson.getJSONObject(idx)
                    TimeSlotItem(
                        id = s.optString("id", "s_$idx"),
                        timeLabel = s.optString("time_label", ""),
                        marginLabel = s.optString("margin_label", ""),
                        conflict = s.optBoolean("conflict", false),
                        recommended = s.optBoolean("recommended", false)
                    )
                }
                PrimitiveNode.TimeSlotPicker(
                    id,
                    TimeSlotPickerData(
                        dateLabel = body.optString("date_label", "Aujourd'hui"),
                        selectedSlotId = body.optString("selected_slot_id", slots.firstOrNull()?.id ?: ""),
                        slots = slots
                    )
                )
            }
            "VerifiedPayTrigger" -> PrimitiveNode.VerifiedPayTrigger(
                id,
                VerifiedPayTriggerData(
                    challengeId = body.optString("challenge_id", "chg_remote"),
                    merchantId = body.optString("merchant_id", "mch_remote"),
                    merchantName = body.optString("merchant_name", "Commerçant"),
                    amountMinor = body.optLong("amount_minor", 0L),
                    currency = body.optString("currency", "EUR"),
                    nonceHex = body.optString("nonce_hex", "0011223344556677"),
                    expiresAtEpoch = body.optLong("expires_at_epoch", (System.currentTimeMillis() / 1000L) + 120L),
                    serverAttestationHex = body.optString("server_attestation_hex", ""),
                    holdDurationMs = body.optLong("hold_duration_ms", LiquidTokens.Security.MINIMUM_PAY_HOLD_DURATION_MS),
                    rail = body.optString("rail", "Google Pay")
                )
            )
            "SubscriptionGuard" -> PrimitiveNode.SubscriptionGuard(
                id,
                SubscriptionGuardData(
                    subscriptionId = body.optString("subscription_id", id),
                    merchantName = body.optString("merchant_name", ""),
                    category = body.optString("category", "Abonnement"),
                    amountMinor = body.optLong("amount_minor", 0L),
                    currency = body.optString("currency", "EUR"),
                    renewalDate = body.optString("renewal_date", ""),
                    virtualCardLast4 = body.optString("virtual_card_last4", "0000"),
                    status = VirtualCardStatus.Active
                )
            )
            "TimelineStream" -> {
                val evtsJson = body.optJSONArray("events") ?: JSONArray()
                val events = List(evtsJson.length()) { idx ->
                    val e = evtsJson.getJSONObject(idx)
                    TimelineEventItem(
                        id = e.optString("id", "evt_$idx"),
                        timeLabel = e.optString("time_label", ""),
                        title = e.optString("title", ""),
                        location = e.optString("location", ""),
                        transitMarginMin = e.optInt("transit_margin_min", 10),
                        status = SemanticTone.ACTION,
                        correctiveAction = e.optString("corrective_action", "").ifBlank { null }
                    )
                }
                PrimitiveNode.TimelineStream(
                    id,
                    TimelineStreamData(
                        currentTimeLabel = body.optString("current_time_label", "12:42"),
                        delayAlert = body.optString("delay_alert", "").ifBlank { null },
                        events = events
                    )
                )
            }
            "ProjectMicroAction" -> PrimitiveNode.ProjectMicroAction(
                id,
                ProjectMicroActionData(
                    projectId = body.optString("project_id", id),
                    title = body.optString("title", ""),
                    category = body.optString("category", "Projet"),
                    progressPct = body.optInt("progress_pct", 0),
                    nextAction = body.optString("next_action", ""),
                    dueHint = body.optString("due_hint", "").ifBlank { null },
                    completed = body.optBoolean("completed", false)
                )
            )
            "PriceComparator" -> {
                val histJson = body.optJSONArray("price_history") ?: JSONArray()
                val history = List(histJson.length()) { idx ->
                    val h = histJson.getJSONObject(idx)
                    PriceHistoryPoint(h.optString("date_label", ""), h.optLong("price_minor", 0L))
                }
                PrimitiveNode.PriceComparator(
                    id,
                    PriceComparatorData(
                        productName = body.optString("product_name", ""),
                        storePriceMinor = body.optLong("store_price_minor", 0L),
                        bestOnlineMinor = body.optLong("best_online_minor", 0L),
                        currency = body.optString("currency", "EUR"),
                        merchantOnline = body.optString("merchant_online", ""),
                        priceHistory = history,
                        singleUseCardReady = body.optBoolean("single_use_card_ready", true)
                    )
                )
            }
            "FilteredList" -> {
                val tagsJson = body.optJSONArray("filter_tags") ?: JSONArray()
                val tags = List(tagsJson.length()) { tagsJson.optString(it) }
                val itemsJson = body.optJSONArray("items") ?: JSONArray()
                val items = List(itemsJson.length()) { idx ->
                    val it = itemsJson.getJSONObject(idx)
                    val itemTagsJson = it.optJSONArray("tags") ?: JSONArray()
                    FilteredListItem(
                        id = it.optString("id", "item_$idx"),
                        title = it.optString("title", ""),
                        subtitle = it.optString("subtitle", ""),
                        priceLabel = it.optString("price_label", ""),
                        tags = List(itemTagsJson.length()) { t -> itemTagsJson.optString(t) },
                        compatible = it.optBoolean("compatible", true)
                    )
                }
                PrimitiveNode.FilteredList(
                    id,
                    FilteredListData(body.optString("heading", ""), tags, items)
                )
            }
            "QrPayBadge" -> PrimitiveNode.QrPayBadge(
                id,
                QrPayBadgeData(
                    label = body.optString("label", "Paiement QR"),
                    payload = body.optString("payload", ""),
                    shareUrl = body.optString("share_url", "").ifBlank { null },
                    nfcReady = body.optBoolean("nfc_ready", true),
                    amountMinor = if (body.has("amount_minor") && !body.isNull("amount_minor")) body.optLong("amount_minor") else null,
                    currency = body.optString("currency", "EUR").ifBlank { null }
                )
            )
            "AlertBanner" -> PrimitiveNode.AlertBanner(
                id,
                AlertBannerData(
                    tone = parseTone(body.optString("tone", "alert")),
                    title = body.optString("title", ""),
                    message = body.optString("message", ""),
                    actionLabel = body.optString("action_label", "").ifBlank { null },
                    actionIntent = body.optString("action_intent", "").ifBlank { null }
                )
            )
            "ProgressSkeleton" -> PrimitiveNode.ProgressSkeleton(
                id,
                ProgressSkeletonData(
                    stageLabel = body.optString("stage_label", "Chargement…"),
                    progressPct = body.optInt("progress_pct", 60),
                    estimatedMs = body.optInt("estimated_ms", 0)
                )
            )
            "ActionChipRow" -> {
                val chipsJson = body.optJSONArray("chips") ?: JSONArray()
                val chips = List(chipsJson.length()) { idx ->
                    val c = chipsJson.getJSONObject(idx)
                    ActionChipItem(
                        id = c.optString("id", "c_$idx"),
                        label = c.optString("label", ""),
                        intentCommand = c.optString("intent_command", ""),
                        tone = parseTone(c.optString("tone", "action"))
                    )
                }
                PrimitiveNode.ActionChipRow(id, chips)
            }
            "WeatherWidget" -> {
                val hourlyJson = body.optJSONArray("hourly") ?: JSONArray()
                val dailyJson = body.optJSONArray("daily") ?: JSONArray()
                PrimitiveNode.WeatherWidget(
                    id,
                    WeatherWidgetData(
                        city = body.optString("city", "Paris"),
                        country = body.optString("country", "France"),
                        condition = body.optString("condition", ""),
                        iconKind = body.optString("icon_kind", "partly_cloudy"),
                        tempC = body.optInt("temp_c", 15),
                        feelsLikeC = body.optInt("feels_like_c", 14),
                        humidityPct = body.optInt("humidity_pct", 55),
                        windKmh = body.optInt("wind_kmh", 14),
                        uvIndex = body.optInt("uv_index", 3),
                        advice = body.optString("advice", ""),
                        hourly = List(hourlyJson.length()) { idx ->
                            val h = hourlyJson.getJSONObject(idx)
                            HourlyWeather(h.optString("hour", ""), h.optInt("temp_c", 14), h.optInt("precip_pct", 0))
                        },
                        daily = List(dailyJson.length()) { idx ->
                            val d = dailyJson.getJSONObject(idx)
                            DailyWeather(
                                day = d.optString("day", ""),
                                iconKind = d.optString("icon_kind", "sun"),
                                lowC = d.optInt("low_c", 8),
                                highC = d.optInt("high_c", 18),
                                precipPct = d.optInt("precip_pct", 0)
                            )
                        }
                    )
                )
            }
            "CalculatorCard" -> {
                val stepsJson = body.optJSONArray("formula_steps") ?: JSONArray()
                val slidersJson = body.optJSONArray("sliders") ?: JSONArray()
                PrimitiveNode.CalculatorCard(
                    id,
                    CalculatorCardData(
                        title = body.optString("title", "Calculatrice"),
                        expression = body.optString("expression", ""),
                        resultDisplay = body.optString("result_display", ""),
                        unit = body.optString("unit", "").ifBlank { null },
                        mode = body.optString("mode", "loan"),
                        formulaSteps = List(stepsJson.length()) { stepsJson.optString(it) },
                        sliders = List(slidersJson.length()) { idx ->
                            val s = slidersJson.getJSONObject(idx)
                            CalcSlider(
                                id = s.optString("id", "s_$idx"),
                                label = s.optString("label", ""),
                                value = s.optDouble("value", 0.0),
                                min = s.optDouble("min", 0.0),
                                max = s.optDouble("max", 100.0),
                                step = s.optDouble("step", 1.0),
                                unit = s.optString("unit", "")
                            )
                        }
                    )
                )
            }
            "QuizCard" -> {
                val qJson = body.optJSONArray("questions") ?: JSONArray()
                PrimitiveNode.QuizCard(
                    id,
                    QuizCardData(
                        topic = body.optString("topic", "Quiz"),
                        mode = body.optString("mode", "quiz"),
                        intro = body.optString("intro", ""),
                        questions = List(qJson.length()) { idx ->
                            val q = qJson.getJSONObject(idx)
                            val optsJson = q.optJSONArray("options") ?: JSONArray()
                            QuizQuestion(
                                id = q.optString("id", "q_$idx"),
                                prompt = q.optString("prompt", ""),
                                options = List(optsJson.length()) { oIdx ->
                                    val o = optsJson.getJSONObject(oIdx)
                                    QuizOption(
                                        id = o.optString("id", "o_$oIdx"),
                                        label = o.optString("label", ""),
                                        detail = o.optString("detail", "").ifBlank { null }
                                    )
                                },
                                correctOptionId = q.optString("correct_option_id", "").ifBlank { null },
                                explanation = q.optString("explanation", "")
                            )
                        }
                    )
                )
            }
            "KnowledgeCard" -> {
                val factsJson = body.optJSONArray("key_facts") ?: JSONArray()
                val sectionsJson = body.optJSONArray("sections") ?: JSONArray()
                val sourcesJson = body.optJSONArray("sources") ?: JSONArray()
                PrimitiveNode.KnowledgeCard(
                    id,
                    KnowledgeCardData(
                        entityTitle = body.optString("entity_title", ""),
                        categoryBadge = body.optString("category_badge", ""),
                        subtitle = body.optString("subtitle", ""),
                        summary = body.optString("summary", ""),
                        imageKey = body.optString("image_key", "").ifBlank { null },
                        keyFacts = List(factsJson.length()) { idx ->
                            val f = factsJson.getJSONObject(idx)
                            KeyFact(f.optString("label", ""), f.optString("value", ""))
                        },
                        sections = List(sectionsJson.length()) { idx ->
                            val s = sectionsJson.getJSONObject(idx)
                            KnowledgeSection(s.optString("heading", ""), s.optString("body", ""))
                        },
                        sources = List(sourcesJson.length()) { idx ->
                            val src = sourcesJson.getJSONObject(idx)
                            KnowledgeSource(src.optString("title", ""), src.optString("domain", ""))
                        },
                        thumbnailUrl = body.optString("thumbnail_url", "").ifBlank { null },
                        sourceBadge = body.optString("source_badge", "En direct").ifBlank { "En direct" },
                        isLiveSource = body.optBoolean("is_live_source", true),
                        wikiUrl = body.optString("wiki_url", "").ifBlank { null }
                    )
                )
            }
            "DataTable" -> {
                val colsJson = body.optJSONArray("columns") ?: JSONArray()
                val rowsJson = body.optJSONArray("rows") ?: JSONArray()
                PrimitiveNode.DataTable(
                    id,
                    DataTableData(
                        caption = body.optString("caption", ""),
                        columns = List(colsJson.length()) { colsJson.optString(it) },
                        rows = List(rowsJson.length()) { rIdx ->
                            val row = rowsJson.optJSONArray(rIdx) ?: JSONArray()
                            List(row.length()) { cIdx -> row.optString(cIdx) }
                        },
                        highlightRow = if (body.has("highlight_row") && !body.isNull("highlight_row")) body.optInt("highlight_row") else null
                    )
                )
            }
            "PermissionGateCard" -> {
                val accessedJson = body.optJSONArray("data_accessed") ?: JSONArray()
                PrimitiveNode.PermissionGateCard(
                    id,
                    PermissionGateCardData(
                        requestId = body.optString("request_id", id),
                        domain = AutonomyDomain.fromWire(body.optString("domain", "proactive")),
                        appName = body.optString("app_name", "Assistant"),
                        actionTitle = body.optString("action_title", ""),
                        reasoning = body.optString("reasoning", ""),
                        impactSummary = body.optString("impact_summary", ""),
                        riskLevel = ActionRiskLevel.fromWire(body.optString("risk_level", "moderate")),
                        reversible = body.optBoolean("reversible", true),
                        dataAccessed = List(accessedJson.length()) { accessedJson.optString(it) },
                        currentAutonomyLevel = body.optInt("current_autonomy_level", 1),
                        status = PermissionStatus.fromWire(body.optString("status", "pending")),
                        actionCommand = body.optString("action_command", "")
                    )
                )
            }
            else -> null
        }
    }

    private fun parseTone(raw: String): SemanticTone = when (raw.lowercase(Locale.US)) {
        "finance" -> SemanticTone.FINANCE
        "alert" -> SemanticTone.ALERT
        "neutral" -> SemanticTone.NEUTRAL
        else -> SemanticTone.ACTION
    }

    companion object {
        const val DEFAULT_WS_URL = "wss://api.qelya.app/ws/lcbp"
        private const val INITIAL_RECONNECT_MS = 1_200L
        private const val MAX_RECONNECT_MS = 10_000L
        private const val CONNECT_BUDGET_MS = 1_500L
        private const val RPC_TIMEOUT_MS = 4_500L
        private const val WIRE_MAGIC = 0x4C
        private const val WIRE_VERSION = 0x01
        private const val AUTH_TAG_BYTES = 16

        fun defaultOkHttpClient(): OkHttpClient = OkHttpClient.Builder()
            .connectTimeout(3, TimeUnit.SECONDS)
            .readTimeout(0, TimeUnit.MILLISECONDS)
            .pingInterval(20, TimeUnit.SECONDS)
            .build()

        /**
         * Verifies the binary wire frame layout:
         * Byte 0: Magic (0x4C), Byte 1: Version (0x01), Byte 2: OpCode (0x01..0x05),
         * Bytes 3..10: Big-Endian u64 CardID, Bytes 11..k: Unsigned LEB128 PayloadLen,
         * Payload bytes + 16-byte detached AuthTag.
         */
        fun parseBinaryWireFrame(bytes: ByteArray): VerifiedWireFrame {
            if (bytes.size < 12 + AUTH_TAG_BYTES) {
                return VerifiedWireFrame(false, 0, 0, 0, 0L, 0, bytes.size)
            }
            val magic = bytes[0].toInt() and 0xFF
            val version = bytes[1].toInt() and 0xFF
            val opCode = bytes[2].toInt() and 0xFF
            val cardId = ByteBuffer.wrap(bytes, 3, 8).order(ByteOrder.BIG_ENDIAN).long

            var payloadLen = 0
            var shift = 0
            var cursor = 11
            var varintValid = false
            while (cursor < bytes.size && cursor < 15) {
                val b = bytes[cursor].toInt() and 0xFF
                cursor += 1
                payloadLen = payloadLen or ((b and 0x7F) shl shift)
                if ((b and 0x80) == 0) {
                    varintValid = true
                    break
                }
                shift += 7
            }

            val expectedTotal = cursor + payloadLen + AUTH_TAG_BYTES
            val valid = magic == WIRE_MAGIC &&
                version == WIRE_VERSION &&
                opCode in 0x01..0x05 &&
                varintValid &&
                bytes.size >= expectedTotal

            return VerifiedWireFrame(
                valid = valid,
                magic = magic,
                version = version,
                opCode = opCode,
                cardId = cardId,
                payloadLength = payloadLen,
                totalBytes = bytes.size
            )
        }
    }
}
