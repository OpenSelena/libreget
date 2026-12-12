package com.openselena.libreget.app.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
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
      MediaSaver.VerifyOutcome.Unreadable,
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
    assertEquals(
      MediaSaver.VerifyOutcome.Missing,
      MediaSaver.classifyAssetVerification(
        hasUri = false,
        uriCheck = null,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
        legacyPathExists = false,
        ageMs = 130_000L,
      ),
    )
  }

  @Test
  fun mediaStoreMimeOf_avoidsWildcardsAndResolvesVideoAudioContainers() {
    assertEquals("video/x-matroska", MediaSaver.mediaStoreMimeOf("clip.mkv", "video"))
    assertEquals("video/webm", MediaSaver.mediaStoreMimeOf("clip.webm", "video"))
    assertEquals("audio/ogg", MediaSaver.mediaStoreMimeOf("track.opus", "audio"))
    assertEquals("audio/flac", MediaSaver.mediaStoreMimeOf("track.flac", "audio"))
    assertEquals("video/mp4", MediaSaver.mediaStoreMimeOf("noext", "video"))
    assertEquals("audio/mpeg", MediaSaver.mediaStoreMimeOf("noext", "audio"))
    assertEquals("image/jpeg", MediaSaver.mediaStoreMimeOf("noext", "image"))
    assertEquals("video/mp4", MediaSaver.mediaStoreMimeOf("clip.unknownext", "video"))
  }

  @Test
  fun classifyMediaStoreCursor_missingOnlyWhenRowAbsentOrTrashed() {
    assertNull(
      MediaSaver.classifyMediaStoreCursor(
        hasCursor = true,
        hasRow = true,
        isTrashed = false,
      ),
    )
    assertNull(
      MediaSaver.classifyMediaStoreCursor(
        hasCursor = false,
        hasRow = false,
        isTrashed = false,
      ),
    )
    assertEquals(
      MediaSaver.VerifyOutcome.Missing,
      MediaSaver.classifyMediaStoreCursor(
        hasCursor = true,
        hasRow = false,
        isTrashed = false,
      ),
    )
    assertEquals(
      MediaSaver.VerifyOutcome.Missing,
      MediaSaver.classifyMediaStoreCursor(
        hasCursor = true,
        hasRow = true,
        isTrashed = true,
      ),
    )
  }

  @Test
  fun safeMediaDisplayName_stripsIllegalCharsPreservingUnicode() {
    assertEquals(
      "KATSEYE (캣츠아이) _Animal_ Official MV.mp4",
      MediaSaver.safeMediaDisplayName("KATSEYE (캣츠아이) \"Animal\" Official MV.mp4"),
    )
    assertEquals("download", MediaSaver.safeMediaDisplayName("...   .  "))
  }

  @Test
  fun classifyAssetVerification_missingUriStillMissingWhenLegacyInternalCopyExists() {
    assertEquals(
      MediaSaver.VerifyOutcome.Missing,
      MediaSaver.classifyAssetVerification(
        hasUri = true,
        uriCheck = MediaSaver.VerifyOutcome.Missing,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
        legacyPathExists = true,
        ageMs = 60_000L,
      ),
    )
  }

  @Test
  fun decideCatchUpAction_neverResurrectsDeletedGalleryOrLegacyExports() {
    assertEquals(
      MediaSaver.CatchUpAction.Export,
      MediaSaver.decideCatchUpAction(
        wasSaved = false,
        uriOutcome = null,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
      ),
    )
    assertEquals(
      MediaSaver.CatchUpAction.DeleteInternalOnly,
      MediaSaver.decideCatchUpAction(
        wasSaved = true,
        uriOutcome = MediaSaver.VerifyOutcome.Present,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
      ),
    )
    assertEquals(
      MediaSaver.CatchUpAction.DeleteInternalAndPrune,
      MediaSaver.decideCatchUpAction(
        wasSaved = true,
        uriOutcome = MediaSaver.VerifyOutcome.Missing,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
      ),
    )
    assertEquals(
      MediaSaver.CatchUpAction.KeepInternal,
      MediaSaver.decideCatchUpAction(
        wasSaved = true,
        uriOutcome = MediaSaver.VerifyOutcome.Unreadable,
        hasFile = false,
        fileExists = false,
        fileStorageMounted = true,
      ),
    )
    assertEquals(
      MediaSaver.CatchUpAction.KeepInternal,
      MediaSaver.decideCatchUpAction(
        wasSaved = true,
        uriOutcome = null,
        hasFile = true,
        fileExists = false,
        fileStorageMounted = false,
      ),
    )
    assertEquals(
      MediaSaver.CatchUpAction.DeleteInternalAndPrune,
      MediaSaver.decideCatchUpAction(
        wasSaved = true,
        uriOutcome = null,
        hasFile = true,
        fileExists = false,
        fileStorageMounted = true,
      ),
    )
  }

  @Test
  fun shouldReuseSavedMeta_rejectsCollidingPrefsOnNewAssetAndAcceptsMatch() {
    val sig = MediaSaver.assetSignature(1_700_000_000_000L, "/data/downloads/video.mp4")
    assertFalse(MediaSaver.shouldReuseSavedMeta(storedSig = null, currentSig = sig, ageMs = 1_500L))
    assertTrue(MediaSaver.shouldReuseSavedMeta(storedSig = null, currentSig = sig, ageMs = 180_000L))
    assertFalse(
      MediaSaver.shouldReuseSavedMeta(
        storedSig = "1600000000000:/data/downloads/old.mp4",
        currentSig = sig,
        ageMs = 500_000L,
      ),
    )
    assertTrue(MediaSaver.shouldReuseSavedMeta(storedSig = sig, currentSig = sig, ageMs = 1_500L))
  }
}
