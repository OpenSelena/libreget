package com.openselena.libreget.nativeapp

import android.app.Application

class LibreGetApplication : Application() {
    val engineHost: LibreGetEngineHost by lazy {
        LibreGetEngineHost(this)
    }

    override fun onCreate() {
        super.onCreate()
        engineHost
    }
}
