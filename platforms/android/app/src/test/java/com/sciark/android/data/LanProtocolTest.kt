package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 发现报文、配对码、签名与对等端表的行为。
 * 全部在 JVM 上跑，不依赖 Android 网络栈。
 */
class LanProtocolTest {

    private val secret = ByteArray(32) { it.toByte() }

    @Test
    fun signingPayloadMatchesContractLayout() {
        val payload = LanSigning.payload("g-1", 1_764_000_000L, "get", "/sciark-lan/v1/summary")
        assertEquals("g-1\n1764000000\nGET\n/sciark-lan/v1/summary", payload)
    }

    @Test
    fun hmacMatchesKnownVector() {
        val mac = LanSigning.hmacSha256("key".toByteArray(), "The quick brown fox jumps over the lazy dog")
        assertEquals(
            "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8",
            LanSigning.hex(mac),
        )
    }

    @Test
    fun summaryHeadersCarryGrantTimestampAndSignature() {
        val headers = LanSigning.summaryHeaders("g-1", secret, 1_764_000_000L)
        assertEquals("g-1", headers["X-SciArk-Grant"])
        assertEquals("1764000000", headers["X-SciArk-Timestamp"])
        assertEquals(
            LanSigning.signature(secret, "g-1", 1_764_000_000L, "GET", "/sciark-lan/v1/summary"),
            headers["X-SciArk-Signature"],
        )
        assertTrue(headers.getValue("X-SciArk-Signature").matches(Regex("[0-9a-f]{64}")))
    }

    @Test
    fun timestampWindowIsInclusiveAtThreeHundredSeconds() {
        assertTrue(LanSigning.isFresh(1_000L, 1_300L))
        assertFalse(LanSigning.isFresh(1_000L, 1_301L))
        assertTrue(LanSigning.isFresh(1_300L, 1_000L))
        assertFalse(LanSigning.isFresh(1_000L, 900L, windowSeconds = 99L))
    }

    @Test
    fun joinCodesNormalizeSpacesDashesAndCase() {
        assertEquals("7KQ2M9XA", LanJoinCodes.normalize(" 7kq2-m9xa "))
        assertEquals("ABCDEFGH", LanJoinCodes.normalize("abcd efgh"))
        assertNull(LanJoinCodes.normalize("7KQ2M9X0"))
        assertNull(LanJoinCodes.normalize("7KQ2M9X"))
        assertNull(LanJoinCodes.normalize("7KQ2M9XI"))
    }

    @Test
    fun beaconParseRejectsForeignProtocolAndIncompletePayload() {
        assertNull(LanBeaconCodec.parse("""{"proto":"other","deviceId":"d","name":"n"}""".toByteArray()))
        assertNull(LanBeaconCodec.parse("""{"proto":"sciark-lan@1","deviceId":"d","name":""}""".toByteArray()))
        assertNull(LanBeaconCodec.parse(ByteArray(LanContract.MAX_BEACON_BYTES + 1) { 'a'.code.toByte() }))
        assertNull(LanBeaconCodec.parse("not-json".toByteArray()))
    }

    @Test
    fun peerRegistryIgnoresSelfAndCapsEntries() {
        val registry = LanPeerRegistry()
        registry.setSelfDeviceId("self")
        assertFalse(
            registry.observe(
                LanBeacon(deviceId = "self", name = "本机", pairPort = 5000),
                host = "127.0.0.1",
                now = 1_000L,
            ),
        )
        assertTrue(
            registry.observe(
                LanBeacon(deviceId = "peer-1", name = "桌面机", pairPort = 5000),
                host = "192.168.1.20",
                now = 1_000L,
            ),
        )
        repeat(LanContract.MAX_DISCOVERED_PEERS + 8) { index ->
            registry.observe(
                LanBeacon(deviceId = "peer-x$index", name = "n$index", pairPort = 5000),
                host = "192.168.1.$index",
                now = 1_000L,
            )
        }
        assertEquals(LanContract.MAX_DISCOVERED_PEERS, registry.snapshot(1_000L).size)
    }

    @Test
    fun peerExpiresFifteenSecondsAfterLastBeacon() {
        val registry = LanPeerRegistry()
        registry.observe(
            LanBeacon(deviceId = "peer-1", name = "桌面机", pairPort = 5000),
            host = "192.168.1.20",
            now = 1_000L,
        )
        assertEquals(1, registry.snapshot(15_999L).size)
        assertTrue(registry.snapshot(16_000L).isEmpty())
    }

    @Test
    fun androidTransportBindsTheConfiguredPort() {
        val probe = java.net.DatagramSocket(0)
        val freePort = probe.localPort
        probe.close()
        val channel = AndroidLanUdpTransport(port = freePort).open()
        try {
            assertNull("没有报文时应按超时返回 null", channel.receive(50))
        } finally {
            channel.close()
        }
    }

    @Test
    fun peerLabelsDescribeHostAndCapability() {
        val peer = LanPeer(
            deviceId = "peer-1",
            name = "桌面机",
            account = "me@example.com",
            version = "0.7.0",
            pairPort = 47899,
            projectCount = 2,
            host = "192.168.1.20",
            lastSeen = 1_000L,
        )
        assertTrue(peer.canHost)
        assertEquals("192.168.1.20:47899", peer.hostLabel)
        assertEquals("me@example.com", peer.accountLabel)
        assertFalse(peer.copy(pairPort = 0).canHost)
    }
}
