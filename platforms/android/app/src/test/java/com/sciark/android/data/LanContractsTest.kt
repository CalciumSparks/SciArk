package com.sciark.android.data

import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * M4.3 契约 DTO 的线格式：严格 camelCase、缺省字段可省略、未知字段忽略。
 * 这些测试只覆盖 JSON 层，不碰网络与 Keystore。
 */
class LanContractsTest {

    @Test
    fun beaconEncodesContractFieldsAndStaysUnderLimit() {
        val payload = LanBeaconCodec.encode(
            LanBeacon(
                deviceId = "dev-1",
                name = "书房 Mac",
                account = "me@example.com",
                version = "0.7.0",
                pairPort = 47899,
                projectCount = 3,
            ),
        )
        val text = String(payload, Charsets.UTF_8)
        assertTrue(text.contains("\"proto\":\"sciark-lan@1\""))
        assertTrue(text.contains("\"deviceId\":\"dev-1\""))
        assertTrue(text.contains("\"pairPort\":47899"))
        assertTrue(text.contains("\"projectCount\":3"))
        assertFalse("发现报文不能带项目标题", text.contains("projectTitle"))
        assertTrue(payload.size <= LanContract.MAX_BEACON_BYTES)
    }

    @Test
    fun beaconWithoutAccountOmitsTheKey() {
        val payload = LanBeaconCodec.encode(LanBeacon(deviceId = "dev-2", name = "桌面机", pairPort = 5000))
        val text = String(payload, Charsets.UTF_8)
        assertFalse(text.contains("\"account\""))
        val parsed = LanBeaconCodec.parse(payload)
        assertEquals("dev-2", parsed?.deviceId)
        assertNull(parsed?.account)
    }

    @Test
    fun grantDecodesCamelCaseAndDerivesRoleLabel() {
        val raw = """
            {"grantId":"g-1","projectId":"p-1","projectTitle":"论文","role":"owner",
             "deviceId":"d-1","deviceName":"主机","accountEmail":null,
             "createdAt":"2026-11-29T00:00:00Z","revokedAt":null,"lastSeenAt":"2026-11-29T01:00:00Z"}
        """.trimIndent()
        val grant = LanJson.decodeFromString(LanGrant.serializer(), raw)
        assertEquals("g-1", grant.grantId)
        assertEquals("项目所有者", grant.roleLabel)
        assertFalse(grant.revoked)
        assertNull(grant.accountEmail)

        val encoded = LanJson.encodeToString(LanGrant.serializer(), grant)
        assertTrue(encoded.contains("\"projectTitle\""))
        assertFalse(encoded.contains("project_title"))
    }

    @Test
    fun revokedGrantCarriesTimestampAndLabels() {
        val raw = """{"grantId":"g-2","role":"participant","revokedAt":"2026-11-29T02:00:00Z"}"""
        val grant = LanJson.decodeFromString(LanGrant.serializer(), raw)
        assertTrue(grant.revoked)
        assertEquals("参与者", grant.roleLabel)
    }

    @Test
    fun summaryDecodesCountsAndRecentDrafts() {
        val raw = """
            {"project":{"id":"p-1","title":"物理论文","updatedAt":"2026-11-29T03:00:00Z"},
             "counts":{"papers":12,"drafts":4,"annotations":31,"jobs":2},
             "recentDrafts":[{"title":"第三章","updatedAt":"2026-11-29T03:00:00Z"},
                             {"title":"第二章","updatedAt":"2026-11-28T03:00:00Z"}]}
        """.trimIndent()
        val summary = LanJson.decodeFromString(LanSummary.serializer(), raw)
        assertEquals("物理论文", summary.project.title)
        assertEquals(12, summary.counts.papers)
        assertEquals(31, summary.counts.annotations)
        assertEquals(2, summary.recentDrafts.size)
        assertEquals("第三章", summary.recentDrafts.first().title)
    }

    @Test
    fun auditEventRendersStringAndObjectDetails() {
        val asString = LanJson.decodeFromString(
            LanAuditEvent.serializer(),
            """{"eventId":"e-1","event":"grant.revoked","detail":"g-1"}""",
        )
        assertEquals("g-1", asString.detailText)
        assertEquals("撤销了授权", asString.eventLabel)

        val asObject = LanJson.decodeFromString(
            LanAuditEvent.serializer(),
            """{"eventId":"e-2","event":"invite.created","detail":{"role":"participant"}}""",
        )
        assertTrue(asObject.detailText.contains("participant"))
        assertEquals("生成了邀请码", asObject.eventLabel)
    }

    @Test
    fun pairRequestNestsDeviceAndAccount() {
        val request = LanPairRequest(
            code = "7KQ2M9XA",
            device = LanPairDevice(deviceId = "d-1", name = "手机"),
            account = LanPairAccount(email = "a@b.com", displayName = "Alice"),
        )
        val text = LanJson.encodeToString(LanPairRequest.serializer(), request)
        assertTrue(text.contains("\"code\":\"7KQ2M9XA\""))
        assertTrue(text.contains("\"device\":{\"deviceId\":\"d-1\",\"name\":\"手机\"}"))
        assertTrue(text.contains("\"account\":{\"email\":\"a@b.com\",\"displayName\":\"Alice\"}"))
    }

    @Test
    fun paramsTrimInputsAndClampAuditLimit() {
        val identity = LanParams.saveIdentity("  桌面机  ")
        assertEquals("桌面机", identity["name"]?.jsonPrimitive?.content)

        val audit = LanParams.audit("  p-1  ", 250)
        assertEquals("p-1", audit["projectId"]?.jsonPrimitive?.content)
        assertEquals("200", audit["limit"]?.jsonPrimitive?.content)

        val allProjects = LanParams.grants("   ")
        assertTrue("空项目应为全部授权", allProjects.isEmpty())
    }
}
