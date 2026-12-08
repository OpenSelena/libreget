@file:OptIn(ExperimentalLayoutApi::class)

package com.openselena.libreget.app.ui.settings

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.AnnouncementInfo
import com.openselena.libreget.app.ui.parts.rememberCover
import com.openselena.libreget.app.ui.parts.str
import com.openselena.libreget.glass.controls.PrimaryButton
import com.openselena.libreget.glass.controls.Radius
import com.openselena.libreget.glass.controls.SecondaryButton
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.overlay.GlassSheet
import com.openselena.libreget.glass.overlay.SheetDetent
import com.openselena.libreget.glass.overlay.SheetHeader
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text

@Composable
fun AnnouncementSheet(
  visible: Boolean,
  item: AnnouncementInfo?,
  onDismiss: () -> Unit,
) {
  val context = LocalContext.current
  var shown by remember { mutableStateOf(item) }
  if (item != null) shown = item
  val navBottom = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
  GlassSheet(
    isPresented = visible && shown != null,
    onDismiss = onDismiss,
    detents = listOf(SheetDetent.Medium, SheetDetent.Large),
    initialDetent = SheetDetent.Large,
    header = {
      SheetHeader(
        title = str(R.string.announcement_sheet_title),
        onClose = onDismiss,
      )
    },
  ) {
    val active = shown ?: return@GlassSheet
    val cover = rememberCover(active.thumbnailPath, maxSide = 1080)
    Column(
      Modifier
        .fillMaxWidth()
        .verticalScroll(rememberScrollState())
        .padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = navBottom + 20.dp),
      verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
      if (cover.image != null) {
        Image(
          bitmap = cover.image,
          contentDescription = active.title,
          contentScale = ContentScale.Crop,
          modifier = Modifier
            .fillMaxWidth()
            .aspectRatio(16f / 9f)
            .clip(RoundedCornerShape(Radius.lg))
            .background(Palette.thumb)
            .border(0.5.dp, Palette.line, RoundedCornerShape(Radius.lg)),
        )
      }
      if (!active.badge.isNullOrBlank()) {
        Row(
          verticalAlignment = Alignment.CenterVertically,
          horizontalArrangement = Arrangement.spacedBy(6.dp),
          modifier = Modifier
            .clip(CircleShape)
            .background(Palette.accentSoft)
            .padding(horizontal = 10.dp, vertical = 4.dp),
        ) {
          Box(Modifier.size(6.dp).clip(CircleShape).background(Palette.accent))
          Text(
            active.badge,
            style = LibreGetType.caption.copy(fontWeight = FontWeight.Medium),
            color = Palette.accentInk,
          )
        }
      }
      Text(
        active.title,
        style = LibreGetType.title3,
        color = Palette.ink,
      )
      if (active.body.isNotBlank()) {
        Text(
          active.body,
          style = LibreGetType.subheadline,
          color = Palette.ink2,
        )
      }
      if (active.highlights.isNotEmpty()) {
        FlowRow(
          horizontalArrangement = Arrangement.spacedBy(8.dp),
          verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
          active.highlights.forEach { chip ->
            Text(
              chip,
              style = LibreGetType.footnote.copy(fontWeight = FontWeight.Medium),
              color = Palette.ink2,
              modifier = Modifier
                .clip(RoundedCornerShape(Radius.sm))
                .background(Palette.well)
                .border(0.5.dp, Palette.line, RoundedCornerShape(Radius.sm))
                .padding(horizontal = 10.dp, vertical = 5.dp),
            )
          }
        }
      }
      Spacer(Modifier.height(2.dp))
      if (active.cta != null) {
        PrimaryButton(
          title = active.cta.label,
          sf = Sym.arrowUpForwardApp,
          modifier = Modifier.fillMaxWidth(),
          onClick = {
            runCatching {
              context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(active.cta.url)))
            }
            onDismiss()
          },
        )
      }
      SecondaryButton(
        title = str(R.string.announcement_dismiss),
        modifier = Modifier.fillMaxWidth(),
        onClick = onDismiss,
      )
      Spacer(Modifier.height(6.dp))
    }
  }
}
