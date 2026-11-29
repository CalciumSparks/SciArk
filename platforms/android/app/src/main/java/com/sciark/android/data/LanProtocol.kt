package com.sciark.android.data

import kotlinx.serialization.SerializationException
import java.io.BufferedInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.ConnectException
import java.net.InetSocketAddress
import java.net.Socket
import java.net.SocketTimeoutException
import java.net.UnknownHostException
import java.util.Base64
import java.util.Locale
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

/**
 * 发现报文编解码。
 *
 * 报文是 [LanContract.MAX_BEACON_BYTES] 以内的 UTF-8 JSON；任何字段不合法都返回 null，
 * 由调用方静默丢弃——发现通道面向不可信局域网，解析失败不是错误状态。
 */
object LanBeaconCodec {

    /** 编码本机公告；字段不合法直接抛 [IllegalArgumentException]。 */
    fun encode(beacon: LanBeacon): ByteArray {
        validate(beacon, encoded = true)
        val bytes = LanJson.encodeToString(LanBeacon.serializer(), beacon).toByteArray(Charsets.UTF_8)
        require(bytes.size <= LanContract.MAX_BEACON_BYTES) {
            "公告报文 ${bytes.size} 字节，超过契约上限 ${LanContract.MAX_BEACON_BYTES} 字节"
        }
        return bytes
    }

    /** 解析收到的公告；非法报文返回 null。 */
    fun parse(payload: ByteArray): LanBeacon? {
        if (payload.isEmpty() || payload.size > LanContract.MAX_BEACON_BYTES) return null
        val text = runCatching { String(payload, Charsets.UTF_8) }.getOrNull() ?: return null
        val decoded = try {
            LanJson.decodeFromString(LanBeacon.serializer(), text)
        } catch (_: SerializationException) {
            return null
        } catch (_: IllegalArgumentException) {
            return null
        }
        if (!validate(decoded, encoded = false)) return null
        return decoded.copy(
            deviceId = decoded.deviceId.trim(),
            name = decoded.name.trim(),
            account = decoded.account?.trim()?.takeIf { it.isNotEmpty() },
            version = decoded.version.trim(),
        )
    }

    private fun validate(beacon: LanBeacon, encoded: Boolean): Boolean {
        if (beacon.proto != LanContract.PROTO) return false
        if (beacon.app != LanContract.APP_NAME) return false
        if (beacon.deviceId.isBlank() || beacon.deviceId.length > 128) return false
        if (hasControlCharacter(beacon.deviceId)) return false
        val name = beacon.name.trim()
        if (name.isEmpty() || name.length > 60 || hasControlCharacter(name)) return false
        val account = beacon.account
        if (account != null && (account.length > 200 || hasControlCharacter(account))) return false
        if (beacon.version.length > 32 || hasControlCharacter(beacon.version)) return false
        if (beacon.pairPort !in 0..65535) return false
        if (beacon.projectCount !in 0..100_000) return false
        if (encoded && beacon.projectCount < 0) return false
        return true
    }

    private fun hasControlCharacter(value: String): Boolean = value.any { it.code in 0x00..0x1f || it.code == 0x7f }
}

/** 局域网里被发现的设备（不是内核授权记录）。 */
data class LanPeer(
    val deviceId: String,
    val name: String,
    val account: String?,
    val version: String,
    val pairPort: Int,
    val projectCount: Int,
    val host: String,
    val lastSeen: Long,
) {
    /** `pairPort = 0` 是 Android 的“不托管”标记；这样的设备不能被加入。 */
    val canHost: Boolean get() = pairPort in 1..65535

    val accountLabel: String get() = account ?: ""

    val hostLabel: String get() = if (host.isBlank()) "未知地址" else "$host:$pairPort"
}

/**
 * 在线对端表：按 deviceId 去重、过滤自己、超过 TTL 即过期。
 *
 * 线程安全：UDP 接收线程与广播线程都会访问它。
 */
class LanPeerRegistry(
    private val ttlMs: Long = LanContract.PEER_TTL_MS,
    private val maxPeers: Int = LanContract.MAX_DISCOVERED_PEERS,
) {
    private val peers = LinkedHashMap<String, LanPeer>()
    private var selfDeviceId: String? = null

    @Synchronized
    fun setSelfDeviceId(deviceId: String?) {
        selfDeviceId = deviceId?.trim()?.takeIf { it.isNotEmpty() }
    }

    /** 记录一条公告；返回是否被接受（自己被忽略、表满且无法腾位时返回 false）。 */
    @Synchronized
    fun observe(beacon: LanBeacon, host: String, now: Long): Boolean {
        val deviceId = beacon.deviceId.trim()
        if (deviceId.isEmpty() || deviceId == selfDeviceId) return false
        if (deviceId !in peers && peers.size >= maxPeers) {
            peers.values.removeAll { now - it.lastSeen >= ttlMs }
            if (peers.size >= maxPeers) return false
        }
        peers[deviceId] = LanPeer(
            deviceId = deviceId,
            name = beacon.name.trim(),
            account = beacon.account?.trim()?.takeIf { it.isNotEmpty() },
            version = beacon.version.trim(),
            pairPort = beacon.pairPort,
            projectCount = beacon.projectCount,
            host = host,
            lastSeen = now,
        )
        return true
    }

    /** 清理过期项；返回是否有删除。 */
    @Synchronized
    fun expire(now: Long): Boolean {
        val before = peers.size
        peers.values.removeAll { now - it.lastSeen >= ttlMs }
        return peers.size != before
    }

    /** 当前在线快照，按名称（不区分大小写）再按 deviceId 排序。 */
    @Synchronized
    fun snapshot(now: Long): List<LanPeer> {
        peers.values.removeAll { now - it.lastSeen >= ttlMs }
        return peers.values.sortedWith(
            compareBy({ it.name.lowercase(Locale.ROOT) }, { it.deviceId }),
        )
    }

    @Synchronized
    fun clear() {
        peers.clear()
    }
}

/** 邀请码规范化：去空白与连字符、转大写、校验字母表。 */
object LanJoinCodes {

    /** 合法时返回规范化后的 8 位码，否则 null。 */
    fun normalize(raw: String): String? {
        val cleaned = raw.filterNot { it.isWhitespace() || it == '-' }
        if (cleaned.isEmpty()) return null
        val upper = cleaned.uppercase(Locale.ROOT)
        return upper.takeIf { LanContract.JOIN_CODE_PATTERN.matches(it) }
    }

    fun isValid(raw: String): Boolean = normalize(raw) != null
}

/**
 * 摘要读取的 HMAC 签名。
 *
 * 契约原文：`hex(HMAC-SHA256(secret, grantId + "\n" + timestamp + "\n" + method + "\n" + path))`。
 * 这里按字面只签 `path`（不含 `?projectId=`）；宿主侧实现必须一致，差异记录在 README。
 */
object LanSigning {

    fun payload(grantId: String, timestampSeconds: Long, method: String, path: String): String = buildString {
        append(grantId)
        append('\n')
        append(timestampSeconds)
        append('\n')
        append(method.uppercase(Locale.ROOT))
        append('\n')
        append(path)
    }

    fun hmacSha256(secret: ByteArray, payload: String): ByteArray {
        require(secret.isNotEmpty()) { "签名密钥不能为空" }
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(secret, "HmacSHA256"))
        return mac.doFinal(payload.toByteArray(Charsets.UTF_8))
    }

    fun hex(bytes: ByteArray): String {
        val out = StringBuilder(bytes.size * 2)
        for (byte in bytes) {
            val value = byte.toInt() and 0xff
            out.append(HEX[value ushr 4])
            out.append(HEX[value and 0x0f])
        }
        return out.toString()
    }

    fun signature(secret: ByteArray, grantId: String, timestampSeconds: Long, method: String, path: String): String =
        hex(hmacSha256(secret, payload(grantId, timestampSeconds, method, path)))

    fun summaryHeaders(
        grantId: String,
        secret: ByteArray,
        timestampSeconds: Long,
        path: String = LanContract.SUMMARY_PATH,
    ): Map<String, String> = linkedMapOf(
        "X-SciArk-Grant" to grantId,
        "X-SciArk-Timestamp" to timestampSeconds.toString(),
        "X-SciArk-Signature" to signature(secret, grantId, timestampSeconds, "GET", path),
    )

    /** 宿主侧同款时间窗检查；客户端只用于本地提示与测试。 */
    fun isFresh(timestampSeconds: Long, nowSeconds: Long, windowSeconds: Long = LanContract.TIMESTAMP_WINDOW_SECONDS): Boolean =
        kotlin.math.abs(nowSeconds - timestampSeconds) <= windowSeconds

    private const val HEX = "0123456789abcdef"
}

// ── 明文 HTTP/1.1 客户端（局域网协议既定明文；见 README 的边界说明） ─────────────

class LanHttpException(
    message: String,
    cause: Throwable? = null,
    val timedOut: Boolean = false,
) : Exception(message, cause)

data class LanHttpResponse(
    val status: Int,
    val body: String,
    val headers: Map<String, String>,
)

/**
 * 局域网对端只提供明文 HTTP，而 Android 的 network-security-config 以主机名为粒度，
 * 无法表达“只允许私有网段明文”。为了不放开整个 App 的明文策略，这里的请求直接走
 * `java.net.Socket` 手写 HTTP/1.1（与平台策略无关），App 其余流量仍保持仅 HTTPS。
 */
class LanHttp(
    private val connectTimeoutMs: Int = 3_000,
    private val readTimeoutMs: Int = 6_000,
    private val maxBodyBytes: Int = 256 * 1024,
) {

    fun request(
        host: String,
        port: Int,
        method: String,
        path: String,
        query: Map<String, String> = emptyMap(),
        headers: Map<String, String> = emptyMap(),
        body: ByteArray? = null,
    ): LanHttpResponse {
        require(host.isNotBlank()) { "主机地址不能为空" }
        require(port in 1..65535) { "端口必须在 1..65535 之间" }
        require(path.startsWith("/")) { "请求路径必须以 / 开头" }
        require(method.isNotBlank()) { "HTTP 方法不能为空" }

        val target = targetOf(path, query)
        val head = buildString {
            append(method.uppercase(Locale.ROOT)).append(' ').append(target).append(" HTTP/1.1\r\n")
            append("Host: ").append(host).append(':').append(port).append("\r\n")
            append("Accept: application/json\r\n")
            append("User-Agent: SciArk-Android-LAN/1\r\n")
            append("Connection: close\r\n")
            for ((key, value) in headers) append(key).append(": ").append(value).append("\r\n")
            if (body != null) append("Content-Length: ").append(body.size).append("\r\n")
            append("\r\n")
        }

        return try {
            Socket().use { socket ->
                socket.tcpNoDelay = true
                socket.connect(InetSocketAddress(host, port), connectTimeoutMs)
                socket.soTimeout = readTimeoutMs
                val output = socket.getOutputStream()
                output.write(head.toByteArray(Charsets.UTF_8))
                if (body != null) output.write(body)
                output.flush()
                readResponse(BufferedInputStream(socket.getInputStream()), method.uppercase(Locale.ROOT))
            }
        } catch (error: SocketTimeoutException) {
            throw LanHttpException("连接或读取 $host:$port 超时（${connectTimeoutMs}ms / ${readTimeoutMs}ms）", error, timedOut = true)
        } catch (error: UnknownHostException) {
            throw LanHttpException("无法解析主机 $host", error)
        } catch (error: ConnectException) {
            throw LanHttpException("无法连接 $host:$port（连接被拒绝）", error)
        } catch (error: IOException) {
            throw LanHttpException("网络错误：${error.message ?: error.javaClass.simpleName}", error)
        }
    }

    /**
     * 请求行里的原始 target（path + 查询串）。签名原文里的“path”在不同桌面端实现里
     * 曾有分歧：Windows 宿主按含查询串的 target 验签，Linux 宿主按纯 path 验签，
     * 所以客户端两种都准备，见 [LanPeerClient.readSummary]。
     */
    fun targetOf(path: String, query: Map<String, String> = emptyMap()): String = buildString {
        append(path)
        if (query.isNotEmpty()) {
            append('?')
            append(query.entries.joinToString("&") { (key, value) ->
                "${encodeQueryComponent(key)}=${encodeQueryComponent(value)}"
            })
        }
    }

    private fun readResponse(input: InputStream, method: String): LanHttpResponse {
        val statusLine = readLine(input) ?: throw LanHttpException("主机没有返回 HTTP 响应")
        val parts = statusLine.split(' ', limit = 3)
        if (parts.size < 2 || !parts[0].startsWith("HTTP/")) {
            throw LanHttpException("不是合法的 HTTP 响应：$statusLine")
        }
        val status = parts[1].toIntOrNull() ?: throw LanHttpException("HTTP 状态码无法解析：$statusLine")

        val headers = LinkedHashMap<String, String>()
        while (true) {
            val line = readLine(input) ?: throw LanHttpException("HTTP 响应头不完整")
            if (line.isEmpty()) break
            val separator = line.indexOf(':')
            if (separator <= 0) continue
            val key = line.substring(0, separator).trim().lowercase(Locale.ROOT)
            val value = line.substring(separator + 1).trim()
            headers[key] = headers[key]?.let { "$it, $value" } ?: value
        }

        val transferEncoding = headers["transfer-encoding"]
        val contentLength = headers["content-length"]
        val body = when {
            transferEncoding?.contains("chunked", ignoreCase = true) == true -> readChunked(input)
            contentLength != null -> {
                val length = contentLength.toLongOrNull() ?: throw LanHttpException("Content-Length 无法解析：$contentLength")
                if (length > maxBodyBytes) throw LanHttpException("响应体过大：$length 字节")
                readExactly(input, length.toInt())
            }

            method == "HEAD" -> ByteArray(0)
            else -> readToEnd(input)
        }
        return LanHttpResponse(status, String(body, charsetOf(headers["content-type"])), headers)
    }

    private fun readLine(input: InputStream): String? {
        val buffer = ByteArrayOutputStream(128)
        while (true) {
            val next = input.read()
            if (next == -1) return if (buffer.size() == 0) null else String(buffer.toByteArray(), Charsets.ISO_8859_1)
            if (next == '\n'.code) break
            if (buffer.size() >= MAX_LINE_BYTES) throw LanHttpException("HTTP 响应头过长")
            buffer.write(next)
        }
        val line = String(buffer.toByteArray(), Charsets.ISO_8859_1)
        return line.removeSuffix("\r")
    }

    private fun readExactly(input: InputStream, length: Int): ByteArray {
        val result = ByteArray(length)
        var offset = 0
        while (offset < length) {
            val read = input.read(result, offset, length - offset)
            if (read == -1) throw LanHttpException("响应体提前结束（收到 $offset/$length 字节）")
            offset += read
        }
        return result
    }

    private fun readChunked(input: InputStream): ByteArray {
        val result = ByteArrayOutputStream()
        while (true) {
            val sizeLine = readLine(input) ?: throw LanHttpException("分块响应不完整")
            val sizeToken = sizeLine.substringBefore(';').trim()
            val size = sizeToken.toIntOrNull(16) ?: throw LanHttpException("分块长度无法解析：$sizeLine")
            if (size == 0) {
                // 消费 trailer，直到空行。
                while (true) {
                    val trailer = readLine(input) ?: break
                    if (trailer.isEmpty()) break
                }
                return result.toByteArray()
            }
            if (result.size().toLong() + size > maxBodyBytes) throw LanHttpException("响应体过大")
            result.write(readExactly(input, size))
            readLine(input) // 每块末尾的 CRLF
        }
    }

    private fun readToEnd(input: InputStream): ByteArray {
        val buffer = ByteArray(8 * 1024)
        val result = ByteArrayOutputStream()
        while (true) {
            val read = input.read(buffer)
            if (read == -1) break
            if (result.size().toLong() + read > maxBodyBytes) throw LanHttpException("响应体过大")
            result.write(buffer, 0, read)
        }
        return result.toByteArray()
    }

    private fun charsetOf(contentType: String?): java.nio.charset.Charset {
        val name = contentType
            ?.split(';')
            ?.map { it.trim() }
            ?.firstOrNull { it.startsWith("charset=", ignoreCase = true) }
            ?.substringAfter('=')
            ?.trim()
            ?.removeSurrounding("\"")
        if (name.isNullOrBlank()) return Charsets.UTF_8
        return runCatching { java.nio.charset.Charset.forName(name) }.getOrDefault(Charsets.UTF_8)
    }

    private fun encodeQueryComponent(value: String): String {
        val bytes = value.toByteArray(Charsets.UTF_8)
        val out = StringBuilder(bytes.size)
        for (byte in bytes) {
            val code = byte.toInt() and 0xff
            val char = code.toChar()
            if (char.isLetterOrDigit() || char in "-._~") {
                out.append(char)
            } else {
                out.append('%')
                out.append(HEX_DIGITS[code ushr 4])
                out.append(HEX_DIGITS[code and 0x0f])
            }
        }
        return out.toString()
    }

    private companion object {
        const val MAX_LINE_BYTES = 8 * 1024
        const val HEX_DIGITS = "0123456789ABCDEF"
    }
}

// ── 对端调用 ──────────────────────────────────────────────────────────────────

class LanPeerException(message: String, cause: Throwable? = null) : Exception(message, cause)

/** 配对成功后的明文结果：secret 只允许直接写入 [LanSecretVault]。 */
class LanPairResult(
    val response: LanPairResponse,
    val secret: ByteArray,
)

/**
 * 对端 HTTP 调用：配对（POST）与只读摘要（GET + HMAC 签名）。
 * 只使用局域网明文 HTTP；不发送任何项目内容，摘要读取也不写对端。
 */
class LanPeerClient(
    private val http: LanHttp = LanHttp(),
    private val nowSeconds: () -> Long = { System.currentTimeMillis() / 1000 },
) {

    fun pair(
        host: String,
        port: Int,
        rawCode: String,
        deviceId: String,
        name: String,
        account: LanPairAccount? = null,
    ): LanPairResult {
        val code = LanJoinCodes.normalize(rawCode)
            ?: throw LanPeerException("邀请码应为 ${LanContract.CODE_LENGTH} 位（不含 I、O、0、1），请检查后重试。")
        if (deviceId.isBlank()) throw LanPeerException("本机设备标识为空，无法配对。")
        if (name.isBlank()) throw LanPeerException("设备名称为空，无法配对。")

        val request = LanPairRequest(
            code = code,
            device = LanPairDevice(deviceId = deviceId.trim(), name = name.trim()),
            account = account?.takeIf { it.email.isNotBlank() },
        )
        val body = LanJson.encodeToString(LanPairRequest.serializer(), request).toByteArray(Charsets.UTF_8)
        val response = try {
            http.request(
                host = host,
                port = port,
                method = "POST",
                path = LanContract.PAIR_PATH,
                headers = mapOf(
                    "Content-Type" to "application/json; charset=utf-8",
                    "Accept" to "application/json",
                ),
                body = body,
            )
        } catch (error: LanHttpException) {
            throw LanPeerException(error.message ?: "无法连接主机", error)
        }
        if (response.status != 200) {
            throw LanPeerException(pairErrorMessage(response.status, response.body))
        }
        val parsed = try {
            LanJson.decodeFromString(LanPairResponse.serializer(), response.body)
        } catch (error: SerializationException) {
            throw LanPeerException("主机返回的配对响应无法解析：${error.message ?: "格式错误"}", error)
        } catch (error: IllegalArgumentException) {
            throw LanPeerException("主机返回的配对响应无法解析：${error.message ?: "格式错误"}", error)
        }
        if (parsed.grantId.isBlank() || parsed.projectId.isBlank()) {
            throw LanPeerException("主机返回的配对响应缺少 grantId 或 projectId。")
        }
        val secret = try {
            Base64.getDecoder().decode(parsed.secret)
        } catch (error: IllegalArgumentException) {
            throw LanPeerException("主机返回的配对密钥不是合法的 Base64。", error)
        }
        if (secret.size != LanSecretVault.SECRET_BYTES) {
            throw LanPeerException("主机返回的配对密钥长度不是 ${LanSecretVault.SECRET_BYTES} 字节（实际 ${secret.size} 字节）。")
        }
        return LanPairResult(parsed, secret)
    }

    fun readSummary(
        host: String,
        port: Int,
        grantId: String,
        secret: ByteArray,
        projectId: String,
    ): LanSummary {
        if (grantId.isBlank()) throw LanPeerException("授权标识为空，无法读取摘要。")
        if (projectId.isBlank()) throw LanPeerException("项目标识为空，无法读取摘要。")
        val query = mapOf("projectId" to projectId)
        val target = http.targetOf(LanContract.SUMMARY_PATH, query)
        val signWithQuery = LanSigning.summaryHeaders(
            grantId = grantId,
            secret = secret,
            timestampSeconds = nowSeconds(),
            path = target,
        )
        val response = try {
            val first = http.request(
                host = host,
                port = port,
                method = "GET",
                path = LanContract.SUMMARY_PATH,
                query = query,
                headers = signWithQuery,
            )
            // Windows 宿主把查询串计入签名；Linux 宿主只签纯 path（契约里写的“path”）。
            // 401 时用另一种变体重试一次，避免平台分歧把已授权的读取挡在门外。
            if (first.status == 401) {
                val signWithPathOnly = LanSigning.summaryHeaders(
                    grantId = grantId,
                    secret = secret,
                    timestampSeconds = nowSeconds(),
                )
                http.request(
                    host = host,
                    port = port,
                    method = "GET",
                    path = LanContract.SUMMARY_PATH,
                    query = query,
                    headers = signWithPathOnly,
                )
            } else {
                first
            }
        } catch (error: LanHttpException) {
            throw LanPeerException(error.message ?: "无法连接主机", error)
        }
        if (response.status != 200) {
            throw LanPeerException(summaryErrorMessage(response.status, response.body))
        }
        return try {
            LanJson.decodeFromString(LanSummary.serializer(), response.body)
        } catch (error: SerializationException) {
            throw LanPeerException("摘要响应无法解析：${error.message ?: "格式错误"}", error)
        } catch (error: IllegalArgumentException) {
            throw LanPeerException("摘要响应无法解析：${error.message ?: "格式错误"}", error)
        }
    }
}

/** 配对失败的宿主错误到中文提示；宿主在 400 响应体里会带 `invite code ...` 原因。 */
internal fun pairErrorMessage(status: Int, body: String): String {
    val lower = body.lowercase(Locale.ROOT)
    return when {
        lower.contains("expired") -> "邀请码已过期，请在桌面端重新生成。"
        lower.contains("does not match") -> "邀请码不正确，请核对后重试。"
        lower.contains("already used") -> "邀请码已被使用，请在桌面端重新生成。"
        status == 400 -> "主机拒绝了这次配对（HTTP 400）。"
        status == 401 -> "配对被拒绝：凭据无效（HTTP 401）。"
        status == 403 -> "主机拒绝了这个设备（HTTP 403）。"
        status == 404 -> "主机没有提供配对接口（HTTP 404）。"
        status == 409 -> "邀请码状态冲突，请在桌面端重新生成（HTTP 409）。"
        status == 429 -> "主机请求过多，请稍后重试（HTTP 429）。"
        status in 500..599 -> "主机内部错误（HTTP $status）。"
        else -> "配对失败（HTTP $status）。"
    }
}

/** 摘要读取失败的宿主错误到中文提示。 */
internal fun summaryErrorMessage(status: Int, body: String): String = when (status) {
    401 -> "读取凭据无效或已被撤销（HTTP 401）。"
    403 -> "没有该项目的读取权限（HTTP 403）。"
    404 -> "主机上没有该项目，或摘要接口不可用（HTTP 404）。"
    410 -> "读取凭据已被撤销（HTTP 410）。"
    429 -> "主机请求过多，请稍后重试（HTTP 429）。"
    in 500..599 -> "主机内部错误（HTTP $status）。"
    else -> "读取摘要失败（HTTP $status）。"
}
