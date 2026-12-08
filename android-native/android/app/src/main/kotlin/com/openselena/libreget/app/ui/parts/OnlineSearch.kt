package com.openselena.libreget.app.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.R
import com.openselena.libreget.app.looksLikeLink
import com.openselena.libreget.glass.controls.Radius
import com.openselena.libreget.glass.controls.cardShadow
import com.openselena.libreget.glass.icons.Icon
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text
import com.openselena.libreget.glass.theme.monospacedDigit
import com.openselena.libreget.glass.theme.weight
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import uniffi.libreget_mobile.CancelToken
import uniffi.libreget_mobile.MobileException

@Immutable
data class OnlineHit(
  val id: String,
  val title: String,
  val url: String,
  val channel: String,
  val duration: String,
  val thumb: String?,
  val platform: String = "youtube",
)

sealed interface OnlineSearchState {
  data object Idle : OnlineSearchState
  data object Loading : OnlineSearchState
  data class Results(
    val hits: List<OnlineHit>,
    val loadingMore: Boolean = false,
    val canLoadMore: Boolean = false,
  ) : OnlineSearchState
  data object Empty : OnlineSearchState
  data class Error(val message: String) : OnlineSearchState
}

internal fun isOnlineSearchQuery(raw: String): Boolean {
  val trimmed = raw.trim()
  if (trimmed.length < 2) return false
  if ("://" in trimmed || trimmed.startsWith("magnet:", ignoreCase = true)) return false
  return !looksLikeLink(trimmed)
}

@Composable
fun rememberOnlineSearch(
  query: String,
  enabled: Boolean,
  demo: Boolean = false,
  searchFn: (suspend (query: String, maxResults: Int, cancel: CancelToken) -> List<OnlineHit>)? = null,
  debounceMs: Long = 550L,
  triggerSeq: Int = 0,
  maxResults: Int = 15,
): OnlineSearchState {
  var state by remember { mutableStateOf<OnlineSearchState>(OnlineSearchState.Idle) }
  var handledSeq by remember { mutableIntStateOf(0) }
  var lastQuery by remember { mutableStateOf("") }
  val q = query.trim()

  LaunchedEffect(enabled, q, triggerSeq, maxResults, demo, searchFn) {
    val immediate = triggerSeq != handledSeq
    handledSeq = triggerSeq
    if (!enabled || !isOnlineSearchQuery(q) || (!demo && searchFn == null)) {
      state = OnlineSearchState.Idle
      lastQuery = q
      return@LaunchedEffect
    }
    val existing = (state as? OnlineSearchState.Results)?.takeIf { lastQuery == q }
    state = existing?.copy(loadingMore = true) ?: OnlineSearchState.Loading
    lastQuery = q
    if (!immediate && existing == null) delay(debounceMs)
    val token = CancelToken()
    try {
      val hits = if (demo) {
        demoOnlineHits(q)
      } else {
        val fn = searchFn ?: return@LaunchedEffect
        withContext(Dispatchers.IO) { fn(q, maxResults, token) }
      }
      val canLoadMore = !demo && hits.size >= maxResults && maxResults < 50
      state = if (hits.isEmpty()) OnlineSearchState.Empty else OnlineSearchState.Results(hits, loadingMore = false, canLoadMore = canLoadMore)
    } catch (c: CancellationException) {
      token.cancel()
      throw c
    } catch (e: MobileException.Failed) {
      if (e.detail.code != "cancelled") {
        state = OnlineSearchState.Error(e.detail.message.ifBlank { Str.get(R.string.search_online_error) })
      }
    } catch (t: Throwable) {
      state = OnlineSearchState.Error(t.message?.takeIf { it.isNotBlank() } ?: Str.get(R.string.search_online_error))
    } finally {
      token.cancel()
    }
  }
  return state
}

private fun demoOnlineHits(query: String): List<OnlineHit> {
  val sample = listOf(
    OnlineHit("demo-1", "Sintel - Open Movie Trailer", "https://www.youtube.com/watch?v=eRsGyueVLvQ", "Blender Foundation", "0:52", "still:sintel_1", "youtube"),
    OnlineHit("demo-2", "Big Buck Bunny 60fps", "https://www.youtube.com/watch?v=aqz-KE-bpKQ", "Blender Foundation", "10:34", "still:bbb_frank", "youtube"),
  )
  return sample.filter { it.title.contains(query, ignoreCase = true) || it.channel.contains(query, ignoreCase = true) }
    .ifEmpty { sample.take(1) }
}

@Composable
fun OnlineResultsCard(
  hits: List<OnlineHit>,
  onPick: (OnlineHit) -> Unit,
  modifier: Modifier = Modifier,
  canLoadMore: Boolean = false,
  loadingMore: Boolean = false,
  onLoadMore: (() -> Unit)? = null,
) {
  Column(modifier.fillMaxWidth().cardShadow().clip(RoundedCornerShape(Radius.lg)).background(Palette.card)) {
    hits.forEachIndexed { i, hit ->
      if (i > 0) Box(Modifier.padding(start = 88.dp).fillMaxWidth().height(0.5.dp).background(Palette.line2))
      OnlineHitRow(hit) { onPick(hit) }
    }
    if (canLoadMore && onLoadMore != null) {
      Box(Modifier.fillMaxWidth().height(0.5.dp).background(Palette.line2))
      Row(
        Modifier
          .fillMaxWidth()
          .clickable(enabled = !loadingMore, role = Role.Button, onClick = onLoadMore)
          .padding(vertical = 13.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
      ) {
        Text(
          if (loadingMore) Str.get(R.string.search_online_loading) else Str.get(R.string.search_load_more),
          style = LibreGetType.subheadline.weight(FontWeight.Medium),
          color = if (loadingMore) Palette.ink3 else Palette.accentInk,
        )
      }
    }
  }
}

@Composable
fun OnlineStatusCard(text: String, isError: Boolean = false, modifier: Modifier = Modifier) {
  Row(
    modifier
      .fillMaxWidth()
      .cardShadow()
      .clip(RoundedCornerShape(Radius.lg))
      .background(Palette.card)
      .padding(horizontal = 14.dp, vertical = 14.dp),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(10.dp),
  ) {
    Icon(
      if (isError) Sym.exclamationmarkCircle else Sym.magnifyingglass,
      size = 16.dp,
      tint = if (isError) Palette.warn else Palette.ink3,
    )
    Text(
      text,
      style = LibreGetType.subheadline,
      color = if (isError) Palette.warn else Palette.ink3,
      maxLines = 2,
      overflow = TextOverflow.Ellipsis,
    )
  }
}

@Composable
private fun OnlineHitRow(hit: OnlineHit, onClick: () -> Unit) {
  Row(
    Modifier
      .fillMaxWidth()
      .clickable(role = Role.Button, onClick = onClick)
      .padding(horizontal = 12.dp, vertical = 10.dp)
      .semantics(mergeDescendants = true) {},
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(12.dp),
  ) {
    val cover = Modifier.width(64.dp).height(36.dp)
    Thumb(hit.thumb, cover, dur = hit.duration, plat = hit.platform, corner = 6.dp)
    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
      Text(
        hit.title,
        style = LibreGetType.subheadline.weight(FontWeight.Medium),
        color = Palette.ink,
        maxLines = 2,
        overflow = TextOverflow.Ellipsis,
      )
      Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
        SiteMark(hit.platform, size = 12.dp)
        Text(
          dotJoin(hit.channel, hit.duration),
          style = LibreGetType.footnote.monospacedDigit(),
          color = Palette.ink3,
          maxLines = 1,
          overflow = TextOverflow.Ellipsis,
        )
      }
    }
    Icon(Sym.arrowDownCircle, size = 18.dp, tint = Palette.ink3)
  }
}
