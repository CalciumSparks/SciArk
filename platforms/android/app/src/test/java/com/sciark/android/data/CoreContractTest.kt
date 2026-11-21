package com.sciark.android.data

import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** native-core-v1 JSON 信封的解析与编码测试。 */
class CoreContractTest {

    @Test
    fun `parses bootstrap response and tolerates unknown fields`() {
        val raw = """
            {
              "id": "req-1",
              "ok": true,
              "result": {
                "projects": [
                  {
                    "id": "p-1",
                    "title": "城市热岛与通风廊道",
                    "field": "建筑与城市规划",
                    "question": "高密度城区的通风廊道应如何布局？",
                    "summary": "街区样本比较。",
                    "researchType": "empirical",
                    "stage": "literature",
                    "filePath": null,
                    "updatedAt": "2026-01-02T03:04:05Z",
                    "futureField": { "nested": true }
                  }
                ],
                "settings": { "theme": "voyage", "locale": "zh-CN", "onboarded": true },
                "dataDir": "/data/sciark"
              }
            }
        """.trimIndent()

        val response = CoreContract.parseResponse(raw)
        assertTrue(response.ok)
        assertEquals("req-1", response.id)

        val bootstrap = CoreContract.requireResult(response, BootstrapResult.serializer())
        assertEquals("/data/sciark", bootstrap.dataDir)
        assertEquals(1, bootstrap.projects.size)
        val project = bootstrap.projects.single()
        assertEquals("p-1", project.id)
        assertEquals("empirical", project.researchType)
        assertEquals("literature", project.stage)
        assertEquals(null, project.filePath)
        assertEquals("voyage", bootstrap.settings.theme)
        assertTrue(bootstrap.settings.onboarded)
    }

    @Test
    fun `parses error envelope and rejects it with the core code`() {
        val raw = """
            {"id":"req-2","ok":false,"error":{"code":"not_found","message":"没有找到项目"}}
        """.trimIndent()

        val response = CoreContract.parseResponse(raw)
        assertFalse(response.ok)

        val failure = coreFailure {
            CoreContract.requireResult(response, ProjectSummary.serializer())
        }
        assertEquals("not_found", failure.code)
        assertEquals("没有找到项目", failure.message)
    }

    @Test
    fun `successful envelope without result is an invalid response`() {
        val response = CoreContract.parseResponse("""{"id":"req-3","ok":true}""")
        val failure = coreFailure {
            CoreContract.requireResult(response, BootstrapResult.serializer())
        }
        assertEquals("invalid_response", failure.code)
    }

    @Test
    fun `malformed envelope is reported as invalid response`() {
        val failure = coreFailure { CoreContract.parseResponse("<html>not json</html>") }
        assertEquals("invalid_response", failure.code)
    }

    @Test
    fun `encodes create request with trimmed params`() {
        val draft = NewProjectDraft(
            title = "  城市热岛  ",
            field = " 建筑与城市规划 ",
            question = " 如何布局通风廊道？ ",
            summary = "",
            researchType = "empirical",
            stage = "question",
        )

        val raw = CoreContract.encodeRequest(
            id = "req-9",
            method = "projects.create",
            params = CoreContract.createParams(draft),
        )
        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), raw)

        assertEquals("req-9", request.id)
        assertEquals("projects.create", request.method)
        val params = request.params
        assertEquals("城市热岛", (params["title"] as JsonPrimitive).content)
        assertEquals("建筑与城市规划", (params["field"] as JsonPrimitive).content)
        assertEquals("如何布局通风廊道？", (params["question"] as JsonPrimitive).content)
        assertEquals("empirical", (params["researchType"] as JsonPrimitive).content)
        assertEquals("question", (params["stage"] as JsonPrimitive).content)
        assertEquals("", (params["summary"] as JsonPrimitive).content)
    }

    @Test
    fun `project id params keep the id as a string`() {
        val raw = CoreContract.encodeRequest(
            id = "req-10",
            method = "projects.open",
            params = CoreContract.projectIdParams("p-42"),
        )
        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), raw)
        assertEquals("projects.open", request.method)
        assertEquals("p-42", (request.params["id"] as JsonPrimitive).content)
    }
}

private fun coreFailure(block: () -> Unit): CoreException {
    try {
        block()
    } catch (e: CoreException) {
        return e
    }
    throw AssertionError("期望抛出 CoreException")
}
