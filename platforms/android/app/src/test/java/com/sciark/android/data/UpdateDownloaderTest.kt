package com.sciark.android.data

import java.io.File
import java.io.IOException
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.URL
import java.nio.file.Files
import java.security.MessageDigest
import java.util.Locale
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** 0.24 更新包下载规则与端到端下载/校验测试（本机回环 HTTP，不访问外网）。 */
class UpdateDownloaderTest {

    private val tempDirs = mutableListOf<File>()

    @After
    fun cleanup() {
        tempDirs.forEach { it.deleteRecursively() }
    }

    private fun tempDir(): File =
        Files.createTempDirectory("sciark-update-test").toFile().also { tempDirs += it }

    private fun sha256(bytes: ByteArray): String = MessageDigest.getInstance("SHA-256")
        .digest(bytes)
        .joinToString("") { String.format(Locale.ROOT, "%02x", it.toInt() and 0xff) }

    @Test
    fun `download url allows https and loopback http only`() {
        assertTrue(UpdateDownloadRules.isAllowedDownloadUrl("https://github.com/CalciumSparks/SciArk/releases/download/v0.24.0/app.apk"))
        assertTrue(UpdateDownloadRules.isAllowedDownloadUrl("https://objects.githubusercontent.com/x/y"))
        assertTrue(UpdateDownloadRules.isAllowedDownloadUrl("http://127.0.0.1:8080/app.apk"))
        assertTrue(UpdateDownloadRules.isAllowedDownloadUrl("http://localhost/app.apk"))
        assertTrue(UpdateDownloadRules.isAllowedDownloadUrl("http://[::1]:9000/app.apk"))

        assertFalse(UpdateDownloadRules.isAllowedDownloadUrl("http://example.com/app.apk"))
        assertFalse(UpdateDownloadRules.isAllowedDownloadUrl("http://192.168.1.10/app.apk"))
        assertFalse(UpdateDownloadRules.isAllowedDownloadUrl("ftp://example.com/app.apk"))
        assertFalse(UpdateDownloadRules.isAllowedDownloadUrl("file:///tmp/app.apk"))
        assertFalse(UpdateDownloadRules.isAllowedDownloadUrl("https://"))
        assertFalse(UpdateDownloadRules.isAllowedDownloadUrl(""))
        assertFalse(UpdateDownloadRules.isAllowedDownloadUrl("https://exa mple.com/app.apk"))
        assertFalse(UpdateDownloadRules.isAllowedDownloadUrl("https://user:pass@example.com/app.apk"))
    }

    @Test
    fun `asset file name rejects path traversal separators colon control and non apk`() {
        assertNull(UpdateDownloadRules.validateAssetFileName("SciArk-android-0.24.0.apk"))
        assertNull(UpdateDownloadRules.validateAssetFileName("APP.APK"))
        assertNull(UpdateDownloadRules.validateAssetFileName("a-b_c.d.apk"))

        for (bad in listOf(
            "",
            ".",
            "..",
            "../app.apk",
            "dir/app.apk",
            "dir\\app.apk",
            "C:app.apk",
            "app\u0000.apk",
            "app\n.apk",
            "app.zip",
            "app.apk.txt",
            "a".repeat(201),
        )) {
            assertNotNull("应当拒绝文件名 $bad", UpdateDownloadRules.validateAssetFileName(bad))
        }
        assertNull(UpdateDownloadRules.validateAssetFileName("a".repeat(196) + ".apk"))
        assertNotNull(UpdateDownloadRules.validateAssetFileName("a".repeat(197) + ".apk"))
    }

    @Test
    fun `sha256 normalization requires 64 hex chars and lowercases`() {
        val upper = "A".repeat(64)
        assertEquals("a".repeat(64), UpdateDownloadRules.normalizeSha256("  $upper  "))
        assertNull(UpdateDownloadRules.normalizeSha256("a".repeat(63)))
        assertNull(UpdateDownloadRules.normalizeSha256("a".repeat(65)))
        assertNull(UpdateDownloadRules.normalizeSha256("g".repeat(64)))
        assertNull(UpdateDownloadRules.normalizeSha256(""))
    }

    @Test
    fun `version dir accepts digits dots and dashes only`() {
        assertEquals("0.24.0", UpdateDownloadRules.safeVersionDir("0.24.0"))
        assertEquals("1-2.3", UpdateDownloadRules.safeVersionDir(" 1-2.3 "))
        assertNull(UpdateDownloadRules.safeVersionDir(""))
        assertNull(UpdateDownloadRules.safeVersionDir(".."))
        assertNull(UpdateDownloadRules.safeVersionDir("."))
        assertNull(UpdateDownloadRules.safeVersionDir("../x"))
        assertNull(UpdateDownloadRules.safeVersionDir("1.0.0/../../x"))
        assertNull(UpdateDownloadRules.safeVersionDir("1..0"))
        assertNull(UpdateDownloadRules.safeVersionDir("1.0.0-rc.1"))
        assertNull(UpdateDownloadRules.safeVersionDir("1.0.0_1"))
        assertNull(UpdateDownloadRules.safeVersionDir("1".repeat(41)))
    }

    @Test
    fun `format percent handles zero total and clamps`() {
        assertNull(UpdateDownloadRules.formatPercent(0, 0))
        assertNull(UpdateDownloadRules.formatPercent(10, -1))
        assertEquals("0%", UpdateDownloadRules.formatPercent(0, 100))
        assertEquals("50%", UpdateDownloadRules.formatPercent(50, 100))
        assertEquals("100%", UpdateDownloadRules.formatPercent(200, 100))
    }

    @Test
    fun `downloader rejects disallowed url and invalid expectations before connecting`() {
        var connected = false
        val downloader = UpdateDownloader(connect = {
            connected = true
            throw IOException("should not connect")
        })
        val dir = tempDir()
        val target = File(dir, "updates/0.24.0/app.apk")
        val goodSha = sha256(ByteArray(4))

        fun expectFailure(action: () -> Unit): UpdateDownloadException {
            try {
                action()
                fail("应当抛出 UpdateDownloadException")
            } catch (e: UpdateDownloadException) {
                return e
            }
            throw AssertionError("unreachable")
        }

        expectFailure {
            downloader.downloadBlocking("http://example.com/app.apk", 4, goodSha, target)
        }
        expectFailure {
            downloader.downloadBlocking("https://example.com/app.apk", 0, goodSha, target)
        }
        expectFailure {
            downloader.downloadBlocking("https://example.com/app.apk", 2_000_000_000L, goodSha, target)
        }
        expectFailure {
            downloader.downloadBlocking("https://example.com/app.apk", 4, "bad", target)
        }
        assertFalse(connected)
        assertFalse(target.exists())
    }

    @Test
    fun `downloader streams bytes verifies sha and reports progress`() = runBlocking {
        val payload = ByteArray(300 * 1024) { index -> (index % 251).toByte() }
        val sha = sha256(payload)
        val server = RawHttpServer { socket, _ ->
            writeResponse(socket, 200, "OK", mapOf("Content-Length" to payload.size.toString()), payload)
        }.start()
        try {
            val dir = tempDir()
            val target = File(dir, "updates/0.24.0/SciArk-android-0.24.0.apk")
            val progress = mutableListOf<Pair<Long, Long>>()
            val downloader = UpdateDownloader(connect = { url ->
                assertTrue(url.startsWith("http://127.0.0.1:${server.port}/"))
                URL(url).openConnection() as HttpURLConnection
            })
            val result = downloader.download(
                url = "http://127.0.0.1:${server.port}/SciArk-android-0.24.0.apk",
                expectedBytes = payload.size.toLong(),
                expectedSha256 = sha.uppercase(Locale.ROOT),
                target = target,
            ) { done, total ->
                progress += done to total
            }
            assertEquals(target, result)
            assertTrue(target.isFile)
            assertTrue(payload.contentEquals(target.readBytes()))
            assertFalse(File(target.parentFile, "${target.name}.part").exists())
            assertTrue(progress.isNotEmpty())
            assertEquals(payload.size.toLong() to payload.size.toLong(), progress.last())
            assertEquals(1, server.requests.size)
            assertTrue(server.requests.single().startsWith("GET /SciArk-android-0.24.0.apk"))
        } finally {
            server.close()
        }
    }

    @Test
    fun `downloader keeps existing target when checksum or size mismatches`() {
        val payload = ByteArray(4096) { 7 }
        val server = RawHttpServer { socket, _ ->
            writeResponse(socket, 200, "OK", mapOf("Content-Length" to payload.size.toString()), payload)
        }.start()
        try {
            val dir = tempDir()
            val target = File(dir, "updates/0.24.0/app.apk")
            val downloader = UpdateDownloader()
            val wrongSha = "0".repeat(64)
            try {
                downloader.downloadBlocking(
                    "http://127.0.0.1:${server.port}/app.apk",
                    payload.size.toLong(),
                    wrongSha,
                    target,
                )
                fail("checksum mismatch should fail")
            } catch (e: UpdateDownloadException) {
                assertEquals("更新包校验失败：SHA-256 或大小与发布清单不一致，已丢弃下载文件。", e.message)
            }
            assertFalse(target.exists())
            assertFalse(File(target.parentFile, "${target.name}.part").exists())

            // Expected size smaller than content-length: fails early with mismatch.
            try {
                downloader.downloadBlocking(
                    "http://127.0.0.1:${server.port}/app.apk",
                    payload.size.toLong() - 10,
                    sha256(payload),
                    target,
                )
                fail("size mismatch should fail")
            } catch (e: UpdateDownloadException) {
                assertTrue(e.message!!.contains("大小与发布清单不一致"))
            }
            assertFalse(target.exists())
            assertFalse(File(target.parentFile, "${target.name}.part").exists())

            // Expected size larger than body: stream ends before expected bytes -> fail.
            try {
                downloader.downloadBlocking(
                    "http://127.0.0.1:${server.port}/app.apk",
                    payload.size.toLong() + 10,
                    sha256(payload),
                    target,
                )
                fail("short body should fail")
            } catch (e: UpdateDownloadException) {
                assertTrue(e.message!!.contains("大小与发布清单不一致"))
            }
            assertFalse(target.exists())
            assertFalse(File(target.parentFile, "${target.name}.part").exists())
        } finally {
            server.close()
        }
    }

    @Test
    fun `downloader rejects body larger than expected even without content length`() {
        val payload = ByteArray(8192) { 3 }
        val server = RawHttpServer { socket, _ ->
            // No Content-Length header: the server closes the connection after the body.
            writeResponse(socket, 200, "OK", emptyMap(), payload, includeLength = false)
        }.start()
        try {
            val dir = tempDir()
            val target = File(dir, "updates/0.24.0/app.apk")
            val downloader = UpdateDownloader()
            try {
                downloader.downloadBlocking(
                    "http://127.0.0.1:${server.port}/app.apk",
                    4096,
                    sha256(payload),
                    target,
                )
                fail("oversized body should fail")
            } catch (e: UpdateDownloadException) {
                assertTrue(e.message!!.contains("SHA-256 或大小与发布清单不一致"))
            }
            assertFalse(target.exists())
            assertFalse(File(target.parentFile, "${target.name}.part").exists())
        } finally {
            server.close()
        }
    }

    @Test
    fun `downloader follows redirects to final asset and rejects non 2xx`() {
        val payload = "apk-bytes".toByteArray()
        val server = RawHttpServer { socket, requestLine ->
            if (requestLine.contains("/redirect.apk")) {
                writeResponse(
                    socket,
                    302,
                    "Found",
                    mapOf("Location" to "/final.apk", "Content-Length" to "0"),
                    ByteArray(0),
                )
            } else if (requestLine.contains("/final.apk")) {
                writeResponse(
                    socket,
                    200,
                    "OK",
                    mapOf("Content-Length" to payload.size.toString()),
                    payload,
                )
            } else {
                writeResponse(socket, 404, "Not Found", mapOf("Content-Length" to "0"), ByteArray(0))
            }
        }.start()
        try {
            val dir = tempDir()
            val target = File(dir, "updates/0.24.0/app.apk")
            val downloader = UpdateDownloader()
            downloader.downloadBlocking(
                "http://127.0.0.1:${server.port}/redirect.apk",
                payload.size.toLong(),
                sha256(payload),
                target,
            )
            assertTrue(target.isFile)
            assertTrue(payload.contentEquals(target.readBytes()))
            assertTrue(server.requests.isNotEmpty())

            try {
                downloader.downloadBlocking(
                    "http://127.0.0.1:${server.port}/missing.apk",
                    payload.size.toLong(),
                    sha256(payload),
                    File(dir, "updates/0.24.0/other.apk"),
                )
                fail("404 should fail")
            } catch (e: UpdateDownloadException) {
                assertTrue(e.message!!.contains("HTTP 404"))
            }
            assertFalse(File(dir, "updates/0.24.0/other.apk").exists())
        } finally {
            server.close()
        }
    }

    @Test
    fun `downloader replaces existing cached file after successful verification`() {
        val payload = "new-apk-content".toByteArray()
        val server = RawHttpServer { socket, _ ->
            writeResponse(socket, 200, "OK", mapOf("Content-Length" to payload.size.toString()), payload)
        }.start()
        try {
            val dir = tempDir()
            val target = File(dir, "updates/0.24.0/app.apk")
            target.parentFile?.mkdirs()
            target.writeBytes("old".toByteArray())
            UpdateDownloader().downloadBlocking(
                "http://127.0.0.1:${server.port}/app.apk",
                payload.size.toLong(),
                sha256(payload),
                target,
            )
            assertTrue(payload.contentEquals(target.readBytes()))
        } finally {
            server.close()
        }
    }

    /** 带可控状态码/头/字节体的最小 HTTP 服务，仅服务本测试。 */
    private class RawHttpServer(
        private val handler: (Socket, String) -> Unit,
    ) : java.io.Closeable {
        private val server = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        private val thread = Thread({ serve() }, "update-download-test-http").apply { isDaemon = true }
        val port: Int get() = server.localPort
        val requests: MutableList<String> = java.util.Collections.synchronizedList(mutableListOf())

        fun start(): RawHttpServer {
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
                runCatching {
                    socket.use { client ->
                        val reader = client.getInputStream().bufferedReader()
                        val requestLine = reader.readLine() ?: return@use
                        requests.add(requestLine)
                        while (true) {
                            val header = reader.readLine()
                            if (header == null || header.isEmpty()) break
                        }
                        handler(client, requestLine)
                    }
                }
            }
        }
    }

    private companion object {
        fun writeResponse(
            socket: Socket,
            status: Int,
            reason: String,
            headers: Map<String, String>,
            body: ByteArray,
            includeLength: Boolean = true,
        ) {
            val head = buildString {
                append("HTTP/1.1 $status $reason\r\n")
                append("Content-Type: application/octet-stream\r\n")
                if (includeLength) append("Content-Length: ${body.size}\r\n")
                append("Connection: close\r\n")
                headers.forEach { (name, value) -> append("$name: $value\r\n") }
                append("\r\n")
            }
            val out = socket.getOutputStream()
            out.write(head.toByteArray(Charsets.ISO_8859_1))
            if (body.isNotEmpty()) out.write(body)
            out.flush()
        }
    }
}
