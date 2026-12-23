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

    @Test
    fun `byok and local cli validation mirrors the core contract`() {
        assertEquals(listOf("openai", "byok", "local-cli", "local-onnx"), ModelProfileRules.transports)
        assertEquals(listOf("openai", "byok", "local-cli"), ModelProfileRules.chatTransports)
        assertEquals(listOf("openai", "byok", "local-onnx"), ModelProfileRules.embeddingTransports)

        // BYOK: custom https accepted; remote http rejected; loopback http accepted.
        assertNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "https://api.openai.com/v1", "gpt-4o-mini", ""))
        assertNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "http://127.0.0.1:11434/v1", "local-m", ""))
        assertNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "http://localhost:8080/v1", "local-m", ""))
        assertNotNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "http://api.example.com/v1", "gpt-4o-mini", ""))
        assertNotNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "", "gpt-4o-mini", ""))
        assertNotNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "https://api.example.com/v1", "", ""))
        assertNotNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "https://api.example.com/v1", "m".repeat(161), ""))
        assertNull(ModelProfileRules.validateDraft("嵌入", "embedding", "byok", "https://api.example.com/v1", "text-embedding-3-small", "1536"))
        assertNotNull(ModelProfileRules.validateDraft("嵌入", "embedding", "byok", "https://api.example.com/v1", "e", "9999"))
        assertNotNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "https://api.example.com/v1", "m", "", cliAgent = "claude"))
        assertNotNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "https://api.example.com/v1", "m", "", cliAgent = "  "))
        assertNull(ModelProfileRules.validateDraft("BYOK", "chat", "byok", "https://api.example.com/v1", "m", "", cliAgent = ""))

        // Local CLI: chat only, requires claude|codex, no baseUrl/dimensions, optional model override.
        assertNull(ModelProfileRules.validateDraft("CLI", "chat", "local-cli", "", "", "", cliAgent = "claude"))
        assertNull(ModelProfileRules.validateDraft("CLI", "chat", "local-cli", "", "sonnet", "", cliAgent = "codex"))
        assertNull(ModelProfileRules.validateDraft("CLI", "chat", "local-cli", "", "m".repeat(160), "", cliAgent = " Claude "))
        assertNotNull(ModelProfileRules.validateDraft("CLI", "chat", "local-cli", "", "", "", cliAgent = ""))
        assertNotNull(ModelProfileRules.validateDraft("CLI", "chat", "local-cli", "", "", "", cliAgent = "gemini"))
        assertNotNull(ModelProfileRules.validateDraft("CLI", "chat", "local-cli", "https://api.example.com/v1", "", "", cliAgent = "claude"))
        assertNotNull(ModelProfileRules.validateDraft("CLI", "chat", "local-cli", "", "m".repeat(161), "", cliAgent = "claude"))
        assertNotNull(ModelProfileRules.validateDraft("CLI", "chat", "local-cli", "", "", "768", cliAgent = "claude"))
        assertNotNull(ModelProfileRules.validateDraft("CLI", "embedding", "local-cli", "", "", "", cliAgent = "claude"))
        assertNotNull(ModelProfileRules.validateDraft("CLI", "rerank", "local-cli", "", "", "", cliAgent = "codex"))

        // Layout only accepts local-onnx; embedding/rerank reject local-cli; chat rejects local-onnx.
        assertNotNull(ModelProfileRules.validateDraft("版式", "layout", "byok", "https://api.example.com/v1", "m", ""))
        assertNotNull(ModelProfileRules.validateDraft("版式", "layout", "openai", "https://api.example.com/v1", "m", ""))
        assertEquals(
            "模型名不能为空",
            ModelProfileRules.validateDraft("版式", "layout", "local-onnx", "", "", ""),
        )
        assertNull(ModelProfileRules.validateDraft("版式", "layout", "local-onnx", "", "layout-model", ""))
        assertNotNull(ModelProfileRules.validateDraft("问答", "chat", "openai", "https://api.example.com/v1", "m", "", cliAgent = "claude"))
        assertNotNull(ModelProfileRules.validateDraft("嵌入", "embedding", "local-onnx", "", "bge", "768", cliAgent = "codex"))

        // transportFor preserves compatible transports and falls back safely.
        assertEquals("byok", ModelProfileRules.transportFor("chat", "byok"))
        assertEquals("local-cli", ModelProfileRules.transportFor("chat", "local-cli"))
        assertEquals("openai", ModelProfileRules.transportFor("chat", "local-onnx"))
        assertEquals("openai", ModelProfileRules.transportFor("chat", "unknown"))
        assertEquals("byok", ModelProfileRules.transportFor("embedding", "byok"))
        assertEquals("local-onnx", ModelProfileRules.transportFor("embedding", "local-onnx"))
        assertEquals("openai", ModelProfileRules.transportFor("embedding", "local-cli"))
        assertEquals("local-onnx", ModelProfileRules.transportFor("layout", "byok"))
        assertEquals("local-onnx", ModelProfileRules.transportFor("layout", "local-cli"))

        // Labels.
        assertEquals("TokenDance 网关", ModelProfileRules.transportLabel("openai"))
        assertEquals("BYOK（自填 API Key）", ModelProfileRules.transportLabel("byok"))
        assertEquals("本地 CLI（仅 Windows）", ModelProfileRules.transportLabel("local-cli"))
        assertEquals("本地 ONNX", ModelProfileRules.transportLabel("local-onnx"))
        assertEquals("BYOK", ModelProfileRules.transportChipLabel("byok"))
        assertEquals("Claude Code", ModelProfileRules.cliAgentLabel("claude"))
        assertEquals("Codex CLI", ModelProfileRules.cliAgentLabel("codex"))
        assertEquals("Agent 默认", ModelProfileRules.cliAgentLabel(null))
    }

    @Test
    fun `byok presets expose openai deepseek and custom hints`() {
        assertEquals(listOf("openai", "deepseek", "custom"), ByokPresets.presets.map { it.id })
        assertEquals("https://api.openai.com/v1", ByokPresets.forId("openai")?.baseUrl)
        assertEquals("gpt-4o-mini", ByokPresets.forId("openai")?.model)
        assertEquals("https://api.deepseek.com/v1", ByokPresets.forId("deepseek")?.baseUrl)
        assertEquals("deepseek-chat", ByokPresets.forId("deepseek")?.model)
        assertEquals("", ByokPresets.forId("custom")?.baseUrl)
        assertEquals("", ByokPresets.forId("custom")?.model)
        assertEquals("custom", ByokPresets.forId("unknown")?.id)
    }

    @Test
    fun `profile runnability helpers separate android chat from windows cli and onnx`() {
        val openai = ModelProfile(id = "o", kind = "chat", transport = "openai", baseUrl = "https://tokendance.space/gateway/v1", model = "m")
        val byok = ModelProfile(id = "b", kind = "chat", transport = "byok", baseUrl = "https://api.openai.com/v1", model = "gpt-4o-mini")
        val cli = ModelProfile(id = "c", kind = "chat", transport = "local-cli", model = "", cliAgent = "claude")
        val onnx = ModelProfile(id = "n", kind = "embedding", transport = "local-onnx", model = "bge")
        assertTrue(ModelProfileRules.canRunOnAndroid(openai))
        assertTrue(ModelProfileRules.canRunOnAndroid(byok))
        assertFalse(ModelProfileRules.canRunOnAndroid(cli))
        assertFalse(ModelProfileRules.canRunOnAndroid(onnx))
        assertTrue(ModelProfileRules.isByok(byok))
        assertFalse(ModelProfileRules.isByok(openai))
        assertTrue(ModelProfileRules.isLocalCli(cli))
        assertTrue(ModelProfileRules.isLocalCli("local-cli"))
        assertFalse(ModelProfileRules.isLocalCli(byok))
        assertEquals("claude", ModelProfileRules.cliAgentForSave("local-cli", "  "))
        assertEquals("codex", ModelProfileRules.cliAgentForSave("local-cli", " CODEX "))
        assertNull(ModelProfileRules.cliAgentForSave("byok", "claude"))
        assertNull(ModelProfileRules.cliAgentForSave("openai", "codex"))
        assertNull(ModelProfileRules.cliAgentForSave("local-onnx", "claude"))

        assertNull(ModelProfileRules.copilotUnavailableMessage(openai))
        assertNull(ModelProfileRules.copilotUnavailableMessage(byok))
        assertEquals(ModelProfileRules.WINDOWS_ONLY_CLI_MESSAGE, ModelProfileRules.copilotUnavailableMessage(cli))
        assertNotNull(ModelProfileRules.copilotUnavailableMessage(null))
        assertNotNull(ModelProfileRules.copilotUnavailableMessage(onnx))
    }

    @Test
    fun `saved notices and connection test notice follow the transport`() {
        val chat = ModelProfile(label = "T", kind = "chat", transport = "openai")
        val byok = ModelProfile(label = "B", kind = "chat", transport = "byok")
        val cli = ModelProfile(label = "C", kind = "chat", transport = "local-cli")
        val emb = ModelProfile(label = "E", kind = "embedding", transport = "local-onnx")
        assertTrue(ModelProfileRules.savedNotice(chat).contains("连接 TokenDance 账户"))
        assertTrue(ModelProfileRules.savedNotice(byok).contains("已保存 BYOK 配置「B」"))
        assertTrue(ModelProfileRules.savedNotice(byok).contains("API Key"))
        assertTrue(ModelProfileRules.savedNotice(cli).contains("仅 Windows 本机运行"))
        assertEquals("已保存模型配置「E」", ModelProfileRules.savedNotice(emb))
        assertEquals(
            "连接成功 · 123 ms · 模型 gpt · tokens 9；回复：连接成功。",
            ModelProfileRules.connectionTestNotice(123, "gpt", 9, "连接成功。"),
        )
        assertEquals(80, ModelProfileRules.connectionTestNotice(1, "m", 0, "x".repeat(200)).substringAfter("回复：").length)
    }
}
