package com.openselena.libreget.app.core

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import androidx.core.content.FileProvider
import androidx.core.content.edit
import com.openselena.libreget.app.BuildConfig
import com.openselena.libreget.app.R
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.InetSocketAddress
import java.net.Proxy
import java.net.URI
import java.security.MessageDigest
import java.time.Instant
import java.time.LocalDate
import java.time.OffsetDateTime
import java.time.ZoneOffset

data class ReleaseEntry(
  val tag: String,
  val version: String,
  val publishedAt: String?,
  val body: String,
)

data class AndroidUpdateInfo(
  val version: String,
  val versionCode: Int,
  val notes: String,
  val url: String,
  val sha256: String,
  val abi: String,
)

data class AnnouncementCta(
  val label: String,
  val url: String,
)

data class AnnouncementInfo(
  val id: String,
  val title: String,
  val body: String,
  val badge: String?,
  val thumbnailPath: String?,
  val highlights: List<String>,
  val cta: AnnouncementCta?,
)

sealed interface ChangelogState {
  data object Idle : ChangelogState
  data object Loading : ChangelogState
  data class Loaded(val entries: List<ReleaseEntry>, val cached: Boolean) : ChangelogState
  data class Error(val message: String) : ChangelogState
}

sealed interface UpdateState {
  data object Idle : UpdateState
  data object Checking : UpdateState
  data object UpToDate : UpdateState
  data class Available(val info: AndroidUpdateInfo) : UpdateState
  data class Downloading(val info: AndroidUpdateInfo, val progress: Float) : UpdateState
  data class Ready(val info: AndroidUpdateInfo, val apk: File) : UpdateState
  data class Failed(val info: AndroidUpdateInfo?, val message: String) : UpdateState
}

/** Handles GitHub release changelog fetching and Android APK self-updates. */
object AppReleaseManager {
  private const val TAG = "LibreGetUpdates"
  private const val RELEASES_API = "https://api.github.com/repos/OpenSelena/libreget/releases"
  private const val ANDROID_MANIFEST_URL = "https://github.com/OpenSelena/libreget/releases/latest/download/android-latest.json"
  private const val ANNOUNCEMENTS_URL = "https://raw.githubusercontent.com/OpenSelena/libreget/main/assets/announcements.json"
  private const val PREFS = "updates"
  private const val KEY_CHANGELOG = "changelog_cache"
  private const val KEY_LAST_CHECK = "last_update_check_ms"
  private const val KEY_SEEN_ANNOUNCEMENTS = "seen_announcements"
  private const val CHECK_INTERVAL_MS = 24L * 60L * 60L * 1000L

  private val scope = CoroutineScope(
    SupervisorJob() + Dispatchers.Default + CoroutineExceptionHandler { _, t ->
      Log.e(TAG, "AppReleaseManager error", t)
    },
  )

  private val _changelog = MutableStateFlow<ChangelogState>(ChangelogState.Idle)
  val changelog: StateFlow<ChangelogState> = _changelog.asStateFlow()

  private val _update = MutableStateFlow<UpdateState>(UpdateState.Idle)
  val update: StateFlow<UpdateState> = _update.asStateFlow()

  private val _promptVisible = MutableStateFlow(false)
  val promptVisible: StateFlow<Boolean> = _promptVisible.asStateFlow()

  private val _announcement = MutableStateFlow<AnnouncementInfo?>(null)
  val announcement: StateFlow<AnnouncementInfo?> = _announcement.asStateFlow()

  private var changelogJob: Job? = null
  private var updateJob: Job? = null
  private var announcementJob: Job? = null

  fun showPrompt() {
    _promptVisible.value = true
  }

  fun dismissPrompt() {
    _promptVisible.value = false
  }

  fun checkAnnouncement(context: Context) {
    val ctx = context.applicationContext
    if (announcementJob?.isActive == true || _announcement.value != null) return
    announcementJob = scope.launch(Dispatchers.IO) {
      try {
        val raw = httpGetString(ANNOUNCEMENTS_URL, accept = "application/json", timeoutMs = 5_000) ?: return@launch
        val json = JSONObject(raw)
        val prefs = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val seen = prefs.getStringSet(KEY_SEEN_ANNOUNCEMENTS, emptySet()).orEmpty()
        val parsed = parseEligibleAnnouncement(json, seen, BuildConfig.VERSION_NAME, System.currentTimeMillis()) ?: return@launch
        val localThumb = parsed.thumbnailUrl?.let { cacheAnnouncementImage(ctx, it) }
        _announcement.value = parsed.info.copy(thumbnailPath = localThumb)
      } catch (e: Exception) {
        Log.d(TAG, "Announcement check skipped", e)
      }
    }
  }

  fun dismissAnnouncement(context: Context, id: String?) {
    val ctx = context.applicationContext
    _announcement.value = null
    if (!id.isNullOrBlank()) {
      val prefs = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
      val seen = HashSet(prefs.getStringSet(KEY_SEEN_ANNOUNCEMENTS, emptySet()).orEmpty())
      if (seen.add(id)) {
        prefs.edit { putStringSet(KEY_SEEN_ANNOUNCEMENTS, seen) }
      }
    }
    scope.launch(Dispatchers.IO) {
      File(ctx.cacheDir, "announcements").deleteRecursively()
    }
  }

  fun cleanStaleApks(context: Context) {
    scope.launch(Dispatchers.IO) {
      val dir = File(context.applicationContext.cacheDir, "updates")
      if (dir.isDirectory) {
        dir.listFiles()?.forEach { file ->
          if (file.name.endsWith(".apk") || file.name.endsWith(".part")) {
            file.delete()
          }
        }
      }
    }
  }

  fun loadChangelog(context: Context, forceRefresh: Boolean = false) {
    val ctx = context.applicationContext
    val prefs = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    val cachedEntries = readCachedChangelog(prefs)
    if (!forceRefresh && cachedEntries.isNotEmpty() && _changelog.value is ChangelogState.Idle) {
      _changelog.value = ChangelogState.Loaded(cachedEntries, cached = true)
    } else if (_changelog.value is ChangelogState.Idle || forceRefresh) {
      if (cachedEntries.isEmpty()) _changelog.value = ChangelogState.Loading
    }
    if (changelogJob?.isActive == true && !forceRefresh) return
    changelogJob?.cancel()
    changelogJob = scope.launch(Dispatchers.IO) {
      try {
        val fetched = fetchReleases(ctx)
        if (fetched.isNotEmpty()) {
          saveCachedChangelog(prefs, fetched)
          _changelog.value = ChangelogState.Loaded(fetched, cached = false)
        } else {
          val fallback = cachedEntries.ifEmpty { listOf(bundledFallback(ctx)) }
          _changelog.value = ChangelogState.Loaded(fallback, cached = true)
        }
      } catch (e: Exception) {
        Log.w(TAG, "Changelog fetch failed", e)
        if (cachedEntries.isNotEmpty()) {
          _changelog.value = ChangelogState.Loaded(cachedEntries, cached = true)
        } else if (forceRefresh) {
          _changelog.value = ChangelogState.Error(e.message ?: ctx.getString(R.string.changelog_error))
        } else {
          _changelog.value = ChangelogState.Loaded(listOf(bundledFallback(ctx)), cached = true)
        }
      }
    }
  }

  fun checkUpdate(context: Context, manual: Boolean) {
    val ctx = context.applicationContext
    val prefs = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    if (!manual) {
      val last = prefs.getLong(KEY_LAST_CHECK, 0L)
      if (System.currentTimeMillis() - last < CHECK_INTERVAL_MS) return
      val cur = _update.value
      if (cur is UpdateState.Available || cur is UpdateState.Downloading || cur is UpdateState.Ready) return
    }
    if (updateJob?.isActive == true) {
      if (!manual) return
      updateJob?.cancel()
    }
    if (manual) _update.value = UpdateState.Checking
    updateJob = scope.launch(Dispatchers.IO) {
      try {
        val raw = httpGetString(ANDROID_MANIFEST_URL, accept = "application/json")
        prefs.edit { putLong(KEY_LAST_CHECK, System.currentTimeMillis()) }
        if (raw == null) {
          _update.value = if (manual) UpdateState.UpToDate else UpdateState.Idle
          return@launch
        }
        val json = JSONObject(raw)
        val remoteCode = json.optInt("versionCode", 0)
        val remoteVer = json.optString("version", "").trim()
        if (remoteCode <= BuildConfig.VERSION_CODE || remoteVer.isEmpty()) {
          _update.value = if (manual) UpdateState.UpToDate else UpdateState.Idle
          return@launch
        }
        val platforms = json.optJSONObject("platforms")
        val abi = Build.SUPPORTED_ABIS.firstOrNull { platforms?.has(it) == true }
          ?: if (platforms?.has("arm64-v8a") == true) "arm64-v8a" else null
        val platObj = abi?.let { platforms?.optJSONObject(it) }
        val url = platObj?.optString("url", "").orEmpty()
        val sha = platObj?.optString("sha256", "").orEmpty()
        if (abi == null || url.isEmpty() || sha.isEmpty()) {
          _update.value = if (manual) UpdateState.UpToDate else UpdateState.Idle
          return@launch
        }
        var notes = json.optString("notes", "").trim()
        if (notes.isEmpty()) {
          notes = fetchReleaseBody("v$remoteVer").orEmpty()
        }
        val info = AndroidUpdateInfo(
          version = remoteVer,
          versionCode = remoteCode,
          notes = notes,
          url = url,
          sha256 = sha,
          abi = abi,
        )
        _update.value = UpdateState.Available(info)
        _promptVisible.value = true
      } catch (e: Exception) {
        Log.w(TAG, "Update check failed", e)
        _update.value = if (manual) {
          UpdateState.Failed(null, e.message ?: ctx.getString(R.string.update_check_failed))
        } else {
          UpdateState.Idle
        }
      }
    }
  }

  fun downloadAndInstall(context: Context, info: AndroidUpdateInfo) {
    val ctx = context.applicationContext
    if (updateJob?.isActive == true) return
    updateJob = scope.launch(Dispatchers.IO) {
      val dir = File(ctx.cacheDir, "updates").apply { mkdirs() }
      val part = File(dir, "libreget-${info.version}-${info.abi}.apk.part")
      val dest = File(dir, "libreget-${info.version}-${info.abi}.apk")
      part.delete()
      _update.value = UpdateState.Downloading(info, 0f)
      try {
        val conn = openRedirectedConnection(info.url, accept = "application/vnd.android.package-archive", timeoutMs = 30_000)
        val code = conn.responseCode
        if (code !in 200..299) {
          conn.disconnect()
          error("HTTP $code")
        }
        val total = conn.contentLengthLong
        val md = MessageDigest.getInstance("SHA-256")
        val buf = ByteArray(64 * 1024)
        var got = 0L
        var lastEmit = 0L
        conn.inputStream.use { input ->
          FileOutputStream(part).use { out ->
            while (true) {
              val n = input.read(buf)
              if (n < 0) break
              out.write(buf, 0, n)
              md.update(buf, 0, n)
              got += n
              val now = System.currentTimeMillis()
              if (now - lastEmit >= 120L) {
                lastEmit = now
                val frac = if (total > 0L) (got.toDouble() / total.toDouble()).toFloat().coerceIn(0f, 1f) else -1f
                _update.value = UpdateState.Downloading(info, frac)
              }
            }
          }
        }
        conn.disconnect()

        val actualSha = md.digest().joinToString("") { "%02x".format(it) }
        if (!actualSha.equals(info.sha256.trim(), ignoreCase = true)) {
          part.delete()
          error(ctx.getString(R.string.update_checksum_failed))
        }
        val pkg = if (Build.VERSION.SDK_INT >= 33) {
          ctx.packageManager.getPackageArchiveInfo(part.path, android.content.pm.PackageManager.PackageInfoFlags.of(0L))
        } else {
          @Suppress("DEPRECATION")
          ctx.packageManager.getPackageArchiveInfo(part.path, 0)
        }
        if (pkg == null || pkg.packageName != ctx.packageName) {
          part.delete()
          error(ctx.getString(R.string.update_invalid_apk))
        }
        dest.delete()
        if (!part.renameTo(dest)) {
          part.copyTo(dest, overwrite = true)
          part.delete()
        }
        _update.value = UpdateState.Ready(info, dest)
        installApk(ctx, dest)
      } catch (e: Exception) {
        part.delete()
        Log.e(TAG, "APK update failed", e)
        _update.value = UpdateState.Failed(info, e.message ?: ctx.getString(R.string.update_download_failed))
      }
    }
  }

  fun installApk(context: Context, apk: File) {
    val ctx = context.applicationContext
    if (!apk.isFile) {
      _update.value = UpdateState.Failed(null, ctx.getString(R.string.update_invalid_apk))
      return
    }
    if (!ctx.packageManager.canRequestPackageInstalls()) {
      val permIntent = Intent(
        Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
        Uri.parse("package:${ctx.packageName}"),
      ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      ctx.startActivity(permIntent)
      return
    }
    val uri = FileProvider.getUriForFile(ctx, "${ctx.packageName}.files", apk)
    val installIntent = Intent(Intent.ACTION_VIEW)
      .setDataAndType(uri, "application/vnd.android.package-archive")
      .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
    ctx.startActivity(installIntent)
  }

  private fun fetchReleases(ctx: Context): List<ReleaseEntry> {
    val listRaw = httpGetString("$RELEASES_API?per_page=8", accept = "application/vnd.github+json")
    val entries = mutableListOf<ReleaseEntry>()
    val seenTags = HashSet<String>()
    if (!listRaw.isNullOrBlank()) {
      val arr = JSONArray(listRaw)
      for (i in 0 until arr.length()) {
        val o = arr.optJSONObject(i) ?: continue
        if (o.optBoolean("draft", false)) continue
        val body = o.optString("body", "").trim()
        if (body.isEmpty()) continue
        val tag = o.optString("tag_name", "").trim()
        if (tag.isEmpty() || !seenTags.add(tag)) continue
        entries.add(
          ReleaseEntry(
            tag = tag,
            version = tag.removePrefix("v"),
            publishedAt = o.optString("published_at", "").take(10).takeIf { it.isNotEmpty() },
            body = body,
          ),
        )
      }
    }
    val currentTag = "v${BuildConfig.VERSION_NAME}"
    if (!seenTags.contains(currentTag)) {
      val body = fetchReleaseBody(currentTag)
      if (!body.isNullOrBlank()) {
        entries.add(0, ReleaseEntry(tag = currentTag, version = BuildConfig.VERSION_NAME, publishedAt = null, body = body))
      }
    }
    if (entries.isEmpty()) return listOf(bundledFallback(ctx))
    return entries
  }

  private fun fetchReleaseBody(tag: String): String? {
    val raw = httpGetString("$RELEASES_API/tags/$tag", accept = "application/vnd.github+json") ?: return null
    val o = JSONObject(raw)
    if (o.optBoolean("draft", false)) return null
    return o.optString("body", "").trim().takeIf { it.isNotEmpty() }
  }

  private fun bundledFallback(ctx: Context): ReleaseEntry = ReleaseEntry(
    tag = "v${BuildConfig.VERSION_NAME}",
    version = BuildConfig.VERSION_NAME,
    publishedAt = null,
    body = ctx.getString(R.string.changelog_fallback),
  )

  private fun readCachedChangelog(prefs: android.content.SharedPreferences): List<ReleaseEntry> {
    val raw = prefs.getString(KEY_CHANGELOG, null) ?: return emptyList()
    return runCatching {
      val arr = JSONArray(raw)
      buildList {
        for (i in 0 until arr.length()) {
          val o = arr.optJSONObject(i) ?: continue
          add(
            ReleaseEntry(
              tag = o.optString("tag", ""),
              version = o.optString("version", ""),
              publishedAt = o.optString("publishedAt", "").takeIf { it.isNotEmpty() },
              body = o.optString("body", ""),
            ),
          )
        }
      }.filter { it.body.isNotBlank() }
    }.getOrDefault(emptyList())
  }

  private fun saveCachedChangelog(prefs: android.content.SharedPreferences, entries: List<ReleaseEntry>) {
    val arr = JSONArray()
    entries.forEach { e ->
      arr.put(
        JSONObject().apply {
          put("tag", e.tag)
          put("version", e.version)
          put("publishedAt", e.publishedAt.orEmpty())
          put("body", e.body)
        },
      )
    }
    prefs.edit { putString(KEY_CHANGELOG, arr.toString()) }
  }

  private fun httpGetString(url: String, accept: String, timeoutMs: Int = 15_000): String? {
    val conn = openRedirectedConnection(url, accept = accept, timeoutMs = timeoutMs)
    return try {
      when (val code = conn.responseCode) {
        404 -> null
        in 200..299 -> conn.inputStream.bufferedReader().use { it.readText() }
        else -> error("HTTP $code")
      }
    } finally {
      conn.disconnect()
    }
  }

  private fun openRedirectedConnection(startUrl: String, accept: String, timeoutMs: Int): HttpURLConnection {
    val proxy = manualProxy()
    var current = startUrl
    repeat(6) {
      val uri = URI(current)
      val conn = (if (proxy != null) uri.toURL().openConnection(proxy) else uri.toURL().openConnection()) as HttpURLConnection
      conn.instanceFollowRedirects = false
      conn.connectTimeout = timeoutMs
      conn.readTimeout = timeoutMs
      conn.setRequestProperty("Accept", accept)
      conn.setRequestProperty("User-Agent", "LibreGet/${BuildConfig.VERSION_NAME} (Android)")
      val code = conn.responseCode
      if (code in 300..399) {
        val loc = conn.getHeaderField("Location")
        conn.disconnect()
        if (loc.isNullOrBlank()) error("Redirect without Location ($code)")
        current = uri.resolve(loc).toString()
      } else {
        return conn
      }
    }
    error("Too many redirects")
  }

  private fun manualProxy(): Proxy? {
    val st = LibreGetRuntime.settings.value ?: return null
    if (st.proxyMode != "manual") return null
    val raw = st.proxyUrl.trim()
    if (raw.isEmpty()) return null
    val isSocks = raw.startsWith("socks", ignoreCase = true)
    val uriStr = if ("://" in raw) raw else "http://$raw"
    val parsed = runCatching { URI(uriStr) }.getOrNull() ?: return null
    val host = parsed.host?.takeIf { it.isNotBlank() } ?: return null
    val port = parsed.port.takeIf { it > 0 } ?: return null
    return Proxy(if (isSocks) Proxy.Type.SOCKS else Proxy.Type.HTTP, InetSocketAddress(host, port))
  }

  fun collectDebugInfo(context: Context): String {
    val st = LibreGetRuntime.settings.value
    val eng = LibreGetRuntime.engine
    val engSt = LibreGetRuntime.engineStatus.value
    val pm = context.getSystemService(android.os.PowerManager::class.java)
    val batteryUnrestricted = pm?.isIgnoringBatteryOptimizations(context.packageName) == true
    return formatDebugInfo(
      appVersion = BuildConfig.VERSION_NAME,
      versionCode = BuildConfig.VERSION_CODE,
      androidRelease = Build.VERSION.RELEASE.orEmpty(),
      sdkInt = Build.VERSION.SDK_INT,
      device = "${Build.MANUFACTURER} ${Build.MODEL}".trim(),
      abi = Build.SUPPORTED_ABIS.firstOrNull().orEmpty(),
      ytdlpVersion = engSt?.version ?: eng?.ytdlp,
      ytdlpSource = engSt?.source,
      pythonVersion = eng?.python,
      gallerydlVersion = eng?.gallerydl,
      ffmpegVersion = eng?.ffmpeg,
      quickjsVersion = eng?.quickjs,
      proxyMode = st?.proxyMode ?: "none",
      customFolderSet = MediaSaver.customFolderLabel() != null,
      batteryUnrestricted = batteryUnrestricted,
    )
  }

  internal fun formatDebugInfo(
    appVersion: String,
    versionCode: Int,
    androidRelease: String,
    sdkInt: Int,
    device: String,
    abi: String,
    ytdlpVersion: String?,
    ytdlpSource: String?,
    pythonVersion: String?,
    gallerydlVersion: String?,
    ffmpegVersion: String?,
    quickjsVersion: String?,
    proxyMode: String,
    customFolderSet: Boolean,
    batteryUnrestricted: Boolean,
  ): String = buildString {
    appendLine("App: LibreGet $appVersion ($versionCode)")
    appendLine("Android: $androidRelease (API $sdkInt)")
    appendLine("Device: $device ($abi)")
    append("Engine yt-dlp: ${ytdlpVersion ?: "missing"}")
    if (!ytdlpSource.isNullOrBlank()) append(" [$ytdlpSource]")
    appendLine()
    if (pythonVersion != null) {
      appendLine("Toolchain: Python $pythonVersion, gallery-dl ${gallerydlVersion ?: "-"}, FFmpeg ${ffmpegVersion ?: "-"}, QuickJS ${quickjsVersion ?: "-"}")
    }
    appendLine("Proxy: $proxyMode")
    appendLine("Save destination: ${if (customFolderSet) "custom SAF folder" else "default media/downloads"}")
    appendLine("Battery optimization: ${if (batteryUnrestricted) "unrestricted" else "optimized"}")
  }.trimEnd()

  internal data class ParsedAnnouncement(val info: AnnouncementInfo, val thumbnailUrl: String?)

  internal fun parseEligibleAnnouncement(
    json: JSONObject,
    seenIds: Set<String>,
    currentVersion: String,
    nowMs: Long,
  ): ParsedAnnouncement? {
    val id = json.optNonBlank("id") ?: return null
    val title = json.optNonBlank("title") ?: return null
    if (json.has("active") && !json.optBoolean("active", true)) return null
    val expiresAt = json.optNonBlank("expires_at")
    if (expiresAt != null) {
      val expMs = parseIsoTimestampMs(expiresAt)
      if (expMs != null && expMs < nowMs) return null
    }
    val minVersion = json.optNonBlank("min_app_version")
    if (minVersion != null && compareVersions(currentVersion, minVersion) < 0) return null
    if (id in seenIds) return null

    val body = json.optNonBlank("body").orEmpty()
    val badge = json.optNonBlank("badge")
    val thumbUrl = json.optNonBlank("thumbnail")?.takeIf(::isHttpUrl)
    val highlightsArr = json.optJSONArray("highlights")
    val highlights = if (highlightsArr != null) {
      buildList {
        for (i in 0 until highlightsArr.length()) {
          if (!highlightsArr.isNull(i)) {
            highlightsArr.optString(i, "").trim().takeIf { it.isNotEmpty() }?.let(::add)
          }
        }
      }
    } else {
      emptyList()
    }
    val ctaObj = json.optJSONObject("cta")
    val cta = ctaObj?.let { obj ->
      val label = obj.optNonBlank("label")
      val url = obj.optNonBlank("url")?.takeIf(::isHttpUrl)
      if (label != null && url != null) AnnouncementCta(label = label, url = url) else null
    }
    return ParsedAnnouncement(
      info = AnnouncementInfo(
        id = id,
        title = title,
        body = body,
        badge = badge,
        thumbnailPath = null,
        highlights = highlights,
        cta = cta,
      ),
      thumbnailUrl = thumbUrl,
    )
  }

  private fun cacheAnnouncementImage(ctx: Context, url: String): String? = runCatching {
    val dir = File(ctx.cacheDir, "announcements").apply { mkdirs() }
    val name = MessageDigest.getInstance("SHA-1").digest(url.toByteArray()).joinToString("") { "%02x".format(it) }
    val dest = File(dir, name)
    if (dest.isFile && dest.length() > 0L) return dest.path
    val conn = openRedirectedConnection(url, accept = "image/*", timeoutMs = 8_000)
    try {
      if (conn.responseCode !in 200..299) return null
      val tmp = File(dir, "$name.part")
      conn.inputStream.use { input ->
        FileOutputStream(tmp).use { out -> input.copyTo(out) }
      }
      if (!tmp.renameTo(dest)) {
        tmp.copyTo(dest, overwrite = true)
        tmp.delete()
      }
      dest.takeIf { it.isFile && it.length() > 0L }?.path
    } finally {
      conn.disconnect()
    }
  }.getOrNull()

  private fun JSONObject.optNonBlank(key: String): String? =
    if (isNull(key)) null else optString(key, "").trim().takeIf { it.isNotEmpty() }

  internal fun isHttpUrl(raw: String): Boolean {
    val scheme = runCatching { URI(raw).scheme?.lowercase() }.getOrNull()
    return scheme == "http" || scheme == "https"
  }

  internal fun parseIsoTimestampMs(raw: String): Long? =
    runCatching { Instant.parse(raw).toEpochMilli() }.getOrNull()
      ?: runCatching { OffsetDateTime.parse(raw).toInstant().toEpochMilli() }.getOrNull()
      ?: runCatching { LocalDate.parse(raw).plusDays(1).atStartOfDay(ZoneOffset.UTC).toInstant().toEpochMilli() }.getOrNull()

  internal fun compareVersions(a: String, b: String): Int {
    val pa = parseVersionParts(a)
    val pb = parseVersionParts(b)
    val len = maxOf(pa.size, pb.size)
    for (i in 0 until len) {
      val va = pa.getOrElse(i) { 0 }
      val vb = pb.getOrElse(i) { 0 }
      if (va != vb) return va.compareTo(vb)
    }
    return 0
  }

  private fun parseVersionParts(raw: String): List<Int> =
    raw.trim().removePrefix("v").removePrefix("V")
      .split('.')
      .map { seg -> seg.takeWhile(Char::isDigit).toIntOrNull() ?: 0 }
}
