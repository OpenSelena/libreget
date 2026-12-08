package com.openselena.libreget.app.ui.settings

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.annotation.StringRes
import androidx.compose.ui.platform.LocalContext
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.AppReleaseManager
import com.openselena.libreget.app.core.LibreGetRuntime
import com.openselena.libreget.app.core.MediaSaver
import com.openselena.libreget.app.core.UiPreferences
import com.openselena.libreget.app.core.UpdateState
import com.openselena.libreget.app.ui.copy
import com.openselena.libreget.glass.theme.ThemeMode
import kotlinx.coroutines.delay
import com.openselena.libreget.glass.overlay.MenuAction
import com.openselena.libreget.glass.overlay.MenuSection
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import com.openselena.libreget.glass.icons.Icon
import com.openselena.libreget.glass.overlay.MenuButton
import com.openselena.libreget.glass.overlay.MenuOrder
import com.openselena.libreget.glass.overlay.menuPicker
import com.openselena.libreget.app.ui.parts.str
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.BuildConfig
import com.openselena.libreget.app.ui.parts.LibreGetLogo
import com.openselena.libreget.glass.controls.GroupedDivider
import com.openselena.libreget.glass.controls.GroupedRow
import com.openselena.libreget.glass.controls.GroupedSection
import com.openselena.libreget.glass.controls.RadioDot
import com.openselena.libreget.glass.controls.Radius
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.nav.BackButton
import com.openselena.libreget.glass.nav.GlassScaffold
import com.openselena.libreget.glass.nav.TitleMode
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text
import com.openselena.libreget.glass.theme.monospaced

// 设置（BRIEF 07，桌面端 screenshots/settings.png）：白卡分组，一行一项。推进来的页，左上返回。

/** 一页设置的外壳：居中小标题 + 返回 + 可以滚的分组 */
@Composable
fun SettingsPage(title: String, onBack: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
  GlassScaffold(title = title, titleMode = TitleMode.Inline, navigation = { BackButton(onBack) }) { padding ->
    Column(
      Modifier
        .fillMaxSize()
        .verticalScroll(rememberScrollState())
        .padding(top = padding.calculateTopPadding() + 16.dp, bottom = padding.calculateBottomPadding() + 24.dp),
      verticalArrangement = Arrangement.spacedBy(24.dp),
      content = content,
    )
  }
}

@Composable
fun SettingsLazyPage(title: String, onBack: () -> Unit, content: LazyListScope.() -> Unit) {
  GlassScaffold(title = title, titleMode = TitleMode.Inline, navigation = { BackButton(onBack) }) { padding ->
    LazyColumn(
      Modifier.fillMaxSize(),
      contentPadding = PaddingValues(top = padding.calculateTopPadding() + 16.dp, bottom = padding.calculateBottomPadding() + 24.dp),
      verticalArrangement = Arrangement.spacedBy(24.dp),
      content = content,
    )
  }
}

/** 默认清晰度的几档（协议值，不翻译；「最高可用」显示成「最清晰」） */
private val QUALITIES = listOf("最高可用", "2160p", "1080p", "720p", "480p")
/** 网页链接的默认格式（协议值） */
private val FORMATS = listOf("MP4", "WEBM", "保持原格式")

@Composable
private fun qualityLabel(q: String) = if (q == "最高可用") str(R.string.variant_best) else q

@Composable
private fun formatLabel(f: String) = if (f == "保持原格式") str(R.string.fmt_keep) else f

/** 一行设置，点了从这一行长出菜单（iOS Form 里的菜单式 Picker） */
@Composable
private fun <T> PickerRow(title: String, value: String, options: List<T>, selected: T, label: (T) -> String, enabled: Boolean, onSelect: (T) -> Unit) {
  MenuButton(listOf(menuPicker(options, selected, title = label) { onSelect(it) }), modifier = Modifier.fillMaxWidth(), enabled = enabled, contentDescription = title, order = MenuOrder.Fixed) {
    GroupedRow(title, value = value, trailing = { Icon(Sym.chevronUpChevronDown, size = 15.dp, weight = FontWeight.Medium, tint = Palette.ink4) })
  }
}

/**
 07-main。真数据时清晰度、格式、同时下载读写核心的设置（[LibreGetRuntime.saveSettings]）；demo 时是设计稿的固定值。
 pairedCount：配对过几台电脑（远程控制接上以前是 0）。
 */
@Composable
fun SettingsScreen(
  onBack: () -> Unit,
  onAccounts: () -> Unit,
  onProxy: () -> Unit,
  onAbout: () -> Unit,
  onChangelog: () -> Unit = {},
  onEngine: () -> Unit = {},
  onTerms: () -> Unit = {},
  onComputers: () -> Unit,
  proxyManual: Boolean,
  demo: Boolean = true,
  pairedCount: Int = 1,
) {
  val context = LocalContext.current
  val live by LibreGetRuntime.settings.collectAsState()
  val accounts by LibreGetRuntime.accounts.collectAsState()
  val updateState by AppReleaseManager.update.collectAsState()
  val engineStatus by LibreGetRuntime.engineStatus.collectAsState()
  val engineUpdating by LibreGetRuntime.engineUpdating.collectAsState()
  val themeMode by UiPreferences.themeMode.collectAsState()
  val languageTag by UiPreferences.languageTag.collectAsState()
  var resumeTick by remember { mutableIntStateOf(0) }
  val lifecycleOwner = LocalLifecycleOwner.current
  DisposableEffect(lifecycleOwner) {
    val observer = LifecycleEventObserver { _, event ->
      if (event == Lifecycle.Event.ON_RESUME) resumeTick++
    }
    lifecycleOwner.lifecycle.addObserver(observer)
    onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
  }
  val notifGranted = remember(resumeTick, demo) {
    demo || Build.VERSION.SDK_INT < 33 ||
      ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
  }
  val batteryUnrestricted = remember(resumeTick, demo) {
    demo || (context.getSystemService(PowerManager::class.java)?.isIgnoringBatteryOptimizations(context.packageName) == true)
  }
  var saveFolderTick by remember { mutableIntStateOf(0) }
  val pickFolder = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
    if (uri != null) {
      MediaSaver.setCustomFolder(context, uri)
      saveFolderTick++
    }
  }
  val askLegacyWrite = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) {
    resumeTick++
  }
  val customSaveLabel = remember(saveFolderTick, demo) {
    if (demo) null else MediaSaver.customFolderLabel()
  }
  val st = if (demo) null else live
  val quality = st?.defaultQuality ?: "最高可用"
  val format = st?.defaultFormat ?: "MP4"
  val conc = st?.concurrency?.toInt() ?: 3
  val manual = if (st != null) st.proxyMode == "manual" && st.proxyUrl.isNotBlank() else proxyManual
  val qLabels = QUALITIES.associateWith { qualityLabel(it) }
  val fLabels = FORMATS.associateWith { formatLabel(it) }
  val cLabels = (1..5).associateWith { str(R.string.set_concurrency_value, it) }
  val themeOptions = listOf(ThemeMode.System, ThemeMode.Light, ThemeMode.Dark)
  val themeLabels = mapOf(
    ThemeMode.System to str(R.string.theme_system),
    ThemeMode.Light to str(R.string.theme_light),
    ThemeMode.Dark to str(R.string.theme_dark),
  )
  val langSystemLabel = str(R.string.lang_system)
  val langOptions = listOf("") + UiPreferences.SUPPORTED_LANGUAGES.map { it.tag }
  val langLabels = buildMap {
    put("", langSystemLabel)
    UiPreferences.SUPPORTED_LANGUAGES.forEach { put(it.tag, it.nativeName) }
  }
  val engineInfo by LibreGetRuntime.engineInfo.collectAsState()
  val downloadsFooter = customSaveLabel?.let { str(R.string.set_downloads_custom_footer, it) } ?: str(R.string.set_downloads_footer)
  SettingsLazyPage(str(R.string.settings), onBack) {
    item(key = "appearance") {
      GroupedSection(header = str(R.string.set_appearance)) {
        PickerRow(str(R.string.set_theme), themeLabels.getValue(themeMode), themeOptions, themeMode, { themeLabels.getValue(it) }, enabled = true) { mode ->
          UiPreferences.setThemeMode(context, mode)
        }
        GroupedDivider()
        PickerRow(
          str(R.string.set_language),
          langLabels[languageTag] ?: langSystemLabel,
          langOptions,
          languageTag,
          { langLabels[it] ?: langSystemLabel },
          enabled = !demo,
        ) { tag ->
          UiPreferences.setLanguageTag(context, tag)
          LibreGetRuntime.setLanguage(tag)
          (context as? Activity)?.recreate()
        }
      }
    }
    item(key = "downloads") {
      GroupedSection(header = str(R.string.set_downloads), footer = downloadsFooter) {
        MenuButton(
          sections = listOf(
            MenuSection(
              listOf(
                MenuAction(title = str(R.string.set_save_default), checked = customSaveLabel == null) {
                  MediaSaver.setCustomFolder(context, null)
                  saveFolderTick++
                },
                MenuAction(title = str(R.string.set_save_choose_folder), sf = Sym.folder) {
                  pickFolder.launch(MediaSaver.customFolderUri())
                },
              ),
            ),
          ),
          modifier = Modifier.fillMaxWidth(),
          enabled = !demo,
          contentDescription = str(R.string.set_save_to),
          order = MenuOrder.Fixed,
        ) {
          GroupedRow(
            str(R.string.set_save_to),
            value = customSaveLabel ?: str(R.string.set_save_to_value),
            trailing = { Icon(Sym.chevronUpChevronDown, size = 15.dp, weight = FontWeight.Medium, tint = Palette.ink4) },
          )
        }
        GroupedDivider()
        PickerRow(str(R.string.set_quality), qLabels[quality] ?: quality, QUALITIES, quality, { qLabels.getValue(it) }, enabled = st != null) { q ->
          st?.let { LibreGetRuntime.saveSettings(it.copy(defaultQuality = q)) }
        }
        GroupedDivider()
        PickerRow(str(R.string.set_format), fLabels[format] ?: format, FORMATS, format, { fLabels.getValue(it) }, enabled = st != null) { f ->
          st?.let { LibreGetRuntime.saveSettings(it.copy(defaultFormat = f)) }
        }
        GroupedDivider()
        PickerRow(str(R.string.set_concurrency), str(R.string.set_concurrency_value, conc), (1..5).toList(), conc, { cLabels.getValue(it) }, enabled = st != null) { n ->
          st?.let { LibreGetRuntime.saveSettings(it.copy(concurrency = n.toUInt())) }
        }
        GroupedDivider()
        GroupedRow(
          str(R.string.set_notifications),
          value = str(if (notifGranted) R.string.set_perm_allowed else R.string.set_perm_off),
          chevron = true,
          onClick = {
            val intent = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
              .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
            runCatching { context.startActivity(intent) }
          },
        )
        GroupedDivider()
        GroupedRow(
          str(R.string.set_battery),
          value = str(if (batteryUnrestricted) R.string.set_battery_unrestricted else R.string.set_battery_optimized),
          chevron = true,
          onClick = {
            val batteryIntent = Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
            val appIntent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}"))
            runCatching { context.startActivity(batteryIntent) }
              .onFailure { runCatching { context.startActivity(appIntent) } }
          },
        )
        if (Build.VERSION.SDK_INT <= 28) {
          GroupedDivider()
          val legacyWriteGranted = demo ||
            ContextCompat.checkSelfPermission(context, Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
          GroupedRow(
            str(R.string.set_storage_perm),
            value = str(if (legacyWriteGranted) R.string.set_storage_public else R.string.set_storage_private),
            chevron = true,
            onClick = {
              if (!demo && !legacyWriteGranted) {
                askLegacyWrite.launch(Manifest.permission.WRITE_EXTERNAL_STORAGE)
              } else {
                runCatching {
                  context.startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}")))
                }
              }
            },
          )
        }
      }
    }
    if (BuildConfig.ENABLE_REMOTE_PAIRING || demo) {
      item(key = "computers") {
        GroupedSection(header = str(R.string.set_computers)) {
          GroupedRow(str(R.string.set_paired), value = if (pairedCount > 0) str(R.string.set_paired_value, pairedCount) else str(R.string.set_paired_none), chevron = true, onClick = onComputers)
        }
      }
    }
    item(key = "accounts") {
      GroupedSection(header = str(R.string.accounts_title)) {
        GroupedRow(
          title = str(R.string.accounts_title),
          value = if (accounts.isEmpty()) str(R.string.accounts_none_short) else str(R.string.accounts_count_short, accounts.size),
          sf = Sym.lock,
          chevron = true,
          onClick = onAccounts,
        )
      }
    }
    item(key = "network") {
      GroupedSection(header = str(R.string.set_network)) {
        GroupedRow(str(R.string.set_proxy), value = str(if (manual) R.string.set_proxy_manual else R.string.set_proxy_off), chevron = true, onClick = onProxy)
      }
    }
    item(key = "about") {
      GroupedSection(header = str(R.string.set_about), footer = if (!demo && !LibreGetRuntime.engineInstalled()) str(R.string.set_engine_missing_footer) else null) {
        GroupedRow(str(R.string.set_version), value = BuildConfig.VERSION_NAME)
        GroupedDivider()
        val engineVersionValue = when {
          demo -> "yt-dlp 2026.11.18"
          engineUpdating -> str(R.string.engine_updating)
          engineStatus?.version != null -> "yt-dlp ${engineStatus?.version}"
          engineInfo != null -> "yt-dlp ${engineInfo?.ytdlp}"
          LibreGetRuntime.engineInstalled() -> "yt-dlp"
          else -> str(R.string.set_engine_missing)
        }
        GroupedRow(str(R.string.set_engine), value = engineVersionValue, chevron = true, onClick = onEngine)
        GroupedDivider()
        GroupedRow(str(R.string.set_changelog), chevron = true, onClick = onChangelog)
        GroupedDivider()
        val updateValue = when (val u = updateState) {
          is UpdateState.Checking -> str(R.string.update_checking)
          is UpdateState.UpToDate -> str(R.string.update_up_to_date)
          is UpdateState.Available -> str(R.string.update_available_badge, u.info.version)
          is UpdateState.Downloading -> if (u.progress >= 0f) "${(u.progress * 100).toInt()}%" else str(R.string.update_downloading)
          is UpdateState.Ready -> str(R.string.update_ready_badge, u.info.version)
          is UpdateState.Failed -> str(R.string.update_failed_short)
          is UpdateState.Idle -> null
        }
        GroupedRow(
          str(R.string.set_check_updates),
          value = updateValue,
          chevron = true,
          onClick = {
            if (demo) return@GroupedRow
            when (val u = updateState) {
              is UpdateState.Available, is UpdateState.Downloading, is UpdateState.Ready -> AppReleaseManager.showPrompt()
              is UpdateState.Failed -> if (u.info != null) AppReleaseManager.showPrompt() else AppReleaseManager.checkUpdate(context, manual = true)
              else -> AppReleaseManager.checkUpdate(context, manual = true)
            }
          },
        )
        GroupedDivider()
        GroupedRow(str(R.string.set_terms), chevron = true, onClick = onTerms)
        GroupedDivider()
        GroupedRow(str(R.string.set_about), chevron = true, onClick = onAbout)
        GroupedDivider()
        GroupedRow(str(R.string.set_source), value = "GitHub", chevron = true, onClick = {
          openExternalUrl(context, "https://github.com/OpenSelena/libreget")
        })
      }
    }
  }
}

/** 07-proxy：不用代理 / 手动填写（手机上没有「跟随系统」：安卓的系统代理 App 读不到也用不上，PLAN 1 只做手动）。离开这页时存 */
@Composable
fun ProxyScreen(onBack: () -> Unit, initialManual: Boolean, demo: Boolean = true) {
  val st = if (demo) null else LibreGetRuntime.settings.value
  var manual by rememberSaveable { mutableStateOf(st?.let { it.proxyMode == "manual" } ?: initialManual) }
  var addr by rememberSaveable { mutableStateOf(st?.proxyUrl ?: if (initialManual) "127.0.0.1:7890" else "") }
  val addrLabel = str(R.string.proxy_addr)
  if (st != null) {
    // 离开这页（返回、切标签）时存：手动但没填地址就当不用
    val latest by rememberUpdatedState(manual to addr)
    DisposableEffect(Unit) {
      onDispose {
        val (m, a) = latest
        val cur = LibreGetRuntime.settings.value ?: return@onDispose
        val mode = if (m && a.isNotBlank()) "manual" else "none"
        if (cur.proxyMode != mode || cur.proxyUrl != a.trim()) LibreGetRuntime.saveSettings(cur.copy(proxyMode = mode, proxyUrl = a.trim()))
      }
    }
  }
  SettingsPage(str(R.string.set_proxy), onBack) {
    GroupedSection(footer = str(if (manual) R.string.proxy_manual_footer else R.string.proxy_none_footer)) {
      ChoiceRow(str(R.string.proxy_none), selected = !manual) { manual = false }
      GroupedDivider(52.dp)
      ChoiceRow(str(R.string.set_proxy_manual), selected = manual) { manual = true }
    }
    if (manual) {
      GroupedSection(header = str(R.string.proxy_addr), footer = str(R.string.proxy_addr_footer)) {
        Row(Modifier.fillMaxWidth().heightIn(min = 52.dp).padding(horizontal = 16.dp), verticalAlignment = Alignment.CenterVertically) {
          BasicTextField(
            value = addr,
            onValueChange = { addr = it },
            singleLine = true,
            textStyle = LibreGetType.body.monospaced().copy(color = Palette.ink),
            cursorBrush = SolidColor(Palette.accent),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
            modifier = Modifier.fillMaxWidth().semantics { contentDescription = addrLabel },
            decorationBox = { inner ->
              Box(contentAlignment = Alignment.CenterStart) {
                if (addr.isEmpty()) Text("127.0.0.1:7890", style = LibreGetType.body.monospaced(), color = Palette.ink4)
                inner()
              }
            },
          )
        }
      }
    }
  }
}

/** 单选的一行：左边单选点（选中的是强调色），右边名字 */
@Composable
private fun ChoiceRow(title: String, selected: Boolean, onClick: () -> Unit) {
  Row(
    Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable(role = Role.RadioButton, onClick = onClick).padding(horizontal = 16.dp),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(14.dp),
  ) {
    RadioDot(selected)
    Text(title, style = LibreGetType.body)
  }
}

private data class License(
  val name: String,
  val license: String,
  @StringRes val use: Int,
  val url: String,
)

private val LICENSES = listOf(
  License("LibreGet", "GPL-3.0", R.string.lic_use_app, "https://github.com/OpenSelena/libreget"),
  License("yt-dlp", "Unlicense", R.string.lic_use_ytdlp, "https://github.com/yt-dlp/yt-dlp"),
  License("gallery-dl", "GPL-2.0", R.string.lic_use_gallerydl, "https://github.com/mikf/gallery-dl"),
  License("FFmpeg", "LGPL 2.1", R.string.lic_use_ffmpeg, "https://ffmpeg.org"),
  License("Python", "PSF", R.string.lic_use_python, "https://www.python.org"),
  License("QuickJS", "MIT", R.string.lic_use_quickjs, "https://bellard.org/quickjs/"),
  License("backdrop, shapes", "Apache 2.0", R.string.lic_use_backdrop, "https://github.com/Kyant0/AndroidLiquidGlass"),
  License("AndroidLiquidGlass", "Apache 2.0", R.string.lic_use_liquidglass, "https://github.com/Kyant0/AndroidLiquidGlass"),
  License("Jetpack Compose", "Apache 2.0", R.string.lic_use_compose, "https://developer.android.com/compose"),
  License("Geist, Geist Mono", "OFL 1.1", R.string.lic_use_fonts, "https://vercel.com/font"),
  License("Hugeicons Free", "MIT", R.string.lic_use_icons, "https://hugeicons.com"),
  License("Simple Icons", "CC0", R.string.lic_use_sites, "https://simpleicons.org"),
)

private fun openExternalUrl(context: android.content.Context, url: String) {
  runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }
}

@Composable
fun AboutScreen(
  onBack: () -> Unit,
  onChangelog: (() -> Unit)? = null,
  onTerms: (() -> Unit)? = null,
) {
  val context = LocalContext.current
  var copiedDebug by remember { mutableStateOf(false) }
  androidx.compose.runtime.LaunchedEffect(copiedDebug) {
    if (copiedDebug) {
      delay(2000)
      copiedDebug = false
    }
  }
  SettingsLazyPage(str(R.string.set_about), onBack) {
    item(key = "brand") {
      Column(Modifier.fillMaxWidth().padding(top = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        LibreGetLogo(size = 72.dp)
        Spacer(Modifier.height(14.dp))
        Text("LibreGet", style = LibreGetType.title2.copy(fontWeight = FontWeight.Bold))
        Spacer(Modifier.height(4.dp))
        Text(str(R.string.about_version, BuildConfig.VERSION_NAME), style = LibreGetType.subheadline, color = Palette.ink3)
        Spacer(Modifier.height(10.dp))
        Text(str(R.string.about_tagline), style = LibreGetType.footnote, color = Palette.ink3, textAlign = TextAlign.Center)
      }
    }
    item(key = "links") {
      GroupedSection {
        GroupedRow(str(R.string.set_source), sf = Sym.chevronLeftForwardslashChevronRight, value = "GitHub", chevron = true, onClick = {
          openExternalUrl(context, "https://github.com/OpenSelena/libreget")
        })
        GroupedDivider()
        GroupedRow(str(R.string.about_telegram), sf = Sym.paperplane, value = "@OpenSelena", chevron = true, onClick = {
          openExternalUrl(context, "https://t.me/OpenSelena")
        })
        GroupedDivider()
        GroupedRow(str(R.string.about_report_issue), sf = Sym.exclamationmarkCircle, value = "GitHub", chevron = true, onClick = {
          openExternalUrl(context, "https://github.com/OpenSelena/libreget/issues/new/choose")
        })
        if (onChangelog != null) {
          GroupedDivider()
          GroupedRow(str(R.string.set_changelog), sf = Sym.docText, chevron = true, onClick = onChangelog)
        }
        if (onTerms != null) {
          GroupedDivider()
          GroupedRow(str(R.string.set_terms), sf = Sym.lock, chevron = true, onClick = onTerms)
        }
        GroupedDivider()
        GroupedRow(
          str(R.string.about_copy_debug),
          sf = if (copiedDebug) Sym.checkmark else Sym.docOnDoc,
          value = if (copiedDebug) str(R.string.about_debug_copied) else null,
          onClick = {
            copy(context, AppReleaseManager.collectDebugInfo(context))
            copiedDebug = true
          },
        )
      }
    }
    item(key = "licenses") {
      GroupedSection(header = str(R.string.set_licenses), footer = str(R.string.about_stills_footer)) {
        LICENSES.forEachIndexed { i, l ->
          if (i > 0) GroupedDivider()
          GroupedRow(l.name, subtitle = str(l.use), value = l.license, chevron = true, onClick = {
            openExternalUrl(context, l.url)
          })
        }
      }
    }
  }
}
