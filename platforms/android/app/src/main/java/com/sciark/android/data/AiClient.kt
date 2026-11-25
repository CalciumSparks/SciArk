package com.sciark.android.data

import java.io.IOException
import java.net.ConnectException
import java.net.HttpURLConnection
import java.net.MalformedURLException
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException
import javax.net.ssl.SSLException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.SerializationException

/** AI 调用失败：message 已经是可以直接展示的中文。 */
class AiClientException(message: String, cause: Throwable? = null) : Exception(message, cause)

/**
 * M4.1 客户端直连：OpenAI 兼容 `POST {baseUrl}/chat/completions`。
 *
 * 只用 JDK 的 [HttpURLConnection]，不引入 OkHttp/Retrofit；所有网络与 JSON 解析都在
 * [Dispatchers.IO] 上执行。密钥只作为请求头出现，不写日志、不进内核。
 */
class AiClient(private val timeoutMs: Int = DEFAULT_TIMEOUT_MS) {

    suspend fun chat(
        settings: AiSettings,
        apiKey: String,
        messages: List<AiChatMessage>,
    ): AiChatResult = withContext(Dispatchers.IO) {
        execute(settings, apiKey, messages)
    }

    private fun execute(
        settings: AiSettings,
        apiKey: String,
        messages: List<AiChatMessage>,
    ): AiChatResult {
        if (apiKey.isBlank()) throw AiClientException("未配置 API Key，请先在设置中保存密钥。")
        if (messages.isEmpty()) throw AiClientException("发送内容不能为空。")
        val baseUrl = settings.baseUrl.trim().trimEnd('/')
        val endpoint = "$baseUrl/chat/completions"
        val body = CoreContract.json.encodeToString(
            AiChatRequest.serializer(),
            AiChatRequest(
                model = settings.model.trim(),
                messages = messages,
                temperature = settings.temperature,
                maxTokens = settings.maxTokens,
                stream = false,
            ),
        )
        val startedAt = System.nanoTime()
        var connection: HttpURLConnection? = null
        return try {
            val url = try {
                URL(endpoint)
            } catch (e: MalformedURLException) {
                throw AiClientException("服务地址不是合法的 URL：$baseUrl", e)
            }
            connection = url.openConnection() as HttpURLConnection
            connection.requestMethod = "POST"
            connection.doInput = true
            connection.doOutput = true
            connection.useCaches = false
            connection.instanceFollowRedirects = false
            connection.connectTimeout = timeoutMs
            connection.readTimeout = timeoutMs
            connection.setRequestProperty("Content-Type", "application/json; charset=utf-8")
            connection.setRequestProperty("Accept", "application/json")
            connection.setRequestProperty("Authorization", "Bearer ${apiKey.trim()}")
            val payload = body.toByteArray(Charsets.UTF_8)
            connection.setFixedLengthStreamingMode(payload.size)
            connection.outputStream.use { output ->
                output.write(payload)
            }
            val status = connection.responseCode
            val raw = readBody(connection, status)
            if (status !in 200..299) throw AiClientException(httpErrorMessage(status))
            val response = try {
                CoreContract.json.decodeFromString(AiChatResponse.serializer(), raw)
            } catch (e: SerializationException) {
                throw AiClientException("AI 服务返回的不是合法的 OpenAI 兼容 JSON。", e)
            } catch (e: IllegalArgumentException) {
                throw AiClientException("AI 服务返回的不是合法的 OpenAI 兼容 JSON。", e)
            }
            val content = response.choices.firstOrNull()?.message?.content?.trim().orEmpty()
            if (content.isEmpty()) throw AiClientException("AI 服务返回了空回复。")
            AiChatResult(
                content = content,
                model = response.model.ifBlank { settings.model },
                usage = response.usage ?: AiUsage(),
                elapsedMs = (System.nanoTime() - startedAt) / 1_000_000,
            )
        } catch (e: AiClientException) {
            throw e
        } catch (e: SocketTimeoutException) {
            throw AiClientException("请求超时（${timeoutSeconds()} 秒）：请检查网络或服务地址。", e)
        } catch (e: ConnectException) {
            throw AiClientException("无法连接 AI 服务：请检查 baseUrl 与网络。", e)
        } catch (e: UnknownHostException) {
            throw AiClientException("无法解析 AI 服务地址，请检查 baseUrl。", e)
        } catch (e: SSLException) {
            throw AiClientException("AI 服务的 TLS 连接失败：请检查证书或地址。", e)
        } catch (e: IOException) {
            throw AiClientException("网络错误：${e.message ?: "连接中断"}。", e)
        } finally {
            connection?.disconnect()
        }
    }

    private fun timeoutSeconds(): Int = (timeoutMs / 1000).coerceAtLeast(1)

    private fun readBody(connection: HttpURLConnection, status: Int): String {
        val stream = if (status in 200..299) connection.inputStream else connection.errorStream
        return stream?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }.orEmpty()
    }

    companion object {
        const val DEFAULT_TIMEOUT_MS: Int = 60_000

        /** 状态码 → 协议约定的中文提示。 */
        fun httpErrorMessage(status: Int): String = when {
            status == 401 -> "密钥无效或未授权"
            status == 403 -> "无权访问该模型"
            status == 404 -> "地址或模型不存在"
            status == 429 -> "请求过多"
            status in 500..599 -> "服务端错误（HTTP $status）"
            status == 400 -> "请求参数有误（HTTP 400）"
            else -> "AI 服务返回错误（HTTP $status）"
        }
    }
}
