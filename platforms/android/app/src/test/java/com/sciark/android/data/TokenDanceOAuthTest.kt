package com.sciark.android.data

import java.net.URI
import java.net.URLDecoder
import java.security.MessageDigest
import java.util.Base64
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class TokenDanceOAuthTest {

    private val officialAppUrl = "https://tokendance.space/apps/01MAC794BJGKR14V8MA8T9HXM2"

    private fun queryParams(url: String): Map<String, String> =
        URI(url).rawQuery.split("&").associate { part ->
            val pieces = part.split("=", limit = 2)
            URLDecoder.decode(pieces[0], "UTF-8") to URLDecoder.decode(pieces.getOrElse(1) { "" }, "UTF-8")
        }

    @Test
    fun `authorization URL carries official app url key name and S256 PKCE`() {
        val auth = TokenDanceOAuth.createAuthorization()
        assertEquals(officialAppUrl, TokenDanceOAuth.APP_URL)
        assertEquals("SciArk", TokenDanceOAuth.KEY_NAME)
        val uri = URI(auth.url)
        assertEquals("https", uri.scheme)
        assertEquals("tokendance.space", uri.host)
        assertEquals("/auth", uri.path)

        val params = queryParams(auth.url)
        assertEquals("S256", params["code_challenge_method"])
        assertEquals("SciArk", params["key_name"])
        assertEquals(officialAppUrl, params["app_url"])
        assertFalse("Android uses headless PKCE mode without a callback URL", params.containsKey("callback_url"))
        assertTrue(auth.verifier.length in 43..128)
        assertTrue(auth.verifier.all { it.isLetterOrDigit() || it in "-._~" })

        val digest = MessageDigest.getInstance("SHA-256").digest(auth.verifier.toByteArray(Charsets.US_ASCII))
        val expectedChallenge = Base64.getUrlEncoder().withoutPadding().encodeToString(digest)
        assertEquals(expectedChallenge, params["code_challenge"])
    }

    @Test
    fun `gateway check matches TokenDance base URL only`() {
        assertTrue(TokenDanceOAuth.isGateway(TokenDanceOAuth.BASE_URL))
        assertTrue(TokenDanceOAuth.isGateway("https://tokendance.space/gateway/v1/"))
        assertFalse(TokenDanceOAuth.isGateway("https://tokendance.space/gateway/v2"))
        assertFalse(TokenDanceOAuth.isGateway("https://example.com/gateway/v1"))
    }

    @Test
    fun `exchange rejects malformed authorization code and verifier before opening a connection`() {
        val auth = TokenDanceOAuth.createAuthorization()
        try {
            TokenDanceOAuth.exchangeCode("   ", auth.verifier)
            fail("expected IllegalArgumentException")
        } catch (e: IllegalArgumentException) {
            assertTrue(e.message!!.contains("授权码"))
        }
        try {
            TokenDanceOAuth.exchangeCode("code-123", "too-short")
            fail("expected IllegalArgumentException")
        } catch (e: IllegalArgumentException) {
            assertTrue(e.message!!.contains("verifier"))
        }
    }

    @Test
    fun `recovery actions map to user guidance`() {
        assertEquals(
            "TokenDance 账户余额不足，请在 TokenDance 充值后重试。",
            AiClient.httpErrorMessage(402, "top_up_balance"),
        )
        assertEquals(
            "TokenDance 密钥已失效或额度用尽，请重新连接 TokenDance 账户。",
            AiClient.httpErrorMessage(401, "reauthorize_api_key"),
        )
        assertEquals(
            "TokenDance 密钥的周期额度已用完，请等待额度重置或重新连接账户。",
            AiClient.httpErrorMessage(429, "api_key_quota"),
        )
    }
}
