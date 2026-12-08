package com.openselena.libreget.app.ui.settings

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.LibreGetRuntime
import com.openselena.libreget.app.ui.parts.SiteMark
import com.openselena.libreget.app.ui.parts.Str
import com.openselena.libreget.app.ui.parts.dotJoin
import com.openselena.libreget.app.ui.parts.str
import com.openselena.libreget.glass.R as GlassR
import com.openselena.libreget.glass.controls.GroupedDivider
import com.openselena.libreget.glass.controls.GroupedRow
import com.openselena.libreget.glass.controls.GroupedSection
import com.openselena.libreget.glass.controls.Segmented
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.overlay.AlertTextField
import com.openselena.libreget.glass.overlay.DialogAction
import com.openselena.libreget.glass.overlay.GlassAlert
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text
import com.openselena.libreget.glass.theme.monospaced
import kotlinx.coroutines.launch
import uniffi.libreget_mobile.LoginAccountInfo

@Composable
fun AccountsScreen(onBack: () -> Unit, demo: Boolean = false) {
  val context = LocalContext.current
  val clipboard = LocalClipboard.current
  val scope = rememberCoroutineScope()
  val accounts by LibreGetRuntime.accounts.collectAsState()
  val liveSites by LibreGetRuntime.loginSitesFlow.collectAsState()
  val sites = if (demo) emptyList() else liveSites

  var incognito by rememberSaveable { mutableStateOf(false) }
  var showCustomUrl by rememberSaveable { mutableStateOf(false) }
  var customUrl by rememberSaveable { mutableStateOf("") }
  var showPasteCookies by rememberSaveable { mutableStateOf(false) }
  var pasteSiteHint by rememberSaveable { mutableStateOf("") }
  var pasteBody by rememberSaveable { mutableStateOf("") }
  var statusMessage by rememberSaveable { mutableStateOf<String?>(null) }
  var selectedAccount by androidx.compose.runtime.remember { mutableStateOf<LoginAccountInfo?>(null) }
  var viewingJson by rememberSaveable { mutableStateOf<Pair<String, String>?>(null) }

  SettingsPage(str(R.string.accounts_title), onBack) {
    GroupedSection(
      header = str(R.string.accounts_mode_header),
      footer = str(R.string.accounts_mode_footer),
    ) {
      Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp)) {
        val standardLabel = str(R.string.accounts_mode_standard)
        val incognitoLabel = str(R.string.accounts_mode_incognito)
        Segmented(
          options = listOf(false, true),
          selected = incognito,
          label = { inc -> if (inc) incognitoLabel else standardLabel },
          onSelect = { incognito = it },
        )
      }
    }

    GroupedSection(header = str(R.string.accounts_saved_header)) {
      if (accounts.isEmpty()) {
        GroupedRow(str(R.string.accounts_none_saved), subtitle = str(R.string.accounts_none_sub), chevron = false)
      } else {
        accounts.forEachIndexed { idx, acc ->
          if (idx > 0) GroupedDivider()
          val howLabel = str(if (acc.how == "verify") R.string.accounts_how_verify else R.string.accounts_how_login)
          val countLabel = str(R.string.accounts_cookie_count, acc.cookieCount.toInt())
          GroupedRow(
            title = acc.name,
            subtitle = dotJoin(howLabel, countLabel),
            leading = { SiteMark(acc.siteKey, size = 22.dp, tint = Palette.ink2) },
            chevron = true,
            onClick = { selectedAccount = acc },
          )
        }
      }
    }

    GroupedSection(header = str(R.string.accounts_sites_header), footer = str(R.string.accounts_sites_footer)) {
      sites.forEachIndexed { idx, s ->
        if (idx > 0) GroupedDivider()
        val signedIn = accounts.any { it.siteKey == s.id }
        GroupedRow(
          title = s.name,
          subtitle = s.gain,
          value = if (signedIn) str(R.string.accounts_signed_in_badge) else null,
          leading = { SiteMark(s.id, size = 22.dp, tint = Palette.ink2) },
          chevron = true,
          onClick = { LibreGetRuntime.requestLogin(s.id, verify = false, incognito = incognito) },
        )
      }
      if (sites.isNotEmpty()) GroupedDivider()
      GroupedRow(
        title = str(R.string.accounts_custom_url),
        subtitle = str(R.string.accounts_custom_url_sub),
        sf = Sym.plus,
        chevron = true,
        onClick = {
          customUrl = "https://"
          showCustomUrl = true
        },
      )
    }

    GroupedSection(header = str(R.string.accounts_import_header), footer = str(R.string.accounts_import_footer)) {
      GroupedRow(
        title = str(R.string.accounts_import_paste),
        sf = Sym.docOnClipboard,
        chevron = true,
        onClick = {
          scope.launch {
            val clip = clipboard.getClipEntry()?.clipData?.takeIf { it.itemCount > 0 }
              ?.getItemAt(0)?.coerceToText(context)?.toString()?.trim().orEmpty()
            if (clip.isNotBlank() && !clip.startsWith("http", ignoreCase = true)) {
              pasteBody = clip
            }
            showPasteCookies = true
          }
        },
      )
    }
  }

  GlassAlert(
    isPresented = showCustomUrl,
    onDismiss = { showCustomUrl = false },
    title = str(R.string.accounts_custom_url),
    message = str(R.string.accounts_custom_url_sub),
    textField = AlertTextField(customUrl, { customUrl = it }, "https://example.com/login"),
    buttons = listOf(
      DialogAction(str(R.string.job_cancel), DialogAction.Role.Cancel) { showCustomUrl = false },
      DialogAction(str(R.string.accounts_open_webview), enabled = customUrl.trim().length > 4) {
        val url = customUrl.trim()
        showCustomUrl = false
        LibreGetRuntime.requestLogin(url, verify = false, incognito = incognito)
      },
    ),
  )

  GlassAlert(
    isPresented = showPasteCookies,
    onDismiss = { showPasteCookies = false },
    title = str(R.string.accounts_import_paste),
    message = str(R.string.accounts_import_hint),
    textField = AlertTextField(pasteBody, { pasteBody = it }, "# Netscape HTTP Cookie File / JSON"),
    buttons = listOf(
      DialogAction(str(R.string.job_cancel), DialogAction.Role.Cancel) { showPasteCookies = false },
      DialogAction(str(R.string.accounts_import_btn), enabled = pasteBody.isNotBlank()) {
        val body = pasteBody
        val hint = pasteSiteHint
        showPasteCookies = false
        scope.launch {
          LibreGetRuntime.importCookies(hint, body)
            .onSuccess { info ->
              pasteBody = ""
              pasteSiteHint = ""
              statusMessage = Str.fmt(R.string.accounts_import_ok, info.name, info.cookieCount.toInt())
            }
            .onFailure { err ->
              statusMessage = err.message ?: Str.get(R.string.accounts_import_err)
            }
        }
      },
    ),
  )

  val activeAcc = selectedAccount
  GlassAlert(
    isPresented = activeAcc != null,
    onDismiss = { selectedAccount = null },
    title = activeAcc?.name.orEmpty(),
    message = activeAcc?.let { str(R.string.accounts_cookie_count, it.cookieCount.toInt()) },
    buttons = listOf(
      DialogAction(str(R.string.accounts_view_cookies)) {
        val acc = activeAcc ?: return@DialogAction
        selectedAccount = null
        scope.launch {
          val json = LibreGetRuntime.cookiesJson(acc.siteKey)
          viewingJson = acc.name to json
        }
      },
      DialogAction(str(R.string.accounts_sign_out), DialogAction.Role.Destructive) {
        val acc = activeAcc ?: return@DialogAction
        selectedAccount = null
        scope.launch {
          LibreGetRuntime.removeAccount(acc.siteKey)
            .onFailure { statusMessage = it.message ?: Str.get(R.string.tg_err_generic) }
        }
      },
      DialogAction(str(R.string.job_cancel), DialogAction.Role.Cancel) { selectedAccount = null },
    ),
  )

  val inspected = viewingJson
  GlassAlert(
    isPresented = inspected != null,
    onDismiss = { viewingJson = null },
    title = inspected?.first.orEmpty(),
    message = inspected?.second?.take(1200).orEmpty(),
    buttons = listOf(
      DialogAction(str(R.string.ctx_copy_link)) {
        inspected?.second?.let { json ->
          context.getSystemService(ClipboardManager::class.java)
            ?.setPrimaryClip(ClipData.newPlainText("cookies", json))
        }
        viewingJson = null
      },
      DialogAction(str(GlassR.string.glass_close), DialogAction.Role.Cancel) { viewingJson = null },
    ),
  )

  GlassAlert(
    isPresented = statusMessage != null,
    onDismiss = { statusMessage = null },
    title = str(R.string.accounts_title),
    message = statusMessage,
    buttons = listOf(DialogAction(str(GlassR.string.glass_ok)) { statusMessage = null }),
  )
}
