package os.liquidcards

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import os.liquidcards.core.ActiveSurface
import os.liquidcards.core.InMemoryKeyValueStorage
import os.liquidcards.core.IntentRoute
import os.liquidcards.core.LiquidCoreStore
import os.liquidcards.core.LocalLiquidCoreBridge
import os.liquidcards.core.PrimitiveNode
import os.liquidcards.core.QelyaIntentRouter
import os.liquidcards.core.QelyaLiveDataService
import os.liquidcards.core.QelyaLocalStore
import os.liquidcards.core.QelyaNote
import os.liquidcards.core.QelyaPersistedSnapshot
import os.liquidcards.core.VerifiedPayTriggerData
import os.liquidcards.security.PaymentChallengeSigner
import os.liquidcards.security.SignedPaymentChallenge

@OptIn(ExperimentalCoroutinesApi::class)
class QelyaLivingIntelligenceV7Test {

    private val fakeSigner = object : PaymentChallengeSigner {
        override fun canonicalDigest(challenge: VerifiedPayTriggerData): ByteArray = ByteArray(32) { 0x70 }
        override suspend fun signPaymentChallenge(challenge: VerifiedPayTriggerData): SignedPaymentChallenge =
            SignedPaymentChallenge(
                keyId = "test.v7.ed25519",
                publicKeyHex = "a".repeat(64),
                digestHex = "b".repeat(64),
                signatureHex = "c".repeat(128),
                hardwareBacked = "UnitTest"
            )
    }

    private fun createOfflineStore(
        storage: InMemoryKeyValueStorage = InMemoryKeyValueStorage(),
        timerScope: TestScope? = null
    ): LiquidCoreStore {
        val bridge = LocalLiquidCoreBridge(liveData = QelyaLiveDataService(enableNetwork = false))
        return if (timerScope != null) {
            LiquidCoreStore(
                bridge = bridge,
                signer = fakeSigner,
                localStore = QelyaLocalStore(storage),
                timerScope = timerScope
            )
        } else {
            LiquidCoreStore(
                bridge = bridge,
                signer = fakeSigner,
                localStore = QelyaLocalStore(storage)
            )
        }
    }

    // MARK: - 1. Critical v0.6.0/v0.7.0 Launch Invariant & Version Metadata

    @Test
    fun emptyLaunchInvariantPreservedInV7WithDefaultNotesMarketsAndTimer() = runTest {
        val store = createOfflineStore()
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
        assertTrue(store.state.value.onboardingCompleted)
        assertNull(store.state.value.activeEphemeralCard)
        assertEquals("EUR", store.state.value.marketsCurrency)
        assertEquals(3, store.state.value.marketAssets.size)
        assertTrue(store.state.value.notes.isNotEmpty())
        assertFalse(store.state.value.timerState.isRunning)

        store.hydrateFromCore()
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
        assertTrue(store.state.value.onboardingCompleted)
        assertNull(store.state.value.activeEphemeralCard)
    }

    @Test
    fun userAgentAndNewActiveSurfaceHistoryNavigationWorkCleanly() = runTest {
        assertTrue(QelyaLiveDataService.USER_AGENT.startsWith("QelyaAndroid/0.7.0"))

        val store = createOfflineStore()
        store.hydrateFromCore()

        store.openSurface(ActiveSurface.Markets)
        store.openSurface(ActiveSurface.Notes)
        store.openSurface(ActiveSurface.Timer(initialSeconds = 180, label = "Thé"))

        assertEquals(ActiveSurface.Timer(180, "Thé"), store.state.value.activeSurface)
        assertEquals(listOf(ActiveSurface.Markets, ActiveSurface.Notes), store.state.value.surfaceHistory)

        store.navigateBackSurface()
        assertEquals(ActiveSurface.Notes, store.state.value.activeSurface)
        store.navigateBackSurface()
        assertEquals(ActiveSurface.Markets, store.state.value.activeSurface)
        store.navigateBackSurface()
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
    }

    // MARK: - 2. Natural French Duration & Timer / Pomodoro / Stopwatch Engine

    @Test
    fun naturalFrenchDurationParserHandlesMinutesSecondsHoursAndCompounds() {
        assertEquals(300, QelyaIntentRouter.parseDurationSeconds("minuteur 5 min"))
        assertEquals(90, QelyaIntentRouter.parseDurationSeconds("timer 90 sec"))
        assertEquals(5400, QelyaIntentRouter.parseDurationSeconds("minuteur 1h30"))
        assertEquals(5400, QelyaIntentRouter.parseDurationSeconds("minuteur 1 h 30"))
        assertEquals(150, QelyaIntentRouter.parseDurationSeconds("minuteur 2 min 30"))
        assertEquals(45, QelyaIntentRouter.parseDurationSeconds("45s"))
        assertEquals(7200, QelyaIntentRouter.parseDurationSeconds("2 heures"))
        assertNull(QelyaIntentRouter.parseDurationSeconds("bonjour monde"))
    }

    @Test
    fun timerIntentParserHandlesMinuteurPomodoroStopwatchAndCustomLabel() {
        val fiveMin = QelyaIntentRouter.parseTimerIntent("minuteur 5 min")
        assertNotNull(fiveMin)
        assertEquals(300, fiveMin!!.seconds)
        assertFalse(fiveMin.isStopwatch)

        val ninetySec = QelyaIntentRouter.parseTimerIntent("timer 90 sec")
        assertNotNull(ninetySec)
        assertEquals(90, ninetySec!!.seconds)

        val hourHalf = QelyaIntentRouter.parseTimerIntent("minuteur 1h30")
        assertNotNull(hourHalf)
        assertEquals(5400, hourHalf!!.seconds)

        val pomodoro = QelyaIntentRouter.parseTimerIntent("pomodoro")
        assertNotNull(pomodoro)
        assertEquals(1500, pomodoro!!.seconds)
        assertTrue(pomodoro.label.contains("Pomodoro"))

        val chrono = QelyaIntentRouter.parseTimerIntent("chrono")
        assertNotNull(chrono)
        assertTrue(chrono!!.isStopwatch)
        assertEquals(0, chrono.seconds)

        val pasta = QelyaIntentRouter.parseTimerIntent("minuteur 10 min pâtes")
        assertNotNull(pasta)
        assertEquals(600, pasta!!.seconds)
        assertEquals("Pâtes", pasta.label)
    }

    @Test
    fun timerStoreTickerCountsDownCompletesAndCancelsCleanlyOnClear() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        val tickerScope = TestScope(dispatcher)
        val store = createOfflineStore(timerScope = tickerScope)
        store.hydrateFromCore()

        store.submitIntent("timer 3 sec")
        val surface = store.state.value.activeSurface as? ActiveSurface.Timer
        assertNotNull(surface)
        assertEquals(3, surface!!.initialSeconds)
        assertTrue(store.state.value.timerState.isRunning)
        assertEquals(3, store.state.value.timerState.remainingSeconds)

        tickerScope.advanceTimeBy(2000L)
        tickerScope.runCurrent()
        assertEquals(1, store.state.value.timerState.remainingSeconds)
        assertTrue(store.state.value.timerState.isRunning)

        tickerScope.advanceTimeBy(1000L)
        tickerScope.runCurrent()
        assertEquals(0, store.state.value.timerState.remainingSeconds)
        assertFalse(store.state.value.timerState.isRunning)
        assertTrue(store.state.value.timerState.completed)
        assertTrue(store.state.value.statusNotice.orEmpty().contains("terminé"))

        // Start a fresh timer and verify clearSurface cleanly stops it
        store.submitIntent("minuteur 5 min")
        assertTrue(store.state.value.timerState.isRunning)
        store.clearSurface()
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
        assertFalse(store.state.value.timerState.isRunning)
        val frozenRemaining = store.state.value.timerState.remainingSeconds
        tickerScope.advanceTimeBy(3000L)
        tickerScope.runCurrent()
        assertEquals(frozenRemaining, store.state.value.timerState.remainingSeconds)
    }

    @Test
    fun timerStoreStopwatchCountsUpAndResetsCleanly() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        val tickerScope = TestScope(dispatcher)
        val store = createOfflineStore(timerScope = tickerScope)
        store.hydrateFromCore()

        store.submitIntent("chrono")
        assertTrue(store.state.value.activeSurface is ActiveSurface.Timer)
        assertTrue(store.state.value.timerState.isStopwatch)
        assertTrue(store.state.value.timerState.isRunning)

        tickerScope.advanceTimeBy(4000L)
        tickerScope.runCurrent()
        assertEquals(4, store.state.value.timerState.remainingSeconds)

        store.resetTimer()
        assertEquals(0, store.state.value.timerState.remainingSeconds)
        assertFalse(store.state.value.timerState.isRunning)
    }

    @Test
    fun timerStoreControlsStartPauseAddSecondsAndSelectPreset() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        val tickerScope = TestScope(dispatcher)
        val store = createOfflineStore(timerScope = tickerScope)

        store.selectTimerPreset(seconds = 600, label = "Cuisson")
        assertEquals(600, store.state.value.timerState.totalSeconds)
        assertEquals(600, store.state.value.timerState.remainingSeconds)
        assertFalse(store.state.value.timerState.isRunning)

        store.addTimerSeconds(120)
        assertEquals(720, store.state.value.timerState.remainingSeconds)
        assertEquals(720, store.state.value.timerState.totalSeconds)

        store.startOrPauseTimer()
        assertTrue(store.state.value.timerState.isRunning)
        tickerScope.advanceTimeBy(2000L)
        tickerScope.runCurrent()
        assertEquals(718, store.state.value.timerState.remainingSeconds)

        store.startOrPauseTimer()
        assertFalse(store.state.value.timerState.isRunning)
        store.dispose()
    }

    // MARK: - 3. Persistent Smart Notes Vault

    @Test
    fun quickNoteCaptureSavesNoteImmediatelyAndOpensNotesSurface() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        store.submitIntent("note : acheter du lait")
        assertEquals(ActiveSurface.Notes, store.state.value.activeSurface)
        assertTrue(store.state.value.notes.any { it.text == "Acheter du lait" })

        store.clearSurface()
        store.submitIntent("note rappeler Dr Martin")
        assertEquals(ActiveSurface.Notes, store.state.value.activeSurface)
        assertTrue(store.state.value.notes.any { it.text == "Rappeler Dr Martin" })

        store.clearSurface()
        store.submitIntent("mes notes")
        assertEquals(ActiveSurface.Notes, store.state.value.activeSurface)

        // Split bill ("partager la note") must NOT be hijacked by Notes!
        assertNull(QelyaIntentRouter.parseQuickNoteCapture("partager la note"))
        assertEquals(IntentRoute.Generated, QelyaIntentRouter.classify("partager la note"))
    }

    @Test
    fun notesCrudToggleDonePinDeleteAndPersistenceAcrossRestart() = runTest {
        val storage = InMemoryKeyValueStorage()
        val firstStore = createOfflineStore(storage = storage)
        firstStore.hydrateFromCore()

        firstStore.addNote("Acheter du café en grain")
        val added = firstStore.state.value.notes.first { it.text == "Acheter du café en grain" }
        assertFalse(added.done)
        assertFalse(added.pinned)

        firstStore.toggleNotePin(added.id)
        assertTrue(firstStore.state.value.notes.first { it.id == added.id }.pinned)
        assertEquals(added.id, firstStore.state.value.notes.first().id)

        firstStore.toggleNoteDone(added.id)
        assertTrue(firstStore.state.value.notes.first { it.id == added.id }.done)

        // Restart store with same underlying storage and verify persistence
        val restarted = createOfflineStore(storage = storage)
        restarted.hydrateFromCore()
        val restored = restarted.state.value.notes.firstOrNull { it.id == added.id }
        assertNotNull(restored)
        assertEquals("Acheter du café en grain", restored!!.text)
        assertTrue(restored.pinned)
        assertTrue(restored.done)

        // Delete all notes and confirm empty state persists cleanly (not replaced by defaults)
        restarted.state.value.notes.map { it.id }.forEach { restarted.deleteNote(it) }
        assertTrue(restarted.state.value.notes.isEmpty())

        val thirdStore = createOfflineStore(storage = storage)
        thirdStore.hydrateFromCore()
        assertTrue(thirdStore.state.value.notes.isEmpty())
    }

    @Test
    fun localStoreDirectJsonRoundTripsNotesList() {
        val localStore = QelyaLocalStore(InMemoryKeyValueStorage())
        val notes = listOf(
            QelyaNote("n1", "Préparer démo v0.7", done = false, pinned = true, createdAtMs = 1000L),
            QelyaNote("n2", "Envoyer le lien APK", done = true, pinned = false, createdAtMs = 2000L)
        )
        localStore.saveSnapshot(QelyaPersistedSnapshot(notes = notes))
        val loaded = localStore.loadSnapshot()
        assertEquals(2, loaded.notes.size)
        assertEquals("Préparer démo v0.7", loaded.notes[0].text)
        assertTrue(loaded.notes[0].pinned)
        assertTrue(loaded.notes[1].done)
    }

    // MARK: - 4. Live Public Feeds: CoinGecko Markets, Franceinfo RSS, MyMemory Translator

    @Test
    fun coinGeckoMarketsJsonParserProducesLiveAssetsWithSevenPointSparklines() {
        val sampleJson = """
            {
              "bitcoin": { "eur": 91250.5, "usd": 98740.0, "eur_24h_change": 3.12 },
              "ethereum": { "eur": 3340.2, "usd": 3612.8, "eur_24h_change": -1.45 },
              "solana": { "eur": 195.8, "usd": 211.9, "eur_24h_change": 5.67 }
            }
        """.trimIndent()

        val parsed = QelyaLiveDataService.parseCoinGeckoMarketsJson(sampleJson)
        assertEquals(3, parsed.size)
        assertEquals("BTC", parsed[0].symbol)
        assertEquals("Bitcoin", parsed[0].name)
        assertEquals(91250.5, parsed[0].priceEur, 1e-4)
        assertEquals(98740.0, parsed[0].priceUsd, 1e-4)
        assertEquals(3.12, parsed[0].change24hPct, 1e-4)
        assertEquals(7, parsed[0].sparkline.size)
        assertTrue(parsed[0].isLive)

        assertEquals("ETH", parsed[1].symbol)
        assertEquals(-1.45, parsed[1].change24hPct, 1e-4)
        assertEquals("SOL", parsed[2].symbol)
        assertEquals(7, parsed[2].sparkline.size)
    }

    @Test
    fun marketsSurfaceRoutingOfflineFallbackAndCurrencyToggle() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        listOf("crypto", "bitcoin", "btc", "ethereum", "solana", "marchés", "bourse").forEach { q ->
            store.clearSurface()
            store.submitIntent(q)
            assertEquals("Expected Markets for '$q'", ActiveSurface.Markets, store.state.value.activeSurface)
            assertEquals(3, store.state.value.marketAssets.size)
            assertFalse(store.state.value.isMarketsLoading)
        }

        store.toggleMarketsCurrency()
        assertEquals("USD", store.state.value.marketsCurrency)
        store.toggleMarketsCurrency()
        assertEquals("EUR", store.state.value.marketsCurrency)

        // Knowledge question about Bitcoin must stay KnowledgeCard, not Markets surface
        assertEquals(IntentRoute.Generated, QelyaIntentRouter.classify("c'est quoi le bitcoin ?"))
    }

    @Test
    fun franceinfoRssXmlParserHandlesCdataHtmlEntitiesAndMaxItems() {
        val sampleRss = """
            <?xml version="1.0" encoding="UTF-8"?>
            <rss version="2.0"><channel>
              <item>
                <title><![CDATA[Transport &amp; mobilité : la ligne 14 bat un record]]></title>
                <description><![CDATA[<p>Plus d&apos;un million de voyageurs par jour sur la ligne automatisée.</p>]]></description>
                <pubDate>Fri, 25 Dec 2026 14:25:00 +0100</pubDate>
                <link>https://www.francetvinfo.fr/article-1</link>
              </item>
              <item>
                <title>Économie : rebond des investissements tech en Europe</title>
                <description>Les jeunes pousses européennes lèvent davantage au quatrième trimestre.</description>
                <pubDate>Fri, 25 Dec 2026 12:10:00 +0100</pubDate>
                <link>https://www.francetvinfo.fr/article-2</link>
              </item>
            </channel></rss>
        """.trimIndent()

        val items = QelyaLiveDataService.parseFranceinfoRssXml(sampleRss, maxItems = 5)
        assertEquals(2, items.size)
        assertEquals("Transport & mobilité : la ligne 14 bat un record", items[0].title)
        assertEquals("Plus d'un million de voyageurs par jour sur la ligne automatisée.", items[0].summary)
        assertEquals("Aujourd'hui · 14h25", items[0].publishedAt)
        assertTrue(items[0].isLive)
        assertEquals("Économie : rebond des investissements tech en Europe", items[1].title)
    }

    @Test
    fun newsIntentRoutesToLiveOrOfflineFranceinfoCard() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        listOf("actualités", "news", "quoi de neuf").forEach { q ->
            store.submitIntent(q)
            val surface = store.state.value.activeSurface as? ActiveSurface.Generated
            assertNotNull("Expected Generated news card for '$q'", surface)
            assertTrue(surface!!.card.title.contains("Actualités"))
            val listNode = surface.card.nodes.filterIsInstance<PrimitiveNode.FilteredList>().firstOrNull()
            assertNotNull(listNode)
            assertTrue(listNode!!.data.items.size >= 4)
        }
    }

    @Test
    fun translationIntentParserAndMyMemoryJsonParser() {
        val qEn = QelyaLiveDataService.parseTranslationIntent("traduis bonjour en anglais")
        assertEquals("bonjour", qEn.sourceText)
        assertEquals("fr", qEn.sourceLang)
        assertEquals("en", qEn.targetLang)
        assertEquals("Anglais", qEn.targetLangLabel)

        val qJa = QelyaLiveDataService.parseTranslationIntent("traduis merci beaucoup en japonais")
        assertEquals("merci beaucoup", qJa.sourceText)
        assertEquals("ja", qJa.targetLang)

        val qAr = QelyaLiveDataService.parseTranslationIntent("comment dit-on bonsoir en arabe ?")
        assertEquals("bonsoir", qAr.sourceText)
        assertEquals("ar", qAr.targetLang)

        val liveJson = """{"responseData":{"translatedText":"Good morning &amp; welcome"},"responseStatus":200}"""
        val parsed = QelyaLiveDataService.parseMyMemoryJson(liveJson, qEn)
        assertNotNull(parsed)
        assertEquals("Good morning & welcome", parsed!!.translatedText)
        assertTrue(parsed.isLive)

        val warningJson = """{"responseData":{"translatedText":"MYMEMORY WARNING: YOU USED ALL AVAILABLE FREE TRANSLATIONS"}}"""
        assertNull(QelyaLiveDataService.parseMyMemoryJson(warningJson, qEn))
    }

    @Test
    fun offlineTranslatorDictionaryCoversAllSixLanguagesAndGeneratesCard() = runTest {
        val targets = mapOf(
            "anglais" to "Hello",
            "espagnol" to "Hola",
            "allemand" to "Hallo",
            "italien" to "Buongiorno",
            "japonais" to "こんにちは",
            "arabe" to "مرحباً"
        )
        val store = createOfflineStore()
        store.hydrateFromCore()

        targets.forEach { (lang, expectedSubstr) ->
            store.submitIntent("traduis bonjour en $lang")
            val surface = store.state.value.activeSurface as? ActiveSurface.Generated
            assertNotNull(surface)
            val stat = surface!!.card.nodes.filterIsInstance<PrimitiveNode.HeaderStat>().first()
            assertTrue("Expected '$expectedSubstr' in '${stat.data.value}'", stat.data.value.contains(expectedSubstr))
        }
    }

    // MARK: - 5. Rich Travel Itinerary & Interactive Recipe Generative Cards

    @Test
    fun travelItineraryCardsIncludeWeatherBudgetAndMultiDayTable() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        listOf(
            "voyage à Tokyo" to "Tokyo",
            "week-end à Rome" to "Rome",
            "itinéraire Lisbonne" to "Lisbonne",
            "voyage à Barcelone" to "Barcelone"
        ).forEach { (prompt, expectedCity) ->
            store.submitIntent(prompt)
            val surface = store.state.value.activeSurface as? ActiveSurface.Generated
            assertNotNull("Expected Travel card for '$prompt'", surface)
            assertTrue(surface!!.card.title.contains(expectedCity))
            assertTrue(surface.card.nodes.any { it is PrimitiveNode.HeaderStat })
            assertTrue(surface.card.nodes.any { it is PrimitiveNode.WeatherWidget })
            val table = surface.card.nodes.filterIsInstance<PrimitiveNode.DataTable>().firstOrNull()
            assertNotNull(table)
            assertEquals(3, table!!.data.rows.size)
        }

        // Preserve Transit card for "rer itinéraire" and Knowledge card for "guide tokyo"
        store.submitIntent("rer itinéraire")
        val transit = (store.state.value.activeSurface as ActiveSurface.Generated).card
        assertTrue(transit.nodes.any { it is PrimitiveNode.TimeSlotPicker })

        store.submitIntent("guide tokyo")
        val guide = (store.state.value.activeSurface as ActiveSurface.Generated).card
        assertTrue(guide.nodes.any { it is PrimitiveNode.KnowledgeCard })
    }

    @Test
    fun recipeCardsIncludeIngredientsStepsAndCookingTimerChip() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        listOf(
            "recette carbonara" to "Carbonara",
            "recette thiéboudienne" to "Thiéboudienne",
            "recette crêpes" to "Crêpes",
            "recette ratatouille" to "Ratatouille"
        ).forEach { (prompt, expectedTitlePart) ->
            store.submitIntent(prompt)
            val surface = store.state.value.activeSurface as? ActiveSurface.Generated
            assertNotNull("Expected Recipe card for '$prompt'", surface)
            assertTrue(surface!!.card.title.contains(expectedTitlePart, ignoreCase = true))
            val ingredients = surface.card.nodes.filterIsInstance<PrimitiveNode.FilteredList>().firstOrNull()
            assertNotNull(ingredients)
            assertTrue(ingredients!!.data.items.size >= 4)
            val steps = surface.card.nodes.filterIsInstance<PrimitiveNode.DataTable>().firstOrNull()
            assertNotNull(steps)
            assertTrue(steps!!.data.rows.size >= 4)
            val chips = surface.card.nodes.filterIsInstance<PrimitiveNode.ActionChipRow>().firstOrNull()
            assertNotNull(chips)
            assertTrue(chips!!.chips.any { it.intentCommand.startsWith("minuteur ") })
        }
    }

    // MARK: - 6. Conversational Contextual Follow-Up Resolution

    @Test
    fun contextualFollowUpOnWeatherCardUpdatesCityLive() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        store.submitIntent("météo Paris")
        val parisWx = (store.state.value.activeSurface as ActiveSurface.Generated)
            .card.nodes.filterIsInstance<PrimitiveNode.WeatherWidget>().first()
        assertEquals("Paris", parisWx.data.city)

        store.submitIntent("et à Dakar ?")
        val dakarWx = (store.state.value.activeSurface as ActiveSurface.Generated)
            .card.nodes.filterIsInstance<PrimitiveNode.WeatherWidget>().first()
        assertEquals("Dakar", dakarWx.data.city)

        store.submitIntent("et Lyon ?")
        val lyonWx = (store.state.value.activeSurface as ActiveSurface.Generated)
            .card.nodes.filterIsInstance<PrimitiveNode.WeatherWidget>().first()
        assertEquals("Lyon", lyonWx.data.city)
    }

    @Test
    fun contextualFollowUpOnTimerControlsAddPauseResumeAndReset() = runTest {
        val dispatcher = StandardTestDispatcher(testScheduler)
        val tickerScope = TestScope(dispatcher)
        val store = createOfflineStore(timerScope = tickerScope)
        store.hydrateFromCore()

        store.submitIntent("minuteur 5 min")
        assertEquals(300, store.state.value.timerState.remainingSeconds)
        assertTrue(store.state.value.timerState.isRunning)

        store.submitIntent("ajoute 2 minutes")
        assertTrue(store.state.value.activeSurface is ActiveSurface.Timer)
        assertEquals(420, store.state.value.timerState.remainingSeconds)

        store.submitIntent("pause")
        assertFalse(store.state.value.timerState.isRunning)

        store.submitIntent("reprends")
        assertTrue(store.state.value.timerState.isRunning)

        store.submitIntent("reset")
        assertTrue(store.state.value.activeSurface is ActiveSurface.Timer)
        assertFalse(store.state.value.timerState.isRunning)
        assertEquals(store.state.value.timerState.totalSeconds, store.state.value.timerState.remainingSeconds)

        store.dispose()
    }

    @Test
    fun contextualFollowUpOnMarketsTogglesDollarsAndEuros() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        store.submitIntent("marchés crypto")
        assertEquals(ActiveSurface.Markets, store.state.value.activeSurface)
        assertEquals("EUR", store.state.value.marketsCurrency)

        store.submitIntent("en dollars")
        assertEquals(ActiveSurface.Markets, store.state.value.activeSurface)
        assertEquals("USD", store.state.value.marketsCurrency)

        store.submitIntent("en euros")
        assertEquals(ActiveSurface.Markets, store.state.value.activeSurface)
        assertEquals("EUR", store.state.value.marketsCurrency)
    }

    @Test
    fun contextualFollowUpOnBankFreezesAndUnfreezesSubscriptionsLive() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        store.submitIntent("mon compte")
        assertEquals(ActiveSurface.Bank, store.state.value.activeSurface)
        assertFalse(store.state.value.vaultState.subscriptions.first { it.id == "sub_netflix" }.status.isFrozen)
        val reservedBefore = store.state.value.vaultState.reservedBudgetMinor

        store.submitIntent("gèle Netflix")
        assertEquals(ActiveSurface.Bank, store.state.value.activeSurface)
        assertTrue(store.state.value.vaultState.subscriptions.first { it.id == "sub_netflix" }.status.isFrozen)
        assertTrue(store.state.value.vaultState.reservedBudgetMinor < reservedBefore)

        store.submitIntent("dégèle Netflix")
        assertEquals(ActiveSurface.Bank, store.state.value.activeSurface)
        assertFalse(store.state.value.vaultState.subscriptions.first { it.id == "sub_netflix" }.status.isFrozen)
        assertEquals(reservedBefore, store.state.value.vaultState.reservedBudgetMinor)
    }

    @Test
    fun contextualFollowUpOnNotesAppendsNoteDirectly() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        store.submitIntent("mes notes")
        assertEquals(ActiveSurface.Notes, store.state.value.activeSurface)
        val countBefore = store.state.value.notes.size

        store.submitIntent("ajoute acheter du café")
        assertEquals(ActiveSurface.Notes, store.state.value.activeSurface)
        assertEquals(countBefore + 1, store.state.value.notes.size)
        assertTrue(store.state.value.notes.any { it.text == "Acheter du café" })
    }
}
