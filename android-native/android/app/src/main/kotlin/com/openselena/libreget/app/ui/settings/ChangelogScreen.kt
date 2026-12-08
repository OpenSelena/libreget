package com.openselena.libreget.app.ui.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.BuildConfig
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.AppReleaseManager
import com.openselena.libreget.app.core.ChangelogState
import com.openselena.libreget.app.core.ReleaseEntry
import com.openselena.libreget.app.ui.parts.LibreGetLogo
import com.openselena.libreget.app.ui.parts.str
import com.openselena.libreget.glass.controls.GroupedSection
import com.openselena.libreget.glass.controls.SecondaryButton
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text

private sealed interface MdBlock {
  data class Heading(val text: String) : MdBlock
  data class Bullet(val text: String) : MdBlock
  data class Paragraph(val text: String) : MdBlock
}

private fun parseChangelogBlocks(body: String): List<MdBlock> {
  val blocks = mutableListOf<MdBlock>()
  for (raw in body.lineSequence()) {
    val line = raw.trim()
    if (line.isEmpty() || line == "---" || line == "***" || line == "___") continue
    when {
      line.startsWith("### ") -> blocks += MdBlock.Heading(line.removePrefix("### ").trim())
      line.startsWith("## ") -> blocks += MdBlock.Heading(line.removePrefix("## ").trim())
      line.startsWith("# ") -> blocks += MdBlock.Heading(line.removePrefix("# ").trim())
      line.startsWith("- ") || line.startsWith("* ") -> blocks += MdBlock.Bullet(line.drop(2).trim())
      else -> blocks += MdBlock.Paragraph(line)
    }
  }
  return blocks
}

internal fun formatInlineMarkdown(raw: String, inkColor: Color = Color(0xFF171717)): AnnotatedString {
  val text = raw.replace(Regex("""\[([^]]+)]\(([^)]+)\)"""), "$1")
  return buildAnnotatedString {
    var i = 0
    while (i < text.length) {
      when {
        text.startsWith("**", i) -> {
          val end = text.indexOf("**", i + 2)
          if (end > i + 2) {
            pushStyle(SpanStyle(fontWeight = FontWeight.SemiBold, color = inkColor))
            append(text.substring(i + 2, end))
            pop()
            i = end + 2
          } else {
            append(text[i])
            i++
          }
        }
        text[i] == '`' -> {
          val end = text.indexOf('`', i + 1)
          if (end > i + 1) {
            pushStyle(SpanStyle(fontFamily = LibreGetType.geistMono, color = inkColor))
            append(text.substring(i + 1, end))
            pop()
            i = end + 1
          } else {
            append(text[i])
            i++
          }
        }
        else -> {
          append(text[i])
          i++
        }
      }
    }
  }
}

@Composable
internal fun ChangelogBodyBlocks(body: String, modifier: Modifier = Modifier) {
  val blocks = parseChangelogBlocks(body)
  val ink = Palette.ink
  Column(modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
    blocks.forEach { block ->
      when (block) {
        is MdBlock.Heading -> {
          Spacer(Modifier.height(2.dp))
          Text(
            formatInlineMarkdown(block.text, ink),
            style = LibreGetType.subheadline.copy(fontWeight = FontWeight.SemiBold),
            color = ink,
          )
        }
        is MdBlock.Bullet -> {
          Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Top) {
            Text("•", style = LibreGetType.footnote, color = Palette.ink3)
            Text(formatInlineMarkdown(block.text, ink), style = LibreGetType.footnote, color = Palette.ink2, modifier = Modifier.weight(1f))
          }
        }
        is MdBlock.Paragraph -> {
          Text(formatInlineMarkdown(block.text, ink), style = LibreGetType.footnote, color = Palette.ink2)
        }
      }
    }
  }
}

@Composable
fun ChangelogScreen(onBack: () -> Unit, demo: Boolean = false) {
  val context = LocalContext.current
  val state by AppReleaseManager.changelog.collectAsState()

  LaunchedEffect(demo) {
    if (!demo) AppReleaseManager.loadChangelog(context)
  }

  SettingsPage(str(R.string.changelog_title), onBack) {
    Column(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
      LibreGetLogo(size = 56.dp)
      Spacer(Modifier.height(10.dp))
      Text("LibreGet ${BuildConfig.VERSION_NAME}", style = LibreGetType.title3.copy(fontWeight = FontWeight.Bold))
      Spacer(Modifier.height(4.dp))
      if (!demo) {
        Spacer(Modifier.height(6.dp))
        SecondaryButton(
          title = str(R.string.changelog_refresh),
          sf = Sym.arrowClockwise,
          compact = true,
          onClick = { AppReleaseManager.loadChangelog(context, forceRefresh = true) },
        )
      }
    }

    if (demo) {
      ReleaseCard(
        ReleaseEntry(
          tag = "v${BuildConfig.VERSION_NAME}",
          version = BuildConfig.VERSION_NAME,
          publishedAt = null,
          body = str(R.string.changelog_fallback),
        ),
      )
      return@SettingsPage
    }

    when (val s = state) {
      is ChangelogState.Idle, is ChangelogState.Loading -> {
        GroupedSection {
          Text(
            str(R.string.changelog_loading),
            style = LibreGetType.body,
            color = Palette.ink3,
            textAlign = TextAlign.Center,
            modifier = Modifier.fillMaxWidth().padding(20.dp),
          )
        }
      }
      is ChangelogState.Error -> {
        GroupedSection {
          Column(Modifier.fillMaxWidth().padding(20.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(s.message, style = LibreGetType.footnote, color = Palette.err, textAlign = TextAlign.Center)
            SecondaryButton(
              title = str(R.string.changelog_refresh),
              sf = Sym.arrowClockwise,
              compact = true,
              onClick = { AppReleaseManager.loadChangelog(context, forceRefresh = true) },
            )
          }
        }
      }
      is ChangelogState.Loaded -> {
        s.entries.forEach { entry ->
          ReleaseCard(entry)
        }
      }
    }
  }
}

@Composable
private fun ReleaseCard(entry: ReleaseEntry) {
  val header = if (entry.publishedAt != null) "${entry.tag} · ${entry.publishedAt}" else entry.tag
  GroupedSection(header = header) {
    ChangelogBodyBlocks(entry.body)
  }
}
