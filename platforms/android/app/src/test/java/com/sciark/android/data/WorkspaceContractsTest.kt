package com.sciark.android.data

import com.sciark.android.ui.companion.DeskEditState
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.jsonArray
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class WorkspaceContractsTest {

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

    private fun repositoryReturning(resultJson: String, method: String): Pair<ProjectRepository, RecordingCore> {
        val core = RecordingCore { request -> ok(request.id, resultJson) }
        return ProjectRepository(core = core, newRequestId = { "req-test" }) to core
    }

    @Test
    fun `document envelope decodes flattened draft plus revision metadata`() {
        val json = """
            {"id":"d1","projectId":"p1","title":"论文","sections":[
              {"key":"section-1","title":"引言","content":"正文","wordCount":2}
            ],"latexSource":"","templateId":null,"createdAt":"t0","updatedAt":"t1",
             "revision":3,"headRevisionId":"rev3","mode":"structured","future":true}
        """.trimIndent()
        val env = CoreContract.json.decodeFromString(DocumentEnvelope.serializer(), json)
        assertEquals("d1", env.id)
        assertEquals(3, env.revision)
        assertEquals("rev3", env.headRevisionId)
        assertEquals("structured", env.mode)
        assertEquals(1, env.sections.size)
        assertEquals("正文", env.sections[0].content)
        assertEquals(2, env.sections[0].wordCount)
        assertEquals("d1", env.toDraftDocument().id)
    }

    @Test
    fun `search evidence claims and profiles decode core camelCase payloads`() {
        val search = CoreContract.json.decodeFromString(
            SearchResult.serializer(),
            """{"hits":[{"passageId":"pass-1","paperId":"paper-1","sourceType":"fulltext",
                "sourceId":"src","ordinal":2,"locator":{"page":4},"text":"关键段落","textHash":"h",
                "matchedBy":["lexical","vector"],"scores":{"lexical":1.5,"vector":0.7,"fused":0.03}}],
                "totalPassages":12,"lexicalCandidates":3,"vectorCandidates":0,"fusion":"rrf"}""",
        )
        assertEquals(12, search.totalPassages)
        val hit = search.hits.single()
        assertEquals("pass-1", hit.passageId)
        assertEquals(2L, hit.ordinal)
        assertEquals(listOf("lexical", "vector"), hit.matchedBy)
        assertEquals(0.03, hit.scores.fused, 0.00001)
        assertTrue(hit.locator.toString().contains("page"))

        val evidence = CoreContract.json.decodeFromString(
            EvidenceListResult.serializer(),
            """{"cards":[{"id":"e1","projectId":"p1","paperId":"paper-1","passageId":"pass-1",
                "quote":"关键段落","quoteHash":"qh","note":"备注","tags":["方法","样本"],
                "status":"stale","sourceType":"fulltext","sourceId":"src","locator":{"page":4},
                "createdAt":"t0","updatedAt":"t1"}]}""",
        )
        val card = evidence.cards.single()
        assertEquals("stale", card.status)
        assertEquals(listOf("方法", "样本"), card.tags)
        assertEquals("备注", card.note)

        val claims = CoreContract.json.decodeFromString(
            ClaimsListResult.serializer(),
            """{"claims":[{"id":"c1","projectId":"p1","draftId":"d1","sectionKey":"section-1",
                "blockIndex":0,"claimText":"主张","claimHash":"ch","passageId":"pass-1",
                "evidenceCardId":"e1","relation":"support","score":0.8,"modelId":"m",
                "status":"proposed","createdAt":"t0","updatedAt":"t0"}]}""",
        )
        val claim = claims.claims.single()
        assertEquals("support", claim.relation)
        assertEquals("e1", claim.evidenceCardId)
        assertEquals("proposed", claim.status)

        val profiles = CoreContract.json.decodeFromString(
            ProfilesResult.serializer(),
            """{"profiles":[{"id":"chat-1","label":"DeepSeek","kind":"chat","transport":"openai",
                "baseUrl":"https://api.deepseek.com/v1","model":"deepseek-chat","enabled":true}]}""",
        )
        assertEquals("chat-1", profiles.profiles.single().id)
        assertEquals(true, profiles.profiles.single().enabled)
    }

    @Test
    fun `repository methods send exact core 0-22 rpc names and params`() {
        val updateRepo = repositoryReturning(
            """{"id":"p1","title":"新标题","field":"领域","question":"问题","summary":"摘要","researchType":"review","stage":"writing","updatedAt":"t2"}""",
            "projects.update",
        )
        val updated = updateRepo.first.updateProject(
            projectId = "p1", title = "新标题", question = "问题", stage = "writing",
        )
        assertEquals("projects.update", updateRepo.second.requests.single().method)
        val up = updateRepo.second.requests.single().params
        assertEquals("p1", up["projectId"]!!.jsonPrimitive.content)
        assertEquals("新标题", up["title"]!!.jsonPrimitive.content)
        assertEquals("writing", up["stage"]!!.jsonPrimitive.content)
        assertFalse("null optional fields must be omitted", up.containsKey("summary"))
        assertEquals("writing", updated.stage)

        val applyRepo = repositoryReturning(
            """{"id":"d1","projectId":"p1","title":"论文","sections":[],"latexSource":"","createdAt":"t0","updatedAt":"t1","revision":1,"headRevisionId":"r1","mode":"structured"}""",
            "document.apply",
        )
        val applied = applyRepo.first.documentApply(
            DocumentApplyParams(
                projectId = "p1",
                title = "论文",
                sections = listOf(DraftSection("section-1", "引言", "正文", null)),
                latexSource = "",
                baseRevision = 0,
                kind = "auto",
                label = "Android 成稿自动保存",
            ),
        )
        assertEquals("document.apply", applyRepo.second.requests.single().method)
        val ap = applyRepo.second.requests.single().params
        assertEquals(0, ap["baseRevision"]!!.jsonPrimitive.content.toInt())
        assertFalse("new document omits draftId", ap.containsKey("draftId"))
        assertTrue(ap.containsKey("sections"))
        assertEquals("section-1", ap["sections"]!!.jsonArray[0].jsonObject["key"]!!.jsonPrimitive.content)
        assertEquals(1, applied.revision)

        val patchRepo = repositoryReturning(
            """{"id":"d1","projectId":"p1","title":"论文","sections":[{"key":"section-1","title":"引言","content":"新正文","wordCount":3}],"latexSource":"","createdAt":"t0","updatedAt":"t2","revision":2,"headRevisionId":"r2","mode":"structured"}""",
            "document.patchSection",
        )
        val patched = patchRepo.first.documentPatchSection(
            DocumentPatchSectionParams("p1", "d1", "section-1", 1, null, "新正文", "auto", "自动保存"),
        )
        assertEquals("document.patchSection", patchRepo.second.requests.single().method)
        val pp = patchRepo.second.requests.single().params
        assertEquals("section-1", pp["sectionKey"]!!.jsonPrimitive.content)
        assertEquals(1, pp["baseRevision"]!!.jsonPrimitive.content.toInt())
        assertEquals("新正文", pp["content"]!!.jsonPrimitive.content)
        assertFalse("unchanged section title is omitted", pp.containsKey("title"))
        assertEquals(2, patched.revision)

        val historyRepo = repositoryReturning(
            """{"revisions":[{"id":"r2","projectId":"p1","draftId":"d1","revision":2,"parentId":"r1","kind":"auto","label":"自动保存","contentHash":"hash","createdAt":"t2"}],"revision":2,"headRevisionId":"r2"}""",
            "document.history",
        )
        val history = historyRepo.first.documentHistory("p1", "d1", 20)
        assertEquals("document.history", historyRepo.second.requests.single().method)
        assertEquals("r2", history.headRevisionId)
        assertEquals(2, history.revisions.single().revision)

        val restoreRepo = repositoryReturning(
            """{"id":"d1","projectId":"p1","title":"旧版","sections":[],"latexSource":"","createdAt":"t0","updatedAt":"t3","revision":3,"headRevisionId":"r3","mode":"structured"}""",
            "document.restore",
        )
        val restored = restoreRepo.first.documentRestore(DocumentRestoreParams("p1", "d1", "r1", 2, "恢复修订"))
        assertEquals("document.restore", restoreRepo.second.requests.single().method)
        assertEquals("r1", restoreRepo.second.requests.single().params["revisionId"]!!.jsonPrimitive.content)
        assertEquals(3, restored.revision)
    }

    @Test
    fun `repository search evidence claims and profile roundtrips`() {
        val (repo, core) = repositoryReturning(
            """{"hits":[{"passageId":"ps1","paperId":"paper-1","sourceType":"fulltext","sourceId":"s1",
                "ordinal":0,"text":"原文","textHash":"h","matchedBy":["lexical"],"scores":{"lexical":1.0,"vector":0.0,"fused":0.02}}],
                "totalPassages":4,"lexicalCandidates":1,"vectorCandidates":0,"fusion":"rrf"}""",
            "search.query",
        )
        val result = repo.searchQuery("p1", "关键词", limit = 5)
        assertEquals("search.query", core.requests.last().method)
        assertEquals("关键词", core.requests.last().params["query"]!!.jsonPrimitive.content)
        assertEquals(4, result.totalPassages)

        val evidenceRepo = repositoryReturning(
            """{"id":"e1","projectId":"p1","paperId":"paper-1","passageId":"ps1","quote":"原文","quoteHash":"q","note":"n","tags":["t"],"status":"active","createdAt":"t0","updatedAt":"t0"}""",
            "evidence.create",
        ).first
        val card = evidenceRepo.evidenceCreate(CreateEvidenceParams("p1", "ps1", "原文", "n", listOf("t")))
        assertEquals("e1", card.id)

        val claimRepo = repositoryReturning(
            """{"id":"c1","projectId":"p1","draftId":"d1","sectionKey":"section-1","blockIndex":0,"claimText":"主张","claimHash":"h","passageId":"ps1","relation":"support","score":0.0,"modelId":"","status":"proposed","createdAt":"t0","updatedAt":"t0"}""",
            "claims.decide",
        ).first
        val claim = claimRepo.claimsDecide("p1", "c1", "accept")
        assertEquals("proposed", claim.status)

        val (profileRepo, profileCore) = repositoryReturning(
            """{"profile":{"id":"m1","label":"Chat","kind":"chat","transport":"openai","baseUrl":"https://api.example.com/v1","model":"chat-model","enabled":true}}""",
            "models.profiles.save",
        )
        val profile = profileRepo.modelsProfileSave(
            SaveProfileParams(label = "Chat", kind = "chat", transport = "openai", baseUrl = "https://api.example.com/v1", model = "chat-model"),
        )
        assertEquals("models.profiles.save", profileCore.requests.single().method)
        assertEquals("https://api.example.com/v1", profileCore.requests.single().params["baseUrl"]!!.jsonPrimitive.content)
        assertEquals("m1", profile.id)
        assertFalse("keys are never part of profile params", profileCore.requests.single().params.keys.any { it.contains("key", ignoreCase = true) })
    }

    @Test
    fun `repository maps core conflict to CoreException with revision data`() {
        val core = RecordingCore { request ->
            """{"id":"${request.id}","ok":false,"error":{"code":"conflict","message":"document revision conflict","data":{"currentRevision":7,"headRevisionId":"r7"}}}"""
        }
        val repo = ProjectRepository(core = core, newRequestId = { "req-conflict" })
        try {
            repo.documentPatchSection(DocumentPatchSectionParams("p1", "d1", "section-1", 3, null, "text"))
            fail("expected CoreException")
        } catch (e: CoreException) {
            assertEquals("conflict", e.code)
            assertEquals(7, e.data!!["currentRevision"]!!.jsonPrimitive.content.toInt())
        }
    }

    @Test
    fun `evidence update delete and revalidate use expected rpc names`() {
        val core = RecordingCore { request ->
            when (request.method) {
                "evidence.update" -> ok(request.id, """{"id":"e1","projectId":"p1","paperId":"","passageId":"ps1","quote":"q","quoteHash":"h","note":"new","tags":["a"],"status":"active"}""")
                "evidence.delete" -> ok(request.id, """{"deleted":true}""")
                "evidence.revalidate" -> ok(request.id, """{"id":"e1","projectId":"p1","paperId":"","passageId":"ps1","quote":"q","quoteHash":"h","note":"new","tags":["a"],"status":"stale"}""")
                else -> error("unexpected ${request.method}")
            }
        }
        val repo = ProjectRepository(core = core, newRequestId = { "id" })
        val updated = repo.evidenceUpdate(UpdateEvidenceParams("p1", "e1", "new", listOf("a")))
        assertEquals("new", updated.note)
        assertTrue(repo.evidenceDelete("p1", "e1").deleted)
        assertEquals("stale", repo.evidenceRevalidate("p1", "e1").status)
        assertEquals(listOf("evidence.update", "evidence.delete", "evidence.revalidate"), core.requests.map { it.method })
        assertEquals("e1", core.requests[1].params["id"]!!.jsonPrimitive.content)
    }

    @Test
    fun `remaining companion rpcs use documented names and decode results`() {
        val claim = """{"id":"c1","projectId":"p1","draftId":"d1","sectionKey":"section-1","blockIndex":1,"claimText":"主张","claimHash":"h","passageId":"ps1","relation":"support","score":0.4,"modelId":"","status":"proposed","createdAt":"t0","updatedAt":"t0"}"""
        val core = RecordingCore { request ->
            when (request.method) {
                "document.get" -> ok(request.id, """{"id":"d1","projectId":"p1","title":"论文","sections":[],"latexSource":"","createdAt":"t0","updatedAt":"t1","revision":2,"headRevisionId":"r2","mode":"structured"}""")
                "claims.create" -> ok(request.id, claim)
                "claims.list" -> ok(request.id, """{"claims":[$claim]}""")
                "models.profiles.get" -> ok(request.id, """{"profiles":[{"id":"m1","label":"Chat","kind":"chat","transport":"openai","baseUrl":"https://api.example.com/v1","model":"m","enabled":true}]}""")
                "models.profiles.delete" -> ok(request.id, """{"deleted":true}""")
                "index.status" -> ok(request.id, """{"passages":2,"vectors":0,"models":[]}""")
                "index.sync" -> ok(request.id, """{"sources":1,"passages":2,"created":2,"updated":0,"deleted":0}""")
                "index.pending" -> ok(request.id, """{"modelId":"embed","pending":[{"passageId":"ps1","text":"t","textHash":"h","paperId":"paper-1","sourceType":"fulltext","sourceId":"s1","locator":{"page":1}}]}""")
                "index.putVectors" -> ok(request.id, """{"modelId":"embed","written":1}""")
                "editor.decide" -> ok(request.id, """{"suggestion":{"id":"sug1","projectId":"p1","draftId":"d1","sectionKey":"section-1","blockIndex":0,"baseHash":"h","originalText":"旧","proposedText":"新","rationale":"r","source":"rule","status":"accepted","createdAt":"t0","updatedAt":"t1","decidedAt":"t1"},"applied":true,"draft":{"id":"d1","projectId":"p1","title":"论文","sections":[],"latexSource":"","createdAt":"t0","updatedAt":"t1"}}""")
                else -> error("unexpected ${request.method}")
            }
        }
        val repo = ProjectRepository(core = core, newRequestId = { "req" })
        assertEquals(2, repo.documentGet("p1").revision)
        assertEquals("c1", repo.claimsCreate(CreateClaimParams("p1", "d1", "section-1", 1, "主张", "ps1", relation = "support")).id)
        assertTrue(repo.claimsList(ListClaimsParams("p1", "d1")).claims.isNotEmpty())
        assertEquals("m1", repo.modelsProfilesGet().profiles.single().id)
        assertTrue(repo.modelsProfileDelete("m1").deleted)
        assertEquals(2, repo.indexStatus("p1").passages)
        assertEquals(2, repo.indexSync("p1").created)
        assertEquals("embed", repo.indexPending("p1", "embed").modelId)
        assertEquals(1, repo.indexPutVectors(PutVectorsParams("p1", "embed", listOf(VectorItem("ps1", "h", listOf(0.1f))))).written)
        val decided = repo.editorDecide("p1", "d1", "sug1", "accept")
        assertTrue(decided.applied)
        assertEquals("d1", decided.draft!!.id)
        val methods = core.requests.map { it.method }
        assertEquals(
            listOf(
                "document.get", "claims.create", "claims.list", "models.profiles.get",
                "models.profiles.delete", "index.status", "index.sync", "index.pending",
                "index.putVectors", "editor.decide",
            ),
            methods,
        )
        val createParams = core.requests[1].params
        assertEquals("support", createParams["relation"]!!.jsonPrimitive.content)
        assertEquals("1", createParams["blockIndex"]!!.jsonPrimitive.content)
        assertEquals("accept", core.requests.last().params["decision"]!!.jsonPrimitive.content)
    }

    @Test
    fun `updateProject sends workspaceDir only when provided and parses it back`() {
        val (repo, core) = repositoryReturning(
            """{"id":"p1","title":"新标题","field":"领域","question":"问题","summary":"摘要","researchType":"review","stage":"writing","workspaceDir":"/storage/emulated/0/SciArkProjects/p1","updatedAt":"t2"}""",
            "projects.update",
        )
        val updated = repo.updateProject(
            projectId = "p1",
            title = "新标题",
            workspaceDir = "/storage/emulated/0/SciArkProjects/p1",
        )
        assertEquals("projects.update", core.requests.single().method)
        val params = core.requests.single().params
        assertEquals("p1", params["projectId"]!!.jsonPrimitive.content)
        assertEquals(
            "/storage/emulated/0/SciArkProjects/p1",
            params["workspaceDir"]!!.jsonPrimitive.content,
        )
        assertFalse("unspecified optional fields stay omitted", params.containsKey("summary"))
        assertEquals("/storage/emulated/0/SciArkProjects/p1", updated.workspaceDir)

        val (defaultRepo, defaultCore) = repositoryReturning(
            """{"id":"p1","title":"新标题","field":"领域","question":"问题","summary":"摘要","researchType":"review","stage":"writing","workspaceDir":"/data/projects/p1","updatedAt":"t2"}""",
            "projects.update",
        )
        defaultRepo.updateProject(projectId = "p1", title = "新标题")
        assertFalse(
            "null workspaceDir must be omitted",
            defaultCore.requests.single().params.containsKey("workspaceDir"),
        )
    }

    @Test
    fun `updateProject sends empty workspaceDir to clear back to the default folder`() {
        val (repo, core) = repositoryReturning(
            """{"id":"p1","title":"新标题","field":"领域","question":"问题","summary":"摘要","researchType":"review","stage":"writing","workspaceDir":"/data/projects/p1","updatedAt":"t2"}""",
            "projects.update",
        )
        repo.updateProject(projectId = "p1", workspaceDir = "")
        val params = core.requests.single().params
        assertTrue(params.containsKey("workspaceDir"))
        assertEquals("", params["workspaceDir"]!!.jsonPrimitive.content)
    }

    @Test
    fun `updateProjectParams encodes workspaceDir and omits null`() {
        val withDir = CoreContract.updateProjectParams(
            projectId = " p1 ",
            workspaceDir = "/tmp/proj",
        )
        assertEquals("p1", withDir["projectId"]!!.jsonPrimitive.content)
        assertEquals("/tmp/proj", withDir["workspaceDir"]!!.jsonPrimitive.content)

        val without = CoreContract.updateProjectParams(projectId = "p1")
        assertFalse(without.containsKey("workspaceDir"))

        val cleared = CoreContract.updateProjectParams(projectId = "p1", workspaceDir = "")
        assertEquals("", cleared["workspaceDir"]!!.jsonPrimitive.content)
    }

    @Test
    fun `desk edit state copies resolved workspaceDir from project`() {
        val project = ProjectSummary(
            id = "p1",
            title = "城市热岛",
            workspaceDir = "/storage/emulated/0/SciArkProjects/p1",
        )
        val desk = DeskEditState.from(project)
        assertEquals("/storage/emulated/0/SciArkProjects/p1", desk.workspaceDir)
        assertEquals("城市热岛", desk.title)

        val legacy = DeskEditState.from(ProjectSummary(id = "p2", title = "旧内核"))
        assertEquals("", legacy.workspaceDir)
    }
}
