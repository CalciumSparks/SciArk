package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CopilotVerificationRulesTest {

    @Test
    fun `stopped partial answer keeps text and is marked unverified`() {
        val partial = "部分结论 [P1]，还需继续"
        val stopped = CopilotVerificationRules.stoppedAnswer(partial)
        assertTrue(stopped.startsWith(partial))
        assertTrue(stopped.contains(CopilotVerificationRules.STOPPED_MARKER))
        assertTrue(stopped.contains("未完成引用校验"))
        assertEquals(CopilotVerificationRules.STOPPED_MARKER, CopilotVerificationRules.stoppedAnswer("  "))
        assertEquals(CopilotVerificationRules.STOPPED_MARKER, CopilotVerificationRules.stoppedAnswer(""))
    }

    @Test
    fun `verified outcome reports verified citation count and markers`() {
        val result = AiVerifyResult(
            taskId = "copilot.answer",
            ok = true,
            citations = listOf(1, 3),
        )
        val summary = CopilotVerificationRules.statusSummary(result)
        assertTrue(summary.contains("引用校验通过"))
        assertTrue(summary.contains("已验证 2 条引用"))
        assertTrue(summary.contains("[P1] [P3]"))
    }

    @Test
    fun `missing citation produces warning with missing marker`() {
        val result = AiVerifyResult(
            taskId = "copilot.answer",
            ok = false,
            citations = emptyList(),
            invalidCitations = emptyList(),
            violations = listOf(AiVerifyViolation("missing_citation", "answer does not cite any [P#] evidence marker")),
        )
        val summary = CopilotVerificationRules.statusSummary(result)
        assertTrue(summary.contains("引用校验未通过"))
        assertTrue(summary.contains("缺少 [P#] 引用"))
    }

    @Test
    fun `invalid citations are listed in the warning`() {
        val result = AiVerifyResult(
            taskId = "copilot.answer",
            ok = false,
            citations = listOf(1),
            invalidCitations = listOf("[P9]", "[P0]"),
            violations = listOf(
                AiVerifyViolation("unknown_citation", "[P9]"),
                AiVerifyViolation("unknown_citation", "[P0]"),
            ),
        )
        val summary = CopilotVerificationRules.statusSummary(result)
        assertTrue(summary.contains("引用校验未通过"))
        assertTrue(summary.contains("无效引用 [P9] [P0]"))
        assertFalse(summary.contains("缺少 [P#] 引用"))
    }

    @Test
    fun `missing and invalid citations can appear together`() {
        val result = AiVerifyResult(
            taskId = "copilot.answer",
            ok = false,
            invalidCitations = listOf("[P9]"),
            violations = listOf(
                AiVerifyViolation("missing_citation", "answer does not cite any [P#] evidence marker"),
                AiVerifyViolation("unknown_citation", "[P9]"),
            ),
        )
        val summary = CopilotVerificationRules.statusSummary(result)
        assertTrue(summary.contains("缺少 [P#] 引用"))
        assertTrue(summary.contains("无效引用 [P9]"))
    }
}
