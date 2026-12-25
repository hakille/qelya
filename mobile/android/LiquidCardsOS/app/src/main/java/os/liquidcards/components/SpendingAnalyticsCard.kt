package os.liquidcards.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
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
import androidx.compose.ui.unit.dp
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.design.LiquidTokens
import kotlin.math.max

data class SpendingDayPoint(
    val dayLabel: String,
    val amountMinor: Long
)

data class SpendingCategorySlice(
    val label: String,
    val amountMinor: Long,
    val color: Color
)

/**
 * Compact 7-Day Spending Sparkline & Segmented Category Bar rendered in pure
 * Jetpack Compose Canvas for the Argent master card.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SpendingAnalyticsCard(
    dailySeries: List<SpendingDayPoint>,
    categories: List<SpendingCategorySlice>,
    currency: String = "EUR",
    modifier: Modifier = Modifier
) {
    val safeSeries = remember(dailySeries) {
        if (dailySeries.size >= 2) dailySeries else listOf(
            SpendingDayPoint("Lun", 2850L),
            SpendingDayPoint("Mar", 1920L),
            SpendingDayPoint("Mer", 4680L),
            SpendingDayPoint("Jeu", 2400L),
            SpendingDayPoint("Ven", 6150L),
            SpendingDayPoint("Sam", 5240L),
            SpendingDayPoint("Dim", 3190L)
        )
    }

    var selectedDayIndex by remember(safeSeries.size) { mutableIntStateOf(safeSeries.lastIndex) }
    val activeDay = safeSeries[selectedDayIndex.coerceIn(0, safeSeries.lastIndex)]
    val weekTotalMinor = remember(safeSeries) { safeSeries.sumOf { it.amountMinor } }
    val maxDayMinor = remember(safeSeries) { max(1L, safeSeries.maxOf { it.amountMinor }) }

    val safeCategories = remember(categories) {
        if (categories.isNotEmpty()) categories else listOf(
            SpendingCategorySlice("Restauration", 9850L, LiquidTokens.Colors.PillarArgent),
            SpendingCategorySlice("Transports", 4920L, LiquidTokens.Colors.PillarTemps),
            SpendingCategorySlice("Abonnements", 5690L, LiquidTokens.Colors.PillarProjets),
            SpendingCategorySlice("Courses", 5970L, LiquidTokens.Colors.PillarAutour)
        )
    }
    val categoryTotal = remember(safeCategories) { max(1L, safeCategories.sumOf { it.amountMinor }) }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(LiquidTokens.Colors.SurfaceInset)
            .border(1.dp, LiquidTokens.Colors.CardBorder, RoundedCornerShape(18.dp))
            .padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(11.dp)
    ) {
        // Header: 7-Day Rhythm + Selected Day Pill
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = "RYTHME 7 JOURS",
                    style = LiquidTokens.TypographyTokens.Eyebrow,
                    color = LiquidTokens.Colors.TextSecondary
                )
                Text(
                    text = LiquidCurrency.format(weekTotalMinor, currency),
                    style = LiquidTokens.TypographyTokens.Headline,
                    color = LiquidTokens.Colors.TextPrimary
                )
            }

            Box(
                modifier = Modifier
                    .clip(CircleShape)
                    .background(LiquidTokens.Colors.PillarArgent.copy(alpha = 0.14f))
                    .border(1.dp, LiquidTokens.Colors.PillarArgent.copy(alpha = 0.45f), CircleShape)
                    .padding(horizontal = 10.dp, vertical = 4.dp)
            ) {
                Text(
                    text = "${activeDay.dayLabel} · ${LiquidCurrency.format(activeDay.amountMinor, currency)}",
                    style = LiquidTokens.TypographyTokens.Caption,
                    color = LiquidTokens.Colors.PillarArgent
                )
            }
        }

        // Smooth Bezier 7-Day Sparkline Canvas
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(62.dp)
        ) {
            val count = safeSeries.size
            val padX = 10.dp.toPx()
            val padTop = 8.dp.toPx()
            val padBottom = 8.dp.toPx()
            val usableW = (size.width - padX * 2f).coerceAtLeast(1f)
            val usableH = (size.height - padTop - padBottom).coerceAtLeast(1f)
            val stepX = usableW / (count - 1).toFloat()

            // Subtle horizontal reference gridline
            val midY = padTop + usableH * 0.5f
            drawLine(
                color = LiquidTokens.Colors.CardBorder.copy(alpha = 0.55f),
                start = Offset(padX, midY),
                end = Offset(size.width - padX, midY),
                strokeWidth = 1.dp.toPx()
            )

            val points = safeSeries.mapIndexed { idx, pt ->
                val norm = (pt.amountMinor.toFloat() / maxDayMinor.toFloat()).coerceIn(0.05f, 1f)
                Offset(
                    x = padX + idx * stepX,
                    y = padTop + usableH * (1f - norm)
                )
            }

            val linePath = Path().apply {
                moveTo(points.first().x, points.first().y)
                for (i in 0 until points.lastIndex) {
                    val p0 = points[i]
                    val p1 = points[i + 1]
                    val cx = (p0.x + p1.x) * 0.5f
                    cubicTo(cx, p0.y, cx, p1.y, p1.x, p1.y)
                }
            }

            val areaPath = Path().apply {
                addPath(linePath)
                lineTo(points.last().x, size.height)
                lineTo(points.first().x, size.height)
                close()
            }

            drawPath(
                path = areaPath,
                brush = Brush.verticalGradient(
                    colors = listOf(
                        LiquidTokens.Colors.PillarArgent.copy(alpha = 0.30f),
                        Color.Transparent
                    )
                )
            )

            drawPath(
                path = linePath,
                brush = Brush.horizontalGradient(
                    colors = listOf(
                        LiquidTokens.Colors.AccentAction,
                        LiquidTokens.Colors.PillarArgent
                    )
                ),
                style = Stroke(width = 2.4.dp.toPx(), cap = StrokeCap.Round)
            )

            points.forEachIndexed { idx, pt ->
                val isSelected = idx == selectedDayIndex
                if (isSelected) {
                    drawCircle(
                        color = LiquidTokens.Colors.PillarArgent.copy(alpha = 0.25f),
                        radius = 8.dp.toPx(),
                        center = pt
                    )
                    drawCircle(
                        color = LiquidTokens.Colors.PillarArgent,
                        radius = 4.2.dp.toPx(),
                        center = pt
                    )
                    drawCircle(
                        color = LiquidTokens.Colors.TextPrimary,
                        radius = 1.8.dp.toPx(),
                        center = pt
                    )
                } else {
                    drawCircle(
                        color = LiquidTokens.Colors.CardSurfaceElevated,
                        radius = 3.dp.toPx(),
                        center = pt
                    )
                    drawCircle(
                        color = LiquidTokens.Colors.PillarArgent.copy(alpha = 0.8f),
                        radius = 1.8.dp.toPx(),
                        center = pt
                    )
                }
            }
        }

        // Interactive Day Selector Row
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            safeSeries.forEachIndexed { idx, pt ->
                val active = idx == selectedDayIndex
                Box(
                    modifier = Modifier
                        .clip(CircleShape)
                        .background(if (active) LiquidTokens.Colors.CardSurfaceElevated else Color.Transparent)
                        .border(
                            width = if (active) 1.dp else 0.dp,
                            color = if (active) LiquidTokens.Colors.PillarArgent.copy(alpha = 0.55f) else Color.Transparent,
                            shape = CircleShape
                        )
                        .clickable { selectedDayIndex = idx }
                        .padding(horizontal = 7.dp, vertical = 3.dp),
                    contentAlignment = Alignment.Center
                ) {
                    Text(
                        text = pt.dayLabel,
                        style = LiquidTokens.TypographyTokens.MonoTelemetry,
                        color = if (active) LiquidTokens.Colors.TextPrimary else LiquidTokens.Colors.TextSecondary
                    )
                }
            }
        }

        // Segmented Category Bar
        Canvas(
            modifier = Modifier
                .fillMaxWidth()
                .height(8.dp)
        ) {
            val gap = 3.dp.toPx()
            val totalGaps = gap * (safeCategories.size - 1).coerceAtLeast(0)
            val availableW = (size.width - totalGaps).coerceAtLeast(1f)
            var currentX = 0f
            safeCategories.forEach { slice ->
                val frac = (slice.amountMinor.toFloat() / categoryTotal.toFloat()).coerceAtLeast(0.05f)
                val segW = (availableW * frac).coerceAtLeast(6.dp.toPx())
                drawRoundRect(
                    color = slice.color,
                    topLeft = Offset(currentX, 0f),
                    size = Size(segW.coerceAtMost(size.width - currentX), size.height),
                    cornerRadius = CornerRadius(4.dp.toPx(), 4.dp.toPx())
                )
                currentX += segW + gap
            }
        }

        // Compact Category Legend Pills
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp)
        ) {
            safeCategories.forEach { slice ->
                val pct = ((slice.amountMinor * 100L) / categoryTotal).toInt()
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(7.dp)
                            .clip(CircleShape)
                            .background(slice.color)
                    )
                    Text(
                        text = "${slice.label} $pct%",
                        style = LiquidTokens.TypographyTokens.MonoTelemetry,
                        color = LiquidTokens.Colors.TextSecondary
                    )
                }
            }
        }
    }
}
