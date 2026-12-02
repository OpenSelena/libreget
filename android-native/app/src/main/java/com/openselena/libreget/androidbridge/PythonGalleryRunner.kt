package com.openselena.libreget.androidbridge

import android.content.Context
import android.util.Log
import com.yausername.youtubedl_android.YoutubeDL
import java.io.ByteArrayInputStream
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.Locale
import java.util.zip.ZipInputStream
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * Installs and manages pure-Python `gallery-dl` and its dependencies inside the
 * app's bundled `libpython.so` environment (replacing desktop PyInstaller binaries).
 */
object PythonGalleryRunner {
    private const val TAG = "LibreGetGalleryDlRunner"
    private const val USER_AGENT = "LibreGet/Android gallery-dl-provisioner"
    private const val CONNECT_TIMEOUT_MS = 15_000
    private const val READ_TIMEOUT_MS = 45_000

    private val installLock = Any()

    @Volatile
    var lastError: String? = null
        private set

    @Volatile
    var cachedVersion: String? = null
        private set

    fun baseDir(context: Context): File =
        File(context.applicationContext.noBackupFilesDir, YoutubeDL.baseName)

    fun galleryDir(context: Context): File =
        File(baseDir(context), "packages/gallery-dl")

    fun sitePackagesDir(context: Context): File =
        File(galleryDir(context), "site-packages")

    private fun versionFile(context: Context): File =
        File(galleryDir(context), "version.txt")

    private fun pythonBinary(context: Context): File =
        File(context.applicationContext.applicationInfo.nativeLibraryDir, "libpython.so")

    private fun pythonHomeDir(context: Context): File =
        File(baseDir(context), "packages/python/usr")

    fun isAvailable(context: Context): Boolean {
        val appCtx = context.applicationContext
        return pythonBinary(appCtx).exists() &&
            pythonHomeDir(appCtx).exists() &&
            File(sitePackagesDir(appCtx), "gallery_dl/__main__.py").isFile
    }

    fun readCachedVersion(context: Context): String? {
        cachedVersion?.let { return it }
        val appCtx = context.applicationContext
        if (!isAvailable(appCtx)) return null
        val file = versionFile(appCtx)
        val ver = try {
            if (file.isFile) file.readText(Charsets.UTF_8).trim().takeIf { it.isNotEmpty() } else null
        } catch (_: Throwable) {
            null
        }
        if (ver != null) {
            cachedVersion = ver
        }
        return ver
    }

    suspend fun installOrUpdate(context: Context): UpdateYtdlpResult = withContext(Dispatchers.IO) {
        val appCtx = context.applicationContext
        if (!ProcessRunner.ensureInitialized(appCtx) || !pythonBinary(appCtx).exists() || !pythonHomeDir(appCtx).exists()) {
            val err = "Android Python runtime is not ready"
            lastError = err
            return@withContext UpdateYtdlpResult(
                status = "ERROR",
                updated = false,
                version = null,
                error = err,
            )
        }

        val previousVersion = readCachedVersion(appCtx)
        val wasInstalled = isAvailable(appCtx)

        val installOutcome = try {
            val specs = GalleryDlUtils.REQUIRED_PACKAGES.map { pkg ->
                val json = fetchText("https://pypi.org/pypi/$pkg/json")
                GalleryDlUtils.parsePyPiWheelJson(pkg, json)
                    ?: error("No verified pure-Python wheel found for $pkg on PyPI")
            }

            val gallerySpec = specs.firstOrNull { it.packageName == "gallery-dl" }
                ?: error("Missing gallery-dl wheel metadata")

            if (wasInstalled && previousVersion == gallerySpec.version) {
                lastError = null
                return@withContext UpdateYtdlpResult(
                    status = "ALREADY_UP_TO_DATE",
                    updated = false,
                    version = previousVersion,
                    error = null,
                )
            }

            synchronized(installLock) {
                val pkgRoot = galleryDir(appCtx)
                if (!pkgRoot.exists() && !pkgRoot.mkdirs()) {
                    error("Failed to create ${pkgRoot.absolutePath}")
                }
                val staging = File(pkgRoot, "site-packages.staging")
                val backup = File(pkgRoot, "site-packages.bak")
                val target = sitePackagesDir(appCtx)

                staging.deleteRecursively()
                backup.deleteRecursively()
                if (!staging.mkdirs()) {
                    error("Failed to create staging directory ${staging.absolutePath}")
                }

                try {
                    for (spec in specs) {
                        val wheelBytes = fetchBytes(spec.url)
                        val actualSha = sha256Hex(wheelBytes)
                        if (actualSha != spec.sha256) {
                            error(
                                "SHA-256 mismatch for ${spec.filename}: expected ${spec.sha256}, got $actualSha",
                            )
                        }
                        extractWheel(wheelBytes, staging)
                    }

                    if (!File(staging, "gallery_dl/__main__.py").isFile) {
                        error("Extracted gallery-dl package is incomplete")
                    }

                    if (target.exists() && !target.renameTo(backup)) {
                        target.deleteRecursively()
                    }
                    if (!staging.renameTo(target)) {
                        if (backup.exists()) {
                            backup.renameTo(target)
                        }
                        error("Failed to swap gallery-dl site-packages into place")
                    }
                    backup.deleteRecursively()
                } catch (t: Throwable) {
                    staging.deleteRecursively()
                    throw t
                }
            }

            gallerySpec.version
        } catch (t: Throwable) {
            val msg = t.message?.takeIf { it.isNotBlank() } ?: t::class.java.simpleName
            lastError = msg
            Log.e(TAG, "gallery-dl provisioning failed: $msg", t)
            return@withContext UpdateYtdlpResult(
                status = "ERROR",
                updated = false,
                version = readCachedVersion(appCtx),
                error = msg,
            )
        }

        // Verify the extracted pure-Python package runs inside libpython.so.
        cachedVersion = null
        val probe = ProcessRunner.execute(
            context = appCtx,
            runId = "verify-gallery-dl-${System.currentTimeMillis()}",
            tool = "gallery-dl",
            args = listOf("--version"),
            onLine = null,
        )
        val verifiedVersion = if (probe.success) {
            GalleryDlUtils.parseVersion(probe.stdout, probe.stderr) ?: installOutcome
        } else {
            null
        }

        if (verifiedVersion == null) {
            val detail = probe.stderr.trim().ifBlank { "exitCode=${probe.exitCode}" }
            val msg = "gallery-dl installed but failed verification: $detail"
            lastError = msg
            return@withContext UpdateYtdlpResult(
                status = "ERROR",
                updated = false,
                version = null,
                error = msg,
            )
        }

        try {
            versionFile(appCtx).writeText(verifiedVersion, Charsets.UTF_8)
        } catch (_: Throwable) {
        }
        cachedVersion = verifiedVersion
        lastError = null

        UpdateYtdlpResult(
            status = "DONE",
            updated = !wasInstalled || previousVersion != verifiedVersion,
            version = verifiedVersion,
            error = null,
        )
    }

    private fun fetchText(url: String): String =
        fetchBytes(url).toString(Charsets.UTF_8)

    private fun fetchBytes(urlString: String): ByteArray {
        val conn = (URL(urlString).openConnection() as HttpURLConnection).apply {
            connectTimeout = CONNECT_TIMEOUT_MS
            readTimeout = READ_TIMEOUT_MS
            instanceFollowRedirects = true
            setRequestProperty("User-Agent", USER_AGENT)
            setRequestProperty("Accept", "application/json, application/octet-stream")
        }
        return try {
            val code = conn.responseCode
            if (code !in 200..299) {
                error("HTTP $code from $urlString")
            }
            conn.inputStream.use { it.readBytes() }
        } finally {
            conn.disconnect()
        }
    }

    private fun sha256Hex(bytes: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
        return digest.joinToString("") { "%02x".format(Locale.ROOT, it) }
    }

    private fun extractWheel(wheelBytes: ByteArray, destDir: File) {
        val destCanonical = destDir.canonicalPath
        ZipInputStream(ByteArrayInputStream(wheelBytes)).use { zis ->
            var entry = zis.nextEntry
            val buffer = ByteArray(16 * 1024)
            while (entry != null) {
                val name = entry.name
                if (!entry.isDirectory && GalleryDlUtils.isSafeZipEntryPath(name)) {
                    val outFile = File(destDir, name)
                    val outCanonical = outFile.canonicalPath
                    if (!outCanonical.startsWith(destCanonical + File.separator)) {
                        error("Blocked zip path traversal entry: $name")
                    }
                    outFile.parentFile?.mkdirs()
                    FileOutputStream(outFile).use { fos ->
                        while (true) {
                            val n = zis.read(buffer)
                            if (n <= 0) break
                            fos.write(buffer, 0, n)
                        }
                    }
                }
                zis.closeEntry()
                entry = zis.nextEntry
            }
        }
    }
}
