package com.openselena.libreget.app.ui.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.BuildConfig
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.AppReleaseManager
import com.openselena.libreget.app.core.UpdateState
import com.openselena.libreget.app.ui.parts.LibreGetLogo
import com.openselena.libreget.app.ui.parts.str
import com.openselena.libreget.glass.controls.GroupedSection
import com.openselena.libreget.glass.controls.PrimaryButton
import com.openselena.libreget.glass.controls.SecondaryButton
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.overlay.GlassSheet
import com.openselena.libreget.glass.overlay.SheetDetent
import com.openselena.libreget.glass.overlay.SheetHeader
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text

@Composable
fun UpdateSheet(
  visible: Boolean,
  state: UpdateState,
  onDismiss: () -> Unit,
) {
  val context = LocalContext.current
  var resumeTick by remember { mutableIntStateOf(0) }
  val lifecycleOwner = LocalLifecycleOwner.current
  DisposableEffect(lifecycleOwner) {
    val observer = LifecycleEventObserver { _, event ->
      if (event == Lifecycle.Event.ON_RESUME) resumeTick++
    }
    lifecycleOwner.lifecycle.addObserver(observer)
    onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
  }
  val info = when (state) {
    is UpdateState.Available -> state.info
    is UpdateState.Downloading -> state.info
    is UpdateState.Ready -> state.info
    is UpdateState.Failed -> state.info
    else -> null
  }
  GlassSheet(
    isPresented = visible && info != null,
    onDismiss = onDismiss,
    detents = listOf(SheetDetent.Medium, SheetDetent.Large),
    header = {
      SheetHeader(
        title = str(R.string.update_sheet_title),
        onClose = onDismiss,
      )
    },
  ) {
    if (info == null) return@GlassSheet
    Column(
      Modifier
        .fillMaxWidth()
        .verticalScroll(rememberScrollState())
        .padding(vertical = 12.dp),
      horizontalAlignment = Alignment.CenterHorizontally,
      verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
      LibreGetLogo(size = 56.dp)
      Text(
        str(R.string.update_version_banner, BuildConfig.VERSION_NAME, info.version),
        style = LibreGetType.headline.copy(fontWeight = FontWeight.SemiBold),
        textAlign = TextAlign.Center,
        modifier = Modifier.padding(horizontal = 16.dp),
      )

      if (info.notes.isNotBlank()) {
        GroupedSection(header = str(R.string.changelog_title)) {
          ChangelogBodyBlocks(info.notes, Modifier.heightIn(max = 260.dp).verticalScroll(rememberScrollState()))
        }
      }

      Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        when (state) {
          is UpdateState.Downloading -> {
            val pct = if (state.progress >= 0f) "${(state.progress * 100).toInt()}%" else ""
            Text(
              if (pct.isNotEmpty()) str(R.string.update_downloading_pct, pct) else str(R.string.update_downloading),
              style = LibreGetType.footnote,
              color = Palette.ink3,
            )
            Box(
              Modifier
                .fillMaxWidth()
                .height(6.dp)
                .clip(CircleShape)
                .background(Palette.side),
            ) {
              val frac = if (state.progress >= 0f) state.progress.coerceIn(0.03f, 1f) else 0.45f
              Box(
                Modifier
                  .fillMaxWidth(frac)
                  .fillMaxHeight()
                  .clip(CircleShape)
                  .background(Palette.accent),
              )
            }
          }
          is UpdateState.Ready -> {
            val canInstall = remember(resumeTick) { context.packageManager.canRequestPackageInstalls() }
            if (!canInstall) {
              Text(
                str(R.string.update_allow_unknown_hint),
                style = LibreGetType.footnote,
                color = Palette.ink3,
                textAlign = TextAlign.Center,
                modifier = Modifier.fillMaxWidth(),
              )
            }
            PrimaryButton(
              title = str(if (canInstall) R.string.update_install_now else R.string.update_allow_installs),
              sf = Sym.arrowDownCircle,
              modifier = Modifier.fillMaxWidth(),
              onClick = { AppReleaseManager.installApk(context, state.apk) },
            )
          }
          is UpdateState.Failed -> {
            Text(
              state.message,
              style = LibreGetType.footnote,
              color = Palette.err,
              textAlign = TextAlign.Center,
              modifier = Modifier.fillMaxWidth(),
            )
            PrimaryButton(
              title = str(R.string.update_retry),
              sf = Sym.arrowClockwise,
              modifier = Modifier.fillMaxWidth(),
              onClick = { AppReleaseManager.downloadAndInstall(context, info) },
            )
          }
          else -> {
            PrimaryButton(
              title = str(R.string.update_download_btn),
              sf = Sym.arrowDownCircle,
              modifier = Modifier.fillMaxWidth(),
              onClick = { AppReleaseManager.downloadAndInstall(context, info) },
            )
          }
        }

        SecondaryButton(
          title = str(R.string.update_later),
          modifier = Modifier.fillMaxWidth(),
          onClick = onDismiss,
        )
      }
      Spacer(Modifier.height(8.dp))
    }
  }
}
