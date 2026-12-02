package com.openselena.libreget.androidbridge

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class GalleryDlUtilsTest {
    @Test
    fun parsesValidPyPiPurePythonWheelJson() {
        val json = """
            {
              "info": { "name": "gallery-dl", "version": "1.32.21" },
              "urls": [
                {
                  "packagetype": "sdist",
                  "filename": "gallery_dl-1.32.21.tar.gz",
                  "url": "https://files.pythonhosted.org/source.tar.gz",
                  "digests": { "sha256": "${"a".repeat(64)}" }
                },
                {
                  "packagetype": "bdist_wheel",
                  "filename": "gallery_dl-1.32.21-py3-none-any.whl",
                  "url": "https://files.pythonhosted.org/gallery_dl-1.32.21-py3-none-any.whl",
                  "digests": { "sha256": "${"F".repeat(64)}" }
                }
              ]
            }
        """.trimIndent()

        val spec = GalleryDlUtils.parsePyPiWheelJson("gallery-dl", json)
        assertNotNull(spec)
        assertEquals("gallery-dl", spec!!.packageName)
        assertEquals("1.32.21", spec.version)
        assertEquals("gallery_dl-1.32.21-py3-none-any.whl", spec.filename)
        assertEquals("f".repeat(64), spec.sha256)
    }

    @Test
    fun rejectsMalformedOrNonHttpsOrBadHashWheel() {
        val badUrlJson = """
            {
              "info": { "version": "1.0.0" },
              "urls": [
                {
                  "packagetype": "bdist_wheel",
                  "filename": "pkg-1.0.0-py3-none-any.whl",
                  "url": "http://insecure.example.com/pkg.whl",
                  "digests": { "sha256": "${"b".repeat(64)}" }
                }
              ]
            }
        """.trimIndent()
        assertNull(GalleryDlUtils.parsePyPiWheelJson("pkg", badUrlJson))

        val badShaJson = """
            {
              "info": { "version": "1.0.0" },
              "urls": [
                {
                  "packagetype": "bdist_wheel",
                  "filename": "pkg-1.0.0-py3-none-any.whl",
                  "url": "https://files.pythonhosted.org/pkg.whl",
                  "digests": { "sha256": "short" }
                }
              ]
            }
        """.trimIndent()
        assertNull(GalleryDlUtils.parsePyPiWheelJson("pkg", badShaJson))
        assertNull(GalleryDlUtils.parsePyPiWheelJson("pkg", "{not valid json"))
    }

    @Test
    fun adaptsExecEchoAndStripsCookiesFromBrowserOnAndroid() {
        val raw = listOf(
            "-d", "/data/downloads/Nami/instagram/user/photos",
            "--cookies-from-browser", "chrome",
            "--cookies", "/data/cookies.txt",
            "--exec", "echo FILE_OK:{_path}",
            "--",
            "https://www.instagram.com/user/",
        )
        val prepared = GalleryDlUtils.prepareGalleryDlArgs(raw)
        assertFalse(prepared.contains("--exec"))
        assertFalse(prepared.contains("--cookies-from-browser"))
        assertFalse(prepared.contains("chrome"))
        assertTrue(prepared.contains("--Print"))
        assertTrue(prepared.contains("after:FILE_OK:{_path}"))
        assertTrue(prepared.contains("--cookies"))
        assertEquals("https://www.instagram.com/user/", prepared.last())
    }

    @Test
    fun rejectsZipSlipAndParsesVersion() {
        assertTrue(GalleryDlUtils.isSafeZipEntryPath("gallery_dl/__main__.py"))
        assertFalse(GalleryDlUtils.isSafeZipEntryPath("../evil.py"))
        assertFalse(GalleryDlUtils.isSafeZipEntryPath("/abs/path.py"))
        assertFalse(GalleryDlUtils.isSafeZipEntryPath("a/../../b"))
        assertFalse(GalleryDlUtils.isSafeZipEntryPath("win\\style.py"))
        assertEquals("1.32.21", GalleryDlUtils.parseVersion("\n 1.32.21 \n", ""))
        assertEquals("1.32.21", GalleryDlUtils.parseVersion("", "1.32.21\n"))
        assertNull(GalleryDlUtils.parseVersion("   ", "\n"))
    }
}
