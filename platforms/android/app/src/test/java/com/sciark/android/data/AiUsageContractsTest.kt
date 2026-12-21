package com.sciark.android.data

import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class AiUsageContractsTest {

    private class RecordingCore(
        private val responder: (CoreRequest) -> String,
    ) : SciArkCoreClient {
        val requests = mutableListOf<CoreRequest>()
        override fun invoke(request: String): String {
            val parsed = CoreContract.json.decodeFromString(CoreRequest.serializer(), request)
            requests += parsed
            return responder(parsed)
        }
    }

    private fun ok(id: String, resultJson: String): String =
        """{"id":"$id","ok":true,"result":$resultJson}"""

    private fun repositoryReturning(resultJson: String): Pair<ProjectRepository, RecordingCore> {
        val core = RecordingCore { request -> ok(request.id, resultJson) }
        return ProjectRepository(core = core, newRequestId = { "req-test" }) to core
    }

    @Test
    fun `summary DTO decodes totals groups and budget window`() {
        val json = """
            {"schema":"sciark-ai-usage@1","calls":3,"promptTokens":100,"completionTokens":50,
             "totalTokens":150,"elapsedMs":900,
             "byTask":[{"taskId":"copilot.answer","calls":2,"totalTokens":120}],
             "byModel":[{"modelId":"profile-1:deepseek-chat","calls":3,"totalTokens":150}],
             "budget":{"dailyTokenLimit":1000,"windowStart":"2026-12-15T16:00:00.000Z",
             "usedInWindow":150,"remaining":850,"exceeded":false}}
        """.trimIndent()
        val summary = CoreContract.json.decodeFromString(AiUsageSummary.serializer(), json)
        assertEquals("sciark-ai-usage@1", summary.schema)
        assertEquals(3L, summary.calls)
        assertEquals(100L, summary.promptTokens)
        assertEquals(50L, summary.completionTokens)
        assertEquals(150L, summary.totalTokens)
        assertEquals(900L, summary.elapsedMs)
        assertEquals("copilot.answer", summary.byTask.single().taskId)
        assertEquals(2L, summary.byTask.single().calls)
        assertEquals(120L, summary.byTask.single().totalTokens)
        assertEquals("profile-1:deepseek-chat", summary.byModel.single().modelId)
        assertEquals(1000L, summary.budget.dailyTokenLimit)
        assertEquals("2026-12-15T16:00:00.000Z", summary.budget.windowStart)
        assertEquals(150L, summary.budget.usedInWindow)
        assertEquals(850L, summary.budget.remaining)
        assertFalse(summary.budget.exceeded)

        val unlimited = CoreContract.json.decodeFromString(
            AiUsageSummary.serializer(),
            """{"schema":"sciark-ai-usage@1","calls":0,"promptTokens":0,"completionTokens":0,"totalTokens":0,"elapsedMs":0,"byTask":[],"byModel":[],"budget":{"dailyTokenLimit":0,"windowStart":"2026-12-15T00:00:00.000Z","usedInWindow":0,"exceeded":false}}""",
        )
        assertNull(unlimited.budget.remaining)
        assertFalse(unlimited.budget.exceeded)
    }

    @Test
    fun `record params builder sanitizes and omits optional nulls`() {
        val raw = AiUsageRecordParams(
            projectId = "  project-42  ",
            taskId = "  copilot.answer  ",
            version = "v" + "1".repeat(60),
            modelId = "bad\nmodel" + "x".repeat(180),
            promptTokens = -5L,
            completionTokens = 2_000_000_000L,
            totalTokens = 123L,
            elapsedMs = -100L,
            outcome = " CANCELLED ",
        )
        val params = CoreContract.aiUsageRecordParams(raw)
        assertEquals("project-42", params["projectId"]!!.jsonPrimitive.content)
        assertEquals("copilot.answer", params["taskId"]!!.jsonPrimitive.content)
        assertEquals(40, params["version"]!!.jsonPrimitive.content.length)
        assertEquals(160, params["modelId"]!!.jsonPrimitive.content.length)
        assertFalse(params["modelId"]!!.jsonPrimitive.content.contains('\n'))
        assertEquals("0", params["promptTokens"]!!.jsonPrimitive.content)
        assertEquals("1000000000", params["completionTokens"]!!.jsonPrimitive.content)
        assertEquals("123", params["totalTokens"]!!.jsonPrimitive.content)
        assertEquals("0", params["elapsedMs"]!!.jsonPrimitive.content)
        assertEquals("cancelled", params["outcome"]!!.jsonPrimitive.content)

        val minimal = CoreContract.aiUsageRecordParams(AiUsageRecordParams(taskId = " copilot.answer ", modelId = "m"))
        assertEquals("copilot.answer", minimal["taskId"]!!.jsonPrimitive.content)
        assertEquals("m", minimal["modelId"]!!.jsonPrimitive.content)
        assertFalse(minimal.containsKey("projectId"))
        assertFalse(minimal.containsKey("version"))
        assertFalse(minimal.containsKey("promptTokens"))
        assertFalse(minimal.containsKey("completionTokens"))
        assertFalse(minimal.containsKey("totalTokens"))
        assertFalse(minimal.containsKey("elapsedMs"))
        assertFalse(minimal.containsKey("outcome"))
    }

    @Test
    fun `summary and budget builders encode trimmed scope and validated limit`() {
        val summary = CoreContract.aiUsageSummaryParams("  project-1  ", " 2026-12-15T16:00:00.000Z ")
        assertEquals("project-1", summary["projectId"]!!.jsonPrimitive.content)
        assertEquals("2026-12-15T16:00:00.000Z", summary["since"]!!.jsonPrimitive.content)

        val empty = CoreContract.aiUsageSummaryParams("   ", "")
        assertFalse(empty.containsKey("projectId"))
        assertFalse(empty.containsKey("since"))

        assertTrue(CoreContract.aiBudgetGetParams().isEmpty())
        val upper = CoreContract.aiBudgetSetParams(1_000_000_000L)
        assertEquals("1000000000", upper["dailyTokenLimit"]!!.jsonPrimitive.content)
        val zero = CoreContract.aiBudgetSetParams(0L)
        assertEquals("0", zero["dailyTokenLimit"]!!.jsonPrimitive.content)

        for (bad in listOf(-1L, 1_000_000_001L)) {
            try {
                CoreContract.aiBudgetSetParams(bad)
                fail("expected IllegalArgumentException for $bad")
            } catch (expected: IllegalArgumentException) {
                assertTrue(expected.message!!.contains("0 到 1000000000"))
            }
        }
    }

    @Test
    fun `repository dispatches usage and budget RPCs and decodes results`() {
        val core = RecordingCore { request ->
            when (request.method) {
                "ai.usage.record" -> ok(
                    request.id,
                    """{"schema":"sciark-ai-usage@1","id":"u1","createdAt":"2026-12-16T01:00:00.000Z","totalTokens":15,"outcome":"ok"}""",
                )
                "ai.usage.summary" -> ok(
                    request.id,
                    """{"schema":"sciark-ai-usage@1","calls":1,"promptTokens":10,"completionTokens":5,"totalTokens":15,"elapsedMs":250,"byTask":[{"taskId":"copilot.answer","calls":1,"totalTokens":15}],"byModel":[{"modelId":"p1:deepseek-chat","calls":1,"totalTokens":15}],"budget":{"dailyTokenLimit":1000,"windowStart":"2026-12-15T16:00:00.000Z","usedInWindow":15,"remaining":985,"exceeded":false}}""",
                )
                "ai.budget.get" -> ok(
                    request.id,
                    """{"schema":"sciark-ai-usage@1","budget":{"dailyTokenLimit":500}}""",
                )
                "ai.budget.set" -> ok(
                    request.id,
                    """{"schema":"sciark-ai-usage@1","budget":{"dailyTokenLimit":0}}""",
                )
                else -> error("unexpected method ${request.method}")
            }
        }
        val repository = ProjectRepository(core = core, newRequestId = { "req-test" })

        val recorded = repository.aiUsageRecord(
            projectId = " project-1 ",
            taskId = "copilot.answer",
            version = "1",
            modelId = "p1:deepseek-chat",
            promptTokens = 10L,
            completionTokens = 5L,
            totalTokens = 15L,
            elapsedMs = 250L,
            outcome = "ok",
        )
        assertEquals("sciark-ai-usage@1", recorded.schema)
        assertEquals("u1", recorded.id)
        assertEquals(15L, recorded.totalTokens)
        assertEquals("ok", recorded.outcome)
        val recordReq = core.requests[0]
        assertEquals("ai.usage.record", recordReq.method)
        val recordParams = recordReq.params
        assertEquals("project-1", recordParams["projectId"]!!.jsonPrimitive.content)
        assertEquals("copilot.answer", recordParams["taskId"]!!.jsonPrimitive.content)
        assertEquals("p1:deepseek-chat", recordParams["modelId"]!!.jsonPrimitive.content)
        assertEquals("10", recordParams["promptTokens"]!!.jsonPrimitive.content)
        assertEquals("5", recordParams["completionTokens"]!!.jsonPrimitive.content)
        assertEquals("15", recordParams["totalTokens"]!!.jsonPrimitive.content)
        assertEquals("250", recordParams["elapsedMs"]!!.jsonPrimitive.content)

        val summary = repository.aiUsageSummary("project-1", "2026-12-15T16:00:00.000Z")
        val summaryReq = core.requests[1]
        assertEquals("ai.usage.summary", summaryReq.method)
        assertEquals("project-1", summaryReq.params["projectId"]!!.jsonPrimitive.content)
        assertEquals("2026-12-15T16:00:00.000Z", summaryReq.params["since"]!!.jsonPrimitive.content)
        assertEquals(15L, summary.totalTokens)
        assertEquals(15L, summary.budget.usedInWindow)
        assertEquals(985L, summary.budget.remaining)
        assertEquals("copilot.answer", summary.byTask.single().taskId)

        val budget = repository.aiBudgetGet()
        val getReq = core.requests[2]
        assertEquals("ai.budget.get", getReq.method)
        assertTrue(getReq.params.isEmpty())
        assertEquals(500L, budget.budget.dailyTokenLimit)

        val saved = repository.aiBudgetSet(0L)
        val setReq = core.requests[3]
        assertEquals("ai.budget.set", setReq.method)
        assertEquals("0", setReq.params["dailyTokenLimit"]!!.jsonPrimitive.content)
        assertEquals(0L, saved.budget.dailyTokenLimit)
    }

    @Test
    fun `repository rejects out of range budget before invoking core`() {
        val core = RecordingCore { error("core must not be called") }
        val repository = ProjectRepository(core = core, newRequestId = { "req-test" })
        for (bad in listOf(-1L, 1_000_000_001L)) {
            try {
                repository.aiBudgetSet(bad)
                fail("expected CoreException for $bad")
            } catch (expected: CoreException) {
                assertEquals("invalid_params", expected.code)
                assertTrue(expected.message!!.contains("0 到 1000000000"))
            }
        }
        assertTrue(core.requests.isEmpty())
    }

    @Test
    fun `copilot record helper maps usage zeros model id and clamps elapsed`() {
        val withUsage = AiUsageRules.copilotRecordParams(
            projectId = " project-1 ",
            version = "1",
            profileId = "profile-1",
            model = "deepseek-chat",
            outcome = "ok",
            usage = AiUsage(promptTokens = 11, completionTokens = 7, totalTokens = 18),
            elapsedMs = 9_999_999L,
        )
        assertEquals("project-1", withUsage.projectId)
        assertEquals("copilot.answer", withUsage.taskId)
        assertEquals("1", withUsage.version)
        assertEquals("profile-1:deepseek-chat", withUsage.modelId)
        assertEquals(11L, withUsage.promptTokens)
        assertEquals(7L, withUsage.completionTokens)
        assertEquals(18L, withUsage.totalTokens)
        assertEquals(3_600_000L, withUsage.elapsedMs)
        assertEquals("ok", withUsage.outcome)

        val withoutUsage = AiUsageRules.copilotRecordParams(
            projectId = "project-1",
            version = "2",
            profileId = "p".repeat(100),
            model = "m".repeat(100),
            outcome = "weird",
            usage = null,
            elapsedMs = -5L,
        )
        assertEquals(160, withoutUsage.modelId!!.length)
        assertEquals(0L, withoutUsage.promptTokens)
        assertEquals(0L, withoutUsage.completionTokens)
        assertEquals(0L, withoutUsage.totalTokens)
        assertEquals(0L, withoutUsage.elapsedMs)
        assertEquals("failed", withoutUsage.outcome)
    }

    @Test
    fun `local day start converts midnight in system zone to UTC ISO with millis`() {
        val shanghai = ZoneId.of("Asia/Shanghai")
        assertEquals(
            "2026-12-15T16:00:00.000Z",
            AiUsageRules.localDayStartUtcIso(Instant.parse("2026-12-16T14:10:53Z"), shanghai),
        )
        val newYork = ZoneId.of("America/New_York")
        assertEquals(
            "2026-07-03T04:00:00.000Z",
            AiUsageRules.localDayStartUtcIso(Instant.parse("2026-07-04T03:00:00Z"), newYork),
        )
        assertEquals(
            "2026-12-16T00:00:00.000Z",
            AiUsageRules.localDayStartUtcIso(Instant.parse("2026-12-16T22:10:53Z"), ZoneOffset.UTC),
        )
    }

    @Test
    fun `budget validation labels and status helpers follow UI contract`() {
        assertNotNull(AiUsageRules.validateDailyTokenLimit(""))
        assertNotNull(AiUsageRules.validateDailyTokenLimit("abc"))
        assertNotNull(AiUsageRules.validateDailyTokenLimit("1.5"))
        assertNotNull(AiUsageRules.validateDailyTokenLimit("-1"))
        assertNotNull(AiUsageRules.validateDailyTokenLimit("1000000001"))
        assertNull(AiUsageRules.validateDailyTokenLimit("0"))
        assertNull(AiUsageRules.validateDailyTokenLimit(" 1000000000 "))
        assertEquals(42L, AiUsageRules.parseDailyTokenLimit(" 42 "))
        assertNull(AiUsageRules.parseDailyTokenLimit("-1"))
        assertEquals("今日 Token 预算已用完（已用 1200 / 上限 1000）", AiUsageRules.budgetExceededMessage(1200L, 1000L))
        assertEquals("不限制", AiUsageRules.budgetLimitLabel(0L))
        assertEquals("500 tokens", AiUsageRules.budgetLimitLabel(500L))

        val withLimit = AiUsageSummary(
            schema = AiUsageRules.SCHEMA,
            calls = 2L,
            totalTokens = 300L,
            budget = AiBudgetWindow(dailyTokenLimit = 1000L, usedInWindow = 300L),
        )
        assertEquals("今日用量 300/1000 tokens", AiUsageRules.copilotUsageLine(withLimit))
        val unlimited = withLimit.copy(budget = AiBudgetWindow(dailyTokenLimit = 0L, usedInWindow = 25L))
        assertEquals("今日用量 25 tokens（未设置预算上限）", AiUsageRules.copilotUsageLine(unlimited))
        assertEquals("今日用量尚未读取", AiUsageRules.copilotUsageLine(null))

        val exceeded = AiUsageRules.withDailyTokenLimit(
            AiBudgetWindow(dailyTokenLimit = 0L, usedInWindow = 1200L),
            1000L,
        )
        assertEquals(1000L, exceeded.dailyTokenLimit)
        assertEquals(0L, exceeded.remaining)
        assertTrue(exceeded.exceeded)
        val cleared = AiUsageRules.withDailyTokenLimit(exceeded, 0L)
        assertNull(cleared.remaining)
        assertFalse(cleared.exceeded)

        assertEquals(0L, AiUsageRules.clampElapsedMs(-5L))
        assertEquals(3_600_000L, AiUsageRules.clampElapsedMs(3_600_001L))
        assertEquals("p:m", AiUsageRules.normalizeModelId(" p ", " m "))
        assertEquals(160, AiUsageRules.normalizeModelId("p".repeat(80), "m".repeat(100)).length)
    }

    @Test
    fun `DemoCore reports unsupported for usage and budget RPCs`() {
        val repository = ProjectRepository(core = DemoCore(seedDemoProjects = false), newRequestId = { "req-demo" })
        val calls: List<Pair<String, () -> Any?>> = listOf(
            "ai.usage.record" to { repository.aiUsageRecord(taskId = "copilot.answer", modelId = "p:m") },
            "ai.usage.summary" to { repository.aiUsageSummary("demo-project", "2026-12-15T16:00:00.000Z") },
            "ai.budget.get" to { repository.aiBudgetGet() },
            "ai.budget.set" to { repository.aiBudgetSet(100L) },
        )
        for ((method, invoke) in calls) {
            try {
                invoke()
                fail("expected unsupported for $method")
            } catch (expected: CoreException) {
                assertEquals(method, "unsupported", expected.code)
                assertTrue(expected.message!!.contains("AI 用量账本"))
            }
        }
    }
}
