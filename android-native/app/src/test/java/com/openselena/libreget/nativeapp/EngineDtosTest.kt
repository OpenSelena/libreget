package com.openselena.libreget.nativeapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class EngineDtosTest {
    @Test
    fun decodesPlatformDetectionSnakeCase() {
        val raw = """
            {"platform":"youtube","supported":true,"content_id":"dQw4w9WgXcQ","content_type":"video"}
        """.trimIndent()
        val parsed = EngineJson.decodeFromString<PlatformDetectionDto>(raw)
        assertEquals("youtube", parsed.platform)
        assertTrue(parsed.supported)
        assertEquals("dQw4w9WgXcQ", parsed.contentId)
        assertEquals("video", parsed.contentType)
    }

    @Test
    fun decodesFullSettingsAndTaggedQueueStatuses() {
        val queueJson = """
            [
              {
                "id": 1,
                "url": "https://youtube.com/watch?v=abc",
                "platform": "youtube",
                "title": "Demo",
                "status": {"type": "Complete", "data": {"success": true}},
                "percent": 100.0,
                "speed_bytes_per_sec": 0.0,
                "downloaded_bytes": 1024
              },
              {
                "id": 2,
                "url": "https://x.com/i/status/99",
                "platform": "twitter",
                "title": "Failed item",
                "status": {"type": "Error", "data": {"message": "HTTP 403", "retryable": true}},
                "percent": 12.5,
                "speed_bytes_per_sec": 0.0,
                "downloaded_bytes": 128
              }
            ]
        """.trimIndent()

        val items = EngineJson.decodeFromString<List<QueueItemDto>>(queueJson)
        assertEquals(2, items.size)
        assertEquals(QueueStatusDto.Complete(success = true), items[0].status)
        assertEquals(QueueStatusDto.Error(message = "HTTP 403", retryable = true), items[1].status)
    }

    @Test
    fun roundTripsRuleConditionAndActions() {
        val rule = RuleDto(
            enabled = true,
            name = "YouTube 1080p",
            whenCondition = RuleConditionDto(kind = "host_is", value = "youtube.com"),
            then = RuleActionsDto(quality = "1080", audioOnly = false),
        )
        val encoded = EngineJson.encodeToString(RuleDto.serializer(), rule)
        assertTrue(encoded.contains("HostIs"))
        val decoded = EngineJson.decodeFromString<RuleDto>(encoded)
        assertEquals(rule, decoded)
    }

    @Test
    fun parsesQrSvgModulesCleanly() {
        val sampleSvg = """
            <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200">
              <rect x="0" y="0" width="200" height="200" fill="#ffffff"/>
              <path d="M10,10h20v20h-20z M40,40h10v10h-10z" fill="#000000"/>
            </svg>
        """.trimIndent()
        val parsed = QrCodeSvgParser.parse(sampleSvg)
        assertNotNull(parsed)
        assertEquals(200f, parsed!!.width, 0.01f)
        assertEquals(2, parsed.darkRects.size)
        assertEquals(SvgRect(10f, 10f, 20f, 20f), parsed.darkRects[0])
        assertEquals(SvgRect(40f, 40f, 10f, 10f), parsed.darkRects[1])
    }
}
