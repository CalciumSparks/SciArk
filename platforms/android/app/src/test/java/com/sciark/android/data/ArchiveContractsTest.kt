package com.sciark.android.data

import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ArchiveContractsTest {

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

    private fun json(text: String): kotlinx.serialization.json.JsonElement =
        CoreContract.json.parseToJsonElement(text)

    // ── DTO decoding ────────────────────────────────────────────────────────────────

    @Test
    fun `evidence card additive fields decode and default empty for old payloads`() {
        val rich = CoreContract.json.decodeFromString(
            EvidenceCardDto.serializer(),
            """{"id":"e1","projectId":"p1","paperId":"paper-1","passageId":"pass-1","quote":"关键摘录",
                "quoteHash":"qh","note":"备注","tags":["方法"],"status":"active","sourceType":"fulltext",
                "sourceId":"src","locator":{"page":3},"createdAt":"t0","updatedAt":"t1",
                "paperTitle":"注意力机制研究","paperAuthors":["张三","李四"],"paperYear":2024,
                "citationKey":"zhang2024attention","page":3,"linkedNoteIds":["n1","n2"],"futureField":42}""",
        )
        assertEquals("注意力机制研究", rich.paperTitle)
        assertEquals(listOf("张三", "李四"), rich.paperAuthors)
        assertEquals(2024, rich.paperYear)
        assertEquals("zhang2024attention", rich.citationKey)
        assertEquals(3, rich.page)
        assertEquals(listOf("n1", "n2"), rich.linkedNoteIds)

        val old = CoreContract.json.decodeFromString(
            EvidenceCardDto.serializer(),
            """{"id":"e0","quote":"旧摘录","status":"stale"}""",
        )
        assertEquals("", old.paperTitle)
        assertEquals(emptyList<String>(), old.paperAuthors)
        assertNull(old.paperYear)
        assertEquals("", old.citationKey)
        assertNull(old.page)
        assertEquals(emptyList<String>(), old.linkedNoteIds)
        assertNull(old.sourceType)
    }

    @Test
    fun `evidence summary revalidateAll and diff decode fixtures`() {
        val summary = CoreContract.json.decodeFromString(
            EvidenceSummaryDto.serializer(),
            """{"schema":"sciark-evidence@1","total":5,"active":3,"stale":2,
                "byStatus":[{"status":"active","count":3},{"status":"stale","count":2}],
                "bySourceType":[{"sourceType":"fulltext","count":4},{"sourceType":"abstract","count":1}],
                "byPaper":[{"paperId":"p1","paperTitle":"论文 A","total":3,"active":2,"stale":1}],
                "extra":true}""",
        )
        assertEquals("sciark-evidence@1", summary.schema)
        assertEquals(5, summary.total)
        assertEquals(3, summary.active)
        assertEquals(2, summary.stale)
        assertEquals(2, summary.byStatus.size)
        assertEquals("active", summary.byStatus[0].status)
        assertEquals(3, summary.byStatus[0].count)
        assertEquals("fulltext", summary.bySourceType[0].sourceType)
        assertEquals("论文 A", summary.byPaper.single().paperTitle)
        assertEquals(1, summary.byPaper.single().stale)

        val revalidate = CoreContract.json.decodeFromString(
            EvidenceRevalidateAllResult.serializer(),
            """{"revalidated":2,"active":1,"stale":1,"items":[
                {"id":"e1","paperId":"p1","beforeStatus":"active","afterStatus":"active","reason":"exact_match"},
                {"id":"e2","paperId":"p2","beforeStatus":"active","afterStatus":"stale","reason":"quote_changed"}]}""",
        )
        assertEquals(2, revalidate.revalidated)
        assertEquals(1, revalidate.active)
        assertEquals(1, revalidate.stale)
        assertEquals(2, revalidate.items.size)
        assertEquals("quote_changed", revalidate.items[1].reason)
        assertEquals("stale", revalidate.items[1].afterStatus)

        val diff = CoreContract.json.decodeFromString(
            EvidenceDiffResult.serializer(),
            """{"card":{"id":"e2","projectId":"p1","paperId":"p2","passageId":"pass-2","quote":"旧摘录","status":"stale",
                    "paperTitle":"论文 B","citationKey":"li2023","page":7,"linkedNoteIds":["n9"]},
                "explanation":{"status":"stale","reason":"quote_changed","quoteFound":false,"passageExists":true,
                    "beforeQuoteHash":"aaa","currentPassageHash":"bbb","currentSnippet":"新段落文本",
                    "message":"摘录不再精确匹配"},"unknown":1}""",
        )
        assertEquals("e2", diff.card.id)
        assertEquals("论文 B", diff.card.paperTitle)
        assertEquals(listOf("n9"), diff.card.linkedNoteIds)
        assertEquals("stale", diff.explanation.status)
        assertEquals("quote_changed", diff.explanation.reason)
        assertFalse(diff.explanation.quoteFound)
        assertTrue(diff.explanation.passageExists)
        assertEquals("aaa", diff.explanation.beforeQuoteHash)
        assertEquals("bbb", diff.explanation.currentPassageHash)
        assertEquals("新段落文本", diff.explanation.currentSnippet)
    }

    @Test
    fun `materials capabilities material and snapshot diff decode fixtures`() {
        val caps = CoreContract.json.decodeFromString(
            MaterialCapabilities.serializer(),
            """{"schema":"sciark-materials@1","parserVersion":"0.25.0",
                "formats":[{"id":"pdf","label":"PDF","input":"file","extractsText":true},
                           {"id":"docx","label":"DOCX","input":"file","extractsText":true}],
                "ocr":{"available":false,"note":"Android 不含 OCR 引擎"},
                "limits":{"maxBytes":52428800,"maxTextChars":2000000},"passageChars":800}""",
        )
        assertEquals("sciark-materials@1", caps.schema)
        assertEquals("0.25.0", caps.parserVersion)
        assertEquals(2, caps.formats.size)
        assertEquals("pdf", caps.formats[0].id)
        assertTrue(caps.formats[0].extractsText)
        assertFalse(caps.ocr.available)
        assertEquals("Android 不含 OCR 引擎", caps.ocr.note)
        assertEquals(52428800L, caps.limits.maxBytes)
        assertEquals(2000000L, caps.limits.maxTextChars)
        assertEquals(800, caps.passageChars)

        val materialJson = """{"id":"m1","projectId":"p1","paperId":"paper-1","kind":"pdf","fileName":"paper.pdf",
            "mime":"application/pdf","source":"upload","storedPath":"attachments/paper.pdf","sha256":"abcdef0123456789",
            "bytes":123456,"parserVersion":"0.25.0","status":"parsed","errorCode":"","errorMessage":"",
            "pageCount":12,"charCount":34000,"ingestedAt":"2026-12-20T00:00:00Z","updatedAt":"2026-12-20T00:00:01Z","future":true}"""
        val material = CoreContract.json.decodeFromString(MaterialDto.serializer(), materialJson)
        assertEquals("m1", material.id)
        assertEquals("pdf", material.kind)
        assertEquals("paper.pdf", material.fileName)
        assertEquals(123456L, material.bytes)
        assertEquals(12L, material.pageCount)
        assertEquals(34000L, material.charCount)
        assertEquals("parsed", material.status)

        val imported = CoreContract.json.decodeFromString(
            MaterialImportResult.serializer(),
            """{"material":$materialJson,"text":{"chars":34000,"preview":"摘要预览"},
                "snapshot":{"id":"s1","projectId":"p1","materialId":"m1","capturedAt":"2026-12-20T00:00:01Z",
                    "source":"import","sha256":"abcdef0123456789","parserVersion":"0.25.0",
                    "contentHash":"ch1","passageCount":42},
                "passageCount":42,"paperId":"paper-1","imported":1,"duplicates":0,"createdPaper":true}""",
        )
        assertEquals("m1", imported.material.id)
        assertEquals(34000, imported.text.chars)
        assertEquals("摘要预览", imported.text.preview)
        assertEquals("s1", imported.snapshot.id)
        assertEquals("ch1", imported.snapshot.contentHash)
        assertEquals(42, imported.snapshot.passageCount)
        assertEquals(42, imported.passageCount)
        assertEquals(1, imported.imported)
        assertEquals(0, imported.duplicates)
        assertEquals(true, imported.createdPaper)

        val list = CoreContract.json.decodeFromString(
            MaterialListResult.serializer(),
            """{"materials":[$materialJson]}""",
        )
        assertEquals(1, list.materials.size)
        val read = CoreContract.json.decodeFromString(
            MaterialReadResult.serializer(),
            """{"material":$materialJson,"text":"完整正文"}""",
        )
        assertEquals("完整正文", read.text)

        val snapshots = CoreContract.json.decodeFromString(
            MaterialSnapshotsResult.serializer(),
            """{"snapshots":[{"id":"s2","materialId":"m1","capturedAt":"2026-12-21T00:00:00Z","passageCount":43},
                {"id":"s1","materialId":"m1","capturedAt":"2026-12-20T00:00:00Z","passageCount":42}]}""",
        )
        assertEquals(listOf("s2", "s1"), snapshots.snapshots.map { it.id })

        val diff = CoreContract.json.decodeFromString(
            MaterialDiffResult.serializer(),
            """{"materialId":"m1",
                "from":{"id":"s1","materialId":"m1","capturedAt":"2026-12-20T00:00:00Z","contentHash":"ch1","passageCount":42},
                "to":{"id":"s2","materialId":"m1","capturedAt":"2026-12-21T00:00:00Z","contentHash":"ch2","passageCount":43},
                "added":[{"ordinal":43,"textHash":"t43","snippet":"新增段落"}],
                "modified":[{"ordinal":2,"beforeHash":"b2","afterHash":"a2","snippet":"修改段落"}],
                "removed":[{"ordinal":5,"textHash":"t5","snippet":"移除段落"}],
                "unchanged":40,"summary":"新增 1 · 修改 1 · 移除 1"}""",
        )
        assertEquals("m1", diff.materialId)
        assertEquals("s1", diff.from?.id)
        assertEquals("s2", diff.to.id)
        assertEquals(43, diff.added.single().ordinal)
        assertEquals("b2", diff.modified.single().beforeHash)
        assertEquals("a2", diff.modified.single().afterHash)
        assertEquals("t5", diff.removed.single().textHash)
        assertEquals(40, diff.unchanged)
        assertEquals("新增 1 · 修改 1 · 移除 1", diff.summary)

        val emptyDiff = CoreContract.json.decodeFromString(
            MaterialDiffResult.serializer(),
            """{"materialId":"m1","to":{"id":"s1"},"unchanged":10,"summary":"无变化"}""",
        )
        assertNull(emptyDiff.from)
        assertTrue(emptyDiff.added.isEmpty())
    }

    @Test
    fun `notes folders and links decode fixtures`() {
        val notes = CoreContract.json.decodeFromString(
            NoteListResult.serializer(),
            """{"notes":[{"id":"n1","projectId":"p1","kind":"note","title":"阅读笔记","body":"正文",
                "folder":"第三章","paperId":"paper-1","evidenceCardId":"e1","fileName":"screen.png",
                "storedPath":"notes/screen.png","sha256":"deadbeefcafebabe","bytes":2048,"mime":"image/png",
                "tags":["方法","样本"],"links":[{"targetType":"evidence","targetId":"e1"},{"targetType":"paper","targetId":"paper-1"}],
                "createdAt":"t0","updatedAt":"t1","unknown":9},
                {"id":"n2","kind":"screenshot","title":"截图","links":[]}]}""",
        )
        assertEquals(2, notes.notes.size)
        val first = notes.notes[0]
        assertEquals("note", first.kind)
        assertEquals("阅读笔记", first.title)
        assertEquals("第三章", first.folder)
        assertEquals("paper-1", first.paperId)
        assertEquals("screen.png", first.fileName)
        assertEquals(2048L, first.bytes)
        assertEquals(listOf("方法", "样本"), first.tags)
        assertEquals(2, first.links.size)
        assertEquals("evidence", first.links[0].targetType)
        assertEquals("e1", first.links[0].targetId)
        val second = notes.notes[1]
        assertEquals("screenshot", second.kind)
        assertEquals("", second.body)
        assertEquals("", second.folder)
        assertTrue(second.tags.isEmpty())

        val folders = CoreContract.json.decodeFromString(
            NoteFoldersResult.serializer(),
            """{"folders":[{"folder":"第三章","count":3,"kinds":[{"kind":"note","count":2},{"kind":"screenshot","count":1}]},
                {"folder":"","count":1,"kinds":[{"kind":"archive","count":1}]}],"total":4}""",
        )
        assertEquals(4, folders.total)
        assertEquals(2, folders.folders.size)
        assertEquals("第三章", folders.folders[0].folder)
        assertEquals(2, folders.folders[0].kinds.size)
        assertEquals("archive", folders.folders[1].kinds.single().kind)
        assertEquals("", folders.folders[1].folder)

        val note = CoreContract.json.decodeFromString(
            NoteResult.serializer(),
            """{"note":{"id":"n1","kind":"archive","title":"归档","links":[{"targetType":"material","targetId":"m1"}]}}""",
        )
        assertEquals("archive", note.note.kind)
        assertEquals("material", note.note.links.single().targetType)
    }

    @Test
    fun `glossary and explain history decode fixtures`() {
        val glossary = CoreContract.json.decodeFromString(
            GlossaryListResult.serializer(),
            """{"terms":[{"id":"g1","projectId":"p1","term":"注意力","definition":"加权求和",
                "aliases":["attention","自注意力"],"sourcePaperId":"paper-1","sourcePassageId":"pass-1",
                "createdAt":"t0","updatedAt":"t1","future":true}]}""",
        )
        val term = glossary.terms.single()
        assertEquals("g1", term.id)
        assertEquals("注意力", term.term)
        assertEquals("加权求和", term.definition)
        assertEquals(listOf("attention", "自注意力"), term.aliases)
        assertEquals("paper-1", term.sourcePaperId)
        assertEquals("pass-1", term.sourcePassageId)

        val added = CoreContract.json.decodeFromString(
            GlossaryTermResult.serializer(),
            """{"term":{"id":"g2","term":"梯度","definition":"变化最快的方向","aliases":[]}}""",
        )
        assertEquals("g2", added.term.id)
        assertEquals("变化最快的方向", added.term.definition)

        val history = CoreContract.json.decodeFromString(
            ExplainHistoryResult.serializer(),
            """{"entries":[{"id":"x1","projectId":"p1","paperId":"paper-1","passageId":"pass-1",
                "sourceType":"fulltext","sourceId":"src-1","sentence":"原句","kind":"term",
                "context":"上文","background":"背景","answer":"三档讲解","modelId":"deepseek-chat",
                "verified":true,"createdAt":"t0","extra":1}]}""",
        )
        val entry = history.entries.single()
        assertEquals("x1", entry.id)
        assertEquals("term", entry.kind)
        assertEquals("原句", entry.sentence)
        assertEquals("三档讲解", entry.answer)
        assertEquals("deepseek-chat", entry.modelId)
        assertTrue(entry.verified)
        assertEquals("p1", entry.projectId)

        val single = CoreContract.json.decodeFromString(
            ExplainEntryResult.serializer(),
            """{"entry":{"id":"x2","sentence":"另一句","answer":"回答","verified":false}}""",
        )
        assertEquals("x2", single.entry.id)
        assertFalse(single.entry.verified)
        assertEquals("sentence", single.entry.kind)
        assertEquals("", single.entry.paperId)
    }

    // ── Parameter builders ─────────────────────────────────────────────────────────

    @Test
    fun `material import params omit blank optionals and include supplied fields`() {
        val minimal = ArchiveParams.materialImportParams(
            projectId = " p1 ",
            format = "PDF",
            fileName = "  ",
            sourcePath = null,
            text = "",
            title = " ",
            authors = listOf(" ", ""),
            source = "",
        )
        assertEquals("p1", minimal["projectId"]!!.jsonPrimitive.content)
        assertEquals("pdf", minimal["format"]!!.jsonPrimitive.content)
        listOf("fileName", "sourcePath", "text", "title", "authors", "year", "doi", "source", "ocr").forEach { key ->
            assertFalse("unexpected key $key in $minimal", minimal.containsKey(key))
        }

        val full = ArchiveParams.materialImportParams(
            projectId = "p1",
            format = "md",
            fileName = "notes.md",
            text = "  # 标题\n\n正文保留空白  ",
            title = "笔记",
            authors = listOf(" 张三 ", "李四", "张三"),
            year = 2024,
            doi = "10.1000/xyz",
            source = "android-import",
            ocr = true,
        )
        assertEquals("md", full["format"]!!.jsonPrimitive.content)
        assertEquals("notes.md", full["fileName"]!!.jsonPrimitive.content)
        assertEquals("  # 标题\n\n正文保留空白  ", full["text"]!!.jsonPrimitive.content)
        assertEquals("笔记", full["title"]!!.jsonPrimitive.content)
        assertEquals(listOf("张三", "李四"), full["authors"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals(2024, full["year"]!!.jsonPrimitive.content.toInt())
        assertEquals("10.1000/xyz", full["doi"]!!.jsonPrimitive.content)
        assertEquals("android-import", full["source"]!!.jsonPrimitive.content)
        assertEquals("true", full["ocr"]!!.jsonPrimitive.content)
        assertFalse(full.containsKey("sourcePath"))
    }

    @Test
    fun `note params emit filters links and update empty strings`() {
        val list = ArchiveParams.notesListParams(
            projectId = " p1 ",
            kind = "screenshot",
            folder = "  ",
            paperId = null,
            targetType = "evidence",
            targetId = "e1",
            query = " 注意力 ",
            limit = 500,
        )
        assertEquals("p1", list["projectId"]!!.jsonPrimitive.content)
        assertEquals("screenshot", list["kind"]!!.jsonPrimitive.content)
        // Blank folder is an explicit "uncategorized" filter; null omits the filter entirely.
        assertEquals("", list["folder"]!!.jsonPrimitive.content)
        assertFalse(list.containsKey("paperId"))
        assertEquals("evidence", list["targetType"]!!.jsonPrimitive.content)
        assertEquals("e1", list["targetId"]!!.jsonPrimitive.content)
        assertEquals("注意力", list["query"]!!.jsonPrimitive.content)
        assertEquals(200, list["limit"]!!.jsonPrimitive.content.toInt())

        val create = ArchiveParams.noteCreateParams(
            projectId = "p1",
            kind = "archive",
            title = "  附件资料 ",
            body = "  ",
            folder = "",
            tags = listOf("a", " a ", "b"),
            sourcePath = "/cache/x.pdf",
            fileName = "x.pdf",
            mime = "application/pdf",
        )
        assertEquals("archive", create["kind"]!!.jsonPrimitive.content)
        assertEquals("附件资料", create["title"]!!.jsonPrimitive.content)
        assertFalse(create.containsKey("body"))
        assertFalse(create.containsKey("folder"))
        assertEquals(listOf("a", "b"), create["tags"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("/cache/x.pdf", create["sourcePath"]!!.jsonPrimitive.content)

        val update = ArchiveParams.noteUpdateParams(
            projectId = "p1",
            id = "n1",
            title = null,
            body = "",
            folder = "",
            tags = emptyList(),
        )
        assertEquals("n1", update["id"]!!.jsonPrimitive.content)
        assertFalse(update.containsKey("title"))
        assertEquals("", update["body"]!!.jsonPrimitive.content)
        assertEquals("", update["folder"]!!.jsonPrimitive.content)
        assertTrue(update["tags"]!!.jsonArray.isEmpty())

        val link = ArchiveParams.noteLinkParams("p1", "n1", "paper", "paper-1")
        assertEquals(setOf("projectId", "noteId", "targetType", "targetId"), link.keys)

        val allFolders = ArchiveParams.notesListParams(projectId = "p1", folder = null)
        assertFalse(allFolders.containsKey("folder"))
        val namedFolder = ArchiveParams.notesListParams(projectId = "p1", folder = " 第三章 ")
        assertEquals("第三章", namedFolder["folder"]!!.jsonPrimitive.content)
    }

    @Test
    fun `glossary explain and diff params omit empty optionals`() {
        val add = ArchiveParams.glossaryAddParams(
            projectId = "p1",
            term = " 注意力 ",
            definition = "加权求和",
            aliases = listOf("attention", " attention "),
        )
        assertEquals("注意力", add["term"]!!.jsonPrimitive.content)
        assertEquals("加权求和", add["definition"]!!.jsonPrimitive.content)
        assertEquals(listOf("attention"), add["aliases"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertFalse(add.containsKey("sourcePaperId"))
        assertFalse(add.containsKey("sourcePassageId"))

        val diff = ArchiveParams.materialDiffParams("p1", "m1", fromSnapshotId = " ", toSnapshotId = "s2")
        assertEquals("p1", diff["projectId"]!!.jsonPrimitive.content)
        assertEquals("m1", diff["materialId"]!!.jsonPrimitive.content)
        assertFalse(diff.containsKey("fromSnapshotId"))
        assertEquals("s2", diff["toSnapshotId"]!!.jsonPrimitive.content)

        val record = ArchiveParams.explainRecordParams(
            projectId = "p1",
            sentence = " 原句 ",
            answer = " 回答 ",
            kind = "formula",
            verified = false,
            modelId = "m1",
        )
        assertEquals("原句", record["sentence"]!!.jsonPrimitive.content)
        assertEquals("回答", record["answer"]!!.jsonPrimitive.content)
        assertEquals("formula", record["kind"]!!.jsonPrimitive.content)
        assertEquals("false", record["verified"]!!.jsonPrimitive.content)
        assertFalse(record.containsKey("paperId"))
        assertFalse(record.containsKey("passageId"))
        assertFalse(record.containsKey("context"))
    }

    // ── Repository dispatch ────────────────────────────────────────────────────────

    @Test
    fun `repository evidence summary revalidateAll and diff dispatch expected methods`() {
        val (repo, core) = repositoryReturning(
            """{"schema":"sciark-evidence@1","total":1,"active":1,"stale":0}""",
        )
        val summary = repo.evidenceSummary("p1")
        assertEquals(1, summary.total)
        assertEquals("evidence.summary", core.requests[0].method)
        assertEquals(setOf("projectId"), core.requests[0].params.keys)

        val core2 = RecordingCore { request ->
            when (request.method) {
                "evidence.revalidateAll" -> ok(request.id, """{"revalidated":1,"active":1,"stale":0,"items":[]}""")
                "evidence.diff" -> ok(request.id, """{"card":{"id":"e1"},"explanation":{"status":"active","reason":"exact_match","quoteFound":true,"passageExists":true,"beforeQuoteHash":"h","message":"一致"}}""")
                else -> error("unexpected ${request.method}")
            }
        }
        val repo2 = ProjectRepository(core = core2, newRequestId = { "req-test" })
        val revalidate = repo2.evidenceRevalidateAll(" p1 ")
        assertEquals(1, revalidate.revalidated)
        val diff = repo2.evidenceDiff(" p1 ", " e1 ")
        assertEquals("exact_match", diff.explanation.reason)
        assertEquals("evidence.revalidateAll", core2.requests[0].method)
        assertEquals("p1", core2.requests[0].params["projectId"]!!.jsonPrimitive.content)
        assertEquals("evidence.diff", core2.requests[1].method)
        assertEquals("e1", core2.requests[1].params["id"]!!.jsonPrimitive.content)
    }

    @Test
    fun `repository material methods dispatch all rpcs with expected params`() {
        val core = RecordingCore { request ->
            when (request.method) {
                "materials.capabilities" -> ok(request.id, """{"schema":"sciark-materials@1","parserVersion":"1","formats":[],"ocr":{"available":false,"note":""},"limits":{"maxBytes":1,"maxTextChars":1},"passageChars":800}""")
                "materials.import" -> ok(request.id, """{"material":{"id":"m1","kind":"md","fileName":"a.md","status":"parsed"},"text":{"chars":2,"preview":"ab"},"snapshot":{"id":"s1","materialId":"m1"},"passageCount":1,"paperId":""}""")
                "materials.list" -> ok(request.id, """{"materials":[{"id":"m1"}]}""")
                "materials.get" -> ok(request.id, """{"material":{"id":"m1"}}""")
                "materials.read" -> ok(request.id, """{"material":{"id":"m1"},"text":"正文"}""")
                "materials.delete" -> ok(request.id, """{"deleted":true}""")
                "materials.snapshots" -> ok(request.id, """{"snapshots":[{"id":"s1"}]}""")
                "materials.snapshot" -> ok(request.id, """{"snapshot":{"id":"s2"}}""")
                "materials.diff" -> ok(request.id, """{"materialId":"m1","to":{"id":"s2"},"unchanged":0,"summary":"ok"}""")
                else -> error("unexpected ${request.method}")
            }
        }
        val repo = ProjectRepository(core = core, newRequestId = { "req-test" })

        repo.materialsCapabilities()
        val imported = repo.importMaterial(
            projectId = "p1",
            format = "md",
            fileName = "a.md",
            text = "ab",
            source = "android-paste",
        )
        assertEquals("m1", imported.material.id)
        val list = repo.listMaterials("p1", kind = "pdf", paperId = "paper-1", limit = 20)
        assertEquals(1, list.materials.size)
        repo.getMaterial("p1", "m1")
        val read = repo.readMaterial("p1", "m1")
        assertEquals("正文", read.text)
        repo.deleteMaterial("p1", "m1")
        val snaps = repo.listMaterialSnapshots("p1", "m1", limit = 10)
        assertEquals(1, snaps.snapshots.size)
        val snap = repo.snapshotMaterial("p1", "m1")
        assertEquals("s2", snap.snapshot.id)
        val diff = repo.diffMaterial("p1", "m1", fromSnapshotId = "s1", toSnapshotId = "s2")
        assertEquals("ok", diff.summary)

        assertEquals(
            listOf(
                "materials.capabilities",
                "materials.import",
                "materials.list",
                "materials.get",
                "materials.read",
                "materials.delete",
                "materials.snapshots",
                "materials.snapshot",
                "materials.diff",
            ),
            core.requests.map { it.method },
        )
        assertTrue(core.requests[0].params.isEmpty())
        val importParams = core.requests[1].params
        assertEquals("p1", importParams["projectId"]!!.jsonPrimitive.content)
        assertEquals("md", importParams["format"]!!.jsonPrimitive.content)
        assertEquals("a.md", importParams["fileName"]!!.jsonPrimitive.content)
        assertEquals("ab", importParams["text"]!!.jsonPrimitive.content)
        assertFalse(importParams.containsKey("sourcePath"))
        val listParams = core.requests[2].params
        assertEquals("pdf", listParams["kind"]!!.jsonPrimitive.content)
        assertEquals("paper-1", listParams["paperId"]!!.jsonPrimitive.content)
        assertEquals(20, listParams["limit"]!!.jsonPrimitive.content.toInt())
        val getParams = core.requests[3].params
        assertEquals(setOf("projectId", "id"), getParams.keys)
        val diffParams = core.requests[8].params
        assertEquals("s1", diffParams["fromSnapshotId"]!!.jsonPrimitive.content)
        assertEquals("s2", diffParams["toSnapshotId"]!!.jsonPrimitive.content)
    }

    @Test
    fun `repository note glossary and explain methods dispatch all rpcs`() {
        val noteJson = """{"note":{"id":"n1","projectId":"p1","kind":"note","title":"T","body":"B","folder":"F","tags":["t1"],"links":[{"targetType":"evidence","targetId":"e1"}]}}"""
        val core = RecordingCore { request ->
            when (request.method) {
                "notes.create", "notes.update", "notes.link", "notes.unlink", "notes.get" ->
                    ok(request.id, noteJson)
                "notes.delete" -> ok(request.id, """{"deleted":true}""")
                "notes.list" -> ok(request.id, """{"notes":[{"id":"n1","title":"T"}]}""")
                "notes.folders" -> ok(request.id, """{"folders":[{"folder":"F","count":1,"kinds":[{"kind":"note","count":1}]}],"total":1}""")
                "glossary.add" -> ok(request.id, """{"term":{"id":"g1","term":"注意力","definition":"加权求和"}}""")
                "glossary.list" -> ok(request.id, """{"terms":[{"id":"g1","term":"注意力"}]}""")
                "glossary.delete" -> ok(request.id, """{"deleted":true}""")
                "explain.record" -> ok(request.id, """{"entry":{"id":"x1","sentence":"原句","answer":"回答","kind":"sentence","verified":true}}""")
                "explain.history" -> ok(request.id, """{"entries":[{"id":"x1"}]}""")
                "explain.get" -> ok(request.id, """{"entry":{"id":"x1"}}""")
                else -> error("unexpected ${request.method}")
            }
        }
        val repo = ProjectRepository(core = core, newRequestId = { "req-test" })

        val created = repo.createNote(
            projectId = "p1",
            title = "T",
            kind = "note",
            body = "B",
            folder = "F",
            evidenceCardId = "e1",
            tags = listOf("t1"),
            sourcePath = "/cache/a.png",
            fileName = "a.png",
            mime = "image/png",
        )
        assertEquals("n1", created.note.id)
        val updated = repo.updateNote("p1", "n1", title = "T2", tags = listOf("t2"))
        assertEquals("T", updated.note.title)
        repo.deleteNote("p1", "n1")
        repo.getNote("p1", "n1")
        val notes = repo.listNotes(
            projectId = "p1",
            kind = "screenshot",
            folder = "F",
            paperId = "paper-1",
            evidenceCardId = "e1",
            targetType = "evidence",
            targetId = "e1",
            query = "关键词",
            limit = 50,
        )
        assertEquals(1, notes.notes.size)
        val folders = repo.listNoteFolders("p1")
        assertEquals(1, folders.total)
        repo.linkNote("p1", "n1", "evidence", "e1")
        repo.unlinkNote("p1", "n1", "evidence", "e1")

        val term = repo.addGlossaryTerm("p1", "注意力", "加权求和", aliases = listOf("attention"))
        assertEquals("g1", term.term.id)
        val terms = repo.listGlossaryTerms("p1", query = "注意", limit = 10)
        assertEquals(1, terms.terms.size)
        repo.deleteGlossaryTerm("p1", "g1")

        val recorded = repo.recordExplain(
            projectId = "p1",
            sentence = "原句",
            answer = "回答",
            paperId = "paper-1",
            passageId = "pass-1",
            kind = "term",
            modelId = "m",
            verified = true,
        )
        assertEquals("x1", recorded.entry.id)
        val history = repo.listExplainHistory("p1", passageId = "pass-1", kind = "term", limit = 20)
        assertEquals(1, history.entries.size)
        repo.getExplain("p1", "x1")

        assertEquals(
            listOf(
                "notes.create", "notes.update", "notes.delete", "notes.get", "notes.list", "notes.folders",
                "notes.link", "notes.unlink", "glossary.add", "glossary.list", "glossary.delete",
                "explain.record", "explain.history", "explain.get",
            ),
            core.requests.map { it.method },
        )
        val create = core.requests[0].params
        assertEquals("note", create["kind"]!!.jsonPrimitive.content)
        assertEquals("e1", create["evidenceCardId"]!!.jsonPrimitive.content)
        assertEquals("/cache/a.png", create["sourcePath"]!!.jsonPrimitive.content)
        assertEquals("a.png", create["fileName"]!!.jsonPrimitive.content)
        assertEquals("image/png", create["mime"]!!.jsonPrimitive.content)
        assertEquals(listOf("t1"), create["tags"]!!.jsonArray.map { it.jsonPrimitive.content })
        val update = core.requests[1].params
        assertEquals("T2", update["title"]!!.jsonPrimitive.content)
        assertFalse(update.containsKey("body"))
        assertEquals(listOf("t2"), update["tags"]!!.jsonArray.map { it.jsonPrimitive.content })
        val list = core.requests[4].params
        assertEquals("screenshot", list["kind"]!!.jsonPrimitive.content)
        assertEquals("F", list["folder"]!!.jsonPrimitive.content)
        assertEquals("paper-1", list["paperId"]!!.jsonPrimitive.content)
        assertEquals("e1", list["targetId"]!!.jsonPrimitive.content)
        assertEquals("关键词", list["query"]!!.jsonPrimitive.content)
        assertEquals(50, list["limit"]!!.jsonPrimitive.content.toInt())
        assertEquals(setOf("projectId"), core.requests[5].params.keys)
        val link = core.requests[7].params
        assertEquals("n1", link["noteId"]!!.jsonPrimitive.content)
        assertEquals("evidence", link["targetType"]!!.jsonPrimitive.content)
        assertEquals("e1", link["targetId"]!!.jsonPrimitive.content)
        val add = core.requests[8].params
        assertEquals("注意力", add["term"]!!.jsonPrimitive.content)
        assertEquals(listOf("attention"), add["aliases"]!!.jsonArray.map { it.jsonPrimitive.content })
        val record = core.requests[11].params
        assertEquals("term", record["kind"]!!.jsonPrimitive.content)
        assertEquals("paper-1", record["paperId"]!!.jsonPrimitive.content)
        assertEquals("pass-1", record["passageId"]!!.jsonPrimitive.content)
        assertEquals("true", record["verified"]!!.jsonPrimitive.content)
        val histParams = core.requests[12].params
        assertEquals("pass-1", histParams["passageId"]!!.jsonPrimitive.content)
        assertEquals("term", histParams["kind"]!!.jsonPrimitive.content)
        assertEquals(20, histParams["limit"]!!.jsonPrimitive.content.toInt())
        assertEquals("explain.get", core.requests[13].method)
        assertEquals("x1", core.requests[13].params["id"]!!.jsonPrimitive.content)
    }

    // ── Pure helpers ────────────────────────────────────────────────────────────────

    @Test
    fun `formatFromFileName recognises supported extensions and rejects unknown`() {
        assertEquals("pdf", ArchiveLabels.formatFromFileName("paper.pdf"))
        assertEquals("pdf", ArchiveLabels.formatFromFileName("  /dir/PAPER.PDF "))
        assertEquals("docx", ArchiveLabels.formatFromFileName("draft.docx"))
        assertEquals("md", ArchiveLabels.formatFromFileName("notes.md"))
        assertEquals("md", ArchiveLabels.formatFromFileName("notes.markdown"))
        assertEquals("txt", ArchiveLabels.formatFromFileName("a.txt"))
        assertEquals("bibtex", ArchiveLabels.formatFromFileName("refs.bib"))
        assertEquals("bibtex", ArchiveLabels.formatFromFileName("refs.bibtex"))
        assertEquals("ris", ArchiveLabels.formatFromFileName("export.ris"))
        assertNull(ArchiveLabels.formatFromFileName("archive.zip"))
        assertNull(ArchiveLabels.formatFromFileName("noext"))
        assertNull(ArchiveLabels.formatFromFileName(null))
        assertNull(ArchiveLabels.formatFromFileName("   "))

        assertEquals("pdf", ArchiveLabels.formatFromMime("application/pdf"))
        assertEquals("docx", ArchiveLabels.formatFromMime("application/vnd.openxmlformats-officedocument.wordprocessingml.document"))
        assertEquals("md", ArchiveLabels.formatFromMime("text/markdown"))
        assertEquals("txt", ArchiveLabels.formatFromMime("text/plain"))
        assertEquals("bibtex", ArchiveLabels.formatFromMime("application/x-bibtex"))
        assertEquals("ris", ArchiveLabels.formatFromMime("application/x-research-info-systems"))
        assertNull(ArchiveLabels.formatFromMime("image/png"))
        assertEquals("PDF", ArchiveLabels.formatLabel("pdf"))
        assertEquals("Markdown", ArchiveLabels.formatLabel("md"))
        assertEquals("纯文本", ArchiveLabels.formatLabel("txt"))
        assertNull(ArchiveLabels.cacheExtension("exe"))
    }

    @Test
    fun `labels map status kind target and evidence diff reason`() {
        assertEquals("已解析", ArchiveLabels.materialStatusLabel("parsed"))
        assertEquals("需人工", ArchiveLabels.materialStatusLabel("needs_manual"))
        assertEquals("失败", ArchiveLabels.materialStatusLabel("failed"))
        assertEquals("笔记", ArchiveLabels.noteKindLabel("note"))
        assertEquals("截图", ArchiveLabels.noteKindLabel("screenshot"))
        assertEquals("归档", ArchiveLabels.noteKindLabel("archive"))
        assertEquals("证据", ArchiveLabels.noteTargetTypeLabel("evidence"))
        assertEquals("材料", ArchiveLabels.noteTargetTypeLabel("material"))
        assertEquals("文献", ArchiveLabels.noteTargetTypeLabel("paper"))
        assertEquals("原句", ArchiveLabels.explainKindLabel("sentence"))
        assertEquals("术语", ArchiveLabels.explainKindLabel("term"))
        assertEquals("公式", ArchiveLabels.explainKindLabel("formula"))
        assertEquals("图表", ArchiveLabels.explainKindLabel("figure"))
        assertEquals("表格", ArchiveLabels.explainKindLabel("table"))

        assertEquals("与原文一致", ArchiveLabels.evidenceDiffReasonLabel("exact_match"))
        assertEquals("摘录已不在原文段落中", ArchiveLabels.evidenceDiffReasonLabel("quote_missing"))
        assertEquals("原文段落已变化，摘录不再精确匹配", ArchiveLabels.evidenceDiffReasonLabel("quote_changed"))
        assertEquals("原段落已不存在（可能文献或索引已更新）", ArchiveLabels.evidenceDiffReasonLabel("passage_missing"))
        assertEquals("未提供原因", ArchiveLabels.evidenceDiffReasonLabel(""))
        assertEquals("custom_reason", ArchiveLabels.evidenceDiffReasonLabel("custom_reason"))
        assertEquals("有效 · 与原文匹配", ArchiveLabels.evidenceStatusLabel("active"))
        assertEquals("待复核 · 需重新验证", ArchiveLabels.evidenceStatusLabel("stale"))
    }

    @Test
    fun `parseTags splits commas semicolons newlines and de-duplicates`() {
        val tags = ArchiveLabels.parseTags(" 方法, 样本， 实证; 实验；\n方法\n ")
        assertEquals(listOf("方法", "样本", "实证", "实验"), tags)
        assertTrue(ArchiveLabels.parseTags(" , ， ").isEmpty())
        val many = ArchiveLabels.parseTags((1..30).joinToString(",") { "tag$it" })
        assertEquals(20, many.size)
        assertEquals("—", ArchiveLabels.shortHash(""))
        assertEquals("deadbeef", ArchiveLabels.shortHash("deadbeefcafebabe"))
    }

    @Test
    fun `note citation includes provenance fields without body spam`() {
        val note = NoteDto(
            id = "n1",
            kind = "archive",
            title = "访谈记录",
            body = "这是一段正文",
            folder = "田野",
            tags = listOf("访谈", "2024"),
            fileName = "interview.pdf",
            sha256 = "abcdef0123456789",
            updatedAt = "2026-12-20T00:00:00Z",
        )
        val text = ArchiveLabels.noteCitation(note)
        assertTrue(text.startsWith("【归档】访谈记录"))
        assertTrue(text.contains("文件夹：田野"))
        assertTrue(text.contains("标签：访谈、2024"))
        assertTrue(text.contains("附件：interview.pdf"))
        assertTrue(text.contains("SHA-256：abcdef0123456789"))
        assertTrue(text.contains("资料编号：n1"))
        assertTrue(text.contains("这是一段正文"))
    }

    @Test
    fun `empty diff card and material list never fail decoding`() {
        val card = CoreContract.json.decodeFromString(EvidenceCardDto.serializer(), "{}")
        assertNotNull(card)
        assertEquals("", card.paperTitle)
        assertNull(card.paperYear)
        assertNull(card.page)
        val materials = CoreContract.json.decodeFromString(MaterialListResult.serializer(), "{}")
        assertTrue(materials.materials.isEmpty())
        val notes = CoreContract.json.decodeFromString(NoteListResult.serializer(), "{}")
        assertTrue(notes.notes.isEmpty())
        val terms = CoreContract.json.decodeFromString(GlossaryListResult.serializer(), "{}")
        assertTrue(terms.terms.isEmpty())
        val history = CoreContract.json.decodeFromString(ExplainHistoryResult.serializer(), "{}")
        assertTrue(history.entries.isEmpty())
        val summary = CoreContract.json.decodeFromString(EvidenceSummaryDto.serializer(), "{}")
        assertEquals(0, summary.total)
        assertEquals("sciark-evidence@1", summary.schema)
    }
}
