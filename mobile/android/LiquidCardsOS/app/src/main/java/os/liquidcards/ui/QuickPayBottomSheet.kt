package os.liquidcards.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Backspace
import androidx.compose.material.icons.filled.AcUnit
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.CreditCard
import androidx.compose.material.icons.filled.Nfc
import androidx.compose.material.icons.filled.ReceiptLong
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import os.liquidcards.components.OledQrMatrixCanvas
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.QuickPayContact
import os.liquidcards.core.RecentTransaction
import os.liquidcards.core.SingleUseVirtualCard
import os.liquidcards.design.LiquidTokens
import kotlin.math.abs

// ============================================================================
// QuickPayBottomSheet — Send (Camille/Léo/Sofia/Youssef + Circular Keypad)
// & Receive (Dynamic QR + NFC Sans-Contact)
// ============================================================================

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun QuickPayBottomSheet(
    contacts: List<QuickPayContact>,
    userDisplayName: String,
    onDismiss: () -> Unit,
    onPrepareSend: (recipientName: String, amountMinor: Long, note: String) -> Unit
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var activeTab by remember { mutableIntStateOf(0) } // 0 = Envoyer, 1 = Recevoir
    var selectedContact by remember(contacts) { mutableStateOf(contacts.firstOrNull()) }
    var rawDigits by remember { mutableStateOf("2500") } // cents
    var noteText by remember { mutableStateOf("") }
    val clipboard = LocalClipboardManager.current
    var copiedLink by remember { mutableStateOf(false) }

    val amountMinor = rawDigits.toLongOrNull() ?: 0L

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = LiquidTokens.Colors.CardSurface,
        contentColor = LiquidTokens.Colors.TextPrimary
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            // Segmented Switch: Envoyer / Recevoir
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.CanvasBackground)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                    .padding(4.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                listOf("Envoyer", "Recevoir").forEachIndexed { idx, label ->
                    val active = activeTab == idx
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(CircleShape)
                            .background(if (active) LiquidTokens.Colors.CardSurfaceElevated else Color.Transparent)
                            .clickable { activeTab = idx }
                            .padding(vertical = 9.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = label,
                            style = LiquidTokens.TypographyTokens.Headline,
                            color = if (active) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                        )
                    }
                }
            }

            if (activeTab == 0) {
                // Contact Row (Camille / Léo / Sofia / Youssef)
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    contacts.forEach { contact ->
                        val selected = selectedContact?.id == contact.id
                        Column(
                            modifier = Modifier
                                .clip(RoundedCornerShape(14.dp))
                                .background(
                                    if (selected) LiquidTokens.Colors.AccentFinance.copy(alpha = 0.16f)
                                    else Color.Transparent
                                )
                                .border(
                                    1.dp,
                                    if (selected) LiquidTokens.Colors.AccentFinance else Color.Transparent,
                                    RoundedCornerShape(14.dp)
                                )
                                .clickable { selectedContact = contact }
                                .padding(horizontal = 10.dp, vertical = 8.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(5.dp)
                        ) {
                            Box(
                                modifier = Modifier
                                    .size(44.dp)
                                    .clip(CircleShape)
                                    .background(
                                        if (selected) LiquidTokens.Colors.AccentFinance
                                        else LiquidTokens.Colors.CardSurfaceElevated
                                    ),
                                contentAlignment = Alignment.Center
                            ) {
                                Text(
                                    text = contact.initials,
                                    style = LiquidTokens.TypographyTokens.Headline,
                                    color = if (selected) LiquidTokens.Colors.CanvasBackground else LiquidTokens.Colors.TextPrimary
                                )
                            }
                            Text(
                                text = contact.name,
                                style = LiquidTokens.TypographyTokens.Caption,
                                color = if (selected) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                            )
                        }
                    }
                }

                // Live Amount Display
                Column(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text(
                        text = LiquidCurrency.format(amountMinor, "EUR"),
                        style = LiquidTokens.TypographyTokens.HeroMetric.copy(fontSize = 40.sp),
                        color = LiquidTokens.Colors.TextPrimary
                    )
                    // Quick Preset Pills
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(1000L to "10 €", 2500L to "25 €", 5000L to "50 €", 10000L to "100 €").forEach { (preset, label) ->
                            Box(
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(LiquidTokens.Colors.CardSurfaceElevated)
                                    .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                                    .clickable { rawDigits = preset.toString() }
                                    .padding(horizontal = 12.dp, vertical = 5.dp)
                            ) {
                                Text(label, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
                            }
                        }
                    }
                }

                // Optional Note
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(LiquidTokens.Colors.CanvasBackground)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
                        .padding(horizontal = 14.dp, vertical = 10.dp)
                ) {
                    if (noteText.isEmpty()) {
                        Text("Ajouter un mot (ex : dîner, billet train…)", style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextSecondary)
                    }
                    BasicTextField(
                        value = noteText,
                        onValueChange = { noteText = it },
                        singleLine = true,
                        textStyle = LiquidTokens.TypographyTokens.Body.copy(color = LiquidTokens.Colors.TextPrimary),
                        cursorBrush = SolidColor(LiquidTokens.Colors.AccentFinance),
                        modifier = Modifier.fillMaxWidth()
                    )
                }

                // Circular Numeric Keypad
                val rows = listOf(
                    listOf("1", "2", "3"),
                    listOf("4", "5", "6"),
                    listOf("7", "8", "9"),
                    listOf("00", "0", "DEL")
                )
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    rows.forEach { row ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceEvenly
                        ) {
                            row.forEach { key ->
                                Box(
                                    modifier = Modifier
                                        .size(62.dp)
                                        .clip(CircleShape)
                                        .background(LiquidTokens.Colors.CardSurfaceElevated)
                                        .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                                        .clickable {
                                            rawDigits = when (key) {
                                                "DEL" -> rawDigits.dropLast(1).ifEmpty { "0" }
                                                "00" -> if (rawDigits.length <= 5) (rawDigits + "00").trimStart('0').ifEmpty { "0" } else rawDigits
                                                else -> if (rawDigits.length <= 6) (rawDigits + key).trimStart('0').ifEmpty { "0" } else rawDigits
                                            }
                                        },
                                    contentAlignment = Alignment.Center
                                ) {
                                    if (key == "DEL") {
                                        Icon(
                                            Icons.AutoMirrored.Filled.Backspace,
                                            contentDescription = "Effacer",
                                            tint = LiquidTokens.Colors.TextPrimary,
                                            modifier = Modifier.size(20.dp)
                                        )
                                    } else {
                                        Text(
                                            text = key,
                                            style = LiquidTokens.TypographyTokens.CardTitle,
                                            color = LiquidTokens.Colors.TextPrimary
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                // Launch Verified Payment Card
                val targetName = selectedContact?.name ?: "Camille"
                val canSend = amountMinor >= 100L
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(if (canSend) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.CardSurfaceElevated)
                        .clickable(enabled = canSend) {
                            onDismiss()
                            onPrepareSend(targetName, amountMinor, noteText)
                        }
                        .padding(vertical = 15.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = "Envoyer ${LiquidCurrency.format(amountMinor, "EUR")} à $targetName",
                        style = LiquidTokens.TypographyTokens.Headline,
                        color = if (canSend) LiquidTokens.Colors.CanvasBackground else LiquidTokens.Colors.TextSecondary
                    )
                }
            } else {
                // Receive Tab: Dynamic QR + NFC Sans-Contact
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(20.dp))
                        .background(LiquidTokens.Colors.CanvasBackground)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(20.dp))
                        .padding(20.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(14.dp)
                ) {
                    OledQrMatrixCanvas(
                        seed = "qelya://receive/$userDisplayName/$amountMinor",
                        size = 168.dp
                    )
                    Text(
                        text = userDisplayName,
                        style = LiquidTokens.TypographyTokens.CardTitle,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                    Text(
                        text = "Scannez ce QR ou approchez un téléphone en sans-contact",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextSecondary,
                        textAlign = TextAlign.Center
                    )

                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.16f))
                            .border(1.dp, LiquidTokens.Colors.AccentAction.copy(alpha = 0.5f), CircleShape)
                            .padding(horizontal = 14.dp, vertical = 7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Icon(Icons.Filled.Nfc, contentDescription = null, tint = LiquidTokens.Colors.AccentAction, modifier = Modifier.size(16.dp))
                        Text("NFC Sans-Contact actif", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.AccentAction)
                    }

                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(14.dp))
                            .background(LiquidTokens.Colors.CardSurfaceElevated)
                            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
                            .clickable {
                                clipboard.setText(AnnotatedString("https://qelya.pay/u/alex"))
                                copiedLink = true
                            }
                            .padding(vertical = 13.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Icon(
                                if (copiedLink) Icons.Filled.Check else Icons.Filled.ContentCopy,
                                contentDescription = null,
                                tint = if (copiedLink) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary,
                                modifier = Modifier.size(16.dp)
                            )
                            Text(
                                text = if (copiedLink) "Lien de paiement copié" else "Copier mon lien de paiement",
                                style = LiquidTokens.TypographyTokens.Headline,
                                color = if (copiedLink) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary
                            )
                        }
                    }
                }
            }
        }
    }
}

// ============================================================================
// Interactive 3D-Tilting OLED Titanium Virtual Card + Gyro/Tilt Parallax Shimmer
// + Qelya Mark + NFC Wave + Tap-to-Reveal PAN/CVV & Copy Toast
// ============================================================================

@Composable
fun InteractiveTitaniumVirtualCard(
    card: SingleUseVirtualCard,
    showFullDetails: Boolean,
    allowInlineReveal: Boolean = false,
    onClick: (() -> Unit)? = null,
    onCopiedFeedback: ((String) -> Unit)? = null,
    modifier: Modifier = Modifier
) {
    val context = androidx.compose.ui.platform.LocalContext.current
    val clipboard = LocalClipboardManager.current
    val density = LocalDensity.current.density

    var inlineRevealed by remember(card.cardId) { mutableStateOf(false) }
    val detailsVisible = showFullDetails || (allowInlineReveal && inlineRevealed)
    var copiedBadge by remember(card.cardId) { mutableStateOf(false) }

    var dragRotX by remember { mutableFloatStateOf(0f) }
    var dragRotY by remember { mutableFloatStateOf(0f) }
    var sensorTiltX by remember { mutableFloatStateOf(0f) }
    var sensorTiltY by remember { mutableFloatStateOf(0f) }

    // Real phone tilt/accelerometer parallax metallic shimmer (safely unregistered on dispose)
    androidx.compose.runtime.DisposableEffect(context) {
        val sensorManager = context.getSystemService(android.content.Context.SENSOR_SERVICE) as? android.hardware.SensorManager
        val sensor = sensorManager?.getDefaultSensor(android.hardware.Sensor.TYPE_GRAVITY)
            ?: sensorManager?.getDefaultSensor(android.hardware.Sensor.TYPE_ACCELEROMETER)

        val listener = object : android.hardware.SensorEventListener {
            override fun onSensorChanged(event: android.hardware.SensorEvent?) {
                val values = event?.values ?: return
                if (values.size >= 2) {
                    val nx = (values[0] / 9.81f).coerceIn(-1f, 1f)
                    val ny = ((values[1] - 4.5f) / 9.81f).coerceIn(-1f, 1f)
                    sensorTiltY = sensorTiltY * 0.82f + (-nx * 6.5f) * 0.18f
                    sensorTiltX = sensorTiltX * 0.82f + (ny * 5.0f) * 0.18f
                }
            }

            override fun onAccuracyChanged(sensor: android.hardware.Sensor?, accuracy: Int) = Unit
        }

        if (sensorManager != null && sensor != null) {
            runCatching {
                sensorManager.registerListener(listener, sensor, android.hardware.SensorManager.SENSOR_DELAY_UI)
            }
        }

        onDispose {
            runCatching {
                sensorManager?.unregisterListener(listener)
            }
        }
    }

    androidx.compose.runtime.LaunchedEffect(copiedBadge) {
        if (copiedBadge) {
            kotlinx.coroutines.delay(2_200L)
            copiedBadge = false
        }
    }

    val combinedRotX = (dragRotX + sensorTiltX).coerceIn(-12f, 12f)
    val combinedRotY = (dragRotY + sensorTiltY).coerceIn(-14f, 14f)

    val rotX by animateFloatAsState(targetValue = combinedRotX, animationSpec = LiquidTokens.Motion.microTapSpec(), label = "cardRotX")
    val rotY by animateFloatAsState(targetValue = combinedRotY, animationSpec = LiquidTokens.Motion.microTapSpec(), label = "cardRotY")
    val frostAlpha by animateFloatAsState(
        targetValue = if (card.isFrozen) 0.34f else 0f,
        animationSpec = LiquidTokens.Motion.ephemeralPresentSpec(),
        label = "cardFrostAlpha"
    )

    val cardShape = RoundedCornerShape(20.dp)
    Box(
        modifier = modifier
            .fillMaxWidth()
            .aspectRatio(1.66f)
            .graphicsLayer {
                rotationX = rotX
                rotationY = rotY
                cameraDistance = 14f * density
            }
            .clip(cardShape)
            .background(
                Brush.linearGradient(
                    colors = listOf(
                        LiquidTokens.Colors.CardSurfaceElevated,
                        Color(0xFF0E1629),
                        LiquidTokens.Colors.CardSurface
                    )
                )
            )
            .border(
                width = 1.dp,
                brush = Brush.linearGradient(
                    colors = if (card.isFrozen) {
                        listOf(LiquidTokens.Colors.AccentAction, LiquidTokens.Colors.AccentAction.copy(alpha = 0.4f))
                    } else {
                        listOf(
                            LiquidTokens.Colors.TextPrimary.copy(alpha = 0.22f),
                            LiquidTokens.Colors.CardBorder,
                            LiquidTokens.Colors.PillarArgent.copy(alpha = 0.32f)
                        )
                    }
                ),
                shape = cardShape
            )
            .pointerInput(card.cardId) {
                detectDragGestures(
                    onDragEnd = {
                        dragRotX = 0f
                        dragRotY = 0f
                    },
                    onDragCancel = {
                        dragRotX = 0f
                        dragRotY = 0f
                    },
                    onDrag = { _, dragAmount ->
                        dragRotY = (dragRotY + dragAmount.x * 0.12f).coerceIn(-10f, 10f)
                        dragRotX = (dragRotX - dragAmount.y * 0.12f).coerceIn(-8f, 8f)
                    }
                )
            }
            .clickable {
                if (allowInlineReveal) {
                    inlineRevealed = !inlineRevealed
                } else {
                    onClick?.invoke()
                }
            }
    ) {
        // Metallic titanium parallax specular sheen + subtle brushed diagonal band
        Canvas(modifier = Modifier.fillMaxSize()) {
            val shimmerCenter = Offset(
                x = size.width * (0.72f + rotY * 0.025f),
                y = size.height * (0.24f - rotX * 0.022f)
            )
            drawCircle(
                brush = Brush.radialGradient(
                    colors = listOf(
                        LiquidTokens.Colors.AccentAction.copy(alpha = 0.18f),
                        LiquidTokens.Colors.PillarArgent.copy(alpha = 0.09f),
                        Color.Transparent
                    ),
                    center = shimmerCenter,
                    radius = size.width * 0.58f
                ),
                radius = size.width * 0.58f,
                center = shimmerCenter
            )

            // Diagonal titanium sheen line driven by tilt
            val bandShift = (rotY / 14f) * size.width * 0.32f
            drawRect(
                brush = Brush.linearGradient(
                    colors = listOf(
                        Color.Transparent,
                        LiquidTokens.Colors.TextPrimary.copy(alpha = 0.07f),
                        Color.Transparent
                    ),
                    start = Offset(size.width * 0.15f + bandShift, 0f),
                    end = Offset(size.width * 0.65f + bandShift, size.height)
                )
            )

            if (frostAlpha > 0.01f) {
                drawRect(
                    brush = Brush.linearGradient(
                        colors = listOf(
                            LiquidTokens.Colors.AccentAction.copy(alpha = frostAlpha),
                            LiquidTokens.Colors.TextPrimary.copy(alpha = frostAlpha * 0.5f)
                        )
                    )
                )
            }
        }

        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(18.dp),
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            // Top Row: Qelya Concept A Brand Mark + Merchant Label | NFC Wave + TITANE Badge
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    os.liquidcards.design.QelyaBrandMark(size = 24.dp, isLive = !card.isFrozen, animateShimmer = false)
                    Text(
                        text = card.merchantName,
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                }

                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(
                        imageVector = Icons.Filled.Nfc,
                        contentDescription = "Sans-contact NFC",
                        tint = LiquidTokens.Colors.TextSecondary,
                        modifier = Modifier.size(16.dp)
                    )
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(
                                if (card.isFrozen) LiquidTokens.Colors.AccentAction.copy(alpha = 0.25f)
                                else LiquidTokens.Colors.AccentFinance.copy(alpha = 0.16f)
                            )
                            .padding(horizontal = 9.dp, vertical = 3.dp)
                    ) {
                        Text(
                            text = if (card.isFrozen) "GELÉE" else "TITANE",
                            style = LiquidTokens.TypographyTokens.Eyebrow,
                            color = if (card.isFrozen) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.AccentFinance
                        )
                    }
                }
            }

            // Middle Row: PAN + Inline Reveal/Copy Pill
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = if (detailsVisible) card.fullPan else card.maskedPan,
                    style = LiquidTokens.TypographyTokens.CardTitle.copy(letterSpacing = 1.4.sp, fontSize = 18.sp),
                    color = LiquidTokens.Colors.TextPrimary
                )

                if (allowInlineReveal) {
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(
                                if (copiedBadge) LiquidTokens.Colors.AccentFinance.copy(alpha = 0.22f)
                                else LiquidTokens.Colors.CanvasBackground.copy(alpha = 0.68f)
                            )
                            .border(
                                1.dp,
                                if (copiedBadge) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.CardBorder,
                                CircleShape
                            )
                            .clickable {
                                if (detailsVisible) {
                                    clipboard.setText(AnnotatedString(card.fullPan.replace(" ", "")))
                                    copiedBadge = true
                                    onCopiedFeedback?.invoke("Numéro de carte copié")
                                } else {
                                    inlineRevealed = true
                                }
                            }
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(
                            imageVector = when {
                                copiedBadge -> Icons.Filled.Check
                                detailsVisible -> Icons.Filled.ContentCopy
                                else -> Icons.Filled.Visibility
                            },
                            contentDescription = if (detailsVisible) "Copier le numéro" else "Afficher les numéros",
                            tint = if (copiedBadge) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary,
                            modifier = Modifier.size(13.dp)
                        )
                        Text(
                            text = when {
                                copiedBadge -> "Copié"
                                detailsVisible -> "Copier"
                                else -> "Voir"
                            },
                            style = LiquidTokens.TypographyTokens.MonoTelemetry,
                            color = if (copiedBadge) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary
                        )
                    }
                }
            }

            // Bottom Row: Holder, Expiry, CVV
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.Bottom
            ) {
                Column {
                    Text("TITULAIRE", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    Text(card.holderName, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    Column(horizontalAlignment = Alignment.End) {
                        Text("EXP.", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                        Text(card.expiry, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary)
                    }
                    Column(horizontalAlignment = Alignment.End) {
                        Text("CVV", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                        Text(if (detailsVisible) card.cvv else "•••", style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary)
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun VirtualCardModalSheet(
    card: SingleUseVirtualCard,
    onDismiss: () -> Unit,
    onToggleFreeze: () -> Unit,
    onGenerateSingleUse: () -> Unit
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var revealDetails by remember { mutableStateOf(false) }
    val clipboard = LocalClipboardManager.current
    var copiedPan by remember { mutableStateOf(false) }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = LiquidTokens.Colors.CardSurface,
        contentColor = LiquidTokens.Colors.TextPrimary
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            Text("Qelya • Carte Virtuelle", style = LiquidTokens.TypographyTokens.CardTitle, color = LiquidTokens.Colors.TextPrimary)
            Text("Glissez sur la carte pour l'incliner · Protégée par biométrie", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)

            InteractiveTitaniumVirtualCard(
                card = card,
                showFullDetails = revealDetails
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                CardControlPill(
                    icon = if (revealDetails) Icons.Filled.VisibilityOff else Icons.Filled.Visibility,
                    label = if (revealDetails) "Masquer" else "Afficher",
                    accent = LiquidTokens.Colors.AccentAction,
                    onClick = { revealDetails = !revealDetails },
                    modifier = Modifier.weight(1f)
                )
                CardControlPill(
                    icon = Icons.Filled.AcUnit,
                    label = if (card.isFrozen) "Dégeler" else "Geler",
                    accent = if (card.isFrozen) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAlert,
                    onClick = onToggleFreeze,
                    modifier = Modifier.weight(1f)
                )
                CardControlPill(
                    icon = if (copiedPan) Icons.Filled.Check else Icons.Filled.ContentCopy,
                    label = if (copiedPan) "Copié" else "Copier",
                    accent = LiquidTokens.Colors.AccentFinance,
                    onClick = {
                        clipboard.setText(AnnotatedString(card.fullPan.replace(" ", "")))
                        copiedPan = true
                    },
                    modifier = Modifier.weight(1f)
                )
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.AccentAction)
                    .clickable {
                        copiedPan = false
                        onGenerateSingleUse()
                    }
                    .padding(vertical = 13.dp),
                contentAlignment = Alignment.Center
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Icon(Icons.Filled.Refresh, contentDescription = null, tint = LiquidTokens.Colors.TextPrimary, modifier = Modifier.size(18.dp))
                    Text("Générer une carte éphémère 1×", style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                }
            }
        }
    }
}

@Composable
private fun CardControlPill(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    label: String,
    accent: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(LiquidTokens.Colors.CardSurfaceElevated)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
            .clickable(onClick = onClick)
            .padding(vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(5.dp)
    ) {
        Icon(icon, contentDescription = null, tint = accent, modifier = Modifier.size(18.dp))
        Text(label, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
    }
}

// ============================================================================
// DigitalReceiptBottomSheet — Clickable Transaction Detail Receipt
// ============================================================================

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DigitalReceiptBottomSheet(
    transaction: RecentTransaction,
    onDismiss: () -> Unit
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }
    val isIncoming = transaction.amountMinor > 0

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = LiquidTokens.Colors.CardSurface,
        contentColor = LiquidTokens.Colors.TextPrimary
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.CardSurfaceElevated),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(Icons.Filled.ReceiptLong, contentDescription = null, tint = LiquidTokens.Colors.AccentFinance, modifier = Modifier.size(22.dp))
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(transaction.merchantName, style = LiquidTokens.TypographyTokens.CardTitle, color = LiquidTokens.Colors.TextPrimary)
                    Text("${transaction.timestampLabel} · ${transaction.location}", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                }
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(LiquidTokens.Colors.CanvasBackground)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(16.dp))
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("MONTANT TOTAL", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.AccentFinance.copy(alpha = 0.16f))
                            .padding(horizontal = 9.dp, vertical = 3.dp)
                    ) {
                        Text("Confirmé", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.AccentFinance)
                    }
                }
                Text(
                    text = (if (isIncoming) "+" else "-") + LiquidCurrency.format(abs(transaction.amountMinor), transaction.currency),
                    style = LiquidTokens.TypographyTokens.HeroMetric,
                    color = if (isIncoming) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary
                )

                HorizontalDivider(color = LiquidTokens.Colors.CardBorder, thickness = 1.dp)

                ReceiptRow("Catégorie", transaction.category)
                ReceiptRow("Carte utilisée", "Carte Titane ••${transaction.cardLast4}")
                ReceiptRow("Référence", transaction.id.uppercase())

                if (transaction.items.isNotEmpty()) {
                    HorizontalDivider(color = LiquidTokens.Colors.CardBorder, thickness = 1.dp)
                    Text("DÉTAIL DU TICKET", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    transaction.items.forEach { (itemLabel, itemMinor) ->
                        ReceiptRow(itemLabel, LiquidCurrency.format(itemMinor, transaction.currency))
                    }
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.CardSurfaceElevated)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
                    .clickable {
                        val summary = "Reçu ${transaction.merchantName} · ${LiquidCurrency.format(abs(transaction.amountMinor), transaction.currency)} (${transaction.timestampLabel})"
                        clipboard.setText(AnnotatedString(summary))
                        copied = true
                    }
                    .padding(vertical = 13.dp),
                contentAlignment = Alignment.Center
            ) {
                Text(
                    text = if (copied) "Reçu copié dans le presse-papiers" else "Partager le reçu numérique",
                    style = LiquidTokens.TypographyTokens.Headline,
                    color = if (copied) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary
                )
            }
        }
    }
}

@Composable
private fun ReceiptRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Text(label, style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextSecondary)
        Text(value, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary, fontWeight = FontWeight.Medium)
    }
}
