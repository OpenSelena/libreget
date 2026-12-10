package com.openselena.libreget.app.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.LibreGetRuntime
import com.openselena.libreget.app.core.longWhen
import com.openselena.libreget.app.ui.parts.str
import com.openselena.libreget.glass.controls.GroupedDivider
import com.openselena.libreget.glass.controls.GroupedRow
import com.openselena.libreget.glass.controls.GroupedSection
import com.openselena.libreget.glass.controls.PrimaryButton
import com.openselena.libreget.glass.controls.RadioDot
import com.openselena.libreget.glass.controls.SecondaryButton
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text

@Composable
fun EngineScreen(onBack: () -> Unit, demo: Boolean = false) {
  val status by LibreGetRuntime.engineStatus.collectAsState()
  val updating by LibreGetRuntime.engineUpdating.collectAsState()
  val lastUpdate by LibreGetRuntime.engineUpdate.collectAsState()
  val settings by LibreGetRuntime.settings.collectAsState()
  val bundledInfo by LibreGetRuntime.engineInfo.collectAsState()

  LaunchedEffect(demo) {
    if (!demo) LibreGetRuntime.refreshEngineStatus()
  }

  val activeVersion = if (demo) "2026.11.18" else status?.version ?: bundledInfo?.ytdlp
  val bundledVersion = if (demo) "2026.11.18" else status?.bundled ?: bundledInfo?.ytdlp
  val sourceLabel = when (if (demo) "bundled" else status?.source) {
    "managed" -> str(R.string.engine_source_managed)
    "bundled" -> str(R.string.engine_source_bundled)
    "custom" -> str(R.string.engine_source_custom)
    "system" -> str(R.string.engine_source_system)
    else -> str(R.string.set_engine_missing)
  }
  val autoUpdate = if (demo) true else settings?.autoUpdate ?: status?.autoUpdate ?: true

  SettingsPage(str(R.string.set_engine), onBack) {
    GroupedSection(header = "yt-dlp", footer = str(R.string.engine_updater_footer)) {
      GroupedRow(str(R.string.engine_active_version), value = activeVersion ?: str(R.string.set_engine_missing))
      GroupedDivider()
      GroupedRow(str(R.string.engine_source), value = sourceLabel)
      if (!bundledVersion.isNullOrBlank()) {
        GroupedDivider()
        GroupedRow(str(R.string.engine_bundled_version), value = bundledVersion)
      }
      val latest = status?.latest
      if (!latest.isNullOrBlank()) {
        GroupedDivider()
        GroupedRow(str(R.string.engine_latest_seen), value = latest)
      }
      val lastResult = status?.lastResult
      if (!lastResult.isNullOrBlank()) {
        GroupedDivider()
        GroupedRow(str(R.string.engine_last_result), value = lastResult, subtitle = status?.lastError?.takeIf { it.isNotBlank() })
      }
    }

    GroupedSection(header = str(R.string.engine_auto_update)) {
      AutoUpdateRow(str(R.string.engine_auto_on), selected = autoUpdate) {
        if (!demo) settings?.let { LibreGetRuntime.saveSettings(it.copy(autoUpdate = true)); LibreGetRuntime.refreshEngineStatus() }
      }
      GroupedDivider(52.dp)
      AutoUpdateRow(str(R.string.engine_auto_off), selected = !autoUpdate) {
        if (!demo) settings?.let { LibreGetRuntime.saveSettings(it.copy(autoUpdate = false)); LibreGetRuntime.refreshEngineStatus() }
      }
    }

    Column(
      Modifier.fillMaxWidth().padding(horizontal = 4.dp),
      verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
      PrimaryButton(
        title = str(if (updating) R.string.engine_updating else R.string.engine_update_now),
        sf = Sym.arrowDownCircle,
        enabled = !demo && !updating,
        modifier = Modifier.fillMaxWidth(),
        onClick = { LibreGetRuntime.checkEngineUpdate(force = false) },
      )
      SecondaryButton(
        title = str(R.string.engine_reinstall),
        sf = Sym.arrowClockwise,
        modifier = Modifier.fillMaxWidth(),
        onClick = { if (!demo && !updating) LibreGetRuntime.checkEngineUpdate(force = true) },
      )
    }

    lastUpdate?.let { res ->
      GroupedSection(header = str(R.string.engine_update_result)) {
        Column(
          Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
          verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
          val msgColor = when (res.result) {
            "failed", "rejected" -> Palette.err
            "updated" -> Palette.ok
            else -> Palette.ink
          }
          Text(res.message, style = LibreGetType.subheadline, color = msgColor)
          res.steps.forEach { step ->
            Text("• $step", style = LibreGetType.footnote, color = Palette.ink3)
          }
        }
      }
    }

    if (demo || bundledInfo != null) {
      GroupedSection(header = str(R.string.engine_runtime_stack)) {
        GroupedRow("Python", value = if (demo) "3.14.10" else bundledInfo?.python)
        GroupedDivider()
        GroupedRow(
          "gallery-dl",
          value = if (demo) "1.32.22" else status?.gallerydlVersion ?: bundledInfo?.gallerydl,
          subtitle = if (demo) null else status?.gallerydlActive?.let { str(R.string.engine_source_managed) },
        )
        GroupedDivider()
        GroupedRow("FFmpeg", value = if (demo) "9.1" else bundledInfo?.ffmpeg)
        GroupedDivider()
        GroupedRow("QuickJS", value = if (demo) "bundled" else bundledInfo?.quickjs)
      }
    }

    val logs = status?.log.orEmpty()
    if (logs.isNotEmpty()) {
      GroupedSection(header = str(R.string.engine_recent_log)) {
        logs.forEachIndexed { idx, line ->
          if (idx > 0) GroupedDivider()
          GroupedRow(line.text, subtitle = longWhen(line.at))
        }
      }
    }

    Spacer(Modifier.height(8.dp))
  }
}

@Composable
private fun AutoUpdateRow(title: String, selected: Boolean, onClick: () -> Unit) {
  Row(
    Modifier
      .fillMaxWidth()
      .heightIn(min = 52.dp)
      .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
      .padding(horizontal = 16.dp),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(14.dp),
  ) {
    RadioDot(selected)
    Text(title, style = LibreGetType.body)
  }
}
