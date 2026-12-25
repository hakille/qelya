package os.liquidcards.core

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import os.liquidcards.design.SemanticTone
import java.util.Locale
import kotlin.math.max

/**
 * Abstraction over key-value persistence so [QelyaLocalStore] runs identically on
 * Android SharedPreferences and pure-JVM unit tests without Robolectric.
 */
interface KeyValueStorage {
    fun getString(key: String): String?
    fun putString(key: String, value: String)
    fun remove(key: String)
}

class InMemoryKeyValueStorage : KeyValueStorage {
    private val map = linkedMapOf<String, String>()
    override fun getString(key: String): String? = map[key]
    override fun putString(key: String, value: String) {
        map[key] = value
    }

    override fun remove(key: String) {
        map.remove(key)
    }
}

class SharedPrefsKeyValueStorage(
    context: Context,
    prefsName: String = DEFAULT_PREFS_NAME
) : KeyValueStorage {
    private val prefs = context.applicationContext.getSharedPreferences(prefsName, Context.MODE_PRIVATE)

    override fun getString(key: String): String? = prefs.getString(key, null)

    override fun putString(key: String, value: String) {
        prefs.edit().putString(key, value).apply()
    }

    override fun remove(key: String) {
        prefs.edit().remove(key).apply()
    }

    companion object {
        const val DEFAULT_PREFS_NAME = "qelya_vault_store_v1"
    }
}

data class SpendingPoint(
    val dayLabel: String,
    val amountMinor: Long,
    val category: String
)

data class SpendingCategoryBreakdown(
    val category: String,
    val amountMinor: Long,
    val ratio: Float
)

data class CardHistoryEntry(
    val id: String,
    val cardId: Long,
    val title: String,
    val subtitle: String,
    val sourceLabel: String,
    val query: String,
    val tone: SemanticTone,
    val timestampEpochMs: Long,
    val pinned: Boolean = false
)

data class QelyaNote(
    val id: String,
    val text: String,
    val done: Boolean = false,
    val pinned: Boolean = false,
    val createdAtMs: Long = System.currentTimeMillis()
)

data class QelyaPersistedSnapshot(
    val checkingBalanceMinor: Long = DEFAULT_CHECKING_MINOR,
    val reservedBudgetMinor: Long = DEFAULT_RESERVED_MINOR,
    val frozenSubscriptionIds: Set<String> = setOf("sub_basicfit"),
    val cappedSubscriptions: Map<String, Long> = mapOf("sub_adobe" to 2500L),
    val customRoutines: List<ProactiveRoutine> = emptyList(),
    val routineActiveStates: Map<String, Boolean> = emptyMap(),
    val autonomyGlobalLevel: Int = AutonomyLevel.AUTO_SAFE.level,
    val autonomyDomainLevels: Map<String, Int> = emptyMap(),
    val connectedAppStates: Map<String, Boolean> = emptyMap(),
    val cardHistory: List<CardHistoryEntry> = emptyList(),
    val quizHighScore: Int = 0,
    val quizBestStreak: Int = 0,
    val onboardingCompleted: Boolean = true,
    val gatewayUrl: String = "",
    val hapticsEnabled: Boolean = true,
    val spendingHistory: List<SpendingPoint> = defaultSpendingHistory(),
    val cachedFxRates: Map<String, Double> = emptyMap(),
    val cachedFxDate: String = "",
    val notes: List<QelyaNote> = defaultNotes()
) {
    val remainingToLiveMinor: Long
        get() = max(0L, checkingBalanceMinor - reservedBudgetMinor)

    companion object {
        const val DEFAULT_CHECKING_MINOR = 184_250L
        const val DEFAULT_RESERVED_MINOR = 55_810L

        fun defaultNotes(): List<QelyaNote> = listOf(
            QelyaNote(
                id = "note_default_1",
                text = "Réserver les billets Shinkansen Tokyo → Kyoto",
                done = false,
                pinned = true,
                createdAtMs = 1_766_600_000_000L
            ),
            QelyaNote(
                id = "note_default_2",
                text = "Valider la maquette Studio Design avec Camille",
                done = false,
                pinned = false,
                createdAtMs = 1_766_590_000_000L
            )
        )

        fun defaultSpendingHistory(): List<SpendingPoint> = listOf(
            SpendingPoint("Lun", 2900L, "Transports"),
            SpendingPoint("Mar", 1850L, "Restauration"),
            SpendingPoint("Mer", 4200L, "Courses"),
            SpendingPoint("Jeu", 1400L, "Restauration"),
            SpendingPoint("Ven", 3650L, "Sorties"),
            SpendingPoint("Sam", 2400L, "Loisirs"),
            SpendingPoint("Dim", 950L, "Café")
        )
    }
}

/**
 * Persistent Local Vault for Qelya v0.5.0.
 *
 * Persists vault balances, subscription protection states, custom routines, autonomy policy,
 * connected apps, recent & pinned generated cards (up to 20 recent + pinned favorites),
 * quiz records, onboarding flag, remote gateway URL, haptic preferences, cached ECB FX rates,
 * and 7-day spending analytics history via SharedPreferences + JSON.
 */
class QelyaLocalStore(
    private val storage: KeyValueStorage
) {
    constructor(context: Context) : this(SharedPrefsKeyValueStorage(context))

    fun loadSnapshot(): QelyaPersistedSnapshot {
        val raw = storage.getString(SNAPSHOT_KEY) ?: return QelyaPersistedSnapshot()
        return runCatching { deserializeSnapshot(raw) }.getOrElse { QelyaPersistedSnapshot() }
    }

    fun saveSnapshot(snapshot: QelyaPersistedSnapshot) {
        val trimmed = snapshot.copy(cardHistory = trimHistory(snapshot.cardHistory))
        storage.putString(SNAPSHOT_KEY, serializeSnapshot(trimmed))
    }

    fun updateSnapshot(transform: (QelyaPersistedSnapshot) -> QelyaPersistedSnapshot): QelyaPersistedSnapshot {
        val updated = transform(loadSnapshot())
        saveSnapshot(updated)
        return updated
    }

    fun clearAll() {
        storage.remove(SNAPSHOT_KEY)
    }

    fun serializeSnapshot(snapshot: QelyaPersistedSnapshot): String {
        val root = JSONObject()
        root.put("version", 1)
        root.put("checking_balance_minor", snapshot.checkingBalanceMinor)
        root.put("reserved_budget_minor", snapshot.reservedBudgetMinor)
        root.put("remaining_to_live_minor", snapshot.remainingToLiveMinor)

        root.put("frozen_subscription_ids", JSONArray(snapshot.frozenSubscriptionIds.toList()))

        val cappedObj = JSONObject()
        snapshot.cappedSubscriptions.forEach { (id, limit) -> cappedObj.put(id, limit) }
        root.put("capped_subscriptions", cappedObj)

        val routinesArr = JSONArray()
        snapshot.customRoutines.forEach { rt ->
            routinesArr.put(
                JSONObject().apply {
                    put("id", rt.id)
                    put("title", rt.title)
                    put("description", rt.description)
                    put("domain", rt.domain.wireKey)
                    put("active", rt.active)
                }
            )
        }
        root.put("custom_routines", routinesArr)

        val routineStatesObj = JSONObject()
        snapshot.routineActiveStates.forEach { (id, active) -> routineStatesObj.put(id, active) }
        root.put("routine_active_states", routineStatesObj)

        root.put("autonomy_global_level", snapshot.autonomyGlobalLevel.coerceIn(0, 3))
        val domainLevelsObj = JSONObject()
        snapshot.autonomyDomainLevels.forEach { (domain, level) ->
            domainLevelsObj.put(domain, level.coerceIn(0, 3))
        }
        root.put("autonomy_domain_levels", domainLevelsObj)

        val appsObj = JSONObject()
        snapshot.connectedAppStates.forEach { (id, connected) -> appsObj.put(id, connected) }
        root.put("connected_app_states", appsObj)

        val historyArr = JSONArray()
        trimHistory(snapshot.cardHistory).forEach { entry ->
            historyArr.put(
                JSONObject().apply {
                    put("id", entry.id)
                    put("card_id", entry.cardId)
                    put("title", entry.title)
                    put("subtitle", entry.subtitle)
                    put("source_label", entry.sourceLabel)
                    put("query", entry.query)
                    put("tone", entry.tone.name)
                    put("timestamp_epoch_ms", entry.timestampEpochMs)
                    put("pinned", entry.pinned)
                }
            )
        }
        root.put("card_history", historyArr)

        root.put("quiz_high_score", snapshot.quizHighScore)
        root.put("quiz_best_streak", snapshot.quizBestStreak)
        root.put("onboarding_completed", snapshot.onboardingCompleted)
        root.put("gateway_url", snapshot.gatewayUrl)
        root.put("haptics_enabled", snapshot.hapticsEnabled)

        val spendingArr = JSONArray()
        snapshot.spendingHistory.takeLast(7).forEach { pt ->
            spendingArr.put(
                JSONObject().apply {
                    put("day_label", pt.dayLabel)
                    put("amount_minor", pt.amountMinor)
                    put("category", pt.category)
                }
            )
        }
        root.put("spending_history", spendingArr)

        val fxObj = JSONObject()
        snapshot.cachedFxRates.forEach { (code, rate) -> fxObj.put(code, rate) }
        root.put("cached_fx_rates", fxObj)
        root.put("cached_fx_date", snapshot.cachedFxDate)

        val notesArr = JSONArray()
        snapshot.notes.forEach { note ->
            notesArr.put(
                JSONObject().apply {
                    put("id", note.id)
                    put("text", note.text)
                    put("done", note.done)
                    put("pinned", note.pinned)
                    put("created_at_ms", note.createdAtMs)
                }
            )
        }
        root.put("notes", notesArr)

        return root.toString()
    }

    fun deserializeSnapshot(rawJson: String): QelyaPersistedSnapshot {
        val root = JSONObject(rawJson)
        val defaults = QelyaPersistedSnapshot()

        val frozenIds = mutableSetOf<String>()
        val frozenArr = root.optJSONArray("frozen_subscription_ids")
        if (frozenArr != null) {
            for (i in 0 until frozenArr.length()) {
                val id = frozenArr.optString(i, "")
                if (id.isNotBlank()) frozenIds.add(id)
            }
        } else {
            frozenIds.addAll(defaults.frozenSubscriptionIds)
        }

        val cappedMap = linkedMapOf<String, Long>()
        val cappedObj = root.optJSONObject("capped_subscriptions")
        if (cappedObj != null) {
            val keys = cappedObj.keys()
            while (keys.hasNext()) {
                val k = keys.next()
                cappedMap[k] = cappedObj.optLong(k, 2500L)
            }
        } else {
            cappedMap.putAll(defaults.cappedSubscriptions)
        }

        val customRoutines = mutableListOf<ProactiveRoutine>()
        val routinesArr = root.optJSONArray("custom_routines")
        if (routinesArr != null) {
            for (i in 0 until routinesArr.length()) {
                val obj = routinesArr.optJSONObject(i) ?: continue
                customRoutines.add(
                    ProactiveRoutine(
                        id = obj.optString("id", "rt_custom_$i"),
                        title = obj.optString("title", ""),
                        description = obj.optString("description", ""),
                        domain = AutonomyDomain.fromWire(obj.optString("domain", "proactive")),
                        active = obj.optBoolean("active", true)
                    )
                )
            }
        }

        val routineStates = linkedMapOf<String, Boolean>()
        root.optJSONObject("routine_active_states")?.let { obj ->
            val keys = obj.keys()
            while (keys.hasNext()) {
                val k = keys.next()
                routineStates[k] = obj.optBoolean(k, true)
            }
        }

        val domainLevels = linkedMapOf<String, Int>()
        root.optJSONObject("autonomy_domain_levels")?.let { obj ->
            val keys = obj.keys()
            while (keys.hasNext()) {
                val k = keys.next()
                domainLevels[k] = obj.optInt(k, AutonomyLevel.ASK_EVERY_TIME.level).coerceIn(0, 3)
            }
        }

        val appStates = linkedMapOf<String, Boolean>()
        root.optJSONObject("connected_app_states")?.let { obj ->
            val keys = obj.keys()
            while (keys.hasNext()) {
                val k = keys.next()
                appStates[k] = obj.optBoolean(k, true)
            }
        }

        val history = mutableListOf<CardHistoryEntry>()
        root.optJSONArray("card_history")?.let { arr ->
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val toneRaw = obj.optString("tone", SemanticTone.ACTION.name)
                val tone = runCatching { SemanticTone.valueOf(toneRaw) }.getOrDefault(SemanticTone.ACTION)
                history.add(
                    CardHistoryEntry(
                        id = obj.optString("id", "hist_$i"),
                        cardId = obj.optLong("card_id", i.toLong()),
                        title = obj.optString("title", "Carte Qelya"),
                        subtitle = obj.optString("subtitle", ""),
                        sourceLabel = obj.optString("source_label", "Qelya"),
                        query = obj.optString("query", obj.optString("title", "")),
                        tone = tone,
                        timestampEpochMs = obj.optLong("timestamp_epoch_ms", 0L),
                        pinned = obj.optBoolean("pinned", false)
                    )
                )
            }
        }

        val spending = mutableListOf<SpendingPoint>()
        root.optJSONArray("spending_history")?.let { arr ->
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                spending.add(
                    SpendingPoint(
                        dayLabel = obj.optString("day_label", "J${i + 1}"),
                        amountMinor = max(0L, obj.optLong("amount_minor", 0L)),
                        category = obj.optString("category", "Quotidien")
                    )
                )
            }
        }

        val fxRates = linkedMapOf<String, Double>()
        root.optJSONObject("cached_fx_rates")?.let { obj ->
            val keys = obj.keys()
            while (keys.hasNext()) {
                val k = keys.next()
                val v = obj.optDouble(k, Double.NaN)
                if (!v.isNaN() && v > 0.0) fxRates[k.uppercase(Locale.US)] = v
            }
        }

        val notesList = if (root.has("notes")) {
            val parsed = mutableListOf<QelyaNote>()
            root.optJSONArray("notes")?.let { arr ->
                for (i in 0 until arr.length()) {
                    val obj = arr.optJSONObject(i) ?: continue
                    val text = obj.optString("text", "").trim()
                    if (text.isEmpty()) continue
                    parsed.add(
                        QelyaNote(
                            id = obj.optString("id", "note_$i"),
                            text = text,
                            done = obj.optBoolean("done", false),
                            pinned = obj.optBoolean("pinned", false),
                            createdAtMs = obj.optLong("created_at_ms", 0L)
                        )
                    )
                }
            }
            parsed
        } else {
            QelyaPersistedSnapshot.defaultNotes()
        }

        return QelyaPersistedSnapshot(
            checkingBalanceMinor = root.optLong("checking_balance_minor", defaults.checkingBalanceMinor),
            reservedBudgetMinor = root.optLong("reserved_budget_minor", defaults.reservedBudgetMinor),
            frozenSubscriptionIds = frozenIds,
            cappedSubscriptions = cappedMap,
            customRoutines = customRoutines,
            routineActiveStates = routineStates,
            autonomyGlobalLevel = root.optInt("autonomy_global_level", defaults.autonomyGlobalLevel).coerceIn(0, 3),
            autonomyDomainLevels = domainLevels,
            connectedAppStates = appStates,
            cardHistory = trimHistory(history),
            quizHighScore = max(0, root.optInt("quiz_high_score", 0)),
            quizBestStreak = max(0, root.optInt("quiz_best_streak", 0)),
            onboardingCompleted = root.optBoolean("onboarding_completed", true),
            gatewayUrl = root.optString("gateway_url", ""),
            hapticsEnabled = root.optBoolean("haptics_enabled", true),
            spendingHistory = if (spending.isNotEmpty()) spending else QelyaPersistedSnapshot.defaultSpendingHistory(),
            cachedFxRates = fxRates,
            cachedFxDate = root.optString("cached_fx_date", ""),
            notes = notesList
        )
    }

    companion object {
        private const val SNAPSHOT_KEY = "qelya_snapshot_json_v1"
        const val MAX_RECENT_HISTORY_CARDS = 20

        fun appendCardHistory(
            existing: List<CardHistoryEntry>,
            newEntry: CardHistoryEntry
        ): List<CardHistoryEntry> {
            val match = existing.firstOrNull {
                it.title.equals(newEntry.title, ignoreCase = true) &&
                    it.query.equals(newEntry.query, ignoreCase = true)
            }
            val merged = if (match != null) {
                newEntry.copy(id = match.id, pinned = match.pinned)
            } else {
                newEntry
            }
            val remaining = existing.filterNot { it.id == merged.id }
            return trimHistory(listOf(merged) + remaining)
        }

        fun trimHistory(entries: List<CardHistoryEntry>): List<CardHistoryEntry> {
            val pinned = entries.filter { it.pinned }.sortedByDescending { it.timestampEpochMs }
            val unpinned = entries.filterNot { it.pinned }
                .sortedByDescending { it.timestampEpochMs }
                .take(MAX_RECENT_HISTORY_CARDS)
            return (pinned + unpinned).distinctBy { it.id }
        }

        fun computeCategoryBreakdown(points: List<SpendingPoint>): List<SpendingCategoryBreakdown> {
            val total = points.sumOf { max(0L, it.amountMinor) }
            if (total <= 0L) return emptyList()
            return points
                .groupBy { it.category }
                .map { (category, group) ->
                    val sum = group.sumOf { max(0L, it.amountMinor) }
                    SpendingCategoryBreakdown(
                        category = category,
                        amountMinor = sum,
                        ratio = sum.toFloat() / total.toFloat()
                    )
                }
                .sortedByDescending { it.amountMinor }
        }
    }
}
