package com.openselena.libreget.androidbridge

import android.os.Build
import android.webkit.WebView

class AuthWebViewIncognitoActivity : AuthWebViewActivity() {
    override val isIncognitoProcess: Boolean = true

    override fun prepareWebViewProcess() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            try {
                WebView.setDataDirectorySuffix(INCOGNITO_DATA_SUFFIX)
            } catch (_: Throwable) {
            }
        }
    }
}
