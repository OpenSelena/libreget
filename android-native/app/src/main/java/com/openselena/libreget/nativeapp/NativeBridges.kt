package com.openselena.libreget.nativeapp

import android.app.Activity
import android.app.DownloadManager
import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.os.Handler
import android.os.Looper
import android.provider.DocumentsContract
import com.openselena.libreget.androidbridge.AuthWebViewActivity
import com.openselena.libreget.androidbridge.AuthWebViewIncognitoActivity
import com.openselena.libreget.androidbridge.DownloadForegroundService
import com.openselena.libreget.androidbridge.MediaStoreExporter
import com.openselena.libreget.androidbridge.ProcessRunner
import com.openselena.libreget.androidbridge.PythonGalleryRunner
import com.openselena.libreget.androidbridge.UriContentUtils
import com.openselena.libreget.ffi.EngineEventListener
import com.openselena.libreget.ffi.FfiException
import com.openselena.libreget.ffi.NativeAuthBridge
import com.openselena.libreget.ffi.NativeContentStat
import com.openselena.libreget.ffi.NativeProcessBridge
import com.openselena.libreget.ffi.NativeProcessCapabilities
import com.openselena.libreget.ffi.NativeProcessResult
import com.openselena.libreget.ffi.NativeServiceBridge
import com.openselena.libreget.ffi.NativeStorageBridge
import com.openselena.libreget.ffi.NativeUpdateResult
import com.openselena.libreget.ffi.ProcessLineCallback
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.runBlocking
import org.json.JSONObject

class AuthCoordinator {
    private val mainHandler = Handler(Looper.getMainLooper())
    private val lock = Any()
    private var launchFn: ((Intent) -> Unit)? = null
    private var pendingFuture: CompletableFuture<String>? = null

    fun attachLauncher(launcher: (Intent) -> Unit) {
        synchronized(lock) {
            launchFn = launcher
        }
    }

    fun detachLauncher() {
        synchronized(lock) {
            launchFn = null
            pendingFuture?.completeExceptionally(
                FfiException.Message("Authentication cancelled because window closed"),
            )
            pendingFuture = null
        }
    }

    fun completeActivityResult(resultCode: Int, data: Intent?) {
        val future = synchronized(lock) {
            pendingFuture.also { pendingFuture = null }
        } ?: return

        if (resultCode != Activity.RESULT_OK) {
            future.completeExceptionally(FfiException.Message("Login cancelled by user"))
            return
        }

        val payload = data?.getStringExtra(AuthWebViewActivity.EXTRA_RESULT_JSON)
        if (payload.isNullOrBlank()) {
            future.completeExceptionally(FfiException.Message("Auth webview returned empty result"))
            return
        }
        future.complete(payload)
    }

    fun launchAndAwait(intent: Intent, timeoutSecs: Long): String {
        val future = CompletableFuture<String>()
        val launcher = synchronized(lock) {
            if (pendingFuture != null) {
                throw FfiException.Message("Another authentication flow is already in progress")
            }
            val current = launchFn
                ?: throw FfiException.Message("Open LibreGet in foreground before authenticating")
            pendingFuture = future
            current
        }

        mainHandler.post {
            try {
                launcher(intent)
            } catch (t: Throwable) {
                synchronized(lock) {
                    if (pendingFuture === future) {
                        pendingFuture = null
                    }
                }
                future.completeExceptionally(
                    FfiException.Message(t.message ?: "Failed to open auth screen"),
                )
            }
        }

        return try {
            future.get(timeoutSecs.coerceAtLeast(30L) + 15L, TimeUnit.SECONDS)
        } catch (t: Throwable) {
            synchronized(lock) {
                if (pendingFuture === future) {
                    pendingFuture = null
                }
            }
            val cause = t.cause
            if (cause is FfiException) {
                throw cause
            }
            throw FfiException.Message(cause?.message ?: t.message ?: "Authentication failed")
        }
    }
}

class NativeProcessBridgeImpl(
    private val appContext: Context,
) : NativeProcessBridge {
    override fun capabilities(): NativeProcessCapabilities {
        val caps = ProcessRunner.capabilities(appContext)
        return NativeProcessCapabilities(
            ytdlpReady = caps.ytdlpReady,
            ffmpegReady = caps.ffmpegReady,
            ffprobeReady = caps.ffprobeReady,
            quickjsReady = caps.quickjsReady,
            gallerydlReady = caps.gallerydlReady,
            ytdlpError = caps.ytdlpError,
            ffmpegError = caps.ffmpegError,
            gallerydlError = caps.gallerydlError,
        )
    }

    override fun isAvailable(tool: String): Boolean =
        ProcessRunner.isToolAvailable(appContext, tool)

    override fun toolVersion(tool: String): String? = runBlocking {
        ProcessRunner.getToolVersion(appContext, tool)
    }

    override fun execute(
        runId: String,
        tool: String,
        args: List<String>,
        streamLines: Boolean,
        lineCb: ProcessLineCallback?,
    ): NativeProcessResult = runBlocking {
        val callback: ((String, String) -> Unit)? = if (streamLines && lineCb != null) {
            { stream, line ->
                if (stream == "stderr") {
                    lineCb.emitStderr(line)
                } else {
                    lineCb.emitStdout(line)
                }
            }
        } else {
            null
        }
        val result = ProcessRunner.execute(appContext, runId, tool, args, callback)
        NativeProcessResult(
            success = result.success,
            exitCode = result.exitCode,
            stdout = result.stdout.toByteArray(Charsets.UTF_8),
            stderr = result.stderr.toByteArray(Charsets.UTF_8),
        )
    }

    override fun cancel(runId: String) {
        ProcessRunner.cancel(runId)
    }

    override fun updateYtdlp(channel: String?): NativeUpdateResult = runBlocking {
        val res = ProcessRunner.updateYtdlp(appContext, channel)
        NativeUpdateResult(status = res.status, version = res.version, error = res.error)
    }

    override fun updateGalleryDl(): NativeUpdateResult = runBlocking {
        val res = PythonGalleryRunner.installOrUpdate(appContext)
        NativeUpdateResult(status = res.status, version = res.version, error = res.error)
    }
}

class NativeStorageBridgeImpl(
    private val appContext: Context,
) : NativeStorageBridge {
    override fun exportToMediaStore(
        sourcePath: String,
        title: String,
        platform: String,
        destUri: String,
        organizeByPlatform: Boolean,
    ): String? {
        val res = MediaStoreExporter.export(
            context = appContext,
            sourcePath = sourcePath,
            title = title,
            platform = platform,
            destinationUri = destUri,
            organizeByPlatform = organizeByPlatform,
        )
        return res.contentUri ?: res.exportedPath
    }

    override fun writeContentUri(uri: String, data: ByteArray) {
        val ok = UriContentUtils.writeContentUri(appContext, uri, data)
        if (!ok) {
            throw FfiException.Message("Failed to write content URI: $uri")
        }
    }

    override fun statContentUri(uri: String): NativeContentStat? {
        val stat = UriContentUtils.statContentUri(appContext, uri) ?: return null
        return NativeContentStat(
            sizeBytes = stat.size.coerceAtLeast(0L).toULong(),
            mimeType = stat.mimeType,
        )
    }

    override fun readContentUriChunk(uri: String, offset: ULong, len: UInt): ByteArray? {
        val safeLen = len.toLong().coerceIn(0L, 1024L * 1024L).toInt()
        val safeOffset = offset.toLong().coerceAtLeast(0L)
        return UriContentUtils.readContentUriChunk(appContext, uri, safeOffset, safeLen)
    }

    override fun revealFile(path: String) {
        val raw = path.trim()
        if (raw.isEmpty() || raw.startsWith("media://", ignoreCase = true)) {
            if (!launchDownloadsView()) {
                throw FfiException.Message("No file manager available to open Downloads")
            }
            return
        }

        val (uri, mime) = UriContentUtils.resolveUriForPathOrContent(appContext, raw)
            ?: throw FfiException.Message("Target file or folder no longer exists")

        if (mime == DocumentsContract.Document.MIME_TYPE_DIR) {
            val viewDirIntent = Intent(Intent.ACTION_VIEW).apply {
                setDataAndType(uri, mime)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
            }
            if (tryStartActivity(viewDirIntent) || launchDownloadsView()) {
                return
            }
        }

        val shareIntent = Intent(Intent.ACTION_SEND).apply {
            type = mime
            putExtra(Intent.EXTRA_STREAM, uri)
            clipData = ClipData.newRawUri("", uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        val chooser = Intent.createChooser(shareIntent, null).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        if (!tryStartActivity(chooser)) {
            throw FfiException.Message("Failed to reveal item")
        }
    }

    override fun openPathDefault(path: String) {
        val raw = path.trim()
        if (raw.startsWith("media://", ignoreCase = true)) {
            if (!launchDownloadsView()) {
                throw FfiException.Message("No file manager available to open Downloads")
            }
            return
        }

        val (uri, mime) = UriContentUtils.resolveUriForPathOrContent(appContext, raw)
            ?: throw FfiException.Message("Target file or folder no longer exists")

        val primaryIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, mime)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        if (tryStartActivity(primaryIntent)) return

        val fallbackIntent = Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "*/*")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        if (!tryStartActivity(fallbackIntent)) {
            throw FfiException.Message("No Android app available to open this item")
        }
    }

    private fun launchDownloadsView(): Boolean =
        tryStartActivity(
            Intent(DownloadManager.ACTION_VIEW_DOWNLOADS).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            },
        )

    private fun tryStartActivity(intent: Intent): Boolean = try {
        appContext.startActivity(intent)
        true
    } catch (_: Throwable) {
        false
    }
}

class NativeAuthBridgeImpl(
    private val appContext: Context,
    private val authCoordinator: AuthCoordinator,
) : NativeAuthBridge {
    override fun openAuthWebview(requestJson: String): String {
        val json = try {
            JSONObject(requestJson)
        } catch (t: Throwable) {
            throw FfiException.Message("Invalid auth request payload: ${t.message}")
        }

        val url = json.optString("url").trim()
        if (url.isEmpty()) {
            throw FfiException.Message("Missing authentication URL")
        }

        val cookieDomains = ArrayList<String>().apply {
            val arr = json.optJSONArray("cookieDomains")
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    arr.optString(i).trim().takeIf { it.isNotEmpty() }?.let { add(it) }
                }
            }
        }
        val timeoutSecs = json.optLong("timeoutSecs", 600L)
        val incognito = json.optBoolean("incognito", false)
        val activityCls = if (incognito) {
            AuthWebViewIncognitoActivity::class.java
        } else {
            AuthWebViewActivity::class.java
        }

        val intent = Intent(appContext, activityCls).apply {
            putExtra(AuthWebViewActivity.EXTRA_URL, url)
            putExtra(AuthWebViewActivity.EXTRA_TITLE, json.optString("title", "Sign in"))
            putStringArrayListExtra(AuthWebViewActivity.EXTRA_COOKIE_DOMAINS, cookieDomains)
            putExtra(
                AuthWebViewActivity.EXTRA_SUCCESS_URL_CONTAINS,
                json.optString("successUrlContains").takeIf { it.isNotEmpty() },
            )
            putExtra(
                AuthWebViewActivity.EXTRA_WAIT_FOR_COOKIE,
                json.optString("waitForCookie").takeIf { it.isNotEmpty() },
            )
            putExtra(
                AuthWebViewActivity.EXTRA_INIT_SCRIPT,
                json.optString("initializationScript").takeIf { it.isNotEmpty() },
            )
            putExtra(
                AuthWebViewActivity.EXTRA_USER_AGENT,
                json.optString("userAgent").takeIf { it.isNotEmpty() },
            )
            putExtra(AuthWebViewActivity.EXTRA_TIMEOUT_SECS, timeoutSecs)
        }
        return authCoordinator.launchAndAwait(intent, timeoutSecs)
    }
}

class NativeServiceBridgeImpl(
    private val appContext: Context,
) : NativeServiceBridge {
    override fun syncForeground(
        activeCount: UInt,
        avgPercent: Double,
        speedBps: Double,
        activeTitle: String?,
        preventSleep: Boolean,
    ) {
        DownloadForegroundService.sync(
            context = appContext,
            activeCount = activeCount.toInt(),
            avgPercent = avgPercent,
            speedBps = speedBps,
            activeTitle = activeTitle,
            preventSleep = preventSleep,
        )
    }
}

class EngineEventListenerImpl(
    private val onDispatch: (eventName: String, payloadJson: String) -> Unit,
) : EngineEventListener {
    override fun onEvent(eventName: String, payloadJson: String) {
        onDispatch(eventName, payloadJson)
    }
}
