package com.openselena.libreget.nativeapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AndroidPermissionsTest {
    @Test
    fun android13PlusRequiresPostNotificationsAndAllFilesWhenDeclared() {
        val state = AndroidPermissions.evaluateRequirements(
            sdkInt = 34,
            declaresManageExternalStorage = true,
            hasPostNotifications = false,
            hasLegacyWriteStorage = true,
            isExternalStorageManager = false,
            isIgnoringBatteryOptimizations = false,
            quickDownloadAliasEnabled = true,
        )

        assertTrue(state.notificationsRequired)
        assertFalse(state.notificationsGranted)
        assertTrue(state.needsNotificationPrompt)
        assertFalse(state.legacyStorageRequired)
        assertTrue(state.allFilesSupported)
        assertFalse(state.allFilesAccessGranted)
        assertTrue(state.needsBatteryPrompt)
        assertTrue(state.quickDownloadAliasEnabled)
    }

    @Test
    fun playFlavorWithoutManagePermissionDoesNotAdvertiseAllFilesSupport() {
        val state = AndroidPermissions.evaluateRequirements(
            sdkInt = 35,
            declaresManageExternalStorage = false,
            hasPostNotifications = true,
            hasLegacyWriteStorage = true,
            isExternalStorageManager = false,
            isIgnoringBatteryOptimizations = true,
            quickDownloadAliasEnabled = false,
        )

        assertTrue(state.notificationsGranted)
        assertFalse(state.allFilesSupported)
        assertFalse(state.needsNotificationPrompt)
        assertFalse(state.needsBatteryPrompt)
    }

    @Test
    fun legacyAndroid9RequiresWriteExternalStorageInsteadOfNotifications() {
        val state = AndroidPermissions.evaluateRequirements(
            sdkInt = 28,
            declaresManageExternalStorage = false,
            hasPostNotifications = false,
            hasLegacyWriteStorage = false,
            isExternalStorageManager = false,
            isIgnoringBatteryOptimizations = true,
            quickDownloadAliasEnabled = false,
        )

        assertFalse(state.notificationsRequired)
        assertTrue(state.notificationsGranted)
        assertTrue(state.legacyStorageRequired)
        assertFalse(state.legacyStorageGranted)
        assertEquals(28, state.sdkInt)
    }
}
