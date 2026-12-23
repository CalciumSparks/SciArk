package com.sciark.android.data

import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.ConnectException
import java.net.HttpURLConnection
import java.net.MalformedURLException
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException
import javax.net.ssl.SSLException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.DisposableHandle
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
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
class AiClient(
    private val timeoutMs: Int = DEFAULT_TIMEOUT_MS,
    private val maxResponseBytes: Int = MAX_RESPONSE_BYTES,
) {

    suspend fun chat(
        settings: AiSettings,
        apiKey: String,
        messages: List<AiChatMessage>,
    ): AiChatResult = withContext(Dispatchers.IO) {
        execute(settings, apiKey, messages)
    }

    /**
     * Lists model ids from an OpenAI-compatible `GET {baseUrl}/models` endpoint.
     *
     * The key is only sent in the Authorization header; redirects are never followed, the
     * response body is capped at [MAX_MODEL_LIST_BYTES], and the request timeout is clamped to
     * [MODEL_LIST_TIMEOUT_MS]. Invalid or unexpected payloads surface as [AiClientException].
     */
    suspend fun listModels(
        settings: AiSettings,
        apiKey: String,
    ): List<String> = withContext(Dispatchers.IO) {
        executeListModels(settings, apiKey)
    }

    /**
     * Streaming variant for OpenAI-compatible chat completions: sends `stream:true` and parses
     * SSE `data:` lines from the live response stream. Each non-empty choices[0].delta.content
     * fragment is forwarded to [onDelta] in arrival order; `[DONE]` terminates the stream.
     *
     * The raw received bytes (including SSE framing) are capped at [maxResponseBytes], the
     * connection/read timeouts use [timeoutMs], and cancellation is checked between lines and
     * before each callback. The socket is always disconnected in `finally`.
     */
    suspend fun chatStream(
        settings: AiSettings,
        apiKey: String,
        messages: List<AiChatMessage>,
        onDelta: (String) -> Unit,
    ): AiChatResult = withContext(Dispatchers.IO) {
        executeStream(settings, apiKey, messages, onDelta)
    }

    private fun execute(
        settings: AiSettings,
        apiKey: String,
        messages: List<AiChatMessage>,
    ): AiChatResult {
        if (apiKey.isBlank()) throw AiClientException("未配置 API Key，请先在设置中保存密钥。")
        if (messages.isEmpty()) throw AiClientException("发送内容不能为空。")
        val baseUrl = settings.baseUrl.trim().trimEnd('/')
        EndpointPolicy.validateBaseUrl(baseUrl)?.let { problem ->
            throw AiClientException("服务地址不符合安全策略：$problem")
        }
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
            addTokenDanceAttribution(connection, baseUrl)
            val payload = body.toByteArray(Charsets.UTF_8)
            connection.setFixedLengthStreamingMode(payload.size)
            connection.outputStream.use { output ->
                output.write(payload)
            }
            val status = connection.responseCode
            val raw = readBody(connection, status)
            if (status !in 200..299) throw AiClientException(httpErrorMessage(status, connection.getHeaderField("TokenDance-Recovery-Action")))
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

    private suspend fun executeStream(
        settings: AiSettings,
        apiKey: String,
        messages: List<AiChatMessage>,
        onDelta: (String) -> Unit,
    ): AiChatResult {
        if (apiKey.isBlank()) throw AiClientException("未配置 API Key，请先在设置中保存密钥。")
        if (messages.isEmpty()) throw AiClientException("发送内容不能为空。")
        val baseUrl = settings.baseUrl.trim().trimEnd('/')
        EndpointPolicy.validateBaseUrl(baseUrl)?.let { problem ->
            throw AiClientException("服务地址不符合安全策略：$problem")
        }
        val endpoint = "$baseUrl/chat/completions"
        val body = CoreContract.json.encodeToString(
            AiChatRequest.serializer(),
            AiChatRequest(
                model = settings.model.trim(),
                messages = messages,
                temperature = settings.temperature,
                maxTokens = settings.maxTokens,
                stream = true,
                streamOptions = AiStreamOptions(includeUsage = true),
            ),
        )
        val startedAt = System.nanoTime()
        var connection: HttpURLConnection? = null
        var cancelHandle: DisposableHandle? = null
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
            val activeConnection = connection
            // Cancellation must unblock a read even if the server has gone silent mid-stream.
            cancelHandle = currentCoroutineContext()[Job]?.invokeOnCompletion { cause ->
                if (cause != null) runCatching { activeConnection.disconnect() }
            }
            connection.setRequestProperty("Content-Type", "application/json; charset=utf-8")
            connection.setRequestProperty("Accept", "text/event-stream")
            connection.setRequestProperty("Cache-Control", "no-cache")
            connection.setRequestProperty("Authorization", "Bearer ${apiKey.trim()}")
            addTokenDanceAttribution(connection, baseUrl)
            val payload = body.toByteArray(Charsets.UTF_8)
            connection.setFixedLengthStreamingMode(payload.size)
            connection.outputStream.use { output ->
                output.write(payload)
            }
            currentCoroutineContext().ensureActive()
            val status = connection.responseCode
            if (status !in 200..299) {
                readBody(connection, status)
                throw AiClientException(httpErrorMessage(status, connection.getHeaderField("TokenDance-Recovery-Action")))
            }
            val declared = connection.contentLengthLong
            if (declared > maxResponseBytes.toLong()) throw responseTooLarge()
            val content = StringBuilder()
            var model = ""
            var usage: AiUsage? = null
            CappedInputStream(connection.inputStream, maxResponseBytes).bufferedReader(Charsets.UTF_8).use { reader ->
                while (true) {
                    currentCoroutineContext().ensureActive()
                    val line = reader.readLine() ?: break
                    if (!line.startsWith("data:")) continue
                    val data = line.substring(5).trim()
                    if (data.isEmpty()) continue
                    if (data == "[DONE]") break
                    currentCoroutineContext().ensureActive()
                    val chunk = try {
                        CoreContract.json.decodeFromString(AiStreamChunk.serializer(), data)
                    } catch (e: SerializationException) {
                        throw AiClientException("AI 服务返回的不是合法的 OpenAI 兼容流式 JSON。", e)
                    } catch (e: IllegalArgumentException) {
                        throw AiClientException("AI 服务返回的不是合法的 OpenAI 兼容流式 JSON。", e)
                    }
                    chunk.error?.let { error ->
                        val detail = error.message.ifBlank { error.code.orEmpty() }
                        throw AiClientException(
                            if (detail.isBlank()) "AI 服务流返回错误。" else "AI 服务流返回错误：$detail",
                        )
                    }
                    if (chunk.model.isNotBlank()) model = chunk.model
                    chunk.usage?.let { usage = it }
                    val delta = chunk.choices.firstOrNull()?.delta?.content.orEmpty()
                    if (delta.isNotEmpty()) {
                        currentCoroutineContext().ensureActive()
                        content.append(delta)
                        onDelta(delta)
                    }
                }
            }
            val text = content.toString()
            if (text.isBlank()) throw AiClientException("AI 服务返回了空回复。")
            AiChatResult(
                content = text,
                model = model.ifBlank { settings.model },
                usage = usage ?: AiUsage(),
                elapsedMs = (System.nanoTime() - startedAt) / 1_000_000,
            )
        } catch (e: CancellationException) {
            throw e
        } catch (e: AiClientException) {
            throw e
        } catch (e: ResponseTooLargeException) {
            throw responseTooLarge()
        } catch (e: SocketTimeoutException) {
            throw AiClientException("请求超时（${timeoutSeconds()} 秒）：请检查网络或服务地址。", e)
        } catch (e: ConnectException) {
            throw AiClientException("无法连接 AI 服务：请检查 baseUrl 与网络。", e)
        } catch (e: UnknownHostException) {
            throw AiClientException("无法解析 AI 服务地址，请检查 baseUrl。", e)
        } catch (e: SSLException) {
            throw AiClientException("AI 服务的 TLS 连接失败：请检查证书或地址。", e)
        } catch (e: IOException) {
            currentCoroutineContext().ensureActive()
            var cause: Throwable? = e
            while (cause != null) {
                if (cause is ResponseTooLargeException) throw responseTooLarge()
                cause = cause.cause
            }
            throw AiClientException("网络错误：${e.message ?: "连接中断"}。", e)
        } finally {
            cancelHandle?.dispose()
            connection?.disconnect()
        }
    }

    private fun executeListModels(settings: AiSettings, apiKey: String): List<String> {
        if (apiKey.isBlank()) throw AiClientException("请先填写 API Key。")
        val baseUrl = settings.baseUrl.trim().trimEnd('/')
        EndpointPolicy.validateBaseUrl(baseUrl)?.let { problem ->
            throw AiClientException("服务地址不符合安全策略：$problem")
        }
        val endpoint = ModelListRules.modelListPath(baseUrl)
        val requestTimeoutMs = timeoutMs.coerceAtMost(MODEL_LIST_TIMEOUT_MS)
        var connection: HttpURLConnection? = null
        return try {
            val url = try {
                URL(endpoint)
            } catch (e: MalformedURLException) {
                throw AiClientException("服务地址不是合法的 URL：$baseUrl", e)
            }
            connection = url.openConnection() as HttpURLConnection
            connection.requestMethod = "GET"
            connection.doInput = true
            connection.doOutput = false
            connection.useCaches = false
            connection.instanceFollowRedirects = false
            connection.connectTimeout = requestTimeoutMs
            connection.readTimeout = requestTimeoutMs
            connection.setRequestProperty("Accept", "application/json")
            connection.setRequestProperty("Cache-Control", "no-cache")
            connection.setRequestProperty("Authorization", "Bearer ${apiKey.trim()}")
            addTokenDanceAttribution(connection, baseUrl)
            val status = connection.responseCode
            if (status in 300..399) {
                throw AiClientException("模型服务返回重定向（HTTP $status），为保证安全未自动跟随。")
            }
            val raw = readBody(connection, status, MAX_MODEL_LIST_BYTES) { modelListTooLarge() }
            if (status !in 200..299) {
                throw AiClientException(httpErrorMessage(status, connection.getHeaderField("TokenDance-Recovery-Action")))
            }
            ModelListRules.parseModelListJson(raw)
                ?: throw AiClientException("模型服务返回了无法解析的模型列表。")
        } catch (e: CancellationException) {
            throw e
        } catch (e: AiClientException) {
            throw e
        } catch (e: ResponseTooLargeException) {
            throw modelListTooLarge()
        } catch (e: SocketTimeoutException) {
            throw AiClientException("请求超时（${timeoutSeconds(requestTimeoutMs)} 秒）：请检查网络或服务地址。", e)
        } catch (e: ConnectException) {
            throw AiClientException("无法连接 AI 服务：请检查 baseUrl 与网络。", e)
        } catch (e: UnknownHostException) {
            throw AiClientException("无法解析 AI 服务地址，请检查 baseUrl。", e)
        } catch (e: SSLException) {
            throw AiClientException("AI 服务的 TLS 连接失败：请检查证书或地址。", e)
        } catch (e: IOException) {
            var cause: Throwable? = e
            while (cause != null) {
                if (cause is ResponseTooLargeException) throw modelListTooLarge()
                cause = cause.cause
            }
            throw AiClientException("网络错误：${e.message ?: "连接中断"}。", e)
        } finally {
            connection?.disconnect()
        }
    }

    private fun timeoutSeconds(): Int = (timeoutMs / 1000).coerceAtLeast(1)

    private fun timeoutSeconds(effectiveTimeoutMs: Int): Int = (effectiveTimeoutMs / 1000).coerceAtLeast(1)

    private fun readBody(
        connection: HttpURLConnection,
        status: Int,
        maxBytes: Int = maxResponseBytes,
        tooLarge: () -> AiClientException = { responseTooLarge() },
    ): String {
        val declared = connection.contentLengthLong
        if (declared > maxBytes.toLong()) throw tooLarge()
        val stream = if (status in 200..299) connection.inputStream else connection.errorStream
            ?: return ""
        val output = ByteArrayOutputStream()
        stream.use { input ->
            val buffer = ByteArray(8 * 1024)
            var total = 0
            while (true) {
                val read = input.read(buffer)
                if (read < 0) break
                total += read
                if (total > maxBytes) throw tooLarge()
                output.write(buffer, 0, read)
            }
        }
        return output.toString(Charsets.UTF_8.name())
    }

    private fun responseTooLarge(): AiClientException =
        AiClientException("AI 服务返回内容过大（上限 ${maxResponseBytes / 1024} KiB），已拒绝读取。")

    private fun modelListTooLarge(): AiClientException =
        AiClientException("模型服务返回内容过大（上限 ${MAX_MODEL_LIST_BYTES / 1024} KiB），已拒绝读取。")

    private class ResponseTooLargeException : IOException()

    /** Counts raw bytes pulled off the socket, including SSE framing, and aborts past the cap. */
    private class CappedInputStream(
        private val delegate: InputStream,
        private val limit: Int,
    ) : InputStream() {
        private var total: Long = 0L

        private fun account(read: Int) {
            if (read <= 0) return
            total += read
            if (total > limit.toLong()) throw ResponseTooLargeException()
        }

        override fun read(): Int {
            val value = delegate.read()
            if (value >= 0) account(1)
            return value
        }

        override fun read(b: ByteArray, off: Int, len: Int): Int {
            val count = delegate.read(b, off, len)
            account(count)
            return count
        }

        override fun close() {
            delegate.close()
        }
    }

    companion object {
        const val DEFAULT_TIMEOUT_MS: Int = 60_000

        /** Hard cap for both success and error bodies; prevents a hostile endpoint exhausting memory. */
        const val MAX_RESPONSE_BYTES: Int = 1_048_576

        /** Hard cap for `GET /models` responses, independent of the chat body limit. */
        const val MAX_MODEL_LIST_BYTES: Int = 1_048_576

        /** Upper bound for a model-list request even when the client's chat timeout is longer. */
        const val MODEL_LIST_TIMEOUT_MS: Int = 20_000

        /** 状态码 → 协议约定的中文提示。 */
        private fun addTokenDanceAttribution(connection: HttpURLConnection, baseUrl: String) {
            if (TokenDanceOAuth.isGateway(baseUrl)) {
                connection.setRequestProperty("X-App-URL", TokenDanceOAuth.APP_URL)
            }
        }

        fun httpErrorMessage(status: Int, recoveryAction: String? = null): String {
            when (recoveryAction?.trim()) {
                "top_up_balance" -> return "TokenDance 账户余额不足，请在 TokenDance 充值后重试。"
                "reauthorize_api_key" -> return "TokenDance 密钥已失效或额度用尽，请重新连接 TokenDance 账户。"
                "api_key_quota" -> return "TokenDance 密钥的周期额度已用完，请等待额度重置或重新连接账户。"
            }
            return when {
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
}
