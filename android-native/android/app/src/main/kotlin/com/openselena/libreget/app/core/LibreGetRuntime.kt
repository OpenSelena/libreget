package com.openselena.libreget.app.core

import android.content.Context
import android.os.Build
import android.util.Log
import com.openselena.libreget.app.BuildConfig
import com.openselena.libreget.app.ui.parts.OnlineHit
import com.openselena.libreget.core.LibreGetTls
import com.openselena.libreget.engine.LibreGetEngine
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.libreget_mobile.AddOptions
import uniffi.libreget_mobile.CancelToken
import uniffi.libreget_mobile.CoreListener
import uniffi.libreget_mobile.EngineStatus
import uniffi.libreget_mobile.EngineUpdate
import uniffi.libreget_mobile.InitOptions
import uniffi.libreget_mobile.LibraryPage
import uniffi.libreget_mobile.LibraryQuery
import uniffi.libreget_mobile.LoginAccountInfo
import uniffi.libreget_mobile.LoginSiteInfo
import uniffi.libreget_mobile.LoginTarget
import uniffi.libreget_mobile.MobileAction
import uniffi.libreget_mobile.MobileAsset
import uniffi.libreget_mobile.MobileCore
import uniffi.libreget_mobile.MobileException
import uniffi.libreget_mobile.MobileFailure
import uniffi.libreget_mobile.MobileInfo
import uniffi.libreget_mobile.MobileJob
import uniffi.libreget_mobile.MobileJobState
import uniffi.libreget_mobile.MobileProbe
import uniffi.libreget_mobile.MobileSettings
import uniffi.libreget_mobile.NamiCreatorProbe
import uniffi.libreget_mobile.NamiFilterOptions
import uniffi.libreget_mobile.NamiListener
import uniffi.libreget_mobile.NamiProfile
import uniffi.libreget_mobile.NamiProgress
import uniffi.libreget_mobile.Platform
import uniffi.libreget_mobile.TelegramListener
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale

/**
 App 里唯一的 Rust 核心（libreget-mobile 的 MobileCore）和它的状态。Application 一启动就建（[init]），界面、前台服务、分享面板都从这里拿。
 - 启动顺序（work/mobile/M1.md 第 3 节）：先 `LibreGetTls.init`（Rust 用系统证书校验），再建 MobileCore（平台 android、系统语言、原生库目录）。
 - 任务：`jobs` 是全部任务的快照（Rust 的回调在后台线程上来，这里只改 StateFlow，界面自己收集）。
 - 下完：把文件存进 MediaStore（[MediaSaver]），存好再通知素材库刷新。
 - 有任务在跑或排队时开前台服务（[DownloadService]），都停了它自己收起。
 */
data class LoginLaunchRequest(
  val siteKey: String,
  val title: String,
  val url: String,
  val domains: List<String>,
  val waitCookies: List<String>,
  val verify: Boolean,
  val incognito: Boolean,
  val retryWaiting: Boolean = false,
)

object LibreGetRuntime {
  private const val TAG = "LibreGet"
  /** Rust 用系统证书校验（LibreGetTls.init）。2026-11-25 核心升级到 rustls-platform-verifier 0.7.1（Android 部分 0.2.0）后打开，见 start() 里的说明 */
  private const val USE_PLATFORM_TLS = true

  private lateinit var app: Context
  private var core: MobileCore? = null
  /** 给遥控（存到手机下完以后存进系统）用 */
  internal val coreOrNull: MobileCore? get() = core

  /** 素材库从外面变了（存到手机下完、存进系统）：让界面重查 */
  fun notifyLibrary() { _libraryVersion.update { it + 1 } }

  /** 建核心失败时的原因（界面上能看到，不闪退） */
  var initError: String? = null
    private set

  val scope = CoroutineScope(
    SupervisorJob() + Dispatchers.Default + CoroutineExceptionHandler { _, t ->
      Log.e(TAG, "LibreGetRuntime coroutine error", t)
    },
  )

  private val _jobs = MutableStateFlow<Map<ULong, MobileJob>>(emptyMap())
  /** 全部任务，按 id */
  val jobs: StateFlow<Map<ULong, MobileJob>> = _jobs.asStateFlow()

  private val _libraryVersion = MutableStateFlow(0)
  /** 素材库变了就加一（界面据此重新查） */
  val libraryVersion: StateFlow<Int> = _libraryVersion.asStateFlow()

  private val _settings = MutableStateFlow<MobileSettings?>(null)
  val settings: StateFlow<MobileSettings?> = _settings.asStateFlow()

  private val _accounts = MutableStateFlow<List<LoginAccountInfo>>(emptyList())
  val accounts: StateFlow<List<LoginAccountInfo>> = _accounts.asStateFlow()

  private val _engineStatus = MutableStateFlow<EngineStatus?>(null)
  val engineStatus: StateFlow<EngineStatus?> = _engineStatus.asStateFlow()

  private val _engineUpdating = MutableStateFlow(false)
  val engineUpdating: StateFlow<Boolean> = _engineUpdating.asStateFlow()

  private val _engineUpdate = MutableStateFlow<EngineUpdate?>(null)
  val engineUpdate: StateFlow<EngineUpdate?> = _engineUpdate.asStateFlow()

  data class TelegramTransferState(
    val activeId: Long? = null,
    val title: String = "",
    val percent: Float = 0f,
    val message: String? = null,
  )

  private val _namiProfiles = MutableStateFlow<List<NamiProfile>>(emptyList())
  val namiProfiles: StateFlow<List<NamiProfile>> = _namiProfiles.asStateFlow()

  private val _namiBusy = MutableStateFlow(false)
  val namiBusy: StateFlow<Boolean> = _namiBusy.asStateFlow()

  private val _namiProgress = MutableStateFlow<NamiProgress?>(null)
  val namiProgress: StateFlow<NamiProgress?> = _namiProgress.asStateFlow()

  private val _namiStatus = MutableStateFlow<String?>(null)
  val namiStatus: StateFlow<String?> = _namiStatus.asStateFlow()

  private val _namiCancelling = MutableStateFlow(false)
  val namiCancelling: StateFlow<Boolean> = _namiCancelling.asStateFlow()

  data class NamiLogEntry(val id: Long, val text: String)

  private val _namiLogs = MutableStateFlow<List<NamiLogEntry>>(emptyList())
  val namiLogs: StateFlow<List<NamiLogEntry>> = _namiLogs.asStateFlow()
  private val namiLogSeq = java.util.concurrent.atomic.AtomicLong(0L)

  private var namiCancel: CancelToken? = null
  private var namiLibRefreshJob: Job? = null

  private fun bumpLibraryCoalesced(delayMs: Long = 1200L) {
    if (!_namiBusy.value) {
      _libraryVersion.update { it + 1 }
      return
    }
    if (namiLibRefreshJob?.isActive == true) return
    namiLibRefreshJob = scope.launch {
      delay(delayMs)
      _libraryVersion.update { it + 1 }
    }
  }

  private fun flushLibraryAfterNami() {
    namiLibRefreshJob?.cancel()
    namiLibRefreshJob = null
    _libraryVersion.update { it + 1 }
  }

  private fun appendNamiLog(line: String) {
    val clean = line.trim()
    if (clean.isEmpty()) return
    _namiLogs.update { prev ->
      if (prev.lastOrNull()?.text == clean) prev
      else (prev + NamiLogEntry(namiLogSeq.incrementAndGet(), clean)).takeLast(150)
    }
  }

  private val _telegramEvents = MutableSharedFlow<Pair<String, String>>(extraBufferCapacity = 64)
  val telegramEvents: SharedFlow<Pair<String, String>> = _telegramEvents.asSharedFlow()

  private val _telegramTransfer = MutableStateFlow(TelegramTransferState())
  val telegramTransfer: StateFlow<TelegramTransferState> = _telegramTransfer.asStateFlow()

  private val _loginRequests = MutableSharedFlow<LoginLaunchRequest>(extraBufferCapacity = 4)
  val loginRequests: SharedFlow<LoginLaunchRequest> = _loginRequests.asSharedFlow()

  /** One-shot notice shown in app alert dialog. */
  private val _notice = MutableStateFlow<Pair<String, String>?>(null)
  val notice: StateFlow<Pair<String, String>?> = _notice.asStateFlow()
  fun clearNotice() { _notice.value = null }
  fun postNotice(title: String, text: String) { _notice.value = title to text }

  val ready: Boolean get() = core != null

  private val _ready = MutableStateFlow(false)
  /** Engine extracted and core initialized. */
  val readyFlow: StateFlow<Boolean> = _ready.asStateFlow()

  private val _startupSettled = MutableStateFlow(false)
  val startupSettledFlow: StateFlow<Boolean> = _startupSettled.asStateFlow()

  private val _engineInfo = MutableStateFlow<LibreGetEngine.Info?>(null)
  val engineInfo: StateFlow<LibreGetEngine.Info?> = _engineInfo.asStateFlow()

  private val _loginSites = MutableStateFlow<List<LoginSiteInfo>>(emptyList())
  val loginSitesFlow: StateFlow<List<LoginSiteInfo>> = _loginSites.asStateFlow()

  /** 引擎的版本（设置 › 关于） */
  var engine: LibreGetEngine.Info? = null
    private set

  /** 进程起来就调：后台线程里依次准备引擎 → 证书校验 → 建核心（M3-android-engine.md 第 9 节） */
  fun init(context: Context) {
    if (::app.isInitialized) return
    app = context.applicationContext
    MediaSaver.init(app)
    scope.launch(Dispatchers.IO) { start() }
  }

  private fun start() {
    try {
      // 引擎：第一次打开（或 App 更新换了引擎）解压数据、设好子进程要的环境变量。失败也接着建核心：直链、M3U8 不靠它
      engine = runCatching { LibreGetEngine.prepare(app) }.onFailure { Log.e(TAG, "引擎准备失败", it) }.getOrNull()
      _engineInfo.value = engine
      // 证书校验要在建 MobileCore 之前初始化（HTTP 客户端是建 Core 时建的）：系统证书校验，认用户装的证书。
      // 2026-11-24 用 0.1.1 时 Let's Encrypt 这类只给 CRL 的证书都被判成吊销（Android 禁明文，取不到 CRL），关了一阵；
      // 0.2.0 的 aar 自带网络安全配置，只给 CA 的 CRL 域名放开明文，取不到时按「不知道」放行（work/mobile/M2b.md 9.1）。
      val tlsOk = if (USE_PLATFORM_TLS) runCatching { LibreGetTls.init(app) }.getOrDefault(false) else false
      val data = File(app.filesDir, "libreget").apply { mkdirs() }
      // 下到一半、刚下完的文件先放在 App 自己的目录，下完再挪进 MediaStore（不要存储权限）
      val downloads = File(app.filesDir, "downloads").apply { mkdirs() }
      val c = MobileCore(
        InitOptions(
          dataDir = data.path,
          downloadsDir = downloads.path,
          platform = Platform.ANDROID,
          language = UiPreferences.rustLanguageCode(UiPreferences.currentLanguageTag()),
          nativeLibDir = LibreGetEngine.nativeLibDir(app),
        ),
      )
      core = c
      _settings.value = c.settings()
      _jobs.value = c.jobs().associateBy { it.id }
      _accounts.value = c.loginAccounts()
      _loginSites.value = runCatching { c.loginSites() }.getOrDefault(emptyList())
      _namiProfiles.value = runCatching { c.namiProfiles(null) }.getOrDefault(emptyList())
      c.setListener(Listener)
      c.namiSetListener(NamiHandler)
      c.telegramSetListener(TelegramHandler)
      Log.i(TAG, "核心已启动：${c.info()} tls 初始化=$tlsOk 引擎=${engine?.let { "yt-dlp ${it.ytdlp}, 解压=${it.extracted}" }}")
      if (BuildConfig.ENABLE_REMOTE_PAIRING) {
        RemoteRuntime.start(app, c)
      }
      _ready.value = true
      // 素材库这时才查得到：让界面重查一次
      _libraryVersion.update { it + 1 }
      refreshEngineStatus()
      // 上次没存进 MediaStore 的（存的过程中 App 被结束了）补存，并清理系统相册已删除的失效记录
      scope.launch {
        val exported = MediaSaver.catchUp(c)
        val pruned = MediaSaver.verifyAll(c)
        if (exported > 0 || pruned > 0) _libraryVersion.update { it + 1 }
      }
      watchService()
    } catch (e: Throwable) {
      initError = e.message ?: e.toString()
      Log.e(TAG, "核心启动失败", e)
    } finally {
      _startupSettled.value = true
    }
  }

  // ------------------------------------------------------------------ 回调（Rust 后台线程）

  private object NamiHandler : NamiListener {
    override fun onProgress(progress: NamiProgress) {
      if (_namiCancelling.value || namiCancel?.isCancelled() == true) return
      val line = progress.stage?.takeIf { it.isNotBlank() }?.let { "[$it] ${progress.message}" } ?: progress.message
      appendNamiLog(line)
      if (progress.isLog) return
      _namiProgress.value = progress
      _namiStatus.value = progress.message
    }

    override fun onFileImported(assetId: Long, thumb: String?) {
      scope.launch {
        val c = core ?: return@launch
        MediaSaver.save(c, assetId, thumb)
        bumpLibraryCoalesced()
      }
    }
  }

  private object TelegramHandler : TelegramListener {
    override fun onEvent(name: String, payloadJson: String) {
      _telegramEvents.tryEmit(name to payloadJson)
      val obj = runCatching { JSONObject(payloadJson) }.getOrNull() ?: return
      when (name) {
        "generic-download-progress" -> if (obj.optString("platform") == "telegram") {
          val id = obj.optLong("id", 0L).takeIf { it > 0L }
          val title = obj.optString("title", "Telegram")
          val pct = obj.optDouble("percent", 0.0).toFloat()
          _telegramTransfer.value = TelegramTransferState(
            activeId = id,
            title = title,
            percent = pct,
            message = "$title (${pct.toInt()}%)",
          )
        }
        "generic-download-complete" -> if (obj.optString("platform") == "telegram") {
          val title = obj.optString("title", "Telegram")
          val ok = obj.optBoolean("success", false)
          val err = obj.optString("error").takeIf { it.isNotBlank() && it != "null" }
          _telegramTransfer.value = TelegramTransferState(
            activeId = null,
            title = title,
            percent = if (ok) 100f else 0f,
            message = if (ok) "$title — done" else (err ?: "$title — failed"),
          )
        }
        "telegram-batch-progress" -> {
          val id = obj.optLong("batch_id", 0L).takeIf { it > 0L }
          val total = obj.optInt("total", 0)
          val done = obj.optInt("completed", 0)
          val pct = if (total > 0) (done.toFloat() / total.toFloat()) * 100f else 0f
          _telegramTransfer.update {
            it.copy(
              activeId = id ?: it.activeId,
              percent = pct,
              message = "Batch $done / $total",
            )
          }
        }
      }
    }

    override fun onFileImported(assetId: Long, thumb: String?) {
      scope.launch {
        val c = core ?: return@launch
        MediaSaver.save(c, assetId, thumb)
        bumpLibraryCoalesced()
      }
    }
  }

  private object Listener : CoreListener {
    override fun onJob(job: MobileJob) {
      _jobs.update { it + (job.id to job) }
    }

    override fun onRemoved(id: ULong) {
      _jobs.update { it - id }
    }

    override fun onFinished(id: ULong, title: String, path: String, assetId: Long?) {
      // 存进 MediaStore（复制几百 MB 要几秒，不在回调线程上做）
      scope.launch {
        val c = core ?: return@launch
        if (assetId != null) MediaSaver.save(c, assetId, _jobs.value[id]?.thumb)
        // 封面、存放位置变了：任务卡（封面）和素材库都要重画
        _libraryVersion.update { it + 1 }
      }
    }

    override fun onLibrary() {
      bumpLibraryCoalesced()
    }

    override fun onNotice(key: String, title: String, text: String) {
      _notice.value = title to text
    }

    override fun onResync() {
      val c = core ?: return
      _jobs.value = c.jobs().associateBy { it.id }
    }
  }

  // ------------------------------------------------------------------ 前台服务

  /** 有任务在跑 / 排队时开前台服务；服务自己看任务都停了就收起 */
  private fun watchService() {
    scope.launch {
      var wasActive = false
      jobs.collect { m ->
        val active = m.values.any { it.state == MobileJobState.RUNNING || it.state == MobileJobState.QUEUED }
        if (active && !wasActive) withContext(Dispatchers.Main) { DownloadService.start(app) }
        wasActive = active
      }
    }
  }

  // ------------------------------------------------------------------ 任务

  /** Add download job; throws [MobileException.Failed] with error code on validation failure. */
  fun add(o: AddOptions): MobileJob {
    val c = core ?: throw notReady()
    val j = c.add(o)
    _jobs.update { it + (j.id to j) }
    return j
  }

  suspend fun addAsync(o: AddOptions): MobileJob = withContext(Dispatchers.IO) { add(o) }

  fun act(id: ULong, a: MobileAction) {
    val c = core ?: return
    if (a == MobileAction.CANCEL || a == MobileAction.REMOVE) {
      _jobs.update { it - id }
    }
    scope.launch(Dispatchers.IO) {
      runCatching { c.action(id, a) }
        .onFailure { e ->
          Log.w(TAG, "Job action failed $id $a", e)
          runCatching { c.jobs().associateBy { it.id } }
            .onSuccess { synced -> _jobs.value = synced }
          val stillExists = _jobs.value.containsKey(id)
          if (stillExists || (a != MobileAction.CANCEL && a != MobileAction.REMOVE)) {
            val msg = (e as? MobileException.Failed)?.detail?.message ?: e.message ?: "Action failed"
            postNotice("Action failed", msg)
          }
        }
    }
  }

  fun setVariant(id: ULong, index: Int) {
    runCatching { core?.setVariant(id, index.toUInt()) }.onFailure { Log.w(TAG, "选清晰度失败", it) }
  }

  fun chooseEntries(id: ULong, ids: List<String>) {
    runCatching { core?.chooseEntries(id, ids) }.onFailure { Log.w(TAG, "选条目失败", it) }
  }

  fun pauseAll() { core?.pauseAll() }
  fun resumeAll() { core?.resumeAll() }

  /** 清空已完成：完成的任务从列表里去掉（文件和素材都留着） */
  fun clearDone() {
    val c = core ?: return
    scope.launch(Dispatchers.IO) {
      runCatching { c.clearDone() }
        .onSuccess { _jobs.update { m -> m.filterValues { it.state != MobileJobState.DONE } } }
        .onFailure { Log.w(TAG, "清空已完成失败", it) }
    }
  }

  fun jobLog(id: ULong) = core?.jobLog(id).orEmpty()

  /** 读取信息（可取消：调 token.cancel()，马上返回 code = cancelled） */
  suspend fun probe(url: String, token: CancelToken): MobileProbe {
    val c = core ?: throw notReady()
    return c.probe(url, token)
  }

  suspend fun searchOnline(query: String, platform: String = "youtube", maxResults: Int = 20, cancel: CancelToken): List<OnlineHit> = withContext(Dispatchers.IO) {
    val c = core ?: throw notReady()
    c.searchVideos(query, platform, maxResults.toUInt(), cancel).map { h ->
      OnlineHit(
        id = h.id,
        title = h.title,
        url = h.url,
        channel = h.uploader,
        duration = clock(h.duration),
        thumb = h.thumbnailUrl,
        platform = h.platform,
      )
    }
  }

  private val prefetchLock = Any()
  private var prefetchUrl: String? = null
  private var prefetchToken: CancelToken? = null
  private var prefetchJob: Job? = null

  /** Warm metadata probe in background for an explicit http(s) link without touching clipboard. */
  fun prefetch(rawUrl: String) {
    val url = rawUrl.trim()
    if (url.isEmpty() || (!url.startsWith("http://", ignoreCase = true) && !url.startsWith("https://", ignoreCase = true))) {
      cancelPrefetch()
      return
    }
    val c = core ?: return
    synchronized(prefetchLock) {
      if (prefetchUrl == url && prefetchJob?.isActive == true) return
      prefetchToken?.cancel()
      prefetchJob?.cancel()
      val tok = CancelToken()
      prefetchUrl = url
      prefetchToken = tok
      prefetchJob = scope.launch(Dispatchers.IO) {
        try {
          c.probe(url, tok)
        } catch (_: Throwable) {
        }
      }
    }
  }

  /** Cancel any background prefetch unless it matches [keepUrl]. */
  fun cancelPrefetch(keepUrl: String? = null) {
    val keep = keepUrl?.trim()?.takeIf { it.isNotEmpty() }
    synchronized(prefetchLock) {
      if (keep != null && prefetchUrl == keep) return
      prefetchToken?.cancel()
      prefetchJob?.cancel()
      prefetchUrl = null
      prefetchToken = null
      prefetchJob = null
    }
  }

  // ------------------------------------------------------------------ 素材库

  suspend fun library(kind: String?, search: String?, limit: Int, offset: Int): LibraryPage = withContext(Dispatchers.IO) {
    val c = core ?: return@withContext LibraryPage(emptyList(), 0u)
    val q = LibraryQuery(kind = kind, search = search, limit = limit.toUInt(), offset = offset.toUInt())
    var page = c.library(q)
    if (MediaSaver.verifyPage(c, page.items) > 0) {
      page = c.library(q)
    }
    page
  }

  private val libraryVerifyBusy = java.util.concurrent.atomic.AtomicBoolean(false)

  fun verifyLibraryOnResume() {
    val c = core ?: return
    if (!libraryVerifyBusy.compareAndSet(false, true)) return
    scope.launch(Dispatchers.IO) {
      try {
        if (MediaSaver.verifyAll(c) > 0) {
          _libraryVersion.update { it + 1 }
        }
      } finally {
        libraryVerifyBusy.set(false)
      }
    }
  }

  suspend fun pruneIfMissingAsset(id: Long): Boolean = withContext(Dispatchers.IO) {
    val c = core ?: return@withContext false
    val asset = runCatching { c.asset(id) }.getOrNull() ?: return@withContext false
    val pruned = MediaSaver.pruneIfMissing(c, asset)
    if (pruned) _libraryVersion.update { it + 1 }
    pruned
  }

  suspend fun exportAssetNow(id: Long): Boolean = withContext(Dispatchers.IO) {
    val c = core ?: return@withContext false
    val asset = runCatching { c.asset(id) }.getOrNull() ?: return@withContext false
    if (MediaSaver.savedForAsset(asset)) {
      if (MediaSaver.pruneIfMissing(c, asset)) {
        _libraryVersion.update { it + 1 }
      }
      return@withContext false
    }
    MediaSaver.save(c, id, null)
    val ok = MediaSaver.savedForAsset(asset)
    if (ok) _libraryVersion.update { it + 1 }
    ok
  }

  suspend fun asset(id: Long): MobileAsset? = withContext(Dispatchers.IO) { runCatching { core?.asset(id) }.getOrNull() }

  /** 删素材：素材库里去掉、核心那份文件删掉、MediaStore 里那份也删掉 */
  suspend fun deleteAsset(id: Long) = withContext(Dispatchers.IO) {
    val c = core ?: return@withContext
    MediaSaver.delete(id)
    runCatching { c.deleteAsset(id, true) }.onFailure { Log.w(TAG, "删素材失败", it) }
  }

  // ------------------------------------------------------------------ 设置

  fun saveSettings(s: MobileSettings) {
    val c = core ?: return
    try {
      _settings.value = c.setSettings(s)
    } catch (e: MobileException) {
      Log.w(TAG, "存设置失败", e)
    }
  }

  fun setLanguage(tag: String) {
    val c = core ?: return
    val code = UiPreferences.rustLanguageCode(tag)
    scope.launch(Dispatchers.IO) {
      runCatching { c.setLanguage(code) }.onFailure { Log.w(TAG, "Failed updating core language", it) }
    }
  }

  fun refreshEngineStatus() {
    val c = core ?: return
    scope.launch(Dispatchers.IO) {
      runCatching { c.engineStatus() }
        .onSuccess { _engineStatus.value = it }
        .onFailure { Log.w(TAG, "Failed reading engine status", it) }
    }
  }

  fun checkEngineUpdate(force: Boolean = false) {
    val c = core ?: return
    if (_engineUpdating.value) return
    _engineUpdating.value = true
    scope.launch(Dispatchers.IO) {
      try {
        val result = c.checkEngineUpdate(force)
        _engineUpdate.value = result
        runCatching { c.engineStatus() }.onSuccess { _engineStatus.value = it }
      } catch (e: Exception) {
        Log.w(TAG, "Failed updating yt-dlp", e)
        _engineUpdate.value = EngineUpdate(
          result = "failed",
          message = e.message ?: "Update failed",
          current = _engineStatus.value?.version ?: engine?.ytdlp,
          latest = null,
          active = _engineStatus.value?.active,
          steps = emptyList(),
        )
      } finally {
        _engineUpdating.value = false
      }
    }
  }

  fun info(): MobileInfo? = runCatching { core?.info() }.getOrNull()

  fun loginSites(): List<LoginSiteInfo> = core?.loginSites().orEmpty()

  fun refreshAccounts() {
    _accounts.value = core?.loginAccounts().orEmpty()
  }

  fun requestLogin(
    keyOrUrl: String,
    verify: Boolean = false,
    incognito: Boolean = false,
    retryWaiting: Boolean = false,
  ): Boolean {
    val target: LoginTarget = core?.loginTargetFor(keyOrUrl) ?: return false
    return _loginRequests.tryEmit(
      LoginLaunchRequest(
        siteKey = target.siteKey,
        title = target.name,
        url = target.loginUrl,
        domains = target.domains,
        waitCookies = if (verify) emptyList() else target.loginCookies,
        verify = verify,
        incognito = incognito,
        retryWaiting = retryWaiting,
      ),
    )
  }

  suspend fun saveWebViewCookies(
    siteKey: String,
    cookiesJson: String,
    userAgent: String,
    verify: Boolean,
    retryWaiting: Boolean = false,
  ): Result<Int> =
    withContext(Dispatchers.IO) {
      runCatching {
        val arr = JSONArray(cookiesJson)
        if (arr.length() == 0) error("No readable session cookies captured. Sign in completely or paste cookies.")
        val c = core ?: throw notReady()
        val retried = c.loginSaveCookies(siteKey, cookiesJson, userAgent, verify, retryWaiting).toInt()
        refreshAccounts()
        if (retried > 0 && ::app.isInitialized) DownloadService.startIfActive(app)
        retried
      }.onFailure { err ->
        Log.w(TAG, "Failed saving WebView cookies for $siteKey", err)
        postNotice("Sign-in incomplete", err.message ?: "No readable cookies captured.")
      }
    }

  suspend fun importCookies(siteKeyOrUrl: String, rawText: String): Result<LoginAccountInfo> =
    withContext(Dispatchers.IO) {
      runCatching {
        val c = core ?: throw notReady()
        val info = c.loginImportCookies(siteKeyOrUrl, rawText)
        refreshAccounts()
        info
      }
    }

  suspend fun removeAccount(siteKey: String): Result<Unit> = withContext(Dispatchers.IO) {
    runCatching {
      val c = core ?: throw notReady()
      c.loginRemove(siteKey)
      refreshAccounts()
    }
  }

  suspend fun cookiesJson(siteKey: String): String = withContext(Dispatchers.IO) {
    core?.loginCookiesJson(siteKey).orEmpty()
  }

  fun refreshNamiProfiles() {
    _namiProfiles.value = runCatching { core?.namiProfiles(null).orEmpty() }.getOrDefault(emptyList())
  }

  suspend fun probeNamiCreator(platform: String?, urlOrHandle: String): Result<NamiCreatorProbe> =
    withContext(Dispatchers.IO) {
      runCatching {
        val c = core ?: throw notReady()
        c.namiProbeCreator(platform, urlOrHandle)
      }
    }

  suspend fun saveNamiProfile(platform: String?, urlOrHandle: String): Result<NamiProfile> =
    withContext(Dispatchers.IO) {
      runCatching {
        val c = core ?: throw notReady()
        val p = c.namiSaveProfile(platform, urlOrHandle)
        refreshNamiProfiles()
        p
      }
    }

  suspend fun deleteNamiProfile(platform: String, url: String): Result<Unit> = withContext(Dispatchers.IO) {
    runCatching {
      val c = core ?: throw notReady()
      c.namiDeleteProfile(platform, url)
      refreshNamiProfiles()
    }
  }

  fun runNamiCreator(
    url: String,
    platform: String?,
    contentType: String,
    skipReplies: Boolean = true,
    earlyExitThreshold: UInt? = null,
    since: String? = null,
    until: String? = null,
    limit: UInt? = null,
    resume: Boolean = false,
    writeMetadata: Boolean = false,
  ) {
    if (_namiBusy.value) return
    val c = core ?: return
    val token = CancelToken()
    namiCancel = token
    _namiBusy.value = true
    _namiCancelling.value = false
    _namiProgress.value = null
    _namiLogs.value = emptyList()
    _namiStatus.value = "Starting..."
    appendNamiLog("Starting ${platform ?: "creator"} ($contentType): $url")
    val opts = NamiFilterOptions(
      since = since?.takeIf { it.isNotBlank() },
      until = until?.takeIf { it.isNotBlank() },
      limit = limit,
      resume = resume,
      writeMetadata = writeMetadata,
    )
    scope.launch(Dispatchers.IO) {
      val result = runCatching {
        c.namiRunWithOptions(
          downloadId = "nami-${System.currentTimeMillis()}",
          url = url,
          platform = platform,
          contentType = contentType,
          skipReplies = skipReplies,
          earlyExitThreshold = earlyExitThreshold,
          options = opts,
          cancel = token,
        )
      }
      _namiBusy.value = false
      _namiCancelling.value = false
      _namiProgress.value = null
      namiCancel = null
      refreshNamiProfiles()
      flushLibraryAfterNami()
      val msg = result.fold(
        onSuccess = { it.message },
        onFailure = { it.message ?: "Nami download failed" },
      )
      appendNamiLog(msg)
      _namiStatus.value = msg
    }
  }

  fun pullAllNami(
    platform: String? = null,
    earlyExitThreshold: UInt = 5u,
    since: String? = null,
    until: String? = null,
    limit: UInt? = null,
    resume: Boolean = false,
    writeMetadata: Boolean = false,
  ) {
    if (_namiBusy.value) return
    val c = core ?: return
    val token = CancelToken()
    namiCancel = token
    _namiBusy.value = true
    _namiCancelling.value = false
    _namiProgress.value = null
    _namiLogs.value = emptyList()
    _namiStatus.value = "Pulling saved creators..."
    appendNamiLog("Starting batch pull (${platform ?: "all"})")
    val opts = NamiFilterOptions(
      since = since?.takeIf { it.isNotBlank() },
      until = until?.takeIf { it.isNotBlank() },
      limit = limit,
      resume = resume,
      writeMetadata = writeMetadata,
    )
    scope.launch(Dispatchers.IO) {
      val result = runCatching {
        c.namiPullAllWithOptions(platform, earlyExitThreshold, opts, token)
      }
      _namiBusy.value = false
      _namiCancelling.value = false
      _namiProgress.value = null
      namiCancel = null
      refreshNamiProfiles()
      flushLibraryAfterNami()
      val msg = result.fold(
        onSuccess = { it.message },
        onFailure = { it.message ?: "Batch pull failed" },
      )
      appendNamiLog(msg)
      _namiStatus.value = msg
    }
  }

  fun cancelNami() {
    if (_namiCancelling.value) return
    _namiCancelling.value = true
    namiCancel?.cancel()
    _namiProgress.value = null
    _namiStatus.value = "Stopping..."
  }

  suspend fun telegramCall(command: String, args: JSONObject = JSONObject()): Result<String> =
    withContext(Dispatchers.IO) {
      runCatching {
        val c = core ?: throw notReady()
        c.telegramInvoke(command, args.toString())
      }
    }

  /** 下载引擎（yt-dlp）装没装上：:engine 模块把它放进原生库目录（lib*.so） */
  fun engineInstalled(): Boolean = File(LibreGetEngine.nativeLibDir(app), "libytdlp.so").exists()

  private fun notReady() = MobileException.Failed(
    MobileFailure(code = "tool", message = initError ?: "LibreGet core not ready", action = "repair", raw = initError.orEmpty(), site = null, reason = null, brief = null, startsAt = null),
  )

  val sdk: Int get() = Build.VERSION.SDK_INT
}
