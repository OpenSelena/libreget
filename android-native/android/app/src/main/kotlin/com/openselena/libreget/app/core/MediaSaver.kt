package com.openselena.libreget.app.core

import android.Manifest
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.media.MediaScannerConnection
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import android.util.Log
import android.webkit.MimeTypeMap
import androidx.annotation.RequiresApi
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.content.edit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.libreget_mobile.LibraryQuery
import uniffi.libreget_mobile.MobileAsset
import uniffi.libreget_mobile.MobileCore
import java.io.File
import java.io.FileNotFoundException
import java.util.Collections
import kotlin.math.max

/**
 * Exports completed downloads into Android Scoped Storage (Movies/Pictures/Music/Download),
 * a user-chosen SAF folder, or public/app-private directories on Android 8–9.
 */
object MediaSaver {
  private const val TAG = "LibreGetSave"
  private const val KEY_CUSTOM_TREE = "custom_tree_uri"
  private const val KEY_CUSTOM_LABEL = "custom_tree_label"
  private lateinit var app: Context
  private lateinit var prefs: SharedPreferences
  private val lock = Mutex()

  enum class Place { Movies, Pictures, Music, Downloads }

  internal enum class VerifyOutcome { Present, Missing, Unreadable }

  private const val ORPHAN_GRACE_MS = 120_000L

  private val _activeExports = MutableStateFlow(0)
  val activeExports: StateFlow<Int> = _activeExports.asStateFlow()
  private val activeAssetIds = Collections.synchronizedSet(HashSet<Long>())

  fun isExportingAsset(id: Long): Boolean = id in activeAssetIds

  fun init(context: Context) {
    app = context.applicationContext
    prefs = app.getSharedPreferences("media", Context.MODE_PRIVATE)
  }

  private val thumbs: File get() = File(app.filesDir, "libreget/app-thumbs").apply { mkdirs() }

  fun thumbFor(id: Long): String? = File(thumbs, "$id.jpg").takeIf { it.isFile }?.path

  fun customFolderUri(): Uri? =
    if (::prefs.isInitialized) prefs.getString(KEY_CUSTOM_TREE, null)?.let(Uri::parse) else null

  fun customFolderLabel(): String? =
    if (::prefs.isInitialized) prefs.getString(KEY_CUSTOM_LABEL, null)?.takeIf { it.isNotBlank() } else null

  fun setCustomFolder(context: Context, uri: Uri?): String? {
    val ctx = context.applicationContext
    if (!::prefs.isInitialized) init(ctx)
    val old = customFolderUri()
    if (old != null && old != uri) {
      runCatching {
        ctx.contentResolver.releasePersistableUriPermission(
          old,
          Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
        )
      }
    }
    if (uri == null) {
      prefs.edit { remove(KEY_CUSTOM_TREE); remove(KEY_CUSTOM_LABEL) }
      return null
    }
    val persistGranted = runCatching {
      ctx.contentResolver.takePersistableUriPermission(
        uri,
        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
      )
    }.onFailure {
      Log.w(TAG, "Failed taking persistable SAF permission for $uri", it)
    }.isSuccess
    if (!persistGranted) {
      LibreGetRuntime.postNotice("Folder access failed", "Could not persist permission for the selected folder. Keeping previous save location.")
      return customFolderLabel()
    }
    val docId = runCatching { DocumentsContract.getTreeDocumentId(uri) }.getOrNull().orEmpty()
    val label = treeFolderLabel(docId)
    prefs.edit(commit = true) {
      putString(KEY_CUSTOM_TREE, uri.toString())
      putString(KEY_CUSTOM_LABEL, label)
    }
    return label
  }

  fun mediaSourceFor(a: MobileAsset): String? {
    if (hasValidSavedMeta(a)) {
      prefs.getString("uri:${a.id}", null)?.let { return it }
      prefs.getString("file:${a.id}", null)?.takeIf { File(it).isFile }?.let { return it }
    }
    return a.path.takeIf { it.isNotBlank() && File(it).isFile }
  }

  fun placeOf(id: Long): Place? =
    prefs.getString("place:$id", null)?.let { runCatching { Place.valueOf(it) }.getOrNull() }

  fun customLabelOf(id: Long): String? =
    prefs.getString("custom_label:$id", null)?.takeIf { it.isNotBlank() }

  /** Content or FileProvider URI for opening/sharing the asset. */
  fun uriFor(a: MobileAsset): Uri? {
    if (hasValidSavedMeta(a)) {
      prefs.getString("uri:${a.id}", null)?.let { raw ->
        val u = Uri.parse(raw)
        return if (verifyUri(u) == VerifyOutcome.Missing) null else u
      }
      val f = prefs.getString("file:${a.id}", null)?.let(::File)
      if (f != null && f.isFile) return uriForFile(f)
    }
    val local = File(a.path).takeIf { it.isFile } ?: return null
    return uriForFile(local)
  }

  fun uriForFile(path: String): Uri? =
    path.takeIf { it.isNotBlank() }?.let(::File)?.let(::uriForFile)

  private fun uriForFile(f: File): Uri? {
    if (!f.isFile || !::app.isInitialized) return null
    return runCatching { FileProvider.getUriForFile(app, "${app.packageName}.files", f) }.getOrNull()
  }

  fun mimeOf(name: String, kind: String): String {
    val ext = name.substringAfterLast('.', "").lowercase()
    if (ext.isEmpty()) return fallbackMimeForKind(kind)
    return explicitMimeForExt(ext)
      ?: runCatching { MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) }.getOrNull()
      ?: fallbackMimeForKind(kind)
  }

  internal fun mediaStoreMimeOf(name: String, kind: String): String {
    val resolved = mimeOf(name, kind)
    if (!resolved.endsWith("/*")) return resolved
    return when (kind) {
      "audio" -> "audio/mpeg"
      "image" -> "image/jpeg"
      "video" -> "video/mp4"
      else -> "application/octet-stream"
    }
  }

  private fun explicitMimeForExt(ext: String): String? = when (ext) {
    "mp4", "m4v" -> "video/mp4"
    "mkv" -> "video/x-matroska"
    "webm" -> "video/webm"
    "mov" -> "video/quicktime"
    "flv" -> "video/x-flv"
    "ts" -> "video/mp2t"
    "m4a", "aac" -> "audio/mp4"
    "mp3" -> "audio/mpeg"
    "opus", "ogg", "oga" -> "audio/ogg"
    "flac" -> "audio/flac"
    "wav" -> "audio/wav"
    "jpg", "jpeg" -> "image/jpeg"
    "png" -> "image/png"
    "webp" -> "image/webp"
    "heic" -> "image/heic"
    "avif" -> "image/avif"
    else -> null
  }

  internal fun safeMediaDisplayName(rawName: String): String {
    val cleaned = buildString(rawName.length) {
      for (ch in rawName) {
        append(
          when {
            ch in "/\\:*?\"<>|" || ch.code < 32 -> '_'
            else -> ch
          },
        )
      }
    }.trim { it == '.' || it.isWhitespace() }
    return cleaned.ifEmpty { "download" }
  }

  internal fun treeFolderLabel(docId: String): String =
    docId.substringAfter(':', docId).trim('/').ifEmpty { "Custom folder" }

  internal fun fallbackMimeForKind(kind: String): String = when (kind) {
    "audio" -> "audio/*"
    "image" -> "image/*"
    "video" -> "video/*"
    else -> "application/octet-stream"
  }

  fun saved(id: Long): Boolean = prefs.contains("uri:$id") || prefs.contains("file:$id")

  fun savedForAsset(a: MobileAsset): Boolean = hasValidSavedMeta(a)

  internal fun assetSignature(createdAt: Long, path: String): String = "$createdAt:$path"

  internal fun shouldReuseSavedMeta(
    storedSig: String?,
    currentSig: String,
    ageMs: Long,
  ): Boolean {
    if (storedSig != null) return storedSig == currentSig
    // Pre-sig prefs entry: never skip a fresh download if SQLite IDs restarted after an empty table rebuild.
    return ageMs >= ORPHAN_GRACE_MS
  }

  private fun hasValidSavedMeta(a: MobileAsset, nowMs: Long = System.currentTimeMillis()): Boolean {
    if (!saved(a.id)) return false
    val currentSig = assetSignature(a.createdAt, a.path)
    val storedSig = prefs.getString("sig:${a.id}", null)
    val ageMs = (nowMs - a.createdAt).coerceAtLeast(0L)
    return shouldReuseSavedMeta(storedSig = storedSig, currentSig = currentSig, ageMs = ageMs)
  }

  suspend fun save(core: MobileCore, id: Long, jobThumb: String?, remoteKey: String? = null) = withContext(Dispatchers.IO) {
    activeAssetIds.add(id)
    _activeExports.update { it + 1 }
    try {
      lock.withLock {
        val a = runCatching { core.asset(id) }.getOrNull() ?: return@withLock
        val src = File(a.path)
        if (saved(id)) {
          if (!hasValidSavedMeta(a)) {
            clearLocalMeta(id)
          } else {
            val rawUri = prefs.getString("uri:$id", null)
            val rawFile = prefs.getString("file:$id", null)
            val uriOutcome = rawUri?.let { verifyUri(Uri.parse(it)) }
            val fileObj = rawFile?.let(::File)
            val action = decideCatchUpAction(
              wasSaved = true,
              uriOutcome = uriOutcome,
              hasFile = fileObj != null,
              fileExists = fileObj?.isFile == true,
              fileStorageMounted = fileObj?.let(::isPathVolumeMounted) ?: true,
            )
            // Never re-export an already-exported asset when the Gallery/SAF copy was deleted by the user.
            if (src.isFile && action != CatchUpAction.KeepInternal) {
              src.delete()
            }
            return@withLock
          }
        }
        if (!src.isFile) return@withLock
        makeThumb(a, src)
        val place = placeFor(a.kind)
        try {
          val outcome = exportFile(src, src.name, a.title, a.kind, place)
          if (outcome == null) {
            LibreGetRuntime.postNotice("Save to library failed", "Could not export ${a.title} to device storage.")
            return@withLock
          }
          val readable = outcome.filePath != null || (outcome.uri != null && verifyUri(outcome.uri) != VerifyOutcome.Missing)
          if (!readable) {
            // Keep internal source intact and avoid recording an unverified URI so pruneIfMissing does not delete the asset.
            Log.w(TAG, "Exported URI missing right after save for $id; keeping internal file")
            LibreGetRuntime.postNotice("Save to library delayed", "${a.title} kept in app library folder.")
            return@withLock
          }
          prefs.edit(commit = true) {
            if (outcome.uri != null) putString("uri:$id", outcome.uri.toString())
            if (outcome.filePath != null) putString("file:$id", outcome.filePath)
            if (outcome.customLabel != null) putString("custom_label:$id", outcome.customLabel)
            putString("place:$id", place.name)
            putString("sig:$id", assetSignature(a.createdAt, a.path))
            if (remoteKey != null) {
              val remoteVal = outcome.uri?.toString() ?: outcome.filePath?.let { Uri.fromFile(File(it)).toString() }
              if (remoteVal != null) putString(remoteKey, remoteVal)
            }
          }
          src.delete()
          Log.i(TAG, "Saved to ${outcome.customLabel ?: place}: ${a.title}")
        } catch (e: Exception) {
          Log.e(TAG, "Failed exporting ${a.path}", e)
          LibreGetRuntime.postNotice("Save to device failed", e.message ?: "Failed saving ${a.title} to device storage.")
        }
      }
    } finally {
      activeAssetIds.remove(id)
      _activeExports.update { (it - 1).coerceAtLeast(0) }
    }
  }

  suspend fun saveRemote(p: uniffi.libreget_mobile.SaveProgress) = withContext(Dispatchers.IO) {
    _activeExports.update { it + 1 }
    try {
      lock.withLock {
        val key = "remote:${p.device}:${p.assetId}"
        if (prefs.contains(key)) return@withLock
        val src = File(p.path)
        if (!src.isFile) return@withLock
        val name = src.name.substringAfter('-', src.name)
        val mime = mimeOf(name, "")
        val kind = when {
          mime.startsWith("audio/") -> "audio"
          mime.startsWith("image/") -> "image"
          mime.startsWith("video/") -> "video"
          else -> "file"
        }
        val place = placeFor(kind)
        try {
          val outcome = exportFile(src, name, name.substringBeforeLast('.'), kind, place) ?: return@withLock
          val remoteVal = outcome.uri?.toString() ?: outcome.filePath?.let { Uri.fromFile(File(it)).toString() }
          if (remoteVal != null) prefs.edit(commit = true) { putString(key, remoteVal) }
          val readable = outcome.filePath != null || (outcome.uri != null && verifyUri(outcome.uri) != VerifyOutcome.Missing)
          if (readable) {
            src.delete()
          }
          Log.i(TAG, "Saved remote asset to ${outcome.customLabel ?: place}: $name")
        } catch (e: Exception) {
          Log.e(TAG, "Failed exporting remote asset ${p.path}", e)
          LibreGetRuntime.postNotice("Save from computer failed", e.message ?: "Failed saving $name.")
        }
      }
    } finally {
      _activeExports.update { (it - 1).coerceAtLeast(0) }
    }
  }

  fun remoteSaved(device: String, assetId: Long): Uri? =
    prefs.getString("remote:$device:$assetId", null)?.let(Uri::parse)

  fun delete(id: Long) {
    prefs.getString("uri:$id", null)?.let { raw ->
      val u = Uri.parse(raw)
      runCatching {
        if (DocumentsContract.isDocumentUri(app, u)) {
          DocumentsContract.deleteDocument(app.contentResolver, u)
        } else {
          app.contentResolver.delete(u, null, null)
        }
      }.onFailure { Log.w(TAG, "Failed deleting exported document", it) }
    }
    prefs.getString("file:$id", null)?.let { File(it).delete() }
    clearLocalMeta(id)
  }

  private fun clearLocalMeta(id: Long) {
    File(thumbs, "$id.jpg").delete()
    prefs.edit(commit = true) {
      remove("uri:$id")
      remove("file:$id")
      remove("place:$id")
      remove("custom_label:$id")
      remove("sig:$id")
    }
  }

  suspend fun catchUp(core: MobileCore): Int = withContext(Dispatchers.IO) {
    var exported = 0
    var offset = 0
    val batchSize = 200
    while (true) {
      val page = runCatching {
        core.library(LibraryQuery(kind = null, search = null, limit = batchSize.toUInt(), offset = offset.toUInt()))
      }.getOrNull() ?: break
      if (page.items.isEmpty()) break
      for (a in page.items) {
        val f = File(a.path)
        if (!f.isFile) continue
        if (saved(a.id) && !hasValidSavedMeta(a)) {
          clearLocalMeta(a.id)
        }
        if (saved(a.id)) {
          val rawUri = prefs.getString("uri:${a.id}", null)
          val rawFile = prefs.getString("file:${a.id}", null)
          val uriOutcome = rawUri?.let { verifyUri(Uri.parse(it)) }
          val fileObj = rawFile?.let(::File)
          when (
            decideCatchUpAction(
              wasSaved = true,
              uriOutcome = uriOutcome,
              hasFile = fileObj != null,
              fileExists = fileObj?.isFile == true,
              fileStorageMounted = fileObj?.let(::isPathVolumeMounted) ?: true,
            )
          ) {
            CatchUpAction.DeleteInternalOnly, CatchUpAction.DeleteInternalAndPrune -> f.delete()
            CatchUpAction.KeepInternal, CatchUpAction.Export -> Unit
          }
        } else {
          val existingUri = findInMediaStore(f.name, a.title, a.kind)
          if (existingUri != null && verifyUri(existingUri) == VerifyOutcome.Present) {
            prefs.edit(commit = true) {
              putString("uri:${a.id}", existingUri.toString())
              putString("place:${a.id}", placeFor(a.kind).name)
              putString("sig:${a.id}", assetSignature(a.createdAt, a.path))
            }
            f.delete()
          } else {
            save(core, a.id, a.thumb)
            if (savedForAsset(a)) exported++
          }
        }
      }
      if (page.items.size < batchSize) break
      offset += page.items.size
    }
    exported
  }

  /** Resolves an exported MediaStore item by display name or title when DB/local cache was lost. */
  fun findInMediaStore(fileName: String?, title: String?, kind: String): Uri? {
    if (Build.VERSION.SDK_INT < 29 || !::app.isInitialized) return null
    val safeName = fileName?.takeIf { it.isNotBlank() }?.let(::safeMediaDisplayName)
    val cleanTitle = title?.trim()?.takeIf { it.isNotBlank() }
    if (safeName == null && cleanTitle == null) return null
    val collections = when (kind) {
      "audio" -> listOf(MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY))
      "image" -> listOf(MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY))
      "video" -> listOf(MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY))
      else -> listOf(
        MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY),
        MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY),
        MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY),
        MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY),
      )
    }
    val projection = arrayOf(
      MediaStore.MediaColumns._ID,
      MediaStore.MediaColumns.DISPLAY_NAME,
      MediaStore.MediaColumns.TITLE,
      MediaStore.MediaColumns.RELATIVE_PATH,
    )
    for (col in collections) {
      val hit = runCatching {
        app.contentResolver.query(
          col,
          projection,
          "${MediaStore.MediaColumns.RELATIVE_PATH} LIKE ?",
          arrayOf("%LibreGet%"),
          "${MediaStore.MediaColumns.DATE_ADDED} DESC",
        )?.use { c ->
          val idIdx = c.getColumnIndexOrThrow(MediaStore.MediaColumns._ID)
          val nameIdx = c.getColumnIndex(MediaStore.MediaColumns.DISPLAY_NAME)
          val titleIdx = c.getColumnIndex(MediaStore.MediaColumns.TITLE)
          while (c.moveToNext()) {
            val rowName = if (nameIdx >= 0) c.getString(nameIdx) else null
            val rowTitle = if (titleIdx >= 0) c.getString(titleIdx) else null
            if ((safeName != null && rowName == safeName) || (cleanTitle != null && rowTitle == cleanTitle)) {
              return@use Uri.withAppendedPath(col, c.getLong(idIdx).toString())
            }
          }
          null
        }
      }.getOrNull()
      if (hit != null) return hit
    }
    return null
  }

  internal fun classifyAssetVerification(
    hasUri: Boolean,
    uriCheck: VerifyOutcome?,
    hasFile: Boolean,
    fileExists: Boolean,
    fileStorageMounted: Boolean,
    legacyPathExists: Boolean,
    ageMs: Long,
  ): VerifyOutcome {
    if (hasUri) return uriCheck ?: VerifyOutcome.Unreadable
    if (hasFile) {
      if (fileExists) return VerifyOutcome.Present
      return if (fileStorageMounted) VerifyOutcome.Missing else VerifyOutcome.Unreadable
    }
    if (legacyPathExists) return VerifyOutcome.Present
    return if (ageMs >= ORPHAN_GRACE_MS) VerifyOutcome.Missing else VerifyOutcome.Unreadable
  }

  internal enum class CatchUpAction {
    DeleteInternalOnly,
    DeleteInternalAndPrune,
    KeepInternal,
    Export,
  }

  internal fun decideCatchUpAction(
    wasSaved: Boolean,
    uriOutcome: VerifyOutcome?,
    hasFile: Boolean,
    fileExists: Boolean,
    fileStorageMounted: Boolean,
  ): CatchUpAction {
    if (!wasSaved) return CatchUpAction.Export
    if (uriOutcome == VerifyOutcome.Present || fileExists) return CatchUpAction.DeleteInternalOnly
    if (uriOutcome == VerifyOutcome.Missing) return CatchUpAction.DeleteInternalAndPrune
    if (uriOutcome == VerifyOutcome.Unreadable) return CatchUpAction.KeepInternal
    if (hasFile) {
      return if (fileStorageMounted) CatchUpAction.DeleteInternalAndPrune else CatchUpAction.KeepInternal
    }
    return CatchUpAction.DeleteInternalAndPrune
  }

  internal fun classifyMediaStoreCursor(
    hasCursor: Boolean,
    hasRow: Boolean,
    isTrashed: Boolean,
  ): VerifyOutcome? {
    // Null cursor indicates a provider query glitch/timeout; defer to openAssetFileDescriptor instead of pruning.
    if (!hasCursor) return null
    return if (!hasRow || isTrashed) VerifyOutcome.Missing else null
  }

  private fun verifyUri(uri: Uri): VerifyOutcome {
    val resolver = app.contentResolver
    if ("content".equals(uri.scheme, ignoreCase = true) && MediaStore.AUTHORITY == uri.authority) {
      val projection = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
        arrayOf(MediaStore.MediaColumns._ID, MediaStore.MediaColumns.IS_TRASHED)
      } else {
        arrayOf(MediaStore.MediaColumns._ID)
      }
      val rowOutcome: VerifyOutcome? = try {
        val cursor = resolver.query(uri, projection, null, null, null)
        cursor?.use { c ->
          val hasRow = c.moveToFirst()
          val trashed = if (hasRow && Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val trashIdx = c.getColumnIndex(MediaStore.MediaColumns.IS_TRASHED)
            trashIdx >= 0 && c.getInt(trashIdx) == 1
          } else {
            false
          }
          classifyMediaStoreCursor(hasCursor = true, hasRow = hasRow, isTrashed = trashed)
        } ?: classifyMediaStoreCursor(hasCursor = false, hasRow = false, isTrashed = false)
      } catch (_: SecurityException) {
        return VerifyOutcome.Unreadable
      } catch (_: Exception) {
        null
      }
      if (rowOutcome == VerifyOutcome.Missing) return VerifyOutcome.Missing
    }
    return try {
      val afd = resolver.openAssetFileDescriptor(uri, "r") ?: return VerifyOutcome.Missing
      afd.use { VerifyOutcome.Present }
    } catch (_: FileNotFoundException) {
      VerifyOutcome.Missing
    } catch (_: SecurityException) {
      VerifyOutcome.Unreadable
    } catch (e: Exception) {
      Log.w(TAG, "Unable to verify asset URI $uri", e)
      VerifyOutcome.Unreadable
    }
  }

  private fun isPathVolumeMounted(f: File): Boolean = try {
    if (f.path.startsWith(app.filesDir.path)) true
    else {
      val state = Environment.getExternalStorageState(f)
      state == Environment.MEDIA_MOUNTED || state == Environment.MEDIA_MOUNTED_READ_ONLY
    }
  } catch (_: IllegalArgumentException) {
    true
  }

  private fun checkAssetOutcome(a: MobileAsset, nowMs: Long = System.currentTimeMillis()): VerifyOutcome {
    val validMeta = hasValidSavedMeta(a, nowMs)
    val rawUri = if (validMeta) prefs.getString("uri:${a.id}", null) else null
    val rawFile = if (validMeta) prefs.getString("file:${a.id}", null) else null
    val legacyExists = a.path.isNotBlank() && File(a.path).isFile
    val uriOutcome = rawUri?.let { verifyUri(Uri.parse(it)) }
    val fileObj = rawFile?.let(::File)
    return classifyAssetVerification(
      hasUri = rawUri != null,
      uriCheck = uriOutcome,
      hasFile = fileObj != null,
      fileExists = fileObj?.isFile == true,
      fileStorageMounted = fileObj?.let(::isPathVolumeMounted) ?: true,
      legacyPathExists = legacyExists,
      ageMs = (nowMs - a.createdAt).coerceAtLeast(0L),
    )
  }

  suspend fun pruneIfMissing(core: MobileCore, asset: MobileAsset): Boolean = withContext(Dispatchers.IO) {
    if (!::app.isInitialized || !::prefs.isInitialized || isExportingAsset(asset.id)) return@withContext false
    if (!hasValidSavedMeta(asset) && asset.path.isNotBlank() && File(asset.path).isFile) {
      save(core, asset.id, asset.thumb)
      return@withContext false
    }
    if (checkAssetOutcome(asset) != VerifyOutcome.Missing) return@withContext false
    lock.withLock {
      if (isExportingAsset(asset.id)) return@withContext false
      if (!hasValidSavedMeta(asset) && asset.path.isNotBlank() && File(asset.path).isFile) return@withContext false
      if (checkAssetOutcome(asset) != VerifyOutcome.Missing) return@withContext false
      clearLocalMeta(asset.id)
      runCatching { core.deleteAsset(asset.id, true) }
        .onFailure { Log.w(TAG, "Failed pruning missing asset ${asset.id}", it) }
        .isSuccess
    }
  }

  suspend fun verifyPage(core: MobileCore, items: List<MobileAsset>): Int = withContext(Dispatchers.IO) {
    if (!::app.isInitialized || !::prefs.isInitialized || items.isEmpty()) return@withContext 0
    var pruned = 0
    for (asset in items) {
      if (pruneIfMissing(core, asset)) pruned++
    }
    pruned
  }

  suspend fun verifyAll(core: MobileCore): Int = withContext(Dispatchers.IO) {
    if (!::app.isInitialized || !::prefs.isInitialized) return@withContext 0
    var prunedTotal = 0
    var offset = 0
    val batchSize = 200
    while (true) {
      val page = runCatching {
        core.library(LibraryQuery(kind = null, search = null, limit = batchSize.toUInt(), offset = offset.toUInt()))
      }.getOrNull() ?: break
      if (page.items.isEmpty()) break
      var prunedInBatch = 0
      for (asset in page.items) {
        if (pruneIfMissing(core, asset)) prunedInBatch++
      }
      prunedTotal += prunedInBatch
      if (page.items.size < batchSize) break
      offset += page.items.size - prunedInBatch
    }
    prunedTotal
  }

  private data class ExportOutcome(val uri: Uri?, val filePath: String?, val customLabel: String?)

  private fun exportFile(src: File, displayName: String, title: String, kind: String, place: Place): ExportOutcome? {
    val safeName = safeMediaDisplayName(displayName)
    customFolderUri()?.let { tree ->
      val label = customFolderLabel()
      val safUri = runCatching { insertSaf(src, safeName, kind, tree) }
        .onFailure {
          Log.w(TAG, "SAF export failed, falling back to default storage", it)
          LibreGetRuntime.postNotice(
            "Custom folder unavailable",
            "Could not write to ${label ?: "custom folder"}. Saved $title to default media folder.",
          )
        }
        .getOrNull()
      if (safUri != null) return ExportOutcome(uri = safUri, filePath = null, customLabel = label)
    }
    if (Build.VERSION.SDK_INT >= 29) {
      val uri = insertMediaStore(src, safeName, title, kind, place) ?: return null
      return ExportOutcome(uri = uri, filePath = null, customLabel = null)
    }
    val dst = writeLegacyFile(src, safeName, place)
    return ExportOutcome(uri = null, filePath = dst.path, customLabel = null)
  }

  private fun insertSaf(src: File, displayName: String, kind: String, treeUri: Uri): Uri? {
    val resolver = app.contentResolver
    val parentDoc = DocumentsContract.buildDocumentUriUsingTree(treeUri, DocumentsContract.getTreeDocumentId(treeUri))
    val mime = mediaStoreMimeOf(displayName, kind)
    val docUri = DocumentsContract.createDocument(resolver, parentDoc, mime, displayName) ?: return null
    try {
      resolver.openOutputStream(docUri)?.use { out ->
        src.inputStream().use { it.copyTo(out, 1 shl 16) }
      } ?: error("Cannot open $docUri")
      return docUri
    } catch (e: Exception) {
      runCatching { DocumentsContract.deleteDocument(resolver, docUri) }
      throw e
    }
  }

  @RequiresApi(29)
  private fun insertMediaStore(src: File, displayName: String, title: String, kind: String, place: Place): Uri? {
    val resolver = app.contentResolver
    val collection = when (place) {
      Place.Movies -> MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
      Place.Pictures -> MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
      Place.Music -> MediaStore.Audio.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
      Place.Downloads -> MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    }
    val rel = envDir(place) + "/LibreGet"
    val values = ContentValues().apply {
      put(MediaStore.MediaColumns.DISPLAY_NAME, displayName)
      put(MediaStore.MediaColumns.MIME_TYPE, mediaStoreMimeOf(displayName, kind))
      put(MediaStore.MediaColumns.RELATIVE_PATH, rel)
      put(MediaStore.MediaColumns.TITLE, title)
      put(MediaStore.MediaColumns.IS_PENDING, 1)
    }
    val uri = resolver.insert(collection, values) ?: return null
    try {
      resolver.openOutputStream(uri)?.use { out -> src.inputStream().use { it.copyTo(out, 1 shl 16) } }
        ?: error("Cannot open $uri")
      resolver.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
      return uri
    } catch (e: Exception) {
      resolver.delete(uri, null, null)
      throw e
    }
  }

  @Suppress("DEPRECATION")
  private fun writeLegacyFile(src: File, displayName: String, place: Place): File {
    val env = envDir(place)
    val hasLegacyWrite = ContextCompat.checkSelfPermission(app, Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
    val dir = if (hasLegacyWrite) {
      File(Environment.getExternalStoragePublicDirectory(env), "LibreGet").apply { mkdirs() }
    } else {
      File(app.getExternalFilesDir(env), "LibreGet").apply { mkdirs() }
    }
    val dst = unique(dir, displayName)
    if (!src.renameTo(dst)) {
      src.copyTo(dst)
      src.delete()
    }
    if (hasLegacyWrite) {
      MediaScannerConnection.scanFile(app, arrayOf(dst.absolutePath), null, null)
    }
    return dst
  }

  internal fun placeFor(kind: String): Place = when (kind) {
    "audio" -> Place.Music
    "image" -> Place.Pictures
    "video" -> Place.Movies
    else -> Place.Downloads
  }

  private fun envDir(place: Place): String = when (place) {
    Place.Music -> Environment.DIRECTORY_MUSIC
    Place.Pictures -> Environment.DIRECTORY_PICTURES
    Place.Movies -> Environment.DIRECTORY_MOVIES
    Place.Downloads -> Environment.DIRECTORY_DOWNLOADS
  }

  private fun unique(dir: File, name: String): File {
    var f = File(dir, name)
    var n = 1
    while (f.exists()) {
      f = File(dir, "${name.substringBeforeLast('.')} ($n).${name.substringAfterLast('.', "")}".removeSuffix("."))
      n++
    }
    return f
  }

  private fun makeThumb(a: MobileAsset, src: File) {
    val out = File(thumbs, "${a.id}.jpg")
    if (out.isFile) return
    val bmp: Bitmap? = try {
      when (a.kind) {
        "video" -> MediaMetadataRetriever().run {
          try {
            setDataSource(src.path)
            val at = a.duration?.let { (it * 1_000_000 * 0.25).toLong().coerceIn(0, 15_000_000) } ?: 3_000_000
            if (Build.VERSION.SDK_INT >= 27) getScaledFrameAtTime(at, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, 640, 640) else getFrameAtTime(at)
          } finally { release() }
        }
        "image" -> {
          val o = BitmapFactory.Options().apply { inJustDecodeBounds = true }
          BitmapFactory.decodeFile(src.path, o)
          val s = max(1, max(o.outWidth, o.outHeight) / 640)
          BitmapFactory.decodeFile(src.path, BitmapFactory.Options().apply { inSampleSize = Integer.highestOneBit(s) })
        }
        else -> null
      }
    } catch (e: Exception) {
      Log.w(TAG, "Failed generating thumbnail for ${src.name}", e)
      null
    }
    bmp?.let { b -> out.outputStream().use { b.compress(Bitmap.CompressFormat.JPEG, 82, it) } }
  }
}
