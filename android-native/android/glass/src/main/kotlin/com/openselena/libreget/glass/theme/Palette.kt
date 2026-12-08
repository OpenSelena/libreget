package com.openselena.libreget.glass.theme

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

@Immutable
data class PaletteColors(
  val main: Color,
  val card: Color,
  val well: Color,
  val side: Color,
  val hover: Color,
  val select: Color,
  val line: Color,
  val line2: Color,
  val ink: Color,
  val onInk: Color,
  val ink2: Color,
  val ink3: Color,
  val ink4: Color,
  val accent: Color,
  val accentInk: Color,
  val accentSoft: Color,
  val ok: Color,
  val warn: Color,
  val err: Color,
  val scrim: Color,
  val glassDark: Color,
  val thumb: Color,
)

val LightPalette = PaletteColors(
  main = Color(0xFFF7F7F7),
  card = Color(0xFFFFFFFF),
  well = Color(0xFFF3F3F3),
  side = Color(0xFFEBEBEB),
  hover = Color(0x0B000000),
  select = Color(0x11000000),
  line = Color(0x12000000),
  line2 = Color(0x1F000000),
  ink = Color(0xFF171717),
  onInk = Color.White,
  ink2 = Color(0xFF525252),
  ink3 = Color(0xFF8B8B8B),
  ink4 = Color(0xFFB4B4B4),
  accent = Color(0xFF007AFF),
  accentInk = Color(0xFF0066D6),
  accentSoft = Color(0x1A007AFF),
  ok = Color(0xFF1F8F50),
  warn = Color(0xFFC2660A),
  err = Color(0xFFD6382A),
  scrim = Color(0x808C8C8C),
  glassDark = Color(0xCC1A1A1C),
  thumb = Color(0xFFE6E6E6),
)

val DarkPalette = PaletteColors(
  main = Color(0xFF111113),
  card = Color(0xFF1C1C1F),
  well = Color(0xFF26262A),
  side = Color(0xFF2C2C30),
  hover = Color(0x14FFFFFF),
  select = Color(0x1FFFFFFF),
  line = Color(0x1FFFFFFF),
  line2 = Color(0x33FFFFFF),
  ink = Color(0xFFF5F5F7),
  onInk = Color(0xFF111113),
  ink2 = Color(0xFFB4B4BC),
  ink3 = Color(0xFF8E8E96),
  ink4 = Color(0xFF5C5C64),
  accent = Color(0xFF0A84FF),
  accentInk = Color(0xFF409CFF),
  accentSoft = Color(0x290A84FF),
  ok = Color(0xFF30D158),
  warn = Color(0xFFFF9F0A),
  err = Color(0xFFFF453A),
  scrim = Color(0x99000000),
  glassDark = Color(0xCC1A1A1C),
  thumb = Color(0xFF262629),
)

val LocalPalette = staticCompositionLocalOf { LightPalette }

object Palette {
  val main: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.main
  val card: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.card
  val well: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.well
  val side: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.side
  val hover: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.hover
  val select: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.select
  val line: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.line
  val line2: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.line2
  val ink: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.ink
  val onInk: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.onInk
  val ink2: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.ink2
  val ink3: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.ink3
  val ink4: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.ink4
  val accent: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.accent
  val accentInk: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.accentInk
  val accentSoft: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.accentSoft
  val ok: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.ok
  val warn: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.warn
  val err: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.err
  val scrim: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.scrim
  val glassDark: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.glassDark
  val thumb: Color @Composable @ReadOnlyComposable get() = LocalPalette.current.thumb

  val paper: Color @Composable @ReadOnlyComposable get() = main
  val fill: Color @Composable @ReadOnlyComposable get() = well
  val separator: Color @Composable @ReadOnlyComposable get() = line
  val red: Color @Composable @ReadOnlyComposable get() = err
  val systemRed: Color @Composable @ReadOnlyComposable get() = err
}
