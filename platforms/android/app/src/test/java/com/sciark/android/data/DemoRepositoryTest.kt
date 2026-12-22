package com.sciark.android.data

import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** DemoCore 与 ProjectRepository 的往返测试：UI 在 JNI 就绪前依赖这条路径。 */
class DemoRepositoryTest {

    private val fixedNow = 1_700_000_000_000L

    private fun repository(seed: Boolean = true): ProjectRepository =
        ProjectRepository(
            core = DemoCore(seedDemoProjects = seed, now = { fixedNow }),
            newRequestId = { "test-request" },
        )

    @Test
    fun `bootstrap exposes seeded projects newest first`() {
        val result = repository().bootstrap()

        assertEquals(3, result.projects.size)
        assertEquals(
            listOf(
                "城市热岛与通风廊道",
                "古籍纸张的酸化与修复决策",
                "方言接触中的声调合并",
            ),
            result.projects.map { it.title },
        )
        assertEquals("voyage", result.settings.theme)
        assertEquals("zh-CN", result.settings.locale)
        assertEquals("memory://sciark-demo", result.dataDir)
    }

    @Test
    fun `repository reports the demo core label`() {
        assertEquals("DemoCore", repository().coreLabel)
    }

    @Test
    fun `create list and open round trip through the JSON contract`() {
        val repository = repository(seed = false)
        val draft = NewProjectDraft(
            title = "  方言接触中的声调合并 ",
            field = "语言学",
            question = "普通话的高强度接触是否加速吴语声调合并？",
            summary = "以两个吴语方言点为样本。",
            researchType = "case",
            stage = "data",
        )

        val created = repository.createProject(draft)

        assertEquals("方言接触中的声调合并", created.title)
        assertEquals("语言学", created.field)
        assertEquals("case", created.researchType)
        assertEquals("data", created.stage)
        assertEquals(null, created.filePath)
        assertTrue(created.id.isNotBlank())
        assertEquals(Instant.ofEpochMilli(fixedNow).toString(), created.updatedAt)

        assertEquals(listOf(created.id), repository.listProjects().map { it.id })
        assertEquals(created, repository.openProject(created.id))
    }

    @Test
    fun `demo core preserves workspaceDir on create update and clear`() {
        val repository = repository(seed = false)
        val created = repository.createProject(
            NewProjectDraft(
                title = "带文件夹的课题",
                field = "语言学",
                question = "声调如何合并？",
                summary = "",
                researchType = "case",
                stage = "data",
                workspaceDir = "  /storage/emulated/0/SciArkProjects/demo  ",
            ),
        )
        assertEquals("/storage/emulated/0/SciArkProjects/demo", created.workspaceDir)
        assertEquals("/storage/emulated/0/SciArkProjects/demo", created.filePath)

        val withoutDir = repository.createProject(
            NewProjectDraft(
                title = "默认文件夹的课题",
                field = "语言学",
                question = "声调如何合并？",
                summary = "",
                researchType = "case",
                stage = "data",
            ),
        )
        assertEquals(null, withoutDir.workspaceDir)

        val moved = repository.updateProject(created.id, workspaceDir = "/data/moved")
        assertEquals("/data/moved", moved.workspaceDir)
        assertEquals("/data/moved", moved.filePath)

        val titleOnly = repository.updateProject(created.id, title = "改标题")
        assertEquals("/data/moved", titleOnly.workspaceDir)

        val cleared = repository.updateProject(created.id, workspaceDir = "")
        assertEquals(null, cleared.workspaceDir)
        assertEquals(null, cleared.filePath)
    }

    @Test
    fun `blank required fields surface invalid_params`() {
        val failure = coreFailure {
            repository(seed = false).createProject(
                NewProjectDraft(
                    title = "   ",
                    field = "语言学",
                    question = "问题",
                    summary = "",
                    researchType = "theoretical",
                    stage = "question",
                ),
            )
        }
        assertEquals("invalid_params", failure.code)
        assertEquals("title 不能为空", failure.message)
    }

    @Test
    fun `unknown project id surfaces not_found`() {
        val failure = coreFailure { repository().openProject("missing-id") }
        assertEquals("not_found", failure.code)
    }

    @Test
    fun `seeded project can be opened by id`() {
        val project = repository().openProject("demo-paper-acid")
        assertEquals("古籍纸张的酸化与修复决策", project.title)
        assertEquals("review", project.researchType)
    }

    @Test
    fun `non JSON core output is translated to an invalid response`() {
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String = "<html>not json</html>"
            },
            newRequestId = { "bad" },
        )

        val failure = coreFailure { repository.bootstrap() }
        assertEquals("invalid_response", failure.code)
    }

    @Test
    fun `demo core answers the native core envelope`() {
        val core = DemoCore(seedDemoProjects = false, now = { fixedNow })
        val raw = core.invoke(CoreContract.encodeRequest("req-7", "core.version"))
        val response = CoreContract.parseResponse(raw)

        assertTrue(response.ok)
        assertEquals("req-7", response.id)
        val version = CoreContract.requireResult(response, CoreVersion.serializer())
        assertEquals(1, version.contract)
        assertEquals("0.1.0-demo", version.version)
    }

    @Test
    fun `demo core reports literature methods as unsupported instead of faking results`() {
        val repository = repository()
        val sources = coreFailure { repository.literatureSources() }
        assertEquals("unsupported", sources.code)
        assertTrue(sources.message.orEmpty().contains("DemoCore"))

        val search = coreFailure { repository.searchLiterature("urban heat", emptyList(), 10) }
        assertEquals("unsupported", search.code)
        assertEquals(true, search.message.orEmpty().contains("libsciark_jni.so"))
    }

    @Test
    fun `repository encodes literature search in the native envelope`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-lit","ok":true,"result":{"query":"heat","results":[],
                        "reports":[],"totalBeforeDedupe":0,"duplicatesRemoved":0}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-lit" },
        )

        val result = repository.searchLiterature("  heat  ", listOf("crossref"), 10)
        assertEquals(0, result.results.size)

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("req-lit", request.id)
        assertEquals("literature.search", request.method)
        assertEquals(
            "heat",
            (request.params["query"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            10,
            (request.params["limit"] as kotlinx.serialization.json.JsonPrimitive).content.toInt(),
        )
    }

    @Test
    fun `demo core reports papers list as unsupported`() {
        val failure = coreFailure { repository().listPapers("demo-urban-heat") }

        assertEquals("unsupported", failure.code)
        assertTrue(failure.message.orEmpty().contains("DemoCore"))
        assertTrue(failure.message.orEmpty().contains("文献库"))
    }

    @Test
    fun `repository encodes papers list and parses stored papers`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-lib","ok":true,"result":{"total":2,"papers":[{"id":"paper-1",
                        "title":"Urban heat","authors":["A. Researcher"],"year":2024,
                        "venue":"Journal of Urban Climate","doi":null,"abstract":"A.",
                        "source":"crossref","citationCount":3,"tags":["urban"],
                        "addedAt":"2026-01-02T03:04:05.000Z"}]}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-lib" },
        )

        val result = repository.listPapers("  p-1  ")
        assertEquals(2, result.total)
        val paper = result.papers.single()
        assertEquals("paper-1", paper.id)
        assertEquals("Urban heat", paper.title)
        assertEquals(2024L, paper.year)
        assertEquals("Journal of Urban Climate", paper.venue)
        assertEquals("crossref", paper.source)
        assertEquals(3L, paper.citationCount)
        assertEquals(listOf("urban"), paper.tags)

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("req-lib", request.id)
        assertEquals("papers.list", request.method)
        assertEquals(
            "p-1",
            (request.params["projectId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            50,
            (request.params["limit"] as kotlinx.serialization.json.JsonPrimitive).content.toInt(),
        )
        assertEquals(
            0,
            (request.params["offset"] as kotlinx.serialization.json.JsonPrimitive).content.toInt(),
        )
    }

    @Test
    fun `demo core reports drafts as unsupported`() {
        val listFailure = coreFailure { repository().listDrafts("demo-urban-heat") }
        val getFailure = coreFailure { repository().getDraft("demo-urban-heat") }
        val saveFailure = coreFailure {
            repository().saveDraft(
                "demo-urban-heat",
                DraftSaveRequest(title = "未命名文稿", sections = emptyList(), latexSource = ""),
            )
        }

        for (failure in listOf(listFailure, getFailure, saveFailure)) {
            assertEquals("unsupported", failure.code)
            assertTrue(failure.message.orEmpty().contains("DemoCore"))
            assertTrue(failure.message.orEmpty().contains("草稿"))
        }
    }

    @Test
    fun `repository encodes drafts list and parses summaries`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-drafts","ok":true,"result":{"drafts":[
                          {"id":"draft-2","title":"第二章","updatedAt":"2026-02-03T04:05:06Z",
                           "templateId":null,"wordCount":120,"sectionCount":2},
                          {"id":"draft-1","title":"第一章","wordCount":30,"sectionCount":1}]}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-drafts" },
        )

        val result = repository.listDrafts("  p-1  ")
        assertEquals(2, result.drafts.size)
        assertEquals("draft-2", result.drafts.first().id)
        assertEquals(120, result.drafts.first().wordCount)
        assertEquals(2, result.drafts.first().sectionCount)
        assertEquals("", result.drafts.last().updatedAt)

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("req-drafts", request.id)
        assertEquals("drafts.list", request.method)
        assertEquals(
            "p-1",
            (request.params["projectId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
    }

    @Test
    fun `repository encodes drafts get and parses document`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-draft","ok":true,"result":{"id":"draft-1","projectId":"p-1",
                         "title":"方法","sections":[{"key":"section-1","title":"第 1 节",
                         "content":"正文","wordCount":2}],"latexSource":"\\section{方法}",
                         "createdAt":"2026-02-01T00:00:00Z","updatedAt":"2026-02-03T04:05:06Z"}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-draft" },
        )

        val document = repository.getDraft(" p-1 ", " draft-1 ")
        assertEquals("draft-1", document.id)
        assertEquals("方法", document.title)
        assertEquals("正文", document.sections.single().content)
        assertEquals("\\section{方法}", document.latexSource)

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("drafts.get", request.method)
        assertEquals(
            "p-1",
            (request.params["projectId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            "draft-1",
            (request.params["draftId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
    }

    @Test
    fun `demo core reports latex typesetting as unsupported`() {
        val failure = coreFailure { repository().latexStatus() }
        assertEquals("unsupported", failure.code)
        assertTrue(failure.message.orEmpty().contains("DemoCore"))
        assertTrue(failure.message.orEmpty().contains("排版"))
    }

    @Test
    fun `repository encodes latex status and parses desktop only capability`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-latex","ok":true,"result":{"available":false,
                         "engine":"tectonic","binary":"","cacheDir":"",
                         "reason":"typesetting is desktop-only in M3.1"}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-latex" },
        )

        val status = repository.latexStatus()
        assertEquals(false, status.available)
        assertEquals("tectonic", status.engine)
        assertEquals("typesetting is desktop-only in M3.1", status.reason)

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("req-latex", request.id)
        assertEquals("latex.status", request.method)
        assertTrue(request.params.isEmpty())
    }

    @Test
    fun `repository saves draft preserving body and latex whitespace`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-save","ok":true,"result":{"id":"draft-1","projectId":"p-1",
                         "title":"研究问题","sections":[{"key":"section-1","title":"第 1 节",
                         "content":"  第一段\n\n第二段  ","wordCount":6}],
                         "latexSource":"\\section{研究问题}\n  正文",
                         "createdAt":"2026-02-01T00:00:00Z","updatedAt":"2026-02-03T04:05:06Z"}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-save" },
        )

        val saved = repository.saveDraft(
            " p-1 ",
            DraftSaveRequest(
                id = "draft-1",
                title = " 研究问题 ",
                sections = listOf(
                    DraftSection("section-1", "第 1 节", "  第一段\n\n第二段  ", wordCount = 99),
                ),
                latexSource = "\\section{研究问题}\n  正文",
            ),
        )
        assertEquals("draft-1", saved.id)
        assertEquals(6, saved.sections.single().wordCount)

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("drafts.save", request.method)
        assertEquals(
            "p-1",
            (request.params["projectId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        val draft = request.params["draft"] as kotlinx.serialization.json.JsonObject
        assertEquals("draft-1", (draft["id"] as kotlinx.serialization.json.JsonPrimitive).content)
        assertEquals("研究问题", (draft["title"] as kotlinx.serialization.json.JsonPrimitive).content)
        assertEquals(
            "\\section{研究问题}\n  正文",
            (draft["latexSource"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        val section = (draft["sections"] as kotlinx.serialization.json.JsonArray)
            .single() as kotlinx.serialization.json.JsonObject
        assertEquals(
            "  第一段\n\n第二段  ",
            (section["content"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            false,
            section.containsKey("wordCount"),
        )
    }

    @Test
    fun `demo core reports draft templates history and citations as unsupported`() {
        val templates = coreFailure { repository().draftTemplates() }
        assertEquals("unsupported", templates.code)
        assertTrue(templates.message.orEmpty().contains("DemoCore"))
        assertTrue(templates.message.orEmpty().contains("草稿"))

        val versions = coreFailure { repository().draftVersions("p-1", "d-1") }
        assertEquals("unsupported", versions.code)
        assertTrue(versions.message.orEmpty().contains("草稿"))

        val bibtex = coreFailure { repository().bibtex("p-1", listOf("paper-1")) }
        assertEquals("unsupported", bibtex.code)
        assertTrue(bibtex.message.orEmpty().contains("DemoCore"))
        assertTrue(bibtex.message.orEmpty().contains("引用"))
    }

    @Test
    fun `repository encodes draft templates and parses contract result`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-templates","ok":true,"result":{"templates":[
                          {"id":"article-en","name":"English article","description":"Single column",
                           "language":"en","latexSource":"\\documentclass{article}",
                           "sectionTitles":["Introduction","Methods"]},
                          {"id":"ctexart-zh","name":"中文论文","description":"中文单栏",
                           "language":"zh","latexSource":"\\documentclass{ctexart}",
                           "sectionTitles":[]}
                        ]}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-templates" },
        )

        val result = repository.draftTemplates()
        assertEquals(2, result.templates.size)
        assertEquals("article-en", result.templates[0].id)
        assertEquals(listOf("Introduction", "Methods"), result.templates[0].sectionTitles)
        assertEquals("zh", result.templates[1].language)

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("drafts.templates", request.method)
        assertTrue(request.params.isEmpty())
    }

    @Test
    fun `repository encodes draft history snapshot and restore`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    val parsed = CoreContract.json.decodeFromString(CoreRequest.serializer(), request)
                    return when (parsed.method) {
                        "drafts.versions" -> """
                            {"id":"req-versions","ok":true,"result":{"versions":[
                              {"id":"v-2","draftId":"d-1","label":"结构调整","title":"第一章",
                               "wordCount":120,"createdAt":"2026-02-03T04:05:06Z"}
                            ]}}
                        """.trimIndent()

                        "drafts.snapshot" -> """
                            {"id":"req-snapshot","ok":true,"result":{"version":
                              {"id":"v-3","draftId":"d-1","label":"恢复前自动快照","title":"第一章",
                               "wordCount":6,"createdAt":"2026-02-04T04:05:06Z"}}}
                        """.trimIndent()

                        else -> """
                            {"id":"req-restore","ok":true,"result":{"draft":
                              {"id":"d-1","projectId":"p-1","title":"第一章",
                               "sections":[{"key":"section-1","title":"第 1 节",
                               "content":"恢复后的正文","wordCount":5}],
                               "latexSource":"\\section{第 1 节}",
                               "createdAt":"2026-02-01T00:00:00Z",
                               "updatedAt":"2026-02-04T04:05:06Z"}}}
                        """.trimIndent()
                    }
                }
            },
            newRequestId = { "req-history" },
        )

        val versions = repository.draftVersions(" p-1 ", " d-1 ")
        assertEquals("结构调整", versions.versions.single().label)
        var request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("drafts.versions", request.method)
        assertEquals(
            "p-1",
            (request.params["projectId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            "d-1",
            (request.params["draftId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )

        val snapshot = repository.snapshotDraft("p-1", "d-1", "  恢复前自动快照  ")
        assertEquals("v-3", snapshot.version.id)
        request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("drafts.snapshot", request.method)
        assertEquals(
            "恢复前自动快照",
            (request.params["label"] as kotlinx.serialization.json.JsonPrimitive).content,
        )

        val restored = repository.restoreDraft("p-1", "d-1", " v-3 ")
        assertEquals("恢复后的正文", restored.draft.sections.single().content)
        request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("drafts.restore", request.method)
        assertEquals(
            "v-3",
            (request.params["versionId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
    }

    @Test
    fun `repository encodes bibtex and parses entries`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-bibtex","ok":true,"result":{
                         "entries":[
                           {"paperId":"paper-1","key":"lovelace2024a",
                            "bibtex":"@article{lovelace2024a, title={A Study}}"}
                         ],
                         "thebibliography":"\\begin{thebibliography}{200}\n\\bibitem{lovelace2024a} Ada.\n\\end{thebibliography}"}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-bibtex" },
        )

        val result = repository.bibtex(" p-1 ", listOf(" paper-1 ", "", "paper-1"))
        assertEquals(1, result.entries.size)
        assertEquals("lovelace2024a", result.entries.single().key)
        assertTrue(result.thebibliography.startsWith("\\begin{thebibliography}{200}"))

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("papers.bibtex", request.method)
        assertEquals(
            "p-1",
            (request.params["projectId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        val ids = (request.params["ids"] as kotlinx.serialization.json.JsonArray)
            .map { (it as kotlinx.serialization.json.JsonPrimitive).content }
        assertEquals(listOf("paper-1"), ids)
    }

    @Test
    fun `demo core reports PDF import and preview as unsupported`() {
        val imported = coreFailure { repository().importPdf("p-1", "/cache/a.pdf") }
        assertEquals("unsupported", imported.code)
        assertTrue(imported.message.orEmpty().contains("DemoCore"))
        assertTrue(imported.message.orEmpty().contains("PDF"))

        val pdf = coreFailure { repository().paperPdf("p-1", "paper-1") }
        assertEquals("unsupported", pdf.code)
        assertTrue(pdf.message.orEmpty().contains("PDF"))
    }

    @Test
    fun `repository encodes PDF import and preview requests`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    val parsed = CoreContract.json.decodeFromString(CoreRequest.serializer(), request)
                    return when (parsed.method) {
                        "papers.importPdf" -> """
                            {"id":"req-import-pdf","ok":true,"result":{
                             "paperId":"paper-9","title":"城市热岛 PDF","hasPdf":true,
                             "pdfSize":2048,"duplicate":false}}
                        """.trimIndent()

                        "papers.pdf" -> """
                            {"id":"req-paper-pdf","ok":true,"result":{
                             "path":"/data/user/0/com.sciark.android/files/core/attachments/p9.pdf",
                             "size":2048,"fileName":"p9.pdf"}}
                        """.trimIndent()

                        else -> error("unexpected method ${parsed.method}")
                    }
                }
            },
            newRequestId = { "req-pdf" },
        )

        val imported = repository.importPdf(" p-1 ", " /cache/a.pdf ", "  城市热岛 PDF  ")
        assertEquals("paper-9", imported.paperId)
        assertTrue(imported.hasPdf)
        assertEquals(2048L, imported.pdfSize)
        assertFalse(imported.duplicate)

        var request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("papers.importPdf", request.method)
        assertEquals(
            "p-1",
            (request.params["projectId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            "/cache/a.pdf",
            (request.params["sourcePath"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            "城市热岛 PDF",
            (request.params["title"] as kotlinx.serialization.json.JsonPrimitive).content,
        )

        val pdf = repository.paperPdf(" p-1 ", " paper-9 ")
        assertTrue(pdf.path.endsWith("attachments/p9.pdf"))
        assertEquals(2048L, pdf.size)
        assertEquals("p9.pdf", pdf.fileName)

        request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("papers.pdf", request.method)
        assertEquals(
            "paper-9",
            (request.params["paperId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
    }

    @Test
    fun `demo core reports RIS import as unsupported`() {
        val failure = coreFailure {
            repository().importRis("demo-urban-heat", "TY  - JOUR\nTI  - 城市热岛\nER  - \n")
        }
        assertEquals("unsupported", failure.code)
        assertTrue(failure.message.orEmpty().contains("DemoCore"))
        assertTrue(failure.message.orEmpty().contains("RIS"))
    }

    @Test
    fun `repository encodes RIS import without rewriting the record text`() {
        val captured = java.util.concurrent.atomic.AtomicReference<String>()
        val repository = ProjectRepository(
            core = object : SciArkCoreClient {
                override fun invoke(request: String): String {
                    captured.set(request)
                    return """
                        {"id":"req-ris","ok":true,"result":{"imported":2,"duplicates":1}}
                    """.trimIndent()
                }
            },
            newRequestId = { "req-ris" },
        )
        val ris = "TY  - JOUR\nTI  - 城市热岛与通风廊道\nAU  - 陈一\nER  - \n\n" +
            "TY  - JOUR\nTI  - Urban heat\nER  - \n"

        val result = repository.importRis("  demo-urban-heat  ", ris)
        assertEquals(2, result.imported)
        assertEquals(1, result.duplicates)

        val request = CoreContract.json.decodeFromString(CoreRequest.serializer(), captured.get())
        assertEquals("papers.importRis", request.method)
        assertEquals(
            "demo-urban-heat",
            (request.params["projectId"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            ris,
            (request.params["ris"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        assertEquals(
            "campus",
            (request.params["source"] as kotlinx.serialization.json.JsonPrimitive).content,
        )
        val tags = (request.params["tags"] as kotlinx.serialization.json.JsonArray)
            .map { (it as kotlinx.serialization.json.JsonPrimitive).content }
        assertEquals(listOf("Campus"), tags)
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
