package com.sciark.android.ui.companion

import com.sciark.android.data.AiBudgetWindow
import com.sciark.android.data.AiChatMessage
import com.sciark.android.data.AiUsage
import com.sciark.android.data.AiTaskEgress
import com.sciark.android.data.AiUsageRules
import com.sciark.android.data.AiUsageSummary
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class CopilotUsageRulesTest {

    private fun summary(limit: Long, used: Long, exceeded: Boolean = limit > 0 && used >= limit): AiUsageSummary =
        AiUsageSummary(
            schema = AiUsageRules.SCHEMA,
            calls = 4L,
            totalTokens = used,
            budget = AiBudgetWindow(
                dailyTokenLimit = limit,
                windowStart = "2026-12-15T16:00:00.000Z",
                usedInWindow = used,
                remaining = if (limit > 0) (limit - used).coerceAtLeast(0) else null,
                exceeded = exceeded,
            ),
        )

    private fun preview(): CopilotPreview = CopilotPreview(
        profileId = "profile-1",
        profileLabel = "DeepSeek",
        baseUrl = "https://api.deepseek.com/v1",
        origin = "https://api.deepseek.com",
        model = "deepseek-chat",
        question = "样本量是多少？",
        evidence = emptyList(),
        taskId = "copilot.answer",
        schema = "sciark-ai-tasks@1",
        version = "1",
        messages = listOf(AiChatMessage("user", "question")),
        temperature = 0.2,
        maxTokens = 1600,
        egress = AiTaskEgress(totalChars = 10, evidenceCount = 1, evidenceChars = 3, passageIds = listOf("p1")),
        destinationUrl = "https://api.deepseek.com/v1/chat/completions",
    )

    @Test
    fun `blocked error only appears when budget exceeded`() {
        assertNull(CopilotUsageRules.blockedError(summary(limit = 1000L, used = 999L)))
        assertNull(CopilotUsageRules.blockedError(summary(limit = 0L, used = 5000L, exceeded = false)))
        assertEquals(
            "今日 Token 预算已用完（已用 1200 / 上限 1000）",
            CopilotUsageRules.blockedError(summary(limit = 1000L, used = 1200L)),
        )
    }

    @Test
    fun `budget exceeded closes confirm clears send state and stores summary`() {
        val p = preview()
        val blockedSummary = summary(limit = 1000L, used = 1200L)
        val before = CopilotState(
            open = true,
            question = "样本量是多少？",
            confirmOpen = true,
            preview = p,
            asking = true,
            generating = true,
            stopped = false,
            answeredPreview = p,
            modelUsed = "stale-model",
            elapsedMs = 321L,
            usage = AiUsage(10, 5, 15),
            verifying = true,
            verificationError = "old",
            usageSummary = summary(limit = 1000L, used = 100L),
            accountingNote = "old-note",
        )
        val after = CopilotUsageRules.blockForBudget(before, blockedSummary)
        assertFalse(after.confirmOpen)
        assertNull(after.preview)
        assertFalse(after.asking)
        assertFalse(after.generating)
        assertFalse(after.stopped)
        assertFalse(after.verifying)
        assertNull(after.answeredPreview)
        assertEquals("", after.modelUsed)
        assertEquals(0L, after.elapsedMs)
        assertNull(after.usage)
        assertNull(after.verification)
        assertNull(after.verificationError)
        assertNull(after.accountingNote)
        assertEquals("样本量是多少？", after.question)
        assertEquals("今日 Token 预算已用完（已用 1200 / 上限 1000）", after.error)
        assertEquals(blockedSummary, after.usageSummary)
    }

    @Test
    fun `summary failure closes confirm without touching previous usage summary`() {
        val p = preview()
        val previous = summary(limit = 0L, used = 33L, exceeded = false)
        val before = CopilotState(
            open = true,
            confirmOpen = true,
            preview = p,
            asking = true,
            generating = true,
            answeredPreview = p,
            modelUsed = "stale",
            elapsedMs = 10L,
            usage = AiUsage(1, 1, 2),
            usageSummary = previous,
        )
        val after = CopilotUsageRules.blockForSummaryFailure(before, "读取今日 Token 用量失败，已取消发送：offline")
        assertFalse(after.confirmOpen)
        assertNull(after.preview)
        assertFalse(after.asking)
        assertFalse(after.generating)
        assertNull(after.answeredPreview)
        assertNull(after.usage)
        assertEquals("", after.modelUsed)
        assertEquals(0L, after.elapsedMs)
        assertEquals("读取今日 Token 用量失败，已取消发送：offline", after.error)
        assertSame(previous, after.usageSummary)
    }

    @Test
    fun `accounting note preserves complete answer and stopped state`() {
        val partial = "partial answer\n\n" + "（已停止生成，未完成引用校验）"
        val before = CopilotState(
            open = true,
            asking = false,
            generating = false,
            stopped = true,
            answer = partial,
            verificationError = null,
        )
        val after = CopilotUsageRules.withAccountingNote(before, "用量记录失败：offline")
        assertTrue(after.stopped)
        assertEquals(partial, after.answer)
        assertEquals("用量记录失败：offline", after.accountingNote)
        assertNull(after.error)
        assertEquals("今日用量 300/1000 tokens", AiUsageRules.copilotUsageLine(summary(limit = 1000L, used = 300L)))
        assertNotNull(AiUsageRules.copilotUsageLine(summary(limit = 0L, used = 0L, exceeded = false)))
    }
}
