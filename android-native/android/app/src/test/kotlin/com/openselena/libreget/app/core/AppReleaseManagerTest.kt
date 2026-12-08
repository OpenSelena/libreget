package com.openselena.libreget.app.core

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppReleaseManagerTest {

  @Test
  fun parseAnnouncement_acceptsValidPayloadAndIgnoresNullOptionals() {
    val json = JSONObject(
      """
      {
        "id": "ann-1",
        "active": true,
        "title": "Welcome",
        "body": "Notes here",
        "badge": "New",
        "thumbnail": "https://example.com/banner.png",
        "expires_at": null,
        "min_app_version": "1.0.0",
        "highlights": ["Fast", "Local"],
        "cta": { "label": "Open", "url": "https://t.me/openselena" }
      }
      """.trimIndent(),
    )

    val parsed = AppReleaseManager.parseEligibleAnnouncement(
      json = json,
      seenIds = emptySet(),
      currentVersion = "1.0.0",
      nowMs = 1_700_000_000_000L,
    )

    assertNotNull(parsed)
    val info = parsed!!.info
    assertEquals("ann-1", info.id)
    assertEquals("Welcome", info.title)
    assertEquals("Notes here", info.body)
    assertEquals("New", info.badge)
    assertEquals(listOf("Fast", "Local"), info.highlights)
    assertEquals("https://example.com/banner.png", parsed.thumbnailUrl)
    assertEquals("https://t.me/openselena", info.cta?.url)
  }

  @Test
  fun parseAnnouncement_filtersInactiveSeenExpiredAndOldVersions() {
    val base = """{"id":"a1","active":true,"title":"Hello","expires_at":"2026-12-01T00:00:00Z","min_app_version":"1.2.0"}"""

    assertNull(
      AppReleaseManager.parseEligibleAnnouncement(
        JSONObject("""{"id":"a1","active":false,"title":"Hello"}"""),
        emptySet(),
        "2.0.0",
        0L,
      ),
    )
    assertNull(
      AppReleaseManager.parseEligibleAnnouncement(
        JSONObject(base),
        seenIds = setOf("a1"),
        currentVersion = "2.0.0",
        nowMs = 0L,
      ),
    )
    assertNull(
      AppReleaseManager.parseEligibleAnnouncement(
        JSONObject(base),
        seenIds = emptySet(),
        currentVersion = "2.0.0",
        nowMs = Long.MAX_VALUE,
      ),
    )
    assertNull(
      AppReleaseManager.parseEligibleAnnouncement(
        JSONObject(base),
        seenIds = emptySet(),
        currentVersion = "1.1.9",
        nowMs = 0L,
      ),
    )
  }

  @Test
  fun parseAnnouncement_stripsUnsafeSchemes() {
    val json = JSONObject(
      """
      {
        "id": "ann-sec",
        "title": "Security",
        "thumbnail": "file:///etc/passwd",
        "cta": { "label": "Run", "url": "javascript:alert(1)" }
      }
      """.trimIndent(),
    )

    val parsed = AppReleaseManager.parseEligibleAnnouncement(json, emptySet(), "1.0.0", 0L)
    assertNotNull(parsed)
    assertNull(parsed!!.thumbnailUrl)
    assertNull(parsed.info.cta)
  }

  @Test
  fun versionAndTimestampHelpers_handleEdgeCases() {
    assertTrue(AppReleaseManager.compareVersions("v1.2.10", "1.2.2") > 0)
    assertEquals(0, AppReleaseManager.compareVersions("1.0.0", "v1.0.0"))
    assertTrue(AppReleaseManager.compareVersions("1.0.0", "1.0.1") < 0)

    assertNotNull(AppReleaseManager.parseIsoTimestampMs("2026-12-31T23:59:59Z"))
    assertNotNull(AppReleaseManager.parseIsoTimestampMs("2026-12-31T23:59:59+06:00"))
    assertNotNull(AppReleaseManager.parseIsoTimestampMs("2026-12-31"))
    assertNull(AppReleaseManager.parseIsoTimestampMs("not-a-date"))

    assertTrue(AppReleaseManager.isHttpUrl("https://github.com/OpenSelena/libreget"))
    assertFalse(AppReleaseManager.isHttpUrl("content://com.example/item"))
  }

  @Test
  fun formatDebugInfo_includesDiagnosticsWithoutSecrets() {
    val text = AppReleaseManager.formatDebugInfo(
      appVersion = "1.0.0",
      versionCode = 10000,
      androidRelease = "15",
      sdkInt = 35,
      device = "Google Pixel",
      abi = "arm64-v8a",
      ytdlpVersion = "2026.11.18",
      ytdlpSource = "bundled",
      pythonVersion = "3.14.10",
      gallerydlVersion = "1.32.22",
      ffmpegVersion = "9.1",
      quickjsVersion = "bundled",
      proxyMode = "manual",
      customFolderSet = true,
      batteryUnrestricted = true,
    )

    assertTrue(text.contains("LibreGet 1.0.0 (10000)"))
    assertTrue(text.contains("Engine yt-dlp: 2026.11.18 [bundled]"))
    assertTrue(text.contains("Proxy: manual"))
    assertTrue(text.contains("custom SAF folder"))
    assertFalse(text.contains("127.0.0.1"))
  }
}
