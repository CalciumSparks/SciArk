package com.sciark.android.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AiTasksContractsTest {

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

    private fun preparedJson(): String = """
        {"schema":"sciark-ai-tasks@1","taskId":"copilot.answer","version":"1",
         "temperature":0.2,"maxTokens":1600,"output":"text",
         "messages":[{"role":"system","content":"sys prompt"},{"role":"user","content":"user prompt"}],
         "egress":{"totalChars":123,"evidenceCount":2,"evidenceChars":80,"hasFulltext":true,"passageIds":["p1","p2"]}}
    """.trimIndent()

    @Test
    fun `prepared task DTO decodes messages limits and core egress counts`() {
        val prepared = CoreContract.json.decodeFromString(AiPreparedTask.serializer(), preparedJson())
        assertEquals("sciark-ai-tasks@1", prepared.schema)
        assertEquals("copilot.answer", prepared.taskId)
        assertEquals("1", prepared.version)
        assertEquals(0.2, prepared.temperature, 0.0001)
        assertEquals(1600, prepared.maxTokens)
        assertEquals("text", prepared.output)
        assertEquals(listOf("system", "user"), prepared.messages.map { it.role })
        assertEquals("user prompt", prepared.messages[1].content)
        assertEquals(123, prepared.egress.totalChars)
        assertEquals(2, prepared.egress.evidenceCount)
        assertEquals(80, prepared.egress.evidenceChars)
        assertTrue(prepared.egress.hasFulltext)
        assertEquals(listOf("p1", "p2"), prepared.egress.passageIds)
    }

    @Test
    fun `repository prepare sends core ai tasks prepare with hits evidence fields`() {
        val (repository, core) = repositoryReturning(preparedJson())
        val evidence = listOf(
            AiEvidenceInput(passageId = "p1", paperId = "paper-1", source = "fulltext", text = "全文段落"),
            AiEvidenceInput(passageId = "p2", paperId = "paper-2", source = "abstract", text = "摘要段落"),
        )
        val prepared = repository.aiTasksPrepareCopilot(
            question = "  样本量是多少？  ",
            researchQuestion = "  项目总问题  ",
            evidence = evidence,
        )
        assertEquals("copilot.answer", prepared.taskId)
        assertEquals(1600, prepared.maxTokens)
        val request = core.requests.single()
        assertEquals("ai.tasks.prepare", request.method)
        assertEquals("copilot.answer", request.params["taskId"]!!.jsonPrimitive.content)
        val inputs = request.params["inputs"]!!.jsonObject
        assertEquals("样本量是多少？", inputs["question"]!!.jsonPrimitive.content)
        assertEquals("项目总问题", inputs["researchQuestion"]!!.jsonPrimitive.content)
        val sent = inputs["evidence"]!!.jsonArray
        assertEquals(2, sent.size)
        val first = sent[0].jsonObject
        assertEquals("p1", first["passageId"]!!.jsonPrimitive.content)
        assertEquals("paper-1", first["paperId"]!!.jsonPrimitive.content)
        assertEquals("fulltext", first["source"]!!.jsonPrimitive.content)
        assertEquals("全文段落", first["text"]!!.jsonPrimitive.content)
        val second = sent[1].jsonObject
        assertEquals("abstract", second["source"]!!.jsonPrimitive.content)
        assertEquals("摘要段落", second["text"]!!.jsonPrimitive.content)
    }

    @Test
    fun `repository verify sends taskId payload answer and evidenceIds and decodes guard result`() {
        val verifyJson = """
            {"taskId":"copilot.answer","ok":false,"citations":[1],"invalidCitations":["[P9]"],
             "violations":[{"code":"unknown_citation","detail":"[P9]"}]}
        """.trimIndent()
        val (repository, core) = repositoryReturning(verifyJson)
        val result = repository.aiVerifyCopilot("结论 [P1][P9]", listOf("p1", "p2"))
        assertFalse(result.ok)
        assertEquals("copilot.answer", result.taskId)
        assertEquals(listOf(1), result.citations)
        assertEquals(listOf("[P9]"), result.invalidCitations)
        assertEquals("unknown_citation", result.violations.single().code)
        assertEquals("[P9]", result.violations.single().detail)
        val request = core.requests.single()
        assertEquals("ai.verify", request.method)
        assertEquals("copilot.answer", request.params["taskId"]!!.jsonPrimitive.content)
        val payload = request.params["payload"]!!.jsonObject
        assertEquals("结论 [P1][P9]", payload["answer"]!!.jsonPrimitive.content)
        assertEquals(listOf("p1", "p2"), payload["evidenceIds"]!!.jsonArray.map { it.jsonPrimitive.content })
    }

    @Test
    fun `generic prepare verify builders and task list decode contracts`() {
        val inputs = buildJsonObject {
            put("paragraph", "原文")
            put("evidence", "")
        }
        val params = CoreContract.aiTaskPrepareParams(" review.paragraph ", inputs)
        assertEquals("review.paragraph", params["taskId"]!!.jsonPrimitive.content)
        assertEquals(inputs, params["inputs"]!!.jsonObject)

        val verifyParams = CoreContract.aiVerifyParams(
            "review.paragraph",
            buildJsonObject {
                put("original", "原文")
                put("proposed", "改写")
            },
        )
        assertEquals("review.paragraph", verifyParams["taskId"]!!.jsonPrimitive.content)
        assertEquals("改写", verifyParams["payload"]!!.jsonObject["proposed"]!!.jsonPrimitive.content)

        val (repository, core) = repositoryReturning(
            """{"schema":"sciark-ai-tasks@1","tasks":[{"id":"copilot.answer","version":"1","description":"问答","temperature":0.2,"maxTokens":1600,"output":"text"},{"id":"review.paragraph","version":"1","description":"审阅","temperature":0.2,"maxTokens":1600,"output":"json"}],"guards":["citation_set"]}""",
        )
        val listed = repository.aiTasksList()
        assertEquals("ai.tasks.list", core.requests.single().method)
        assertEquals("sciark-ai-tasks@1", listed.schema)
        assertEquals(2, listed.tasks.size)
        assertEquals("copilot.answer", listed.tasks.first().id)
        assertEquals(1600, listed.tasks.first().maxTokens)
        assertEquals(listOf("citation_set"), listed.guards)

        val (genericRepo, genericCore) = repositoryReturning(preparedJson())
        val generic = genericRepo.aiTasksPrepare(
            "review.paragraph",
            buildJsonObject { put("x", "y") },
        )
        assertNotNull(generic)
        assertEquals("ai.tasks.prepare", genericCore.requests.single().method)
        assertEquals("review.paragraph", genericCore.requests.single().params["taskId"]!!.jsonPrimitive.content)
    }

    @Test
    fun `evidenceFromHits maps passage paper source and text in order`() {
        val hits = listOf(
            SearchHit(passageId = " p1 ", paperId = " paper-1 ", sourceType = " fulltext ", text = "原文 A"),
            SearchHit(passageId = "p2", paperId = "paper-2", sourceType = "abstract", text = "原文 B"),
        )
        val mapped = AiTaskContracts.evidenceFromHits(hits)
        assertEquals(listOf("p1", "p2"), mapped.map { it.passageId })
        assertEquals(listOf("paper-1", "paper-2"), mapped.map { it.paperId })
        assertEquals(listOf("fulltext", "abstract"), mapped.map { it.source })
        assertEquals(listOf("原文 A", "原文 B"), mapped.map { it.text })
    }
}
