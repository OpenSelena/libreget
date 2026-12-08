package com.openselena.libreget.app.ui.parts

import com.openselena.libreget.app.ui.downloads.platOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Test

class PartsSiteMapTest {

  @Test
  fun siteRes_mapsAllElevenSupportedLoginSitesToUniqueDrawables() {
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
  }
}
