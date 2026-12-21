package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class CompanionRulesTest {

    private fun envelope(
        revision: Int,
        title: String = "论文",
        sections: List<DraftSection> = listOf(DraftSection("section-1", "引言", "", 0)),
    ) = DocumentEnvelope(
        id = "d1",
        projectId = "p1",
        title = title,
        sections = sections,
        latexSource = "",
        createdAt = "t0",
        updatedAt = "t$revision",
        revision = revision,
        headRevisionId = "rev-$revision",
        mode = "structured",
    )

    @Test
    fun `new project edits create via document apply then autosave uses patchSection`() {
        var state = CompanionDocumentRules.blank()
        assertFalse(state.dirty)
        assertNull(CompanionDocumentRules.nextSaveAction(state))

        state = CompanionDocumentRules.withSectionContent(state, "section-1", "第一段")
        assertTrue(state.dirty)
        assertTrue(state.requiresApply)
        val first = CompanionDocumentRules.nextSaveAction(state)
        assertTrue(first is DocumentSaveAction.Apply)
        first as DocumentSaveAction.Apply
        assertEquals(0, first.baseRevision)
        assertEquals("未命名文稿", first.title)
        assertEquals("第一段", first.sections.single().content)

        val saved = CompanionDocumentRules.applySaved(state, state, envelope(1, sections = first.sections.map { it.copy(content = "第一段", wordCount = 3) }))
        assertFalse(saved.dirty)
        assertFalse(saved.isNew)
        assertEquals(1, saved.revision)
        assertEquals("t1", saved.lastSavedAt)

        val edited = CompanionDocumentRules.withSectionContent(saved, "section-1", "第二段")
        val patch = CompanionDocumentRules.nextSaveAction(edited)
        assertTrue(patch is DocumentSaveAction.Patch)
        patch as DocumentSaveAction.Patch
        assertEquals("section-1", patch.sectionKey)
        assertEquals("第二段", patch.content)
        assertEquals(1, patch.baseRevision)
        assertNull(patch.title)
    }

    @Test
    fun `edits made while a save is in flight remain dirty against the new revision`() {
        val base = CompanionDocumentRules.fromEnvelope(envelope(2, sections = listOf(DraftSection("section-1", "引言", "old", 1))))
        val sent = CompanionDocumentRules.withSectionContent(base, "section-1", "sent text")
        val local = CompanionDocumentRules.withTitle(CompanionDocumentRules.withSectionContent(sent, "section-1", "newer text"), "新标题")
        val responseSections = listOf(DraftSection("section-1", "引言", "sent text", 2))
        val merged = CompanionDocumentRules.applySaved(local, sent, envelope(3, title = "论文", sections = responseSections))
        assertEquals(3, merged.revision)
        assertEquals("sent text", merged.persistedSections["section-1"])
        assertEquals("newer text", merged.sections.single().content)
        assertEquals("新标题", merged.title)
        assertTrue(merged.dirty)
        val next = CompanionDocumentRules.nextSaveAction(merged) as DocumentSaveAction.Apply
        assertEquals(3, next.baseRevision)
        assertEquals("新标题", next.title)
        assertEquals("newer text", next.sections.single().content)
    }

    @Test
    fun `section title patch sends title only when it changed and addSection adds a unique key`() {
        val base = CompanionDocumentRules.fromEnvelope(envelope(1))
        val contentEdited = CompanionDocumentRules.withSectionContent(base, "section-1", "x")
        val both = CompanionDocumentRules.withSectionTitle(contentEdited, "section-1", "新引言")
        val patch = CompanionDocumentRules.nextSaveAction(both) as DocumentSaveAction.Patch
        assertEquals("新引言", patch.title)
        assertEquals("x", patch.content)

        val added = CompanionDocumentRules.addSection(base)
        assertTrue(added.requiresApply)
        assertEquals(2, added.sections.size)
        assertEquals("section-2", added.sections.last().key)
        assertEquals("section-2", added.selectedSectionKey)
        val apply = CompanionDocumentRules.nextSaveAction(added) as DocumentSaveAction.Apply
        assertEquals(listOf("section-1", "section-2"), apply.sections.map { it.key })
        assertEquals(1, apply.baseRevision)
    }

    @Test
    fun `copilot prompt bounds passages chars and question`() {
        val hits = (1..10).map { index ->
            SearchHit(
                passageId = "p$index",
                paperId = "paper-$index",
                sourceType = "fulltext",
                sourceId = "s$index",
                ordinal = index.toLong(),
                text = "段".repeat(5000),
                textHash = "h$index",
                matchedBy = listOf("lexical"),
            )
        }
        val prompt = CopilotRules.buildPrompt(
            question = "问".repeat(2000),
            hits = hits,
            maxPassages = 5,
            maxCharsPerPassage = 100,
            maxTotalChars = 250,
        )
        assertNotNull(prompt)
        prompt!!
        assertEquals(1000, prompt.question.length)
        assertEquals(3, prompt.passages.size)
        assertEquals(250, prompt.totalChars)
        assertEquals(listOf("S1", "S2", "S3"), prompt.passages.map { it.marker })
        assertEquals(listOf(true, true, true), prompt.passages.map { it.truncated })
        assertTrue(prompt.messages.last().content.length < 2500)

        assertNull(CopilotRules.buildPrompt("   ", hits))
        assertNull(CopilotRules.buildPrompt("question", emptyList()))
    }

    @Test
    fun `citation parsing accepts only valid source numbers`() {
        val answer = "样本不足 [S1]。另一个发现[S3]，伪造引用 [S9] 与 [S0] 应忽略。"
        assertEquals(setOf(1, 3), CopilotRules.citedSourceNumbers(answer, 3))
        assertEquals(emptySet<Int>(), CopilotRules.citedSourceNumbers(answer, 0))
        assertTrue(CopilotRules.displayAnswer("x".repeat(20000)).endsWith("（回答已截断显示）"))
    }

    @Test
    fun `endpoint policy requires https except loopback and rejects credentials`() {
        assertNull(EndpointPolicy.validateBaseUrl("https://api.example.com/v1"))
        assertNull(EndpointPolicy.validateBaseUrl("http://localhost:11434/v1"))
        assertNull(EndpointPolicy.validateBaseUrl("http://127.0.0.1:8080/v1"))
        assertNull(EndpointPolicy.validateBaseUrl("http://[::1]:8080/v1"))
        assertNotNull(EndpointPolicy.validateBaseUrl("http://api.example.com/v1"))
        assertNotNull(EndpointPolicy.validateBaseUrl("http://10.0.2.2:18765/v1"))
        assertNotNull(EndpointPolicy.validateBaseUrl("https://user:pass@api.example.com/v1"))
        assertNotNull(EndpointPolicy.validateBaseUrl("https://api.example.com/v1?token=x"))
        assertNotNull(EndpointPolicy.validateBaseUrl("ftp://api.example.com/v1"))
        assertEquals("https://api.example.com", EndpointPolicy.originOf("HTTPS://API.Example.com:443/v1/"))
        assertEquals("http://127.0.0.1:11434", EndpointPolicy.originOf("http://127.0.0.1:11434/v1"))
    }

    @Test
    fun `provider selection replaces base url and model defaults`() {
        val deepseek = AiSettingsEditor()
        val openai = AiSettingsRules.applyProviderSelection(deepseek, "openai")
        assertEquals("openai", openai.provider)
        assertEquals("https://api.openai.com/v1", openai.baseUrl)
        assertEquals("gpt-4o-mini", openai.model)
        val custom = AiSettingsRules.applyProviderSelection(openai, "custom")
        assertEquals("custom", custom.provider)
        assertEquals("", custom.baseUrl)
        assertEquals("", custom.model)
        val back = AiSettingsRules.applyProviderSelection(custom, "DeepSeek")
        assertEquals("deepseek", back.provider)
        assertEquals("https://api.deepseek.com/v1", back.baseUrl)
        assertEquals("deepseek-chat", back.model)
    }

    @Test
    fun `profile draft validation mirrors core policy`() {
        assertNull(ModelProfileRules.validateDraft("问答", "chat", "openai", "https://api.example.com/v1", "m", ""))
        assertNotNull(ModelProfileRules.validateDraft("问答", "chat", "openai", "http://api.example.com/v1", "m", ""))
        assertNotNull(ModelProfileRules.validateDraft("问答", "chat", "local-onnx", "https://api.example.com/v1", "m", ""))
        assertNull(ModelProfileRules.validateDraft("嵌入", "embedding", "local-onnx", "", "bge", "768"))
        assertNotNull(ModelProfileRules.validateDraft("嵌入", "embedding", "local-onnx", "", "bge", "9999"))
        assertEquals("openai", ModelProfileRules.transportFor("chat", "local-onnx"))
        assertEquals("local-onnx", ModelProfileRules.transportFor("layout", "openai"))
    }
}
