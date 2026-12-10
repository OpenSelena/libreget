package com.openselena.libreget.app

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.core.content.ContextCompat
import androidx.core.content.edit
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.openselena.libreget.app.auth.AuthWebViewActivity
import com.openselena.libreget.app.auth.AuthWebViewIncognitoActivity
import com.openselena.libreget.app.core.DownloadService
import com.openselena.libreget.app.core.LibreGetRuntime
import com.openselena.libreget.app.core.RemoteRuntime
import com.openselena.libreget.app.core.UiPreferences
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.first
import com.openselena.libreget.app.demo.Scene
import com.openselena.libreget.app.demo.ShareMode
import com.openselena.libreget.app.demo.Sheet
import com.openselena.libreget.app.ui.parts.Str
import kotlinx.coroutines.launch
import uniffi.libreget_mobile.MobileJobState

/**
 唯一的 Activity：铺满全屏（状态栏、导航条透明，内容和玻璃画到边上），整个界面是 Compose。
 - 平常接 Rust 核心的真数据（[LibreGetRuntime]）。
 - debug 包加启动参数 `libregetDemo=<编号>-<状态>`（如 `01-list`）：全是演示数据，跳到某一页的某个状态截设计稿，见 [Scene]。release 包不认这个参数。
 - 别的 App 分享进来的链接（ACTION_SEND text/plain）：弹分享卡片，读取这条链接。
 - 第一次有任务开始下载时（Android 13+）问一次通知权限：前台服务的进度通知要它（不给也照样下，只是通知栏看不到进度）。
 */
class MainActivity : ComponentActivity() {
  private val scene = mutableStateOf(Scene.of(Scene.DEFAULT))
  private val demo = mutableStateOf(false)
  private var pendingLoginSiteKey: String? = null
  private var pendingLoginVerify: Boolean = false
  private var pendingLoginRetryWaiting: Boolean = false
  private val askNotify = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}
  private val authLauncher = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
    val siteKey = pendingLoginSiteKey
    val verify = pendingLoginVerify
    val retryWaiting = pendingLoginRetryWaiting
    pendingLoginSiteKey = null
    pendingLoginRetryWaiting = false
    if (result.resultCode == Activity.RESULT_OK && !siteKey.isNullOrBlank()) {
      val payload = result.data?.getStringExtra(AuthWebViewActivity.EXTRA_RESULT_JSON) ?: return@registerForActivityResult
      val ua = result.data?.getStringExtra(AuthWebViewActivity.EXTRA_USER_AGENT_RESULT).orEmpty()
      lifecycleScope.launch {
        LibreGetRuntime.saveWebViewCookies(siteKey, payload, ua, verify, retryWaiting)
      }
    }
  }

  override fun attachBaseContext(newBase: Context) {
    UiPreferences.init(newBase)
    super.attachBaseContext(UiPreferences.wrapContext(newBase))
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge(
      statusBarStyle = SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
      navigationBarStyle = SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT),
    )
    super.onCreate(savedInstanceState)
    Str.res = resources
    apply(intent)
    setContent {
      val themeMode by UiPreferences.themeMode.collectAsState()
      val dark = UiPreferences.resolveDarkTheme(themeMode, isSystemInDarkTheme())
      LaunchedEffect(dark) {
        enableEdgeToEdge(
          statusBarStyle = if (dark) {
            SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
          } else {
            SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT)
          },
          navigationBarStyle = if (dark) {
            SystemBarStyle.dark(android.graphics.Color.TRANSPARENT)
          } else {
            SystemBarStyle.light(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT)
          },
        )
      }
      LibreGetApp(scene.value, demo.value, darkTheme = dark)
    }
    lifecycleScope.launch {
      repeatOnLifecycle(Lifecycle.State.STARTED) {
        DownloadService.startIfActive(this@MainActivity)
        if (BuildConfig.ENABLE_REMOTE_PAIRING) {
          LibreGetRuntime.readyFlow.first { it }
          RemoteRuntime.foreground()
          try {
            awaitCancellation()
          } finally {
            RemoteRuntime.background()
          }
        }
      }
    }
    lifecycleScope.launch {
      repeatOnLifecycle(Lifecycle.State.STARTED) {
        LibreGetRuntime.jobs.collect { m -> if (m.values.any { it.state == MobileJobState.RUNNING }) maybeAskNotify() }
      }
    }
    lifecycleScope.launch {
      repeatOnLifecycle(Lifecycle.State.STARTED) {
        LibreGetRuntime.loginRequests.collect { req ->
          pendingLoginSiteKey = req.siteKey
          pendingLoginVerify = req.verify
          pendingLoginRetryWaiting = req.retryWaiting
          val cls = if (req.incognito) AuthWebViewIncognitoActivity::class.java else AuthWebViewActivity::class.java
          val i = Intent(this@MainActivity, cls)
            .putExtra(AuthWebViewActivity.EXTRA_URL, req.url)
            .putExtra(AuthWebViewActivity.EXTRA_TITLE, req.title)
            .putStringArrayListExtra(AuthWebViewActivity.EXTRA_COOKIE_DOMAINS, ArrayList(req.domains))
            .putStringArrayListExtra(AuthWebViewActivity.EXTRA_WAIT_FOR_COOKIE, ArrayList(req.waitCookies))
          authLauncher.launch(i)
        }
      }
    }
  }

  override fun onResume() {
    super.onResume()
    if (!demo.value) LibreGetRuntime.verifyLibraryOnResume()
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    setIntent(intent)
    apply(intent)
  }

  private fun apply(intent: Intent?) {
    val shared = if (intent?.action == Intent.ACTION_SEND && intent.type == "text/plain") sharedLink(intent) else null
    val demoId = if (BuildConfig.DEBUG) intent?.getStringExtra(Scene.EXTRA) else null
    demo.value = demoId != null
    scene.value = when {
      demoId != null -> Scene.of(demoId)
      intent?.action == Intent.ACTION_SEND -> Scene(sheet = Sheet.Share(ShareMode.Reading, shared.orEmpty()), downloads = com.openselena.libreget.app.demo.DownloadsMode.List)
      else -> Scene(computer = com.openselena.libreget.app.demo.ComputerMode.None)
    }
  }

  /** 分享进来的文字里找第一条链接（很多 App 分享的是「标题 + 链接」） */
  private fun sharedLink(intent: Intent): String? =
    extractClipboardLink(intent.getStringExtra(Intent.EXTRA_TEXT))

  private fun maybeAskNotify() {
    if (Build.VERSION.SDK_INT < 33) return
    if (ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED) return
    val prefs = getSharedPreferences("ui", MODE_PRIVATE)
    if (prefs.getBoolean("askedNotify", false)) return
    prefs.edit { putBoolean("askedNotify", true) }
    askNotify.launch(Manifest.permission.POST_NOTIFICATIONS)
  }
}
