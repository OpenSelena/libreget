package com.openselena.libreget.androidbridge

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UriContentUtilsTest {
    @Test
    fun detectsContentAndVirtualOutputUris() {
        assertTrue(UriContentUtils.isContentUri("content://com.android.externalstorage.documents/tree/primary%3ADownload"))
        assertFalse(UriContentUtils.isContentUri("/data/user/0/pkg/file.mp4"))

        assertTrue(UriContentUtils.isVirtualOutputUri("media://Downloads/LibreGet"))
        assertTrue(UriContentUtils.isVirtualOutputUri("content://media/external/video/media/42"))
        assertFalse(UriContentUtils.isVirtualOutputUri("/storage/emulated/0/Download"))
        assertFalse(UriContentUtils.isVirtualOutputUri(""))
    }

    @Test
    fun sanitizesImportedFileNamesAndAppendsFallbackExt() {
        assertEquals(
            "weird_clip_.mp4",
            UriContentUtils.sanitizeImportedFileName("../../weird:clip?.mp4", null),
        )
        assertEquals(
            "clip_.mp4",
            UriContentUtils.sanitizeImportedFileName("../../weird:video/clip?.mp4", null),
        )
        assertEquals(
            "document_1.txt",
            UriContentUtils.sanitizeImportedFileName("document:1", "txt"),
        )
        assertEquals(
            "imported_file",
            UriContentUtils.sanitizeImportedFileName("   ", null),
        )
    }

    @Test
    fun formatsSafTreeDisplayNamesAcrossProviders() {
        assertEquals(
            "Movies/LibreGet",
            UriContentUtils.formatSafTreeDisplayName(
                "content://com.android.externalstorage.documents/tree/primary%3AMovies%2FLibreGet",
            ),
        )
        assertEquals(
            "Internal storage",
            UriContentUtils.formatSafTreeDisplayName(
                "content://com.android.externalstorage.documents/tree/primary%3A",
            ),
        )
        assertNull(UriContentUtils.formatSafTreeDisplayName("/tmp/local"))
    }

    @Test
    fun buildsMimeTypesForFiltersSafely() {
        assertArrayEquals(
            arrayOf("*/*"),
            UriContentUtils.buildMimeTypesForFilters(listOf("txt", "*")),
        )
        val subs = UriContentUtils.buildMimeTypesForFilters(listOf("srt", "vtt"))
        assertTrue(subs.contains("application/x-subrip"))
        assertTrue(subs.contains("text/vtt"))
    }
}
