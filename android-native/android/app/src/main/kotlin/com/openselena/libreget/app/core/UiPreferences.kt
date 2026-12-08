package com.openselena.libreget.app.core

import android.content.Context
import android.content.SharedPreferences
import android.content.res.Configuration
import android.content.res.Resources
import androidx.core.content.edit
import com.openselena.libreget.glass.theme.ThemeMode
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.util.Locale

data class AppLanguageOption(val tag: String, val nativeName: String)

object UiPreferences {
  private const val PREFS = "ui"
  private const val KEY_THEME = "theme_mode"
  private const val KEY_LANGUAGE = "app_language"

  val SUPPORTED_LANGUAGES = listOf(
    AppLanguageOption("en", "English"),
    AppLanguageOption("zh", "简体中文"),
    AppLanguageOption("zh-TW", "繁體中文"),
    AppLanguageOption("pt", "Português"),
    AppLanguageOption("es", "Español"),
    AppLanguageOption("fr", "Français"),
    AppLanguageOption("it", "Italiano"),
    AppLanguageOption("de", "Deutsch"),
    AppLanguageOption("ru", "Русский"),
    AppLanguageOption("ja", "日本語"),
    AppLanguageOption("ko", "한국어"),
    AppLanguageOption("el", "Ελληνικά"),
    AppLanguageOption("fa", "فارسی"),
    AppLanguageOption("lo", "ລາວ"),
  )

  private var prefs: SharedPreferences? = null

  private val _themeMode = MutableStateFlow(ThemeMode.System)
  val themeMode: StateFlow<ThemeMode> = _themeMode.asStateFlow()

  private val _languageTag = MutableStateFlow("")
  val languageTag: StateFlow<String> = _languageTag.asStateFlow()

  fun init(context: Context) {
    if (prefs != null) return
    val pCtx = context.applicationContext ?: context
    val p = pCtx.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    prefs = p
    _themeMode.value = ThemeMode.fromWire(p.getString(KEY_THEME, null))
    _languageTag.value = normalizeLanguageTag(p.getString(KEY_LANGUAGE, null))
  }

  fun setThemeMode(context: Context, mode: ThemeMode) {
    init(context)
    _themeMode.value = mode
    prefs?.edit { putString(KEY_THEME, mode.wire) }
  }

  fun setLanguageTag(context: Context, tag: String) {
    init(context)
    val clean = normalizeLanguageTag(tag)
    _languageTag.value = clean
    prefs?.edit { putString(KEY_LANGUAGE, clean) }
  }

  fun currentLanguageTag(): String = _languageTag.value

  fun wrapContext(base: Context): Context {
    init(base)
    val sysLocale = systemLocale()
    val target = resolveJavaLocale(_languageTag.value) ?: run {
      Locale.setDefault(sysLocale)
      return base
    }
    Locale.setDefault(target)
    val cfg = Configuration(base.resources.configuration).apply {
      setLocale(target)
      setLayoutDirection(target)
    }
    return base.createConfigurationContext(cfg)
  }

  fun systemLocale(): Locale =
    Resources.getSystem().configuration.locales[0] ?: Locale.getDefault()

  internal fun normalizeLanguageTag(raw: String?): String {
    val trimmed = raw?.trim().orEmpty()
    if (trimmed.isEmpty()) return ""
    return SUPPORTED_LANGUAGES.firstOrNull { it.tag.equals(trimmed, ignoreCase = true) }?.tag ?: ""
  }

  internal fun resolveDarkTheme(mode: ThemeMode, systemDark: Boolean): Boolean = when (mode) {
    ThemeMode.System -> systemDark
    ThemeMode.Light -> false
    ThemeMode.Dark -> true
  }

  internal fun resolveJavaLocale(tag: String): Locale? = when (normalizeLanguageTag(tag)) {
    "" -> null
    "zh" -> Locale.SIMPLIFIED_CHINESE
    "zh-TW" -> Locale.TRADITIONAL_CHINESE
    "pt" -> Locale("pt", "BR")
    "en" -> Locale.ENGLISH
    "ja" -> Locale.JAPANESE
    "ko" -> Locale.KOREAN
    "fr" -> Locale.FRENCH
    "it" -> Locale.ITALIAN
    "de" -> Locale.GERMAN
    else -> Locale(tag)
  }

  internal fun rustLanguageCode(tag: String, defaultLocale: Locale = systemLocale()): String {
    val clean = normalizeLanguageTag(tag)
    if (clean.isEmpty()) {
      return when (defaultLocale.language) {
        "zh" -> if (defaultLocale.script == "Hant" || defaultLocale.country in setOf("TW", "HK", "MO")) "zh-TW" else "zh-CN"
        "en", "ja", "ko", "es", "fr", "de" -> defaultLocale.language
        else -> ""
      }
    }
    return when (clean) {
      "zh" -> "zh-CN"
      "zh-TW" -> "zh-TW"
      "en", "ja", "ko", "es", "fr", "de" -> clean
      else -> "en"
    }
  }
}
