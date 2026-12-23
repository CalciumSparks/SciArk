package com.sciark.android.data

import com.sciark.android.ui.companion.ProfileEditorState
import com.sciark.android.ui.companion.ProfileModelListRules
import com.sciark.android.ui.companion.applyEditorTransport
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Pure rules for `GET {baseUrl}/models`: JSON parsing, filtering, editor transitions and key resolution. */
class ModelListRulesTest {

    // ── parsing ──────────────────────────────────────────────────────────────────────────

    @Test
    fun `parseModelListJson accepts data and models arrays with object or string entries`() {
        assertEquals(
            listOf("gpt-4o-mini", "deepseek-chat"),
            ModelListRules.parseModelListJson(
                """{"data":[{"id":"gpt-4o-mini"},{"id":" deepseek-chat "},{"id":""},{"id":"gpt-4o-mini"}]}""",
            ),
        )
        assertEquals(listOf("a", "b"), ModelListRules.parseModelListJson("""{"models":["a","b"]}"""))
        assertEquals(listOf("m2"), ModelListRules.parseModelListJson("""{"models":[{"id":"m2"}]}"""))
        assertEquals(listOf("m3"), ModelListRules.parseModelListJson("""{"data":["m3"]}"""))
        assertEquals(listOf("t1", "t2"), ModelListRules.parseModelListJson("""[{"id":"t1"},"t2"]"""))
        assertEquals(emptyList<String>(), ModelListRules.parseModelListJson("""{"data":[]}"""))
        assertEquals(emptyList<String>(), ModelListRules.parseModelListJson("""{"models":[]}"""))
        assertEquals(emptyList<String>(), ModelListRules.parseModelListJson("[]"))
    }

    @Test
    fun `parseModelListJson returns null for invalid or unrecognized payloads`() {
        assertNull(ModelListRules.parseModelListJson(""))
        assertNull(ModelListRules.parseModelListJson("   "))
        assertNull(ModelListRules.parseModelListJson("not-json"))
        assertNull(ModelListRules.parseModelListJson("<html>error</html>"))
        assertNull(ModelListRules.parseModelListJson("42"))
        assertNull(ModelListRules.parseModelListJson("\"models\""))
        assertNull(ModelListRules.parseModelListJson("""{"object":"list"}"""))
        assertNull(ModelListRules.parseModelListJson("""{"data":{"id":"m"}}"""))
        assertNull(ModelListRules.parseModelListJson("""{"models":42}"""))
    }

    @Test
    fun `parseModelListJson ignores non-id entries control chars and over-long ids`() {
        val longId = "m".repeat(ModelListRules.MAX_MODEL_ID_LENGTH + 1)
        val exactMax = "n".repeat(ModelListRules.MAX_MODEL_ID_LENGTH)
        val raw = """{
            "data":[
                {"id":123},
                {"id":"ok-1"},
                {"id":"bad\u0001id"},
                {"id":"$longId"},
                {"id":"$exactMax"},
                {"name":"ignored"},
                42,
                null,
                "  ok-2  ",
                "with\nnewline"
            ]
        }"""
        assertEquals(listOf("ok-1", exactMax, "ok-2"), ModelListRules.parseModelListJson(raw))
    }

    @Test
    fun `parseModelListJson caps the list at 500 unique ids preserving order`() {
        val entries = (0 until 650).joinToString(",") { index -> """{"id":"m-$index"}""" }
        val parsed = ModelListRules.parseModelListJson("""{"data":[$entries]}""")!!
        assertEquals(ModelListRules.MAX_MODELS, parsed.size)
        assertEquals("m-0", parsed.first())
        assertEquals("m-499", parsed.last())
        assertTrue(ModelListRules.MAX_MODELS in 1..500)
    }

    // ── support / messages / filtering ──────────────────────────────────────────────────

    @Test
    fun `supports model list only for openai compatible kinds and transports`() {
        assertTrue(ModelListRules.supports("chat", "openai"))
        assertTrue(ModelListRules.supports("chat", "byok"))
        assertTrue(ModelListRules.supports("embedding", "openai"))
        assertTrue(ModelListRules.supports("embedding", "byok"))
        assertTrue(ModelListRules.supports("rerank", "byok"))
        assertTrue(ModelListRules.supports(" CHAT ", " BYOK "))
        assertFalse(ModelListRules.supports("layout", "openai"))
        assertFalse(ModelListRules.supports("layout", "byok"))
        assertFalse(ModelListRules.supports("chat", "local-cli"))
        assertFalse(ModelListRules.supports("embedding", "local-onnx"))
        assertFalse(ModelListRules.supports("chat", "local-onnx"))
        assertFalse(ModelListRules.supports("rerank", "local-cli"))
        assertFalse(ModelListRules.supports("", "openai"))
        assertFalse(ModelListRules.supports("chat", ""))
    }

    @Test
    fun `model list path normalizes trailing slashes`() {
        assertEquals("https://api.openai.com/v1/models", ModelListRules.modelListPath("https://api.openai.com/v1"))
        assertEquals("https://api.openai.com/v1/models", ModelListRules.modelListPath("  https://api.openai.com/v1/  "))
    }

    @Test
    fun `notices explain counts empty lists and selections`() {
        assertEquals(ModelListRules.EMPTY_LIST_NOTICE, ModelListRules.notice(0))
        assertEquals("已拉取 2 个模型，点选即可填入模型 ID。", ModelListRules.notice(2))
        assertTrue(ModelListRules.notice(500).contains("仅保留前 500 个"))
        assertEquals("已选择模型 gpt-4o-mini", ModelListRules.selectNotice("  gpt-4o-mini "))
        assertTrue(ModelListRules.truncatedNote().contains("前 100 个"))
        assertNotNull(ModelListRules.UNSUPPORTED_MESSAGE)
        assertNotNull(ModelListRules.BASE_URL_REQUIRED_MESSAGE)
        assertNotNull(ModelListRules.BYOK_KEY_REQUIRED_MESSAGE)
        assertNotNull(ModelListRules.TOKENDANCE_KEY_REQUIRED_MESSAGE)
    }

    @Test
    fun `filterModels is case-insensitive substring and caps visible rows`() {
        val models = listOf("gpt-4o", "GPT-4o-mini", "deepseek-chat", "DeepSeek-Reasoner")
        assertEquals(models, ModelListRules.filterModels(models, ""))
        assertEquals(models, ModelListRules.filterModels(models, "   "))
        assertEquals(listOf("gpt-4o", "GPT-4o-mini"), ModelListRules.filterModels(models, "  GPT "))
        assertEquals(listOf("deepseek-chat", "DeepSeek-Reasoner"), ModelListRules.filterModels(models, "deepseek"))
        assertEquals(emptyList<String>(), ModelListRules.filterModels(models, "claude"))
        assertEquals(2, ModelListRules.filteredCount(models, "gpt"))
        assertEquals(0, ModelListRules.filteredCount(models, "claude"))

        val many = (0 until 150).map { "model-$it" }
        assertEquals(ModelListRules.MAX_VISIBLE_MODELS, ModelListRules.filterModels(many, "").size)
        assertEquals(150, ModelListRules.filteredCount(many, ""))
        assertEquals(3, ModelListRules.filterModels(many, "model-1", limit = 3).size)
    }

    // ── editor transitions ──────────────────────────────────────────────────────────────

    private fun keyStore(entries: Map<Pair<String, String>, String>): (String, String) -> String? =
        { id, baseUrl -> entries[id to EndpointPolicy.normalizeBaseUrl(baseUrl)] }

    @Test
    fun `resolveApiKey prefers draft key then same endpoint saved binding`() {
        val profile = ModelProfile(
            id = "p1",
            label = "BYOK",
            kind = "chat",
            transport = "byok",
            baseUrl = "https://api.openai.com/v1",
            model = "gpt-4o-mini",
            enabled = true,
        )
        val bound = keyStore(mapOf(("p1" to "https://api.openai.com/v1") to "sk-saved"))

        val draftEditor = ProfileEditorState(
            id = "p1", kind = "chat", transport = "byok", baseUrl = "https://api.openai.com/v1", apiKeyDraft = " sk-draft ",
        )
        assertEquals(
            "sk-draft",
            ProfileModelListRules.resolveApiKey(draftEditor, listOf(profile), "p1", bound),
        )
        // Trailing slash typed by the user still matches the saved binding.
        val savedEditor = draftEditor.copy(apiKeyDraft = "", baseUrl = "https://api.openai.com/v1/")
        assertEquals(
            "sk-saved",
            ProfileModelListRules.resolveApiKey(savedEditor, listOf(profile), "p1", bound),
        )
        // A different path on the same origin is not the saved endpoint.
        val otherPath = savedEditor.copy(baseUrl = "https://api.openai.com/v2")
        assertNull(ProfileModelListRules.resolveApiKey(otherPath, listOf(profile), "p1", bound))
        // A different host/origin never inherits the key.
        val otherOrigin = savedEditor.copy(baseUrl = "https://api.deepseek.com/v1")
        assertNull(ProfileModelListRules.resolveApiKey(otherOrigin, listOf(profile), "p1", bound))
        // No profile saved yet, no draft key -> null (caller shows hint).
        val newEditor = ProfileEditorState(kind = "chat", transport = "byok", baseUrl = "https://api.openai.com/v1")
        assertNull(ProfileModelListRules.resolveApiKey(newEditor, emptyList(), null, bound))
    }

    @Test
    fun `resolveApiKey for TokenDance matches the active openai chat profile`() {
        val gateway = "https://tokendance.space/gateway/v1"
        val td = ModelProfile(
            id = "td", label = "TokenDance", kind = "chat", transport = "openai",
            baseUrl = gateway, model = "deepseek-flash-latest", enabled = true,
        )
        val bound = keyStore(mapOf(("td" to gateway) to "sk-td"))
        val editor = ProfileEditorState(
            id = "td", kind = "chat", transport = "openai", baseUrl = "$gateway/",
        )
        assertEquals("sk-td", ProfileModelListRules.resolveApiKey(editor, listOf(td), "td", bound))

        val fresh = ProfileEditorState(kind = "chat", transport = "openai", baseUrl = gateway)
        assertEquals("sk-td", ProfileModelListRules.resolveApiKey(fresh, listOf(td), "td", bound))

        val noKeyStore: (String, String) -> String? = { _, _ -> null }
        assertNull(ProfileModelListRules.resolveApiKey(fresh, listOf(td), "td", noKeyStore))
    }

    @Test
    fun `resolveApiKey ignores draft key for non BYOK transports and returns null for cli or onnx`() {
        val cli = ProfileEditorState(kind = "chat", transport = "local-cli", baseUrl = "https://api.openai.com/v1", apiKeyDraft = "sk-x")
        assertNull(ProfileModelListRules.resolveApiKey(cli, emptyList(), null) { _, _ -> "sk-saved" })
        val onnx = ProfileEditorState(kind = "embedding", transport = "local-onnx", baseUrl = "https://api.openai.com/v1", apiKeyDraft = "sk-x")
        assertNull(ProfileModelListRules.resolveApiKey(onnx, emptyList(), null) { _, _ -> "sk-saved" })
    }

    @Test
    fun `editor transitions load report fail select and filter models`() {
        val base = ProfileEditorState(
            id = "p1", label = "BYOK", kind = "chat", transport = "byok",
            baseUrl = "https://api.openai.com/v1/", model = "",
        )
        val loading = ProfileModelListRules.withModelsLoading(base)
        assertTrue(loading.modelsLoading)
        assertNull(loading.modelsError)

        val loaded = ProfileModelListRules.withModels(loading, "https://api.openai.com/v1", listOf("gpt-4o-mini", "deepseek-chat"))
        assertFalse(loaded.modelsLoading)
        assertEquals(listOf("gpt-4o-mini", "deepseek-chat"), loaded.availableModels)
        assertEquals("https://api.openai.com/v1", loaded.modelsSource)
        assertEquals(ModelListRules.notice(2), loaded.modelsNotice)
        assertNull(loaded.modelsError)
        assertFalse(ProfileModelListRules.modelsStale(loaded))

        val filtered = ProfileModelListRules.withFilter(loaded, "DEEP")
        assertEquals("DEEP", filtered.modelFilter)
        assertEquals(loaded.availableModels, filtered.availableModels)
        assertEquals(ModelListRules.MAX_MODEL_FILTER_LENGTH, ProfileModelListRules.withFilter(loaded, "x".repeat(500)).modelFilter.length)

        val selected = ProfileModelListRules.withSelectedModel(filtered, " deepseek-chat ")
        assertEquals("deepseek-chat", selected.model)
        assertEquals(ModelListRules.selectNotice("deepseek-chat"), selected.modelsNotice)
        assertNull(selected.modelsError)

        val failed = ProfileModelListRules.withModelsError(loaded, "拉取模型列表失败：密钥无效或未授权")
        assertFalse(failed.modelsLoading)
        assertEquals("拉取模型列表失败：密钥无效或未授权", failed.modelsError)
        assertNull(failed.modelsNotice)
        assertTrue(failed.availableModels.isNotEmpty())

        val moved = loaded.copy(baseUrl = "https://api.deepseek.com/v1")
        assertTrue(ProfileModelListRules.modelsStale(moved))
    }

    @Test
    fun `withoutModelList clears list state but keeps draft key and model`() {
        val editor = ProfileEditorState(
            id = "p1", kind = "chat", transport = "byok",
            baseUrl = "https://api.openai.com/v1", model = "gpt-4o-mini", apiKeyDraft = "sk-draft",
            availableModels = listOf("m1"), modelsLoading = true, modelsError = "e", modelsNotice = "n",
            modelsSource = "https://api.openai.com/v1", modelFilter = "m",
        )
        val cleared = editor.withoutModelList()
        assertEquals(emptyList<String>(), cleared.availableModels)
        assertFalse(cleared.modelsLoading)
        assertNull(cleared.modelsError)
        assertNull(cleared.modelsNotice)
        assertEquals("", cleared.modelsSource)
        assertEquals("", cleared.modelFilter)
        assertEquals("sk-draft", cleared.apiKeyDraft)
        assertEquals("gpt-4o-mini", cleared.model)
        assertEquals("p1", cleared.id)
    }

    // ── editor transport transitions ─────────────────────────────────────────────────────

    @Test
    fun `applyEditorTransport clears fetched models and drops byok draft key when leaving byok`() {
        val byok = ProfileEditorState(
            id = null, label = "BYOK", kind = "chat", transport = "byok",
            baseUrl = "https://api.openai.com/v1", model = "gpt-4o-mini", apiKeyDraft = "sk-draft",
            availableModels = listOf("gpt-4o-mini"), modelsNotice = "n", modelsSource = "https://api.openai.com/v1",
            modelFilter = "gpt",
        )
        val toOpenai = applyEditorTransport(byok, ModelProfileRules.TRANSPORT_OPENAI)
        assertEquals(ModelProfileRules.TRANSPORT_OPENAI, toOpenai.transport)
        assertEquals(emptyList<String>(), toOpenai.availableModels)
        assertNull(toOpenai.modelsNotice)
        assertEquals("", toOpenai.modelsSource)
        assertEquals("", toOpenai.modelFilter)
        assertEquals("", toOpenai.apiKeyDraft)
        assertEquals("https://tokendance.space/gateway/v1", toOpenai.baseUrl)

        val toCli = applyEditorTransport(byok, ModelProfileRules.TRANSPORT_LOCAL_CLI)
        assertEquals("", toCli.apiKeyDraft)
        assertEquals(emptyList<String>(), toCli.availableModels)
        assertEquals("", toCli.baseUrl)

        // Same transport transition (defensive) keeps the BYOK draft key but clears stale results.
        val sameByok = applyEditorTransport(byok, ModelProfileRules.TRANSPORT_BYOK)
        assertEquals("sk-draft", sameByok.apiKeyDraft)
        assertEquals(emptyList<String>(), sameByok.availableModels)

        val openai = ProfileEditorState(
            kind = "chat", transport = "openai", baseUrl = "https://tokendance.space/gateway/v1",
            model = "deepseek-flash-latest", availableModels = listOf("m"), modelsNotice = "n",
        )
        val openaiToByok = applyEditorTransport(openai, ModelProfileRules.TRANSPORT_BYOK)
        assertEquals("", openaiToByok.baseUrl)
        assertEquals("", openaiToByok.model)
        assertEquals(emptyList<String>(), openaiToByok.availableModels)
        assertNull(openaiToByok.modelsNotice)
        assertEquals("", openaiToByok.apiKeyDraft)
    }

    @Test
    fun `profile editor defaults include empty model list state`() {
        val editor = ProfileEditorState()
        assertEquals("", editor.apiKeyDraft)
        assertEquals(emptyList<String>(), editor.availableModels)
        assertFalse(editor.modelsLoading)
        assertNull(editor.modelsError)
        assertNull(editor.modelsNotice)
        assertEquals("", editor.modelsSource)
        assertEquals("", editor.modelFilter)
        assertTrue(editor.canFetchModels)
    }
}
