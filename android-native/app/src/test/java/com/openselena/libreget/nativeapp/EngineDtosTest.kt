package com.openselena.libreget.nativeapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class EngineDtosTest {
    @Test
    fun decodesRuntimeStatusSnapshotWithUnknownFields() {
        val raw = """
            {
              "platform": "android",
              "version": "1.0.0",
              "pathsInitialized": true,
              "capabilities": {
                "ytdlpReady": true,
                "ffmpegReady": true,
                "ffprobeReady": false,
                "quickjsReady": true,
                "gallerydlReady": false,
                "gallerydlError": "not installed",
                "futureFlag": 42
              },
              "registeredPlatforms": ["youtube", "instagram"]
            }
        """.trimIndent()

        val parsed = EngineJson.decodeFromString<RuntimeStatusSnapshotDto>(raw)
        assertEquals("android", parsed.platform)
        assertTrue(parsed.pathsInitialized)
        assertTrue(parsed.capabilities.ytdlpReady)
        assertEquals("not installed", parsed.capabilities.gallerydlError)
        assertEquals(listOf("youtube", "instagram"), parsed.registeredPlatforms)
    }

    @Test
    fun decodesSnakeCasePlatformDetectionAndSettings() {
        val detectionRaw = """
            {
              "platform": "youtube",
              "supported": true,
              "content_id": "dQw4w9WgXcQ",
              "content_type": "video"
            }
        """.trimIndent()
        val detection = EngineJson.decodeFromString<PlatformDetectionDto>(detectionRaw)
        assertEquals("youtube", detection.platform)
        assertTrue(detection.supported)
        assertEquals("dQw4w9WgXcQ", detection.contentId)
        assertEquals("video", detection.contentType)

        val settingsRaw = """
            {
              "schema_version": 2,
              "onboarding_completed": true,
              "legal_acknowledged": true,
              "download": {
                "default_output_dir": "media://downloads",
                "video_quality": "best"
              }
            }
        """.trimIndent()
        val settings = EngineJson.decodeFromString<AppSettingsSummaryDto>(settingsRaw)
        assertEquals(2, settings.schemaVersion)
        assertTrue(settings.onboardingCompleted)
        assertEquals("media://downloads", settings.download.defaultOutputDir)
    }
}
