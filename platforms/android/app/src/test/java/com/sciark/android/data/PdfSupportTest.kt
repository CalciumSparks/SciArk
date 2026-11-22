package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** M2.2 PDF 命名、大小/文件头校验与预览状态机的纯 JVM 测试。 */
class PdfSupportTest {

    @Test
    fun `display name strips directories and appends the pdf suffix`() {
        assertEquals("paper.pdf", PdfFiles.displayName("/storage/emulated/0/Download/paper.pdf"))
        assertEquals("paper.pdf", PdfFiles.displayName("paper"))
        assertEquals("notes_2024.pdf", PdfFiles.displayName("notes:2024.pdf"))
        assertEquals("document.pdf", PdfFiles.displayName(null))
        assertEquals("document.pdf", PdfFiles.displayName(".."))
    }

    @Test
    fun `fallback name decodes URI segments and ignores query strings`() {
        assertEquals(
            "系统综述.pdf",
            PdfFiles.fallbackNameFromUri("content://com.android.providers.downloads.documents/document/primary%3ADownload%2F%E7%B3%BB%E7%BB%9F%E7%BB%BC%E8%BF%B0.pdf?foo=1"),
        )
        assertEquals(
            "document.pdf",
            PdfFiles.fallbackNameFromUri("content://provider/"),
        )
    }

    @Test
    fun `title from file name removes suffix and separators`() {
        assertEquals("导入的 PDF", PdfFiles.titleFromFileName(".pdf"))
        assertEquals("pdf", PdfFiles.titleFromFileName("pdf.pdf"))
        assertEquals("urban heat 2024", PdfFiles.titleFromFileName("urban-heat_2024.pdf"))
        assertEquals("论文", PdfFiles.titleFromFileName("论文.pdf"))
    }

    @Test
    fun `pdf header requires the magic prefix and a complete five bytes`() {
        assertTrue(PdfFiles.hasPdfHeader("%PDF-1.7\n".toByteArray()))
        assertFalse(PdfFiles.hasPdfHeader("%PDF".toByteArray()))
        assertFalse(PdfFiles.hasPdfHeader("plain text".toByteArray()))
        assertFalse(PdfFiles.hasPdfHeader(ByteArray(0)))
    }

    @Test
    fun `size validation reports empty and over-limit files`() {
        assertEquals("PDF 文件为空", PdfFiles.validateSize(0))
        assertEquals("PDF 文件为空", PdfFiles.validateSize(-1))
        assertNull(PdfFiles.validateSize(1))
        assertNull(PdfFiles.validateSize(PdfFiles.MAX_BYTES))
        assertEquals(
            "PDF 超过 50 MB 上限，未导入",
            PdfFiles.validateSize(PdfFiles.MAX_BYTES + 1),
        )
    }

    @Test
    fun `cache file name keeps a safe stem and fixed uuid`() {
        assertEquals(
            "my_paper-11111111-2222-3333-4444-555555555555.pdf",
            PdfFiles.cacheFileName("my paper.pdf", "11111111-2222-3333-4444-555555555555"),
        )
        assertEquals(
            "import-11111111-2222-3333-4444-555555555555.pdf",
            PdfFiles.cacheFileName("***", "11111111-2222-3333-4444-555555555555"),
        )
    }

    @Test
    fun `format size uses human readable units`() {
        assertEquals("大小未知", PdfFiles.formatSize(0))
        assertEquals("512 B", PdfFiles.formatSize(512))
        assertEquals("1.5 KB", PdfFiles.formatSize(1536))
        assertEquals("2.0 MB", PdfFiles.formatSize(2L * 1024L * 1024L))
    }

    @Test
    fun `preview starts loading without inventing a page`() {
        val loading = PdfPreviewUiState.loading("paper-1", "A Study")

        assertTrue(loading.open)
        assertTrue(loading.loading)
        assertFalse(loading.hasFile)
        assertEquals("— / —", loading.pageLabel)
        assertFalse(loading.canGoNext)
        assertFalse(loading.canGoPrevious)
    }

    @Test
    fun `preview from a real path paginates and clamps`() {
        val preview = PdfPreviewUiState.fromPdf(
            paperId = "paper-1",
            title = "A Study",
            pdf = PaperPdfResult(
                path = "/data/user/0/com.sciark.android/files/core/attachments/a.pdf",
                size = 1024,
                fileName = "",
            ),
        )
        assertTrue(preview.hasFile)
        assertEquals("a.pdf", preview.fileName)
        assertEquals(1024L, preview.size)
        assertEquals("— / —", preview.pageLabel)

        val withPages = preview.withPageCount(5)
        assertEquals("1 / 5", withPages.pageLabel)
        assertFalse(withPages.canGoPrevious)
        assertTrue(withPages.canGoNext)

        val last = withPages.withPageCount(5).nextPage().nextPage().nextPage().nextPage()
        assertEquals("5 / 5", last.pageLabel)
        assertFalse(last.canGoNext)
        assertEquals(last, last.nextPage())
        assertEquals("4 / 5", last.previousPage().pageLabel)
    }

    @Test
    fun `preview page count zero stays safe`() {
        val preview = PdfPreviewUiState.fromPdf(
            "paper-1",
            "A Study",
            PaperPdfResult(path = "/tmp/a.pdf", size = 10, fileName = "a.pdf"),
        ).withPageCount(0)

        assertEquals(0, preview.pageCount)
        assertEquals(0, preview.pageIndex)
        assertEquals("— / —", preview.pageLabel)
        assertFalse(preview.canGoNext)
    }

    @Test
    fun `preview failure is explicit`() {
        val failure = PdfPreviewUiState.failure("paper-1", "A Study", "paper not found")

        assertTrue(failure.open)
        assertFalse(failure.loading)
        assertEquals("paper not found", failure.error)
        assertFalse(failure.hasFile)
    }
}
