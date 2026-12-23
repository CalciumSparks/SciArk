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
    fun explain_prepare_params_include_kind_and_reference_note_when_supplied() {
        val params = CoreContract.copilotExplainPrepareParams(
            sentence = " 设 d_k = 64，注意力权重按 sqrt(d_k) 缩放。 ",
            context = "",
            background = "",
            researchQuestion = "缩放因子有何作用？",
            kind = "formula",
            referenceNote = "  我没看懂为什么是开根号  ",
        )
        val inputs = params["inputs"]!!.jsonObject
        assertEquals("formula", inputs["kind"]!!.jsonPrimitive.content)
        assertEquals("我没看懂为什么是开根号", inputs["referenceNote"]!!.jsonPrimitive.content)
        assertEquals("设 d_k = 64，注意力权重按 sqrt(d_k) 缩放。", inputs["sentence"]!!.jsonPrimitive.content)

        val defaulted = CoreContract.copilotExplainPrepareParams(
            sentence = "一句原句内容",
            context = "",
            background = "",
            researchQuestion = "",
            kind = "unknown-kind",
            referenceNote = "   ",
        )
        val defaultInputs = defaulted["inputs"]!!.jsonObject
        assertEquals("sentence", defaultInputs["kind"]!!.jsonPrimitive.content)
        assertFalse(defaultInputs.containsKey("referenceNote"))
    }

    @Test
    fun explain_reference_note_truncates_to_contract_limit() {
        val longNote = "笔".repeat(AiTaskContracts.MAX_EXPLAIN_REFERENCE_NOTE_CHARS + 50)
        val params = CoreContract.copilotExplainPrepareParams(
            sentence = "一句原句内容",
            context = "",
            background = "",
            researchQuestion = "",
            kind = "term",
            referenceNote = longNote,
        )
        val note = params["inputs"]!!.jsonObject["referenceNote"]!!.jsonPrimitive.content
        assertEquals(AiTaskContracts.MAX_EXPLAIN_REFERENCE_NOTE_CHARS, note.length)
        assertEquals(300, AiTaskContracts.MAX_EXPLAIN_REFERENCE_NOTE_CHARS)
    }

    @Test
    fun explain_prepared_egress_parses_kind_and_reference_note_chars_and_defaults_empty() {
        val parsed = CoreContract.json.decodeFromString(
            AiPreparedTask.serializer(),
            """{"schema":"sciark-ai-tasks@1","taskId":"copilot.explain","version":"1","temperature":0.2,
                "maxTokens":1600,"output":"text","messages":[{"role":"user","content":"p"}],
                "egress":{"totalChars":200,"evidenceCount":0,"evidenceChars":0,"hasFulltext":false,
                    "passageIds":[],"kind":"formula","referenceNoteChars":12,"future":1}}""",
        )
        assertEquals("formula", parsed.egress.kind)
        assertEquals(12, parsed.egress.referenceNoteChars)

        val old = CoreContract.json.decodeFromString(
            AiPreparedTask.serializer(),
            """{"taskId":"copilot.explain","egress":{"totalChars":10}}""",
        )
        assertEquals("", old.egress.kind)
        assertEquals(0, old.egress.referenceNoteChars)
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
