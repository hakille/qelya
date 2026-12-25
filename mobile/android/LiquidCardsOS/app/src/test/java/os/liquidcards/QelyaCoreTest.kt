package os.liquidcards

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import os.liquidcards.core.LiquidCoreStore
import os.liquidcards.core.LiquidGatewayClient
import os.liquidcards.core.LocalLiquidCoreBridge
import os.liquidcards.core.PrimitiveNode
import os.liquidcards.core.VerifiedPayTriggerData
import os.liquidcards.security.PaymentChallengeSigner
import os.liquidcards.security.SignedPaymentChallenge
import java.nio.ByteBuffer
import java.nio.ByteOrder

class QelyaCoreTest {

    private val fakeSigner = object : PaymentChallengeSigner {
        override fun canonicalDigest(challenge: VerifiedPayTriggerData): ByteArray = ByteArray(32) { 0x42 }
        override suspend fun signPaymentChallenge(challenge: VerifiedPayTriggerData): SignedPaymentChallenge =
            SignedPaymentChallenge(
                keyId = "test.ed25519",
                publicKeyHex = "a".repeat(64),
                digestHex = "b".repeat(64),
                signatureHex = "c".repeat(128),
                hardwareBacked = "UnitTest"
            )
    }

    @Test
    fun qelyaBrandDefaultsAndStandaloneBootstrap() = runTest {
        val bridge = LocalLiquidCoreBridge()
        val vault = bridge.bootstrapVaultState()
        val profile = bridge.bootstrapAuthProfile()

        assertEquals("alex@qelya.app", profile.email)
        assertEquals("Alex Martin", profile.displayName)
        assertEquals("Qelya • Carte Virtuelle", vault.primaryVirtualCard.merchantName)
        assertTrue(vault.remainingToLiveMinor > 0L)
        assertEquals(4, bridge.bootstrapExecutionProjects().size)
        assertEquals(3, bridge.bootstrapProactivePulses().size)
    }

    @Test
    fun offlineIntentsCoverKnowledgeWeatherCalculatorAndVision() = runTest {
        val gateway = LiquidGatewayClient(gatewayWsUrl = "")

        val macronCard = gateway.dispatchTelegraphicIntent("Emmanuel Macron", null)
        assertEquals("Emmanuel Macron", macronCard.title)
        assertTrue(macronCard.nodes.any { it is PrimitiveNode.KnowledgeCard })

        val champsCard = gateway.dispatchTelegraphicIntent("Champs-Élysées", null)
        assertEquals("Avenue des Champs-Élysées", champsCard.title)
        assertTrue(champsCard.nodes.any { it is PrimitiveNode.KnowledgeCard })

        val weatherCard = gateway.dispatchTelegraphicIntent("météo paris", null)
        assertTrue(weatherCard.nodes.any { it is PrimitiveNode.WeatherWidget })

        val calcCard = gateway.dispatchTelegraphicIntent("prêt immobilier", null)
        assertTrue(calcCard.nodes.any { it is PrimitiveNode.CalculatorCard })

        val quizCard = gateway.dispatchTelegraphicIntent("quiz tokyo", null)
        assertTrue(quizCard.nodes.any { it is PrimitiveNode.QuizCard })

        val visionCard = gateway.dispatchVisionCapture("retail_product", "Sony WH-1000XM5")
        assertTrue(visionCard.nodes.any { it is PrimitiveNode.PriceComparator })
    }

    @Test
    fun splitAllocatorRebalancePreservesExactSumInvariant() = runTest {
        val bridge = LocalLiquidCoreBridge()
        val splitCard = bridge.dispatchTelegraphicIntent("partager addition", null)
        val rebalanced = bridge.rebalanceSplit(splitCard.cardId, "p_you", 4000L)
        assertTrue(rebalanced.isExactSumValid)
        assertEquals(8400L, rebalanced.participants.sumOf { it.shareMinor })
    }

    @Test
    fun storePaymentAuthorizationDebitsVault() = runTest {
        val store = LiquidCoreStore(
            bridge = LiquidGatewayClient(gatewayWsUrl = ""),
            signer = fakeSigner
        )
        store.hydrateFromCore()
        val initialChecking = store.state.value.vaultState.checkingBalanceMinor

        val card = LocalLiquidCoreBridge().createP2pTransferCard("Camille", 1500L, "Café")
        val trigger = card.nodes.filterIsInstance<PrimitiveNode.VerifiedPayTrigger>().first().data
        val receipt = store.authorizeAndSettlePayment(trigger)

        assertEquals(1500L, receipt.amountMinor)
        assertEquals(initialChecking - 1500L, store.state.value.vaultState.checkingBalanceMinor)
    }

    @Test
    fun binaryWireFrameParserValidatesLcbpHeader() {
        val payload = byteArrayOf(0x01, 0x02, 0x03)
        val authTag = ByteArray(16) { 0x7F }
        val buffer = ByteBuffer.allocate(3 + 8 + 1 + payload.size + authTag.size)
            .order(ByteOrder.BIG_ENDIAN)
            .put(0x4C)
            .put(0x01)
            .put(0x01)
            .putLong(42L)
            .put(payload.size.toByte())
            .put(payload)
            .put(authTag)
            .array()

        val parsed = LiquidGatewayClient.parseBinaryWireFrame(buffer)
        assertTrue(parsed.valid)
        assertEquals(42L, parsed.cardId)
        assertEquals(3, parsed.payloadLength)
    }
}
