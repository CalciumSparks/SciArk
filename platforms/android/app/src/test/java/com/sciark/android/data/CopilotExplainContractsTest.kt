package com.sciark.android.data

import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CopilotExplainContractsTest {
    @Test
    fun explain_prepare_params_encode_sentence_context_and_background() {
        val params = CoreContract.copilotExplainPrepareParams(
            sentence = "  Scaled dot-product attention divides by sqrt(d_k).  ",
            context = "  上一句介绍 Query/Key/Value。 ",
            background = " 研一，没学过线性代数 ",
            researchQuestion = " 注意力为什么需要缩放？ ",
        )
        assertEquals("copilot.explain", params["taskId"]?.jsonPrimitive?.content)
        val inputs = params["inputs"]?.jsonObject
        assertEquals("Scaled dot-product attention divides by sqrt(d_k).", inputs?.get("sentence")?.jsonPrimitive?.content)
        assertEquals("上一句介绍 Query/Key/Value。", inputs?.get("context")?.jsonPrimitive?.content)
        assertEquals("研一，没学过线性代数", inputs?.get("background")?.jsonPrimitive?.content)
        assertEquals("注意力为什么需要缩放？", inputs?.get("researchQuestion")?.jsonPrimitive?.content)
        assertTrue(inputs?.get("evidence") != null)
    }

    @Test
    fun explain_task_constants_match_protocol_bounds() {
        assertEquals("copilot.explain", AiTaskContracts.TASK_COPILOT_EXPLAIN)
        assertEquals(4, AiTaskContracts.MIN_EXPLAIN_SENTENCE_CHARS)
        assertEquals(1200, AiTaskContracts.MAX_EXPLAIN_SENTENCE_CHARS)
        assertEquals(1600, AiTaskContracts.MAX_EXPLAIN_CONTEXT_CHARS)
        assertEquals(300, AiTaskContracts.MAX_EXPLAIN_BACKGROUND_CHARS)
    }

    @Test
    fun explain_verification_summary_reports_tiers_and_parts() {
        val ok = AiVerifyResult(
            taskId = AiTaskContracts.TASK_COPILOT_EXPLAIN,
            ok = true,
            citations = listOf(1),
        )
        assertTrue(CopilotVerificationRules.statusSummary(ok).contains("精讲校验通过"))
        assertTrue(CopilotVerificationRules.statusSummary(ok).contains("[P1]"))

        val missing = AiVerifyResult(
            taskId = AiTaskContracts.TASK_COPILOT_EXPLAIN,
            ok = false,
            violations = listOf(
                AiVerifyViolation(code = "missing_section", detail = "【深入探究】"),
                AiVerifyViolation(code = "missing_part", detail = "前置与关联概念"),
            ),
        )
        val summary = CopilotVerificationRules.statusSummary(missing)
        assertTrue(summary.contains("精讲校验未通过"))
        assertTrue(summary.contains("【深入探究】"))
        assertTrue(summary.contains("前置与关联概念"))
        // Explain answers do not require a [P#] citation unless they reference evidence.
        assertFalse(summary.contains("缺少 [P#] 引用"))
    }

    @Test
    fun copilot_usage_record_uses_preview_task_id() {
        val answer = AiUsageRules.copilotRecordParams(
            projectId = "p1",
            version = "1",
            profileId = "profile-1",
            model = "m",
            outcome = "ok",
            usage = null,
            elapsedMs = 5,
        )
        assertEquals("copilot.answer", answer.taskId)
        val explain = AiUsageRules.copilotRecordParams(
            projectId = "p1",
            version = "1",
            profileId = "profile-1",
            model = "m",
            outcome = "ok",
            usage = null,
            elapsedMs = 5,
            taskId = AiTaskContracts.TASK_COPILOT_EXPLAIN,
        )
        assertEquals("copilot.explain", explain.taskId)
    }
}
