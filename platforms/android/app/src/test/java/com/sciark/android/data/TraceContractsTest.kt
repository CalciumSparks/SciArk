package com.sciark.android.data

import com.sciark.android.ui.connectorLineLabel
import com.sciark.android.ui.connectorModeLabel
import com.sciark.android.ui.connectorRequirement
import com.sciark.android.ui.traceEntryMeta
import com.sciark.android.ui.traceStatusLabel
import com.sciark.android.ui.traceTypeLabel
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** M6：与内核 `connector.registry` / `trace.timeline` 的线上字段保持一致。 */
class TraceContractsTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun decodesConnectorRegistryWithStringLines() {
        val raw = """
            {"schema":"sciark-connectors@1","connectors":[
              {"id":"ar5iv","name":"ar5iv HTML 阅读","kind":"ft","mode":"read_only",
               "requiresConfirmation":false,"requiresAccount":false,
               "lines":["ft"],"boundary":"只读 arXiv HTML；解析失败时退回 PDF，不伪造公式。"},
              {"id":"imagetwin","name":"ImageTwin 图像完整性预检","kind":"an","mode":"user_confirmed_upload",
               "requiresConfirmation":true,"requiresAccount":false,
               "lines":["an","ft"],"boundary":"上传前必须由用户确认。"}
            ]}
        """.trimIndent()

        val result = json.decodeFromString(ConnectorRegistryResult.serializer(), raw)

        assertEquals("sciark-connectors@1", result.schema)
        assertEquals(2, result.connectors.size)
        assertEquals(listOf("ft"), result.connectors[0].lines)
        assertEquals(listOf("an", "ft"), result.connectors[1].lines)
        assertFalse(result.connectors[0].requiresConfirmation)
        assertTrue(result.connectors[1].requiresConfirmation)
    }

    @Test
    fun decodesTimelineEntriesNewestFirst() {
        val raw = """
            {"projectId":"p-1","entries":[
              {"entryType":"run","at":"2026-12-04T20:31:00Z","refId":"9f3c1a2e-1111-2222-3333-444455556666",
               "title":"连接器目录巡检","status":"succeeded"},
              {"entryType":"connector","at":"2026-12-04T20:32:00Z","refId":"aaaa1111-2222-3333-4444-555566667777",
               "title":"CatalyzeX · 关联代码查看（仅登记）","status":"skipped"}
            ]}
        """.trimIndent()

        val result = json.decodeFromString(TraceTimelineResult.serializer(), raw)

        assertEquals("p-1", result.projectId)
        assertEquals(2, result.entries.size)
        assertEquals("run", result.entries[0].entryType)
        assertEquals("succeeded", result.entries[0].status)
        assertEquals("skipped", result.entries[1].status)
    }

    @Test
    fun labelsModesAndRequirements() {
        assertEquals("只读", connectorModeLabel("read_only"))
        assertEquals("外部打开", connectorModeLabel("external_open"))
        assertEquals("确认后上传", connectorModeLabel("user_confirmed_upload"))
        assertEquals("自定义模式", connectorModeLabel("自定义模式"))

        val plain = ConnectorSpec(id = "oalib", name = "OALib", mode = "read_only")
        assertEquals("无需确认", connectorRequirement(plain))

        val gated = ConnectorSpec(
            id = "imagetwin",
            name = "ImageTwin",
            mode = "user_confirmed_upload",
            requiresConfirmation = true,
            requiresAccount = true,
        )
        assertEquals("需确认 · 需账户", connectorRequirement(gated))
    }

    @Test
    fun labelsLinesStatusesAndMeta() {
        val connector = ConnectorSpec(id = "catalyzex", name = "CatalyzeX", lines = listOf("an", "ft"))
        assertEquals("an · ft", connectorLineLabel(connector))
        assertEquals("未标注", connectorLineLabel(ConnectorSpec(id = "x", name = "x")))

        assertEquals("成功", traceStatusLabel("succeeded"))
        assertEquals("跳过", traceStatusLabel("skipped"))
        assertEquals("失败", traceStatusLabel("failed"))
        assertEquals("运行", traceTypeLabel("run"))
        assertEquals("连接器", traceTypeLabel("connector"))

        val entry = TraceEntry(
            entryType = "connector",
            at = "2026-12-04T20:32:00Z",
            refId = "aaaa1111-2222-3333-4444-555566667777",
            title = "CatalyzeX",
            status = "skipped",
        )
        val meta = traceEntryMeta(entry)
        assertTrue(meta.matches(Regex("连接器 · \\d{2}-\\d{2} \\d{2}:\\d{2} · aaaa1111")))
    }
}
