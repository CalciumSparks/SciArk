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

    @Test
    fun `parses literature search result with reports and nullable metadata`() {
        val raw = """
            {
              "id": "req-11",
              "ok": true,
              "result": {
                "query": "urban heat",
                "results": [
                  {
                    "title": "Urban heat islands and ventilation corridors",
                    "authors": ["A. Researcher", "B. Writer"],
                    "year": 2024,
                    "venue": "Journal of Urban Climate",
                    "doi": null,
                    "abstract": "A cross-city comparison.",
                    "url": null,
                    "source": "crossref"
                  }
                ],
                "reports": [
                  { "source": "crossref", "status": "ok", "count": 1, "ms": 120 },
                  { "source": "openalex", "status": "error", "count": 0, "ms": 900, "message": "timeout" }
                ],
                "totalBeforeDedupe": 3,
                "duplicatesRemoved": 2
              }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            LiteratureSearchResult.serializer(),
        )

        assertEquals("urban heat", result.query)
        assertEquals(1, result.results.size)
        val paper = result.results.single()
        assertEquals("Urban heat islands and ventilation corridors", paper.title)
        assertEquals(listOf("A. Researcher", "B. Writer"), paper.authors)
        assertEquals(2024L, paper.year)
        assertEquals(null, paper.doi)
        assertEquals("crossref", paper.source)
        assertEquals(2, result.reports.size)
        assertEquals("error", result.reports[1].status)
        assertEquals("timeout", result.reports[1].message)
        assertEquals(3, result.totalBeforeDedupe)
        assertEquals(2, result.duplicatesRemoved)
    }

    @Test
    fun `encodes literature search params with trimmed query and distinct sources`() {
        val params = CoreContract.literatureSearchParams(
            query = "  urban heat  ",
            sources = listOf("crossref", "openalex", "crossref", ""),
            limit = 25,
        )

        assertEquals("urban heat", (params["query"] as JsonPrimitive).content)
        assertEquals(25, (params["limit"] as JsonPrimitive).content.toInt())
        val sources = (params["sources"] as kotlinx.serialization.json.JsonArray)
            .map { (it as JsonPrimitive).content }
        assertEquals(listOf("crossref", "openalex"), sources)
    }

    @Test
    fun `encodes papers import params with camelCase envelope fields`() {
        val params = CoreContract.importPapersParams(
            projectId = "p-7",
            records = listOf(
                PaperRecord(
                    title = "Paper",
                    authors = listOf("Author"),
                    year = 2020,
                    venue = "Venue",
                    doi = "10.1000/x",
                    abstractText = "Abstract",
                    url = "https://example.org/p",
                    source = "crossref",
                ),
            ),
        )

        assertEquals("p-7", (params["projectId"] as JsonPrimitive).content)
        val record = (params["records"] as kotlinx.serialization.json.JsonArray).single()
            as kotlinx.serialization.json.JsonObject
        assertEquals("Paper", (record["title"] as JsonPrimitive).content)
        assertEquals("Abstract", (record["abstract"] as JsonPrimitive).content)
        assertEquals("crossref", (record["source"] as JsonPrimitive).content)
    }

    @Test
    fun `parses papers list result with total and all stored paper keys`() {
        val raw = """
            {
              "id": "req-13",
              "ok": true,
              "result": {
                "total": 3,
                "papers": [
                  {
                    "id": "paper-1",
                    "title": "Urban heat islands and ventilation corridors",
                    "authors": ["A. Researcher"],
                    "year": 2024,
                    "venue": "Journal of Urban Climate",
                    "doi": "10.1000/xyz",
                    "abstract": "A cross-city comparison.",
                    "source": "crossref",
                    "citationCount": 12,
                    "tags": ["urban", "climate"],
                    "addedAt": "2026-01-02T03:04:05.000Z"
                  },
                  {
                    "id": "paper-2",
                    "title": "Legacy record",
                    "authors": [],
                    "year": null,
                    "venue": "",
                    "doi": null,
                    "abstract": "",
                    "source": "manual",
                    "citationCount": 0,
                    "tags": [],
                    "addedAt": ""
                  }
                ]
              }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            StoredPapersResult.serializer(),
        )

        assertEquals(3, result.total)
        assertEquals(2, result.papers.size)
        val first = result.papers[0]
        assertEquals("paper-1", first.id)
        assertEquals("Urban heat islands and ventilation corridors", first.title)
        assertEquals(listOf("A. Researcher"), first.authors)
        assertEquals(2024L, first.year)
        assertEquals("Journal of Urban Climate", first.venue)
        assertEquals("10.1000/xyz", first.doi)
        assertEquals("A cross-city comparison.", first.abstractText)
        assertEquals("crossref", first.source)
        assertEquals(12L, first.citationCount)
        assertEquals(listOf("urban", "climate"), first.tags)
        assertEquals("2026-01-02T03:04:05.000Z", first.addedAt)

        val legacy = result.papers[1]
        assertEquals("manual", legacy.source)
        assertEquals(null, legacy.year)
        assertEquals(null, legacy.doi)
        assertEquals(0L, legacy.citationCount)
        assertEquals(emptyList<String>(), legacy.tags)
        assertEquals("", legacy.addedAt)
    }

    @Test
    fun `encodes papers list params with default limit and trimmed project id`() {
        val params = CoreContract.papersListParams(projectId = "  p-7  ")

        assertEquals("p-7", (params["projectId"] as JsonPrimitive).content)
        assertEquals(50, (params["limit"] as JsonPrimitive).content.toInt())
        assertEquals(0, (params["offset"] as JsonPrimitive).content.toInt())
    }

    @Test
    fun `encodes papers list params with explicit page window`() {
        val params = CoreContract.papersListParams("p-7", limit = 20, offset = 40)

        assertEquals("p-7", (params["projectId"] as JsonPrimitive).content)
        assertEquals(20, (params["limit"] as JsonPrimitive).content.toInt())
        assertEquals(40, (params["offset"] as JsonPrimitive).content.toInt())
    }

    @Test
    fun `storage error keeps structured data for the ui`() {
        val raw = """
            {
              "id": "req-12",
              "ok": false,
              "error": {
                "code": "storage_error",
                "message": "database is not writable",
                "data": {
                  "dataDir": "/data/user/0/com.sciark.android/files/core",
                  "dbPath": "/data/user/0/com.sciark.android/files/core/sciark.db",
                  "storage": { "kind": "permission_denied", "writable": false, "dbExists": false }
                }
              }
            }
        """.trimIndent()

        val failure = coreFailure {
            CoreContract.requireResult(CoreContract.parseResponse(raw), BootstrapResult.serializer())
        }
        assertEquals("storage_error", failure.code)
        assertEquals(
            "/data/user/0/com.sciark.android/files/core",
            (failure.data?.get("dataDir") as JsonPrimitive).content,
        )
        val storage = failure.data?.get("storage") as kotlinx.serialization.json.JsonObject
        assertEquals("permission_denied", (storage["kind"] as JsonPrimitive).content)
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
