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

    @Test
    fun `http status mapping follows the protocol`() {
        assertEquals("密钥无效或未授权", AiClient.httpErrorMessage(401))
        assertEquals("无权访问该模型", AiClient.httpErrorMessage(403))
        assertEquals("地址或模型不存在", AiClient.httpErrorMessage(404))
        assertEquals("请求过多", AiClient.httpErrorMessage(429))
        assertEquals("服务端错误（HTTP 503）", AiClient.httpErrorMessage(503))
    }
}
