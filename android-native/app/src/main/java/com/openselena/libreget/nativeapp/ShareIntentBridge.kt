package com.openselena.libreget.nativeapp

import android.content.Intent
import com.openselena.libreget.androidbridge.ProcessCommandUtils
import java.net.URLDecoder

data class IncomingSharePayload(
    val primaryUrl: String,
    val allUrls: List<String>,
    val isQuickDownload: Boolean,
    val subject: String?,
)

object ShareIntentBridge {
    private val URL_REGEX = Regex("""(?:https?://|magnet:\?xt=|p2p:)[^\s<>"')]+""", RegexOption.IGNORE_CASE)

    fun extractAllUrls(raw: String?): List<String> {
        val text = raw?.trim().orEmpty()
        if (text.isEmpty()) return emptyList()

        val found = LinkedHashSet<String>()
        ProcessCommandUtils.extractUrlFromShareText(text)?.let { primary ->
            normalizeIncomingUrl(primary)?.let { found.add(it) }
        }
        for (match in URL_REGEX.findAll(text)) {
            val cleaned = match.value.trimEnd('.', ',', ';', ')', '>', '"', '\'')
            normalizeIncomingUrl(cleaned)?.let { found.add(it) }
        }
        return found.toList()
    }

    fun normalizeIncomingUrl(raw: String?): String? {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) return null
        if (trimmed.startsWith("libreget://", ignoreCase = true)) {
            return parseDeepLink(trimmed)
        }
        if (
            trimmed.startsWith("https://", ignoreCase = true) ||
            trimmed.startsWith("http://", ignoreCase = true) ||
            trimmed.startsWith("magnet:", ignoreCase = true) ||
            trimmed.startsWith("p2p:", ignoreCase = true)
        ) {
            return trimmed
        }
        return null
    }

    fun parseDeepLink(rawUri: String?): String? {
        val raw = rawUri?.trim().orEmpty()
        if (!raw.startsWith("libreget://", ignoreCase = true)) return null
        val query = raw.substringAfter('?', "")
        if (query.isEmpty()) return null
        for (pair in query.split('&')) {
            val eq = pair.indexOf('=')
            if (eq <= 0) continue
            val key = pair.substring(0, eq).lowercase()
            if (key == "url" || key == "target" || key == "uri") {
                val value = pair.substring(eq + 1)
                val decoded = try {
                    URLDecoder.decode(value, "UTF-8")
                } catch (_: Throwable) {
                    value
                }
                val trimmed = decoded.trim()
                if (trimmed.isNotEmpty() && !trimmed.startsWith("libreget://", ignoreCase = true)) {
                    return trimmed
                }
            }
        }
        return null
    }

    fun parseIntent(intent: Intent?): IncomingSharePayload? {
        if (intent == null) return null
        val quickAlias = intent.component?.className?.endsWith("QuickDownloadShareAlias") == true

        val extraOpenUrl = intent.getStringExtra(EXTRA_INCOMING_URL)?.let(::normalizeIncomingUrl)
        if (extraOpenUrl != null) {
            return IncomingSharePayload(
                primaryUrl = extraOpenUrl,
                allUrls = listOf(extraOpenUrl),
                isQuickDownload = quickAlias,
                subject = null,
            )
        }

        val action = intent.action.orEmpty()
        val urls = LinkedHashSet<String>()
        when (action) {
            Intent.ACTION_VIEW -> {
                val dataStr = intent.dataString
                normalizeIncomingUrl(dataStr)?.let { urls.add(it) }
            }
            Intent.ACTION_SEND -> {
                intent.getStringExtra(Intent.EXTRA_TEXT)?.let { urls.addAll(extractAllUrls(it)) }
                if (urls.isEmpty()) {
                    intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()?.let {
                        urls.addAll(extractAllUrls(it))
                    }
                }
                if (urls.isEmpty()) {
                    intent.getStringExtra(Intent.EXTRA_SUBJECT)?.let { urls.addAll(extractAllUrls(it)) }
                }
            }
            Intent.ACTION_SEND_MULTIPLE -> {
                intent.getStringArrayListExtra(Intent.EXTRA_TEXT)?.forEach { item ->
                    urls.addAll(extractAllUrls(item))
                }
                intent.getCharSequenceArrayListExtra(Intent.EXTRA_TEXT)?.forEach { item ->
                    urls.addAll(extractAllUrls(item?.toString()))
                }
            }
        }

        val list = urls.toList()
        if (list.isEmpty()) return null
        return IncomingSharePayload(
            primaryUrl = list.first(),
            allUrls = list,
            isQuickDownload = quickAlias,
            subject = intent.getStringExtra(Intent.EXTRA_SUBJECT)?.takeIf { it.isNotBlank() },
        )
    }

    const val EXTRA_INCOMING_URL = "com.openselena.libreget.EXTRA_INCOMING_URL"
}
