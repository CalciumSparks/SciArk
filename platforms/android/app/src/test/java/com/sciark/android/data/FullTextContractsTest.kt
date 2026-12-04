package com.sciark.android.data

import com.sciark.android.ui.fullTextAccessLabel
import com.sciark.android.ui.fullTextAcquisitionLabel
import com.sciark.android.ui.fullTextAttemptLine
import com.sciark.android.ui.fullTextRecordMeta
import com.sciark.android.ui.fullTextSourceMeta
import com.sciark.android.ui.fullTextStateLabel
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * M7 全文只读契约与中文摘要的 JVM 测试。
 *
 * 这些测试不加载 JNI，只验证 serde camelCase 的线上形状在本机是否仍能解码，
 * 以及界面上标签/摘要的确定性输出。
 */
class FullTextContractsTest {

    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun `capabilities decode keeps schema limits and sources`() {
        val raw = """
            {
              "schema": "sciark-fulltext@1",
              "minChars": 200,
              "maxChars": 2000000,
              "sources": [
                {"id":"arxiv","name":"arXiv","campus":false,"access":"full","acquisition":"direct_pdf","note":"预印本 PDF 直链"},
                {"id":"europepmc","name":"Europe PMC","campus":false,"access":"hybrid","acquisition":"oa_lookup","note":""},
                {"id":"cnki","name":"CNKI","campus":true,"access":"metadata","acquisition":"manual","note":"需校园登录"}
              ]
            }
        """.trimIndent()

        val capabilities = json.decodeFromString(FullTextCapabilities.serializer(), raw)

        assertEquals("sciark-fulltext@1", capabilities.schema)
        assertEquals(200, capabilities.minChars)
        assertEquals(2_000_000, capabilities.maxChars)
        assertEquals(3, capabilities.sources.size)
        assertEquals("arxiv", capabilities.sources[0].id)
        assertEquals("full", capabilities.sources[0].access)
        assertEquals("direct_pdf", capabilities.sources[0].acquisition)
        assertTrue(capabilities.sources[2].campus)
        assertEquals("manual", capabilities.sources[2].acquisition)
    }

    @Test
    fun `record list decode fills defaults and keeps counts`() {
        val raw = """
            {
              "records": [
                {
                  "projectId": "proj-1",
                  "paperId": "paper-12345678",
                  "state": "parsed",
                  "acquisition": "direct_pdf",
                  "source": "arxiv",
                  "url": "https://arxiv.org/pdf/2401.00001",
                  "sha256": "abc123",
                  "bytes": 12345,
                  "pages": 12,
                  "chars": 34567,
                  "errorCode": "",
                  "errorMessage": "",
                  "attempts": 2,
                  "fetchedAt": "2026-01-02T03:04:05Z",
                  "createdAt": "2026-01-01T00:00:00Z",
                  "updatedAt": "2026-01-02T03:04:06Z"
                },
                {
                  "projectId": "proj-1",
                  "paperId": "paper-2",
                  "state": "failed",
                  "attempts": 1,
                  "errorCode": "http_404"
                }
              ]
            }
        """.trimIndent()

        val result = json.decodeFromString(FullTextListResult.serializer(), raw)

        assertEquals(2, result.records.size)
        val parsed = result.records[0]
        assertEquals("paper-12345678", parsed.paperId)
        assertEquals("parsed", parsed.state)
        assertEquals(12L, parsed.pages)
        assertEquals(34567L, parsed.chars)
        assertEquals(2L, parsed.attempts)
        assertEquals("2026-01-02T03:04:05Z", parsed.fetchedAt)

        val failed = result.records[1]
        assertEquals("http_404", failed.errorCode)
        assertEquals("", failed.acquisition)
        assertEquals("", failed.source)
        assertNull(failed.fetchedAt)
        assertEquals(0L, failed.pages)
    }

    @Test
    fun `get result tolerates a missing record`() {
        val raw = """{"record":null}"""

        val result = json.decodeFromString(FullTextRecordResult.serializer(), raw)

        assertNull(result.record)
    }

    @Test
    fun `state access and acquisition labels map to chinese`() {
        assertEquals("排队中", fullTextStateLabel("queued"))
        assertEquals("抓取中", fullTextStateLabel("fetching"))
        assertEquals("已入库", fullTextStateLabel("parsed"))
        assertEquals("需人工", fullTextStateLabel("needs_manual"))
        assertEquals("失败", fullTextStateLabel("failed"))
        assertEquals("已取消", fullTextStateLabel("cancelled"))
        assertEquals("未抓取", fullTextStateLabel(""))
        assertEquals("weird", fullTextStateLabel("weird"))

        assertEquals("开放全文", fullTextAccessLabel("full"))
        assertEquals("混合", fullTextAccessLabel("hybrid"))
        assertEquals("仅题录", fullTextAccessLabel("metadata"))

        assertEquals("直链", fullTextAcquisitionLabel("direct_pdf"))
        assertEquals("开放检索", fullTextAcquisitionLabel("oa_lookup"))
        assertEquals("落地页", fullTextAcquisitionLabel("landing"))
        assertEquals("人工", fullTextAcquisitionLabel("manual"))
        assertEquals("未登记", fullTextAcquisitionLabel(""))
    }

    @Test
    fun `record meta and attempt line are deterministic`() {
        val record = FullTextRecord(
            paperId = "paper-1",
            state = "parsed",
            pages = 3,
            chars = 1200,
            attempts = 2,
        )
        assertEquals("3 页 · 1200 字符 · 2 次尝试", fullTextRecordMeta(record))
        assertEquals(
            "页数未知 · 字符未知 · 0 次尝试",
            fullTextRecordMeta(FullTextRecord()),
        )

        val failed = FullTextAttempt(
            attempt = 2,
            outcome = "failed",
            httpStatus = 404,
            errorCode = "not_found",
        )
        assertEquals("第 2 次 · 失败 · HTTP 404 · not_found", fullTextAttemptLine(failed))

        val started = FullTextAttempt(attempt = 1, outcome = "started")
        assertEquals("第 1 次 · 已开始 · HTTP — · 无错误码", fullTextAttemptLine(started))

        val arxiv = FullTextSourceCapability(id = "arxiv", name = "arXiv", access = "full", acquisition = "direct_pdf")
        assertEquals("arXiv · arxiv · 开放全文 · 直链", fullTextSourceMeta(arxiv))

        val campus = FullTextSourceCapability(id = "cnki", name = "CNKI", campus = true, access = "metadata", acquisition = "manual")
        assertTrue(fullTextSourceMeta(campus).contains("校园源"))
    }
}
