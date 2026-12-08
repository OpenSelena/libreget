package com.openselena.libreget.app.ui.parts

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OnlineSearchTest {

  @Test
  fun isOnlineSearchQuery_acceptsKeywordsAndRejectsUrlsOrShortQueries() {
    assertTrue(isOnlineSearchQuery("Mantra"))
    assertTrue(isOnlineSearchQuery("JENNIE Mantra"))
    assertTrue(isOnlineSearchQuery("mv"))
    assertFalse(isOnlineSearchQuery(""))
    assertFalse(isOnlineSearchQuery("a"))
    assertFalse(isOnlineSearchQuery("https://www.youtube.com/watch?v=bNKdlnoAqIs"))
    assertFalse(isOnlineSearchQuery("youtu.be/bNKdlnoAqIs"))
    assertFalse(isOnlineSearchQuery("www.tiktok.com/@user/video/123"))
    assertFalse(isOnlineSearchQuery("magnet:?xt=urn:btih:123456"))
  }
}
