package com.openselena.libreget.app.ui.settings

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.R
import com.openselena.libreget.app.ui.parts.str
import com.openselena.libreget.glass.controls.GroupedDivider
import com.openselena.libreget.glass.controls.GroupedRow
import com.openselena.libreget.glass.controls.GroupedSection
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text

@Composable
fun TermsScreen(onBack: () -> Unit) {
  val context = LocalContext.current
  SettingsPage(str(R.string.set_terms), onBack) {
    TermsBlock(header = str(R.string.terms_title), body = str(R.string.terms_text))
    TermsBlock(header = str(R.string.terms_privacy_title), body = str(R.string.terms_privacy_text))
    TermsBlock(header = str(R.string.legal_title), body = str(R.string.legal_text))
    TermsBlock(header = str(R.string.responsibility_title), body = str(R.string.responsibility_text))
    TermsBlock(header = str(R.string.mascot_title), body = str(R.string.mascot_text))
    GroupedSection(header = str(R.string.license_title), footer = str(R.string.license_text)) {
      GroupedRow(
        str(R.string.set_source),
        value = "GPL-3.0",
        sf = Sym.chevronLeftForwardslashChevronRight,
        chevron = true,
        onClick = {
          runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/OpenSelena/libreget"))) }
        },
      )
      GroupedDivider()
      GroupedRow(
        str(R.string.about_report_issue),
        sf = Sym.exclamationmarkCircle,
        chevron = true,
        onClick = {
          runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/OpenSelena/libreget/issues/new/choose"))) }
        },
      )
    }
    Spacer(Modifier.height(8.dp))
  }
}

@Composable
private fun TermsBlock(header: String, body: String) {
  GroupedSection(header = header) {
    Text(
      body,
      style = LibreGetType.subheadline,
      color = Palette.ink2,
      modifier = Modifier
        .fillMaxWidth()
        .padding(horizontal = 16.dp, vertical = 14.dp),
    )
  }
}
