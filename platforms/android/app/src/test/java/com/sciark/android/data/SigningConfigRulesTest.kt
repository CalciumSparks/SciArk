package com.sciark.android.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SigningConfigRulesTest {

    private val complete = mapOf(
        "SCIARK_KEYSTORE_PATH" to "/secret/release.keystore",
        "SCIARK_KEYSTORE_PASSWORD" to "store-secret",
        "SCIARK_KEY_ALIAS" to "sciark",
        "SCIARK_KEY_PASSWORD" to "key-secret",
    )

    @Test
    fun `all four env vars configured reports signed release`() {
        val status = SigningConfigRules.status(complete)
        assertTrue(status.configured)
        assertTrue(status.missingKeys.isEmpty())
        assertEquals(SigningConfigRules.STATUS_CONFIGURED, status.statusLine)
        assertEquals("signed-release-configured", status.statusLine)
    }

    @Test
    fun `empty env defaults to unsigned and lists all missing keys`() {
        val status = SigningConfigRules.status(emptyMap())
        assertFalse(status.configured)
        assertEquals(SigningConfigRules.STATUS_UNSIGNED, status.statusLine)
        assertEquals("unsigned-release-default", status.statusLine)
        assertEquals(SigningConfigRules.requiredKeys, status.missingKeys)
        assertEquals(4, status.missingKeys.size)
    }

    @Test
    fun `partially configured env only lists the missing keys`() {
        val env = complete - "SCIARK_KEY_PASSWORD"
        val status = SigningConfigRules.status(env)
        assertFalse(status.configured)
        assertEquals(SigningConfigRules.STATUS_UNSIGNED, status.statusLine)
        assertEquals(listOf("SCIARK_KEY_PASSWORD"), status.missingKeys)
    }

    @Test
    fun `blank values count as missing`() {
        val env = complete + ("SCIARK_KEY_ALIAS" to "   ") + ("SCIARK_KEYSTORE_PATH" to "")
        val status = SigningConfigRules.status(env)
        assertFalse(status.configured)
        assertEquals(listOf("SCIARK_KEYSTORE_PATH", "SCIARK_KEY_ALIAS"), status.missingKeys)
    }

    @Test
    fun `report and detail never print secret values`() {
        val status = SigningConfigRules.status(complete)
        val report = SigningConfigRules.report(complete)
        val unsignedReport = SigningConfigRules.report(complete - "SCIARK_KEY_PASSWORD")
        val secrets = listOf("/secret/release.keystore", "store-secret", "key-secret", "sciark")
        (listOf(status.detail, report) + listOf(SigningConfigRules.status(emptyMap()).detail, unsignedReport))
            .forEach { text ->
                secrets.forEach { secret -> assertFalse(text.contains(secret)) }
            }
        assertTrue(report.contains("status=signed-release-configured"))
        assertTrue(report.contains("configured=true"))
        assertTrue(report.contains("missing="))
        assertTrue(unsignedReport.contains("status=unsigned-release-default"))
        assertTrue(unsignedReport.contains("missing=SCIARK_KEY_PASSWORD"))
    }

    @Test
    fun `isPresent trims whitespace and reuses the same four keys`() {
        assertTrue(SigningConfigRules.isPresent(complete, "SCIARK_KEY_ALIAS"))
        assertFalse(SigningConfigRules.isPresent(complete, "SCIARK_KEY_PASSWORD_EXTRA"))
        assertFalse(SigningConfigRules.isPresent(complete + ("SCIARK_KEY_ALIAS" to " "), "SCIARK_KEY_ALIAS"))
        assertEquals(4, SigningConfigRules.requiredKeys.distinct().size)
        assertEquals(
            listOf(
                "SCIARK_KEYSTORE_PATH",
                "SCIARK_KEYSTORE_PASSWORD",
                "SCIARK_KEY_ALIAS",
                "SCIARK_KEY_PASSWORD",
            ),
            SigningConfigRules.requiredKeys,
        )
    }
}
