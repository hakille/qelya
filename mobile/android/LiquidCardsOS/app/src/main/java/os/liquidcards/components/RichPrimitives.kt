package os.liquidcards.components

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Air
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.ExpandLess
import androidx.compose.material.icons.filled.ExpandMore
import androidx.compose.material.icons.filled.Nfc
import androidx.compose.material.icons.filled.RadioButtonUnchecked
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Shield
import androidx.compose.material.icons.filled.Umbrella
import androidx.compose.material.icons.filled.WaterDrop
import androidx.compose.material.icons.filled.WbSunny
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import os.liquidcards.core.ActionRiskLevel
import os.liquidcards.core.CalculatorCardData
import os.liquidcards.core.DataTableData
import os.liquidcards.core.KnowledgeCardData
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.PermissionDecision
import os.liquidcards.core.PermissionGateCardData
import os.liquidcards.core.PermissionStatus
import os.liquidcards.core.ProjectMicroActionData
import os.liquidcards.core.QrPayBadgeData
import os.liquidcards.core.QuizCardData
import os.liquidcards.core.QuizCategory
import os.liquidcards.core.SubscriptionGuardData
import os.liquidcards.core.TimelineStreamData
import os.liquidcards.core.WeatherWidgetData
import os.liquidcards.design.LiquidTokens
import java.text.NumberFormat
import java.util.Locale
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin

// ============================================================================
// 0x10 — WeatherWidgetCard
// Custom Compose Canvas weather icons, smooth Bezier hourly sparkline,
// 5-day temperature range bars, and rain advice.
// ============================================================================

@Composable
fun WeatherWidgetCard(
    data: WeatherWidgetData,
    modifier: Modifier = Modifier
) {
    var selectedHourIndex by remember(data.city) { mutableIntStateOf(0) }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(18.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // City + Hero Temperature + Canvas Weather Icon
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text(
                        text = "${data.city} · ${data.country}",
                        style = LiquidTokens.TypographyTokens.Eyebrow,
                        color = LiquidTokens.Colors.TextSecondary
                    )
                    val badgeColor = if (data.isLiveSource) LiquidTokens.Colors.PillarArgent else LiquidTokens.Colors.PillarTemps
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(badgeColor.copy(alpha = 0.16f))
                            .border(1.dp, badgeColor.copy(alpha = 0.45f), CircleShape)
                            .padding(horizontal = 7.dp, vertical = 2.dp)
                    ) {
                        Text(
                            text = data.sourceBadge,
                            style = LiquidTokens.TypographyTokens.MonoTelemetry,
                            color = badgeColor
                        )
                    }
                }
                Row(
                    verticalAlignment = Alignment.Bottom,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Text(
                        text = "${data.tempC}°",
                        style = LiquidTokens.TypographyTokens.HeroMetric,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                    Text(
                        text = "Ressenti ${data.feelsLikeC}°",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextSecondary,
                        modifier = Modifier.padding(bottom = 7.dp)
                    )
                }
                Text(
                    text = data.condition,
                    style = LiquidTokens.TypographyTokens.Body,
                    color = LiquidTokens.Colors.PillarTemps
                )
            }

            WeatherCanvasIcon(iconKind = data.iconKind, size = 56.dp)
        }

        // Metrics Strip
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            WeatherMetricPill(Icons.Filled.WaterDrop, "${data.humidityPct} %", "Humidité", Modifier.weight(1f))
            WeatherMetricPill(Icons.Filled.Air, "${data.windKmh} km/h", "Vent", Modifier.weight(1f))
            WeatherMetricPill(Icons.Filled.WbSunny, "UV ${data.uvIndex}", "Indice", Modifier.weight(1f))
        }

        // Smooth Bezier Hourly Sparkline
        if (data.hourly.size >= 2) {
            val minTemp = data.hourly.minOf { it.tempC }
            val maxTemp = data.hourly.maxOf { it.tempC }
            val span = max(1, maxTemp - minTemp)

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.CardSurface)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                val activeHour = data.hourly.getOrElse(selectedHourIndex) { data.hourly.first() }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("HEURE PAR HEURE", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    Text(
                        text = "${activeHour.hour} · ${activeHour.tempC}° · Pluie ${activeHour.precipPct} %",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = if (activeHour.precipPct >= 40) LiquidTokens.Colors.PillarTemps else LiquidTokens.Colors.TextPrimary
                    )
                }

                Canvas(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(64.dp)
                ) {
                    val count = data.hourly.size
                    val stepX = size.width / (count - 1).toFloat()
                    val padY = 10.dp.toPx()
                    val usableH = size.height - padY * 2f

                    val pts = data.hourly.mapIndexed { idx, h ->
                        val norm = (h.tempC - minTemp).toFloat() / span.toFloat()
                        Offset(
                            x = idx * stepX,
                            y = padY + usableH * (1f - norm)
                        )
                    }

                    val curvePath = Path().apply {
                        moveTo(pts.first().x, pts.first().y)
                        for (i in 0 until pts.lastIndex) {
                            val p0 = pts[i]
                            val p1 = pts[i + 1]
                            val midX = (p0.x + p1.x) * 0.5f
                            cubicTo(midX, p0.y, midX, p1.y, p1.x, p1.y)
                        }
                    }

                    val fillPath = Path().apply {
                        addPath(curvePath)
                        lineTo(pts.last().x, size.height)
                        lineTo(pts.first().x, size.height)
                        close()
                    }

                    drawPath(
                        path = fillPath,
                        brush = Brush.verticalGradient(
                            colors = listOf(
                                LiquidTokens.Colors.PillarTemps.copy(alpha = 0.28f),
                                Color.Transparent
                            )
                        )
                    )
                    drawPath(
                        path = curvePath,
                        color = LiquidTokens.Colors.PillarTemps,
                        style = Stroke(width = 2.5.dp.toPx(), cap = StrokeCap.Round)
                    )

                    pts.forEachIndexed { idx, pt ->
                        val isSelected = idx == selectedHourIndex
                        drawCircle(
                            color = if (isSelected) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.PillarTemps,
                            radius = if (isSelected) 5.dp.toPx() else 3.dp.toPx(),
                            center = pt
                        )
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    data.hourly.forEachIndexed { idx, h ->
                        val selected = idx == selectedHourIndex
                        Column(
                            modifier = Modifier
                                .clip(RoundedCornerShape(8.dp))
                                .background(if (selected) LiquidTokens.Colors.CardSurfaceElevated else Color.Transparent)
                                .clickable { selectedHourIndex = idx }
                                .padding(horizontal = 6.dp, vertical = 4.dp),
                            horizontalAlignment = Alignment.CenterHorizontally
                        ) {
                            Text(h.hour, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                            Text(
                                "${h.tempC}°",
                                style = LiquidTokens.TypographyTokens.NumericBody,
                                color = if (selected) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                            )
                        }
                    }
                }
            }
        }

        // 5-Day Temperature Range Bars + Precipitation Strip
        if (data.daily.isNotEmpty()) {
            val globalMin = data.daily.minOf { it.lowC }
            val globalMax = data.daily.maxOf { it.highC }
            val globalSpan = max(1, globalMax - globalMin).toFloat()

            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("PRÉVISIONS 5 JOURS", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    Text("Open-Meteo", style = LiquidTokens.TypographyTokens.MonoTelemetry, color = LiquidTokens.Colors.TextSecondary)
                }
                data.daily.forEach { day ->
                    val startFrac = ((day.lowC - globalMin) / globalSpan).coerceIn(0f, 1f)
                    val endFrac = ((day.highC - globalMin) / globalSpan).coerceIn(startFrac + 0.08f, 1f)
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(7.dp)
                    ) {
                        Text(
                            text = day.day,
                            style = LiquidTokens.TypographyTokens.Body,
                            color = LiquidTokens.Colors.TextPrimary,
                            modifier = Modifier.width(38.dp)
                        )
                        WeatherCanvasIcon(iconKind = day.iconKind, size = 21.dp)
                        Text(
                            text = "${day.precipPct}%",
                            style = LiquidTokens.TypographyTokens.MonoTelemetry,
                            color = if (day.precipPct >= 35) LiquidTokens.Colors.PillarTemps else LiquidTokens.Colors.TextSecondary,
                            modifier = Modifier.width(30.dp)
                        )
                        Text(
                            text = "${day.lowC}°",
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextSecondary,
                            modifier = Modifier.width(24.dp)
                        )
                        Canvas(
                            modifier = Modifier
                                .weight(1f)
                                .height(6.dp)
                        ) {
                            drawRoundRect(
                                color = LiquidTokens.Colors.CardBorder,
                                cornerRadius = CornerRadius(6f, 6f)
                            )
                            val barLeft = size.width * startFrac
                            val barWidth = max(12f, size.width * (endFrac - startFrac))
                            drawRoundRect(
                                brush = Brush.horizontalGradient(
                                    colors = listOf(
                                        LiquidTokens.Colors.PillarTemps,
                                        LiquidTokens.Colors.AccentAlert
                                    ),
                                    startX = barLeft,
                                    endX = barLeft + barWidth
                                ),
                                topLeft = Offset(barLeft, 0f),
                                size = Size(barWidth, size.height),
                                cornerRadius = CornerRadius(6f, 6f)
                            )
                        }
                        Text(
                            text = "${day.highC}°",
                            style = LiquidTokens.TypographyTokens.NumericBody,
                            color = LiquidTokens.Colors.TextPrimary,
                            modifier = Modifier.width(28.dp)
                        )
                    }
                }
            }
        }

        // Rain / Clothing Advice Pill
        if (data.advice.isNotBlank()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.12f))
                    .border(1.dp, LiquidTokens.Colors.AccentAction.copy(alpha = 0.4f), RoundedCornerShape(12.dp))
                    .padding(12.dp),
                verticalAlignment = Alignment.Top,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = Icons.Filled.Umbrella,
                    contentDescription = null,
                    tint = LiquidTokens.Colors.AccentAction,
                    modifier = Modifier.size(18.dp)
                )
                Text(
                    text = data.advice,
                    style = LiquidTokens.TypographyTokens.Body,
                    color = LiquidTokens.Colors.TextPrimary
                )
            }
        }
    }
}

@Composable
private fun WeatherMetricPill(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    value: String,
    label: String,
    modifier: Modifier = Modifier
) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(12.dp))
            .background(LiquidTokens.Colors.CardSurface)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp)
    ) {
        Icon(icon, contentDescription = null, tint = LiquidTokens.Colors.AccentAction, modifier = Modifier.size(15.dp))
        Column {
            Text(value, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
            Text(label, style = LiquidTokens.TypographyTokens.MonoTelemetry, color = LiquidTokens.Colors.TextSecondary)
        }
    }
}

@Composable
fun WeatherCanvasIcon(
    iconKind: String,
    size: Dp,
    modifier: Modifier = Modifier
) {
    val kind = iconKind.lowercase(Locale.US)
    Canvas(modifier = modifier.size(size)) {
        val w = this.size.width
        val h = this.size.height
        val cx = w * 0.5f
        val cy = h * 0.5f

        when {
            kind.contains("sun") || kind == "clear" -> {
                val r = w * 0.24f
                drawCircle(color = LiquidTokens.Colors.AccentAlert, radius = r, center = Offset(cx, cy))
                for (i in 0 until 8) {
                    val angle = Math.toRadians(i * 45.0)
                    val start = Offset(cx + (r * 1.35f) * cos(angle).toFloat(), cy + (r * 1.35f) * sin(angle).toFloat())
                    val end = Offset(cx + (r * 1.8f) * cos(angle).toFloat(), cy + (r * 1.8f) * sin(angle).toFloat())
                    drawLine(LiquidTokens.Colors.AccentAlert, start, end, strokeWidth = w * 0.06f, cap = StrokeCap.Round)
                }
            }
            kind.contains("rain") || kind.contains("storm") -> {
                drawCircle(color = LiquidTokens.Colors.TextSecondary, radius = w * 0.22f, center = Offset(w * 0.40f, h * 0.38f))
                drawCircle(color = LiquidTokens.Colors.TextPrimary.copy(alpha = 0.85f), radius = w * 0.20f, center = Offset(w * 0.62f, h * 0.42f))
                drawRoundRect(
                    color = LiquidTokens.Colors.TextPrimary.copy(alpha = 0.85f),
                    topLeft = Offset(w * 0.22f, h * 0.40f),
                    size = Size(w * 0.58f, h * 0.22f),
                    cornerRadius = CornerRadius(w * 0.12f, w * 0.12f)
                )
                listOf(0.32f, 0.50f, 0.68f).forEach { rx ->
                    drawLine(
                        color = LiquidTokens.Colors.AccentAction,
                        start = Offset(w * rx, h * 0.70f),
                        end = Offset(w * (rx - 0.05f), h * 0.88f),
                        strokeWidth = w * 0.07f,
                        cap = StrokeCap.Round
                    )
                }
            }
            kind.contains("partly") -> {
                drawCircle(color = LiquidTokens.Colors.AccentAlert, radius = w * 0.20f, center = Offset(w * 0.66f, h * 0.34f))
                drawCircle(color = LiquidTokens.Colors.TextPrimary.copy(alpha = 0.90f), radius = w * 0.21f, center = Offset(w * 0.40f, h * 0.52f))
                drawCircle(color = LiquidTokens.Colors.TextPrimary.copy(alpha = 0.90f), radius = w * 0.17f, center = Offset(w * 0.60f, h * 0.56f))
                drawRoundRect(
                    color = LiquidTokens.Colors.TextPrimary.copy(alpha = 0.90f),
                    topLeft = Offset(w * 0.20f, h * 0.54f),
                    size = Size(w * 0.58f, h * 0.20f),
                    cornerRadius = CornerRadius(w * 0.10f, w * 0.10f)
                )
            }
            else -> {
                drawCircle(color = LiquidTokens.Colors.TextSecondary, radius = w * 0.22f, center = Offset(w * 0.42f, h * 0.48f))
                drawCircle(color = LiquidTokens.Colors.TextPrimary.copy(alpha = 0.88f), radius = w * 0.20f, center = Offset(w * 0.62f, h * 0.52f))
                drawRoundRect(
                    color = LiquidTokens.Colors.TextPrimary.copy(alpha = 0.88f),
                    topLeft = Offset(w * 0.22f, h * 0.50f),
                    size = Size(w * 0.58f, h * 0.22f),
                    cornerRadius = CornerRadius(w * 0.11f, w * 0.11f)
                )
            }
        }
    }
}

// ============================================================================
// 0x11 — CalculatorInteractiveCard
// Live Compose Sliders recalculating loan amortization / currency / VAT + copy
// ============================================================================

@Composable
fun CalculatorInteractiveCard(
    data: CalculatorCardData,
    modifier: Modifier = Modifier
) {
    val clipboard = LocalClipboardManager.current
    val sliderValues = remember(data.title) {
        mutableStateMapOf<String, Double>().apply {
            data.sliders.forEach { put(it.id, it.value) }
        }
    }
    var copied by remember { mutableStateOf(false) }
    var showFormula by remember { mutableStateOf(false) }

    val nf = remember {
        NumberFormat.getNumberInstance(Locale.FRANCE).apply {
            minimumFractionDigits = 2
            maximumFractionDigits = 2
        }
    }
    val nfInt = remember { NumberFormat.getIntegerInstance(Locale.FRANCE) }

    val computed = remember(sliderValues.toMap(), data.mode) {
        val mode = data.mode.lowercase(Locale.US)
        when {
            mode.contains("loan") || mode.contains("credit") || mode.contains("pret") -> {
                val principal = sliderValues["principal"] ?: data.sliders.getOrNull(0)?.value ?: 250000.0
                val years = (sliderValues["years"] ?: data.sliders.getOrNull(1)?.value ?: 20.0).coerceAtLeast(1.0)
                val annualRate = sliderValues["rate"] ?: data.sliders.getOrNull(2)?.value ?: 3.4
                val months = (years * 12.0).roundToInt().coerceAtLeast(1)
                val r = (annualRate / 100.0) / 12.0
                val monthly = if (r <= 0.0) principal / months else {
                    val factor = (1.0 + r).pow(months.toDouble())
                    principal * (r * factor) / (factor - 1.0)
                }
                val totalInterest = max(0.0, monthly * months - principal)
                Triple(
                    "${nf.format(monthly)} €",
                    "/ mois",
                    "Coût total intérêts : ${nfInt.format(totalInterest.roundToInt())} € sur $months mois"
                )
            }
            mode.contains("tva") || mode.contains("vat") -> {
                val ht = sliderValues["amount"] ?: data.sliders.getOrNull(0)?.value ?: 1200.0
                val vatRate = sliderValues["vat"] ?: data.sliders.getOrNull(1)?.value ?: 20.0
                val vatAmount = ht * (vatRate / 100.0)
                val ttc = ht + vatAmount
                Triple(
                    "${nf.format(ttc)} €",
                    "TTC",
                    "Dont TVA (${nf.format(vatRate)} %) : ${nf.format(vatAmount)} €"
                )
            }
            mode.contains("currency") || mode.contains("fx") || mode.contains("devise") -> {
                val eur = sliderValues["amount"] ?: data.sliders.getOrNull(0)?.value ?: 150.0
                val rate = sliderValues["rate"] ?: data.sliders.getOrNull(1)?.value ?: 1.08
                val converted = eur * rate
                val targetUnit = data.unit?.takeIf { it.isNotBlank() } ?: "USD"
                Triple(
                    if (rate > 50.0) "${nfInt.format(converted.roundToInt())} $targetUnit" else "${nf.format(converted)} $targetUnit",
                    "BCE",
                    "${nf.format(eur)} € · Taux ${nf.format(rate)}"
                )
            }
            else -> Triple(data.resultDisplay, data.unit ?: "", data.expression)
        }
    }

    val isCurrencyMode = remember(data.mode) {
        val m = data.mode.lowercase(Locale.US)
        m.contains("currency") || m.contains("fx") || m.contains("devise")
    }
    val fxBaseAmount = sliderValues["amount"] ?: data.sliders.firstOrNull()?.value ?: 100.0
    val fxTableRows = remember(fxBaseAmount) {
        listOf(
            Triple("USD", "Dollar US", 1.085),
            Triple("GBP", "Livre Sterling", 0.842),
            Triple("CHF", "Franc Suisse", 0.938),
            Triple("JPY", "Yen Japonais", 164.8),
            Triple("XOF", "Franc CFA", 655.957),
            Triple("CAD", "Dollar CA", 1.505)
        )
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(18.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        // Result Hero Banner
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text("RÉSULTAT EN DIRECT", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                Row(
                    verticalAlignment = Alignment.Bottom,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text(
                        text = computed.first,
                        style = LiquidTokens.TypographyTokens.HeroMetric,
                        color = LiquidTokens.Colors.AccentFinance
                    )
                    if (computed.second.isNotBlank()) {
                        Text(
                            text = computed.second,
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextSecondary,
                            modifier = Modifier.padding(bottom = 7.dp)
                        )
                    }
                }
                Text(computed.third, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
            }

            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Box(
                    modifier = Modifier
                        .size(34.dp)
                        .clip(CircleShape)
                        .background(LiquidTokens.Colors.CardSurface)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                        .clickable {
                            data.sliders.forEach { sliderValues[it.id] = it.value }
                            copied = false
                        },
                    contentAlignment = Alignment.Center
                ) {
                    Icon(Icons.Filled.Refresh, contentDescription = "Réinitialiser", tint = LiquidTokens.Colors.TextSecondary, modifier = Modifier.size(16.dp))
                }

                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (copied) LiquidTokens.Colors.AccentFinance.copy(alpha = 0.2f) else LiquidTokens.Colors.CardSurface)
                        .border(1.dp, if (copied) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.CardBorder, CircleShape)
                        .clickable {
                            clipboard.setText(AnnotatedString("${computed.first} ${computed.second}".trim()))
                            copied = true
                        }
                        .padding(horizontal = 10.dp, vertical = 7.dp)
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        Icon(
                            if (copied) Icons.Filled.Check else Icons.Filled.ContentCopy,
                            contentDescription = "Copier",
                            tint = if (copied) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary,
                            modifier = Modifier.size(14.dp)
                        )
                        Text(
                            text = if (copied) "Copié" else "Copier",
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = if (copied) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary
                        )
                    }
                }
            }
        }

        // Interactive Sliders
        data.sliders.forEach { slider ->
            val currentVal = sliderValues[slider.id] ?: slider.value
            val formattedVal = if (slider.step < 1.0) {
                "${nf.format(currentVal)} ${slider.unit}".trim()
            } else {
                "${nfInt.format(currentVal.roundToInt())} ${slider.unit}".trim()
            }

            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(LiquidTokens.Colors.CardSurface)
                    .padding(horizontal = 12.dp, vertical = 8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween
                ) {
                    Text(slider.label, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                    Text(formattedVal, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary)
                }
                Slider(
                    value = currentVal.toFloat().coerceIn(slider.min.toFloat(), slider.max.toFloat()),
                    onValueChange = { raw ->
                        val stepped = if (slider.step > 0.0) {
                            (raw / slider.step).roundToInt() * slider.step
                        } else raw.toDouble()
                        sliderValues[slider.id] = stepped.coerceIn(slider.min, slider.max)
                        copied = false
                    },
                    valueRange = slider.min.toFloat()..slider.max.toFloat(),
                    colors = SliderDefaults.colors(
                        thumbColor = LiquidTokens.Colors.AccentFinance,
                        activeTrackColor = LiquidTokens.Colors.AccentFinance,
                        inactiveTrackColor = LiquidTokens.Colors.CardBorder
                    )
                )
            }
        }

        // Live FX Multi-Currency Conversion Table (shown in currency/FX mode or when live FX rates exist)
        if (isCurrencyMode || data.fxRatesSummary.isNotEmpty()) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.CardSurface)
                    .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(data.sourceBadge.uppercase(Locale.FRANCE), style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    Text(
                        text = if (data.isLiveSource) "BCE · En direct" else "Base ${nfInt.format(fxBaseAmount.roundToInt())} €",
                        style = LiquidTokens.TypographyTokens.MonoTelemetry,
                        color = LiquidTokens.Colors.AccentFinance
                    )
                }
                if (data.fxRatesSummary.isNotEmpty()) {
                    data.fxRatesSummary.chunked(2).forEach { pair ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            pair.forEach { (currencyLabel, formattedValue) ->
                                Column(
                                    modifier = Modifier
                                        .weight(1f)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(LiquidTokens.Colors.SurfaceInset)
                                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(10.dp))
                                        .clickable {
                                            clipboard.setText(AnnotatedString(formattedValue))
                                            copied = true
                                        }
                                        .padding(horizontal = 10.dp, vertical = 7.dp),
                                    verticalArrangement = Arrangement.spacedBy(2.dp)
                                ) {
                                    Text(currencyLabel, style = LiquidTokens.TypographyTokens.MonoTelemetry, color = LiquidTokens.Colors.TextSecondary)
                                    Text(formattedValue, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary)
                                }
                            }
                            if (pair.size == 1) {
                                Spacer(modifier = Modifier.weight(1f))
                            }
                        }
                    }
                } else {
                    fxTableRows.chunked(2).forEach { pair ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            pair.forEach { (code, name, fxRate) ->
                                val convertedVal = fxBaseAmount * fxRate
                                val formattedConverted = if (fxRate > 50.0) {
                                    "${nfInt.format(convertedVal.roundToInt())} $code"
                                } else {
                                    "${nf.format(convertedVal)} $code"
                                }
                                Column(
                                    modifier = Modifier
                                        .weight(1f)
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(LiquidTokens.Colors.SurfaceInset)
                                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(10.dp))
                                        .clickable {
                                            clipboard.setText(AnnotatedString(formattedConverted))
                                            copied = true
                                        }
                                        .padding(horizontal = 10.dp, vertical = 7.dp),
                                    verticalArrangement = Arrangement.spacedBy(2.dp)
                                ) {
                                    Text(name, style = LiquidTokens.TypographyTokens.MonoTelemetry, color = LiquidTokens.Colors.TextSecondary)
                                    Text(formattedConverted, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.TextPrimary)
                                }
                            }
                        }
                    }
                }
            }
        }

        // Expandable Formula Steps
        if (data.formulaSteps.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { showFormula = !showFormula }
                    .padding(vertical = 2.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("Détail du calcul", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.AccentAction)
                Icon(
                    if (showFormula) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore,
                    contentDescription = null,
                    tint = LiquidTokens.Colors.AccentAction,
                    modifier = Modifier.size(16.dp)
                )
            }
            AnimatedVisibility(visible = showFormula) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    data.formulaSteps.forEach { step ->
                        Text("• $step", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                    }
                }
            }
        }
    }
}

// ============================================================================
// 0x12 — QuizInteractiveCard
// Progress bar, tactile options with Emerald/Amber feedback, explanation,
// Canvas score ring, and guided_choice mode.
// ============================================================================

@Composable
fun QuizInteractiveCard(
    data: QuizCardData,
    onActionIntent: (String) -> Unit,
    bestScore: Int = 0,
    onSelectQuizCategory: ((QuizCategory) -> Unit)? = null,
    onQuizCompleted: ((score: Int, total: Int, bestStreakInRun: Int) -> Unit)? = null,
    modifier: Modifier = Modifier
) {
    if (data.questions.isEmpty()) return

    val isGuided = data.mode.lowercase(Locale.US).contains("guided") ||
        data.questions.all { it.correctOptionId == null }

    var currentIndex by remember(data.topic, data.categoryId) { mutableIntStateOf(0) }
    val answers = remember(data.topic, data.categoryId) { mutableStateMapOf<String, String>() }
    var finished by remember(data.topic, data.categoryId) { mutableStateOf(false) }

    val total = data.questions.size
    val currentQuestion = data.questions[currentIndex.coerceIn(0, total - 1)]
    val pickedId = answers[currentQuestion.id]
    val correctCount = data.questions.count { q ->
        val p = answers[q.id]
        p != null && q.correctOptionId != null && p == q.correctOptionId
    }
    var streak = 0
    var maxStreakInRun = 0
    for (q in data.questions) {
        val p = answers[q.id] ?: break
        if (q.correctOptionId != null && p == q.correctOptionId) {
            streak += 1
            if (streak > maxStreakInRun) maxStreakInRun = streak
        } else {
            streak = 0
        }
    }
    val scoreRatio = if (total > 0) correctCount.toFloat() / total.toFloat() else 0f

    val categories = data.availableCategories.ifEmpty { QuizCategory.entries }

    androidx.compose.runtime.LaunchedEffect(finished) {
        if (finished && !isGuided) {
            onQuizCompleted?.invoke(correctCount, total, maxStreakInRun)
        }
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(18.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        // 5-Category Quick Selector Row (quiz mode only)
        if (!isGuided) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                categories.forEach { category ->
                    val isCurrentTopic = data.categoryId.equals(category.id, ignoreCase = true) ||
                        data.topic.contains(category.label.substringBefore(" "), ignoreCase = true)
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(
                                if (isCurrentTopic) LiquidTokens.Colors.PillarProjets.copy(alpha = 0.20f)
                                else LiquidTokens.Colors.CardSurface
                            )
                            .border(
                                1.dp,
                                if (isCurrentTopic) LiquidTokens.Colors.PillarProjets else LiquidTokens.Colors.CardBorder,
                                CircleShape
                            )
                            .clickable {
                                if (onSelectQuizCategory != null) {
                                    onSelectQuizCategory(category)
                                } else {
                                    onActionIntent("quiz ${category.label}")
                                }
                            }
                            .padding(horizontal = 10.dp, vertical = 5.dp)
                    ) {
                        Text(
                            text = "${category.emoji} ${category.label}",
                            style = LiquidTokens.TypographyTokens.MonoTelemetry,
                            color = if (isCurrentTopic) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                        )
                    }
                }
            }
        }

        // Progress Bar + Live Streak / Record Badge
        val progress = if (finished) 1f else (currentIndex + 1).toFloat() / total.toFloat()
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = if (isGuided) "CHOIX GUIDÉ" else "QUIZ INTERACTIF",
                style = LiquidTokens.TypographyTokens.Eyebrow,
                color = LiquidTokens.Colors.PillarProjets
            )
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                if (!isGuided && (streak > 0 || bestScore > 0)) {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.AccentFinance.copy(alpha = 0.16f))
                            .border(1.dp, LiquidTokens.Colors.AccentFinance.copy(alpha = 0.45f), CircleShape)
                            .padding(horizontal = 7.dp, vertical = 2.dp)
                    ) {
                        Text(
                            text = if (streak > 0) "Série $streak" else "Record $bestScore",
                            style = LiquidTokens.TypographyTokens.MonoTelemetry,
                            color = LiquidTokens.Colors.AccentFinance
                        )
                    }
                }
                Text(
                    text = if (finished) "Terminé" else "${currentIndex + 1} / $total",
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.TextSecondary
                )
            }
        }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(5.dp)
                .clip(CircleShape)
                .background(LiquidTokens.Colors.CardBorder)
        ) {
            Box(
                modifier = Modifier
                    .fillMaxWidth(progress)
                    .height(5.dp)
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.PillarProjets)
            )
        }

        if (finished) {
            // Final Score Ring / Guided Recommendation
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(14.dp))
                    .background(LiquidTokens.Colors.CardSurface)
                    .padding(14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                Box(modifier = Modifier.size(64.dp), contentAlignment = Alignment.Center) {
                    Canvas(modifier = Modifier.fillMaxSize()) {
                        drawCircle(
                            color = LiquidTokens.Colors.CardBorder,
                            style = Stroke(width = 6.dp.toPx())
                        )
                        drawArc(
                            color = if (isGuided || scoreRatio >= 0.5f) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAlert,
                            startAngle = -90f,
                            sweepAngle = 360f * (if (isGuided) 1f else scoreRatio),
                            useCenter = false,
                            style = Stroke(width = 6.dp.toPx(), cap = StrokeCap.Round)
                        )
                    }
                    Text(
                        text = if (isGuided) "Prêt" else "$correctCount/$total",
                        style = LiquidTokens.TypographyTokens.NumericBody,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                }

                Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        text = if (isGuided) "Votre sélection est prête" else if (scoreRatio >= 0.5f) "Bravo, excellent score !" else "Bon entraînement !",
                        style = LiquidTokens.TypographyTokens.Headline,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                    Text(
                        text = if (isGuided) {
                            "Nous avons retenu vos préférences pour préparer vos cartes sur mesure."
                        } else {
                            "${(scoreRatio * 100).roundToInt()} % de bonnes réponses sur « ${data.topic} »."
                        },
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextSecondary
                    )
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(12.dp))
                        .background(LiquidTokens.Colors.CardSurface)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
                        .clickable {
                            answers.clear()
                            currentIndex = 0
                            finished = false
                        }
                        .padding(vertical = 10.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text("Recommencer", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextPrimary)
                }
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(12.dp))
                        .background(LiquidTokens.Colors.AccentAction)
                        .clickable { onActionIntent(if (isGuided) "tableau comparatif train" else "guide tokyo") }
                        .padding(vertical = 10.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = if (isGuided) "Voir les trains" else "Approfondir",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = LiquidTokens.Colors.TextPrimary
                    )
                }
            }
        } else {
            if (currentIndex == 0 && data.intro.isNotBlank()) {
                Text(data.intro, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
            }

            Text(
                text = currentQuestion.prompt,
                style = LiquidTokens.TypographyTokens.Headline,
                color = LiquidTokens.Colors.TextPrimary
            )

            val letters = listOf("A", "B", "C", "D", "E")
            currentQuestion.options.forEachIndexed { idx, opt ->
                val isSelected = pickedId == opt.id
                val isCorrect = !isGuided && currentQuestion.correctOptionId == opt.id
                val isWrongPick = !isGuided && isSelected && currentQuestion.correctOptionId != null && !isCorrect

                val borderColor = when {
                    pickedId != null && isCorrect -> LiquidTokens.Colors.AccentFinance
                    isWrongPick -> LiquidTokens.Colors.AccentAlert
                    isSelected -> LiquidTokens.Colors.AccentAction
                    else -> LiquidTokens.Colors.CardBorder
                }
                val bgColor = when {
                    pickedId != null && isCorrect -> LiquidTokens.Colors.AccentFinance.copy(alpha = 0.14f)
                    isWrongPick -> LiquidTokens.Colors.AccentAlert.copy(alpha = 0.14f)
                    isSelected -> LiquidTokens.Colors.AccentAction.copy(alpha = 0.16f)
                    else -> LiquidTokens.Colors.CardSurface
                }

                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .background(bgColor)
                        .border(1.dp, borderColor, RoundedCornerShape(14.dp))
                        .clickable(enabled = pickedId == null || isGuided) {
                            answers[currentQuestion.id] = opt.id
                        }
                        .padding(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(26.dp)
                            .clip(CircleShape)
                            .background(borderColor.copy(alpha = 0.22f)),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = letters.getOrElse(idx) { "${idx + 1}" },
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextPrimary
                        )
                    }
                    Column(modifier = Modifier.weight(1f)) {
                        Text(opt.label, style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextPrimary)
                        opt.detail?.let { detail ->
                            Text(detail, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                        }
                    }
                    if (pickedId != null && isCorrect) {
                        Icon(Icons.Filled.CheckCircle, contentDescription = null, tint = LiquidTokens.Colors.AccentFinance, modifier = Modifier.size(18.dp))
                    } else if (isWrongPick) {
                        Icon(Icons.Filled.Close, contentDescription = null, tint = LiquidTokens.Colors.AccentAlert, modifier = Modifier.size(18.dp))
                    }
                }
            }

            // Explanation Callout + Next Step
            AnimatedVisibility(visible = pickedId != null) {
                Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(LiquidTokens.Colors.CardSurfaceElevated)
                            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
                            .padding(12.dp)
                    ) {
                        Text(
                            text = currentQuestion.explanation,
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextPrimary
                        )
                    }
                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(12.dp))
                            .background(LiquidTokens.Colors.AccentAction)
                            .clickable {
                                if (currentIndex < total - 1) currentIndex += 1 else finished = true
                            }
                            .padding(vertical = 11.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = if (currentIndex < total - 1) "Question suivante" else "Voir le résumé",
                            style = LiquidTokens.TypographyTokens.Headline,
                            color = LiquidTokens.Colors.TextPrimary
                        )
                    }
                }
            }
        }
    }
}

// ============================================================================
// 0x13 — KnowledgeEditorialCard
// 16:9 editorial header, 2-column Faits clés, expandable sections, source chips
// ============================================================================

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun KnowledgeEditorialCard(
    data: KnowledgeCardData,
    modifier: Modifier = Modifier
) {
    val expandedSections = remember(data.entityTitle) {
        mutableStateMapOf<Int, Boolean>().apply { put(0, true) }
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(18.dp)),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        // 16:9 Architectural OLED Editorial Header
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .background(LiquidTokens.Colors.CardSurface)
        ) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val accent = if (data.imageKey == "tokyo") LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.AccentAction
                // Architectural skyline / meridian geometry in OLED palette
                for (i in 1..6) {
                    val y = size.height * (i / 7f)
                    drawLine(
                        color = LiquidTokens.Colors.CardBorder.copy(alpha = 0.45f),
                        start = Offset(0f, y),
                        end = Offset(size.width, y),
                        strokeWidth = 1f
                    )
                }
                drawCircle(
                    color = accent.copy(alpha = 0.22f),
                    radius = size.height * 0.48f,
                    center = Offset(size.width * 0.82f, size.height * 0.34f)
                )
                drawCircle(
                    color = accent.copy(alpha = 0.45f),
                    radius = size.height * 0.24f,
                    center = Offset(size.width * 0.82f, size.height * 0.34f),
                    style = Stroke(width = 1.5.dp.toPx())
                )
                // Skyline silhouette bars
                val barHeights = listOf(0.28f, 0.44f, 0.62f, 0.38f, 0.72f, 0.48f, 0.34f, 0.56f)
                val barW = size.width / (barHeights.size * 1.4f)
                barHeights.forEachIndexed { idx, hFrac ->
                    val left = idx * (barW * 1.35f) + 18f
                    drawRoundRect(
                        color = LiquidTokens.Colors.CardSurfaceElevated.copy(alpha = 0.85f),
                        topLeft = Offset(left, size.height * (1f - hFrac * 0.55f)),
                        size = Size(barW, size.height * hFrac * 0.55f),
                        cornerRadius = CornerRadius(6f, 6f)
                    )
                }
                drawRect(
                    brush = Brush.verticalGradient(
                        colors = listOf(Color.Transparent, LiquidTokens.Colors.CanvasBackground.copy(alpha = 0.92f))
                    )
                )
            }

            val isLiveWiki = data.isLiveSource ||
                data.sources.any { it.title.contains("Wikip", ignoreCase = true) || it.domain.contains("wikipedia", ignoreCase = true) }
            val monogram = remember(data.entityTitle) {
                data.entityTitle.split(" ")
                    .mapNotNull { it.firstOrNull()?.uppercaseChar()?.toString() }
                    .take(2)
                    .joinToString("")
                    .ifBlank { "Q" }
            }

            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(16.dp),
                verticalArrangement = Arrangement.SpaceBetween
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Box(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(LiquidTokens.Colors.CanvasBackground.copy(alpha = 0.80f))
                                .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                                .padding(horizontal = 10.dp, vertical = 4.dp)
                        ) {
                            Text(data.categoryBadge, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.AccentAction)
                        }
                        if (isLiveWiki) {
                            Row(
                                modifier = Modifier
                                    .clip(CircleShape)
                                    .background(LiquidTokens.Colors.AccentFinance.copy(alpha = 0.18f))
                                    .border(1.dp, LiquidTokens.Colors.AccentFinance.copy(alpha = 0.5f), CircleShape)
                                    .padding(horizontal = 8.dp, vertical = 4.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(4.dp)
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(6.dp)
                                        .clip(CircleShape)
                                        .background(LiquidTokens.Colors.AccentFinance)
                                )
                                Text(data.sourceBadge, style = LiquidTokens.TypographyTokens.MonoTelemetry, color = LiquidTokens.Colors.AccentFinance)
                            }
                        }
                    }

                    // Visual Entity Crest Medallion
                    Box(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(RoundedCornerShape(12.dp))
                            .background(LiquidTokens.Colors.CanvasBackground.copy(alpha = 0.78f))
                            .border(1.dp, LiquidTokens.Colors.AccentAction.copy(alpha = 0.55f), RoundedCornerShape(12.dp)),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = monogram,
                            style = LiquidTokens.TypographyTokens.Headline,
                            color = LiquidTokens.Colors.TextPrimary
                        )
                    }
                }

                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(data.entityTitle, style = LiquidTokens.TypographyTokens.CardTitle, color = LiquidTokens.Colors.TextPrimary)
                    Text(data.subtitle, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary, maxLines = 2)
                }
            }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .padding(bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Text(data.summary, style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextPrimary)

            // 2-Column Faits clés Grid
            if (data.keyFacts.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("FAITS CLÉS", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    data.keyFacts.chunked(2).forEach { pair ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp)
                        ) {
                            pair.forEach { fact ->
                                Column(
                                    modifier = Modifier
                                        .weight(1f)
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(LiquidTokens.Colors.CardSurface)
                                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
                                        .padding(10.dp),
                                    verticalArrangement = Arrangement.spacedBy(2.dp)
                                ) {
                                    Text(fact.label, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                                    Text(fact.value, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                                }
                            }
                            if (pair.size == 1) {
                                Spacer(modifier = Modifier.weight(1f))
                            }
                        }
                    }
                }
            }

            // Expandable Sections
            data.sections.forEachIndexed { idx, section ->
                val isOpen = expandedSections[idx] == true
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(LiquidTokens.Colors.CardSurface)
                        .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
                        .clickable { expandedSections[idx] = !isOpen }
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(section.heading, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
                        Icon(
                            if (isOpen) Icons.Filled.ExpandLess else Icons.Filled.ExpandMore,
                            contentDescription = null,
                            tint = LiquidTokens.Colors.TextSecondary,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    AnimatedVisibility(visible = isOpen) {
                        Text(section.body, style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextSecondary)
                    }
                }
            }

            // Source Chips
            if (data.sources.isNotEmpty()) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    data.sources.forEach { src ->
                        Box(
                            modifier = Modifier
                                .clip(CircleShape)
                                .background(LiquidTokens.Colors.CardSurface)
                                .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                                .padding(horizontal = 10.dp, vertical = 5.dp)
                        ) {
                            Text(
                                text = "${src.title} · ${src.domain}",
                                style = LiquidTokens.TypographyTokens.Caption,
                                color = LiquidTokens.Colors.TextSecondary
                            )
                        }
                    }
                }
            }
        }
    }
}

// ============================================================================
// 0x14 — StructuredDataTable
// Horizontal-scroll dark OLED table with highlighted row & tabular numbers
// ============================================================================

@Composable
fun StructuredDataTable(
    data: DataTableData,
    modifier: Modifier = Modifier
) {
    if (data.columns.isEmpty()) return

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(16.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(data.caption, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
            Text(
                text = "${data.rows.size} lignes",
                style = LiquidTokens.TypographyTokens.Caption,
                color = LiquidTokens.Colors.TextSecondary
            )
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
        ) {
            // Table Header
            Row(
                modifier = Modifier
                    .clip(RoundedCornerShape(topStart = 10.dp, topEnd = 10.dp))
                    .background(LiquidTokens.Colors.CardSurfaceElevated)
                    .padding(vertical = 9.dp, horizontal = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(14.dp)
            ) {
                data.columns.forEachIndexed { idx, col ->
                    Text(
                        text = col.uppercase(Locale.FRANCE),
                        style = LiquidTokens.TypographyTokens.Eyebrow,
                        color = LiquidTokens.Colors.TextSecondary,
                        modifier = Modifier.width(if (idx == 0) 96.dp else 88.dp)
                    )
                }
            }

            data.rows.forEachIndexed { rowIdx, row ->
                val highlighted = data.highlightRow == rowIdx
                HorizontalDivider(color = LiquidTokens.Colors.CardBorder, thickness = 1.dp)
                Row(
                    modifier = Modifier
                        .background(
                            if (highlighted) LiquidTokens.Colors.AccentFinance.copy(alpha = 0.14f)
                            else LiquidTokens.Colors.CardSurface
                        )
                        .padding(vertical = 10.dp, horizontal = 10.dp),
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    row.forEachIndexed { colIdx, cell ->
                        Text(
                            text = cell,
                            style = if (colIdx == row.lastIndex) LiquidTokens.TypographyTokens.NumericBody else LiquidTokens.TypographyTokens.Body,
                            color = when {
                                highlighted && colIdx == row.lastIndex -> LiquidTokens.Colors.AccentFinance
                                highlighted -> LiquidTokens.Colors.TextPrimary
                                else -> LiquidTokens.Colors.TextPrimary
                            },
                            fontWeight = if (highlighted) FontWeight.SemiBold else FontWeight.Normal,
                            modifier = Modifier.width(if (colIdx == 0) 96.dp else 88.dp),
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis
                        )
                    }
                }
            }
        }
    }
}

// ============================================================================
// 0x15 — PermissionGateCardComposable
// Explainable AI Approval Card: Action, Pourquoi, Impact, Réversibilité,
// 3 tactile actions (Autoriser une fois / Toujours autoriser / Refuser).
// ============================================================================

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PermissionGateCardComposable(
    data: PermissionGateCardData,
    onResolve: (requestId: String, decision: PermissionDecision) -> Unit,
    modifier: Modifier = Modifier
) {
    val riskAccent = when (data.riskLevel) {
        ActionRiskLevel.HIGH -> LiquidTokens.Colors.AccentAlert
        ActionRiskLevel.MODERATE -> LiquidTokens.Colors.AccentAlert
        ActionRiskLevel.LOW -> LiquidTokens.Colors.AccentAction
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, riskAccent.copy(alpha = 0.5f), RoundedCornerShape(18.dp))
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        // Header
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(CircleShape)
                    .background(riskAccent.copy(alpha = 0.16f)),
                contentAlignment = Alignment.Center
            ) {
                Icon(Icons.Filled.Shield, contentDescription = null, tint = riskAccent, modifier = Modifier.size(18.dp))
            }
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "${data.appName} · ${data.domain.label}",
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = riskAccent
                )
                Text(
                    text = data.actionTitle,
                    style = LiquidTokens.TypographyTokens.Headline,
                    color = LiquidTokens.Colors.TextPrimary
                )
            }
        }

        // Structured Explainability Rows
        PermissionFactBlock(label = "POURQUOI", value = data.reasoning)
        PermissionFactBlock(label = "IMPACT", value = data.impactSummary)

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(10.dp))
                    .background(LiquidTokens.Colors.CardSurface)
                    .padding(10.dp)
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("RÉVERSIBILITÉ", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    Text(
                        text = if (data.reversible) "Annulable à tout moment" else "Action définitive",
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = if (data.reversible) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAlert
                    )
                }
            }
            Box(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(10.dp))
                    .background(LiquidTokens.Colors.CardSurface)
                    .padding(10.dp)
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("NIVEAU DE RISQUE", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
                    Text(
                        text = data.riskLevel.label,
                        style = LiquidTokens.TypographyTokens.Caption,
                        color = riskAccent
                    )
                }
            }
        }

        if (data.dataAccessed.isNotEmpty()) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp)
            ) {
                data.dataAccessed.forEach { scope ->
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.CardSurface)
                            .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                            .padding(horizontal = 9.dp, vertical = 4.dp)
                    ) {
                        Text(scope, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                    }
                }
            }
        }

        // 3 Decision Buttons OR Resolved Pill
        if (data.status == PermissionStatus.PENDING) {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(12.dp))
                        .background(LiquidTokens.Colors.AccentFinance)
                        .clickable { onResolve(data.requestId, PermissionDecision.APPROVE_ONCE) }
                        .padding(vertical = 12.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = PermissionDecision.APPROVE_ONCE.label,
                        style = LiquidTokens.TypographyTokens.Headline,
                        color = LiquidTokens.Colors.CanvasBackground
                    )
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(12.dp))
                            .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.18f))
                            .border(1.dp, LiquidTokens.Colors.AccentAction, RoundedCornerShape(12.dp))
                            .clickable { onResolve(data.requestId, PermissionDecision.APPROVE_ALWAYS_DOMAIN) }
                            .padding(vertical = 10.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = PermissionDecision.APPROVE_ALWAYS_DOMAIN.label,
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.TextPrimary
                        )
                    }
                    Box(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(12.dp))
                            .background(LiquidTokens.Colors.CardSurface)
                            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(12.dp))
                            .clickable { onResolve(data.requestId, PermissionDecision.DENY) }
                            .padding(vertical = 10.dp),
                        contentAlignment = Alignment.Center
                    ) {
                        Text(
                            text = PermissionDecision.DENY.label,
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = LiquidTokens.Colors.AccentAlert
                        )
                    }
                }
            }
        } else {
            val resolvedColor = if (data.status == PermissionStatus.DENIED) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.AccentFinance
            val resolvedText = when (data.status) {
                PermissionStatus.APPROVED_ONCE -> "Autorisé pour cette action"
                PermissionStatus.APPROVED_ALWAYS -> "Toujours autorisé pour ${data.domain.label}"
                PermissionStatus.DENIED -> "Action refusée"
                PermissionStatus.PENDING -> ""
            }
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(resolvedColor.copy(alpha = 0.14f))
                    .border(1.dp, resolvedColor.copy(alpha = 0.5f), RoundedCornerShape(12.dp))
                    .padding(12.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Icon(
                    if (data.status == PermissionStatus.DENIED) Icons.Filled.Close else Icons.Filled.CheckCircle,
                    contentDescription = null,
                    tint = resolvedColor,
                    modifier = Modifier.size(18.dp)
                )
                Text(resolvedText, style = LiquidTokens.TypographyTokens.Headline, color = resolvedColor)
            }
        }
    }
}

@Composable
private fun PermissionFactBlock(label: String, value: String) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(10.dp))
            .background(LiquidTokens.Colors.CardSurface)
            .padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(3.dp)
    ) {
        Text(label, style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
        Text(value, style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextPrimary)
    }
}

// ============================================================================
// Additional Complete Primitive Renderers (0x07, 0x08, 0x09, 0x0C)
// ============================================================================

@Composable
fun SubscriptionGuardPrimitiveView(
    data: SubscriptionGuardData,
    onToggleFreeze: (String) -> Unit
) {
    val frozen = data.status.isFrozen
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(data.merchantName, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
            Text(
                text = "Carte ••${data.virtualCardLast4} · ${data.renewalDate} · ${data.status.label}",
                style = LiquidTokens.TypographyTokens.Caption,
                color = if (frozen) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.TextSecondary
            )
        }
        Text(
            text = LiquidCurrency.format(data.amountMinor, data.currency),
            style = LiquidTokens.TypographyTokens.NumericBody,
            color = LiquidTokens.Colors.TextPrimary
        )
        Box(
            modifier = Modifier
                .clip(CircleShape)
                .background(if (frozen) LiquidTokens.Colors.AccentAlert.copy(alpha = 0.22f) else LiquidTokens.Colors.CardSurface)
                .border(1.dp, if (frozen) LiquidTokens.Colors.AccentAlert else LiquidTokens.Colors.CardBorder, CircleShape)
                .clickable { onToggleFreeze(data.subscriptionId) }
                .padding(horizontal = 10.dp, vertical = 6.dp)
        ) {
            Text(
                text = if (frozen) "Réactiver" else "Geler",
                style = LiquidTokens.TypographyTokens.Caption,
                color = if (frozen) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.AccentAlert
            )
        }
    }
}

@Composable
fun TimelineStreamPrimitiveView(data: TimelineStreamData) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Text("PROCHAINS MOMENTS · ${data.currentTimeLabel}", style = LiquidTokens.TypographyTokens.Eyebrow, color = LiquidTokens.Colors.TextSecondary)
        data.events.forEach { evt ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(evt.timeLabel, style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.AccentAction)
                Column(modifier = Modifier.weight(1f)) {
                    Text(evt.title, style = LiquidTokens.TypographyTokens.Body, color = LiquidTokens.Colors.TextPrimary)
                    Text(evt.location, style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.TextSecondary)
                }
                Text("+${evt.transitMarginMin} min", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.AccentFinance)
            }
        }
    }
}

@Composable
fun ProjectMicroActionPrimitiveView(
    data: ProjectMicroActionData,
    onToggleProject: (String) -> Unit
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(14.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(14.dp))
            .clickable { onToggleProject(data.projectId) }
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Icon(
            imageVector = if (data.completed) Icons.Filled.CheckCircle else Icons.Filled.RadioButtonUnchecked,
            contentDescription = null,
            tint = if (data.completed) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.AccentAction,
            modifier = Modifier.size(20.dp)
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(data.title, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
            Text(
                text = data.nextAction,
                style = LiquidTokens.TypographyTokens.Caption.copy(
                    textDecoration = if (data.completed) TextDecoration.LineThrough else TextDecoration.None
                ),
                color = LiquidTokens.Colors.TextSecondary
            )
        }
        Text("${data.progressPct} %", style = LiquidTokens.TypographyTokens.NumericBody, color = LiquidTokens.Colors.AccentAction)
    }
}

@Composable
fun QrPayBadgePrimitiveView(data: QrPayBadgeData) {
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(16.dp))
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        OledQrMatrixCanvas(seed = data.payload, size = 72.dp)

        Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Text(data.label, style = LiquidTokens.TypographyTokens.Headline, color = LiquidTokens.Colors.TextPrimary)
            data.amountMinor?.let { amt ->
                Text(
                    text = LiquidCurrency.format(amt, data.currency ?: "EUR"),
                    style = LiquidTokens.TypographyTokens.NumericBody,
                    color = LiquidTokens.Colors.AccentFinance
                )
            }
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                if (data.nfcReady) {
                    Row(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.AccentAction.copy(alpha = 0.16f))
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(4.dp)
                    ) {
                        Icon(Icons.Filled.Nfc, contentDescription = null, tint = LiquidTokens.Colors.AccentAction, modifier = Modifier.size(13.dp))
                        Text("NFC prêt", style = LiquidTokens.TypographyTokens.Caption, color = LiquidTokens.Colors.AccentAction)
                    }
                }
                data.shareUrl?.let { url ->
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .background(LiquidTokens.Colors.CardSurface)
                            .border(1.dp, LiquidTokens.Colors.CardBorder, CircleShape)
                            .clickable {
                                clipboard.setText(AnnotatedString(url))
                                copied = true
                            }
                            .padding(horizontal = 9.dp, vertical = 4.dp)
                    ) {
                        Text(
                            text = if (copied) "Lien copié" else "Copier lien",
                            style = LiquidTokens.TypographyTokens.Caption,
                            color = if (copied) LiquidTokens.Colors.AccentFinance else LiquidTokens.Colors.TextPrimary
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun OledQrMatrixCanvas(
    seed: String,
    size: Dp,
    modifier: Modifier = Modifier
) {
    val grid = 11
    val hash = remember(seed) { seed.hashCode() }
    Canvas(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(12.dp))
            .background(LiquidTokens.Colors.TextPrimary)
            .padding(6.dp)
    ) {
        val cell = this.size.width / grid.toFloat()
        for (r in 0 until grid) {
            for (c in 0 until grid) {
                val isFinder = (r < 3 && c < 3) || (r < 3 && c >= grid - 3) || (r >= grid - 3 && c < 3)
                val bit = ((abs(hash) + r * 31 + c * 17) % 3) != 0
                if (isFinder || bit) {
                    drawRect(
                        color = LiquidTokens.Colors.CanvasBackground,
                        topLeft = Offset(c * cell, r * cell),
                        size = Size(cell * 0.88f, cell * 0.88f)
                    )
                }
            }
        }
    }
}
