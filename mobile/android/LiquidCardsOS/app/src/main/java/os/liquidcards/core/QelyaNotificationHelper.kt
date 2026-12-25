package os.liquidcards.core

import android.Manifest
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat

/**
 * Lightweight Android notification dispatcher for Proactive Routines and Sentinel Alerts.
 *
 * Safely checks Android 13+ (`POST_NOTIFICATIONS`) runtime permission before posting so
 * calling code never crashes when notifications are denied or unavailable.
 */
object QelyaNotificationHelper {
    const val CHANNEL_ID = "qelya_sentinel_alerts"
    private const val CHANNEL_NAME = "Alertes Sentinelle Qelya"
    private const val CHANNEL_DESCRIPTION = "Rappels proactifs de budget, trajets et routines intelligentes."

    fun hasNotificationPermission(context: Context): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val granted = ContextCompat.checkSelfPermission(
                context,
                Manifest.permission.POST_NOTIFICATIONS
            ) == PackageManager.PERMISSION_GRANTED
            if (!granted) return false
        }
        return NotificationManagerCompat.from(context).areNotificationsEnabled()
    }

    fun ensureChannel(context: Context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as? NotificationManager ?: return
            val existing = manager.getNotificationChannel(CHANNEL_ID)
            if (existing == null) {
                val channel = NotificationChannel(
                    CHANNEL_ID,
                    CHANNEL_NAME,
                    NotificationManager.IMPORTANCE_DEFAULT
                ).apply {
                    description = CHANNEL_DESCRIPTION
                    enableVibration(true)
                }
                manager.createNotificationChannel(channel)
            }
        }
    }

    fun postProactiveAlert(
        context: Context,
        title: String,
        message: String,
        deepLinkUri: String = "qelya://argent",
        notificationId: Int = (System.currentTimeMillis() % 100_000L).toInt()
    ): Boolean {
        if (!hasNotificationPermission(context)) return false
        ensureChannel(context)

        val intent = Intent(Intent.ACTION_VIEW, Uri.parse(deepLinkUri)).apply {
            setPackage(context.packageName)
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pendingIntent = PendingIntent.getActivity(
            context,
            notificationId,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )

        val smallIcon = if (context.applicationInfo.icon != 0) {
            context.applicationInfo.icon
        } else {
            android.R.drawable.ic_dialog_info
        }

        val notification = NotificationCompat.Builder(context, CHANNEL_ID)
            .setSmallIcon(smallIcon)
            .setContentTitle(title)
            .setContentText(message)
            .setStyle(NotificationCompat.BigTextStyle().bigText(message))
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .setAutoCancel(true)
            .setContentIntent(pendingIntent)
            .build()

        return runCatching {
            NotificationManagerCompat.from(context).notify(notificationId, notification)
            true
        }.getOrDefault(false)
    }

    fun postRoutineTriggered(
        context: Context,
        routine: ProactiveRoutine,
        summary: String
    ): Boolean {
        val deepLink = when (routine.domain) {
            AutonomyDomain.FINANCES -> "qelya://argent"
            AutonomyDomain.AGENDA -> "qelya://temps"
            else -> "qelya://omni"
        }
        return postProactiveAlert(
            context = context,
            title = "Qelya · ${routine.title}",
            message = summary,
            deepLinkUri = deepLink,
            notificationId = routine.id.hashCode()
        )
    }
}
