package com.sciark.android.data

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.core.content.FileProvider
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest
import java.util.Locale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/**
 * 更新包下载与校验的纯规则。
 *
 * 下载目标必须是 HTTPS；仅 localhost / 127.0.0.1 / [::1] 允许 http://（便于本地测试）。
 * 资产文件名与 SHA-256 必须通过校验后才允许写入缓存并交给系统安装器。
 */
object UpdateDownloadRules {

    /** 单个更新包的下载上限（1 GB）。 */
    const val MAX_DOWNLOAD_BYTES: Long = 1_000_000_000L

    /** 资产文件名长度上限，与发布清单契约一致。 */
    const val MAX_FILE_NAME_LENGTH: Int = 200

    /** 版本目录名长度上限。 */
    const val MAX_VERSION_DIR_LENGTH: Int = 40

    /** 进度回调的最小间隔字节数，避免高频率更新界面状态。 */
    const val PROGRESS_STEP_BYTES: Long = 256L * 1024L

    /** 下载 URL 是否允许：仅 https，或回环地址上的 http。 */
    fun isAllowedDownloadUrl(url: String): Boolean {
        val raw = url.trim()
        if (raw.isEmpty() || raw.any { it.isWhitespace() }) return false
        val parsed = try {
            java.net.URI(raw)
        } catch (_: Exception) {
            return false
        }
        val scheme = parsed.scheme?.lowercase(Locale.ROOT) ?: return false
        val host = (parsed.host ?: parsed.rawAuthority?.substringAfterLast('@')?.substringBefore(':'))
            ?.lowercase(Locale.ROOT)
            ?.removeSurrounding("[", "]")
        if (host.isNullOrBlank()) return false
        if (parsed.userInfo != null) return false
        return when (scheme) {
            "https" -> true
            "http" -> EndpointPolicy.isLoopbackHost(host)
            else -> false
        }
    }

    /**
     * 校验 Android 更新包文件名。
     *
     * 只允许单个文件名：非空、不超过 200 字符、不含路径分隔符/冒号/控制字符，
     * 且以 `.apk` 结尾（不区分大小写，Android 端只接受 APK）。
     *
     * @return 错误文案；null 表示通过。
     */
    fun validateAssetFileName(file: String): String? {
        if (file.isEmpty()) return "更新包文件名为空"
        if (file.length > MAX_FILE_NAME_LENGTH) return "更新包文件名不能超过 $MAX_FILE_NAME_LENGTH 个字符"
        if (file == "." || file == "..") return "更新包文件名不合法"
        if (file.any { it == '/' || it == '\\' || it == ':' || it.isISOControl() }) {
            return "更新包文件名不能包含路径分隔符、冒号或控制字符"
        }
        if (!file.endsWith(".apk", ignoreCase = true)) return "更新包文件名必须以 .apk 结尾"
        return null
    }

    /** 规范化 SHA-256：必须正好 64 位十六进制字符；返回小写；否则 null。 */
    fun normalizeSha256(raw: String): String? {
        val value = raw.trim()
        if (value.length != 64) return null
        if (!value.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }) return null
        return value.lowercase(Locale.ROOT)
    }

    /** 版本号 → 安全的缓存子目录名（仅数字、点、连字符，最多 40 字符）。 */
    fun safeVersionDir(version: String): String? {
        val value = version.trim()
        if (value.isEmpty() || value.length > MAX_VERSION_DIR_LENGTH) return null
        if (!value.all { it in '0'..'9' || it == '.' || it == '-' }) return null
        if (value == "." || value == "..") return null
        if (value.contains("..")) return null
        return value
    }

    /** 下载进度百分比文案：总大小未知时返回 null。 */
    fun formatPercent(done: Long, total: Long): String? {
        if (total <= 0L) return null
        val percent = ((done.coerceAtLeast(0L) * 100.0) / total.toDouble())
            .coerceIn(0.0, 100.0)
        return "${percent.toInt()}%"
    }
}

/** 下载或校验更新包失败时抛出，消息面向用户。 */
class UpdateDownloadException(message: String) : Exception(message)

/**
 * 更新包下载器：HTTPS 流式写入临时 `.part` 文件，边写边算 SHA-256，校验通过后
 * 原子重命名为目标文件；任何失败都会删除临时文件，不留下半成品。
 *
 * 默认用 [URL.openConnection] 建立 [HttpURLConnection]，单测可注入自定义 connect。
 */
class UpdateDownloader(
    private val connect: (String) -> HttpURLConnection = {
        URL(it).openConnection() as HttpURLConnection
    },
) {

    suspend fun download(
        url: String,
        expectedBytes: Long,
        expectedSha256: String,
        target: File,
        onProgress: (Long, Long) -> Unit = { _, _ -> },
    ): File = withContext(Dispatchers.IO) {
        downloadBlocking(url, expectedBytes, expectedSha256, target, onProgress)
    }

    /** 阻塞式下载；调用方负责在 IO 线程执行（suspend 版本已处理）。 */
    fun downloadBlocking(
        url: String,
        expectedBytes: Long,
        expectedSha256: String,
        target: File,
        onProgress: (Long, Long) -> Unit = { _, _ -> },
    ): File {
        if (!UpdateDownloadRules.isAllowedDownloadUrl(url)) {
            throw UpdateDownloadException("更新包地址只允许 HTTPS（本地回环地址除外），已拒绝下载：${url.take(80)}")
        }
        if (expectedBytes !in 1L..UpdateDownloadRules.MAX_DOWNLOAD_BYTES) {
            throw UpdateDownloadException("更新包大小超出允许范围（1 字节到 1 GB）")
        }
        val sha = UpdateDownloadRules.normalizeSha256(expectedSha256)
            ?: throw UpdateDownloadException("发布清单的 SHA-256 格式无效")

        val parent = target.parentFile
        if (parent != null && !parent.exists() && !parent.mkdirs() && !parent.isDirectory) {
            throw UpdateDownloadException("无法创建更新包缓存目录")
        }
        val part = File(target.parentFile, "${target.name}.part")
        if (part.exists()) part.delete()
        return try {
            downloadOnce(url, expectedBytes, sha, target, part, onProgress, MAX_REDIRECTS)
        } catch (failure: UpdateDownloadException) {
            part.delete()
            throw failure
        } catch (failure: IOException) {
            part.delete()
            throw UpdateDownloadException("下载更新包失败：${failure.message ?: failure::class.java.simpleName}")
        } catch (failure: SecurityException) {
            part.delete()
            throw UpdateDownloadException("下载更新包失败：${failure.message ?: "没有写入缓存目录的权限"}")
        }
    }

    private fun downloadOnce(
        url: String,
        expectedBytes: Long,
        sha: String,
        target: File,
        part: File,
        onProgress: (Long, Long) -> Unit,
        redirectsLeft: Int,
    ): File {
        var connection: HttpURLConnection? = null
        try {
            connection = try {
                connect(url)
            } catch (failure: IOException) {
                throw UpdateDownloadException("无法连接更新包地址：${failure.message ?: failure::class.java.simpleName}")
            }
            connection.requestMethod = "GET"
            connection.connectTimeout = CONNECT_TIMEOUT_MS
            connection.readTimeout = READ_TIMEOUT_MS
            connection.instanceFollowRedirects = true
            connection.useCaches = false
            connection.setRequestProperty("Accept", "application/octet-stream")
            val status = try {
                connection.responseCode
            } catch (failure: IOException) {
                throw UpdateDownloadException("无法读取更新包响应：${failure.message ?: failure::class.java.simpleName}")
            }
            // GitHub 资产会把请求重定向到 objects.githubusercontent.com；部分 Android
            // 版本的标准库不会自动跟随重定向，这里显式读取 Location 再重新打开（带次数上限）。
            if (status in 300..399) {
                val location = connection.getHeaderField("Location")
                if (location.isNullOrBlank()) {
                    throw UpdateDownloadException("下载更新包失败：HTTP $status 缺少重定向地址")
                }
                val next = URL(URL(url), location).toString()
                if (!UpdateDownloadRules.isAllowedDownloadUrl(next)) {
                    throw UpdateDownloadException("更新包重定向到不安全的地址，已拒绝下载。")
                }
                if (redirectsLeft <= 0) {
                    throw UpdateDownloadException("下载更新包失败：重定向次数过多")
                }
                connection.disconnect()
                connection = null
                return downloadOnce(next, expectedBytes, sha, target, part, onProgress, redirectsLeft - 1)
            }
            if (status !in 200..299) {
                throw UpdateDownloadException("下载更新包失败：HTTP $status")
            }

            val contentLength = connection.contentLengthLong
            if (contentLength > 0L && contentLength != expectedBytes) {
                throw UpdateDownloadException("更新包校验失败：服务器声明的大小与发布清单不一致，已取消下载。")
            }

            val digest = MessageDigest.getInstance("SHA-256")
            var total = 0L
            var nextReport = 0L
            var lastReportAt = 0L
            val buffer = ByteArray(BUFFER_BYTES)
            connection.inputStream.use { input ->
                FileOutputStream(part).use { output ->
                    while (true) {
                        val read = input.read(buffer)
                        if (read < 0) break
                        total += read
                        if (total > expectedBytes) {
                            throw UpdateDownloadException(
                                "更新包校验失败：SHA-256 或大小与发布清单不一致，已丢弃下载文件。",
                            )
                        }
                        output.write(buffer, 0, read)
                        digest.update(buffer, 0, read)
                        val now = System.currentTimeMillis()
                        if (total >= nextReport || now - lastReportAt >= PROGRESS_INTERVAL_MS) {
                            onProgress(total, expectedBytes)
                            nextReport = total + UpdateDownloadRules.PROGRESS_STEP_BYTES
                            lastReportAt = now
                        }
                    }
                    output.flush()
                }
            }

            val actualSha = digest.digest().joinToString("") {
                String.format(Locale.ROOT, "%02x", it.toInt() and 0xff)
            }
            if (total != expectedBytes) {
                throw UpdateDownloadException(
                    "更新包校验失败：SHA-256 或大小与发布清单不一致，已丢弃下载文件。",
                )
            }
            if (actualSha != sha) {
                throw UpdateDownloadException(
                    "更新包校验失败：SHA-256 或大小与发布清单不一致，已丢弃下载文件。",
                )
            }
            onProgress(total, expectedBytes)

            if (target.exists() && !target.delete()) {
                throw UpdateDownloadException("无法替换已存在的更新包文件")
            }
            if (!part.renameTo(target)) {
                // 某些文件系统不支持覆盖式重命名：复制完成后再清理临时文件。
                try {
                    part.copyTo(target, overwrite = true)
                    part.delete()
                } catch (failure: IOException) {
                    target.delete()
                    throw UpdateDownloadException("无法写入更新包文件：${failure.message ?: "未知错误"}")
                }
            }
            return target
        } finally {
            runCatching { connection?.disconnect() }
        }
    }

    private companion object {
        const val CONNECT_TIMEOUT_MS = 20_000
        const val READ_TIMEOUT_MS = 20_000
        const val BUFFER_BYTES = 64 * 1024
        const val PROGRESS_INTERVAL_MS = 150L
        const val MAX_REDIRECTS = 5
    }
}

/** 把下载并校验通过的 APK 交给 Android 系统安装器。 */
object UpdateApkInstaller {

    /** 系统安装器 Intent：通过 FileProvider 授予临时读取权限。 */
    fun installIntent(context: Context, apk: File): Intent {
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            apk,
        )
        return Intent(Intent.ACTION_VIEW).apply {
            setDataAndType(uri, "application/vnd.android.package-archive")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
    }

    /** 用户是否已允许本应用安装未知来源应用（minSdk 26 起系统按应用授权）。 */
    fun canInstallPackages(context: Context): Boolean =
        context.packageManager.canRequestPackageInstalls()

    /** 打开系统「安装未知应用」授权页。 */
    fun unknownSourcesSettingsIntent(context: Context): Intent =
        Intent(
            Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
            Uri.parse("package:${context.packageName}"),
        ).apply {
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
}

/** 缓存中未安装的更新包路径：cacheDir/updates/<version>/<fileName>。 */
fun unstagedApk(context: Context, version: String, fileName: String): File {
    val dirName = UpdateDownloadRules.safeVersionDir(version) ?: "unknown"
    return File(context.cacheDir, "updates/$dirName/$fileName")
}
