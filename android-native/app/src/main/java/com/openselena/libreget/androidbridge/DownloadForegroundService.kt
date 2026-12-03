package com.openselena.libreget.androidbridge

import android.app.ForegroundServiceStartNotAllowedException
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.math.roundToInt

class DownloadForegroundService : Service() {
    companion object {
        private const val CHANNEL_ID = "libreget_active_downloads"
        private const val RESULTS_CHANNEL_ID = "libreget_download_results"
        private const val NOTIFICATION_ID = 41001
        private const val TIMEOUT_NOTIFICATION_ID = 41002
        private const val RESULT_NOTIFICATION_BASE_ID = 42000
        private const val EXTRA_ACTIVE_COUNT = "activeCount"
        private const val EXTRA_AVG_PERCENT = "avgPercent"
        private const val EXTRA_SPEED_BPS = "speedBps"
        private const val EXTRA_ACTIVE_TITLE = "activeTitle"
        private const val EXTRA_PREVENT_SLEEP = "preventSleep"
        private const val WAKELOCK_TIMEOUT_MS = 30L * 60L * 1000L

        fun sync(
            context: Context,
            activeCount: Int,
            avgPercent: Double,
            speedBps: Double,
            activeTitle: String?,
            preventSleep: Boolean = true,
        ) {
            val appCtx = context.applicationContext
            DownloadKeepAliveWorker.persistDownloadState(appCtx, activeCount, activeTitle)
            DownloadKeepAliveWorker.syncSchedule(appCtx, activeCount)
            if (activeCount <= 0) {
                try {
                    appCtx.stopService(Intent(appCtx, DownloadForegroundService::class.java))
                } catch (_: Throwable) {
                }
                return
            }

            val intent = Intent(appCtx, DownloadForegroundService::class.java).apply {
                putExtra(EXTRA_ACTIVE_COUNT, activeCount)
                putExtra(EXTRA_AVG_PERCENT, avgPercent)
                putExtra(EXTRA_SPEED_BPS, speedBps)
                putExtra(EXTRA_ACTIVE_TITLE, activeTitle)
                putExtra(EXTRA_PREVENT_SLEEP, preventSleep)
            }
            try {
                ContextCompat.startForegroundService(appCtx, intent)
            } catch (e: Throwable) {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && e is ForegroundServiceStartNotAllowedException) {
                    return
                }
            }
        }

        fun notifyTransferResult(
            context: Context,
            downloadId: Long,
            title: String,
            success: Boolean,
            errorMessage: String? = null,
        ) {
            val appCtx = context.applicationContext
            val manager = appCtx.getSystemService(NotificationManager::class.java) ?: return
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
                manager.getNotificationChannel(RESULTS_CHANNEL_ID) == null
            ) {
                val channel = NotificationChannel(
                    RESULTS_CHANNEL_ID,
                    "Download Results",
                    NotificationManager.IMPORTANCE_DEFAULT,
                ).apply {
                    description = "Alerts when LibreGet downloads complete or fail."
                }
                manager.createNotificationChannel(channel)
            }

            val launchIntent = appCtx.packageManager
                .getLaunchIntentForPackage(appCtx.packageName)
                ?.apply {
                    addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
                }
            val mutability = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            } else {
                PendingIntent.FLAG_UPDATE_CURRENT
            }
            val contentIntent = launchIntent?.let {
                PendingIntent.getActivity(appCtx, (downloadId and 0x7FFF).toInt(), it, mutability)
            }

            val displayTitle = title.ifBlank { "Download" }
            val notifTitle = if (success) "Download complete" else "Download failed"
            val notifBody = if (success) {
                displayTitle
            } else {
                errorMessage?.takeIf { it.isNotBlank() }?.let { "$displayTitle • $it" } ?: displayTitle
            }
            val smallIcon = if (success) {
                android.R.drawable.stat_sys_download_done
            } else {
                android.R.drawable.stat_notify_error
            }
            val notifId = RESULT_NOTIFICATION_BASE_ID + ((downloadId and 0x7FFF).toInt())

            val notification = NotificationCompat.Builder(appCtx, RESULTS_CHANNEL_ID)
                .setSmallIcon(smallIcon)
                .setContentTitle(notifTitle)
                .setContentText(notifBody)
                .setStyle(NotificationCompat.BigTextStyle().bigText(notifBody))
                .setAutoCancel(true)
                .setCategory(if (success) NotificationCompat.CATEGORY_STATUS else NotificationCompat.CATEGORY_ERROR)
                .setPriority(NotificationCompat.PRIORITY_DEFAULT)
                .apply {
                    if (contentIntent != null) setContentIntent(contentIntent)
                }
                .build()

            try {
                manager.notify(notifId, notification)
            } catch (_: SecurityException) {
            } catch (_: Throwable) {
            }
        }
    }

    private var wakeLock: PowerManager.WakeLock? = null
    private val timeoutHandled = AtomicBoolean(false)

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        ensureNotificationChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val activeCount = intent?.getIntExtra(EXTRA_ACTIVE_COUNT, 0) ?: 0
        if (activeCount <= 0) {
            releaseWakeLock()
            ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
            stopSelf(startId)
            return START_NOT_STICKY
        }

        timeoutHandled.set(false)
        val preventSleep = intent?.getBooleanExtra(EXTRA_PREVENT_SLEEP, true) ?: true
        if (preventSleep) {
            acquireWakeLock()
        } else {
            releaseWakeLock()
        }

        val avgPercent = intent?.getDoubleExtra(EXTRA_AVG_PERCENT, 0.0) ?: 0.0
        val speedBps = intent?.getDoubleExtra(EXTRA_SPEED_BPS, 0.0) ?: 0.0
        val activeTitle = intent?.getStringExtra(EXTRA_ACTIVE_TITLE)?.takeIf { it.isNotBlank() }

        val notification = buildNotification(activeCount, avgPercent, speedBps, activeTitle)
        val fgType = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC
        } else {
            0
        }
        try {
            ServiceCompat.startForeground(this, NOTIFICATION_ID, notification, fgType)
        } catch (_: Throwable) {
            releaseWakeLock()
            stopSelf(startId)
        }
        return START_NOT_STICKY
    }

    override fun onTimeout(startId: Int) {
        handleForegroundTimeout(startId)
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        handleForegroundTimeout(startId)
    }

    private fun handleForegroundTimeout(startId: Int) {
        if (!timeoutHandled.compareAndSet(false, true)) return
        releaseWakeLock()
        ServiceActionBridge.dispatch("timeout")
        try {
            val manager = getSystemService(NotificationManager::class.java)
            val contentIntent = launchPendingIntent()
            val pausedNotice = NotificationCompat.Builder(this, CHANNEL_ID)
                .setSmallIcon(android.R.drawable.stat_sys_download_done)
                .setContentTitle("Downloads paused")
                .setContentText("Android background time limit reached. Open LibreGet to resume.")
                .setAutoCancel(true)
                .setCategory(NotificationCompat.CATEGORY_STATUS)
                .setPriority(NotificationCompat.PRIORITY_LOW)
                .apply {
                    if (contentIntent != null) setContentIntent(contentIntent)
                }
                .build()
            manager?.notify(TIMEOUT_NOTIFICATION_ID, pausedNotice)
        } catch (_: Throwable) {
        }
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_DETACH)
        stopSelf(startId)
    }

    override fun onDestroy() {
        releaseWakeLock()
        ServiceCompat.stopForeground(this, ServiceCompat.STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }

    private fun acquireWakeLock() {
        try {
            if (wakeLock == null) {
                val pm = getSystemService(Context.POWER_SERVICE) as? PowerManager ?: return
                wakeLock = pm.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "LibreGet::DownloadWakeLock")
                    .apply { setReferenceCounted(false) }
            }
            wakeLock?.acquire(WAKELOCK_TIMEOUT_MS)
        } catch (_: Throwable) {
        }
    }

    private fun releaseWakeLock() {
        try {
            if (wakeLock?.isHeld == true) {
                wakeLock?.release()
            }
        } catch (_: Throwable) {
        }
    }

    private fun ensureNotificationChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = getSystemService(NotificationManager::class.java) ?: return
        if (manager.getNotificationChannel(CHANNEL_ID) != null) return
        val channel = NotificationChannel(
            CHANNEL_ID,
            "Active Downloads",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Keeps LibreGet downloads running while the screen is off or in the background."
            setShowBadge(false)
        }
        manager.createNotificationChannel(channel)
    }

    private fun buildNotification(
        activeCount: Int,
        avgPercent: Double,
        speedBps: Double,
        activeTitle: String?,
    ): Notification {
        val title = if (activeCount == 1 && activeTitle != null) {
            activeTitle
        } else {
            "Downloading $activeCount items"
        }

        val clampedPct = avgPercent.coerceIn(0.0, 100.0)
        val pctInt = clampedPct.roundToInt()
        val indeterminate = clampedPct <= 0.0
        val contentText = buildString {
            if (!indeterminate) {
                append("$pctInt%")
            } else {
                append("Starting download")
            }
            if (speedBps > 1.0) {
                append(" • ")
                append(formatSpeed(speedBps))
            }
            if (activeCount > 1) {
                append(" • $activeCount active")
            }
        }

        val contentPendingIntent = launchPendingIntent()
        val pausePendingIntent = actionPendingIntent(101, DownloadNotificationActionReceiver.ACTION_PAUSE_ALL)
        val cancelPendingIntent = actionPendingIntent(102, DownloadNotificationActionReceiver.ACTION_CANCEL_ALL)

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle(title)
            .setContentText(contentText)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setProgress(100, pctInt, indeterminate)
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .addAction(android.R.drawable.ic_media_pause, "Pause all", pausePendingIntent)
            .addAction(android.R.drawable.ic_menu_close_clear_cancel, "Cancel all", cancelPendingIntent)
            .apply {
                if (contentPendingIntent != null) {
                    setContentIntent(contentPendingIntent)
                }
            }
            .build()
    }

    private fun launchPendingIntent(): PendingIntent? {
        val launchIntent = packageManager.getLaunchIntentForPackage(packageName)?.apply {
            addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        } ?: return null
        val mutability = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        } else {
            PendingIntent.FLAG_UPDATE_CURRENT
        }
        return PendingIntent.getActivity(this, 0, launchIntent, mutability)
    }

    private fun actionPendingIntent(requestCode: Int, actionName: String): PendingIntent {
        val intent = Intent(this, DownloadNotificationActionReceiver::class.java).apply {
            action = actionName
            setPackage(packageName)
        }
        val mutability = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        } else {
            PendingIntent.FLAG_UPDATE_CURRENT
        }
        return PendingIntent.getBroadcast(this, requestCode, intent, mutability)
    }

    private fun formatSpeed(bytesPerSec: Double): String = when {
        bytesPerSec >= 1024.0 * 1024.0 * 1024.0 ->
            String.format(Locale.US, "%.1f GB/s", bytesPerSec / (1024.0 * 1024.0 * 1024.0))
        bytesPerSec >= 1024.0 * 1024.0 ->
            String.format(Locale.US, "%.1f MB/s", bytesPerSec / (1024.0 * 1024.0))
        bytesPerSec >= 1024.0 ->
            String.format(Locale.US, "%.0f KB/s", bytesPerSec / 1024.0)
        else ->
            String.format(Locale.US, "%.0f B/s", bytesPerSec)
    }
}
