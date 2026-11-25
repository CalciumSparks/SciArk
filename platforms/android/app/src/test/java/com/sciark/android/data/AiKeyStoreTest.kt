package com.sciark.android.data

import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class AiKeyStoreTest {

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

    /** 测试态 AES/GCM 实现：生产代码必须走 Android Keystore。 */
    private class TestCipher(private val key: ByteArray) : AiKeyCipher {
        override fun encrypt(plaintext: ByteArray): ByteArray {
            val iv = ByteArray(AiKeyStore.IV_SIZE)
            SecureRandom().nextBytes(iv)
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv))
            return iv + cipher.doFinal(plaintext)
        }

        override fun decrypt(payload: ByteArray): ByteArray {
            if (payload.size <= AiKeyStore.IV_SIZE) throw IllegalArgumentException("too short")
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(
                Cipher.DECRYPT_MODE,
                SecretKeySpec(key, "AES"),
                GCMParameterSpec(128, payload, 0, AiKeyStore.IV_SIZE),
            )
            return cipher.doFinal(payload, AiKeyStore.IV_SIZE, payload.size - AiKeyStore.IV_SIZE)
        }
    }

    private class TestProvider(
        override val available: Boolean = true,
        private val key: ByteArray = ByteArray(32) { (it + 7).toByte() },
    ) : AiKeyProvider {
        override val unavailableReason: String =
            "系统密钥库（Android Keystore）不可用，无法安全保存 AI 密钥；为避免泄露，不会改用明文保存。"

        override fun createCipher(): AiKeyCipher {
            if (!available) throw AiKeyException(unavailableReason)
            return TestCipher(key)
        }
    }

    @Test
    fun `save encrypts and load decrypts`() {
        val values = MemoryStore()
        val store = AiKeyStore(values, TestProvider())
        store.save("sk-local-test-123")
        assertTrue(store.has())
        assertEquals("sk-local-test-123", store.load())
        val stored = values.get(AiKeyStore.KEY)
        assertTrue(stored != null)
        assertFalse(stored!!.contains("sk-local-test-123"))
        assertTrue(Base64.getDecoder().decode(stored).size > AiKeyStore.IV_SIZE)
    }

    @Test
    fun `clear removes the ciphertext`() {
        val values = MemoryStore()
        val store = AiKeyStore(values, TestProvider())
        store.save("sk-clear-me")
        store.clear()
        assertFalse(store.has())
        assertNull(store.load())
        assertFalse(values.map.containsKey(AiKeyStore.KEY))
    }

    @Test
    fun `blank key is rejected`() {
        val store = AiKeyStore(MemoryStore(), TestProvider())
        try {
            store.save("   ")
            fail("expected AiKeyException")
        } catch (e: AiKeyException) {
            assertTrue(e.message!!.contains("不能为空"))
        }
    }

    @Test
    fun `tampered ciphertext reports a chinese error`() {
        val values = MemoryStore()
        val store = AiKeyStore(values, TestProvider())
        store.save("sk-tamper")
        val payload = Base64.getDecoder().decode(values.get(AiKeyStore.KEY)!!)
        payload[payload.lastIndex] = (payload[payload.lastIndex].toInt() xor 0x5A).toByte()
        values.map[AiKeyStore.KEY] = Base64.getEncoder().encodeToString(payload)
        try {
            store.load()
            fail("expected AiKeyException")
        } catch (e: AiKeyException) {
            assertTrue(e.message!!.contains("无法读取已保存的 AI 密钥"))
        }
    }

    @Test
    fun `unavailable keystore never falls back to plaintext`() {
        val values = MemoryStore()
        val store = AiKeyStore(values, TestProvider(available = false))
        try {
            store.save("sk-plaintext-fallback")
            fail("expected AiKeyException")
        } catch (e: AiKeyException) {
            assertTrue(e.message!!.contains("不会改用明文保存"))
        }
        assertTrue(values.map.isEmpty())
    }

    @Test
    fun `unavailable keystore cannot decrypt existing value`() {
        val values = MemoryStore()
        val working = AiKeyStore(values, TestProvider())
        working.save("sk-existing")
        val unavailable = AiKeyStore(values, TestProvider(available = false))
        assertTrue(unavailable.has())
        try {
            unavailable.load()
            fail("expected AiKeyException")
        } catch (e: AiKeyException) {
            assertTrue(e.message!!.contains("系统密钥库"))
        }
    }

    @Test
    fun `corrupted base64 reports a chinese error`() {
        val values = MemoryStore()
        values.map[AiKeyStore.KEY] = "not-base64!!"
        val store = AiKeyStore(values, TestProvider())
        try {
            store.load()
            fail("expected AiKeyException")
        } catch (e: AiKeyException) {
            assertTrue(e.message!!.contains("格式无效"))
        }
    }
}
