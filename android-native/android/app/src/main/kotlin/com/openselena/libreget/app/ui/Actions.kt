package com.openselena.libreget.app.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.util.Log
import android.widget.Toast
import androidx.compose.runtime.staticCompositionLocalOf
import com.openselena.libreget.app.BuildConfig
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.LibreGetRuntime
import com.openselena.libreget.app.core.RemoteRuntime
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.libreget_mobile.MobileException
import uniffi.libreget_mobile.SendOptions
import com.openselena.libreget.app.core.MediaSaver
import com.openselena.libreget.app.model.DownloadItem
import com.openselena.libreget.app.model.Where
import com.openselena.libreget.app.ui.downloads.FmtChoice
import com.openselena.libreget.app.ui.downloads.platOf
import uniffi.libreget_mobile.AddOptions
import com.openselena.libreget.app.model.JobState
import uniffi.libreget_mobile.MobileAction

// 页面上的按钮要做的事。页面只管画，点了以后调这里（CompositionLocal 往下传，不用一层层传回调）。
// 演示数据（libregetDemo）时是什么都不做的那一份，截图时点了不会变。

/** 对一个任务的操作（和核心的 MobileAction 对应；电脑上的任务等远程控制接上以后走 JobAction） */
enum class JobOp { Pause, Resume, Cancel, Remove, Retry, Now, PickGo, Stop }

interface JobActions {
  fun act(item: DownloadItem, op: JobOp) {}
  fun pickVariant(item: DownloadItem, index: Int) {}
  fun chooseEntries(item: DownloadItem, ids: List<String>) {}
  fun copyLink(item: DownloadItem) {}
  /** 出错状态行右边的按钮（重试、打开设置、在电脑上下、复制错误信息） */
  fun failAction(item: DownloadItem) {}
  /** 长按菜单「在电脑上下 / 在手机上下」 */
  fun moveTo(item: DownloadItem) {}
}

object NoJobActions : JobActions

val LocalJobActions = staticCompositionLocalOf<JobActions> { NoJobActions }

/**
 下载页的按钮：这台手机上的任务交给本机核心，电脑上的交给 RemoteHub（REMOTE.md 第 6、7 节）。
 等电脑上线的（pendingId）：取消 = 从队列里去掉，「在手机上下」= moveToPhone。
 */
class AppJobActions(
  private val context: Context,
  private val scope: CoroutineScope,
  private val onOpenSettings: () -> Unit,
  private val onOpenComputers: () -> Unit,
  /** 发到哪台电脑（没配对时是空的） */
  private val computer: () -> String?,
) : JobActions {
  private fun core(op: JobOp) = when (op) {
    JobOp.Pause -> MobileAction.PAUSE
    JobOp.Resume -> MobileAction.RESUME
    JobOp.Cancel -> MobileAction.CANCEL
    JobOp.Remove -> MobileAction.REMOVE
    JobOp.Retry -> MobileAction.RETRY
    JobOp.Now -> MobileAction.NOW
    JobOp.PickGo -> MobileAction.PICK_GO
    JobOp.Stop -> MobileAction.STOP
  }

  private fun remote(block: suspend (hub: uniffi.libreget_mobile.RemoteHub) -> Unit) {
    val hub = RemoteRuntime.hub ?: return
    scope.launch {
      try { block(hub) } catch (e: Exception) { Log.w("LibreGet", "遥控电脑失败", e) }
    }
  }

  override fun act(item: DownloadItem, op: JobOp) {
    val pid = item.pendingId
    if (pid != null) {
      if (op == JobOp.Cancel || op == JobOp.Remove) RemoteRuntime.hub?.removePending(pid.toULong())
      else if (op == JobOp.Retry) RemoteRuntime.hub?.retryPending(pid.toULong())
      return
    }
    val dev = item.device
    if (item.where == Where.Computer && dev != null) remote { it.remoteAction(dev, item.job.id.toULong(), core(op)) }
    else LibreGetRuntime.act(item.job.id.toULong(), core(op))
  }

  override fun pickVariant(item: DownloadItem, index: Int) {
    val dev = item.device
    if (item.where == Where.Computer && dev != null) remote { it.remoteSetVariant(dev, item.job.id.toULong(), index.toUInt()) }
    else LibreGetRuntime.setVariant(item.job.id.toULong(), index)
  }

  override fun chooseEntries(item: DownloadItem, ids: List<String>) {
    val dev = item.device
    if (item.where == Where.Computer && dev != null) remote { it.remoteChooseEntries(dev, item.job.id.toULong(), ids) }
    else LibreGetRuntime.chooseEntries(item.job.id.toULong(), ids)
  }

  override fun copyLink(item: DownloadItem) = copy(context, item.job.url)

  override fun failAction(item: DownloadItem) {
    val f = item.job.fail ?: return act(item, JobOp.Retry)
    when (f.code.action) {
      // 要登录、要验证：手机上没有登录状态，交给电脑下（没配对就去配一台）
      com.openselena.libreget.app.model.FailAction.Login, com.openselena.libreget.app.model.FailAction.Verify -> {
        if (item.where == Where.Phone && computer() != null) {
          moveTo(item)
        } else if (
          !LibreGetRuntime.requestLogin(
            item.job.url,
            verify = f.code.action == com.openselena.libreget.app.model.FailAction.Verify,
            retryWaiting = true,
          )
        ) {
          if (BuildConfig.ENABLE_REMOTE_PAIRING) onOpenComputers() else onOpenSettings()
        }
      }
      com.openselena.libreget.app.model.FailAction.Repair, com.openselena.libreget.app.model.FailAction.ChangeDir -> onOpenSettings()
      com.openselena.libreget.app.model.FailAction.CopyError -> copy(context, f.raw.ifEmpty { f.message })
      com.openselena.libreget.app.model.FailAction.None -> {}
      else -> act(item, JobOp.Retry)
    }
  }

  /** Move download between phone and paired computer without blocking main thread. */
  override fun moveTo(item: DownloadItem) {
    val j = item.job
    val pid = item.pendingId
    if (pid != null) {
      remote { it.moveToPhone(listOf(pid.toULong())) }
      return
    }
    if (item.where == Where.Phone) {
      val dev = computer() ?: return onOpenComputers()
      remote { hub ->
        hub.send(dev, SendOptions(url = j.url, quality = null, format = null, audioOnly = j.audio, preset = null, title = if (j.untitled) null else j.title))
        LibreGetRuntime.act(j.id.toULong(), if (j.state == JobState.Failed) MobileAction.REMOVE else MobileAction.CANCEL)
      }
    } else {
      val dev = item.device ?: return
      scope.launch {
        try {
          LibreGetRuntime.addAsync(AddOptions(url = j.url, quality = null, format = null, audioOnly = j.audio, pageUrl = null, pageTitle = null))
          remote { it.remoteAction(dev, j.id.toULong(), if (j.state == JobState.Failed) MobileAction.REMOVE else MobileAction.CANCEL) }
        } catch (e: MobileException.Failed) {
          Log.w("LibreGet", "Move to phone failed", e)
          LibreGetRuntime.postNotice("Couldn't move to phone", e.detail.message)
        } catch (e: Exception) {
          Log.w("LibreGet", "Move to phone failed", e)
          LibreGetRuntime.postNotice("Couldn't move to phone", e.message ?: "Failed adding download on phone")
        }
      }
    }
  }
}

fun copy(context: Context, text: String) {
  val cm = context.getSystemService(ClipboardManager::class.java)
  cm.setPrimaryClip(ClipData.newPlainText("LibreGet", text))
}

/**
 输入卡选的格式 → 加任务的参数。只对网页链接（yt-dlp 的网站）带清晰度和格式：直链、M3U8 套格式要转码，手机上没有 ffmpeg 会失败。
 isPage：读取信息说是网页（kind = page）；读取失败时按认不认得这个网站猜。
 */
fun addOptions(url: String, fmt: FmtChoice, isPage: Boolean?, pageTitle: String? = null): AddOptions {
  // Default to allowing quality/format when pre-probe is skipped; MobileCore::add strips them for direct/HLS links via detect().
  val page = isPage ?: true
  val audio = fmt == FmtChoice.Mp3 || fmt == FmtChoice.Aac || fmt == FmtChoice.Flac
  val (quality, format) = when (fmt) {
    FmtChoice.Best -> "最高可用" to "MP4"
    FmtChoice.P1080 -> "1080p" to "MP4"
    FmtChoice.P720 -> "720p" to "MP4"
    FmtChoice.Mp3 -> null to "MP3"
    FmtChoice.Aac -> null to "AAC"
    FmtChoice.Flac -> null to "FLAC"
    FmtChoice.Webm -> "最高可用" to "WEBM"
    FmtChoice.Mkv -> "最高可用" to "MKV"
    FmtChoice.Keep -> "最高可用" to "保持原格式"
  }
  return AddOptions(
    url = url,
    quality = if (page) quality else null,
    format = if (page || audio) format else null,
    audioOnly = audio,
    pageUrl = null,
    pageTitle = pageTitle,
  )
}

/** Open or share saved media with fallback recovery and user-visible error feedback. */
object AssetOps {
  private suspend fun toast(context: Context, text: String) {
    withContext(Dispatchers.Main) {
      Toast.makeText(context, text, Toast.LENGTH_SHORT).show()
    }
  }

  private fun buildIntent(action: String, uri: Uri, mime: String, title: String): Intent =
    Intent(action).apply {
      if (action == Intent.ACTION_SEND) {
        type = mime
        putExtra(Intent.EXTRA_STREAM, uri)
        putExtra(Intent.EXTRA_TITLE, title)
      } else {
        setDataAndType(uri, mime)
      }
      addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    }

  private suspend fun intentFor(
    context: Context,
    id: Long,
    action: String,
    fallbackPath: String? = null,
    fallbackTitle: String? = null,
    fallbackKind: String = "video",
    fallbackFileName: String? = null,
  ): Intent? {
    val a = LibreGetRuntime.asset(id)
    if (a != null) {
      var uri = MediaSaver.uriFor(a)
      if (uri == null && LibreGetRuntime.exportAssetNow(id)) {
        LibreGetRuntime.asset(id)?.let { updated -> uri = MediaSaver.uriFor(updated) }
      }
      if (uri != null) {
        val mime = MediaSaver.mediaStoreMimeOf(a.path, a.kind)
        return buildIntent(action, uri!!, mime, a.title)
      }
    }
    val localPath = fallbackPath?.takeIf { it.isNotBlank() } ?: a?.path?.takeIf { it.isNotBlank() }
    val localUri = localPath?.let { raw ->
      if (raw.startsWith("content://", ignoreCase = true)) Uri.parse(raw) else MediaSaver.uriForFile(raw)
    }
    if (localPath != null && localUri != null) {
      val kind = a?.kind ?: fallbackKind
      val mime = MediaSaver.mediaStoreMimeOf(localPath, kind)
      return buildIntent(action, localUri, mime, a?.title ?: fallbackTitle ?: java.io.File(localPath).nameWithoutExtension)
    }
    val name = fallbackFileName?.takeIf { it.isNotBlank() } ?: localPath?.let { java.io.File(it).name }
    val kind = a?.kind ?: fallbackKind
    val title = a?.title ?: fallbackTitle
    val exported = MediaSaver.findInMediaStore(name, title, kind)
    if (exported != null) {
      val mime = MediaSaver.mediaStoreMimeOf(name.orEmpty(), kind)
      return buildIntent(action, exported, mime, title ?: "Media")
    }
    return null
  }

  private fun intentForSavedRemote(a: com.openselena.libreget.app.model.Asset, action: String): Intent? {
    val dev = a.device ?: return null
    val raw = MediaSaver.remoteSaved(dev, a.id) ?: return null
    val uri = if (raw.scheme == "file") raw.path?.let(MediaSaver::uriForFile) ?: return null else raw
    val mime = MediaSaver.mediaStoreMimeOf(a.fileName.ifEmpty { raw.lastPathSegment.orEmpty() }, a.kind)
    return buildIntent(action, uri, mime, a.title)
  }

  private suspend fun launch(context: Context, i: Intent?, chooserTitle: String?, failLabel: String) {
    if (i == null) {
      toast(context, context.getString(R.string.asset_missing_toast))
      return
    }
    withContext(Dispatchers.Main) {
      runCatching {
        context.startActivity(Intent.createChooser(i, chooserTitle).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      }.onFailure {
        Log.w("LibreGet", failLabel, it)
        Toast.makeText(context, context.getString(R.string.asset_open_failed_toast), Toast.LENGTH_SHORT).show()
      }
    }
  }

  suspend fun open(context: Context, asset: com.openselena.libreget.app.model.Asset) {
    val i = if (asset.device != null) {
      intentForSavedRemote(asset, Intent.ACTION_VIEW)
    } else {
      intentFor(
        context,
        asset.id,
        Intent.ACTION_VIEW,
        fallbackPath = asset.mediaUri ?: asset.src.takeIf { it.startsWith("/") },
        fallbackTitle = asset.title,
        fallbackKind = asset.kind,
        fallbackFileName = asset.fileName,
      )
    }
    launch(context, i, null, "Failed opening asset ${asset.id}")
  }

  suspend fun share(context: Context, asset: com.openselena.libreget.app.model.Asset) {
    val i = if (asset.device != null) {
      intentForSavedRemote(asset, Intent.ACTION_SEND)
    } else {
      intentFor(
        context,
        asset.id,
        Intent.ACTION_SEND,
        fallbackPath = asset.mediaUri ?: asset.src.takeIf { it.startsWith("/") },
        fallbackTitle = asset.title,
        fallbackKind = asset.kind,
        fallbackFileName = asset.fileName,
      )
    }
    launch(context, i, context.getString(R.string.ctx_share), "Failed sharing asset ${asset.id}")
  }

  suspend fun open(context: Context, id: Long, fallbackPath: String? = null) {
    launch(context, intentFor(context, id, Intent.ACTION_VIEW, fallbackPath), null, "Failed opening asset $id")
  }

  suspend fun share(context: Context, id: Long, fallbackPath: String? = null) {
    launch(context, intentFor(context, id, Intent.ACTION_SEND, fallbackPath), context.getString(R.string.ctx_share), "Failed sharing asset $id")
  }
}

/** 素材卡长按菜单、素材详情里的按钮 */
interface AssetActions {
  fun open(a: com.openselena.libreget.app.model.Asset) {}
  fun share(a: com.openselena.libreget.app.model.Asset) {}
  fun showFiles(a: com.openselena.libreget.app.model.Asset) {}
  fun delete(a: com.openselena.libreget.app.model.Asset) {}
  /** 手机上的素材发到电脑 / 电脑上的素材存到手机（远程控制接上以后） */
  fun transfer(a: com.openselena.libreget.app.model.Asset, remote: Boolean) {}
  /** 取消存到手机（删掉下了一半的） */
  fun cancelSave(a: com.openselena.libreget.app.model.Asset) {}
}

object NoAssetActions : AssetActions

val LocalAssetActions = staticCompositionLocalOf<AssetActions> { NoAssetActions }
