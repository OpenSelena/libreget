package com.openselena.libreget.nativeapp

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ShareIntentBridgeTest {
    @Test
    fun extractsMultipleUrlsFromSharedCaption() {
        val shared = """
            Check these out:
            https://www.youtube.com/watch?v=dQw4w9WgXcQ
            and https://x.com/user/status/1234567890
        """.trimIndent()

        val urls = ShareIntentBridge.extractAllUrls(shared)
        assertEquals(
            listOf(
                "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
                "https://x.com/user/status/1234567890",
            ),
            urls,
        )
    }

    @Test
    fun decodesLibreGetDeepLinks() {
        val link = "libreget://download?url=https%3A%2F%2Fvimeo.com%2F123456"
        assertEquals("https://vimeo.com/123456", ShareIntentBridge.parseDeepLink(link))
        assertEquals("https://vimeo.com/123456", ShareIntentBridge.normalizeIncomingUrl(link))
        assertNull(ShareIntentBridge.parseDeepLink("libreget://open"))
    }
}
