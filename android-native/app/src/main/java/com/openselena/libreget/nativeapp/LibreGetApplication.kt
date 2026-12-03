package com.openselena.libreget.nativeapp

import android.app.ActivityManager
import android.app.Application
import android.content.Context
import android.os.Build
import android.os.Process
import java.io.File

class LibreGetApplication : Application() {
    val isMainProcess: Boolean by lazy {
        val current = currentProcessName(this)
        current.isNullOrBlank() || current == packageName || !current.contains(':')
    }

    val engineHost: LibreGetEngineHost by lazy {
        LibreGetEngineHost(this)
    }

    override fun onCreate() {
        super.onCreate()
        // Never initialize a duplicate Rust/SQLite runtime inside :incognito_process.
        if (isMainProcess) {
            engineHost
        }
    }

    companion object {
        private fun currentProcessName(context: Context): String? {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                Application.getProcessName()?.takeIf { it.isNotBlank() }?.let { return it }
            }
            try {
                val raw = File("/proc/self/cmdline").readText().replace("\u0000", "").trim()
                if (raw.isNotEmpty()) return raw
            } catch (_: Throwable) {
            }
            val pid = Process.myPid()
            val am = context.getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager
            return am?.runningAppProcesses?.firstOrNull { it.pid == pid }?.processName
        }
    }
}
