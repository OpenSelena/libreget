package com.openselena.libreget.app

import android.app.Application
import android.content.Context
import android.os.Build
import com.openselena.libreget.app.core.AppReleaseManager
import com.openselena.libreget.app.core.LibreGetRuntime
import com.openselena.libreget.app.core.UiPreferences
import com.openselena.libreget.app.ui.parts.Str
import java.io.File

class LibreGetApplication : Application() {
  override fun attachBaseContext(base: Context) {
    UiPreferences.init(base)
    super.attachBaseContext(UiPreferences.wrapContext(base))
  }

  override fun onCreate() {
    super.onCreate()
    UiPreferences.init(this)
    Str.res = resources
    Str.ctx = this
    if (isIncognitoProcess()) return
    AppReleaseManager.cleanStaleApks(this)
    LibreGetRuntime.init(this)
  }

  private fun isIncognitoProcess(): Boolean {
    val name = if (Build.VERSION.SDK_INT >= 28) {
      getProcessName()
    } else {
      runCatching { File("/proc/self/cmdline").readText().substringBefore('\u0000') }.getOrNull()
    }
    return name?.endsWith(":incognito_process") == true
  }
}
