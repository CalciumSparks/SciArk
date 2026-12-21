package com.sciark.android.data

import com.sciark.android.data.LocalHttpStub.StubResponse
import java.io.ByteArrayInputStream
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class SecurityAndImportTest {

    private class MemoryStore : AiKeyValueStore {
        val map = linkedMapOf<String, String>()
        override fun get(key: String): String? = map[key]
        override fun put(key: String, value: String) {
            map[key] = value
        }

        override fun clear(key: String) {
            map.remove(key)
        }
    }

    private class TestCipher(private val key: ByteArray) : AiKeyCipher {
        override fun encrypt(plaintext: ByteArray): ByteArray {
            val iv = ByteArray(AiKeyStore.IV_SIZE)
            SecureRandom().nextBytes(iv)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv))
            return iv + cipher.doFinal(plaintext)
        }

        override fun decrypt(payload: ByteArray): ByteArray {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(
                Cipher.DECRYPT_MODE,
                SecretKeySpec(key, "AES"),
                GCMParameterSpec(128, payload, 0, AiKeyStore.IV_SIZE),
            )
            return cipher.doFinal(payload, AiKeyStore.IV_SIZE, payload.size - AiKeyStore.IV_SIZE)
        }
    }

    private class TestProvider : AiKeyProvider {
        override val available: Boolean = true
        override val unavailableReason: String = "unavailable"
        override fun createCipher(): AiKeyCipher = TestCipher(ByteArray(32) { (it + 3).toByte() })
    }

    @Test
    fun `scoped key is bound to profile and canonical origin`() {
        val values = MemoryStore()
        val store = AiKeyStore(values, TestProvider())
        store.saveBinding("chat-1", "https://api.example.com/v1", "sk-bound")

        assertTrue(store.hasBinding("chat-1", "HTTPS://API.EXAMPLE.COM:443/v2/"))
        assertEquals("sk-bound", store.loadBinding("chat-1", "https://api.example.com/another-path"))
        assertFalse("host change must not reuse old key", store.hasBinding("chat-1", "https://attacker.example.com/v1"))
        assertNull(store.loadBinding("chat-1", "https://attacker.example.com/v1"))
        assertNull(store.loadBinding("chat-2", "https://api.example.com/v1"))
        assertFalse(store.hasBinding("chat-1", "http://api.example.com/v1"))
        assertTrue(values.map.keys.none { it.contains("api.example.com") })
        assertTrue(values.map.values.none { it.contains("sk-bound") })

        store.clearBinding("chat-1", "https://api.example.com/v1")
        assertFalse(store.hasBinding("chat-1", "https://api.example.com/v1"))
    }

    @Test
    fun `scoped key save rejects invalid origin and blank profile`() {
        val store = AiKeyStore(MemoryStore(), TestProvider())
        try {
            store.saveBinding("chat-1", "not-a-url", "sk")
            fail("expected AiKeyException")
        } catch (e: AiKeyException) {
            assertTrue(e.message!!.contains("profile id") || e.message!!.contains("origin"))
        }
        try {
            store.saveBinding("  ", "https://api.example.com/v1", "sk")
            fail("expected AiKeyException")
        } catch (e: AiKeyException) {
            assertTrue(e.message!!.contains("profile id") || e.message!!.contains("origin"))
        }
    }

    @Test
    fun `bounded project file read rejects excess bytes and decodes valid json`() {
        val ok = ByteArrayInputStream("""{"id":"p1","title":"题目"}""".toByteArray())
        val project = ProjectFileImport.decode(ProjectFileImport.readUtf8(ok, maxBytes = 1024), maxBytes = 1024)
        assertEquals("p1", project.id)
        assertEquals("题目", project.title)

        val oversizedInput = ByteArrayInputStream(ByteArray(100) { 'x'.code.toByte() })
        try {
            ProjectFileImport.readUtf8(oversizedInput, maxBytes = 32)
            fail("expected ProjectFileException")
        } catch (e: ProjectFileException) {
            assertTrue(e.message!!.contains("项目文件过大"))
        }
        try {
            ProjectFileImport.decode("x".repeat(64), maxBytes = 16)
            fail("expected ProjectFileException")
        } catch (e: ProjectFileException) {
            assertTrue(e.message!!.contains("项目文件过大"))
        }
        try {
            ProjectFileImport.decode("{not json}")
            fail("expected ProjectFileException")
        } catch (e: ProjectFileException) {
            assertTrue(e.message!!.contains("不是有效的 SciArk 项目 JSON"))
        }
    }

    @Test
    fun `ai client rejects plaintext remote endpoints before network access`() = runBlocking {
        val settings = AiSettings(
            provider = "custom",
            baseUrl = "http://api.example.com/v1",
            model = "m",
            temperature = 0.2,
            maxTokens = 32,
        )
        try {
            AiClient().chat(settings, "sk-test", listOf(AiChatMessage("user", "hi")))
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("安全策略"))
            assertTrue(e.message!!.contains("https://"))
        }
    }

    @Test
    fun `ai client caps response body before decoding`() = runBlocking {
        val huge = "x".repeat(2000)
        val server = LocalHttpStub {
            StubResponse(
                200,
                emptyMap(),
                """{"model":"stub","choices":[{"message":{"role":"assistant","content":"$huge"}}]}""",
            )
        }.start()
        try {
            try {
                AiClient(timeoutMs = 5_000, maxResponseBytes = 256)
                    .chat(
                        AiSettings(
                            provider = "custom",
                            baseUrl = "http://127.0.0.1:${server.port}/v1",
                            model = "stub",
                            temperature = 0.0,
                            maxTokens = 16,
                        ),
                        "sk-local",
                        listOf(AiChatMessage("user", "ping")),
                    )
                fail("expected AiClientException")
            } catch (e: AiClientException) {
                assertTrue(e.message!!.contains("返回内容过大"))
            }
        } finally {
            server.close()
        }
    }

    @Test
    fun `legacy ai settings reject remote plaintext http`() {
        assertNotNull(AiSettingsRules.validate(AiSettings(baseUrl = "http://10.0.2.2:18765/v1")))
        assertNull(AiSettingsRules.validate(AiSettings(baseUrl = "http://127.0.0.1:18765/v1")))
        assertNotNull(AiSettingsEditor(baseUrl = "http://api.example.com/v1").error())
        assertNull(AiSettingsEditor(baseUrl = "https://api.example.com/v1").error())
    }
}
