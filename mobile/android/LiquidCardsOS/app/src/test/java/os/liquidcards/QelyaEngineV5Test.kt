package os.liquidcards

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import os.liquidcards.core.AutonomyDomain
import os.liquidcards.core.AutonomyLevel
import os.liquidcards.core.CardHistoryEntry
import os.liquidcards.core.FxRateSnapshot
import os.liquidcards.core.InMemoryKeyValueStorage
import os.liquidcards.core.LiquidCoreStore
import os.liquidcards.core.LocalLiquidCoreBridge
import os.liquidcards.core.PermissionDecision
import os.liquidcards.core.PermissionStatus
import os.liquidcards.core.PrimitiveNode
import os.liquidcards.core.ProactiveRoutine
import os.liquidcards.core.QelyaLiveDataService
import os.liquidcards.core.QelyaLocalStore
import os.liquidcards.core.QelyaMathAndFxEngine
import os.liquidcards.core.QelyaPersistedSnapshot
import os.liquidcards.core.QelyaQuizEngine
import os.liquidcards.core.QuizCategory
import os.liquidcards.core.SpendingPoint
import os.liquidcards.core.VerifiedPayTriggerData
import os.liquidcards.core.VirtualCardStatus
import os.liquidcards.design.SemanticTone
import os.liquidcards.security.PaymentChallengeSigner
import os.liquidcards.security.SignedPaymentChallenge

class QelyaEngineV5Test {

    private val fakeSigner = object : PaymentChallengeSigner {
        override fun canonicalDigest(challenge: VerifiedPayTriggerData): ByteArray = ByteArray(32) { 0x24 }
        override suspend fun signPaymentChallenge(challenge: VerifiedPayTriggerData): SignedPaymentChallenge =
            SignedPaymentChallenge(
                keyId = "test.v5.ed25519",
                publicKeyHex = "a".repeat(64),
                digestHex = "b".repeat(64),
                signatureHex = "c".repeat(128),
                hardwareBacked = "UnitTest"
            )
    }

    private fun offlineBridge(): LocalLiquidCoreBridge =
        LocalLiquidCoreBridge(liveData = QelyaLiveDataService(enableNetwork = false))

    // MARK: - 1. Math Evaluator & Smart French Calculators

    @Test
    fun mathEvaluatorHandlesPrecedenceParenthesesAndFrenchFormatting() {
        assertEquals(2940.0, QelyaMathAndFxEngine.evaluateExpression("2450 * 1.2"), 1e-6)
        assertEquals(2940.0, QelyaMathAndFxEngine.evaluateExpression("2450 × 1,2"), 1e-6)
        assertEquals(50.0, QelyaMathAndFxEngine.evaluateExpression("(120 + 80) ÷ 4"), 1e-6)
        assertEquals(31.0, QelyaMathAndFxEngine.evaluateExpression("-5 + 12 * 3"), 1e-6)
        assertEquals(10.0, QelyaMathAndFxEngine.evaluateExpression("100 % 30"), 1e-6)
        assertEquals(115.2, QelyaMathAndFxEngine.evaluateExpression("640 * 18%"), 1e-6)
    }

    @Test(expected = IllegalArgumentException::class)
    fun mathEvaluatorRejectsDivisionByZero() {
        QelyaMathAndFxEngine.evaluateExpression("42 / (5 - 5)")
    }

    @Test
    fun smartFrenchPercentageLoanAndTipCalculatorsWorkAccurately() {
        val pct = QelyaMathAndFxEngine.resolveCalculation("18% de 640")
        assertNotNull(pct)
        assertEquals("percent", pct!!.mode)
        assertTrue(pct.resultDisplay.contains("115,2"))

        val loan = QelyaMathAndFxEngine.resolveCalculation("prêt 250000 20 ans")
        assertNotNull(loan)
        assertEquals("loan", loan!!.mode)
        assertEquals(3, loan.sliders.size)
        assertTrue(loan.resultDisplay.contains("1") && loan.resultDisplay.contains("437"))

        val tip = QelyaMathAndFxEngine.resolveCalculation("pourboire 86€ à 4")
        assertNotNull(tip)
        assertEquals("tip", tip!!.mode)
        assertEquals(3, tip.sliders.size)
        assertTrue(tip.resultDisplay.contains("23,65"))
    }

    // MARK: - 2. Live ECB FX Parser & Currency Conversion

    @Test
    fun frankfurterJsonParserAndMultiCurrencyConversion() {
        val sampleJson = """
            {
              "amount": 1.0,
              "base": "EUR",
              "date": "2026-12-24",
              "rates": {
                "USD": 1.10,
                "GBP": 0.85,
                "CHF": 0.94,
                "JPY": 165.0
              }
            }
        """.trimIndent()

        val snapshot = QelyaMathAndFxEngine.parseFrankfurterRatesJson(sampleJson)
        assertTrue(snapshot.isLive)
        assertEquals("2026-12-24", snapshot.date)
        assertEquals(1.10, snapshot.rates["USD"]!!, 1e-6)
        assertEquals(655.957, snapshot.rates["XOF"]!!, 1e-6)

        val usdToEur = QelyaMathAndFxEngine.convertCurrency(110.0, "USD", "EUR", snapshot.rates)
        assertEquals(100.0, usdToEur, 1e-6)

        val xofToEur = QelyaMathAndFxEngine.convertCurrency(65595.7, "XOF", "EUR", snapshot.rates)
        assertEquals(100.0, xofToEur, 1e-4)

        val fxCalc = QelyaMathAndFxEngine.resolveCalculation("150 USD en EUR", snapshot)
        assertNotNull(fxCalc)
        assertEquals("currency", fxCalc!!.mode)
        assertTrue(fxCalc.isLiveSource)
        assertTrue(fxCalc.fxRatesSummary.isNotEmpty())
    }

    // MARK: - 3. Weather Open-Meteo JSON Parsers & Offline Fallback

    @Test
    fun openMeteoGeocodingAndForecastParsersExtractAllFields() {
        assertEquals("Dakar", QelyaLiveDataService.extractCityFromWeatherQuery("météo Dakar"))
        assertEquals("New York", QelyaLiveDataService.extractCityFromWeatherQuery("Quel temps fait-il à New York ?"))
        assertEquals("Paris", QelyaLiveDataService.extractCityFromWeatherQuery("météo"))

        val geoJson = """
            {
              "results": [
                { "name": "Dakar", "country": "Sénégal", "latitude": 14.6937, "longitude": -17.4441 }
              ]
            }
        """.trimIndent()
        val geo = QelyaLiveDataService.parseGeocodingJson(geoJson)
        assertNotNull(geo)
        assertEquals("Dakar", geo!!.name)
        assertEquals("Sénégal", geo.country)

        val forecastJson = """
            {
              "current": {
                "temperature_2m": 26.4,
                "relative_humidity_2m": 61,
                "apparent_temperature": 27.2,
                "wind_speed_10m": 19.6,
                "weather_code": 0
              },
              "hourly": {
                "time": ["2026-12-25T12:00", "2026-12-25T14:00", "2026-12-25T16:00"],
                "temperature_2m": [26.0, 27.5, 25.2],
                "precipitation_probability": [0, 5, 10]
              },
              "daily": {
                "time": ["2026-12-25", "2026-12-26", "2026-12-27", "2026-12-28", "2026-12-29"],
                "weather_code": [0, 2, 61, 3, 0],
                "temperature_2m_max": [27.0, 26.0, 24.0, 25.0, 28.0],
                "temperature_2m_min": [20.0, 19.0, 18.0, 19.0, 21.0],
                "precipitation_probability_max": [0, 15, 70, 20, 5]
              }
            }
        """.trimIndent()

        val weather = QelyaLiveDataService.parseOpenMeteoForecastJson("Dakar", "Sénégal", forecastJson)
        assertEquals("Dakar", weather.city)
        assertEquals(26, weather.tempC)
        assertEquals(27, weather.feelsLikeC)
        assertEquals(61, weather.humidityPct)
        assertEquals(20, weather.windKmh)
        assertEquals("sun", weather.iconKind)
        assertEquals(5, weather.daily.size)
        assertTrue(weather.isLiveSource)
        assertEquals("Open-Meteo · En direct", weather.sourceBadge)
    }

    @Test
    fun weatherOfflineFallbackCoversMultipleWorldCities() {
        val dakar = QelyaLiveDataService.offlineFallbackWeather("météo dakar")
        assertEquals("Dakar", dakar.city)
        assertEquals("Sénégal", dakar.country)
        assertFalse(dakar.isLiveSource)

        val abidjan = QelyaLiveDataService.offlineFallbackWeather("météo abidjan")
        assertEquals("Abidjan", abidjan.city)

        val custom = QelyaLiveDataService.offlineFallbackWeather("météo Bordeaux")
        assertEquals("Bordeaux", custom.city)
        assertEquals(5, custom.daily.size)
    }

    // MARK: - 4. Wikipedia FR REST API Parser & Topic Extraction

    @Test
    fun wikipediaSummaryAndOpenSearchParsersProduceStructuredKnowledgeCard() {
        assertEquals("Marie Curie", QelyaLiveDataService.extractKnowledgeTopic("Qui est Marie Curie ?"))
        assertEquals("photosynthèse", QelyaLiveDataService.extractKnowledgeTopic("C'est quoi la photosynthèse ?"))
        assertEquals("intelligence artificielle", QelyaLiveDataService.extractKnowledgeTopic("Explique l'intelligence artificielle"))

        val wikiJson = """
            {
              "type": "standard",
              "title": "Marie Curie",
              "lang": "fr",
              "description": "physicienne et chimiste polonaise, naturalisée française",
              "extract": "Marie Skłodowska-Curie, née en 1867 à Varsovie, est une physicienne et chimiste pionnière de la radioactivité. Elle est la première femme à recevoir un prix Nobel. Elle reste la seule scientifique lauréate dans deux disciplines distinctes.",
              "thumbnail": { "source": "https://upload.wikimedia.org/marie_curie.jpg" },
              "content_urls": { "desktop": { "page": "https://fr.wikipedia.org/wiki/Marie_Curie" } }
            }
        """.trimIndent()

        val card = QelyaLiveDataService.parseWikipediaSummaryJson(wikiJson)
        assertNotNull(card)
        assertEquals("Marie Curie", card!!.entityTitle)
        assertEquals("Wikipédia · En direct", card.sourceBadge)
        assertTrue(card.isLiveSource)
        assertEquals("https://upload.wikimedia.org/marie_curie.jpg", card.thumbnailUrl)
        assertEquals("https://fr.wikipedia.org/wiki/Marie_Curie", card.wikiUrl)
        assertTrue(card.keyFacts.any { it.value == "Wikipédia · En direct" })
        assertTrue(card.sections.isNotEmpty())

        val disambigJson = """{"type":"disambiguation","title":"Mercure","extract":"Mercure peut désigner..."}"""
        assertNull(QelyaLiveDataService.parseWikipediaSummaryJson(disambigJson))

        val openSearchJson = """["marie curie", ["Marie Curie"], [""], ["https://fr.wikipedia.org/wiki/Marie_Curie"]]"""
        assertEquals("Marie Curie", QelyaLiveDataService.parseWikipediaOpenSearchTitle(openSearchJson))
    }

    // MARK: - 5. QelyaLocalStore Serialization, History Cap & Restart Persistence

    @Test
    fun localStoreJsonSerializationRoundTripsAllVaultAndPreferenceFields() {
        val storage = InMemoryKeyValueStorage()
        val localStore = QelyaLocalStore(storage)

        val snapshot = QelyaPersistedSnapshot(
            checkingBalanceMinor = 215_000L,
            reservedBudgetMinor = 42_000L,
            frozenSubscriptionIds = setOf("sub_netflix", "sub_basicfit"),
            cappedSubscriptions = mapOf("sub_adobe" to 2000L),
            customRoutines = listOf(
                ProactiveRoutine("rt_custom_1", "Veille vols Dakar", "Surveille les tarifs", AutonomyDomain.FINANCES, true)
            ),
            routineActiveStates = mapOf("rt_1" to false, "rt_custom_1" to true),
            autonomyGlobalLevel = 3,
            autonomyDomainLevels = mapOf("finances" to 1, "agenda" to 3),
            connectedAppStates = mapOf("app_spotify" to true),
            cardHistory = listOf(
                CardHistoryEntry("h1", 4001L, "Météo à Dakar", "Sénégal", "Open-Meteo", "météo dakar", SemanticTone.ACTION, 1_700_000_000L, pinned = true)
            ),
            quizHighScore = 5,
            quizBestStreak = 7,
            onboardingCompleted = true,
            gatewayUrl = "wss://api.qelya.app/ws/lcbp",
            hapticsEnabled = false,
            spendingHistory = listOf(
                SpendingPoint("Lun", 1200L, "Café"),
                SpendingPoint("Mar", 3800L, "Courses")
            ),
            cachedFxRates = mapOf("USD" to 1.09, "JPY" to 163.5),
            cachedFxDate = "2026-12-25"
        )

        localStore.saveSnapshot(snapshot)
        val restored = localStore.loadSnapshot()

        assertEquals(215_000L, restored.checkingBalanceMinor)
        assertEquals(42_000L, restored.reservedBudgetMinor)
        assertEquals(173_000L, restored.remainingToLiveMinor)
        assertEquals(setOf("sub_netflix", "sub_basicfit"), restored.frozenSubscriptionIds)
        assertEquals(2000L, restored.cappedSubscriptions["sub_adobe"])
        assertEquals(1, restored.customRoutines.size)
        assertEquals("Veille vols Dakar", restored.customRoutines.first().title)
        assertEquals(3, restored.autonomyGlobalLevel)
        assertEquals(true, restored.connectedAppStates["app_spotify"])
        assertEquals(1, restored.cardHistory.size)
        assertTrue(restored.cardHistory.first().pinned)
        assertEquals(5, restored.quizHighScore)
        assertEquals(7, restored.quizBestStreak)
        assertTrue(restored.onboardingCompleted)
        assertEquals("wss://api.qelya.app/ws/lcbp", restored.gatewayUrl)
        assertFalse(restored.hapticsEnabled)
        assertEquals(2, restored.spendingHistory.size)
        assertEquals(1.09, restored.cachedFxRates["USD"]!!, 1e-6)
        assertEquals("2026-12-25", restored.cachedFxDate)
    }

    @Test
    fun cardHistoryCapsRecentEntriesAtTwentyWhilePreservingPinnedFavorites() {
        val pinned = (1..3).map { idx ->
            CardHistoryEntry("pin_$idx", idx.toLong(), "Favori $idx", "", "Qelya", "q$idx", SemanticTone.FINANCE, idx.toLong(), pinned = true)
        }
        val unpinned = (1..25).map { idx ->
            CardHistoryEntry("rec_$idx", (100 + idx).toLong(), "Carte $idx", "", "Qelya", "r$idx", SemanticTone.ACTION, (100 + idx).toLong(), pinned = false)
        }

        val trimmed = QelyaLocalStore.trimHistory(pinned + unpinned)
        assertEquals(3, trimmed.count { it.pinned })
        assertEquals(QelyaLocalStore.MAX_RECENT_HISTORY_CARDS, trimmed.count { !it.pinned })
        assertEquals(23, trimmed.size)
    }

    @Test
    fun storeStatePersistsAndRestoresAcrossSimulatedAppRestart() = runTest {
        val sharedStorage = InMemoryKeyValueStorage()

        val firstStore = LiquidCoreStore(
            bridge = offlineBridge(),
            signer = fakeSigner,
            localStore = QelyaLocalStore(sharedStorage)
        )
        firstStore.hydrateFromCore()
        firstStore.setOnboardingCompleted(true)
        firstStore.setHapticsEnabled(false)
        firstStore.saveGatewayUrl("wss://edge.qelya.app/ws/lcbp")
        firstStore.updateGlobalAutonomy(AutonomyLevel.AUTO_TRUSTED)
        firstStore.addCustomRoutine("Veille budget", "Alerte au-delà de 80 €", AutonomyDomain.FINANCES)
        firstStore.recordQuizResult(score = 4, total = 5, bestStreakInRun = 4)
        firstStore.submitTelegraphicIntent("2450 * 1.2")
        val firstHistoryId = firstStore.state.value.cardHistory.first().id
        firstStore.togglePinHistoryCard(firstHistoryId)

        // Simulate cold restart with a fresh bridge + fresh store reading same storage
        val restartedStore = LiquidCoreStore(
            bridge = offlineBridge(),
            signer = fakeSigner,
            localStore = QelyaLocalStore(sharedStorage)
        )
        restartedStore.hydrateFromCore()

        val restored = restartedStore.state.value
        assertTrue(restored.onboardingCompleted)
        assertFalse(restored.hapticsEnabled)
        assertEquals("wss://edge.qelya.app/ws/lcbp", restored.savedGatewayUrl)
        assertEquals(AutonomyLevel.AUTO_TRUSTED, restored.autonomyPolicy.globalLevel)
        assertTrue(restored.proactiveRoutines.any { it.title == "Veille budget" })
        assertEquals(4, restored.quizHighScore)
        assertEquals(4, restored.quizBestStreak)
        assertTrue(restored.cardHistory.any { it.id == firstHistoryId && it.pinned })
    }

    // MARK: - 6. Subscription Freeze Budget Recalculation

    @Test
    fun freezingAndUnfreezingSubscriptionRecalculatesReservedAndRemainingBudget() = runTest {
        val store = LiquidCoreStore(
            bridge = offlineBridge(),
            signer = fakeSigner,
            localStore = QelyaLocalStore(InMemoryKeyValueStorage())
        )
        store.hydrateFromCore()

        val initialVault = store.state.value.vaultState
        val netflix = initialVault.subscriptions.first { it.id == "sub_netflix" }
        assertFalse(netflix.status.isFrozen)

        // Freeze Netflix (17,99 €): reserved drops, remaining-to-live increases by exact amount
        store.toggleSubscriptionFreeze("sub_netflix")
        val afterFreeze = store.state.value.vaultState
        assertTrue(afterFreeze.subscriptions.first { it.id == "sub_netflix" }.status.isFrozen)
        assertEquals(initialVault.reservedBudgetMinor - netflix.amountMinor, afterFreeze.reservedBudgetMinor)
        assertEquals(initialVault.remainingToLiveMinor + netflix.amountMinor, afterFreeze.remainingToLiveMinor)

        // Unfreeze Netflix: returns to exact original budget
        store.toggleSubscriptionFreeze("sub_netflix")
        val afterUnfreeze = store.state.value.vaultState
        assertFalse(afterUnfreeze.subscriptions.first { it.id == "sub_netflix" }.status.isFrozen)
        assertEquals(initialVault.reservedBudgetMinor, afterUnfreeze.reservedBudgetMinor)
        assertEquals(initialVault.remainingToLiveMinor, afterUnfreeze.remainingToLiveMinor)
    }

    @Test
    fun unfreezingInitiallyFrozenSubscriptionReservesBudgetAgain() = runTest {
        val store = LiquidCoreStore(bridge = offlineBridge(), signer = fakeSigner)
        store.hydrateFromCore()

        val before = store.state.value.vaultState
        val basicFit = before.subscriptions.first { it.id == "sub_basicfit" }
        assertTrue(basicFit.status.isFrozen)

        store.toggleSubscriptionFreeze("sub_basicfit")
        val after = store.state.value.vaultState
        assertEquals(VirtualCardStatus.Active, after.subscriptions.first { it.id == "sub_basicfit" }.status)
        assertEquals(before.reservedBudgetMinor + basicFit.amountMinor, after.reservedBudgetMinor)
        assertEquals(before.remainingToLiveMinor - basicFit.amountMinor, after.remainingToLiveMinor)
    }

    // MARK: - 7. Autonomy Gating & Permission Resolution

    @Test
    fun autonomyGatingAndPermissionResolutionUpdatePolicyAndAuditLog() = runTest {
        val store = LiquidCoreStore(bridge = offlineBridge(), signer = fakeSigner)
        store.hydrateFromCore()

        val initialAuditCount = store.state.value.auditLog.size
        val pendingReq = store.state.value.pendingPermissions.first { it.status == PermissionStatus.PENDING }

        store.resolvePermission(pendingReq.requestId, PermissionDecision.APPROVE_ALWAYS_DOMAIN)
        val afterApprove = store.state.value
        assertEquals(PermissionStatus.APPROVED_ALWAYS, afterApprove.pendingPermissions.first { it.requestId == pendingReq.requestId }.status)
        assertEquals(AutonomyLevel.AUTO_TRUSTED, afterApprove.autonomyPolicy.levelFor(pendingReq.domain))
        assertEquals(initialAuditCount + 1, afterApprove.auditLog.size)

        val latestAuditId = afterApprove.auditLog.first().entryId
        store.undoAuditEntry(latestAuditId)
        assertTrue(store.state.value.auditLog.first { it.entryId == latestAuditId }.undone)
    }

    // MARK: - 8. Expanded 5-Category Quiz Engine & Streak Tracking

    @Test
    fun quizEngineProvidesFiveCategoriesWithTwentyValidFrenchQuestions() {
        assertEquals(5, QuizCategory.entries.size)
        assertTrue(QelyaQuizEngine.totalQuestionCount() >= 20)

        QuizCategory.entries.forEach { category ->
            val questions = QelyaQuizEngine.questionsForCategory(category)
            assertTrue("Category ${category.label} should have at least 4 questions", questions.size >= 4)
            questions.forEach { q ->
                assertTrue(q.prompt.isNotBlank())
                assertTrue(q.explanation.isNotBlank())
                assertNotNull(q.correctOptionId)
                assertTrue(q.options.any { it.id == q.correctOptionId })
            }
        }

        assertEquals(QuizCategory.TECH_IA, QelyaQuizEngine.detectCategoryFromQuery("quiz tech ia"))
        assertEquals(QuizCategory.FINANCE, QelyaQuizEngine.detectCategoryFromQuery("quiz finance"))
        assertEquals(QuizCategory.SCIENCES, QelyaQuizEngine.detectCategoryFromQuery("quiz sciences"))
        assertEquals(QuizCategory.GEOGRAPHIE, QelyaQuizEngine.detectCategoryFromQuery("quiz géographie"))
        assertEquals(QuizCategory.CULTURE_G, QelyaQuizEngine.detectCategoryFromQuery("quiz culture"))
    }

    @Test
    fun quizStreakAndHighScoreTrackCorrectAndWrongAnswers() = runTest {
        val store = LiquidCoreStore(
            bridge = offlineBridge(),
            signer = fakeSigner,
            localStore = QelyaLocalStore(InMemoryKeyValueStorage())
        )
        store.hydrateFromCore()

        store.recordQuizAnswer(true)
        store.recordQuizAnswer(true)
        store.recordQuizAnswer(true)
        assertEquals(3, store.state.value.quizCurrentStreak)
        assertEquals(3, store.state.value.quizBestStreak)

        store.recordQuizAnswer(false)
        assertEquals(0, store.state.value.quizCurrentStreak)
        assertEquals(3, store.state.value.quizBestStreak)

        store.recordQuizResult(score = 4, total = 5, bestStreakInRun = 3)
        assertEquals(4, store.state.value.quizHighScore)

        store.launchQuizCategory(QuizCategory.FINANCE, shuffle = false)
        val topCard = store.state.value.ephemeralStack.last()
        val quizNode = topCard.nodes.filterIsInstance<PrimitiveNode.QuizCard>().first()
        assertEquals(QuizCategory.FINANCE.id, quizNode.data.categoryId)
        assertEquals(4, quizNode.data.questions.size)
    }

    // MARK: - 9. Spending Analytics Breakdown & Card Share Export

    @Test
    fun spendingCategoryBreakdownAndCardExportFormatCleanly() = runTest {
        val store = LiquidCoreStore(bridge = offlineBridge(), signer = fakeSigner)
        store.hydrateFromCore()

        val breakdown = store.spendingCategoryBreakdown()
        assertTrue(breakdown.isNotEmpty())
        val ratioSum = breakdown.sumOf { it.ratio.toDouble() }
        assertEquals(1.0, ratioSum, 1e-4)

        store.submitTelegraphicIntent("2450 * 1.2")
        val card = store.state.value.ephemeralStack.last()
        val exported = store.exportCardShareText(card)
        assertTrue(exported.contains("2450 * 1.2"))
        assertTrue(exported.contains("Partagé depuis Qelya"))
        assertFalse(exported.contains("LCBP"))
        assertFalse(exported.contains("JSON"))
    }

    @Test
    fun offlineDispatcherHandlesFxDataTableAndExplicitKnowledgeQueriesGracefully() = runTest {
        val bridge = offlineBridge()

        val fxCard = bridge.dispatchTelegraphicIntent("150 USD en EUR", null)
        assertTrue(fxCard.nodes.any { it is PrimitiveNode.CalculatorCard })
        assertTrue(fxCard.nodes.any { it is PrimitiveNode.DataTable })

        val wikiFallbackCard = bridge.dispatchTelegraphicIntent("Qui est Marie Curie ?", null)
        val knowNode = wikiFallbackCard.nodes.filterIsInstance<PrimitiveNode.KnowledgeCard>().first()
        assertEquals("Marie Curie", knowNode.data.entityTitle)
        assertFalse(knowNode.data.isLiveSource)
    }

    @Test
    fun strongBoxCanonicalDigestIsDeterministicAcrossEquivalentChallenges() {
        val signer = os.liquidcards.security.StrongBoxSigner(activityProvider = { null })
        val challengeA = VerifiedPayTriggerData(
            challengeId = "chg_1",
            merchantId = "mch_miznon",
            merchantName = "Miznon Marais",
            amountMinor = 1400L,
            currency = "EUR",
            nonceHex = "00112233445566778899aabbccddeeff",
            expiresAtEpoch = 2_000_000_000L,
            serverAttestationHex = "att",
            holdDurationMs = 800L,
            rail = "Google Pay"
        )
        val challengeB = challengeA.copy(currency = "eur", nonceHex = "00112233445566778899AABBCCDDEEFF")
        val digestA = signer.canonicalDigest(challengeA)
        val digestB = signer.canonicalDigest(challengeB)

        assertEquals(32, digestA.size)
        assertTrue(digestA.contentEquals(digestB))
    }
}
