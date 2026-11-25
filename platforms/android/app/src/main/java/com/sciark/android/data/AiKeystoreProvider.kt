package com.sciark.android.data

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.GeneralSecurityException
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** Android 侧的唯一入口：SharedPreferences + Android Keystore。 */
object AiKeyStores {
    fun from(context: Context): AiKeyStore = AiKeyStore(
        values = SharedPreferencesAiKeyValueStore(context.applicationContext),
        provider = AndroidKeystoreAiKeyProvider(),
    )
}

/** 密文保存在应用私有 SharedPreferences（键 `ai.key`）。 */
class SharedPreferencesAiKeyValueStore(context: Context) : AiKeyValueStore {
    private val prefs: SharedPreferences =
        context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun get(key: String): String? = prefs.getString(key, null)

    override fun put(key: String, value: String) {
        // 失败（磁盘满等）时同步写返回 false；这里必须让调用方知道密钥其实没保存。
        if (!prefs.edit().putString(key, value).commit()) {
            throw AiKeyException("无法保存 AI 密钥：应用私有存储写入失败。")
        }
    }

    override fun clear(key: String) {
        prefs.edit().remove(key).apply()
    }

    companion object {
        const val PREFS_NAME: String = "sciark-ai"
    }
}

/**
 * Android Keystore 的 AES-256/GCM 适配。alias `sciark-ai-key`。
 *
 * 密钥永远不离开 Keystore；这里只把 IV + 密文交给 [AiKeyStore] 编码。
 * 若设备/模拟器没有可用的 AndroidKeyStore（极少数定制系统或单元测试 JVM），
 * 直接抛出中文错误，绝不退化成明文或软加密。
 */
class AndroidKeystoreAiKeyProvider : AiKeyProvider {
    override val available: Boolean
        get() = try {
            val keyStore = KeyStore.getInstance(ANDROID_KEYSTORE)
            keyStore.load(null)
            true
        } catch (e: Exception) {
            false
        }

    override val unavailableReason: String
        get() = "系统密钥库（Android Keystore）不可用，无法安全保存 AI 密钥；为避免泄露，不会改用明文保存。"

    override fun createCipher(): AiKeyCipher {
        if (!available) throw AiKeyException(unavailableReason)
        val key = try {
            val keyStore = KeyStore.getInstance(ANDROID_KEYSTORE)
            keyStore.load(null)
            val existing = keyStore.getKey(ALIAS, null) as? SecretKey
            existing ?: generateKey()
        } catch (e: AiKeyException) {
            throw e
        } catch (e: GeneralSecurityException) {
            throw AiKeyException("无法读取系统密钥库中的 AI 密钥。", e)
        } catch (e: Exception) {
            throw AiKeyException("无法读取系统密钥库中的 AI 密钥。", e)
        }
        return AndroidAesGcmCipher(key)
    }

    private fun generateKey(): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        generator.init(
            KeyGenParameterSpec.Builder(
                ALIAS,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(KEY_SIZE_BITS)
                .build(),
        )
        return generator.generateKey()
    }

    companion object {
        const val ALIAS: String = "sciark-ai-key"
        const val ANDROID_KEYSTORE: String = "AndroidKeyStore"
        const val TRANSFORMATION: String = "AES/GCM/NoPadding"
        const val KEY_SIZE_BITS: Int = 256
        const val GCM_TAG_BITS: Int = 128
    }
}

private class AndroidAesGcmCipher(private val key: SecretKey) : AiKeyCipher {
    override fun encrypt(plaintext: ByteArray): ByteArray {
        // Android Keystore 默认拒绝调用方提供 IV（randomized encryption required），
        // 因此让 Keystore 生成 12 字节随机 IV，再固定密文格式为 base64(iv || ciphertext)。
        val cipher = Cipher.getInstance(AndroidKeystoreAiKeyProvider.TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val iv = cipher.iv
        if (iv == null || iv.size != AiKeyStore.IV_SIZE) {
            throw AiKeyException("系统密钥库返回了无效的 IV，AI 密钥未保存。")
        }
        return iv + cipher.doFinal(plaintext)
    }

    override fun decrypt(payload: ByteArray): ByteArray {
        if (payload.size <= AiKeyStore.IV_SIZE) {
            throw AiKeyException("已保存的 AI 密钥格式无效，请重新保存。")
        }
        val cipher = Cipher.getInstance(AndroidKeystoreAiKeyProvider.TRANSFORMATION)
        val spec = GCMParameterSpec(
            AndroidKeystoreAiKeyProvider.GCM_TAG_BITS,
            payload,
            0,
            AiKeyStore.IV_SIZE,
        )
        cipher.init(Cipher.DECRYPT_MODE, key, spec)
        return cipher.doFinal(payload, AiKeyStore.IV_SIZE, payload.size - AiKeyStore.IV_SIZE)
    }
}
