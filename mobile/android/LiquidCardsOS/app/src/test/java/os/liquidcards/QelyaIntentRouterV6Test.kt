package os.liquidcards

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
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
import os.liquidcards.core.QuizCategory
import os.liquidcards.core.VerifiedPayTriggerData
import os.liquidcards.security.PaymentChallengeSigner
import os.liquidcards.security.SignedPaymentChallenge

class QelyaIntentRouterV6Test {

    private val fakeSigner = object : PaymentChallengeSigner {
        override fun canonicalDigest(challenge: VerifiedPayTriggerData): ByteArray = ByteArray(32) { 0x60 }
        override suspend fun signPaymentChallenge(challenge: VerifiedPayTriggerData): SignedPaymentChallenge =
            SignedPaymentChallenge(
                keyId = "test.v6.ed25519",
                publicKeyHex = "a".repeat(64),
                digestHex = "b".repeat(64),
                signatureHex = "c".repeat(128),
                hardwareBacked = "UnitTest"
            )
    }

    private fun createOfflineStore(): LiquidCoreStore = LiquidCoreStore(
        bridge = LocalLiquidCoreBridge(liveData = QelyaLiveDataService(enableNetwork = false)),
        signer = fakeSigner,
        localStore = QelyaLocalStore(InMemoryKeyValueStorage())
    )

    @Test
    fun launchDefaultsToEmptyCanvasWithOnboardingCompletedAndZeroModal() = runTest {
        val store = createOfflineStore()

        // Before hydration: already pure Empty Canvas with onboardingCompleted = true
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
        assertTrue(store.state.value.onboardingCompleted)
        assertTrue(store.state.value.surfaceHistory.isEmpty())
        assertNull(store.state.value.activeEphemeralCard)
        assertTrue(store.state.value.ephemeralStack.isEmpty())
        assertNull(store.state.value.lastUserPrompt)

        // After hydration from fresh local store: still Empty Canvas and no onboarding modal
        store.hydrateFromCore()
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
        assertTrue(store.state.value.onboardingCompleted)
        assertNull(store.state.value.activeEphemeralCard)
    }

    @Test
    fun naturalFrenchAndEnglishIntentsRouteToNativeOsSurfaces() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        val bankQueries = listOf(
            "voir mon compte en banque",
            "mon compte",
            "ma carte",
            "mon solde",
            "mes abonnements",
            "envoyer de l'argent",
            "budget",
            "reste à vivre",
            "carte virtuelle",
            "titane",
            "cb",
            "dépenses",
            "finances",
            "portefeuille"
        )
        bankQueries.forEach { q ->
            store.clearSurface()
            store.submitIntent(q)
            assertEquals("Expected Bank for '$q'", ActiveSurface.Bank, store.state.value.activeSurface)
            assertEquals(q, store.state.value.lastUserPrompt)
            assertNull(store.state.value.activeEphemeralCard)
        }

        val timelineQueries = listOf(
            "mon agenda",
            "mes rendez-vous",
            "mon planning",
            "focus",
            "mon temps",
            "emploi du temps",
            "calendrier",
            "ma journée",
            "rdv"
        )
        timelineQueries.forEach { q ->
            store.clearSurface()
            store.submitIntent(q)
            assertEquals("Expected Timeline for '$q'", ActiveSurface.Timeline, store.state.value.activeSurface)
            assertNull(store.state.value.activeEphemeralCard)
        }

        val projectsQueries = listOf(
            "mes projets",
            "mes tâches",
            "objectifs",
            "todo",
            "to-do",
            "roadmap",
            "lancement"
        )
        projectsQueries.forEach { q ->
            store.clearSurface()
            store.submitIntent(q)
            assertEquals("Expected Projects for '$q'", ActiveSurface.Projects, store.state.value.activeSurface)
            assertNull(store.state.value.activeEphemeralCard)
        }

        val nearbyQueries = listOf(
            "autour de moi",
            "lieux",
            "café",
            "restaurant",
            "carte",
            "carte locale",
            "où manger",
            "à proximité",
            "quartier",
            "marais"
        )
        nearbyQueries.forEach { q ->
            store.clearSurface()
            store.submitIntent(q)
            assertEquals("Expected Nearby for '$q'", ActiveSurface.Nearby, store.state.value.activeSurface)
            assertNull(store.state.value.activeEphemeralCard)
        }
    }

    @Test
    fun generativeIntentsMaterializeWeatherCalculatorKnowledgeQuizAndDirectPayments() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        // Weather
        store.submitIntent("c'est quoi la météo")
        val parisWeatherSurface = store.state.value.activeSurface as? ActiveSurface.Generated
        assertNotNull(parisWeatherSurface)
        val parisWx = parisWeatherSurface!!.card.nodes.filterIsInstance<PrimitiveNode.WeatherWidget>().firstOrNull()
        assertNotNull(parisWx)
        assertEquals("Paris", parisWx!!.data.city)
        assertEquals(parisWeatherSurface.card, store.state.value.activeEphemeralCard)

        store.submitIntent("météo Dakar")
        val dakarSurface = store.state.value.activeSurface as? ActiveSurface.Generated
        assertNotNull(dakarSurface)
        assertEquals("Dakar", dakarSurface!!.card.nodes.filterIsInstance<PrimitiveNode.WeatherWidget>().first().data.city)

        // Calculator / FX / Loan / Tip
        listOf("prêt 250000 20 ans", "150 USD en EUR", "2450 * 1.2", "pourboire 86€ à 4").forEach { q ->
            store.submitIntent(q)
            val surface = store.state.value.activeSurface as? ActiveSurface.Generated
            assertNotNull("Expected Generated for '$q'", surface)
            assertTrue("Expected CalculatorCard for '$q'", surface!!.card.nodes.any { it is PrimitiveNode.CalculatorCard })
        }

        // Knowledge (must NOT be hijacked by Bank/Timeline even when words like 'banque' appear)
        listOf(
            "qui est Marie Curie ?",
            "c'est quoi la photosynthèse ?",
            "explique l'intelligence artificielle",
            "c'est quoi une banque centrale ?"
        ).forEach { q ->
            store.submitIntent(q)
            val surface = store.state.value.activeSurface as? ActiveSurface.Generated
            assertNotNull("Expected Generated for '$q'", surface)
            assertTrue("Expected KnowledgeCard for '$q'", surface!!.card.nodes.any { it is PrimitiveNode.KnowledgeCard })
        }

        // Quiz (including "quiz finance" which must NOT be hijacked by Bank!)
        listOf("quiz", "teste-moi", "quiz finance").forEach { q ->
            store.submitIntent(q)
            val surface = store.state.value.activeSurface as? ActiveSurface.Generated
            assertNotNull("Expected Generated for '$q'", surface)
            assertTrue("Expected QuizCard for '$q'", surface!!.card.nodes.any { it is PrimitiveNode.QuizCard })
        }

        // Direct P2P / Payment commands with explicit amounts stay interactive payment cards
        store.submitIntent("envoyer 25€ à Camille")
        val p2pSurface = store.state.value.activeSurface as? ActiveSurface.Generated
        assertNotNull(p2pSurface)
        val p2pTrigger = p2pSurface!!.card.nodes.filterIsInstance<PrimitiveNode.VerifiedPayTrigger>().first()
        assertEquals("Camille", p2pTrigger.data.merchantName)
        assertEquals(2500L, p2pTrigger.data.amountMinor)

        store.submitIntent("payer 48€")
        val paySurface = store.state.value.activeSurface as? ActiveSurface.Generated
        assertNotNull(paySurface)
        val payTrigger = paySurface!!.card.nodes.filterIsInstance<PrimitiveNode.VerifiedPayTrigger>().first()
        assertEquals(4800L, payTrigger.data.amountMinor)
    }

    @Test
    fun clearIntentsDissolveAnySurfaceBackToEmptyCanvas() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        val clearPhrases = listOf(
            "efface",
            "ferme",
            "vide l'écran",
            "accueil",
            "rien",
            "retour au calme",
            "clear",
            "close",
            "home"
        )

        clearPhrases.forEachIndexed { idx, phrase ->
            if (idx % 2 == 0) {
                store.submitIntent("mon compte")
                assertEquals(ActiveSurface.Bank, store.state.value.activeSurface)
            } else {
                store.submitIntent("météo Dakar")
                assertTrue(store.state.value.activeSurface is ActiveSurface.Generated)
            }

            store.submitIntent(phrase)
            assertEquals("Expected Empty after '$phrase'", ActiveSurface.Empty, store.state.value.activeSurface)
            assertNull(store.state.value.activeEphemeralCard)
            assertTrue(store.state.value.ephemeralStack.isEmpty())
            assertTrue(store.state.value.surfaceHistory.isEmpty())
            assertNull(store.state.value.lastUserPrompt)
        }
    }

    @Test
    fun surfaceHistoryBackNavigationAndMaxEightCap() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        store.submitIntent("mon compte")
        store.submitIntent("mon agenda")
        store.submitIntent("mes projets")
        store.submitIntent("autour de moi")
        store.submitIntent("météo Dakar")

        assertTrue(store.state.value.activeSurface is ActiveSurface.Generated)
        assertEquals(
            listOf(ActiveSurface.Bank, ActiveSurface.Timeline, ActiveSurface.Projects, ActiveSurface.Nearby),
            store.state.value.surfaceHistory
        )

        store.navigateBackSurface()
        assertEquals(ActiveSurface.Nearby, store.state.value.activeSurface)
        assertNull(store.state.value.activeEphemeralCard)

        store.navigateBackSurface()
        assertEquals(ActiveSurface.Projects, store.state.value.activeSurface)

        store.navigateBackSurface()
        assertEquals(ActiveSurface.Timeline, store.state.value.activeSurface)

        store.navigateBackSurface()
        assertEquals(ActiveSurface.Bank, store.state.value.activeSurface)

        store.navigateBackSurface()
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
        assertTrue(store.state.value.surfaceHistory.isEmpty())

        // Verify history cap at MAX_SURFACE_HISTORY (8)
        val cycle = listOf(ActiveSurface.Bank, ActiveSurface.Timeline, ActiveSurface.Projects, ActiveSurface.Nearby)
        repeat(12) { step ->
            store.openSurface(cycle[step % cycle.size])
        }
        assertEquals(LiquidCoreStore.MAX_SURFACE_HISTORY, store.state.value.surfaceHistory.size)

        store.clearSurface()
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
        assertTrue(store.state.value.surfaceHistory.isEmpty())
    }

    @Test
    fun dismissActiveCardMutateQuizAndVisionStaySynchronizedWithActiveSurface() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        // Start from Bank, then summon Split card and mutate it in place
        store.openSurface(ActiveSurface.Bank)
        store.submitIntent("partager addition")
        val initialSplit = store.state.value.activeEphemeralCard
        assertNotNull(initialSplit)
        assertEquals(ActiveSurface.Generated(initialSplit!!), store.state.value.activeSurface)
        assertEquals(listOf(ActiveSurface.Bank), store.state.value.surfaceHistory)

        store.mutateActiveCard("partager équitablement")
        val mutatedSplit = store.state.value.activeEphemeralCard
        assertNotNull(mutatedSplit)
        assertEquals(initialSplit.cardId, mutatedSplit!!.cardId)
        assertEquals(ActiveSurface.Generated(mutatedSplit), store.state.value.activeSurface)
        // Mutating the same card in-place does not push duplicate history
        assertEquals(listOf(ActiveSurface.Bank), store.state.value.surfaceHistory)

        // Quiz category launch syncs activeSurface & activeEphemeralCard
        store.launchQuizCategory(QuizCategory.SCIENCES, shuffle = false)
        val quizCard = store.state.value.activeEphemeralCard
        assertNotNull(quizCard)
        assertEquals(ActiveSurface.Generated(quizCard!!), store.state.value.activeSurface)
        assertTrue(quizCard.nodes.any { it is PrimitiveNode.QuizCard })

        // Vision scene analysis syncs activeSurface & activeEphemeralCard
        store.analyzeVisionScene("invoice", "EDF Énergie · 78,40 €")
        val visionCard = store.state.value.activeEphemeralCard
        assertNotNull(visionCard)
        assertEquals(ActiveSurface.Generated(visionCard!!), store.state.value.activeSurface)
        assertTrue(visionCard.title.contains("Facture"))

        // Dismiss active card pops back to Quiz card cleanly
        store.dismissActiveCard()
        assertEquals(ActiveSurface.Generated(quizCard), store.state.value.activeSurface)
        assertEquals(quizCard, store.state.value.activeEphemeralCard)

        // Dismiss back to Split, then Bank
        store.dismissActiveCard()
        assertEquals(ActiveSurface.Generated(mutatedSplit), store.state.value.activeSurface)
        store.dismissActiveCard()
        assertEquals(ActiveSurface.Bank, store.state.value.activeSurface)
        assertNull(store.state.value.activeEphemeralCard)
    }

    @Test
    fun naturalFrenchWeatherCityExtractionHandlesConversationalPhrases() {
        assertEquals("Paris", QelyaLiveDataService.extractCityFromWeatherQuery("c'est quoi la météo"))
        assertEquals("Paris", QelyaLiveDataService.extractCityFromWeatherQuery("Quelle est la météo ?"))
        assertEquals("Dakar", QelyaLiveDataService.extractCityFromWeatherQuery("c'est quoi la météo à Dakar ?"))
        assertEquals("Lyon", QelyaLiveDataService.extractCityFromWeatherQuery("quelle est la météo à Lyon"))
        assertEquals("Dakar", QelyaLiveDataService.extractCityFromWeatherQuery("météo Dakar"))
    }

    @Test
    fun voiceMutationHandlesClearAndNativeSurfaceRouting() = runTest {
        val store = createOfflineStore()
        store.hydrateFromCore()

        // When on Empty canvas, voice mutation routes directly to native surface
        store.mutateActiveCard("voir mon compte en banque")
        assertEquals(ActiveSurface.Bank, store.state.value.activeSurface)

        // When on Generated card, clear voice command dissolves back to Empty
        store.submitIntent("météo Tokyo")
        assertTrue(store.state.value.activeSurface is ActiveSurface.Generated)
        store.mutateActiveCard("efface l'écran")
        assertEquals(ActiveSurface.Empty, store.state.value.activeSurface)
        assertNull(store.state.value.activeEphemeralCard)

        // Classifier sanity check against substring false positives
        assertEquals(IntentRoute.Generated, QelyaIntentRouter.classify("qui est l'historien Fernand Braudel ?"))
        assertEquals(IntentRoute.Generated, QelyaIntentRouter.classify("c'est quoi une vidéo 4K ?"))
    }
}
