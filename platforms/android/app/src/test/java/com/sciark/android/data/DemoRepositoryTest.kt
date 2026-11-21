package com.sciark.android.data

import java.time.Instant
import org.junit.Assert.assertEquals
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
}

private fun coreFailure(block: () -> Unit): CoreException {
    try {
        block()
    } catch (e: CoreException) {
        return e
    }
    throw AssertionError("期望抛出 CoreException")
}
