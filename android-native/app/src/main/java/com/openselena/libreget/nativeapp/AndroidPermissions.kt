package com.openselena.libreget.nativeapp

import android.Manifest
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.os.PowerManager
import android.provider.Settings
import androidx.compose.runtime.Immutable
import androidx.core.content.ContextCompat

@Immutable
data class AndroidPermissionsState(
    val sdkInt: Int,
    val notificationsRequired: Boolean,
    val notificationsGranted: Boolean,
    val legacyStorageRequired: Boolean,
    val legacyStorageGranted: Boolean,
    val allFilesSupported: Boolean,
    val allFilesAccessGranted: Boolean,
    val batteryOptimizationIgnored: Boolean,
    val quickDownloadAliasEnabled: Boolean,
) {
    val needsNotificationPrompt: Boolean
        get() = notificationsRequired && !notificationsGranted

    val needsBatteryPrompt: Boolean
        get() = !batteryOptimizationIgnored
}

object AndroidPermissions {
    const val QUICK_DOWNLOAD_ALIAS_CLASS =
        "com.openselena.libreget.nativeapp.QuickDownloadShareAlias"

    internal fun evaluateRequirements(
        sdkInt: Int,
        declaresManageExternalStorage: Boolean,
        hasPostNotifications: Boolean,
        hasLegacyWriteStorage: Boolean,
        isExternalStorageManager: Boolean,
        isIgnoringBatteryOptimizations: Boolean,
        quickDownloadAliasEnabled: Boolean,
    ): AndroidPermissionsState {
        val notificationsRequired = sdkInt >= 33
        val legacyStorageRequired = sdkInt <= 28
        val allFilesSupported = sdkInt >= 30 && declaresManageExternalStorage
        return AndroidPermissionsState(
            sdkInt = sdkInt,
            notificationsRequired = notificationsRequired,
            notificationsGranted = if (notificationsRequired) hasPostNotifications else true,
            legacyStorageRequired = legacyStorageRequired,
            legacyStorageGranted = if (legacyStorageRequired) hasLegacyWriteStorage else true,
            allFilesSupported = allFilesSupported,
            allFilesAccessGranted = when {
                sdkInt >= 30 -> isExternalStorageManager
                sdkInt <= 28 -> hasLegacyWriteStorage
                else -> true
            },
            batteryOptimizationIgnored = if (sdkInt >= 23) isIgnoringBatteryOptimizations else true,
            quickDownloadAliasEnabled = quickDownloadAliasEnabled,
        )
    }

    fun snapshot(context: Context): AndroidPermissionsState {
        val appCtx = context.applicationContext
        val hasNotifications = if (Build.VERSION.SDK_INT >= 33) {
            ContextCompat.checkSelfPermission(appCtx, Manifest.permission.POST_NOTIFICATIONS) ==
                PackageManager.PERMISSION_GRANTED
        } else {
            true
        }
        val hasLegacyWrite = if (Build.VERSION.SDK_INT <= 28) {
            ContextCompat.checkSelfPermission(appCtx, Manifest.permission.WRITE_EXTERNAL_STORAGE) ==
                PackageManager.PERMISSION_GRANTED
        } else {
            true
        }
        val isManager = if (Build.VERSION.SDK_INT >= 30) {
            try {
                Environment.isExternalStorageManager()
            } catch (_: Throwable) {
                false
            }
        } else {
            false
        }
        val pm = appCtx.getSystemService(Context.POWER_SERVICE) as? PowerManager
        val ignoringBattery = if (Build.VERSION.SDK_INT >= 23) {
            try {
                pm?.isIgnoringBatteryOptimizations(appCtx.packageName) == true
            } catch (_: Throwable) {
                false
            }
        } else {
            true
        }

        return evaluateRequirements(
            sdkInt = Build.VERSION.SDK_INT,
            declaresManageExternalStorage = declaresManageExternalStorage(appCtx),
            hasPostNotifications = hasNotifications,
            hasLegacyWriteStorage = hasLegacyWrite,
            isExternalStorageManager = isManager,
            isIgnoringBatteryOptimizations = ignoringBattery,
            quickDownloadAliasEnabled = isQuickDownloadAliasEnabled(appCtx),
        )
    }

    fun declaresManageExternalStorage(context: Context): Boolean {
        return try {
            val info = if (Build.VERSION.SDK_INT >= 33) {
                context.packageManager.getPackageInfo(
                    context.packageName,
                    PackageManager.PackageInfoFlags.of(PackageManager.GET_PERMISSIONS.toLong()),
                )
            } else {
                @Suppress("DEPRECATION")
                context.packageManager.getPackageInfo(
                    context.packageName,
                    PackageManager.GET_PERMISSIONS,
                )
            }
            info.requestedPermissions
                ?.any { it == "android.permission.MANAGE_EXTERNAL_STORAGE" }
                ?: false
        } catch (_: Throwable) {
            false
        }
    }

    fun isQuickDownloadAliasEnabled(context: Context): Boolean {
        val component = ComponentName(context.applicationContext, QUICK_DOWNLOAD_ALIAS_CLASS)
        return context.packageManager.getComponentEnabledSetting(component) ==
            PackageManager.COMPONENT_ENABLED_STATE_ENABLED
    }

    fun setQuickDownloadAliasEnabled(context: Context, enabled: Boolean): Boolean {
        val appCtx = context.applicationContext
        val component = ComponentName(appCtx, QUICK_DOWNLOAD_ALIAS_CLASS)
        val newState = if (enabled) {
            PackageManager.COMPONENT_ENABLED_STATE_ENABLED
        } else {
            PackageManager.COMPONENT_ENABLED_STATE_DISABLED
        }
        appCtx.packageManager.setComponentEnabledSetting(
            component,
            newState,
            PackageManager.DONT_KILL_APP,
        )
        return isQuickDownloadAliasEnabled(appCtx)
    }

    fun batteryOptimizationIntent(context: Context): Intent {
        val pkgUri = Uri.parse("package:${context.packageName}")
        val direct = Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, pkgUri)
        if (direct.resolveActivity(context.packageManager) != null) {
            return direct
        }
        val listIntent = Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
        if (listIntent.resolveActivity(context.packageManager) != null) {
            return listIntent
        }
        return appDetailsSettingsIntent(context)
    }

    fun allFilesAccessIntent(context: Context): Intent {
        if (Build.VERSION.SDK_INT >= 30) {
            val pkgUri = Uri.parse("package:${context.packageName}")
            val appSpecific = Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, pkgUri)
            if (appSpecific.resolveActivity(context.packageManager) != null) {
                return appSpecific
            }
            val globalIntent = Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)
            if (globalIntent.resolveActivity(context.packageManager) != null) {
                return globalIntent
            }
        }
        return appDetailsSettingsIntent(context)
    }

    fun appDetailsSettingsIntent(context: Context): Intent = Intent(
        Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
        Uri.parse("package:${context.packageName}"),
    )
}
