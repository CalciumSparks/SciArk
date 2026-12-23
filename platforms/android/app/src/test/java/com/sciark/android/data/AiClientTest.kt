package com.sciark.android.data

import com.sciark.android.data.LocalHttpStub.StubResponse
import java.net.ServerSocket
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class AiClientTest {

    private fun settings(port: Int) = AiSettings(
        provider = "custom",
        baseUrl = "http://127.0.0.1:$port/v1",
        model = "stub-chat",
        temperature = 0.3,
        maxTokens = 64,
    )

    private fun chatRequest(content: String = "ping") = listOf(AiChatMessage("user", content))

    private fun completion(content: String = "你好，stub", model: String = "stub-chat"): String =
        """
        {"id":"stub-1","object":"chat.completion","model":"$model",
         "choices":[{"index":0,"message":{"role":"assistant","content":"$content"},
         "finish_reason":"stop"}],
         "usage":{"prompt_tokens":11,"completion_tokens":7,"total_tokens":18}}
        """.trimIndent()

    @Test
    fun `success sends bearer and json body then parses reply`() = runBlocking {
        val server = LocalHttpStub { request ->
            StubResponse(200, emptyMap(), completion(content = "  你好，stub  "))
        }.start()
        try {
            val result = AiClient().chat(settings(server.port), "sk-local-test", chatRequest())
            assertEquals("你好，stub", result.content)
            assertEquals("stub-chat", result.model)
            assertEquals(18, result.usage.totalTokens)
            assertTrue(result.elapsedMs >= 0)
        } finally {
            server.close()
        }

        val request = server.requests.single()
        assertEquals("POST", request.method)
        assertEquals("/v1/chat/completions", request.path)
        assertEquals("Bearer sk-local-test", request.header("Authorization"))
        assertTrue(request.header("Content-Type")!!.startsWith("application/json"))
        val obj = CoreContract.json.parseToJsonElement(request.body).jsonObject
        assertEquals("stub-chat", obj["model"]!!.jsonPrimitive.content)
        assertEquals(0.3, obj["temperature"]!!.jsonPrimitive.content.toDouble(), 0.0001)
        assertEquals("64", obj["max_tokens"]!!.jsonPrimitive.content)
        assertEquals("false", obj["stream"]!!.jsonPrimitive.content)
        assertTrue(obj["stream_options"] == null)
        val messages = obj["messages"] as JsonArray
        assertEquals("user", ((messages[0] as JsonObject)["role"]!!).jsonPrimitive.content)
        assertEquals("ping", ((messages[0] as JsonObject)["content"]!!).jsonPrimitive.content)
    }

    @Test
    fun `401 maps to invalid key message`() = runBlocking {
        val server = LocalHttpStub { StubResponse(401, emptyMap(), """{"error":{"message":"stub: invalid key"}}""") }.start()
        try {
            AiClient().chat(settings(server.port), "stub-401", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("密钥无效或未授权", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `403 maps to forbidden message`() = runBlocking {
        val server = LocalHttpStub { StubResponse(403, emptyMap(), "{}") }.start()
        try {
            AiClient().chat(settings(server.port), "sk-test", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("无权访问该模型", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `429 maps to rate limit message`() = runBlocking {
        val server = LocalHttpStub { StubResponse(429, emptyMap(), "{}") }.start()
        try {
            AiClient().chat(settings(server.port), "stub-429", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("请求过多", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `500 maps to server error message`() = runBlocking {
        val server = LocalHttpStub { StubResponse(500, emptyMap(), "{}") }.start()
        try {
            AiClient().chat(settings(server.port), "stub-500", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.startsWith("服务端错误"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `404 maps to address or model missing`() = runBlocking {
        val server = LocalHttpStub { StubResponse(404, emptyMap(), "{}") }.start()
        try {
            AiClient().chat(settings(server.port), "sk-test", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("地址或模型不存在", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `slow endpoint maps to timeout`() = runBlocking {
        val server = LocalHttpStub {
            Thread.sleep(900)
            StubResponse(200, emptyMap(), """{"choices":[{"message":{"content":"late"}}]}""")
        }.start()
        try {
            AiClient(timeoutMs = 150).chat(settings(server.port), "stub-slow", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("请求超时"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `closed port maps to connection failure`() = runBlocking {
        val port = ServerSocket(0).use { it.localPort }
        try {
            AiClient(timeoutMs = 500).chat(settings(port), "sk-test", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("无法连接 AI 服务"))
        }
    }

    @Test
    fun `empty choices report empty reply`() = runBlocking {
        val server = LocalHttpStub { StubResponse(200, emptyMap(), """{"model":"stub-chat","choices":[]}""") }.start()
        try {
            AiClient().chat(settings(server.port), "sk-test", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("空回复"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `missing key is rejected before any network call`() = runBlocking {
        try {
            AiClient().chat(settings(1), "  ", chatRequest())
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("未配置 API Key"))
        }
    }

    private fun sse(lines: List<String>): String =
        lines.joinToString("") { line ->
            when {
                line.isEmpty() -> "\n"
                line.startsWith(":") -> "$line\n\n"
                else -> "data: $line\n\n"
            }
        }

    @Test
    fun `stream concatenates deltas skips comments and stops at DONE`() = runBlocking {
        val body = sse(
            listOf(
                ": keep-alive",
                """{"id":"s1","model":"stub-stream","choices":[{"index":0,"delta":{"role":"assistant"}}]}""",
                """{"choices":[{"index":0,"delta":{"content":"你好"}}]}""",
                """{"choices":[{"index":0,"delta":{"content":"，世界"}}]}""",
                """{"choices":[{"index":0,"delta":{"content":"！"},"finish_reason":null}]}""",
                """{"choices":[],"usage":{"prompt_tokens":9,"completion_tokens":3,"total_tokens":12}}""",
                "[DONE]",
                """{"choices":[{"index":0,"delta":{"content":"不应出现"}}]}""",
            ),
        )
        val server = LocalHttpStub { StubResponse(200, emptyMap(), body) }.start()
        try {
            val deltas = mutableListOf<String>()
            val result = AiClient().chatStream(settings(server.port), "sk-local-test", chatRequest()) { delta ->
                deltas += delta
            }
            assertEquals(listOf("你好", "，世界", "！"), deltas)
            assertEquals("你好，世界！", result.content)
            assertEquals("stub-stream", result.model)
            assertEquals(12, result.usage.totalTokens)
            assertTrue(result.elapsedMs >= 0)
        } finally {
            server.close()
        }

        val request = server.requests.single()
        assertEquals("POST", request.method)
        assertEquals("/v1/chat/completions", request.path)
        assertEquals("Bearer sk-local-test", request.header("Authorization"))
        assertEquals("text/event-stream", request.header("Accept"))
        val obj = CoreContract.json.parseToJsonElement(request.body).jsonObject
        assertEquals("true", obj["stream"]!!.jsonPrimitive.content)
        val streamOptions = obj["stream_options"]!!.jsonObject
        assertEquals("true", streamOptions["include_usage"]!!.jsonPrimitive.content)
        assertEquals("stub-chat", obj["model"]!!.jsonPrimitive.content)
        assertEquals("64", obj["max_tokens"]!!.jsonPrimitive.content)
        val messages = obj["messages"] as JsonArray
        assertEquals("ping", ((messages[0] as JsonObject)["content"]!!).jsonPrimitive.content)
    }

    @Test
    fun `stream requests include usage and parses trailing usage only chunk`() = runBlocking {
        val body = sse(
            listOf(
                """{"id":"s2","model":"stub-stream","choices":[{"index":0,"delta":{"content":"答案"}}]}""",
                """{"id":"s2","model":"stub-stream","choices":[],"usage":{"prompt_tokens":14,"completion_tokens":6,"total_tokens":20}}""",
                "[DONE]",
            ),
        )
        val server = LocalHttpStub { StubResponse(200, emptyMap(), body) }.start()
        try {
            val result = AiClient().chatStream(settings(server.port), "sk-local-test", chatRequest()) { }
            assertEquals("答案", result.content)
            assertEquals(14, result.usage.promptTokens)
            assertEquals(6, result.usage.completionTokens)
            assertEquals(20, result.usage.totalTokens)
        } finally {
            server.close()
        }

        val bodyJson = CoreContract.json.parseToJsonElement(server.requests.single().body).jsonObject
        val streamOptions = bodyJson["stream_options"]!!.jsonObject
        assertEquals("true", streamOptions["include_usage"]!!.jsonPrimitive.content)
    }

    @Test
    fun `stream maps 401 to the same message as execute`() = runBlocking {
        val server = LocalHttpStub { StubResponse(401, emptyMap(), """{"error":{"message":"stub: invalid key"}}""") }.start()
        try {
            AiClient().chatStream(settings(server.port), "stub-401", chatRequest()) { }
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("密钥无效或未授权", e.message)
        } finally {
            server.close()
        }
        assertEquals(1, server.requests.size)
    }

    @Test
    fun `stream maps redirect as error and does not follow it`() = runBlocking {
        val server = LocalHttpStub {
            StubResponse(302, mapOf("Location" to "http://127.0.0.1:1/v1/chat/completions"), "{}")
        }.start()
        try {
            AiClient().chatStream(settings(server.port), "stub-302", chatRequest()) { }
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("AI 服务返回错误（HTTP 302）", e.message)
        } finally {
            server.close()
        }
        assertEquals(1, server.requests.size)
    }

    @Test
    fun `stream enforces response byte cap`() = runBlocking {
        val body = sse(
            listOf(
                """{"choices":[{"index":0,"delta":{"content":"${"x".repeat(200)}"}}]}""",
                "[DONE]",
            ),
        )
        val server = LocalHttpStub { StubResponse(200, emptyMap(), body) }.start()
        try {
            AiClient(maxResponseBytes = 96).chatStream(settings(server.port), "sk-test", chatRequest()) { }
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("返回内容过大"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `stream rejects malformed SSE JSON with honest error`() = runBlocking {
        val server = LocalHttpStub { StubResponse(200, emptyMap(), "data: not-json\n\n") }.start()
        try {
            AiClient().chatStream(settings(server.port), "sk-test", chatRequest()) { }
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("不是合法的 OpenAI 兼容流式 JSON"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `stream with no content maps to empty reply`() = runBlocking {
        val server = LocalHttpStub { StubResponse(200, emptyMap(), "data: [DONE]\n\n") }.start()
        try {
            AiClient().chatStream(settings(server.port), "sk-test", chatRequest()) { }
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("空回复"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `http status mapping follows the protocol`() {
        assertEquals("密钥无效或未授权", AiClient.httpErrorMessage(401))
        assertEquals("无权访问该模型", AiClient.httpErrorMessage(403))
        assertEquals("地址或模型不存在", AiClient.httpErrorMessage(404))
        assertEquals("请求过多", AiClient.httpErrorMessage(429))
        assertEquals("服务端错误（HTTP 503）", AiClient.httpErrorMessage(503))
    }

    // ── GET {baseUrl}/models ────────────────────────────────────────────────────────────────

    @Test
    fun `listModels sends GET to models path with bearer and trims dedupes ids`() = runBlocking {
        val body = """{"data":[{"id":"gpt-4o-mini"},{"id":" deepseek-chat "},{"id":""},{"id":"gpt-4o-mini"},{"id":"   "}]}"""
        val server = LocalHttpStub { StubResponse(200, emptyMap(), body) }.start()
        try {
            val models = AiClient().listModels(settings(server.port), "sk-local-test")
            assertEquals(listOf("gpt-4o-mini", "deepseek-chat"), models)
        } finally {
            server.close()
        }
        val request = server.requests.single()
        assertEquals("GET", request.method)
        assertEquals("/v1/models", request.path)
        assertEquals("Bearer sk-local-test", request.header("Authorization"))
        assertEquals("application/json", request.header("Accept"))
        assertEquals("no-cache", request.header("Cache-Control"))
        assertTrue(request.body.isEmpty())
    }

    @Test
    fun `listModels accepts common response shapes`() = runBlocking {
        val shapes = listOf(
            """{"models":["a","b"]}""" to listOf("a", "b"),
            """{"models":[{"id":"m2"}]}""" to listOf("m2"),
            """{"data":["x"]}""" to listOf("x"),
            """[{"id":"top-1"},{"id":"top-2"}]""" to listOf("top-1", "top-2"),
            """["plain-1","plain-2"]""" to listOf("plain-1", "plain-2"),
        )
        for ((payload, expected) in shapes) {
            val server = LocalHttpStub { StubResponse(200, emptyMap(), payload) }.start()
            try {
                assertEquals(expected, AiClient().listModels(settings(server.port), "sk-test"))
            } finally {
                server.close()
            }
        }
    }

    @Test
    fun `listModels strips trailing slash from base url`() = runBlocking {
        val server = LocalHttpStub { StubResponse(200, emptyMap(), """{"data":[{"id":"m"}]}""") }.start()
        try {
            val base = "http://127.0.0.1:${server.port}/v1/"
            val result = AiClient().listModels(settings(server.port).copy(baseUrl = base), "sk-test")
            assertEquals(listOf("m"), result)
        } finally {
            server.close()
        }
        assertEquals("/v1/models", server.requests.single().path)
    }

    @Test
    fun `listModels returns empty list for empty data`() = runBlocking {
        val server = LocalHttpStub { StubResponse(200, emptyMap(), """{"data":[]}""") }.start()
        try {
            assertEquals(emptyList<String>(), AiClient().listModels(settings(server.port), "sk-test"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `listModels rejects malformed json with honest error`() = runBlocking {
        val server = LocalHttpStub { StubResponse(200, emptyMap(), "not-json") }.start()
        try {
            AiClient().listModels(settings(server.port), "sk-test")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("模型服务返回了无法解析的模型列表。", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `listModels rejects json without a recognized list`() = runBlocking {
        val server = LocalHttpStub { StubResponse(200, emptyMap(), """{"object":"list","count":0}""") }.start()
        try {
            AiClient().listModels(settings(server.port), "sk-test")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("模型服务返回了无法解析的模型列表。", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `listModels rejects blank key before any network call`() = runBlocking {
        try {
            AiClient().listModels(settings(1), "   ")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("请先填写 API Key。", e.message)
        }
    }

    @Test
    fun `listModels maps 401 to invalid key message`() = runBlocking {
        val server = LocalHttpStub { StubResponse(401, emptyMap(), """{"error":{"message":"invalid"}}""") }.start()
        try {
            AiClient().listModels(settings(server.port), "sk-bad")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("密钥无效或未授权", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `listModels honors TokenDance recovery action header`() = runBlocking {
        val server = LocalHttpStub {
            StubResponse(
                429,
                mapOf("TokenDance-Recovery-Action" to "top_up_balance"),
                "{}",
            )
        }.start()
        try {
            AiClient().listModels(settings(server.port), "sk-test")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("TokenDance 账户余额不足，请在 TokenDance 充值后重试。", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `listModels rejects redirects instead of following them`() = runBlocking {
        val server = LocalHttpStub {
            StubResponse(302, mapOf("Location" to "http://127.0.0.1:1/v1/models"), "{}")
        }.start()
        try {
            AiClient().listModels(settings(server.port), "sk-test")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("模型服务返回重定向（HTTP 302），为保证安全未自动跟随。", e.message)
        } finally {
            server.close()
        }
        assertEquals(1, server.requests.size)
    }

    @Test
    fun `listModels enforces the 1 MiB response cap`() = runBlocking {
        val body = """{"data":[{"id":"${"x".repeat(1_100_000)}"}]}"""
        val server = LocalHttpStub { StubResponse(200, emptyMap(), body) }.start()
        try {
            AiClient().listModels(settings(server.port), "sk-test")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertEquals("模型服务返回内容过大（上限 1024 KiB），已拒绝读取。", e.message)
        } finally {
            server.close()
        }
    }

    @Test
    fun `listModels maps slow endpoint to timeout`() = runBlocking {
        val server = LocalHttpStub {
            Thread.sleep(900)
            StubResponse(200, emptyMap(), """{"data":[]}""")
        }.start()
        try {
            AiClient(timeoutMs = 150).listModels(settings(server.port), "sk-test")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("请求超时"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `listModels rejects plaintext remote endpoint`() = runBlocking {
        try {
            AiClient().listModels(settings(1).copy(baseUrl = "http://api.example.com/v1"), "sk-test")
            fail("expected AiClientException")
        } catch (e: AiClientException) {
            assertTrue(e.message!!.contains("不符合安全策略"))
        }
    }
}
