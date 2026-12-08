package com.openselena.libreget.app

import com.openselena.libreget.app.demo.DownloadsMode
import com.openselena.libreget.app.demo.Scene
import com.openselena.libreget.app.demo.Tab
import org.junit.Assert.assertEquals
import org.junit.Test

class DemoRouteTest {

  @Test
  fun tabOrderPlacesHomeBeforeDownloadsLibraryAndSearch() {
    assertEquals(
      listOf(Tab.Home, Tab.Downloads, Tab.Library, Tab.Search),
      Tab.entries,
    )
  }

  @Test
  fun defaultLaunchLandsOnHomeWhileDemoListScenesOpenDownloads() {
    assertEquals(Tab.Home, Scene().tab)
    val empty = Scene.of("01-empty")
    assertEquals(Tab.Home, empty.tab)
    assertEquals(DownloadsMode.Empty, empty.downloads)
    assertEquals(Tab.Downloads, Scene.of("01-list").tab)
    assertEquals(Tab.Library, Scene.of("03-grid").tab)
    assertEquals(Tab.Search, Scene.of("12-search").tab)
  }
}
