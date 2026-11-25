package com.sciark.android.data

import java.io.Closeable
import java.io.IOException
import java.io.InputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.util.Collections

/**
 * JVM 单测用的最小 HTTP/1.1 stub。
 *
 * 说明：`com.sun.net.httpserver` 位于 JDK 的 `jdk.httpserver` 模块，Android Gradle
 * 单元测试的编译类路径只包含 `android.jar`，无法引用该模块；这里用 `ServerSocket`
 * 实现等价的本地回环服务，仅服务测试，不进入 App 代码。
 */
internal class LocalHttpStub(
    private val handler: (StubRequest) -> StubResponse,
) : Closeable {

    data class StubRequest(
        val method: String,
        val path: String,
        val headers: Map<String, String>,
        val body: String,
    ) {
        fun header(name: String): String? = headers[name.lowercase()]
    }

    data class StubResponse(
        val status: Int = 200,
        val headers: Map<String, String> = emptyMap(),
        val body: String = "",
    )

    private val server = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
    private val thread = Thread({ serve() }, "local-http-stub").apply { isDaemon = true }

    val port: Int get() = server.localPort
    val requests: MutableList<StubRequest> = Collections.synchronizedList(mutableListOf())

    fun start(): LocalHttpStub {
        thread.start()
        return this
    }

    override fun close() {
        runCatching { server.close() }
        thread.join(2_000)
    }

    private fun serve() {
        while (!server.isClosed) {
            val socket = try {
                server.accept()
            } catch (_: IOException) {
                break
            }
            runCatching { socket.use(::handle) }
        }
    }

    private fun handle(socket: Socket) {
        socket.soTimeout = 5_000
        val input = socket.getInputStream().buffered()
        val requestLine = readAsciiLine(input) ?: return
        val parts = requestLine.split(' ')
        if (parts.size < 2) return
        val method = parts[0]
        val path = parts[1].substringBefore('?')
        val headers = LinkedHashMap<String, String>()
        while (true) {
            val line = readAsciiLine(input) ?: break
            if (line.isEmpty()) break
            val colon = line.indexOf(':')
            if (colon > 0) {
                headers[line.substring(0, colon).trim().lowercase()] = line.substring(colon + 1).trim()
            }
        }
        val body = when {
            headers["transfer-encoding"]?.contains("chunked", ignoreCase = true) == true -> readChunked(input)
            else -> {
                val length = headers["content-length"]?.toIntOrNull() ?: 0
                readFully(input, length).toString(Charsets.UTF_8)
            }
        }
        val request = StubRequest(method, path, headers, body)
        requests.add(request)
        val response = try {
            handler(request)
        } catch (_: Exception) {
            StubResponse(500, emptyMap(), """{"error":"stub handler failure"}""")
        }
        writeResponse(socket, response)
    }

    private fun writeResponse(socket: Socket, response: StubResponse) {
        val payload = response.body.toByteArray(Charsets.UTF_8)
        val head = buildString {
            append("HTTP/1.1 ${response.status} ${reason(response.status)}\r\n")
            append("Content-Type: application/json; charset=utf-8\r\n")
            append("Content-Length: ${payload.size}\r\n")
            append("Connection: close\r\n")
            response.headers.forEach { (name, value) -> append("$name: $value\r\n") }
            append("\r\n")
        }
        val out = socket.getOutputStream()
        out.write(head.toByteArray(Charsets.ISO_8859_1))
        out.write(payload)
        out.flush()
    }

    private fun readAsciiLine(input: InputStream): String? {
        val buffer = StringBuilder()
        while (true) {
            val value = input.read()
            if (value == -1) return if (buffer.isEmpty()) null else buffer.toString()
            val char = value.toChar()
            if (char == '\n') return buffer.toString().removeSuffix("\r")
            buffer.append(char)
        }
    }

    private fun readFully(input: InputStream, length: Int): ByteArray {
        val bytes = ByteArray(length)
        var offset = 0
        while (offset < length) {
            val read = input.read(bytes, offset, length - offset)
            if (read == -1) break
            offset += read
        }
        return if (offset == length) bytes else bytes.copyOf(offset)
    }

    private fun readChunked(input: InputStream): String {
        val output = java.io.ByteArrayOutputStream()
        while (true) {
            val sizeLine = readAsciiLine(input) ?: break
            val size = sizeLine.substringBefore(';').trim().toIntOrNull(16) ?: break
            if (size == 0) {
                readAsciiLine(input)
                break
            }
            output.write(readFully(input, size))
            readFully(input, 2)
        }
        return output.toString(Charsets.UTF_8.name())
    }

    private fun reason(status: Int): String = when (status) {
        200 -> "OK"
        400 -> "Bad Request"
        401 -> "Unauthorized"
        403 -> "Forbidden"
        404 -> "Not Found"
        429 -> "Too Many Requests"
        500 -> "Internal Server Error"
        else -> "Status"
    }
}
