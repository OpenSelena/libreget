package com.openselena.libreget.androidbridge

internal object ProcessCommandUtils {
    private val VERSION_PATTERN = Regex("""\b(?:ffmpeg|ffprobe)\s+version\s+([^\s]+)""", RegexOption.IGNORE_CASE)

    fun parseVersionOutput(tool: String, stdout: String, stderr: String = ""): String? {
        val combined = sequenceOf(stdout, stderr)
            .filter { it.isNotBlank() }
            .joinToString("\n")
        if (combined.isBlank()) return null

        if (tool == "ffmpeg" || tool == "ffprobe") {
            val match = VERSION_PATTERN.find(combined)
            if (match != null) {
                return match.groupValues.getOrNull(1)?.trim()?.takeIf { it.isNotEmpty() }
            }
            val firstLine = combined.lineSequence().firstOrNull { it.isNotBlank() } ?: return null
            return firstLine.trim().split(Regex("\\s+")).getOrNull(2)?.takeIf { it.isNotEmpty() }
        }

        return combined.lineSequence()
            .map { it.trim() }
            .firstOrNull { it.isNotEmpty() }
    }

    fun hasExplicitJsRuntimeFlag(args: List<String>): Boolean {
        return args.any { arg ->
            arg == "--js-runtimes" ||
                arg.startsWith("--js-runtimes=") ||
                arg == "--no-js-runtimes"
        }
    }

    fun isVersionOnlyInvocation(args: List<String>): Boolean {
        return args.size == 1 && (args[0] == "--version" || args[0] == "-version")
    }

    fun prepareYtdlpArgs(
        rawArgs: List<String>,
        ffmpegLocation: String?,
        ffmpegPlaceholderPath: String?,
        jsRuntimeSpec: String?,
    ): List<String> {
        val cmd = ArrayList<String>(rawArgs.size + 4)
        var hasFfmpegLoc = false
        var i = 0
        while (i < rawArgs.size) {
            val arg = rawArgs[i]
            if (arg == "--ffmpeg-location" && i + 1 < rawArgs.size && rawArgs[i + 1] == "ffmpeg") {
                val resolved = ffmpegLocation ?: ffmpegPlaceholderPath
                if (!resolved.isNullOrBlank()) {
                    cmd.add(arg)
                    cmd.add(resolved)
                }
                hasFfmpegLoc = true
                i += 2
                continue
            }
            if (arg == "--ffmpeg-location" || arg.startsWith("--ffmpeg-location=")) {
                hasFfmpegLoc = true
            }
            cmd.add(arg)
            i++
        }

        val versionOnly = isVersionOnlyInvocation(rawArgs)
        if (!versionOnly) {
            if (!hasFfmpegLoc) {
                val resolved = ffmpegLocation ?: ffmpegPlaceholderPath
                if (!resolved.isNullOrBlank()) {
                    cmd.add(0, "--ffmpeg-location")
                    cmd.add(1, resolved)
                }
            }
            if (!jsRuntimeSpec.isNullOrBlank() && !hasExplicitJsRuntimeFlag(cmd)) {
                cmd.add(0, "--js-runtimes")
                cmd.add(1, jsRuntimeSpec)
            }
        }
        return cmd
    }

    fun extractUrlFromShareText(raw: String?): String? {
        val trimmed = raw?.trim().orEmpty()
        if (trimmed.isEmpty()) return null
        if (trimmed.startsWith("magnet:") || trimmed.startsWith("p2p:")) {
            return trimmed
        }
        val trimChars = charArrayOf('<', '>', '"', '\'', '(', ')', ',', ';')
        for (token in trimmed.split(Regex("\\s+"))) {
            val candidate = token.trim(*trimChars)
            if (
                candidate.startsWith("https://") ||
                candidate.startsWith("http://") ||
                candidate.startsWith("libreget://") ||
                candidate.startsWith("magnet:")
            ) {
                return candidate
            }
        }
        return null
    }
}
