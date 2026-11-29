package com.sciark.android.data

import com.sciark.android.data.LocalHttpStub.StubRequest
import com.sciark.android.data.LocalHttpStub.StubResponse
import java.util.Base64
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * 配对与只读摘要走真实的 socket 与 HTTP/1.1 解析，服务端用 [LocalHttpStub]。
 * 只覆盖 Android 侧行为：加入顺序、错误映射、签名头、密钥落库。
 */
class LanServicesTest {

    private class FakeStore : LanKeyValueStore {
        val map = linkedMapOf<String, String>()
        override fun get(key: String): String? = map[key]
        override fun put(key: String, value: String) {
            map[key] = value
        }

        override fun remove(key: String) {
            map.remove(key)
        }
    }

    private class FakeCiphers : LanSecretCipherFactory {
        override val available: Boolean = true
        override val unavailableReason: String = ""
        override fun cipherFor(grantId: String): LanSecretCipher = object : LanSecretCipher {
            override fun encrypt(plain: ByteArray): ByteArray =
                ByteArray(LanSecretVault.IV_SIZE) { 1 } + plain.map { (it.toInt() xor 0x33).toByte() }.toByteArray()

            override fun decrypt(stored: ByteArray): ByteArray =
                stored.drop(LanSecretVault.IV_SIZE).map { (it.toInt() xor 0x33).toByte() }.toByteArray()
        }
    }

    private val secret = ByteArray(LanSecretVault.SECRET_BYTES) { (it + 1).toByte() }
    private val encodedSecret = Base64.getEncoder().encodeToString(secret)

    private fun peer(port: Int) = LanPeer(
        deviceId = "host-1",
        name = "桌面机",
        account = null,
        version = "0.7.0",
        pairPort = port,
        projectCount = 2,
        host = "127.0.0.1",
        lastSeen = 0L,
    )

    @Test
    fun pairStoresSecretAndPairingAfterCoreImport() {
        val stub = LocalHttpStub {
            StubResponse(
                body = """
                    {"grantId":"g-1","projectId":"p-1","projectTitle":"论文","role":"participant",
                     "hostDevice":{"deviceId":"host-1","name":"桌面机"},"secret":"$encodedSecret"}
                """.trimIndent(),
            )
        }.start()
        try {
            val values = FakeStore()
            val vault = LanSecretVault(values, FakeCiphers())
            val pairs = LanPairStore(values)
            var imported: LanImportGrantParams? = null
            val service = LanPairingService(
                vault = vault,
                pairs = pairs,
                importGrant = { params ->
                    imported = params
                    LanGrant(
                        grantId = "g-1",
                        projectId = "p-1",
                        projectTitle = "论文",
                        role = "participant",
                        deviceId = "host-1",
                        deviceName = "桌面机",
                    )
                },
                clockText = { "2026-11-29T00:00:00Z" },
            )

            val pairing = service.pair(
                peer = peer(stub.port),
                rawCode = "7kq2 m9xa",
                identity = LanLocalIdentity(deviceId = "dev-1", name = "手机"),
            )

            assertEquals("g-1", pairing.grantId)
            assertEquals("p-1", imported?.projectId)
            assertEquals("participant", imported?.grant?.role)
            assertNotNull(pairs.find("g-1"))
            assertArrayEquals(secret, vault.load("g-1"))
            val request = stub.requests.single()
            assertEquals("POST", request.method)
            assertEquals("/sciark-lan/v1/pair", request.path)
            assertTrue(request.body.contains("\"code\":\"7KQ2M9XA\""))
            assertTrue(request.body.contains("\"deviceId\":\"dev-1\""))
        } finally {
            stub.close()
        }
    }

    @Test
    fun expiredInviteMapsToChineseAndLeavesNoState() {
        val stub = LocalHttpStub { StubResponse(status = 400, body = """{"error":"invite code expired"}""") }.start()
        try {
            val values = FakeStore()
            val vault = LanSecretVault(values, FakeCiphers())
            val pairs = LanPairStore(values)
            val service = LanPairingService(
                vault = vault,
                pairs = pairs,
                importGrant = { error("不应导入") },
            )
            try {
                service.pair(peer(stub.port), "7KQ2M9XA", LanLocalIdentity(deviceId = "dev-1", name = "手机"))
                fail("过期邀请码必须失败")
            } catch (error: LanPeerException) {
                assertTrue(error.message.orEmpty().contains("已过期"))
            }
            assertFalse(vault.has("g-1"))
            assertTrue(pairs.all().isEmpty())
        } finally {
            stub.close()
        }
    }

    @Test
    fun coreImportFailureRollsBackSecret() {
        val stub = LocalHttpStub {
            StubResponse(body = """{"grantId":"g-1","projectId":"p-1","projectTitle":"论文","secret":"$encodedSecret"}""")
        }.start()
        try {
            val values = FakeStore()
            val vault = LanSecretVault(values, FakeCiphers())
            val pairs = LanPairStore(values)
            val service = LanPairingService(
                vault = vault,
                pairs = pairs,
                importGrant = { throw CoreException("unknown_method", "unknown method: lan.importGrant") },
            )
            try {
                service.pair(peer(stub.port), "7KQ2M9XA", LanLocalIdentity(deviceId = "dev-1", name = "手机"))
                fail("内核拒绝导入时必须失败")
            } catch (error: LanPeerException) {
                assertTrue(error.message.orEmpty().contains("0.14.0"))
            }
            assertFalse("内核失败后不能留下密钥", vault.has("g-1"))
            assertTrue(pairs.all().isEmpty())
        } finally {
            stub.close()
        }
    }

    @Test
    fun invalidCodeFailsBeforeAnyNetworkRequest() {
        val stub = LocalHttpStub { StubResponse(body = "{}") }.start()
        try {
            val service = LanPairingService(
                vault = LanSecretVault(FakeStore(), FakeCiphers()),
                pairs = LanPairStore(FakeStore()),
                importGrant = { error("不应导入") },
            )
            try {
                service.pair(peer(stub.port), "NOPE", LanLocalIdentity(deviceId = "dev-1", name = "手机"))
                fail("非法邀请码必须在本地被拒绝")
            } catch (error: LanPeerException) {
                assertTrue(error.message.orEmpty().contains("8 位"))
            }
            assertTrue(stub.requests.isEmpty())
        } finally {
            stub.close()
        }
    }

    @Test
    fun summarySignsGetAndMarksLastRead() {
        val fixedNow = 1_764_000_000L
        var captured: StubRequest? = null
        val stub = LocalHttpStub { request ->
            captured = request
            StubResponse(
                body = """
                    {"project":{"id":"p-1","title":"论文","updatedAt":"2026-11-29T00:00:00Z"},
                     "counts":{"papers":12,"drafts":4,"annotations":31,"jobs":2},
                     "recentDrafts":[{"title":"第三章","updatedAt":"2026-11-29T00:00:00Z"}]}
                """.trimIndent(),
            )
        }.start()
        try {
            val values = FakeStore()
            val vault = LanSecretVault(values, FakeCiphers())
            val pairs = LanPairStore(values)
            vault.save("g-1", secret)
            pairs.save(
                LanPairing(
                    grantId = "g-1",
                    projectId = "p-1",
                    projectTitle = "论文",
                    host = "127.0.0.1",
                    pairPort = stub.port,
                    hostDeviceId = "host-1",
                    hostName = "桌面机",
                    pairedAt = "2026-11-29T00:00:00Z",
                ),
            )
            val service = LanSummaryService(
                client = LanPeerClient(nowSeconds = { fixedNow }),
                vault = vault,
                pairs = pairs,
                clockText = { "2026-11-29T00:10:00Z" },
            )

            val summary = service.load("g-1")

            assertEquals("论文", summary.project.title)
            assertEquals(31, summary.counts.annotations)
            assertEquals(1, summary.recentDrafts.size)
            assertEquals("2026-11-29T00:10:00Z", pairs.find("g-1")?.lastReadAt)

            val request = captured!!
            assertEquals("GET", request.method)
            assertEquals("/sciark-lan/v1/summary", request.path)
            assertEquals("g-1", request.header("X-SciArk-Grant"))
            assertEquals(fixedNow.toString(), request.header("X-SciArk-Timestamp"))
            assertEquals(
                // Windows 宿主按含查询串的 target 验签；这是客户端首选变体。
                LanSigning.signature(secret, "g-1", fixedNow, "GET", "/sciark-lan/v1/summary?projectId=p-1"),
                request.header("X-SciArk-Signature"),
            )
        } finally {
            stub.close()
        }
    }

    @Test
    fun revokedSummaryMapsToChinese() {
        val stub = LocalHttpStub { StubResponse(status = 401, body = """{"error":"grant revoked"}""") }.start()
        try {
            val values = FakeStore()
            val vault = LanSecretVault(values, FakeCiphers())
            val pairs = LanPairStore(values)
            vault.save("g-1", secret)
            pairs.save(
                LanPairing(
                    grantId = "g-1",
                    projectId = "p-1",
                    host = "127.0.0.1",
                    pairPort = stub.port,
                ),
            )
            val service = LanSummaryService(
                client = LanPeerClient(nowSeconds = { 1_764_000_000L }),
                vault = vault,
                pairs = pairs,
            )
            try {
                service.load("g-1")
                fail("撤销的授权必须失败")
            } catch (error: LanPeerException) {
                assertTrue(error.message.orEmpty().contains("撤销"))
            }
        } finally {
            stub.close()
        }
    }

    @Test
    fun summaryFallsBackToPathOnlySignature() {
        val fixedNow = 1_764_000_000L
        val seen = mutableListOf<StubRequest>()
        val pathOnly = LanSigning.signature(secret, "g-1", fixedNow, "GET", "/sciark-lan/v1/summary")
        val stub = LocalHttpStub { request ->
            seen += request
            if (request.header("X-SciArk-Signature") != pathOnly) {
                StubResponse(status = 401, body = """{"error":"bad signature"}""")
            } else {
                StubResponse(
                    body = """{"project":{"id":"p-1","title":"论文","updatedAt":"2026-11-29T00:00:00Z"},
                        "counts":{"papers":1,"drafts":0,"annotations":0,"jobs":0},"recentDrafts":[]}""",
                )
            }
        }.start()
        try {
            val values = FakeStore()
            val vault = LanSecretVault(values, FakeCiphers())
            val pairs = LanPairStore(values)
            vault.save("g-1", secret)
            pairs.save(
                LanPairing(
                    grantId = "g-1",
                    projectId = "p-1",
                    host = "127.0.0.1",
                    pairPort = stub.port,
                ),
            )
            val service = LanSummaryService(
                client = LanPeerClient(nowSeconds = { fixedNow }),
                vault = vault,
                pairs = pairs,
            )

            val summary = service.load("g-1")

            assertEquals("论文", summary.project.title)
            assertEquals(2, seen.size)
            assertEquals(pathOnly, seen.last().header("X-SciArk-Signature"))
        } finally {
            stub.close()
        }
    }
}
