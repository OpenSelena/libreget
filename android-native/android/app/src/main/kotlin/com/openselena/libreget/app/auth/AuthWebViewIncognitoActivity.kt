package com.openselena.libreget.app.auth

import android.os.Build
import android.webkit.CookieManager
import android.webkit.WebStorage
import android.webkit.WebView

class AuthWebViewIncognitoActivity : AuthWebViewActivity() {
  override val isIncognitoProcess: Boolean = true

  override fun prepareWebViewProcess() {
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
      runCatching { WebView.setDataDirectorySuffix(INCOGNITO_DATA_SUFFIX) }
    }
  }

  override fun cleanupSessionStorage() {
    runCatching {
      CookieManager.getInstance().removeAllCookies(null)
      CookieManager.getInstance().flush()
      WebStorage.getInstance().deleteAllData()
    }
  }
}
