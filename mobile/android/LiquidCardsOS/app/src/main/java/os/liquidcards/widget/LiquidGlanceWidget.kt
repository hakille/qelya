package os.liquidcards.widget

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.glance.GlanceId
import androidx.glance.GlanceModifier
import androidx.glance.action.clickable
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.appwidget.cornerRadius
import androidx.glance.appwidget.provideContent
import androidx.glance.background
import androidx.glance.layout.Alignment
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.width
import androidx.glance.text.FontWeight
import androidx.glance.text.Text
import androidx.glance.text.TextStyle
import androidx.glance.unit.ColorProvider
import os.liquidcards.core.LiquidCurrency
import os.liquidcards.core.LocalLiquidCoreBridge
import os.liquidcards.core.QelyaLocalStore
import os.liquidcards.ui.LiquidMainActivity
import kotlin.math.max

/**
 * Jetpack Glance Home Screen Widget for Qelya v0.5.0.
 *
 * Displays:
 * - Live persisted `Reste-à-vivre` balance in OLED Emerald (`#10B981`)
 * - Next Living Timeline event
 * - 1-tap deep links directly into Telegraphic Omni-Input (`qelya://omni`)
 *   and L'Œil Camera Vision (`qelya://vision`).
 */
class LiquidGlanceWidget : GlanceAppWidget() {

    override suspend fun provideGlance(context: Context, id: GlanceId) {
        val vault = LocalLiquidCoreBridge.defaultVaultState()
        val snapshot = runCatching { QelyaLocalStore(context).loadSnapshot() }.getOrNull()
        val remainingMinor = if (snapshot != null) {
            max(0L, snapshot.checkingBalanceMinor - snapshot.reservedBudgetMinor)
        } else {
            vault.remainingToLiveMinor
        }
        val timeline = LocalLiquidCoreBridge.defaultTimelineState()
        val remainingText = LiquidCurrency.format(remainingMinor, vault.currency)
        val nextEvent = timeline.events.firstOrNull()
        val nextEventText = if (nextEvent != null) {
            "${nextEvent.timeLabel} · ${nextEvent.title}"
        } else {
            "Aucun événement imminent"
        }

        provideContent {
            LiquidGlanceContent(
                context = context,
                remainingToLive = remainingText,
                nextEventSummary = nextEventText
            )
        }
    }
}

@Composable
private fun LiquidGlanceContent(
    context: Context,
    remainingToLive: String,
    nextEventSummary: String
) {
    val bgCanvas = Color(0xFF0A0F1D)
    val surfaceCard = Color(0xFF151D2F)
    val surfaceElevated = Color(0xFF1B253B)
    val textPrimary = ColorProvider(Color(0xFFF8FAFC))
    val textSecondary = ColorProvider(Color(0xFF94A3B8))
    val emerald = ColorProvider(Color(0xFF10B981))
    val electricBlue = ColorProvider(Color(0xFF3B82F6))

    val omniIntent = Intent(context, LiquidMainActivity::class.java).apply {
        action = Intent.ACTION_VIEW
        data = Uri.parse("qelya://omni")
        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
    }
    val visionIntent = Intent(context, LiquidMainActivity::class.java).apply {
        action = Intent.ACTION_VIEW
        data = Uri.parse("qelya://vision")
        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
    }
    val argentIntent = Intent(context, LiquidMainActivity::class.java).apply {
        action = Intent.ACTION_VIEW
        data = Uri.parse("qelya://argent")
        flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
    }

    Column(
        modifier = GlanceModifier
            .fillMaxSize()
            .background(bgCanvas)
            .cornerRadius(22.dp)
            .padding(14.dp)
            .clickable(actionStartActivity(argentIntent)),
        verticalAlignment = Alignment.CenterVertically
    ) {
        // Header Row: Reste-à-vivre + Next Event
        Row(
            modifier = GlanceModifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(modifier = GlanceModifier.defaultWeight()) {
                Text(
                    text = "QELYA · RESTE-À-VIVRE",
                    style = TextStyle(
                        color = textSecondary,
                        fontSize = 10.sp,
                        fontWeight = FontWeight.Bold
                    )
                )
                Text(
                    text = remainingToLive,
                    style = TextStyle(
                        color = emerald,
                        fontSize = 22.sp,
                        fontWeight = FontWeight.Bold
                    )
                )
            }

            Column(
                modifier = GlanceModifier
                    .background(surfaceCard)
                    .cornerRadius(12.dp)
                    .padding(horizontal = 10.dp, vertical = 6.dp),
                horizontalAlignment = Alignment.End
            ) {
                Text(
                    text = "PROCHAIN MOMENT",
                    style = TextStyle(
                        color = textSecondary,
                        fontSize = 9.sp,
                        fontWeight = FontWeight.Bold
                    )
                )
                Text(
                    text = nextEventSummary,
                    style = TextStyle(
                        color = textPrimary,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.Medium
                    ),
                    maxLines = 1
                )
            }
        }

        Spacer(modifier = GlanceModifier.height(10.dp))

        // 1-Tap Deep Link Actions: Telegraphic Omni-Input & L'Œil Camera Vision
        Row(
            modifier = GlanceModifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(
                modifier = GlanceModifier
                    .defaultWeight()
                    .background(surfaceElevated)
                    .cornerRadius(14.dp)
                    .padding(horizontal = 12.dp, vertical = 9.dp)
                    .clickable(actionStartActivity(omniIntent)),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "Dis Qelya…",
                    style = TextStyle(
                        color = electricBlue,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold
                    )
                )
            }

            Spacer(modifier = GlanceModifier.width(8.dp))

            Row(
                modifier = GlanceModifier
                    .background(surfaceCard)
                    .cornerRadius(14.dp)
                    .padding(horizontal = 14.dp, vertical = 9.dp)
                    .clickable(actionStartActivity(visionIntent)),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text(
                    text = "L'Œil",
                    style = TextStyle(
                        color = emerald,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold
                    )
                )
            }
        }
    }
}

class LiquidGlanceWidgetReceiver : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget = LiquidGlanceWidget()
}
