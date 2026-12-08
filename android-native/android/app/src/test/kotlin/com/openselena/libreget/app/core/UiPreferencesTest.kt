package com.openselena.libreget.app.core

import com.openselena.libreget.glass.theme.ThemeMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Locale

class UiPreferencesTest {

  @Test
  fun themeMode_roundTripsWireValues() {
    assertEquals(ThemeMode.System, ThemeMode.fromWire(null))
    assertEquals(ThemeMode.System, ThemeMode.fromWire(""))
    assertEquals(ThemeMode.System, ThemeMode.fromWire("unknown"))
    assertEquals(ThemeMode.Light, ThemeMode.fromWire("light"))
    assertEquals(ThemeMode.Dark, ThemeMode.fromWire("dark"))
    assertEquals(ThemeMode.System, ThemeMode.fromWire("system"))
  }

  @Test
  fun resolveDarkTheme_respectsModeAndSystemFallback() {
    assertFalse(UiPreferences.resolveDarkTheme(ThemeMode.System, systemDark = false))
    assertTrue(UiPreferences.resolveDarkTheme(ThemeMode.System, systemDark = true))
    assertFalse(UiPreferences.resolveDarkTheme(ThemeMode.Light, systemDark = true))
    assertTrue(UiPreferences.resolveDarkTheme(ThemeMode.Dark, systemDark = false))
  }

  @Test
  fun supportedLanguages_coversDesktopAndRustCoreLocales() {
    val tags = UiPreferences.SUPPORTED_LANGUAGES.map { it.tag }.toSet()
    val desktopLocales = setOf("en", "ru", "el", "pt", "zh", "zh-TW", "ja", "it", "fr", "es", "fa", "lo")
    val rustExtras = setOf("de", "ko")
    assertTrue(tags.containsAll(desktopLocales + rustExtras))
    assertEquals(14, UiPreferences.SUPPORTED_LANGUAGES.size)
  }

  @Test
  fun normalizeLanguageTag_isCaseInsensitiveAndRejectsUnknown() {
    assertEquals("", UiPreferences.normalizeLanguageTag(null))
    assertEquals("", UiPreferences.normalizeLanguageTag("   "))
    assertEquals("", UiPreferences.normalizeLanguageTag("xx"))
    assertEquals("zh-TW", UiPreferences.normalizeLanguageTag("zh-tw"))
    assertEquals("pt", UiPreferences.normalizeLanguageTag(" PT "))
    assertEquals("fa", UiPreferences.normalizeLanguageTag("FA"))
  }

  @Test
  fun resolveJavaLocale_mapsExpectedLocales() {
    assertNull(UiPreferences.resolveJavaLocale(""))
    assertEquals(Locale.SIMPLIFIED_CHINESE, UiPreferences.resolveJavaLocale("zh"))
    assertEquals(Locale.TRADITIONAL_CHINESE, UiPreferences.resolveJavaLocale("zh-TW"))
    assertEquals(Locale("pt", "BR"), UiPreferences.resolveJavaLocale("pt"))
    assertEquals(Locale("fa"), UiPreferences.resolveJavaLocale("fa"))
    assertEquals(Locale.ENGLISH, UiPreferences.resolveJavaLocale("en"))
  }

  @Test
  fun rustLanguageCode_mapsExplicitAndSystemFallback() {
    assertEquals("zh-CN", UiPreferences.rustLanguageCode("zh", Locale.US))
    assertEquals("zh-TW", UiPreferences.rustLanguageCode("zh-TW", Locale.US))
    assertEquals("ja", UiPreferences.rustLanguageCode("ja", Locale.US))
    assertEquals("de", UiPreferences.rustLanguageCode("de", Locale.US))
    assertEquals("en", UiPreferences.rustLanguageCode("fa", Locale.US))
    assertEquals("zh-TW", UiPreferences.rustLanguageCode("", Locale.TAIWAN))
    assertEquals("zh-CN", UiPreferences.rustLanguageCode("", Locale.SIMPLIFIED_CHINESE))
    assertEquals("fr", UiPreferences.rustLanguageCode("", Locale.FRANCE))
    assertEquals("", UiPreferences.rustLanguageCode("", Locale("ru", "RU")))
  }
}
