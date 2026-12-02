package com.openselena.libreget.androidbridge

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.ForegroundInfo
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import kotlinx.coroutines.delay

class DownloadKeepAliveWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    companion object {
        const val PREFS_NAME = "libreget_download_state"
        const val KEY_HAD_ACTIVE = "had_active_downloads"
        const val KEY_ACTIVE_COUNT = "last_active_count"
        const val KEY_ACTIVE_TITLE = "last_active_title"
        private const val WORK_NAME = "libreget_download_keepalive"
        private const val CHANNEL_ID = "libreget_downloads_active"
        private const val KEEPALIVE_NOTIFICATION_ID = 4044

        fun persistDownloadState(
            context: Context,
            activeCount: Int,
            activeTitle: String?,
        ) {
            val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            prefs.edit()
                .putBoolean(KEY_HAD_ACTIVE, activeCount > 0)
                .putInt(KEY_ACTIVE_COUNT, activeCount)
                .putString(KEY_ACTIVE_TITLE, activeTitle)
                .apply()
        }

        fun syncSchedule(context: Context, activeCount: Int) {
            val wm = try {
                WorkManager.getInstance(context.applicationContext)
            } catch (_: Throwable) {
                return
            }

            if (activeCount <= 0) {
                wm.cancelUniqueWork(WORK_NAME)
                return
            }

            val constraints = Constraints.Builder()
                .setRequiredNetworkType(NetworkType.CONNECTED)
                .build()
            val request = OneTimeWorkRequestBuilder<DownloadKeepAliveWorker>()
                .setConstraints(constraints)
                .build()
            wm.enqueueUniqueWork(WORK_NAME, ExistingWorkPolicy.KEEP, request)
        }
    }

    override suspend fun doWork(): Result {
        val prefs = applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        if (!prefs.getBoolean(KEY_HAD_ACTIVE, false)) {
            return Result.success()
        }

        try {
            setForeground(createForegroundInfo())
        } catch (_: Throwable) {
            // Foreground promotion can fail under strict background limits; keep retry path non-fatal.
        }

        while (prefs.getBoolean(KEY_HAD_ACTIVE, false) && !isStopped) {
            delay(15_000L)
        }
        return Result.success()
    }

    private fun createForegroundInfo(): ForegroundInfo {
        ensureChannel()
        val launchIntent = applicationContext.packageManager
            .getLaunchIntentForPackage(applicationContext.packageName)
            ?.apply {
                addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            }
        val mutability = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        } else {
            PendingIntent.FLAG_UPDATE_CURRENT
        }
        val contentIntent = launchIntent?.let {
            PendingIntent.getActivity(applicationContext, 0, it, mutability)
        }

        val notification = NotificationCompat.Builder(applicationContext, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setContentTitle("LibreGet downloads active")
            .setContentText("Monitoring active transfers in the background")
            .setOngoing(true)
            .setSilent(true)
            .setCategory(NotificationCompat.CATEGORY_PROGRESS)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .apply {
                if (contentIntent != null) setContentIntent(contentIntent)
            }
            .build()

        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            ForegroundInfo(
                KEEPALIVE_NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
            )
        } else {
            ForegroundInfo(KEEPALIVE_NOTIFICATION_ID, notification)
        }
    }

    private fun ensureChannel() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
        val manager = applicationContext.getSystemService(NotificationManager::class.java) ?: return
        if (manager.getNotificationChannel(CHANNEL_ID) != null) return
        val channel = NotificationChannel(
            CHANNEL_ID,
            "Active Downloads",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            setShowBadge(false)
        }
        manager.createNotificationChannel(channel)
    }
}
