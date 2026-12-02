package com.openselena.libreget.androidbridge

import android.content.ContentValues
import android.content.Context
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.webkit.MimeTypeMap
import androidx.documentfile.provider.DocumentFile
import java.io.File
import java.util.Locale

data class ExportResult(
    val exportedPath: String?,
    val contentUri: String?,
    val mimeType: String?,
)

object MediaStoreExporter {
    private val VIDEO_EXTS = setOf("mp4", "mkv", "webm", "mov", "avi", "m4v", "ts", "flv")
    private val AUDIO_EXTS = setOf("mp3", "m4a", "flac", "opus", "ogg", "wav", "aac", "wma")
    private val IMAGE_EXTS = setOf("jpg", "jpeg", "png", "webp", "gif", "bmp", "avif")

    fun export(
        context: Context,
        sourcePath: String,
        title: String,
        platform: String = "",
        destinationUri: String? = null,
        organizeByPlatform: Boolean = false,
    ): ExportResult {
        val appCtx = context.applicationContext
        val source = File(sourcePath)
        if (!source.exists()) {
            return ExportResult(null, null, null)
        }

        val platformDir = if (organizeByPlatform) sanitizePlatformDir(platform) else null
        val normalizedDest = destinationUri?.trim()?.takeIf { it.isNotEmpty() }

        val targetDisplayName = resolveSingleDisplayName(source, title)

        if (normalizedDest != null && normalizedDest.startsWith("content://", ignoreCase = true)) {
            val safResult = exportToSafTree(appCtx, source, normalizedDest, platformDir, targetDisplayName)
            if (safResult != null) {
                return safResult
            }
        }

        if (source.isDirectory) {
            val staging = isStagingPath(appCtx, source)
            var count = 0
            var allExported = true
            var firstResult: ExportResult? = null
            source.walkTopDown().maxDepth(6).filter { it.isFile && !it.name.startsWith(".") }.forEach { f ->
                if (count < 256) {
                    val res = exportSingleFileMediaStore(
                        appCtx,
                        f,
                        platformDir,
                        deleteStagedOnSuccess = staging,
                        displayName = f.name,
                    )
                    if (res.contentUri != null) {
                        if (firstResult == null) {
                            firstResult = res
                        }
                    } else {
                        allExported = false
                    }
                    count++
                }
            }
            if (staging && allExported) {
                pruneEmptyDirs(source)
            }
            return firstResult ?: ExportResult(source.absolutePath, null, null)
        }

        return exportSingleFileMediaStore(
            appCtx,
            source,
            platformDir,
            deleteStagedOnSuccess = isStagingPath(appCtx, source),
            displayName = targetDisplayName,
        )
    }

    internal fun resolveSingleDisplayName(source: File, rawTitle: String): String {
        val cleaned = rawTitle.trim()
            .replace(Regex("[/\\\\:*?\"<>|\\r\\n\\t\\u0000]"), "_")
            .trim('.', ' ')
            .take(120)
            .trim('.', ' ')
        if (cleaned.isEmpty() || cleaned == "." || cleaned == "..") {
            return source.name
        }
        val ext = source.extension
        if (ext.isEmpty()) return cleaned
        return if (cleaned.endsWith(".$ext", ignoreCase = true)) cleaned else "$cleaned.$ext"
    }

    private enum class MediaKind { Video, Audio, Image, Download }

    private fun classifyExt(ext: String): MediaKind = when (ext.lowercase(Locale.ROOT)) {
        in VIDEO_EXTS -> MediaKind.Video
        in AUDIO_EXTS -> MediaKind.Audio
        in IMAGE_EXTS -> MediaKind.Image
        else -> MediaKind.Download
    }

    private fun resolveMimeType(file: File, kind: MediaKind): String {
        val ext = file.extension.lowercase(Locale.ROOT)
        val fromMap = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext)
        if (!fromMap.isNullOrBlank()) return fromMap
        return when (kind) {
            MediaKind.Video -> "video/mp4"
            MediaKind.Audio -> "audio/mpeg"
            MediaKind.Image -> "image/jpeg"
            MediaKind.Download -> "application/octet-stream"
        }
    }

    private fun relativeDirFor(kind: MediaKind, platformDir: String?): String {
        val root = when (kind) {
            MediaKind.Video -> "${Environment.DIRECTORY_MOVIES}/LibreGet"
            MediaKind.Audio -> "${Environment.DIRECTORY_MUSIC}/LibreGet"
            MediaKind.Image -> "${Environment.DIRECTORY_PICTURES}/LibreGet"
            MediaKind.Download -> "${Environment.DIRECTORY_DOWNLOADS}/LibreGet"
        }
        return if (platformDir != null) "$root/$platformDir" else root
    }

    private fun sanitizePlatformDir(raw: String): String? {
        val cleaned = raw.trim()
            .replace(Regex("[/\\\\:*?\"<>|]"), "_")
            .trim('.', ' ')
        if (cleaned.isEmpty() || cleaned == "." || cleaned == ".." || cleaned.equals("unknown", ignoreCase = true)) {
            return null
        }
        return cleaned.take(48)
    }

    private fun isStagingPath(appCtx: Context, file: File): Boolean {
        return try {
            val canonical = file.canonicalPath
            val filesRoot = appCtx.filesDir.canonicalPath + File.separator
            val cacheRoot = appCtx.cacheDir.canonicalPath + File.separator
            canonical.startsWith(filesRoot) || canonical.startsWith(cacheRoot)
        } catch (_: Throwable) {
            false
        }
    }

    private fun exportToSafTree(
        appCtx: Context,
        source: File,
        treeUriString: String,
        platformDir: String?,
        singleDisplayName: String,
    ): ExportResult? {
        return try {
            val treeUri = Uri.parse(treeUriString)
            val rootDoc = DocumentFile.fromTreeUri(appCtx, treeUri) ?: return null
            if (!rootDoc.canWrite()) return null

            var baseDoc = rootDoc
            if (platformDir != null) {
                baseDoc = findOrCreateSubdir(baseDoc, platformDir) ?: return null
            }

            if (source.isDirectory) {
                val courseDir = findOrCreateSubdir(baseDoc, source.name) ?: return null
                val staging = isStagingPath(appCtx, source)
                var count = 0
                var allCopied = true
                source.walkTopDown().maxDepth(6).filter { it.isFile && !it.name.startsWith(".") }.forEach { f ->
                    if (count < 256) {
                        val relParent = f.parentFile?.relativeToOrNull(source)?.path?.takeIf { it.isNotBlank() && it != "." }
                        var parentDoc = courseDir
                        if (relParent != null) {
                            for (segment in relParent.split(File.separatorChar)) {
                                if (segment.isBlank() || segment == "." || segment == "..") continue
                                parentDoc = findOrCreateSubdir(parentDoc, segment) ?: break
                            }
                        }
                        val mime = resolveMimeType(f, classifyExt(f.extension))
                        val copiedUri = copyFileToSafDir(appCtx, f, parentDoc, mime, f.name)
                        if (copiedUri != null) {
                            if (staging) f.delete()
                        } else {
                            allCopied = false
                        }
                        count++
                    }
                }
                if (staging && allCopied) {
                    pruneEmptyDirs(source)
                }
                val uriStr = courseDir.uri.toString()
                return ExportResult(exportedPath = uriStr, contentUri = uriStr, mimeType = null)
            }

            val kind = classifyExt(source.extension)
            val mime = resolveMimeType(source, kind)
            val destUri = copyFileToSafDir(appCtx, source, baseDoc, mime, singleDisplayName) ?: return null
            if (isStagingPath(appCtx, source)) {
                source.delete()
            }
            val uriStr = destUri.toString()
            ExportResult(exportedPath = uriStr, contentUri = uriStr, mimeType = mime)
        } catch (_: Throwable) {
            null
        }
    }

    private fun copyFileToSafDir(
        appCtx: Context,
        source: File,
        targetDir: DocumentFile,
        mime: String,
        desiredName: String,
    ): Uri? {
        val uniqueName = uniqueSafFileName(targetDir, desiredName)
        val created = targetDir.createFile(mime, uniqueName) ?: return null
        return try {
            appCtx.contentResolver.openOutputStream(created.uri, "w")?.use { output ->
                source.inputStream().use { input ->
                    input.copyTo(output, 65536)
                }
                output.flush()
            } ?: run {
                created.delete()
                return null
            }
            created.uri
        } catch (_: Throwable) {
            try {
                created.delete()
            } catch (_: Throwable) {
            }
            null
        }
    }

    private fun findOrCreateSubdir(parent: DocumentFile, name: String): DocumentFile? {
        val existing = parent.findFile(name)
        if (existing != null && existing.isDirectory) return existing
        return parent.createDirectory(name)
    }

    private fun uniqueSafFileName(dir: DocumentFile, originalName: String): String {
        if (dir.findFile(originalName) == null) return originalName
        val f = File(originalName)
        val base = f.nameWithoutExtension
        val ext = f.extension
        var counter = 1
        while (counter < 1000) {
            val candidate = if (ext.isEmpty()) "$base ($counter)" else "$base ($counter).$ext"
            if (dir.findFile(candidate) == null) return candidate
            counter++
        }
        return "${System.currentTimeMillis()}_$originalName"
    }

    private fun pruneEmptyDirs(root: File) {
        try {
            root.walkBottomUp().forEach { entry ->
                if (entry.isDirectory && entry.listFiles()?.isEmpty() == true) {
                    entry.delete()
                }
            }
        } catch (_: Throwable) {
        }
    }

    private fun exportSingleFileMediaStore(
        appCtx: Context,
        source: File,
        platformDir: String?,
        deleteStagedOnSuccess: Boolean,
        displayName: String,
    ): ExportResult {
        val kind = classifyExt(source.extension)
        val mime = resolveMimeType(source, kind)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            return exportViaMediaStoreQ(appCtx, source, kind, mime, platformDir, deleteStagedOnSuccess, displayName)
        }

        val publicBase = when (kind) {
            MediaKind.Video -> Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MOVIES)
            MediaKind.Audio -> Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_MUSIC)
            MediaKind.Image -> Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_PICTURES)
            MediaKind.Download -> Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
        }
        return try {
            val rootDir = File(publicBase, "LibreGet")
            val destDir = if (platformDir != null) File(rootDir, platformDir) else rootDir
            if (!destDir.exists()) destDir.mkdirs()
            val destFile = uniqueTargetFile(destDir, displayName)
            source.inputStream().use { input ->
                destFile.outputStream().use { output ->
                    input.copyTo(output, 65536)
                }
            }
            MediaScannerConnection.scanFile(appCtx, arrayOf(destFile.absolutePath), arrayOf(mime), null)
            val copied = destFile.exists() && destFile.length() == source.length()
            if (deleteStagedOnSuccess && copied) {
                source.delete()
            }
            ExportResult(destFile.absolutePath, Uri.fromFile(destFile).toString(), mime)
        } catch (_: Throwable) {
            ExportResult(source.absolutePath, null, mime)
        }
    }

    @androidx.annotation.RequiresApi(Build.VERSION_CODES.Q)
    private fun exportViaMediaStoreQ(
        appCtx: Context,
        source: File,
        kind: MediaKind,
        mime: String,
        platformDir: String?,
        deleteStagedOnSuccess: Boolean,
        displayName: String,
    ): ExportResult {
        val resolver = appCtx.contentResolver
        val collection: Uri = when (kind) {
            MediaKind.Video -> MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            MediaKind.Audio -> MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            MediaKind.Image -> MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
            MediaKind.Download -> MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
        }

        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, displayName)
            put(MediaStore.MediaColumns.MIME_TYPE, mime)
            put(MediaStore.MediaColumns.RELATIVE_PATH, relativeDirFor(kind, platformDir))
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }

        val itemUri = resolver.insert(collection, values)
            ?: return ExportResult(source.absolutePath, null, mime)

        try {
            var copiedBytes = 0L
            resolver.openOutputStream(itemUri)?.use { output ->
                source.inputStream().use { input ->
                    copiedBytes = input.copyTo(output, 65536)
                }
            } ?: run {
                resolver.delete(itemUri, null, null)
                return ExportResult(source.absolutePath, null, mime)
            }

            val published = ContentValues().apply {
                put(MediaStore.MediaColumns.IS_PENDING, 0)
            }
            resolver.update(itemUri, published, null, null)

            val resolvedPath = queryDataPath(resolver, itemUri)
            val usablePublicPath = resolvedPath?.let { File(it) }
                ?.takeIf { it.exists() && it.canRead() && it.length() == source.length() }
                ?.absolutePath

            val uriStr = itemUri.toString()
            if (deleteStagedOnSuccess && copiedBytes == source.length() && usablePublicPath != source.absolutePath) {
                source.delete()
            }

            return ExportResult(
                exportedPath = usablePublicPath ?: uriStr,
                contentUri = uriStr,
                mimeType = mime,
            )
        } catch (_: Throwable) {
            try {
                resolver.delete(itemUri, null, null)
            } catch (_: Throwable) {
            }
            return ExportResult(source.absolutePath, null, mime)
        }
    }

    private fun queryDataPath(resolver: android.content.ContentResolver, uri: Uri): String? {
        return try {
            resolver.query(uri, arrayOf(MediaStore.MediaColumns.DATA), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(MediaStore.MediaColumns.DATA)
                    if (idx >= 0) cursor.getString(idx) else null
                } else {
                    null
                }
            }
        } catch (_: Throwable) {
            null
        }
    }

    private fun uniqueTargetFile(dir: File, name: String): File {
        var candidate = File(dir, name)
        if (!candidate.exists()) return candidate
        val base = candidate.nameWithoutExtension
        val ext = candidate.extension
        var counter = 1
        while (candidate.exists()) {
            val fileName = if (ext.isEmpty()) "$base ($counter)" else "$base ($counter).$ext"
            candidate = File(dir, fileName)
            counter++
        }
        return candidate
    }
}
