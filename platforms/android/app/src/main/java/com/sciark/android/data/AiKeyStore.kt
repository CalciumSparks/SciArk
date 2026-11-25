package com.sciark.android.data

import java.nio.charset.StandardCharsets
import java.security.GeneralSecurityException
import java.util.Base64

/** AI 密钥存取失败：message 已经是可以直接展示的中文。 */
class AiKeyException(message: String, cause: Throwable? = null) : Exception(message, cause)

/** 平台无关的键值存储；Android 侧由 SharedPreferences 实现，测试用内存实现。 */
interface AiKeyValueStore {
    fun get(key: String): String?
    fun put(key: String, value: String)
    fun clear(key: String)
}

/**
 * 负责真正加密的部分。实现必须返回 `iv || ciphertext`（GCM tag 已包含在 ciphertext 内）。
 * 生产实现见 [AndroidKeystoreAiKeyProvider]。
 */
interface AiKeyCipher {
    fun encrypt(plaintext: ByteArray): ByteArray
    fun decrypt(payload: ByteArray): ByteArray
}

interface AiKeyProvider {
    val available: Boolean
    val unavailableReason: String

    /** 可能抛 [AiKeyException]（系统密钥库不可用、密钥被系统清除等）。 */
    fun createCipher(): AiKeyCipher
}

/**
 * M4.1 AI 密钥：只保存 `base64(iv + ciphertext)`，明文永不落盘。
 *
 * 纯 Kotlin 实现，便于 JVM 单测用测试密钥验证往返；Android 的 Keystore 适配在
 * `AiKeystoreProvider.kt`。Keystore 不可用时直接报中文错误，**没有明文兜底**。
 */
class AiKeyStore(
    private val values: AiKeyValueStore,
    private val provider: AiKeyProvider,
) {
    fun has(): Boolean = !values.get(KEY).isNullOrBlank()

    /** 返回解密后的密钥；未配置返回 null。 */
    fun load(): String? {
        val encoded = values.get(KEY) ?: return null
        if (encoded.isBlank()) return null
        if (!provider.available) throw AiKeyException(provider.unavailableReason)
        val payload = try {
            Base64.getDecoder().decode(encoded)
        } catch (e: IllegalArgumentException) {
            throw AiKeyException("已保存的 AI 密钥格式无效，请重新保存。", e)
        }
        if (payload.size <= IV_SIZE) {
            throw AiKeyException("已保存的 AI 密钥格式无效，请重新保存。")
        }
        val cipher = provider.createCipher()
        val plaintext = try {
            cipher.decrypt(payload)
        } catch (e: GeneralSecurityException) {
            throw AiKeyException("无法读取已保存的 AI 密钥：系统密钥库拒绝解密（密钥可能已被重置），请重新保存。", e)
        } catch (e: AiKeyException) {
            throw e
        } catch (e: Exception) {
            throw AiKeyException("无法读取已保存的 AI 密钥：系统密钥库异常。", e)
        }
        return try {
            String(plaintext, StandardCharsets.UTF_8)
        } catch (e: Exception) {
            throw AiKeyException("无法读取已保存的 AI 密钥：内容不是有效的 UTF-8。", e)
        }
    }

    fun save(key: String) {
        val trimmed = key.trim()
        if (trimmed.isEmpty()) throw AiKeyException("API Key 不能为空。")
        if (!provider.available) throw AiKeyException(provider.unavailableReason)
        val cipher = provider.createCipher()
        val payload = try {
            cipher.encrypt(trimmed.toByteArray(StandardCharsets.UTF_8))
        } catch (e: GeneralSecurityException) {
            throw AiKeyException("无法写入系统密钥库，AI 密钥未保存。", e)
        } catch (e: AiKeyException) {
            throw e
        } catch (e: Exception) {
            throw AiKeyException("无法写入系统密钥库，AI 密钥未保存。", e)
        }
        if (payload.size <= IV_SIZE) throw AiKeyException("加密结果无效，AI 密钥未保存。")
        values.put(KEY, Base64.getEncoder().encodeToString(payload))
    }

    fun clear() {
        values.clear(KEY)
    }

    companion object {
        const val KEY: String = "ai.key"

        /** AES-GCM 的 IV 长度（Android Keystore 默认 12 字节）；解密时按同一长度切分。 */
        const val IV_SIZE: Int = 12

        /** CBC/ECB 之类的旧数据可能带别的 IV；这里只接受 GCM 的 12 字节 IV。 */
        fun isSupportedPayload(payload: ByteArray): Boolean = payload.size > IV_SIZE
    }
}
