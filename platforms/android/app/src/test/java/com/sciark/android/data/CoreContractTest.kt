package com.sciark.android.data

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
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
        assertFalse("blank workspaceDir must be omitted", params.containsKey("workspaceDir"))
    }

    @Test
    fun `create request includes trimmed workspaceDir only when non blank`() {
        val withDir = NewProjectDraft(
            title = "城市热岛",
            field = "建筑与城市规划",
            question = "如何布局通风廊道？",
            summary = "",
            researchType = "empirical",
            stage = "question",
            workspaceDir = "  /storage/emulated/0/Documents/SciArkProjects  ",
        )
        val encoded = CoreContract.createParams(withDir)
        assertEquals(
            "/storage/emulated/0/Documents/SciArkProjects",
            (encoded["workspaceDir"] as JsonPrimitive).content,
        )

        val blankDir = CoreContract.createParams(withDir.copy(workspaceDir = "   "))
        assertFalse("blank workspaceDir must be omitted", blankDir.containsKey("workspaceDir"))

        val raw = CoreContract.encodeRequest(
            id = "req-11",
            method = "projects.create",
            params = encoded,
        )
        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), raw)
        assertEquals("projects.create", request.method)
        assertEquals(
            "/storage/emulated/0/Documents/SciArkProjects",
            (request.params["workspaceDir"] as JsonPrimitive).content,
        )
    }

    @Test
    fun `project summary parses workspaceDir and tolerates legacy payloads`() {
        val raw = """
            {
              "id": "req-12",
              "ok": true,
              "result": {
                "projects": [
                  {
                    "id": "p-1",
                    "title": "城市热岛",
                    "workspaceDir": "/data/sciark/projects/p-1",
                    "updatedAt": "2026-01-02T03:04:05Z"
                  },
                  {
                    "id": "p-2",
                    "title": "旧内核项目",
                    "updatedAt": "2026-01-02T03:04:05Z"
                  }
                ],
                "settings": { "theme": "voyage", "locale": "zh-CN", "onboarded": true },
                "dataDir": "/data/sciark"
              }
            }
        """.trimIndent()

        val bootstrap = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            BootstrapResult.serializer(),
        )
        assertEquals("/data/sciark/projects/p-1", bootstrap.projects[0].workspaceDir)
        assertNull(bootstrap.projects[1].workspaceDir)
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
                  { "source": "openalex", "status": "error", "count": 0, "ms": 900, "message": "timeout", "rateLimited": true, "suggestion": "降低请求频率后重试" }
                ],
                "totalBeforeDedupe": 3,
                "duplicatesRemoved": 2,
                "contributions": [
                  { "source": "crossref", "beforeDedupe": 2, "unique": 1, "merged": 1 },
                  { "source": "openalex", "beforeDedupe": 1, "unique": 1, "merged": 0 }
                ],
                "totalUnique": 2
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
        assertFalse(result.reports[0].rateLimited)
        assertNull(result.reports[0].suggestion)
        assertEquals("error", result.reports[1].status)
        assertEquals("timeout", result.reports[1].message)
        assertTrue(result.reports[1].rateLimited)
        assertEquals("降低请求频率后重试", result.reports[1].suggestion)
        assertEquals(3, result.totalBeforeDedupe)
        assertEquals(2, result.duplicatesRemoved)
        assertEquals(2, result.contributions.size)
        assertEquals("crossref", result.contributions[0].source)
        assertEquals(2, result.contributions[0].beforeDedupe)
        assertEquals(1, result.contributions[0].unique)
        assertEquals(1, result.contributions[0].merged)
        assertEquals("openalex", result.contributions[1].source)
        assertEquals(0, result.contributions[1].merged)
        assertEquals(2, result.totalUnique)
    }

    @Test
    fun `literature search result defaults new 0_23 fields when missing`() {
        val raw = """
            {
              "id": "req-11b",
              "ok": true,
              "result": {
                "query": "legacy",
                "results": [
                  { "title": "Legacy record", "source": "crossref" }
                ],
                "reports": [
                  { "source": "crossref", "status": "ok", "count": 1, "ms": 10 }
                ],
                "totalBeforeDedupe": 1,
                "duplicatesRemoved": 0
              }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            LiteratureSearchResult.serializer(),
        )
        assertTrue(result.contributions.isEmpty())
        assertEquals(0, result.totalUnique)
        assertFalse(result.reports.single().rateLimited)
        assertNull(result.reports.single().suggestion)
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

    @Test
    fun `parses drafts list newest first with legacy defaults`() {
        val raw = """
            {
              "id": "req-13",
              "ok": true,
              "result": {
                "drafts": [
                  {
                    "id": "draft-2",
                    "title": "第一章 研究问题",
                    "updatedAt": "2026-02-03T04:05:06Z",
                    "templateId": "tpl-paper",
                    "wordCount": 128,
                    "sectionCount": 2,
                    "futureField": true
                  },
                  {
                    "id": "draft-1",
                    "title": "旧草稿",
                    "wordCount": 0,
                    "sectionCount": 0
                  }
                ]
              }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            DraftListResult.serializer(),
        )
        assertEquals(2, result.drafts.size)
        val newest = result.drafts.first()
        assertEquals("draft-2", newest.id)
        assertEquals("第一章 研究问题", newest.title)
        assertEquals("2026-02-03T04:05:06Z", newest.updatedAt)
        assertEquals("tpl-paper", newest.templateId)
        assertEquals(128, newest.wordCount)
        assertEquals(2, newest.sectionCount)
        assertEquals(null, result.drafts[1].templateId)
        assertEquals("", result.drafts[1].updatedAt)
    }

    @Test
    fun `parses draft document with sections and latex source`() {
        val raw = """
            {
              "id": "req-14",
              "ok": true,
              "result": {
                "id": "draft-1",
                "projectId": "p-1",
                "title": "方法",
                "sections": [
                  {
                    "key": "section-1",
                    "title": "第 1 节",
                    "content": "高密度城区需要通风廊道。",
                    "wordCount": 12
                  },
                  {
                    "key": "section-2",
                    "title": "第 2 节",
                    "content": "",
                    "wordCount": 0
                  }
                ],
                "latexSource": "\\section{方法}",
                "createdAt": "2026-02-01T00:00:00Z",
                "updatedAt": "2026-02-03T04:05:06Z"
              }
            }
        """.trimIndent()

        val document = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            DraftDocument.serializer(),
        )
        assertEquals("draft-1", document.id)
        assertEquals("p-1", document.projectId)
        assertEquals("方法", document.title)
        assertEquals(2, document.sections.size)
        assertEquals("section-1", document.sections[0].key)
        assertEquals(12, document.sections[0].wordCount)
        assertEquals(0, document.sections[1].wordCount)
        assertEquals("\\section{方法}", document.latexSource)
        assertEquals(null, document.templateId)
    }

    @Test
    fun `encodes drafts list and get params`() {
        val list = CoreContract.draftsListParams("  p-1  ")
        assertEquals("p-1", (list["projectId"] as JsonPrimitive).content)

        val withId = CoreContract.draftGetParams(" p-1 ", " d-1 ")
        assertEquals("p-1", (withId["projectId"] as JsonPrimitive).content)
        assertEquals("d-1", (withId["draftId"] as JsonPrimitive).content)

        val newest = CoreContract.draftGetParams("p-1", "   ")
        assertFalse(newest.containsKey("draftId"))
    }

    @Test
    fun `encodes drafts save params preserving body and latex whitespace`() {
        val request = DraftSaveRequest(
            id = " draft-1 ",
            title = "  第一章 研究问题  ",
            sections = listOf(
                DraftSection(
                    key = "section-1",
                    title = "第 1 节",
                    content = "  第一段\n\n第二段  ",
                    wordCount = 42,
                ),
            ),
            latexSource = "\\section{研究问题}\n  正文",
            templateId = " tpl-paper ",
        )

        val params = CoreContract.draftSaveParams(" p-1 ", request)
        assertEquals("p-1", (params["projectId"] as JsonPrimitive).content)
        val draft = params["draft"] as kotlinx.serialization.json.JsonObject
        assertEquals("draft-1", (draft["id"] as JsonPrimitive).content)
        assertEquals("第一章 研究问题", (draft["title"] as JsonPrimitive).content)
        assertEquals("tpl-paper", (draft["templateId"] as JsonPrimitive).content)
        assertEquals(
            "\\section{研究问题}\n  正文",
            (draft["latexSource"] as JsonPrimitive).content,
        )
        val section = (draft["sections"] as kotlinx.serialization.json.JsonArray)
            .single() as kotlinx.serialization.json.JsonObject
        assertEquals("section-1", (section["key"] as JsonPrimitive).content)
        assertEquals(
            "  第一段\n\n第二段  ",
            (section["content"] as JsonPrimitive).content,
        )
        // 字数由内核重算，客户端不得回传本地/旧的字数。
        assertFalse(section.containsKey("wordCount"))
    }

    @Test
    fun `new draft save params omit null id and template`() {
        val params = CoreContract.draftSaveParams(
            "p-1",
            DraftSaveRequest(title = "未命名文稿", sections = emptyList(), latexSource = ""),
        )
        val draft = params["draft"] as kotlinx.serialization.json.JsonObject
        assertFalse(draft.containsKey("id"))
        assertFalse(draft.containsKey("templateId"))
        assertEquals("未命名文稿", (draft["title"] as JsonPrimitive).content)
    }

    @Test
    fun `parses latex status reporting desktop only typesetting`() {
        val raw = """
            {
              "id": "req-15",
              "ok": true,
              "result": {
                "available": false,
                "engine": "tectonic",
                "binary": null,
                "cacheDir": "/data/user/0/com.sciark.android/files/core/tectonic-cache",
                "reason": "typesetting is desktop-only in M3.1",
                "futureField": 1
              }
            }
        """.trimIndent()

        val status = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            LatexStatus.serializer(),
        )
        assertFalse(status.available)
        assertEquals("tectonic", status.engine)
        assertEquals(null, status.binary)
        assertEquals(
            "/data/user/0/com.sciark.android/files/core/tectonic-cache",
            status.cacheDir,
        )
        assertEquals("typesetting is desktop-only in M3.1", status.reason)
    }

    @Test
    fun `parses latex status with tolerant defaults`() {
        val status = CoreContract.requireResult(
            CoreContract.parseResponse(
                """{"id":"req-16","ok":true,"result":{"available":true,"engine":"tectonic"}}""",
            ),
            LatexStatus.serializer(),
        )
        assertTrue(status.available)
        assertEquals("tectonic", status.engine)
        assertEquals(null, status.binary)
        assertEquals("", status.cacheDir)
        assertEquals(null, status.reason)
    }

    @Test
    fun `parses draft templates preserving section titles`() {
        val raw = """
            {
              "id": "req-17",
              "ok": true,
              "result": {
                "templates": [
                  {
                    "id": "ctexart-zh",
                    "name": "中文论文（ctexart）",
                    "description": "中文单栏论文骨架",
                    "language": "zh",
                    "latexSource": "\\documentclass{ctexart}",
                    "sectionTitles": ["引言", "方法", "讨论"],
                    "futureField": true
                  },
                  {
                    "id": "article-en",
                    "name": "English article",
                    "description": "Single column",
                    "language": "en",
                    "latexSource": "\\documentclass{article}",
                    "sectionTitles": []
                  }
                ]
              }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            DraftTemplatesResult.serializer(),
        )
        assertEquals(2, result.templates.size)
        val chinese = result.templates[0]
        assertEquals("ctexart-zh", chinese.id)
        assertEquals("中文论文（ctexart）", chinese.name)
        assertEquals("zh", chinese.language)
        assertEquals(listOf("引言", "方法", "讨论"), chinese.sectionTitles)
        assertEquals("\\documentclass{ctexart}", chinese.latexSource)
        assertEquals("en", result.templates[1].language)
        assertTrue(result.templates[1].sectionTitles.isEmpty())
    }

    @Test
    fun `parses draft versions newest first`() {
        val raw = """
            {
              "id": "req-18",
              "ok": true,
              "result": {
                "versions": [
                  {
                    "id": "v-2",
                    "draftId": "d-1",
                    "label": "结构调整",
                    "title": "第一章",
                    "wordCount": 120,
                    "createdAt": "2026-02-03T04:05:06Z"
                  },
                  {
                    "id": "v-1",
                    "draftId": "d-1",
                    "label": "初稿",
                    "title": "第一章",
                    "wordCount": 80,
                    "createdAt": "2026-02-02T04:05:06Z"
                  }
                ]
              }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            DraftVersionsResult.serializer(),
        )
        assertEquals(listOf("v-2", "v-1"), result.versions.map { it.id })
        assertEquals("结构调整", result.versions[0].label)
        assertEquals(120, result.versions[0].wordCount)
        assertEquals("2026-02-02T04:05:06Z", result.versions[1].createdAt)
    }

    @Test
    fun `encodes versions snapshot and restore params`() {
        val versions = CoreContract.draftVersionsParams(" p-1 ", " d-1 ")
        assertEquals("p-1", (versions["projectId"] as JsonPrimitive).content)
        assertEquals("d-1", (versions["draftId"] as JsonPrimitive).content)

        val noLabel = CoreContract.draftSnapshotParams("p-1", "d-1", "   ")
        assertFalse(noLabel.containsKey("label"))
        val labelled = CoreContract.draftSnapshotParams("p-1", "d-1", "  方法重写前  ")
        assertEquals("方法重写前", (labelled["label"] as JsonPrimitive).content)

        val restore = CoreContract.draftRestoreParams(" p-1 ", " d-1 ", " v-1 ")
        assertEquals("p-1", (restore["projectId"] as JsonPrimitive).content)
        assertEquals("d-1", (restore["draftId"] as JsonPrimitive).content)
        assertEquals("v-1", (restore["versionId"] as JsonPrimitive).content)
    }

    @Test
    fun `encodes bibtex params trimming deduplicating and capping ids`() {
        val params = CoreContract.bibtexParams(" p-1 ", listOf(" paper-1 ", "", "paper-1", "paper-2"))
        assertEquals("p-1", (params["projectId"] as JsonPrimitive).content)
        val ids = (params["ids"] as kotlinx.serialization.json.JsonArray)
            .map { (it as JsonPrimitive).content }
        assertEquals(listOf("paper-1", "paper-2"), ids)

        val many = (1..205).map { "p-$it" }
        val capped = CoreContract.bibtexParams("p-1", many)["ids"]
            as kotlinx.serialization.json.JsonArray
        assertEquals(CoreContract.MAX_BIBTEX_IDS, capped.size)
    }

    @Test
    fun `parses bibtex entries and thebibliography block`() {
        val raw = """
            {
              "id": "req-19",
              "ok": true,
              "result": {
                "entries": [
                  {
                    "paperId": "paper-1",
                    "key": "lovelace2024a",
                    "bibtex": "@article{lovelace2024a, title={A Study}}"
                  }
                ],
                "thebibliography": "\\begin{thebibliography}{200}\n\\bibitem{lovelace2024a} Ada. \n\\end{thebibliography}"
              }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            BibtexResult.serializer(),
        )
        assertEquals(1, result.entries.size)
        assertEquals("lovelace2024a", result.entries[0].key)
        assertTrue(result.entries[0].bibtex.startsWith("@article{lovelace2024a"))
        assertTrue(result.thebibliography.startsWith("\\begin{thebibliography}{200}"))
    }

    @Test
    fun `parses import PDF result with null size and duplicate flag`() {
        val raw = """
            {
              "id": "req-20",
              "ok": true,
              "result": {
                "paperId": "paper-9",
                "title": "城市热岛 PDF",
                "hasPdf": true,
                "pdfSize": null,
                "duplicate": true
              }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            ImportPdfResult.serializer(),
        )
        assertEquals("paper-9", result.paperId)
        assertEquals("城市热岛 PDF", result.title)
        assertTrue(result.hasPdf)
        assertNull(result.pdfSize)
        assertTrue(result.duplicate)
    }

    @Test
    fun `parses paper pdf result and stored paper pdf fields`() {
        val raw = """
            {
              "id": "req-21",
              "ok": true,
              "result": {
                "path": "/data/user/0/com.sciark.android/files/core/attachments/a.pdf",
                "size": 2048,
                "fileName": "a.pdf"
              }
            }
        """.trimIndent()

        val pdf = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            PaperPdfResult.serializer(),
        )
        assertTrue(pdf.path.endsWith("attachments/a.pdf"))
        assertEquals(2048L, pdf.size)
        assertEquals("a.pdf", pdf.fileName)

        val paper = CoreContract.json.decodeFromString(
            StoredPaper.serializer(),
            """{"id":"p-1","title":"Paper","hasPdf":true,"pdfSize":2048}""",
        )
        assertTrue(paper.hasPdf)
        assertEquals(2048L, paper.pdfSize)

        val legacy = CoreContract.json.decodeFromString(
            StoredPaper.serializer(),
            """{"id":"p-2","title":"Legacy"}""",
        )
        assertFalse(legacy.hasPdf)
        assertNull(legacy.pdfSize)
    }

    @Test
    fun `encodes import PDF and paper pdf params`() {
        val trimmed = CoreContract.importPdfParams(
            projectId = "  p-1  ",
            sourcePath = "  /cache/paper.pdf  ",
            title = "  城市热岛  ",
        )
        assertEquals("p-1", (trimmed["projectId"] as JsonPrimitive).content)
        assertEquals("/cache/paper.pdf", (trimmed["sourcePath"] as JsonPrimitive).content)
        assertEquals("城市热岛", (trimmed["title"] as JsonPrimitive).content)

        val blankTitle = CoreContract.importPdfParams("p-1", "/cache/a.pdf", "   ")
        assertFalse(blankTitle.containsKey("title"))
        assertFalse(blankTitle.containsKey("authors"))
        assertFalse(blankTitle.containsKey("doi"))

        val pdf = CoreContract.paperPdfParams(" p-1 ", " paper-2 ")
        assertEquals("p-1", (pdf["projectId"] as JsonPrimitive).content)
        assertEquals("paper-2", (pdf["paperId"] as JsonPrimitive).content)
    }

    @Test
    fun `parses import RIS result with core duplicate counts`() {
        val raw = """
            {
              "id": "req-ris",
              "ok": true,
              "result": { "imported": 2, "duplicates": 1 }
            }
        """.trimIndent()

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            ImportRisResult.serializer(),
        )
        assertEquals(2, result.imported)
        assertEquals(1, result.duplicates)
    }

    @Test
    fun `import RIS result tolerates a legacy empty payload`() {
        val raw = """{"id":"req-ris","ok":true,"result":{}}"""

        val result = CoreContract.requireResult(
            CoreContract.parseResponse(raw),
            ImportRisResult.serializer(),
        )
        assertEquals(0, result.imported)
        assertEquals(0, result.duplicates)
    }

    @Test
    fun `encodes RIS params preserving record text and campus tags`() {
        val ris = "TY  - JOUR\r\nTI  - 城市热岛\r\nER  - \r\n\r\n"
        val params = CoreContract.importRisParams(
            projectId = "  p-1  ",
            ris = ris,
            source = "  campus  ",
            tags = listOf("  Campus  ", "", "Campus", "校园"),
        )

        assertEquals("p-1", (params["projectId"] as JsonPrimitive).content)
        assertEquals(ris, (params["ris"] as JsonPrimitive).content)
        assertEquals("campus", (params["source"] as JsonPrimitive).content)
        val tags = (params["tags"] as JsonArray).map { (it as JsonPrimitive).content }
        assertEquals(listOf("Campus", "校园"), tags)

        val defaults = CoreContract.importRisParams("p-1", ris)
        assertEquals("campus", (defaults["source"] as JsonPrimitive).content)
        assertEquals(
            listOf("Campus"),
            (defaults["tags"] as JsonArray).map { (it as JsonPrimitive).content },
        )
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
