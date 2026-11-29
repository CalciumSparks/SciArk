package com.sciark.android.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import kotlinx.serialization.Serializable
import java.security.KeyStore
import java.util.Base64
import java.util.UUID
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

// ── 通用 key/value 存储 ───────────────────────────────────────────────────────

class LanStorageException(message: String, cause: Throwable? = null) : Exception(message, cause)

interface LanKeyValueStore {
    fun get(key: String): String?
    fun put(key: String, value: String)
    fun remove(key: String)
}

/** 生产实现：prefs `sciark-lan` 只放非机密元数据与 Keystore 封装后的密文。 */
class SharedPreferencesLanStore(context: Context) : LanKeyValueStore {
    private val preferences = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override fun get(key: String): String? = preferences.getString(key, null)

    override fun put(key: String, value: String) {
        if (!preferences.edit().putString(key, value).commit()) {
            throw LanStorageException("无法写入局域网协作数据（$key）。")
        }
    }

    override fun remove(key: String) {
        if (!preferences.edit().remove(key).commit()) {
            throw LanStorageException("无法清除局域网协作数据（$key）。")
        }
    }

    private companion object {
        const val PREFS_NAME = "sciark-lan"
    }
}

// ── 配对密钥保管 ──────────────────────────────────────────────────────────────

class LanVaultException(message: String, cause: Throwable? = null) : Exception(message, cause)

interface LanSecretCipher {
    fun encrypt(plain: ByteArray): ByteArray
    fun decrypt(stored: ByteArray): ByteArray
}

interface LanSecretCipherFactory {
    val available: Boolean
    val unavailableReason: String

    /** 每个授权一个 Keystore 别名：`lan-grant-<grantId>`。 */
    fun cipherFor(grantId: String): LanSecretCipher
}

interface LanSecretStore {
    val available: Boolean
    val unavailableReason: String

    fun has(grantId: String): Boolean
    fun save(grantId: String, secret: ByteArray)
    fun load(grantId: String): ByteArray
    fun delete(grantId: String)
}

/**
 * 32 字节配对密钥的本地保管。
 *
 * 密钥本身只经 [LanSecretCipher]（Android Keystore AES/GCM）加密后写入 prefs；
 * 明文 secret 不落盘、不进日志、不进共享内核，也不通过 Compose 状态传递。
 */
class LanSecretVault(
    private val values: LanKeyValueStore,
    private val ciphers: LanSecretCipherFactory,
) : LanSecretStore {

    override val available: Boolean get() = ciphers.available

    override val unavailableReason: String get() = ciphers.unavailableReason

    override fun has(grantId: String): Boolean = values.get(key(grantId)) != null

    override fun save(grantId: String, secret: ByteArray) {
        require(grantId.isNotBlank()) { "授权标识不能为空" }
        if (secret.size != SECRET_BYTES) throw LanVaultException("配对密钥必须是 $SECRET_BYTES 字节（实际 ${secret.size} 字节）。")
        if (!ciphers.available) throw LanVaultException(ciphers.unavailableReason)
        val sealed = try {
            ciphers.cipherFor(grantId).encrypt(secret)
        } catch (error: Exception) {
            throw LanVaultException("无法用本机 Keystore 保存配对密钥：${error.message ?: "未知错误"}", error)
        }
        if (sealed.size <= IV_SIZE) throw LanVaultException("Keystore 返回的密文不完整。")
        values.put(key(grantId), Base64.getEncoder().encodeToString(sealed))
    }

    override fun load(grantId: String): ByteArray {
        val stored = values.get(key(grantId))
            ?: throw LanVaultException("本机没有保存这条授权的配对密钥，请重新加入。")
        val sealed = try {
            Base64.getDecoder().decode(stored)
        } catch (error: IllegalArgumentException) {
            throw LanVaultException("本机保存的配对密钥已损坏，请重新加入。", error)
        }
        if (sealed.size <= IV_SIZE) throw LanVaultException("本机保存的配对密钥已损坏，请重新加入。")
        val plain = try {
            ciphers.cipherFor(grantId).decrypt(sealed)
        } catch (error: Exception) {
            throw LanVaultException("配对密钥无法解密（Keystore 密钥可能已被移除），请重新加入。", error)
        }
        if (plain.size != SECRET_BYTES) throw LanVaultException("解密后的配对密钥长度异常，请重新加入。")
        return plain
    }

    override fun delete(grantId: String) {
        values.remove(key(grantId))
    }

    private fun key(grantId: String): String = PREFIX + grantId.trim()

    companion object {
        const val SECRET_BYTES = 32
        const val IV_SIZE = 12
        private const val PREFIX = "secret."
    }
}

// ── 配对元数据（非机密；密钥不在这里） ───────────────────────────────────────

@Serializable
data class LanPairing(
    val grantId: String = "",
    val projectId: String = "",
    val projectTitle: String = "",
    val role: String = LanContract.ROLE_PARTICIPANT,
    val host: String = "",
    val pairPort: Int = 0,
    val hostDeviceId: String = "",
    val hostName: String = "",
    val peerDeviceId: String = "",
    val accountEmail: String? = null,
    val pairedAt: String = "",
    val lastReadAt: String? = null,
) {
    val hasSecret: Boolean get() = grantId.isNotBlank()

    val hostLabel: String get() = if (host.isBlank()) "未知地址" else "$host:$pairPort"
}

@Serializable
private data class LanPairingIndex(val ids: List<String> = emptyList())

/**
 * 本机保存的授权连接信息。共享内核有 `lan.grants` 作为权威记录，但内核不保存
 * 对端地址与端口（非机密但属于设备本地网络细节），所以这里补上地址，密钥另外进 Keystore。
 */
class LanPairStore(private val values: LanKeyValueStore) {

    fun all(): List<LanPairing> {
        val index = readIndex()
        return index.ids.mapNotNull { id ->
            values.get(ITEM_PREFIX + id)?.let { raw ->
                runCatching { LanJson.decodeFromString(LanPairing.serializer(), raw) }.getOrNull()
            }
        }.sortedWith(compareByDescending<LanPairing> { it.pairedAt }.thenBy { it.projectTitle })
    }

    fun find(grantId: String): LanPairing? {
        val raw = values.get(ITEM_PREFIX + grantId.trim()) ?: return null
        return runCatching { LanJson.decodeFromString(LanPairing.serializer(), raw) }.getOrNull()
    }

    fun save(pairing: LanPairing) {
        val grantId = pairing.grantId.trim()
        if (grantId.isEmpty()) throw LanStorageException("无法保存没有 grantId 的授权连接信息。")
        values.put(ITEM_PREFIX + grantId, LanJson.encodeToString(LanPairing.serializer(), pairing))
        val ids = readIndex().ids.toMutableList()
        if (grantId !in ids) ids.add(0, grantId)
        writeIndex(ids)
    }

    fun delete(grantId: String) {
        values.remove(ITEM_PREFIX + grantId.trim())
        writeIndex(readIndex().ids.filterNot { it == grantId.trim() })
    }

    fun markRead(grantId: String, at: String) {
        val existing = find(grantId) ?: return
        save(existing.copy(lastReadAt = at))
    }

    private fun readIndex(): LanPairingIndex {
        val raw = values.get(INDEX_KEY) ?: return LanPairingIndex()
        return runCatching { LanJson.decodeFromString(LanPairingIndex.serializer(), raw) }.getOrDefault(LanPairingIndex())
    }

    private fun writeIndex(ids: List<String>) {
        values.put(INDEX_KEY, LanJson.encodeToString(LanPairingIndex.serializer(), LanPairingIndex(ids)))
    }

    private companion object {
        const val INDEX_KEY = "pairing.index"
        const val ITEM_PREFIX = "pairing."
    }
}

// ── 本机身份缓存（公告需要同步读取） ──────────────────────────────────────────

@Serializable
data class LanLocalIdentity(
    val deviceId: String = "",
    val name: String = "SciArk",
    val accountEmail: String = "",
    val accountDisplayName: String = "",
    val updatedAt: String = "",
) {
    val hasAccount: Boolean get() = accountEmail.isNotBlank()
    val accountLabel: String get() = accountDisplayName.ifBlank { accountEmail }
}

/**
 * 内核 `lan.identity` 是权威来源；这里缓存一份供发现广播同步读取。
 * 首次运行生成随机 deviceId，之后保持不变，直到应用数据被清除。
 */
class LanIdentityCache(
    private val values: LanKeyValueStore,
    private val deviceIdFactory: () -> String = { UUID.randomUUID().toString() },
    private val now: () -> String = { com.sciark.android.data.isoNow() },
) {

    fun load(): LanLocalIdentity {
        val raw = values.get(KEY)
        val cached = raw?.let {
            runCatching { LanJson.decodeFromString(LanLocalIdentity.serializer(), it) }.getOrNull()
        }
        if (cached != null && cached.deviceId.isNotBlank()) return cached
        val created = LanLocalIdentity(
            deviceId = deviceIdFactory(),
            name = DEFAULT_NAME,
            updatedAt = now(),
        )
        values.put(KEY, LanJson.encodeToString(LanLocalIdentity.serializer(), created))
        return created
    }

    fun save(identity: LanLocalIdentity) {
        val deviceId = identity.deviceId.ifBlank { load().deviceId }
        values.put(KEY, LanJson.encodeToString(LanLocalIdentity.serializer(), identity.copy(deviceId = deviceId)))
    }

    fun updateName(name: String): LanLocalIdentity = load().copy(name = name.trim(), updatedAt = now()).also(::save)

    fun updateAccount(email: String, displayName: String): LanLocalIdentity =
        load().copy(accountEmail = email.trim(), accountDisplayName = displayName.trim(), updatedAt = now()).also(::save)

    fun clearAccount(): LanLocalIdentity = load().copy(accountEmail = "", accountDisplayName = "", updatedAt = now()).also(::save)

    private companion object {
        const val KEY = "identity"
        const val DEFAULT_NAME = "SciArk"
    }
}

/** ISO-8601 UTC 秒级时间戳，与内核记录的格式一致。 */
internal fun isoNow(): String = java.time.format.DateTimeFormatter.ISO_INSTANT.format(java.time.Instant.now())

// ── Android 生产装配 ──────────────────────────────────────────────────────────

class AndroidLanKeystoreCiphers : LanSecretCipherFactory {

    private val keyStore: KeyStore? by lazy {
        runCatching { KeyStore.getInstance("AndroidKeyStore").apply { load(null) } }.getOrNull()
    }

    override val available: Boolean get() = keyStore != null

    override val unavailableReason: String
        get() = "本机 Android Keystore 不可用，配对密钥无法安全保存。"

    override fun cipherFor(grantId: String): LanSecretCipher {
        val trimmed = grantId.trim()
        if (trimmed.isEmpty()) throw LanVaultException("授权标识不能为空。")
        if (!available) throw LanVaultException(unavailableReason)
        return AndroidLanSecretCipher(ALIAS_PREFIX + trimmed) { keyStore!! }
    }

    private companion object {
        /** 每条 grant 独立密钥别名；卸载应用即随 Keystore 一起失效。 */
        const val ALIAS_PREFIX = "lan-grant-"
    }
}

private class AndroidLanSecretCipher(
    private val alias: String,
    private val keyStoreProvider: () -> KeyStore,
) : LanSecretCipher {

    override fun encrypt(plain: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, secretKey())
        val ciphertext = cipher.doFinal(plain)
        val iv = cipher.iv
        if (iv.size != LanSecretVault.IV_SIZE) throw LanVaultException("Keystore 生成的 IV 长度异常。")
        return iv + ciphertext
    }

    override fun decrypt(stored: ByteArray): ByteArray {
        if (stored.size <= LanSecretVault.IV_SIZE) throw LanVaultException("配对密钥密文不完整。")
        val iv = stored.copyOfRange(0, LanSecretVault.IV_SIZE)
        val ciphertext = stored.copyOfRange(LanSecretVault.IV_SIZE, stored.size)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, secretKey(), GCMParameterSpec(128, iv))
        return cipher.doFinal(ciphertext)
    }

    @Synchronized
    private fun secretKey(): SecretKey {
        val keyStore = keyStoreProvider()
        val existing = keyStore.getKey(alias, null)
        if (existing is SecretKey) return existing
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .setRandomizedEncryptionRequired(true)
                .build(),
        )
        return generator.generateKey()
    }

    private companion object {
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val ALIAS_PREFIX = "lan-grant-"
    }
}

/** Android 侧装配：prefs + Keystore 保管 + 配对元数据 + 身份缓存。 */
class LanAndroidStores(
    val values: LanKeyValueStore,
    val ciphers: LanSecretCipherFactory,
) {
    val vault: LanSecretVault = LanSecretVault(values, ciphers)
    val pairs: LanPairStore = LanPairStore(values)
    val identity: LanIdentityCache = LanIdentityCache(values)

    companion object {
        fun from(context: Context): LanAndroidStores = LanAndroidStores(
            values = SharedPreferencesLanStore(context.applicationContext),
            ciphers = AndroidLanKeystoreCiphers(),
        )
    }
}
