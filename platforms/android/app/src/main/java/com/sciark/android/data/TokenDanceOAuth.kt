package com.sciark.android.data

import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** TokenDance OAuth authorization-code + S256 PKCE. The verifier stays in memory until exchange. */
object TokenDanceOAuth {
    const val BASE_URL = "https://tokendance.space/gateway/v1"
    const val APP_URL = "https://tokendance.space/apps/01MAC794BJGKR14V8MA8T9HXM2"
    const val KEY_NAME = "SciArk"
    const val DEFAULT_CHAT_MODEL = "deepseek-flash-latest"
    private const val AUTHORIZE_URL = "https://tokendance.space/auth"
    private const val EXCHANGE_URL = "https://tokendance.space/portal/api/v1/auth/keys"

    data class Authorization(val url: String, val verifier: String)

    /** True when [baseUrl] points at the TokenDance OpenAI-compatible gateway (trailing slash allowed). */
    fun isGateway(baseUrl: String): Boolean =
        baseUrl.trim().trimEnd('/').equals(BASE_URL, ignoreCase = true)

    fun createAuthorization(): Authorization {
        val random = ByteArray(32).also(SecureRandom()::nextBytes)
        val verifier = base64Url(random)
        val challenge = base64Url(MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray(Charsets.US_ASCII)))
        val query = listOf(
            "code_challenge" to challenge,
            "code_challenge_method" to "S256",
            "key_name" to KEY_NAME,
            "app_url" to APP_URL,
        ).joinToString("&") { (key, value) -> "${encode(key)}=${encode(value)}" }
        return Authorization("$AUTHORIZE_URL?$query", verifier)
    }

    /** Exchanges a one-time code. Run off the main thread. */
    fun exchangeCode(code: String, verifier: String): String {
        val normalizedCode = code.trim()
        require(normalizedCode.isNotEmpty() && normalizedCode.length <= 2048 && normalizedCode.none(Char::isISOControl)) {
            "TokenDance 授权码格式无效。"
        }
        require(verifier.length in 43..128 && verifier.all { it.isLetterOrDigit() && it.code < 128 || it in "-._~" }) {
            "TokenDance PKCE verifier 无效，请重新授权。"
        }
        val connection = (URL(EXCHANGE_URL).openConnection() as HttpURLConnection).apply {
            requestMethod = "POST"
            doInput = true
            doOutput = true
            useCaches = false
            instanceFollowRedirects = false
            connectTimeout = 15_000
            readTimeout = 30_000
            setRequestProperty("Content-Type", "application/json; charset=utf-8")
            setRequestProperty("Accept", "application/json")
        }
        return try {
            val body = CoreContract.json.encodeToString(
                kotlinx.serialization.json.JsonObject.serializer(),
                kotlinx.serialization.json.buildJsonObject {
                    put("code", kotlinx.serialization.json.JsonPrimitive(normalizedCode))
                    put("code_verifier", kotlinx.serialization.json.JsonPrimitive(verifier))
                    put("code_challenge_method", kotlinx.serialization.json.JsonPrimitive("S256"))
                },
            ).toByteArray(Charsets.UTF_8)
            connection.setFixedLengthStreamingMode(body.size)
            connection.outputStream.use { it.write(body) }
            val status = connection.responseCode
            val response = readCappedResponse(connection, status)
            if (status !in 200..299) throw TokenDanceOAuthException("TokenDance 密钥交换失败（HTTP $status），请重新授权。")
            val key = try {
                CoreContract.json.parseToJsonElement(response).jsonObject["key"]?.jsonPrimitive?.content
            } catch (e: Exception) {
                throw TokenDanceOAuthException("TokenDance 密钥交换响应格式无效，请重新授权。", e)
            }
            if (key.isNullOrBlank() || key.length > 8192 || key.any(Char::isISOControl)) {
                throw TokenDanceOAuthException("TokenDance 密钥交换响应缺少有效 key，请重新授权。")
            }
            key
        } finally {
            connection.disconnect()
        }
    }

    private fun readCappedResponse(connection: HttpURLConnection, status: Int): String {
        val declared = connection.contentLengthLong
        if (declared > MAX_RESPONSE_BYTES) throw TokenDanceOAuthException("TokenDance 密钥交换响应过大，已拒绝读取。")
        val input = if (status in 200..299) connection.inputStream else connection.errorStream
            ?: throw TokenDanceOAuthException("TokenDance 密钥交换没有返回响应。")
        val output = ByteArrayOutputStream()
        input.use { stream ->
            val buffer = ByteArray(4096)
            while (true) {
                val count = stream.read(buffer)
                if (count < 0) break
                if (output.size() + count > MAX_RESPONSE_BYTES) throw TokenDanceOAuthException("TokenDance 密钥交换响应过大，已拒绝读取。")
                output.write(buffer, 0, count)
            }
        }
        return output.toString(Charsets.UTF_8.name())
    }

    private fun encode(value: String): String = URLEncoder.encode(value, Charsets.UTF_8.name()).replace("+", "%20")

    private fun base64Url(value: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(value)

    const val MAX_RESPONSE_BYTES = 64 * 1024
}

class TokenDanceOAuthException(message: String, cause: Throwable? = null) : Exception(message, cause)
