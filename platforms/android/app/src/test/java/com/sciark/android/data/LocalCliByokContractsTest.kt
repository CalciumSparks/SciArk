package com.sciark.android.data

import com.sciark.android.ui.companion.CompanionUiState
import com.sciark.android.ui.companion.ProfileEditorState
import com.sciark.android.ui.companion.ProfileSelectionRules
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** BYOK + local-cli profile contract tests: wire JSON, repository params, selection rules and state defaults. */
class LocalCliByokContractsTest {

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

    private fun repositoryReturning(resultJson: String): Pair<ProjectRepository, RecordingCore> {
        val core = RecordingCore { request -> """{"id":"${request.id}","ok":true,"result":$resultJson}""" }
        return ProjectRepository(core = core, newRequestId = { "req-test" }) to core
    }

    private fun savedProfileJson(transport: String, cliAgent: String? = null): String {
        val agent = if (cliAgent == null) "" else ""","cliAgent":"$cliAgent""""
        return """{"profile":{"id":"m1","label":"P","kind":"chat","transport":"$transport","baseUrl":"","model":"","enabled":true$agent}}"""
    }

    @Test
    fun `profile and save params roundtrip cliAgent through the JSON contract`() {
        val profile = ModelProfile(
            id = "p1", label = "CLI", kind = "chat", transport = "local-cli",
            baseUrl = "", model = "", enabled = true, cliAgent = "codex",
        )
        val encoded = CoreContract.json.encodeToString(ModelProfile.serializer(), profile)
        assertTrue(encoded.contains(""""cliAgent":"codex""""))
        val decoded = CoreContract.json.decodeFromString(ModelProfile.serializer(), encoded)
        assertEquals("codex", decoded.cliAgent)

        val legacy = CoreContract.json.decodeFromString(
            ModelProfile.serializer(),
            """{"id":"p2","label":"Chat","kind":"chat","transport":"openai","baseUrl":"https://api.example.com/v1","model":"m","enabled":true}""",
        )
        assertNull(legacy.cliAgent)
        assertEquals("m", legacy.model)

        val blankAgent = CoreContract.json.decodeFromString(
            ModelProfile.serializer(),
            """{"id":"p3","label":"CLI","kind":"chat","transport":"local-cli","baseUrl":"","model":"","enabled":true,"cliAgent":""}""",
        )
        assertEquals("", blankAgent.cliAgent)
    }

    @Test
    fun `save params omit null cliAgent and include it only for local-cli`() {
        val byokParams = SaveProfileParams(
            label = "BYOK", kind = "chat", transport = "byok",
            baseUrl = "https://api.openai.com/v1", model = "gpt-4o-mini", cliAgent = null,
        )
        val byokJson = CoreContract.profilesSaveParams(byokParams)
        assertFalse(byokJson.containsKey("cliAgent"))
        assertEquals("byok", byokJson["transport"]!!.jsonPrimitive.content)

        val cliParams = SaveProfileParams(
            label = "CLI", kind = "chat", transport = "local-cli",
            baseUrl = null, model = "", cliAgent = "claude",
        )
        val cliJson = CoreContract.profilesSaveParams(cliParams)
        assertEquals("claude", cliJson["cliAgent"]!!.jsonPrimitive.content)
        assertEquals("local-cli", cliJson["transport"]!!.jsonPrimitive.content)
        assertFalse(cliJson.containsKey("baseUrl"))
        assertEquals("", cliJson["model"]!!.jsonPrimitive.content)

        val localOnnx = CoreContract.profilesSaveParams(
            SaveProfileParams(label = "E", kind = "embedding", transport = "local-onnx", model = "bge", dimensions = 768),
        )
        assertFalse(localOnnx.containsKey("cliAgent"))
        assertEquals(768, localOnnx["dimensions"]!!.jsonPrimitive.content.toInt())
    }

    @Test
    fun `repository modelsProfileSave sends cliAgent for local-cli and parses it back`() {
        val (cliRepo, cliCore) = repositoryReturning(savedProfileJson("local-cli", cliAgent = "claude"))
        val savedCli = cliRepo.modelsProfileSave(
            SaveProfileParams(
                label = "CLI", kind = "chat", transport = "local-cli",
                model = "", cliAgent = ModelProfileRules.cliAgentForSave("local-cli", " Claude "),
            ),
        )
        assertEquals("models.profiles.save", cliCore.requests.single().method)
        val cliRequest = cliCore.requests.single().params
        assertEquals("claude", cliRequest["cliAgent"]!!.jsonPrimitive.content)
        assertEquals("local-cli", cliRequest["transport"]!!.jsonPrimitive.content)
        assertEquals("claude", savedCli.cliAgent)
        assertEquals("", savedCli.model)

        val (byokRepo, byokCore) = repositoryReturning(savedProfileJson("byok"))
        val savedByok = byokRepo.modelsProfileSave(
            SaveProfileParams(
                label = "BYOK", kind = "chat", transport = "byok",
                baseUrl = "https://api.deepseek.com/v1", model = "deepseek-chat",
                cliAgent = ModelProfileRules.cliAgentForSave("byok", "claude"),
            ),
        )
        val byokRequest = byokCore.requests.single().params
        assertFalse("cliAgent is only sent for local-cli", byokRequest.containsKey("cliAgent"))
        assertEquals("https://api.deepseek.com/v1", byokRequest["baseUrl"]!!.jsonPrimitive.content)
        assertNull(savedByok.cliAgent)
        assertFalse(
            "keys are never part of profile params",
            byokRequest.keys.any { it.contains("key", ignoreCase = true) },
        )
    }

    @Test
    fun `modelsProfilesGet decodes byok and local-cli entries alongside legacy entries`() {
        val (repo, _) = repositoryReturning(
            """{"profiles":[
                {"id":"c1","label":"CLI","kind":"chat","transport":"local-cli","baseUrl":"","model":"","enabled":true,"cliAgent":"codex"},
                {"id":"b1","label":"BYOK","kind":"chat","transport":"byok","baseUrl":"https://api.openai.com/v1","model":"gpt-4o-mini","enabled":true},
                {"id":"o1","label":"TokenDance","kind":"chat","transport":"openai","baseUrl":"https://tokendance.space/gateway/v1","model":"deepseek-flash-latest","enabled":true}
            ]}""",
        )
        val profiles = repo.modelsProfilesGet().profiles
        assertEquals(3, profiles.size)
        assertEquals("codex", profiles[0].cliAgent)
        assertEquals("local-cli", profiles[0].transport)
        assertNull(profiles[1].cliAgent)
        assertEquals("byok", profiles[1].transport)
        assertTrue(ModelProfileRules.isByok(profiles[1]))
        assertFalse(ModelProfileRules.canRunOnAndroid(profiles[0]))
        assertTrue(ModelProfileRules.canRunOnAndroid(profiles[1]))
        assertTrue(ModelProfileRules.canRunOnAndroid(profiles[2]))
    }

    @Test
    fun `demo core reports profile save as unsupported instead of faking byok writes`() {
        val core = DemoCore(seedDemoProjects = false)
        val repo = ProjectRepository(core = core, newRequestId = { "req-demo" })
        val failure = try {
            repo.modelsProfileSave(
                SaveProfileParams(
                    label = "BYOK", kind = "chat", transport = "byok",
                    baseUrl = "https://api.openai.com/v1", model = "gpt-4o-mini",
                ),
            )
            throw AssertionError("expected CoreException")
        } catch (e: CoreException) {
            e
        }
        assertEquals("unsupported", failure.code)
        assertTrue(failure.message.orEmpty().contains("模型配置"))
    }

    @Test
    fun `profile selection prefers runnable chat profiles over windows-only local cli`() {
        val cli = ModelProfile(id = "cli", kind = "chat", transport = "local-cli", enabled = true, cliAgent = "claude")
        val byok = ModelProfile(id = "byok", kind = "chat", transport = "byok", enabled = true, baseUrl = "https://api.openai.com/v1", model = "gpt-4o-mini")
        val td = ModelProfile(id = "td", kind = "chat", transport = "openai", enabled = true, baseUrl = "https://tokendance.space/gateway/v1", model = "deepseek-flash-latest")
        val emb = ModelProfile(id = "emb", kind = "embedding", transport = "local-onnx", enabled = true, model = "bge")
        val runnable: (ModelProfile) -> Boolean = ModelProfileRules::canRunOnAndroid

        // Previous selection is local-cli (not runnable): prefer the first enabled runnable chat profile.
        assertEquals("byok", ProfileSelectionRules.activeChatProfile(listOf(cli, byok, td, emb), "cli", runnable)?.id)
        // Previous selection is a runnable chat profile: keep it.
        assertEquals("td", ProfileSelectionRules.activeChatProfile(listOf(cli, byok, td, emb), "td", runnable)?.id)
        // Only local-cli exists: still select it for display, but Copilot rejects it.
        val onlyCli = ProfileSelectionRules.activeChatProfile(listOf(cli, emb), null, runnable)
        assertEquals("cli", onlyCli?.id)
        assertNotNull(ModelProfileRules.copilotUnavailableMessage(onlyCli))
        // No chat profiles at all.
        assertNull(ProfileSelectionRules.activeChatProfile(listOf(emb), null, runnable))
        // Previous id is stale.
        assertEquals("byok", ProfileSelectionRules.activeChatProfile(listOf(cli, byok), "gone", runnable)?.id)

        // Key chat card follows the active chat profile first, then prefers a runnable chat profile.
        assertEquals("cli", ProfileSelectionRules.keyChatProfile(listOf(emb, cli, byok, td), "cli")?.id)
        assertEquals("byok", ProfileSelectionRules.keyChatProfile(listOf(emb, cli, byok, td), null)?.id)
        assertEquals("td", ProfileSelectionRules.keyChatProfile(listOf(emb, td), "td")?.id)
        assertEquals("cli", ProfileSelectionRules.keyChatProfile(listOf(emb, cli), "cli")?.id)
        assertNull(ProfileSelectionRules.keyChatProfile(listOf(emb), null))
        assertEquals("byok", ProfileSelectionRules.keyProfileId(listOf(cli, byok), "byok", "byok"))
        assertEquals("byok", ProfileSelectionRules.keyProfileId(listOf(cli, byok), "gone", "byok"))
        assertEquals("cli", ProfileSelectionRules.keyProfileId(listOf(cli), "removed", "cli"))
        assertNull(ProfileSelectionRules.keyProfileId(listOf(emb), "removed", null))

        assertNull(CompanionUiState(profiles = listOf(byok), chatProfileId = "byok").activeChatProfile()?.let { ModelProfileRules.copilotUnavailableMessage(it) })
        assertEquals(
            ModelProfileRules.WINDOWS_ONLY_CLI_MESSAGE,
            CompanionUiState(profiles = listOf(cli), chatProfileId = "cli").activeChatProfile()?.let { ModelProfileRules.copilotUnavailableMessage(it) },
        )
        assertEquals("byok", CompanionUiState(profiles = listOf(cli, byok), chatProfileId = "byok").activeRunnableChatProfile()?.id)
        assertNull(CompanionUiState(profiles = listOf(cli), chatProfileId = "cli").activeRunnableChatProfile())
    }

    @Test
    fun `companion state and profile editor expose byok and cli defaults`() {
        val editor = ProfileEditorState()
        assertEquals("chat", editor.kind)
        assertEquals("openai", editor.transport)
        assertEquals("claude", editor.cliAgent)
        assertNull(editor.error)

        val cliEditor = ProfileEditorState(
            label = "本地 CLI", kind = "chat", transport = "local-cli", baseUrl = "", model = "", cliAgent = "codex",
        )
        assertNull(
            ModelProfileRules.validateDraft(
                cliEditor.label, cliEditor.kind, cliEditor.transport,
                cliEditor.baseUrl, cliEditor.model, cliEditor.dimensions, cliEditor.cliAgent,
            ),
        )

        val state = CompanionUiState()
        assertNull(state.chatProfileId)
        assertNull(state.keyProfileId)
        assertFalse(state.keyBound)
        assertNull(state.profileTestingId)
        assertNull(state.profileTestError)
        assertNull(state.profileTestNotice)
        assertNull(state.activeChatProfile())
        assertNull(state.activeRunnableChatProfile())

        val copied = CompanionUiState(profileTestingId = "p1", profileTestError = "err", profileTestNotice = "ok")
        assertEquals("p1", copied.profileTestingId)
        assertEquals("err", copied.profileTestError)
        assertEquals("ok", copied.profileTestNotice)
    }

    @Test
    fun `validateBaseUrl accepts custom https and loopback http for byok and ai client`() {
        assertNull(EndpointPolicy.validateBaseUrl("https://api.deepseek.com/v1"))
        assertNull(EndpointPolicy.validateBaseUrl("https://openrouter.ai/api/v1"))
        assertNull(EndpointPolicy.validateBaseUrl("http://127.0.0.1:11434/v1"))
        assertNull(EndpointPolicy.validateBaseUrl("http://localhost:8080/v1"))
        assertNotNull(EndpointPolicy.validateBaseUrl("http://api.deepseek.com/v1"))
        // TokenDance attribution header and OAuth stay restricted to the TokenDance gateway host.
        assertTrue(TokenDanceOAuth.isGateway("https://tokendance.space/gateway/v1/"))
        assertFalse(TokenDanceOAuth.isGateway("https://api.deepseek.com/v1"))
    }
}
