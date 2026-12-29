package com.sciark.android.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.Json
import com.sciark.android.ui.formatUpdatedAt

class SharedKmpSmokeTest {
    private val json = Json { ignoreUnknownKeys = true }

    @Test
    fun endpointPolicyMatchesHttpsAndLoopbackRules() {
        assertNull(EndpointPolicy.validateBaseUrl("https://api.openai.com/v1"))
        assertNull(EndpointPolicy.validateBaseUrl("http://127.0.0.1:11434/v1"))
        assertNull(EndpointPolicy.validateBaseUrl("http://[::1]:8080/v1"))
        assertNotNull(EndpointPolicy.validateBaseUrl("http://example.com/v1"))
        assertNotNull(EndpointPolicy.validateBaseUrl("https://user:pass@api.openai.com/v1"))
        assertEquals("https://api.openai.com", EndpointPolicy.originOf("https://api.openai.com:443/v1"))
        assertEquals("http://127.0.0.1:8080", EndpointPolicy.originOf("http://127.0.0.1:8080/chat"))
    }

    @Test
    fun coreContractDeserializesInCommonMain() {
        val raw = """{"id":"1","ok":true,"result":{"version":"1.0.0","contract":1}}"""
        val resp = json.decodeFromString(CoreResponse.serializer(), raw)
        assertTrue(resp.ok)
        assertEquals("1", resp.id)
    }

    @Test
    fun phase21RulesValidateTemplatesAndLoopbackMcp() {
        assertTrue(Phase21Rules.isValidComplianceTemplate("nature"))
        assertTrue(Phase21Rules.isValidComplianceTemplate("cn-thesis"))
        assertFalse(Phase21Rules.isValidComplianceTemplate("unknown-journal"))
        assertTrue(Phase21Rules.isAllowedMcpEndpoint("http://127.0.0.1:8765"))
        assertTrue(Phase21Rules.isAllowedMcpEndpoint("stdio://sciark-mcp"))
        assertFalse(Phase21Rules.isAllowedMcpEndpoint("https://evil.example/mcp"))
    }

    @Test
    fun formatUpdatedAtIsAvailableAcrossTargets() {
        assertEquals("时间未知", formatUpdatedAt(""))
        assertTrue(formatUpdatedAt("2025-01-15T10:00:00Z").isNotBlank())
    }
}
