package com.openselena.libreget.app.core

import org.junit.Assert.assertEquals
import org.junit.Test

class MediaSaverTest {

  @Test
  fun placeFor_routesFilesToDownloadsBucket() {
    assertEquals(MediaSaver.Place.Music, MediaSaver.placeFor("audio"))
    assertEquals(MediaSaver.Place.Pictures, MediaSaver.placeFor("image"))
    assertEquals(MediaSaver.Place.Movies, MediaSaver.placeFor("video"))
    assertEquals(MediaSaver.Place.Downloads, MediaSaver.placeFor("file"))
    assertEquals(MediaSaver.Place.Downloads, MediaSaver.placeFor(""))
  }

  @Test
  fun fallbackMimeForKind_usesOctetStreamForNonMedia() {
    assertEquals("audio/*", MediaSaver.fallbackMimeForKind("audio"))
    assertEquals("image/*", MediaSaver.fallbackMimeForKind("image"))
    assertEquals("video/*", MediaSaver.fallbackMimeForKind("video"))
    assertEquals("application/octet-stream", MediaSaver.fallbackMimeForKind("file"))
    assertEquals("application/octet-stream", MediaSaver.fallbackMimeForKind(""))
  }

  @Test
  fun treeFolderLabel_stripsStorageVolumePrefix() {
    assertEquals("Download/Videos", MediaSaver.treeFolderLabel("primary:Download/Videos"))
    assertEquals("Custom folder", MediaSaver.treeFolderLabel("primary:"))
    assertEquals("Custom folder", MediaSaver.treeFolderLabel(""))
  }

  @Test
  fun classifyAssetVerification_distinguishesMissingUnreadableAndActive() {
    assertEquals(
      MediaSaver.VerifyOutcome.Present,
      MediaSaver.classifyAssetVerification(
        hasUri = true,
        uriCheck = MediaSaver.VerifyOutcome.Present,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
        legacyPathExists = false,
        ageMs = 60_000L,
      ),
    )
    assertEquals(
      MediaSaver.VerifyOutcome.Missing,
      MediaSaver.classifyAssetVerification(
        hasUri = true,
        uriCheck = MediaSaver.VerifyOutcome.Missing,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
        legacyPathExists = false,
        ageMs = 60_000L,
      ),
    )
    assertEquals(
      MediaSaver.VerifyOutcome.Unreadable,
      MediaSaver.classifyAssetVerification(
        hasUri = true,
        uriCheck = MediaSaver.VerifyOutcome.Unreadable,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
        legacyPathExists = false,
        ageMs = 60_000L,
      ),
    )
    assertEquals(
      MediaSaver.VerifyOutcome.Missing,
      MediaSaver.classifyAssetVerification(
        hasUri = false,
        uriCheck = null,
        hasFile = true,
        fileExists = false,
        fileStorageMounted = true,
        legacyPathExists = false,
        ageMs = 60_000L,
      ),
    )
    assertEquals(
      MediaSaver.VerifyOutcome.Unreadable,
      MediaSaver.classifyAssetVerification(
        hasUri = false,
        uriCheck = null,
        hasFile = true,
        fileExists = false,
        fileStorageMounted = false,
        legacyPathExists = false,
        ageMs = 60_000L,
      ),
    )
    assertEquals(
      MediaSaver.VerifyOutcome.Unreadable,
      MediaSaver.classifyAssetVerification(
        hasUri = false,
        uriCheck = null,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
        legacyPathExists = false,
        ageMs = 2_000L,
      ),
    )
    assertEquals(
      MediaSaver.VerifyOutcome.Missing,
      MediaSaver.classifyAssetVerification(
        hasUri = false,
        uriCheck = null,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
        legacyPathExists = false,
        ageMs = 20_000L,
      ),
    )
  }
}
