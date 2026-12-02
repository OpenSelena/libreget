package com.openselena.libreget.androidbridge

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import androidx.documentfile.provider.DocumentFile
import java.io.File
import java.io.FileInputStream
import java.io.InputStream
import java.net.URLDecoder
import java.nio.ByteBuffer
import java.util.Locale
import java.util.concurrent.atomic.AtomicLong

data class ContentUriStat(
    val size: Long,
    val mimeType: String,
    val displayName: String?,
)

data class ImportedFileEntry(
    val path: String,
    val displayName: String,
)

internal object UriContentUtils {
    private val INVALID_FILENAME_CHARS = Regex("""[\\/:*?"<>|\u0000-\u001F]""")
    private val importSeq = AtomicLong(1L)

    fun isContentUri(raw: String?): Boolean {
        val trimmed = raw?.trim().orEmpty()
        return trimmed.startsWith("content://", ignoreCase = true)
    }

    fun isVirtualOutputUri(raw: String?): Boolean {
        val trimmed = raw?.trim().orEmpty()
        return trimmed.startsWith("media://", ignoreCase = true) ||
            trimmed.startsWith("content://", ignoreCase = true)
    }

    fun sanitizeImportedFileName(raw: String?, fallbackExt: String? = null): String {
        val base = raw
            ?.trim()
            ?.substringAfterLast('/')
            ?.substringAfterLast('\\')
            ?.replace(INVALID_FILENAME_CHARS, "_")
            ?.trim('.', ' ')
            .orEmpty()
        val safe = if (base.isEmpty() || base == "." || base == "..") "imported_file" else base
        val capped = if (safe.length > 160) safe.take(160) else safe
        if (!capped.contains('.') && !fallbackExt.isNullOrBlank()) {
            val cleanExt = fallbackExt.trimStart('.').lowercase(Locale.ROOT)
            if (cleanExt.isNotEmpty()) {
                return "$capped.$cleanExt"
            }
        }
        return capped
    }

    fun sanitizeSubfolderName(raw: String?): String? {
        val cleaned = raw
            ?.trim()
            ?.replace(INVALID_FILENAME_CHARS, "_")
            ?.trim('.', ' ')
            .orEmpty()
        return if (cleaned.isEmpty() || cleaned == "." || cleaned == "..") null else cleaned
    }

    fun formatSafTreeDisplayName(uriStr: String?): String? {
        val trimmed = uriStr?.trim().orEmpty()
        if (!trimmed.startsWith("content://", ignoreCase = true)) return null
        val treeSeg = trimmed.substringAfter("/tree/", "")
        if (treeSeg.isNotEmpty()) {
            val decoded = try {
                URLDecoder.decode(treeSeg.replace("+", "%2B"), "UTF-8")
                    .substringBefore("/document/")
            } catch (_: Throwable) {
                treeSeg.substringBefore("/document/")
            }
            val afterColon = decoded.substringAfter(':', decoded).trim('/')
            if (afterColon.isNotEmpty()) return afterColon
            if (decoded.endsWith(":")) return "Internal storage"
        }
        return "Selected folder"
    }

    fun buildMimeTypesForFilters(extensions: List<String>?): Array<String> {
        if (extensions.isNullOrEmpty()) return arrayOf("*/*")
        val mimeSet = LinkedHashSet<String>()
        for (rawExt in extensions) {
            val ext = rawExt.trim().trimStart('.').lowercase(Locale.ROOT)
            if (ext.isEmpty() || ext == "*") {
                return arrayOf("*/*")
            }
            val known = when (ext) {
                "srt" -> "application/x-subrip"
                "vtt" -> "text/vtt"
                "ass" -> "text/x-ssa"
                "json" -> "application/json"
                "cookies", "txt" -> "text/plain"
                "mp4" -> "video/mp4"
                "m4v" -> "video/x-m4v"
                "mkv" -> "video/x-matroska"
                "webm" -> "video/webm"
                "mov" -> "video/quicktime"
                "avi" -> "video/x-msvideo"
                "flv" -> "video/x-flv"
                "mp3" -> "audio/mpeg"
                "m4a" -> "audio/mp4"
                "flac" -> "audio/flac"
                "wav" -> "audio/wav"
                "aac" -> "audio/aac"
                "ogg", "opus" -> "audio/ogg"
                "jpg", "jpeg" -> "image/jpeg"
                "png" -> "image/png"
                "webp" -> "image/webp"
                "gif" -> "image/gif"
                "bmp" -> "image/bmp"
                "pdf" -> "application/pdf"
                "torrent" -> "application/x-bittorrent"
                else -> null
            }
            val mapped = known ?: try {
                MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext)
            } catch (_: Throwable) {
                null
            }
            if (!mapped.isNullOrBlank()) {
                mimeSet.add(mapped)
            }
        }
        return if (mimeSet.isEmpty()) arrayOf("*/*") else mimeSet.toTypedArray()
    }

    fun queryDisplayName(context: Context, uri: Uri): String? {
        return try {
            context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) cursor.getString(idx)?.takeIf { it.isNotBlank() } else null
                } else {
                    null
                }
            }
        } catch (_: Throwable) {
            null
        }
    }

    fun resolveTreeDisplayName(context: Context, treeUri: Uri): String {
        try {
            val doc = DocumentFile.fromTreeUri(context, treeUri)
            val docName = doc?.name?.trim()
            if (!docName.isNullOrEmpty()) {
                return docName
            }
        } catch (_: Throwable) {
        }
        return formatSafTreeDisplayName(treeUri.toString()) ?: "Selected folder"
    }

    fun statContentUri(context: Context, uriStr: String): ContentUriStat? {
        val uri = try {
            Uri.parse(uriStr)
        } catch (_: Throwable) {
            return null
        }
        val resolver = context.contentResolver
        var size = -1L
        var name: String? = null
        try {
            resolver.query(uri, arrayOf(OpenableColumns.SIZE, OpenableColumns.DISPLAY_NAME), null, null, null)
                ?.use { cursor ->
                    if (cursor.moveToFirst()) {
                        val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                        if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                            size = cursor.getLong(sizeIdx)
                        }
                        val nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (nameIdx >= 0 && !cursor.isNull(nameIdx)) {
                            name = cursor.getString(nameIdx)?.takeIf { it.isNotBlank() }
                        }
                    }
                }
        } catch (_: Throwable) {
        }

        if (size < 0L) {
            try {
                resolver.openAssetFileDescriptor(uri, "r")?.use { afd ->
                    if (afd.length >= 0L) {
                        size = afd.length
                    }
                }
            } catch (_: Throwable) {
            }
        }
        if (size < 0L) return null

        val mime = resolver.getType(uri)?.takeIf { it.isNotBlank() }
            ?: name?.substringAfterLast('.', "")
                ?.lowercase(Locale.ROOT)
                ?.takeIf { it.isNotEmpty() }
                ?.let { MimeTypeMap.getSingleton().getMimeTypeFromExtension(it) }
            ?: "application/octet-stream"

        return ContentUriStat(size = size, mimeType = mime, displayName = name)
    }

    fun readContentUriChunk(context: Context, uriStr: String, offset: Long, length: Int): ByteArray? {
        if (offset < 0L || length <= 0) return ByteArray(0)
        val uri = try {
            Uri.parse(uriStr)
        } catch (_: Throwable) {
            return null
        }
        val resolver = context.contentResolver

        try {
            resolver.openFileDescriptor(uri, "r")?.use { pfd ->
                FileInputStream(pfd.fileDescriptor).channel.use { channel ->
                    channel.position(offset)
                    val buffer = ByteBuffer.allocate(length)
                    while (buffer.hasRemaining()) {
                        val read = channel.read(buffer)
                        if (read <= 0) break
                    }
                    buffer.flip()
                    val out = ByteArray(buffer.remaining())
                    buffer.get(out)
                    return out
                }
            }
        } catch (_: Throwable) {
        }

        return try {
            resolver.openInputStream(uri)?.use { stream ->
                skipBytesFully(stream, offset)
                val out = ByteArray(length)
                var totalRead = 0
                while (totalRead < length) {
                    val read = stream.read(out, totalRead, length - totalRead)
                    if (read <= 0) break
                    totalRead += read
                }
                if (totalRead == length) out else out.copyOf(totalRead)
            }
        } catch (_: Throwable) {
            null
        }
    }

    private fun skipBytesFully(stream: InputStream, offset: Long) {
        var remaining = offset
        val discard = ByteArray(8192)
        while (remaining > 0) {
            val skipped = stream.skip(remaining)
            if (skipped > 0) {
                remaining -= skipped
            } else {
                val read = stream.read(discard, 0, minOf(discard.size.toLong(), remaining).toInt())
                if (read <= 0) break
                remaining -= read
            }
        }
    }

    fun writeContentUri(context: Context, uriStr: String, bytes: ByteArray): Boolean {
        val uri = Uri.parse(uriStr)
        val stream = context.contentResolver.openOutputStream(uri, "wt")
            ?: context.contentResolver.openOutputStream(uri)
            ?: return false
        stream.use { out ->
            out.write(bytes)
            out.flush()
        }
        return true
    }

    fun copyUriToSandbox(context: Context, uri: Uri): ImportedFileEntry? {
        val resolver = context.contentResolver
        val rawName = queryDisplayName(context, uri) ?: uri.lastPathSegment
        val mime = resolver.getType(uri)
        val extFromMime = mime?.let { MimeTypeMap.getSingleton().getExtensionFromMimeType(it) }
        val safeName = sanitizeImportedFileName(rawName, extFromMime)

        val importRoot = File(context.applicationContext.filesDir, "imported")
        val batchDir = File(importRoot, "${System.currentTimeMillis()}-${importSeq.getAndIncrement()}")
        if (!batchDir.exists() && !batchDir.mkdirs()) {
            return null
        }

        val destFile = File(batchDir, safeName)
        resolver.openInputStream(uri)?.use { input ->
            destFile.outputStream().use { output ->
                input.copyTo(output, 65536)
            }
        } ?: return null

        return ImportedFileEntry(
            path = destFile.absolutePath,
            displayName = safeName,
        )
    }

    fun resolveUriForPathOrContent(context: Context, pathOrUri: String): Pair<Uri, String>? {
        val trimmed = pathOrUri.trim()
        if (trimmed.isEmpty()) return null

        if (isContentUri(trimmed)) {
            val uri = Uri.parse(trimmed)
            val mime = context.contentResolver.getType(uri)?.takeIf { it.isNotBlank() } ?: "*/*"
            return uri to mime
        }

        val file = if (trimmed.startsWith("file://", ignoreCase = true)) {
            File(Uri.parse(trimmed).path ?: return null)
        } else {
            File(trimmed)
        }
        if (!file.exists()) return null

        val uri = FileProvider.getUriForFile(
            context.applicationContext,
            "${context.applicationContext.packageName}.fileprovider",
            file,
        )
        val ext = file.extension.lowercase(Locale.ROOT)
        val mime = if (file.isDirectory) {
            DocumentsContract.Document.MIME_TYPE_DIR
        } else {
            MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext)?.takeIf { it.isNotBlank() } ?: "*/*"
        }
        return uri to mime
    }
}
