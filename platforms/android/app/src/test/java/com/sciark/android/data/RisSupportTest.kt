package com.sciark.android.data

import java.nio.charset.Charset
import java.nio.charset.StandardCharsets
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** M2.3a RIS 预校验的纯逻辑测试：文件名、编码、记录标记与 10 MB 上限。 */
class RisSupportTest {

    private val campusRis = """
        TY  - JOUR
        TI  - 城市热岛与通风廊道
        AU  - 陈一
        PY  - 2024
        ER  - 

    """.trimIndent()

    @Test
    fun `SAF MIME chain prefers the RIS type and keeps a fallback`() {
        assertEquals("application/x-research-info-systems", RisFiles.MIME_TYPES.first())
        assertEquals("application/x-research-info-systems", RisFiles.MIME)
        assertTrue(RisFiles.MIME_TYPES.contains("text/plain"))
        assertTrue(RisFiles.MIME_TYPES.contains("*/*"))
    }

    @Test
    fun `display name strips directories and unsafe characters`() {
        assertEquals("城市热岛.ris", RisFiles.displayName("C:\\Users\\me\\城市热岛.ris"))
        assertEquals("a_b.ris", RisFiles.displayName("a:b.ris"))
        assertEquals("import.ris", RisFiles.displayName("   "))
        assertEquals("import.ris", RisFiles.displayName(null))
    }

    @Test
    fun `RIS name detection is extension based and case insensitive`() {
        assertTrue(RisFiles.isRisName("Campus.RIS"))
        assertTrue(RisFiles.isRisName(" campus.ris "))
        assertFalse(RisFiles.isRisName("campus.txt"))
        assertFalse(RisFiles.isRisName("ris"))
    }

    @Test
    fun `SAF document id fallback recovers a readable file name`() {
        val uri = "content://com.android.providers.downloads.documents/document/" +
            "primary%3ADownload%2Fcampus.ris"
        assertEquals("campus.ris", RisFiles.fallbackNameFromUri(uri))
        assertEquals("import.ris", RisFiles.fallbackNameFromUri(null))
    }

    @Test
    fun `record markers are detected even with leading whitespace`() {
        assertTrue(RisFiles.looksLikeRis(campusRis))
        assertTrue(RisFiles.looksLikeRis("  TY  - JOUR\nER  - \n"))
        assertTrue(RisFiles.looksLikeRis("ER  - \n"))
        assertFalse(RisFiles.looksLikeRis("这是一份普通文本\n没有记录标记"))
        assertFalse(RisFiles.looksLikeRis("TYJOUR"))
    }

    @Test
    fun `record count prefers start tags and falls back to end tags`() {
        val twoRecords = "TY  - JOUR\nER  - \nTY  - JOUR\nER  - \n"
        assertEquals(2, RisFiles.countRecords(twoRecords))
        assertEquals(1, RisFiles.countRecords("ER  - \n"))
        assertEquals(0, RisFiles.countRecords("plain"))
    }

    @Test
    fun `decode handles UTF 8 with and without BOM`() {
        assertEquals("城市热岛", RisFiles.decode("城市热岛".toByteArray(StandardCharsets.UTF_8)))
        val withBom = byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte()) +
            "TY  - JOUR".toByteArray(StandardCharsets.UTF_8)
        val decoded = RisFiles.decode(withBom)
        assertFalse(decoded.startsWith("\uFEFF"))
        assertTrue(RisFiles.looksLikeRis(decoded))
    }

    @Test
    fun `decode falls back to GB18030 when bytes are not valid UTF 8`() {
        val gb18030 = Charset.forName("GB18030")
        val text = "TY  - JOUR\nTI  - 城市热岛\nER  - \n"

        val decoded = RisFiles.decode(text.toByteArray(gb18030))

        assertEquals(text, decoded)
    }

    @Test
    fun `decode handles UTF 16 little endian BOM`() {
        val text = "TY  - JOUR\nTI  - Urban heat\nER  - \n"
        val bytes = byteArrayOf(0xFF.toByte(), 0xFE.toByte()) +
            text.toByteArray(StandardCharsets.UTF_16LE)

        assertEquals(text, RisFiles.decode(bytes))
    }

    @Test
    fun `validate rejects empty oversized and non RIS content`() {
        assertTrue(RisFiles.validate("a.ris", 0L, "")!!.contains("为空"))

        val tooLarge = RisFiles.validate("a.ris", RisFiles.MAX_BYTES + 1, campusRis)
        assertTrue(tooLarge!!.contains("10 MB"))

        assertTrue(RisFiles.validate("a.ris", 12L, "   ")!!.contains("可读文本"))

        val wrongName = RisFiles.validate("notes.txt", 12L, "普通文本，没有记录标记")
        assertTrue(wrongName!!.contains("不是 RIS"))

        val risWithoutRecords = RisFiles.validate("campus.ris", 12L, "普通文本")
        assertTrue(risWithoutRecords!!.contains("记录标记"))
    }

    @Test
    fun `validate rejects more than the per import record cap`() {
        val many = buildString {
            repeat(RisFiles.MAX_RECORDS + 1) {
                append("TY  - JOUR\nTI  - 第 $it 条\nER  - \n")
            }
        }

        val error = RisFiles.validate("campus.ris", many.length.toLong(), many)

        assertTrue(error!!.contains("${RisFiles.MAX_RECORDS} 条"))
        assertTrue(error.contains("拆分"))
    }

    @Test
    fun `validate accepts a campus RIS export`() {
        assertNull(RisFiles.validate("campus.ris", campusRis.length.toLong(), campusRis))
    }

    @Test
    fun `outcome reports imported duplicate only and empty results honestly`() {
        val imported = RisImportOutcome(imported = 3, duplicates = 2, submitted = 5)
        assertEquals("RIS 导入完成", imported.title)
        assertEquals("新增 3 条文献，跳过 2 条重复记录。 共提交 5 条记录。", imported.message)
        assertTrue(imported.hasImported)
        assertFalse(imported.duplicateOnly)

        val duplicateOnly = RisImportOutcome(imported = 0, duplicates = 4, submitted = 4)
        assertEquals("没有新增文献", duplicateOnly.title)
        assertEquals(
            "提交的 4 条记录都已在文献库中，没有重复写入。 共提交 4 条记录。",
            duplicateOnly.message,
        )
        assertTrue(duplicateOnly.duplicateOnly)
        assertFalse(duplicateOnly.hasImported)

        val empty = RisImportOutcome(imported = 0, duplicates = 0, submitted = 0)
        assertEquals("没有新增文献", empty.title)
        assertEquals("内核没有从这份 RIS 中解析出可导入记录。", empty.message)
        assertTrue(empty.empty)
    }
}
