package com.sciark.android.data

import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AiContractsTest {

    @Test
    fun `default settings match the protocol`() {
        val settings = AiSettings()
        assertEquals("tokendance", settings.provider)
        assertEquals("https://tokendance.space/gateway/v1", settings.baseUrl)
        assertEquals("deepseek-flash-latest", settings.model)
        assertEquals(0.7, settings.temperature, 0.0001)
        assertEquals(2048, settings.maxTokens)
        assertFalse(settings.enabled)
    }

    @Test
    fun `settings serialize camelCase keys only`() {
        val json = CoreContract.json.encodeToString(AiSettings.serializer(), AiSettings())
        val obj = CoreContract.json.parseToJsonElement(json).jsonObject
        assertEquals("tokendance", obj["provider"]!!.jsonPrimitive.content)
        assertEquals("https://tokendance.space/gateway/v1", obj["baseUrl"]!!.jsonPrimitive.content)
        assertEquals("deepseek-flash-latest", obj["model"]!!.jsonPrimitive.content)
        assertEquals(0.7, obj["temperature"]!!.jsonPrimitive.content.toDouble(), 0.0001)
        assertEquals("2048", obj["maxTokens"]!!.jsonPrimitive.content)
        assertEquals("false", obj["enabled"]!!.jsonPrimitive.content)
        assertFalse(obj.containsKey("base_url"))
        assertFalse(obj.containsKey("max_tokens"))
    }

    @Test
    fun `settings envelope tolerates unknown fields`() {
        val raw = """
            {"settings":{"provider":"openai","baseUrl":"https://api.openai.com/v1",
            "model":"gpt-4o-mini","temperature":1.2,"maxTokens":512,"enabled":true,
            "futureField":"ignored"}}
        """.trimIndent()
        val result = CoreContract.json.decodeFromString(AiSettingsResult.serializer(), raw)
        assertEquals("openai", result.settings.provider)
        assertEquals(1.2, result.settings.temperature, 0.0001)
        assertTrue(result.settings.enabled)
    }

    @Test
    fun `save params wrap the settings object`() {
        val params = CoreContract.saveAiSettingsParams(
            AiSettings(baseUrl = "https://api.deepseek.com/v1/", provider = " DeepSeek "),
        )
        val settings = params["settings"]!!.jsonObject
        assertEquals("deepseek", settings["provider"]!!.jsonPrimitive.content)
        assertEquals("https://api.deepseek.com/v1", settings["baseUrl"]!!.jsonPrimitive.content)
    }

    @Test
    fun `normalize trims and clamps values`() {
        val normalized = AiSettingsRules.normalize(
            AiSettings(
                provider = " OpenAI ",
                baseUrl = " https://example.com/v1/ ",
                model = " gpt-4o ",
                temperature = 9.0,
                maxTokens = 0,
            ),
        )
        assertEquals("openai", normalized.provider)
        assertEquals("https://example.com/v1", normalized.baseUrl)
        assertEquals("gpt-4o", normalized.model)
        assertEquals(2.0, normalized.temperature, 0.0001)
        assertEquals(1, normalized.maxTokens)
    }

    @Test
    fun `validate rejects unknown provider`() {
        assertEquals(
            "provider 必须是 TokenDance、DeepSeek、OpenAI 或自定义兼容服务",
            AiSettingsRules.validate(AiSettings(provider = "anthropic")),
        )
    }

    @Test
    fun `validate rejects malformed and too long base url`() {
        assertNotNull(AiSettingsRules.validate(AiSettings(baseUrl = "api.deepseek.com/v1")))
        assertNotNull(AiSettingsRules.validate(AiSettings(baseUrl = "https://")))
        assertNotNull(AiSettingsRules.validate(AiSettings(baseUrl = "https://example.com/" + "x".repeat(300))))
        assertNotNull(AiSettingsRules.validate(AiSettings(baseUrl = "http://10.0.2.2:18765/v1")))
    }

    @Test
    fun `validate rejects empty and too long model`() {
        assertEquals("model 不能为空", AiSettingsRules.validate(AiSettings(model = "   ")))
        assertNotNull(AiSettingsRules.validate(AiSettings(model = "m".repeat(121))))
        assertNull(AiSettingsRules.validate(AiSettings(model = "m".repeat(120))))
    }

    @Test
    fun `editor reports numeric and provider errors`() {
        assertEquals(
            "temperature 必须在 0 到 2 之间",
            AiSettingsEditor(temperature = "2.5").error(),
        )
        assertEquals(
            "maxTokens 必须是整数",
            AiSettingsEditor(maxTokens = "many").error(),
        )
        assertEquals(
            "maxTokens 必须在 1 到 32768 之间",
            AiSettingsEditor(maxTokens = "0").error(),
        )
        assertEquals(
            "provider 必须是 TokenDance 或兼容服务",
            AiSettingsEditor(provider = "other").error(),
        )
        assertEquals(
            "baseUrl 必须以 http:// 或 https:// 开头",
            AiSettingsEditor(baseUrl = "example.com").error(),
        )
    }

    @Test
    fun `editor roundtrips settings`() {
        val settings = AiSettings(
            provider = "custom",
            baseUrl = "http://127.0.0.1:18765/v1",
            model = "stub-chat",
            temperature = 1.05,
            maxTokens = 99,
            enabled = true,
        )
        val editor = AiSettingsEditor.from(settings)
        assertNull(editor.error())
        val back = editor.toSettings()
        assertNotNull(back)
        assertEquals(settings, back)
    }
}
