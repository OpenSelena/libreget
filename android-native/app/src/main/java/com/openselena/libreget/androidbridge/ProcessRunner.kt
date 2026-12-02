package com.openselena.libreget.androidbridge

import android.content.Context
import android.content.pm.ApplicationInfo
import android.os.Build
import android.system.Os
import android.util.Log
import com.yausername.ffmpeg.FFmpeg
import com.yausername.youtubedl_android.YoutubeDL
import java.io.BufferedReader
import java.io.File
import java.io.InputStreamReader
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong
import kotlin.concurrent.thread
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

data class ProcessExecutionResult(
    val success: Boolean,
    val exitCode: Int?,
    val stdout: String,
    val stderr: String,
    val cancelled: Boolean,
)

data class BridgeCapabilities(
    val ytdlpReady: Boolean,
    val ffmpegReady: Boolean,
    val ffprobeReady: Boolean,
    val quickjsReady: Boolean,
    val gallerydlReady: Boolean,
    val extractNativeLibs: Boolean,
    val apiLevel: Int,
    val ytdlpError: String? = null,
    val ffmpegError: String? = null,
    val gallerydlError: String? = null,
    val ytdlpVersion: String? = null,
    val ffmpegVersion: String? = null,
    val gallerydlVersion: String? = null,
)

data class UpdateYtdlpResult(
    val status: String,
    val updated: Boolean,
    val version: String?,
    val error: String?,
)

object ProcessRunner {
    private const val TAG = "LibreGetProcessRunner"
    private const val MAX_CAPTURED_BYTES = 16 * 1024 * 1024

    private val initLock = Any()
    private val symlinksLock = Any()
    private val probeSeq = AtomicLong(1L)

    @Volatile
    private var ytdlpInitialized = false

    @Volatile
    private var ffmpegInitialized = false

    @Volatile
    private var lastYtdlpError: String? = null

    @Volatile
    private var lastFfmpegError: String? = null

    @Volatile
    private var cachedYtdlpVersion: String? = null

    @Volatile
    private var cachedFfmpegVersion: String? = null

    private val activeProcesses = ConcurrentHashMap<String, Process>()
    private val cancelledRuns = ConcurrentHashMap.newKeySet<String>()

    fun ensureInitialized(context: Context): Boolean {
        if (ytdlpInitialized && ffmpegInitialized) return true
        synchronized(initLock) {
            val appCtx = context.applicationContext
            if (!ytdlpInitialized) {
                try {
                    YoutubeDL.getInstance().init(appCtx)
                    ytdlpInitialized = true
                    lastYtdlpError = null
                } catch (e: Throwable) {
                    ytdlpInitialized = false
                    lastYtdlpError = formatThrowable(e)
                    Log.e(TAG, "YoutubeDL.init failed: $lastYtdlpError", e)
                }
            }
            if (!ffmpegInitialized) {
                try {
                    FFmpeg.getInstance().init(appCtx)
                    ffmpegInitialized = true
                    lastFfmpegError = null
                } catch (e: Throwable) {
                    ffmpegInitialized = false
                    lastFfmpegError = formatThrowable(e)
                    Log.e(TAG, "FFmpeg.init failed: $lastFfmpegError", e)
                }
            }
            syncExecutableSymlinks(appCtx)
            return ytdlpInitialized && ffmpegInitialized
        }
    }

    private fun ensureToolInitialized(context: Context, tool: String): Boolean {
        ensureInitialized(context)
        return when (tool) {
            "yt-dlp" -> ytdlpInitialized
            "gallery-dl" -> ytdlpInitialized && PythonGalleryRunner.isAvailable(context)
            "ffmpeg", "ffprobe" -> ffmpegInitialized
            "quickjs", "qjs" -> quickjsBinary(context.applicationContext) != null
            else -> false
        }
    }

    private fun formatThrowable(e: Throwable): String {
        val cls = e::class.java.simpleName.ifBlank { "Error" }
        val msg = e.message?.trim().orEmpty()
        return if (msg.isNotEmpty()) "$cls: $msg" else cls
    }

    private fun nativeBinDir(context: Context): File =
        File(context.applicationContext.applicationInfo.nativeLibraryDir)

    private fun baseDir(context: Context): File =
        File(context.applicationContext.noBackupFilesDir, YoutubeDL.baseName)

    private fun symlinkBinDir(context: Context): File =
        File(baseDir(context), "libreget-bin")

    private fun ytdlpBinary(context: Context): File =
        File(File(baseDir(context), YoutubeDL.ytdlpDirName), YoutubeDL.ytdlpBin)

    private fun pythonBinary(context: Context): File =
        File(nativeBinDir(context), "libpython.so")

    private fun ffmpegBinary(context: Context): File =
        File(nativeBinDir(context), "libffmpeg.so")

    private fun ffprobeBinary(context: Context): File =
        File(nativeBinDir(context), "libffprobe.so")

    private fun quickjsBinary(context: Context): File? {
        val binDir = nativeBinDir(context)
        val candidates = listOf(
            File(binDir, "libqjs.so"),
            File(binDir, "libquickjs.so"),
            File(binDir, "qjs"),
        )
        return candidates.firstOrNull { it.exists() && it.canExecute() }
            ?: candidates.firstOrNull { it.exists() }
    }

    private fun syncExecutableSymlinks(context: Context) {
        synchronized(symlinksLock) {
            val outDir = symlinkBinDir(context)
            try {
                if (!outDir.exists() && !outDir.mkdirs()) {
                    return
                }
                val targets = mutableListOf<Pair<String, File>>()
                ffmpegBinary(context).takeIf { it.exists() }?.let { targets.add("ffmpeg" to it) }
                ffprobeBinary(context).takeIf { it.exists() }?.let { targets.add("ffprobe" to it) }
                quickjsBinary(context)?.let { targets.add("qjs" to it) }

                for ((linkName, targetFile) in targets) {
                    val linkFile = File(outDir, linkName)
                    try {
                        val currentCanonical = try {
                            if (linkFile.exists()) linkFile.canonicalPath else null
                        } catch (_: Throwable) {
                            null
                        }
                        if (currentCanonical == targetFile.canonicalPath) {
                            continue
                        }
                        if (linkFile.exists()) {
                            linkFile.delete()
                        }
                        Os.symlink(targetFile.absolutePath, linkFile.absolutePath)
                    } catch (e: Throwable) {
                        Log.w(TAG, "Failed to link $linkName -> ${targetFile.absolutePath}: ${e.message}")
                    }
                }
            } catch (e: Throwable) {
                Log.w(TAG, "syncExecutableSymlinks failed: ${e.message}")
            }
        }
    }

    private fun canonicalFfmpegLocation(context: Context): String? {
        val symDir = symlinkBinDir(context)
        val symFfmpeg = File(symDir, "ffmpeg")
        if (symFfmpeg.exists()) {
            return symDir.absolutePath
        }
        return ffmpegBinary(context).takeIf { it.exists() }?.absolutePath
    }

    private fun quickjsRuntimeSpec(context: Context): String? {
        val symQjs = File(symlinkBinDir(context), "qjs")
        if (symQjs.exists()) {
            return "quickjs:${symQjs.absolutePath}"
        }
        return quickjsBinary(context)?.let { "quickjs:${it.absolutePath}" }
    }

    fun capabilities(context: Context): BridgeCapabilities {
        ensureInitialized(context)
        val appCtx = context.applicationContext
        val extractNativeLibs =
            (appCtx.applicationInfo.flags and ApplicationInfo.FLAG_EXTRACT_NATIVE_LIBS) != 0
        val ytdlpReady = ytdlpInitialized && pythonBinary(appCtx).exists() && ytdlpBinary(appCtx).exists()
        val ffmpegReady = ffmpegInitialized && ffmpegBinary(appCtx).exists()
        val ffprobeReady = ffmpegInitialized && ffprobeBinary(appCtx).exists()
        val quickjsReady = ytdlpInitialized && quickjsBinary(appCtx) != null
        val gallerydlReady = ytdlpInitialized && PythonGalleryRunner.isAvailable(appCtx)

        val ytdlpErr = when {
            ytdlpReady -> null
            !lastYtdlpError.isNullOrBlank() -> lastYtdlpError
            !pythonBinary(appCtx).exists() -> "Missing libpython.so in nativeLibraryDir"
            !ytdlpBinary(appCtx).exists() -> "yt-dlp script missing after init"
            else -> "yt-dlp not initialized"
        }
        val ffmpegErr = when {
            ffmpegReady -> null
            !lastFfmpegError.isNullOrBlank() -> lastFfmpegError
            !ffmpegBinary(appCtx).exists() -> "Missing libffmpeg.so in nativeLibraryDir"
            else -> "FFmpeg not initialized"
        }
        val gallerydlVer = if (gallerydlReady) PythonGalleryRunner.readCachedVersion(appCtx) else null
        val gallerydlErr = when {
            gallerydlReady -> null
            !ytdlpInitialized -> ytdlpErr
            !PythonGalleryRunner.lastError.isNullOrBlank() -> PythonGalleryRunner.lastError
            else -> "gallery-dl pure-Python package is not installed yet"
        }

        val ytdlpVer = cachedYtdlpVersion ?: if (ytdlpReady) {
            try {
                YoutubeDL.getInstance().versionName(appCtx)?.trim()?.takeIf { it.isNotEmpty() }
                    ?: YoutubeDL.getInstance().version(appCtx)?.trim()?.takeIf { it.isNotEmpty() }
            } catch (_: Throwable) {
                null
            }?.also { cachedYtdlpVersion = it }
        } else {
            null
        }

        return BridgeCapabilities(
            ytdlpReady = ytdlpReady,
            ffmpegReady = ffmpegReady,
            ffprobeReady = ffprobeReady,
            quickjsReady = quickjsReady,
            gallerydlReady = gallerydlReady,
            extractNativeLibs = extractNativeLibs,
            apiLevel = Build.VERSION.SDK_INT,
            ytdlpError = ytdlpErr,
            ffmpegError = ffmpegErr,
            gallerydlError = gallerydlErr,
            ytdlpVersion = ytdlpVer,
            ffmpegVersion = cachedFfmpegVersion,
            gallerydlVersion = gallerydlVer,
        )
    }

    fun isToolAvailable(context: Context, tool: String): Boolean {
        val caps = capabilities(context)
        return when (tool) {
            "yt-dlp" -> caps.ytdlpReady
            "gallery-dl" -> caps.gallerydlReady
            "ffmpeg" -> caps.ffmpegReady
            "ffprobe" -> caps.ffprobeReady
            "quickjs", "qjs" -> caps.quickjsReady
            else -> false
        }
    }

    suspend fun getToolVersion(context: Context, tool: String): String? = withContext(Dispatchers.IO) {
        val appCtx = context.applicationContext
        if (!ensureToolInitialized(appCtx, tool)) return@withContext null

        if (tool == "gallery-dl") {
            PythonGalleryRunner.readCachedVersion(appCtx)?.let { return@withContext it }
            val res = execute(appCtx, "ver-gdl-${probeSeq.getAndIncrement()}", "gallery-dl", listOf("--version"), null)
            return@withContext if (res.success) {
                GalleryDlUtils.parseVersion(res.stdout, res.stderr)
            } else {
                null
            }
        }

        if (tool == "yt-dlp") {
            cachedYtdlpVersion?.let { return@withContext it }
            val ver = try {
                YoutubeDL.getInstance().versionName(appCtx)
                    ?: YoutubeDL.getInstance().version(appCtx)
            } catch (_: Throwable) {
                null
            }
            if (!ver.isNullOrBlank()) {
                val trimmed = ver.trim()
                cachedYtdlpVersion = trimmed
                return@withContext trimmed
            }
            val res = execute(appCtx, "ver-ytdlp-${probeSeq.getAndIncrement()}", "yt-dlp", listOf("--version"), null)
            return@withContext ProcessCommandUtils.parseVersionOutput("yt-dlp", res.stdout, res.stderr)
                ?.also { cachedYtdlpVersion = it }
        }

        if (tool == "ffmpeg" || tool == "ffprobe") {
            if (tool == "ffmpeg") {
                cachedFfmpegVersion?.let { return@withContext it }
            }
            val res = execute(appCtx, "ver-$tool-${probeSeq.getAndIncrement()}", tool, listOf("-version"), null)
            val parsed = ProcessCommandUtils.parseVersionOutput(tool, res.stdout, res.stderr)
                ?: if (res.success) "bundled" else null
            if (tool == "ffmpeg" && parsed != null) {
                cachedFfmpegVersion = parsed
            }
            return@withContext parsed
        }
        null
    }

    suspend fun updateYtdlp(context: Context, channelName: String?): UpdateYtdlpResult =
        withContext(Dispatchers.IO) {
            val appCtx = context.applicationContext
            val caps = capabilities(appCtx)
            if (!caps.ytdlpReady) {
                return@withContext UpdateYtdlpResult(
                    status = "ERROR",
                    updated = false,
                    version = null,
                    error = caps.ytdlpError ?: "yt-dlp runtime not initialized",
                )
            }

            val channel = when (channelName?.trim()?.lowercase()) {
                "nightly" -> YoutubeDL.UpdateChannel.NIGHTLY
                else -> YoutubeDL.UpdateChannel.STABLE
            }

            try {
                val status = YoutubeDL.getInstance().updateYoutubeDL(appCtx, channel)
                cachedYtdlpVersion = null
                syncExecutableSymlinks(appCtx)
                val nextVersion = getToolVersion(appCtx, "yt-dlp")
                val statusName = status?.name ?: "ALREADY_UP_TO_DATE"
                UpdateYtdlpResult(
                    status = statusName,
                    updated = status == YoutubeDL.UpdateStatus.DONE,
                    version = nextVersion,
                    error = null,
                )
            } catch (e: Throwable) {
                val msg = formatThrowable(e)
                Log.e(TAG, "updateYoutubeDL failed: $msg", e)
                UpdateYtdlpResult(
                    status = "ERROR",
                    updated = false,
                    version = cachedYtdlpVersion,
                    error = msg,
                )
            }
        }

    private fun buildCommand(context: Context, tool: String, rawArgs: List<String>): List<String>? {
        val appCtx = context.applicationContext
        syncExecutableSymlinks(appCtx)
        return when (tool) {
            "yt-dlp" -> {
                val python = pythonBinary(appCtx)
                val ytdlp = ytdlpBinary(appCtx)
                if (!python.exists() || !ytdlp.exists()) return null

                val prepared = ProcessCommandUtils.prepareYtdlpArgs(
                    rawArgs = rawArgs,
                    ffmpegLocation = canonicalFfmpegLocation(appCtx),
                    ffmpegPlaceholderPath = ffmpegBinary(appCtx).takeIf { it.exists() }?.absolutePath,
                    jsRuntimeSpec = quickjsRuntimeSpec(appCtx),
                )

                ArrayList<String>(prepared.size + 2).apply {
                    add(python.absolutePath)
                    add(ytdlp.absolutePath)
                    addAll(prepared)
                }
            }
            "gallery-dl" -> {
                val python = pythonBinary(appCtx)
                if (!python.exists() || !PythonGalleryRunner.isAvailable(appCtx)) return null
                val prepared = GalleryDlUtils.prepareGalleryDlArgs(rawArgs)
                ArrayList<String>(prepared.size + 4).apply {
                    add(python.absolutePath)
                    add("-s")
                    add("-m")
                    add("gallery_dl")
                    addAll(prepared)
                }
            }
            "ffmpeg" -> {
                val ffmpeg = File(symlinkBinDir(appCtx), "ffmpeg").takeIf { it.exists() }
                    ?: ffmpegBinary(appCtx)
                if (!ffmpeg.exists()) return null
                ArrayList<String>(rawArgs.size + 1).apply {
                    add(ffmpeg.absolutePath)
                    addAll(rawArgs)
                }
            }
            "ffprobe" -> {
                val ffprobe = File(symlinkBinDir(appCtx), "ffprobe").takeIf { it.exists() }
                    ?: ffprobeBinary(appCtx)
                if (!ffprobe.exists()) return null
                ArrayList<String>(rawArgs.size + 1).apply {
                    add(ffprobe.absolutePath)
                    addAll(rawArgs)
                }
            }
            else -> null
        }
    }

    fun cancel(runId: String): Boolean {
        cancelledRuns.add(runId)
        val process = activeProcesses.remove(runId) ?: return false
        return try {
            process.destroy()
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && process.isAlive) {
                process.destroyForcibly()
            }
            true
        } catch (_: Throwable) {
            false
        }
    }

    suspend fun execute(
        context: Context,
        runId: String,
        tool: String,
        args: List<String>,
        onLine: ((stream: String, line: String) -> Unit)?,
    ): ProcessExecutionResult = withContext(Dispatchers.IO) {
        val appCtx = context.applicationContext
        if (!ensureToolInitialized(appCtx, tool)) {
            val detail = when (tool) {
                "yt-dlp" -> lastYtdlpError
                "gallery-dl" -> PythonGalleryRunner.lastError
                "ffmpeg", "ffprobe" -> lastFfmpegError
                else -> null
            }
            val msg = if (!detail.isNullOrBlank()) {
                "Android $tool runtime failed to initialize: $detail"
            } else {
                "Android $tool runtime failed to initialize"
            }
            return@withContext ProcessExecutionResult(
                success = false,
                exitCode = null,
                stdout = "",
                stderr = msg,
                cancelled = false,
            )
        }

        if (cancelledRuns.remove(runId)) {
            return@withContext ProcessExecutionResult(
                success = false,
                exitCode = -1,
                stdout = "",
                stderr = "Cancelled",
                cancelled = true,
            )
        }

        val command = buildCommand(appCtx, tool, args)
            ?: return@withContext ProcessExecutionResult(
                success = false,
                exitCode = null,
                stdout = "",
                stderr = "Tool '$tool' binary is missing in nativeLibraryDir",
                cancelled = false,
            )

        val base = baseDir(appCtx)
        val packages = File(base, "packages")
        val pythonPkg = File(packages, "python")
        val ffmpegPkg = File(packages, "ffmpeg")
        val quickjsPkg = File(packages, "quickjs")
        val binDir = nativeBinDir(appCtx)
        val symDir = symlinkBinDir(appCtx)

        val ldPaths = listOfNotNull(
            binDir.absolutePath,
            File(pythonPkg, "usr/lib").absolutePath,
            File(ffmpegPkg, "usr/lib").absolutePath,
            File(quickjsPkg, "usr/lib").takeIf { it.exists() }?.absolutePath,
            System.getenv("LD_LIBRARY_PATH"),
        ).filter { it.isNotEmpty() }.joinToString(":")

        val gallerySitePackages = PythonGalleryRunner.sitePackagesDir(appCtx)
        val certPem = File(pythonPkg, "usr/etc/tls/cert.pem")
        val certifiPem = File(gallerySitePackages, "certifi/cacert.pem")
        val effectiveCaBundle = when {
            certPem.isFile -> certPem.absolutePath
            certifiPem.isFile -> certifiPem.absolutePath
            else -> certPem.absolutePath
        }

        val builder = ProcessBuilder(command)
        builder.environment().apply {
            this["LD_LIBRARY_PATH"] = ldPaths
            this["SSL_CERT_FILE"] = effectiveCaBundle
            this["REQUESTS_CA_BUNDLE"] = effectiveCaBundle
            this["PYTHONHOME"] = File(pythonPkg, "usr").absolutePath
            if (gallerySitePackages.isDirectory) {
                this["PYTHONPATH"] = listOfNotNull(
                    gallerySitePackages.absolutePath,
                    System.getenv("PYTHONPATH"),
                ).filter { it.isNotEmpty() }.joinToString(":")
            }
            this["HOME"] = File(pythonPkg, "usr").absolutePath
            this["TMPDIR"] = appCtx.cacheDir.absolutePath
            this["PATH"] = listOfNotNull(
                symDir.takeIf { it.exists() }?.absolutePath,
                binDir.absolutePath,
                System.getenv("PATH"),
            ).filter { it.isNotEmpty() }.joinToString(":")
        }

        val process = try {
            builder.start()
        } catch (e: Throwable) {
            return@withContext ProcessExecutionResult(
                success = false,
                exitCode = null,
                stdout = "",
                stderr = formatThrowable(e),
                cancelled = false,
            )
        }

        activeProcesses[runId] = process
        if (cancelledRuns.contains(runId)) {
            cancel(runId)
            cancelledRuns.remove(runId)
            return@withContext ProcessExecutionResult(
                success = false,
                exitCode = -1,
                stdout = "",
                stderr = "Cancelled",
                cancelled = true,
            )
        }

        val stdoutBuf = StringBuilder()
        val stderrBuf = StringBuilder()

        val stdoutThread = thread(start = true, name = "libreget-stdout-$runId") {
            try {
                BufferedReader(InputStreamReader(process.inputStream, Charsets.UTF_8)).use { reader ->
                    while (true) {
                        val line = reader.readLine() ?: break
                        if (stdoutBuf.length + line.length + 1 <= MAX_CAPTURED_BYTES) {
                            stdoutBuf.append(line).append('\n')
                        }
                        onLine?.invoke("stdout", line)
                    }
                }
            } catch (_: Throwable) {
            }
        }

        val stderrThread = thread(start = true, name = "libreget-stderr-$runId") {
            try {
                BufferedReader(InputStreamReader(process.errorStream, Charsets.UTF_8)).use { reader ->
                    while (true) {
                        val line = reader.readLine() ?: break
                        if (stderrBuf.length + line.length + 1 <= MAX_CAPTURED_BYTES) {
                            stderrBuf.append(line).append('\n')
                        }
                        onLine?.invoke("stderr", line)
                    }
                }
            } catch (_: Throwable) {
            }
        }

        val exitCode = try {
            val code = process.waitFor()
            stdoutThread.join(5000)
            stderrThread.join(5000)
            code
        } catch (_: InterruptedException) {
            process.destroy()
            -1
        } finally {
            activeProcesses.remove(runId)
        }

        val wasCancelled = cancelledRuns.remove(runId)
        ProcessExecutionResult(
            success = !wasCancelled && exitCode == 0,
            exitCode = exitCode,
            stdout = stdoutBuf.toString(),
            stderr = stderrBuf.toString(),
            cancelled = wasCancelled,
        )
    }
}
