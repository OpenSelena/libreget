package com.openselena.libreget.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class LinkExtractTest {

  @Test
  fun extractClipboardLink_extractsUrlFromShareTextAndTrimsPunctuation() {
    assertEquals(
      "https://www.tiktok.com/@user/photo/768734002",
      extractClipboardLink("Look at this post https://www.tiktok.com/@user/photo/768734002。"),
    )
    assertEquals(
      "https://x.com/user/status/2065377296509469016",
      extractClipboardLink("Check this out: https://x.com/user/status/2065377296509469016)"),
    )
    assertEquals(
      "example.com/video",
      extractClipboardLink("  example.com/video  "),
    )
    assertNull(extractClipboardLink("hello world not a url"))
    assertNull(extractClipboardLink("   "))
  }

  @Test
  fun looksLikeLink_matchesUrlsAndRejectsProse() {
    assertTrue(looksLikeLink("https://youtu.be/dQw4w9WgXcQ"))
    assertTrue(looksLikeLink("www.example.com/clip.mp4"))
    assertFalse(looksLikeLink("caption before https://youtu.be/dQw4w9WgXcQ"))
  }
}
