package com.sciark.android.data

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ReviewContractsTest {
    @Test
    fun review_run_params_trim_project_and_drop_blank_draft() {
        val params = CoreContract.reviewRunParams("  p1  ", "  ")
        assertEquals("p1", params["projectId"]?.jsonPrimitive?.content)
        assertTrue(!params.containsKey("draftId") || params["draftId"]?.jsonPrimitive?.content == null)

        val withDraft = CoreContract.reviewRunParams("p1", " d1 ")
        assertEquals("d1", withDraft["draftId"]?.jsonPrimitive?.content)
    }

    @Test
    fun review_decide_params_keep_disposition_and_optional_note() {
        val params = CoreContract.reviewDecideParams("p1", " 0123abcd ", "needs_material", " 补充表格来源 ")
        assertEquals("0123abcd", params["fingerprint"]?.jsonPrimitive?.content)
        assertEquals("needs_material", params["disposition"]?.jsonPrimitive?.content)
        assertEquals("补充表格来源", params["note"]?.jsonPrimitive?.content)

        val bare = CoreContract.reviewDecideParams("p1", "0123abcd", "pending")
        assertEquals("pending", bare["disposition"]?.jsonPrimitive?.content)
    }

    @Test
    fun review_result_decodes_core_wire_shape_including_dispositions() {
        val wire = """
            {
              "schema": "sciark-review@1",
              "projectId": "p1",
              "draftId": "d1",
              "draftTitle": "复核样稿",
              "checkedAt": "2026-12-21T00:00:00Z",
              "summary": {
                "total": 2, "high": 0, "clarify": 1, "note": 1,
                "byCategory": { "citation": 1, "statistics": 1, "logic": 0, "language": 0, "structure": 0 },
                "byDisposition": { "pending": 1, "resolved": 1, "needsMaterial": 0, "falsePositive": 0, "cannotVerify": 0 },
                "reviewed": 1, "truncated": false,
                "sections": 1, "paragraphs": 2, "claims": 1, "acceptedClaims": 0, "pendingClaims": 1,
                "evidence": 1, "activeEvidence": 1, "staleEvidence": 0
              },
              "findings": [{
                "id": "review-001",
                "fingerprint": "0123456789abcdef",
                "severity": "clarify",
                "category": "statistics",
                "title": "数字或统计表述未见于证据摘录",
                "anchor": { "sectionKey": "intro", "sectionTitle": "引言", "paragraphIndex": 0, "snippet": "降低 42.5%" },
                "observation": "…", "alternative": "…", "question": "…",
                "disposition": "needs_material",
                "note": "补充来源"
              }]
            }
        """.trimIndent()
        val result = Json { ignoreUnknownKeys = true }.decodeFromString(ReviewResultDto.serializer(), wire)
        assertEquals("sciark-review@1", result.schema)
        assertEquals(2, result.summary.total)
        assertEquals(1, result.summary.reviewed)
        assertEquals(1, result.summary.byDisposition.pending)
        assertEquals(1, result.findings.size)
        val finding = result.findings.first()
        assertEquals("0123456789abcdef", finding.fingerprint)
        assertEquals("needs_material", finding.disposition)
        assertEquals("补充来源", finding.note)
        assertEquals(0, finding.anchor.paragraphIndex)
        assertEquals("引言", finding.anchor.sectionTitle)
    }

    @Test
    fun demo_core_reports_review_methods_as_unsupported() {
        val repository = ProjectRepository(core = DemoCore(seedDemoProjects = false), newRequestId = { "req-demo" })
        val calls: List<Pair<String, () -> Any?>> = listOf(
            "review.run" to { repository.reviewRun("p1") },
            "review.decide" to { repository.reviewDecide("p1", "0123456789abcdef", "resolved") },
        )
        for ((method, invoke) in calls) {
            try {
                invoke()
                org.junit.Assert.fail("expected unsupported for $method")
            } catch (expected: CoreException) {
                assertEquals(method, "unsupported", expected.code)
            }
        }
    }
}
