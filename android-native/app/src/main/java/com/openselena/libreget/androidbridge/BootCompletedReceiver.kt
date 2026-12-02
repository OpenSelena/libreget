package com.openselena.libreget.androidbridge

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat

class BootCompletedReceiver : BroadcastReceiver() {
    companion object {
        private const val CHANNEL_ID = "libreget_downloads_active"
        private const val RESUME_NOTIFICATION_ID = 4045
    }

    override fun onReceive(context: Context, intent: Intent?) {
        val action = intent?.action ?: return
        if (
            action != Intent.ACTION_BOOT_COMPLETED &&
            action != Intent.ACTION_MY_PACKAGE_REPLACED
        ) {
            return
        }

        val appCtx = context.applicationContext
        val prefs = appCtx.getSharedPreferences(
            DownloadKeepAliveWorker.PREFS_NAME,
            Context.MODE_PRIVATE,
        )
        if (!prefs.getBoolean(DownloadKeepAliveWorker.KEY_HAD_ACTIVE, false)) {
            return
        }

        val count = prefs.getInt(DownloadKeepAliveWorker.KEY_ACTIVE_COUNT, 1).coerceAtLeast(1)
        val title = prefs.getString(DownloadKeepAliveWorker.KEY_ACTIVE_TITLE, null)

        val launchIntent = appCtx.packageManager
            .getLaunchIntentForPackage(appCtx.packageName)
            ?.apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
            } ?: return

        val mutability = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        } else {
            PendingIntent.FLAG_UPDATE_CURRENT
        }
        val pendingIntent = PendingIntent.getActivity(appCtx, 201, launchIntent, mutability)

        val manager = appCtx.getSystemService(NotificationManager::class.java) ?: return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && manager.getNotificationChannel(CHANNEL_ID) == null) {
            manager.createNotificationChannel(
                NotificationChannel(
                    CHANNEL_ID,
                    "Active Downloads",
                    NotificationManager.IMPORTANCE_LOW,
                ).apply {
                    setShowBadge(false)
                },
            )
        }

        val contentText = if (count == 1 && !title.isNullOrBlank()) {
            "Tap LibreGet to resume \"$title\"."
        } else {
            "Tap LibreGet to resume $count unfinished downloads."
        }

        val notification = NotificationCompat.Builder(appCtx, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_download_done)
            .setContentTitle("Unfinished downloads available")
            .setContentText(contentText)
            .setAutoCancel(true)
            .setCategory(NotificationCompat.CATEGORY_STATUS)
            .setPriority(NotificationCompat.PRIORITY_DEFAULT)
            .setContentIntent(pendingIntent)
            .build()

        try {
            manager.notify(RESUME_NOTIFICATION_ID, notification)
        } catch (_: Throwable) {
        }
    }
}
