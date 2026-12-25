package com.openselena.libreget.app.ui.parts

import com.openselena.libreget.app.ui.downloads.platOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class PartsSiteMapTest {

  @Test
  fun siteRes_mapsAllTwelveSupportedLoginSitesToUniqueDrawables() {
    val siteIds = listOf(
      "youtube",
      "bilibili",
      "x",
      "instagram",
      "douyin",
      "tiktok",
      "facebook",
      "twitch",
      "reddit",
      "niconico",
      "xiaohongshu",
      "radiojavan",
    )
    val resolved = siteIds.mapNotNull { id ->
      val res = siteRes(id)
      assertNotNull("Missing logo drawable for $id", res)
      res
    }
    assertEquals(siteIds.size, resolved.toSet().size)
  }

  @Test
  fun platOf_detectsAllSupportedSiteUrls() {
    assertEquals("youtube", platOf("https://youtu.be/abc"))
    assertEquals("bilibili", platOf("https://b23.tv/abc"))
    assertEquals("x", platOf("https://x.com/user/status/1"))
    assertEquals("instagram", platOf("https://www.instagram.com/p/123/"))
    assertEquals("douyin", platOf("https://www.douyin.com/video/123"))
    assertEquals("tiktok", platOf("https://www.tiktok.com/@user/photo/123"))
    assertEquals("facebook", platOf("https://fb.watch/abc"))
    assertEquals("twitch", platOf("https://www.twitch.tv/videos/123"))
    assertEquals("reddit", platOf("https://www.reddit.com/r/kotlin/comments/1/"))
    assertEquals("niconico", platOf("https://www.nicovideo.jp/watch/sm9"))
    assertEquals("xiaohongshu", platOf("https://www.rednote.com/explore/123"))
    assertEquals("radiojavan", platOf("https://play.radiojavan.com/song/ahllam-jorm"))
    assertEquals("radiojavan", platOf("https://play.radiojavan.com./song/ahllam-jorm"))
    assertEquals("radiojavan", platOf("https://rj.app/m/abc"))
    assertEquals("radiojavan", platOf("play.radiojavan.com/artist/sami beigi"))
    assertEquals("radiojavan", platOf("rj.app/ma/xyz"))
    assertEquals("radiojavan", platOf("foo:bar@rj.app"))
    assertNull(platOf("https://notrj.app/m/abc"))
    assertNull(platOf("https://example.com/rj.app/m/abc"))
    assertNull(platOf("https://fakeradiojavan.com/song/x"))
    assertNull(platOf("https://rj.app.evil.com/m/abc"))
    assertNull(platOf("https://evil.com\u00A0.rj.app/m/abc"))
    assertNull(platOf("https://..rj.app/m/abc"))
    assertNull(platOf("https://play.radiojavan.com../song/x"))
    assertNull(platOf("https://user@rj.app@evil.com/m/abc"))
    assertNull(platOf("data:text/html,https://radiojavan.com"))
    assertNull(platOf("javascript:alert('radiojavan.com')"))
  }
}
