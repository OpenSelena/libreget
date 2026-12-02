package com.openselena.libreget.androidbridge

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ProcessCommandUtilsTest {
    @Test
    fun parsesFfmpegVersionAcrossBannerFormats() {
        val standard = "ffmpeg version n7.1-Android Copyright (c) 2000-2024 the FFmpeg developers\nbuilt with Android NDK"
        assertEquals("n7.1-Android", ProcessCommandUtils.parseVersionOutput("ffmpeg", standard))

        val stderrOnly = "ffprobe version 6.1.2-static http://ffmpeg.org"
        assertEquals("6.1.2-static", ProcessCommandUtils.parseVersionOutput("ffprobe", "", stderrOnly))

        assertEquals("2026.03.17", ProcessCommandUtils.parseVersionOutput("yt-dlp", "\n 2026.03.17 \n"))
        assertNull(ProcessCommandUtils.parseVersionOutput("ffmpeg", "   \n  "))
    }

    @Test
    fun injectsFfmpegLocationAndQuickJsRuntimeWhenAbsent() {
        val args = ProcessCommandUtils.prepareYtdlpArgs(
            rawArgs = listOf("-f", "bv*+ba/b", "https://youtube.com/watch?v=123"),
            ffmpegLocation = "/data/user/0/pkg/no_backup/youtubedl-android/libreget-bin",
            ffmpegPlaceholderPath = "/data/app/lib/arm64/libffmpeg.so",
            jsRuntimeSpec = "quickjs:/data/user/0/pkg/no_backup/youtubedl-android/libreget-bin/qjs",
        )
        assertTrue(args.contains("--ffmpeg-location"))
        assertTrue(args.contains("--js-runtimes"))
        assertEquals(
            "quickjs:/data/user/0/pkg/no_backup/youtubedl-android/libreget-bin/qjs",
            args[args.indexOf("--js-runtimes") + 1],
        )
        assertEquals("https://youtube.com/watch?v=123", args.last())
    }

    @Test
    fun replacesPlaceholderAndSkipsVersionCheckInjection() {
        val replaced = ProcessCommandUtils.prepareYtdlpArgs(
            rawArgs = listOf("--ffmpeg-location", "ffmpeg", "https://example.com/v"),
            ffmpegLocation = "/tmp/libreget-bin",
            ffmpegPlaceholderPath = null,
            jsRuntimeSpec = null,
        )
        assertEquals(listOf("--ffmpeg-location", "/tmp/libreget-bin", "https://example.com/v"), replaced)

        val versionOnly = ProcessCommandUtils.prepareYtdlpArgs(
            rawArgs = listOf("--version"),
            ffmpegLocation = "/tmp/libreget-bin",
            ffmpegPlaceholderPath = null,
            jsRuntimeSpec = "quickjs:/tmp/qjs",
        )
        assertEquals(listOf("--version"), versionOnly)
    }

    @Test
    fun detectsExplicitJsRuntimeFlagAndExtractsShareUrls() {
        assertTrue(ProcessCommandUtils.hasExplicitJsRuntimeFlag(listOf("--no-js-runtimes")))
        assertTrue(ProcessCommandUtils.hasExplicitJsRuntimeFlag(listOf("--js-runtimes=deno:/bin/deno")))
        assertFalse(ProcessCommandUtils.hasExplicitJsRuntimeFlag(listOf("--format", "best")))

        assertEquals(
            "https://youtu.be/dQw4w9WgXcQ?si=abc",
            ProcessCommandUtils.extractUrlFromShareText("Watch this: <https://youtu.be/dQw4w9WgXcQ?si=abc>"),
        )
        assertEquals(
            "magnet:?xt=urn:btih:abcdef",
            ProcessCommandUtils.extractUrlFromShareText("magnet:?xt=urn:btih:abcdef"),
        )
        assertNull(ProcessCommandUtils.extractUrlFromShareText("no links here"))
    }
}
