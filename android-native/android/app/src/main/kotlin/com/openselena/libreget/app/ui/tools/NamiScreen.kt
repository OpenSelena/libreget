package com.openselena.libreget.app.ui.tools

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.draw.clip
import com.openselena.libreget.glass.controls.Radius
import com.openselena.libreget.glass.theme.monospaced
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.LibreGetRuntime
import com.openselena.libreget.app.ui.parts.dotJoin
import com.openselena.libreget.app.ui.parts.str
import com.openselena.libreget.app.ui.settings.SettingsPage
import com.openselena.libreget.glass.R as GlassR
import com.openselena.libreget.glass.controls.Card
import com.openselena.libreget.glass.controls.GroupedDivider
import com.openselena.libreget.glass.controls.GroupedRow
import com.openselena.libreget.glass.controls.GroupedSection
import com.openselena.libreget.glass.controls.LinkButton
import com.openselena.libreget.glass.controls.PlainIconButton
import com.openselena.libreget.glass.controls.PrimaryButton
import com.openselena.libreget.glass.controls.ProgressBar
import com.openselena.libreget.glass.controls.RadioDot
import com.openselena.libreget.glass.controls.SecondaryButton
import com.openselena.libreget.glass.controls.Segmented
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.overlay.AlertTextField
import com.openselena.libreget.glass.overlay.DialogAction
import com.openselena.libreget.glass.overlay.GlassAlert
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text
import com.openselena.libreget.glass.theme.weight
import kotlinx.coroutines.launch
import uniffi.libreget_mobile.NamiProfile

private val platformFilterOptions = listOf("all", "instagram", "tiktok", "facebook", "x")
private val dateRangeOptions = listOf("", "7d", "30d", "365d")
private val itemLimitOptions = listOf(0, 25, 50, 100)

@Composable
fun NamiScreen(
  onBack: () -> Unit,
  onAccounts: () -> Unit,
  demo: Boolean = false,
) {
  val scope = rememberCoroutineScope()
  val profiles by LibreGetRuntime.namiProfiles.collectAsState()
  val accounts by LibreGetRuntime.accounts.collectAsState()
  val busy by LibreGetRuntime.namiBusy.collectAsState()
  val cancelling by LibreGetRuntime.namiCancelling.collectAsState()
  val progress by LibreGetRuntime.namiProgress.collectAsState()
  val status by LibreGetRuntime.namiStatus.collectAsState()
  val logs by LibreGetRuntime.namiLogs.collectAsState()

  var selectedFilter by rememberSaveable { mutableStateOf("all") }
  var sinceFilter by rememberSaveable { mutableStateOf("") }
  var limitFilter by rememberSaveable { mutableStateOf(0) }
  var resumeCheckpoint by rememberSaveable { mutableStateOf(true) }
  var writeMetadata by rememberSaveable { mutableStateOf(false) }
  var showLogs by rememberSaveable { mutableStateOf(false) }
  var showAddDialog by rememberSaveable { mutableStateOf(false) }
  var addPlatform by rememberSaveable { mutableStateOf("auto") }
  var addInput by rememberSaveable { mutableStateOf("") }
  var errorMsg by rememberSaveable { mutableStateOf<String?>(null) }
  var confirmDelete by remember { mutableStateOf<NamiProfile?>(null) }

  val filteredProfiles = remember(profiles, selectedFilter) {
    if (selectedFilter == "all") profiles
    else profiles.filter { it.platform.equals(selectedFilter, ignoreCase = true) }
  }

  SettingsPage(str(R.string.nami_title), onBack) {
    GroupedSection(
      header = str(R.string.nami_platform_header),
      footer = str(R.string.nami_platform_footer),
    ) {
      Column(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
      ) {
        val allLabel = str(R.string.nami_filter_all)
        Segmented(
          options = platformFilterOptions,
          selected = selectedFilter,
          label = { plat -> if (plat == "all") allLabel else platformTitle(plat) },
          onSelect = { selectedFilter = it },
        )
        Row(
          Modifier.fillMaxWidth(),
          horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
          SecondaryButton(
            title = str(R.string.nami_add_creator),
            sf = Sym.plus,
            onClick = {
              addPlatform = if (selectedFilter == "all") "auto" else selectedFilter
              addInput = ""
              showAddDialog = true
            },
            modifier = Modifier.weight(1f),
          )
          PrimaryButton(
            title = str(R.string.nami_pull_all),
            sf = Sym.arrowDownCircle,
            enabled = !demo && !busy && filteredProfiles.isNotEmpty(),
            onClick = {
              val plat = selectedFilter.takeIf { it != "all" }
              LibreGetRuntime.pullAllNami(
                platform = plat,
                since = sinceFilter.takeIf { it.isNotEmpty() },
                limit = limitFilter.takeIf { it > 0 }?.toUInt(),
                resume = resumeCheckpoint,
                writeMetadata = writeMetadata,
              )
            },
            modifier = Modifier.weight(1f),
          )
        }
        LinkButton(str(R.string.nami_open_accounts), onClick = onAccounts)
      }
    }

    GroupedSection(header = str(R.string.nami_options_header)) {
      Column(
        Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
      ) {
        val allFilterLabel = str(R.string.nami_filter_all)
        val range7dLabel = str(R.string.nami_range_7d)
        val range30dLabel = str(R.string.nami_range_30d)
        val range1yLabel = str(R.string.nami_range_1y)
        Text(str(R.string.nami_date_range), style = LibreGetType.footnote.weight(FontWeight.Medium), color = Palette.ink3)
        Segmented(
          options = dateRangeOptions,
          selected = sinceFilter,
          label = { raw ->
            when (raw) {
              "7d" -> range7dLabel
              "30d" -> range30dLabel
              "365d" -> range1yLabel
              else -> allFilterLabel
            }
          },
          onSelect = { sinceFilter = it },
          enabled = !demo && !busy,
        )
        Text(str(R.string.nami_limit_label), style = LibreGetType.footnote.weight(FontWeight.Medium), color = Palette.ink3)
        Segmented(
          options = itemLimitOptions,
          selected = limitFilter,
          label = { n -> if (n == 0) allFilterLabel else n.toString() },
          onSelect = { limitFilter = it },
          enabled = !demo && !busy,
        )
      }
      GroupedDivider()
      GroupedRow(
        title = str(R.string.nami_resume_label),
        subtitle = str(R.string.nami_resume_sub),
        trailing = { RadioDot(resumeCheckpoint) },
        onClick = { if (!demo && !busy) resumeCheckpoint = !resumeCheckpoint },
      )
      GroupedDivider()
      GroupedRow(
        title = str(R.string.nami_metadata_label),
        subtitle = str(R.string.nami_metadata_sub),
        trailing = { RadioDot(writeMetadata) },
        onClick = { if (!demo && !busy) writeMetadata = !writeMetadata },
      )
    }

    if (busy || !status.isNullOrBlank() || logs.isNotEmpty()) {
      GroupedSection(header = str(R.string.nami_progress_header)) {
        Column(
          Modifier.fillMaxWidth().padding(16.dp),
          verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
          val p = progress
          Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
          ) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
              Text(
                p?.stage ?: platformTitle(p?.platform.orEmpty()),
                style = LibreGetType.subheadline.weight(FontWeight.SemiBold),
                color = Palette.ink,
              )
              Text(
                status ?: p?.message.orEmpty(),
                style = LibreGetType.footnote,
                color = Palette.ink3,
                maxLines = 2,
              )
            }
            if (p != null && p.filesDownloaded > 0u) {
              Text(
                str(R.string.nami_files_count, p.filesDownloaded.toInt()),
                style = LibreGetType.footnote.weight(FontWeight.SemiBold),
                color = Palette.accentInk,
              )
            }
          }
          if (busy) {
            ProgressBar(0f, indeterminate = true)
          }
          Row(
            Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
          ) {
            LinkButton(
              if (showLogs) str(R.string.nami_logs_hide) else "${str(R.string.nami_logs_show)} (${logs.size})",
              onClick = { showLogs = !showLogs },
            )
            if (busy) {
              SecondaryButton(
                title = if (cancelling) str(R.string.nami_cancelling) else str(R.string.job_cancel),
                sf = Sym.xmark,
                compact = true,
                enabled = !cancelling,
                onClick = { LibreGetRuntime.cancelNami() },
              )
            }
          }
          if (showLogs) {
            val logScroll = rememberScrollState()
            LaunchedEffect(logs.size) {
              if (logs.isNotEmpty()) logScroll.scrollTo(logScroll.maxValue)
            }
            Column(
              Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(Radius.md))
                .background(Palette.well)
                .padding(10.dp)
                .heightIn(max = 180.dp)
                .verticalScroll(logScroll),
              verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
              if (logs.isEmpty()) {
                Text(
                  str(R.string.nami_logs_empty),
                  style = LibreGetType.caption.monospaced(),
                  color = Palette.ink4,
                )
              } else {
                logs.forEach { entry ->
                  Text(
                    entry,
                    style = LibreGetType.caption.monospaced(),
                    color = Palette.ink2,
                  )
                }
              }
            }
          }
        }
      }
    }

    GroupedSection(header = str(R.string.nami_saved_header)) {
      if (filteredProfiles.isEmpty()) {
        GroupedRow(
          title = str(R.string.nami_none_saved),
          subtitle = str(R.string.nami_none_sub),
          chevron = false,
        )
      } else {
        filteredProfiles.forEachIndexed { idx, profile ->
          if (idx > 0) GroupedDivider()
          val hasCookies = accounts.any { it.siteKey.equals(profile.platform, ignoreCase = true) }
          CreatorRow(
            profile = profile,
            hasCookies = hasCookies,
            busy = busy || demo,
            onPull = { type ->
              LibreGetRuntime.runNamiCreator(
                url = profile.url,
                platform = profile.platform,
                contentType = type,
                since = sinceFilter.takeIf { it.isNotEmpty() },
                limit = limitFilter.takeIf { it > 0 }?.toUInt(),
                resume = resumeCheckpoint,
                writeMetadata = writeMetadata,
              )
            },
            onDelete = { confirmDelete = profile },
          )
        }
      }
    }
  }

  GlassAlert(
    isPresented = showAddDialog,
    onDismiss = { showAddDialog = false },
    title = str(R.string.nami_add_title),
    message = str(R.string.nami_add_hint),
    textField = AlertTextField(addInput, { addInput = it }, str(R.string.nami_add_placeholder)),
    buttons = listOf(
      DialogAction(str(R.string.job_cancel), DialogAction.Role.Cancel) { showAddDialog = false },
      DialogAction(str(R.string.nami_save_btn), enabled = !demo && addInput.trim().isNotEmpty()) {
        val raw = addInput.trim()
        val chosen = addPlatform.takeIf { it != "auto" }
        showAddDialog = false
        scope.launch {
          LibreGetRuntime.saveNamiProfile(chosen, raw)
            .onFailure { errorMsg = it.message }
        }
      },
    ),
  )

  val delTarget = confirmDelete
  GlassAlert(
    isPresented = delTarget != null,
    onDismiss = { confirmDelete = null },
    title = str(R.string.nami_delete_title),
    message = delTarget?.url,
    buttons = listOf(
      DialogAction(str(R.string.job_cancel), DialogAction.Role.Cancel) { confirmDelete = null },
      DialogAction(str(R.string.ctx_delete), DialogAction.Role.Destructive) {
        val target = delTarget ?: return@DialogAction
        confirmDelete = null
        scope.launch {
          LibreGetRuntime.deleteNamiProfile(target.platform, target.url)
            .onFailure { errorMsg = it.message ?: "Failed removing profile" }
        }
      },
    ),
  )

  GlassAlert(
    isPresented = errorMsg != null,
    onDismiss = { errorMsg = null },
    title = str(R.string.nami_title),
    message = errorMsg,
    buttons = listOf(DialogAction(str(GlassR.string.glass_ok)) { errorMsg = null }),
  )
}

@Composable
private fun CreatorRow(
  profile: NamiProfile,
  hasCookies: Boolean,
  busy: Boolean,
  onPull: (String) -> Unit,
  onDelete: () -> Unit,
) {
  val title = profile.username?.takeIf { it.isNotBlank() }?.let { "@$it" } ?: profile.url
  val subtitle = dotJoin(
    platformTitle(profile.platform),
    if (hasCookies) str(R.string.accounts_signed_in_badge) else null,
    profile.url,
  )
  Column(
    Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
    verticalArrangement = Arrangement.spacedBy(10.dp),
  ) {
    Row(
      Modifier.fillMaxWidth(),
      verticalAlignment = Alignment.CenterVertically,
      horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
      Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(title, style = LibreGetType.body.weight(FontWeight.SemiBold), color = Palette.ink, maxLines = 1)
        Text(subtitle, style = LibreGetType.footnote, color = Palette.ink3, maxLines = 1)
      }
      PlainIconButton(
        sf = Sym.trash,
        contentDescription = str(R.string.ctx_delete),
        tint = Palette.err,
        onClick = onDelete,
      )
    }
    Row(
      Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
      horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
      SecondaryButton(
        title = str(R.string.nami_btn_all),
        sf = Sym.arrowDownCircle,
        compact = true,
        onClick = { if (!busy) onPull("all") },
      )
      SecondaryButton(
        title = str(R.string.nami_btn_videos),
        sf = Sym.film,
        compact = true,
        onClick = { if (!busy) onPull("videos") },
      )
      SecondaryButton(
        title = str(R.string.nami_btn_photos),
        sf = Sym.photo,
        compact = true,
        onClick = { if (!busy) onPull("photos") },
      )
      if (profile.platform.equals("instagram", ignoreCase = true) && hasCookies) {
        SecondaryButton(
          title = str(R.string.nami_btn_stories),
          sf = Sym.squareStack,
          compact = true,
          onClick = { if (!busy) onPull("stories") },
        )
        SecondaryButton(
          title = str(R.string.nami_btn_highlights),
          sf = Sym.photoOnRectangleAngled,
          compact = true,
          onClick = { if (!busy) onPull("highlights") },
        )
      }
    }
  }
}

private fun platformTitle(raw: String): String = when (raw.lowercase()) {
  "instagram" -> "Instagram"
  "tiktok" -> "TikTok"
  "facebook" -> "Facebook"
  "x" -> "X"
  else -> raw.ifBlank { "Creator" }
}
