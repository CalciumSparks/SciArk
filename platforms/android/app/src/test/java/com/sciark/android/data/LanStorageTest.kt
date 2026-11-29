package com.sciark.android.data

import java.util.Base64
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** 配对密钥保管、配对记录与本地身份缓存。 */
class LanStorageTest {

    private class MapStore : LanKeyValueStore {
        val map = linkedMapOf<String, String>()
        override fun get(key: String): String? = map[key]
        override fun put(key: String, value: String) {
            map[key] = value
        }

        override fun remove(key: String) {
            map.remove(key)
        }
    }

    /** 仅用于测试的置换密码；生产路径是 Android Keystore AES/GCM。 */
    private class XorCipher : LanSecretCipher {
        override fun encrypt(plain: ByteArray): ByteArray =
            ByteArray(LanSecretVault.IV_SIZE) { 7 } + plain.map { (it.toInt() xor 0x5a).toByte() }.toByteArray()

        override fun decrypt(stored: ByteArray): ByteArray =
            stored.drop(LanSecretVault.IV_SIZE).map { (it.toInt() xor 0x5a).toByte() }.toByteArray()
    }

    private class FakeCiphers(override val available: Boolean = true) : LanSecretCipherFactory {
        override val unavailableReason: String = "测试环境没有可用 Keystore。"
        override fun cipherFor(grantId: String): LanSecretCipher = XorCipher()
    }

    private val secret = ByteArray(LanSecretVault.SECRET_BYTES) { (it * 3 + 1).toByte() }

    @Test
    fun vaultRoundTripsSecretWithoutPersistingPlaintext() {
        val values = MapStore()
        val vault = LanSecretVault(values, FakeCiphers())
        vault.save("g-1", secret)
        assertTrue(vault.has("g-1"))
        assertArrayEquals(secret, vault.load("g-1"))

        val stored = values.map.getValue("secret.g-1")
        assertNotEquals(Base64.getEncoder().encodeToString(secret), stored)
        assertFalse("密文里不应出现明文密钥", stored.contains(secret.joinToString("")))
        vault.delete("g-1")
        assertFalse(vault.has("g-1"))
    }

    @Test
    fun vaultRejectsSecretWithWrongLength() {
        val vault = LanSecretVault(MapStore(), FakeCiphers())
        try {
            vault.save("g-1", ByteArray(LanSecretVault.SECRET_BYTES - 1))
            fail("31 字节的密钥必须被拒绝")
        } catch (error: LanVaultException) {
            assertTrue(error.message.orEmpty().contains("32"))
        }
    }

    @Test
    fun vaultReportsMissingSecretInChinese() {
        val vault = LanSecretVault(MapStore(), FakeCiphers())
        try {
            vault.load("g-missing")
            fail("缺失的密钥必须报错")
        } catch (error: LanVaultException) {
            assertTrue(error.message.orEmpty().contains("重新加入"))
        }
    }

    @Test
    fun vaultWithoutKeystoreRefusesToSave() {
        val vault = LanSecretVault(MapStore(), FakeCiphers(available = false))
        assertFalse(vault.available)
        try {
            vault.save("g-1", secret)
            fail("Keystore 不可用时不能保存密钥")
        } catch (error: LanVaultException) {
            assertEquals("测试环境没有可用 Keystore。", error.message)
        }
    }

    @Test
    fun pairStoreIndexesAndMarksReads() {
        val values = MapStore()
        val pairs = LanPairStore(values)
        pairs.save(
            LanPairing(
                grantId = "g-1",
                projectId = "p-1",
                projectTitle = "论文",
                host = "192.168.1.20",
                pairPort = 47899,
                hostDeviceId = "host-1",
                hostName = "桌面机",
            ),
        )
        pairs.save(LanPairing(grantId = "g-2", projectId = "p-2"))
        assertEquals(2, pairs.all().size)
        assertEquals("论文", pairs.find("g-1")?.projectTitle)
        assertNull(pairs.find("g-3"))

        pairs.markRead("g-1", "2026-11-29T00:00:00Z")
        assertEquals("2026-11-29T00:00:00Z", pairs.find("g-1")?.lastReadAt)
        pairs.delete("g-1")
        assertNull(pairs.find("g-1"))
        assertEquals(1, pairs.all().size)
    }

    @Test
    fun identityCacheKeepsDeviceIdAcrossLoads() {
        val values = MapStore()
        var created = 0
        val cache = LanIdentityCache(
            values = values,
            deviceIdFactory = { "device-${++created}" },
            now = { "2026-11-29T00:00:00Z" },
        )
        val first = cache.load()
        val second = cache.load()
        assertEquals("device-1", first.deviceId)
        assertEquals(first.deviceId, second.deviceId)
        assertEquals(1, created)

        cache.updateName("  手机  ")
        assertEquals("手机", cache.load().name)

        cache.updateAccount("me@example.com", "Alice")
        assertEquals("Alice", cache.load().accountLabel)
        cache.clearAccount()
        assertFalse(cache.load().hasAccount)
    }
}
