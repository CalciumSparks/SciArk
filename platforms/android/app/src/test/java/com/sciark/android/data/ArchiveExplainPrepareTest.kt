package com.sciark.android.data

import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 0.25: repository aiTasksPrepareExplain forwards kind and referenceNote to ai.tasks.prepare. */
class ArchiveExplainPrepareTest {

    private class RecordingCore(private val responder: (CoreRequest) -> String) : SciArkCoreClient {
        val requests = mutableListOf<CoreRequest>()
        override fun invoke(request: String): String {
            val parsed = CoreContract.json.decodeFromString(CoreRequest.serializer(), request)
            requests += parsed
            return responder(parsed)
        }
    }

    private fun preparedExplainJson(kind: String, noteChars: Int): String = """
        {"schema":"sciark-ai-tasks@1","taskId":"copilot.explain","version":"1","temperature":0.2,"maxTokens":1600,
         "output":"text","messages":[{"role":"system","content":"sys"},{"role":"user","content":"u"}],
         "egress":{"totalChars":120,"evidenceCount":0,"evidenceChars":0,"hasFulltext":false,"passageIds":[],
                   "kind":"$kind","referenceNoteChars":$noteChars}}
    """.trimIndent()

    @Test
    fun `aiTasksPrepareExplain sends kind and referenceNote and returns egress metadata`() {
        val core = RecordingCore { req -> """{"id":"${req.id}","ok":true,"result":${preparedExplainJson("formula", 12)}}""" }
        val repository = ProjectRepository(core = core, newRequestId = { "req-test" })
        val prepared = repository.aiTasksPrepareExplain(
            sentence = "注意力按 sqrt(d_k) 缩放",
            context = "前文",
            background = "背景",
            researchQuestion = "为什么？",
            kind = "formula",
            referenceNote = "我不懂开根号",
        )
        assertEquals("formula", prepared.egress.kind)
        assertEquals(12, prepared.egress.referenceNoteChars)
        val request = core.requests.single()
        assertEquals("ai.tasks.prepare", request.method)
        assertEquals("copilot.explain", request.params["taskId"]!!.jsonPrimitive.content)
        val inputs = request.params["inputs"]!!.jsonObject
        assertEquals("formula", inputs["kind"]!!.jsonPrimitive.content)
        assertEquals("我不懂开根号", inputs["referenceNote"]!!.jsonPrimitive.content)
        assertEquals("注意力按 sqrt(d_k) 缩放", inputs["sentence"]!!.jsonPrimitive.content)
        assertTrue(inputs.containsKey("evidence"))
    }

    @Test
    fun `aiTasksPrepareExplain preserves legacy default signature without kind or referenceNote`() {
        val core = RecordingCore { req -> """{"id":"${req.id}","ok":true,"result":${preparedExplainJson("sentence", 0)}}""" }
        val repository = ProjectRepository(core = core, newRequestId = { "req-test" })
        val prepared = repository.aiTasksPrepareExplain(
            sentence = "默认原句内容",
            context = "",
            background = "",
            researchQuestion = "",
        )
        assertEquals("sentence", prepared.egress.kind)
        assertEquals(0, prepared.egress.referenceNoteChars)
        val inputs = core.requests.single().params["inputs"]!!.jsonObject
        assertEquals("sentence", inputs["kind"]!!.jsonPrimitive.content)
        assertFalse(inputs.containsKey("referenceNote"))
    }

    @Test
    fun `older core without egress kind still decodes prepared explain`() {
        val core = RecordingCore { req ->
            """{"id":"${req.id}","ok":true,"result":{"schema":"sciark-ai-tasks@1","taskId":"copilot.explain","version":"1","temperature":0.2,"maxTokens":1600,"output":"text","messages":[{"role":"user","content":"p"}],"egress":{"totalChars":40,"evidenceCount":0,"evidenceChars":0,"hasFulltext":false,"passageIds":[]}}}"""
        }
        val repository = ProjectRepository(core = core, newRequestId = { "req-test" })
        val prepared = repository.aiTasksPrepareExplain("一句原句内容", "", "", "")
        assertEquals("", prepared.egress.kind)
        assertEquals(0, prepared.egress.referenceNoteChars)
        assertEquals(40, prepared.egress.totalChars)
    }
}
