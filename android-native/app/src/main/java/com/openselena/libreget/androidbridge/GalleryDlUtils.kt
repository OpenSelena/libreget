package com.openselena.libreget.androidbridge

import java.util.Locale

data class WheelSpec(
    val packageName: String,
    val version: String,
    val filename: String,
    val url: String,
    val sha256: String,
)

object GalleryDlUtils {
    val REQUIRED_PACKAGES: List<String> = listOf(
        "gallery-dl",
        "requests",
        "urllib3",
        "charset-normalizer",
        "idna",
        "certifi",
    )

    fun parseVersion(stdout: String, stderr: String = ""): String? {
        val primary = stdout.lineSequence()
            .map { it.trim() }
            .firstOrNull { it.isNotEmpty() }
        if (primary != null) return primary
        return stderr.lineSequence()
            .map { it.trim() }
            .firstOrNull { it.isNotEmpty() }
    }

    fun isValidSha256Hex(candidate: String): Boolean {
        if (candidate.length != 64) return false
        return candidate.all { ch ->
            ch in '0'..'9' || ch in 'a'..'f' || ch in 'A'..'F'
        }
    }

    fun isSafeZipEntryPath(entryName: String): Boolean {
        if (entryName.isBlank()) return false
        if (entryName.startsWith("/") || entryName.startsWith("\\")) return false
        if (entryName.contains('\u0000') || entryName.contains('\\')) return false
        val segments = entryName.split('/')
        return segments.none { it == ".." }
    }

    /**
     * Adapts desktop `gallery-dl` CLI flags for Android's `libpython.so -m gallery_dl`:
     * - Replaces `--exec "echo FILE_OK:{_path}"` (which spawns `/bin/sh`, missing on unrooted
     *   Android) with native pure-Python `--Print after:FILE_OK:{_path}`.
     * - Strips desktop-only `--cookies-from-browser` arguments.
     */
    fun prepareGalleryDlArgs(rawArgs: List<String>): List<String> {
        val out = ArrayList<String>(rawArgs.size + 1)
        var i = 0
        var sawEndOfFlags = false
        while (i < rawArgs.size) {
            val arg = rawArgs[i]
            if (arg == "--") {
                sawEndOfFlags = true
                out.add(arg)
                i++
                continue
            }
            if (!sawEndOfFlags) {
                if (arg == "--exec" && i + 1 < rawArgs.size) {
                    val cmd = rawArgs[i + 1]
                    val converted = convertExecCommandToPrint(cmd)
                    if (converted != null) {
                        out.add("--Print")
                        out.add(converted)
                        i += 2
                        continue
                    }
                }
                if (arg.startsWith("--exec=")) {
                    val cmd = arg.removePrefix("--exec=")
                    val converted = convertExecCommandToPrint(cmd)
                    if (converted != null) {
                        out.add("--Print")
                        out.add(converted)
                        i++
                        continue
                    }
                }
                if (arg == "--cookies-from-browser") {
                    i += if (i + 1 < rawArgs.size && rawArgs[i + 1] != "--") 2 else 1
                    continue
                }
                if (arg.startsWith("--cookies-from-browser=")) {
                    i++
                    continue
                }
            }
            out.add(arg)
            i++
        }
        return out
    }

    private fun convertExecCommandToPrint(command: String): String? {
        val trimmed = command.trim()
        if (!trimmed.startsWith("echo ")) return null
        val payload = trimmed.removePrefix("echo ").trim()
        if (payload.isEmpty()) return null
        return "after:$payload"
    }

    @Suppress("UNCHECKED_CAST")
    fun parsePyPiWheelJson(packageName: String, jsonBody: String): WheelSpec? {
        val root = try {
            MiniJsonParser(jsonBody).parseValue() as? Map<String, Any?>
        } catch (_: Throwable) {
            null
        } ?: return null

        val info = root["info"] as? Map<String, Any?> ?: return null
        val version = (info["version"] as? String)?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        val urls = root["urls"] as? List<Any?> ?: return null

        for (item in urls) {
            val map = item as? Map<String, Any?> ?: continue
            val pkgType = map["packagetype"] as? String ?: continue
            val filename = map["filename"] as? String ?: continue
            val url = map["url"] as? String ?: continue
            if (pkgType != "bdist_wheel" || !filename.endsWith("-py3-none-any.whl")) {
                continue
            }
            if (!url.startsWith("https://")) continue
            val digests = map["digests"] as? Map<String, Any?> ?: continue
            val sha256 = (digests["sha256"] as? String)?.trim()?.lowercase(Locale.ROOT) ?: continue
            if (!isValidSha256Hex(sha256)) continue
            return WheelSpec(
                packageName = packageName,
                version = version,
                filename = filename,
                url = url,
                sha256 = sha256,
            )
        }
        return null
    }

    private class MiniJsonParser(private val src: String) {
        private var pos = 0

        fun parseValue(): Any? {
            skipWhitespace()
            if (pos >= src.length) error("Unexpected EOF")
            return when (src[pos]) {
                '{' -> parseObject()
                '[' -> parseArray()
                '"' -> parseString()
                't', 'f' -> parseBoolean()
                'n' -> parseNull()
                else -> parseNumber()
            }
        }

        private fun parseObject(): Map<String, Any?> {
            pos++ // '{'
            val map = LinkedHashMap<String, Any?>()
            skipWhitespace()
            if (pos < src.length && src[pos] == '}') {
                pos++
                return map
            }
            while (pos < src.length) {
                skipWhitespace()
                val key = parseString()
                skipWhitespace()
                if (pos >= src.length || src[pos] != ':') error("Expected ':'")
                pos++
                val value = parseValue()
                map[key] = value
                skipWhitespace()
                if (pos < src.length && src[pos] == ',') {
                    pos++
                    continue
                }
                if (pos < src.length && src[pos] == '}') {
                    pos++
                    return map
                }
                error("Malformed JSON object")
            }
            error("Unterminated JSON object")
        }

        private fun parseArray(): List<Any?> {
            pos++ // '['
            val list = ArrayList<Any?>()
            skipWhitespace()
            if (pos < src.length && src[pos] == ']') {
                pos++
                return list
            }
            while (pos < src.length) {
                list.add(parseValue())
                skipWhitespace()
                if (pos < src.length && src[pos] == ',') {
                    pos++
                    continue
                }
                if (pos < src.length && src[pos] == ']') {
                    pos++
                    return list
                }
                error("Malformed JSON array")
            }
            error("Unterminated JSON array")
        }

        private fun parseString(): String {
            if (src[pos] != '"') error("Expected '\"'")
            pos++
            val sb = StringBuilder()
            while (pos < src.length) {
                val ch = src[pos++]
                if (ch == '"') return sb.toString()
                if (ch == '\\') {
                    if (pos >= src.length) error("Unterminated escape")
                    when (val esc = src[pos++]) {
                        '"', '\\', '/' -> sb.append(esc)
                        'b' -> sb.append('\b')
                        'f' -> sb.append('\u000C')
                        'n' -> sb.append('\n')
                        'r' -> sb.append('\r')
                        't' -> sb.append('\t')
                        'u' -> {
                            val hex = src.substring(pos, pos + 4)
                            pos += 4
                            sb.append(hex.toInt(16).toChar())
                        }
                        else -> error("Invalid escape: \\$esc")
                    }
                } else {
                    sb.append(ch)
                }
            }
            error("Unterminated JSON string")
        }

        private fun parseBoolean(): Boolean {
            return if (src.startsWith("true", pos)) {
                pos += 4
                true
            } else if (src.startsWith("false", pos)) {
                pos += 5
                false
            } else {
                error("Invalid boolean")
            }
        }

        private fun parseNull(): Any? {
            if (!src.startsWith("null", pos)) error("Invalid null")
            pos += 4
            return null
        }

        private fun parseNumber(): Number {
            val start = pos
            while (pos < src.length) {
                val c = src[pos]
                if (c in '0'..'9' || c == '-' || c == '+' || c == '.' || c == 'e' || c == 'E') {
                    pos++
                } else {
                    break
                }
            }
            val raw = src.substring(start, pos)
            return raw.toLongOrNull() ?: raw.toDouble()
        }

        private fun skipWhitespace() {
            while (pos < src.length && src[pos].isWhitespace()) {
                pos++
            }
        }
    }
}
