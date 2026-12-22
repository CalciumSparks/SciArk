package com.sciark.android.data

import java.util.Locale
import kotlinx.serialization.Serializable

/**
 * `app.updateSettings` 的返回结果。
 *
 * 与内核 `sciark-release@1` 协议保持一致：Android 端把更新源设置保存在共享内核
 * （发布清单地址、GitHub `owner/repo`、启动时自动检查、检查到新版本后自动下载并校验），
 * 不保存检查结果，也不缓存清单内容。
 */
@Serializable
data class UpdateSettings(
    val manifestUrl: String = "",
    val githubRepo: String = "",
    val autoCheck: Boolean = true,
    val autoUpdate: Boolean = true,
)

/** `app.updateSettings` / `app.saveUpdateSettings` 的返回外壳。 */
@Serializable
data class UpdateSettingsResult(val settings: UpdateSettings = UpdateSettings())

/**
 * `app.saveUpdateSettings` 的入参。
 *
 * 四个字段都是可缺省的：null 不进入 JSON，内核保留已保存的值；空字符串表示清除
 * 发布清单地址或 GitHub 仓库。
 */
@Serializable
data class SaveUpdateSettingsParams(
    val manifestUrl: String? = null,
    val githubRepo: String? = null,
    val autoCheck: Boolean? = null,
    val autoUpdate: Boolean? = null,
)

/**
 * 发布清单中单个平台的资产条目。
 *
 * 清单里的 `assets` 可以缺省，因此这里只做宽松解析：缺字段时保持默认值，
 * 由界面决定是否展示。
 */
@Serializable
data class ReleaseAsset(
    val file: String = "",
    val bytes: Long = 0L,
    val sha256: String = "",
)

/**
 * `app.checkUpdate` 的返回结果。
 *
 * [asset] 为 null 表示清单中没有当前平台的资产条目，或者调用方没有传 platform。
 * [source] 为 `manifest` 或 `github`；GitHub 源会额外返回 [downloadUrl] 与 [releaseUrl]。
 * [sourceNote] 是内核在自动模式下回退更新源时给出的说明。
 */
@Serializable
data class UpdateCheckResult(
    val current: String = "",
    val latest: String = "",
    val available: Boolean = false,
    val channel: String = "",
    val notes: String = "",
    val asset: ReleaseAsset? = null,
    val checkedAt: String = "",
    val source: String = "",
    val downloadUrl: String? = null,
    val releaseUrl: String? = null,
    val sourceNote: String? = null,
)

/**
 * `app.checkUpdate` 的入参。
 *
 * manifestUrl 为空时由内核使用 `app.saveUpdateSettings` 保存的地址；platform 为空时
 * 内核不返回资产条目；source 缺省为 `auto`；refresh 为 true 时跳过 GitHub 响应缓存；
 * githubRepo 为本次检查覆盖已保存的仓库。
 */
@Serializable
data class CheckUpdateParams(
    val manifestUrl: String? = null,
    val platform: String? = null,
    val source: String? = null,
    val refresh: Boolean? = null,
    val githubRepo: String? = null,
)

/**
 * 更新检查的常量与显示规则。
 *
 * 检查由共享内核读取发布清单并比较版本；更新包由 Android 客户端通过 HTTPS 下载，
 * 校验大小与 SHA-256 后再交给系统安装器，由用户确认安装。
 */
object UpdateRules {

    /** 提供更新检查 RPC 的内核版本；低于该版本会返回 unknown_method。 */
    const val REQUIRED_CORE_VERSION: String = "0.15.0"

    /** 与内核 `app.saveUpdateSettings` 的 manifestUrl 长度上限一致。 */
    const val MAX_MANIFEST_URL_LENGTH: Int = 500

    /** 与内核读取清单时的字节上限一致（64 KB）。 */
    const val MAX_MANIFEST_BYTES: Long = 65536L

    /** 清单内 asset.file 的长度上限。 */
    const val MAX_ASSET_FILE_LENGTH: Int = 200

    /** 清单内 asset.bytes 的上限。 */
    const val MAX_ASSET_BYTES: Long = 1_000_000_000_000L

    /** `app.checkUpdate` 使用的平台名。 */
    const val PLATFORM_ANDROID: String = "android"

    /** 未配置 GitHub 仓库时界面上预填的默认仓库。 */
    const val DEFAULT_GITHUB_REPO: String = "CalciumSparks/SciArk"

    /** 与内核 `params.githubRepo` 的长度上限一致。 */
    const val MAX_GITHUB_REPO_LENGTH: Int = 100

    /** 内核缺少更新 RPC 时给用户看的中文提示，原样展示，不伪造结果。 */
    const val MISSING_CORE_MESSAGE: String = "当前原生内核尚未包含更新检查（需要 0.15.0）"

    /** 结果卡片底部说明：下载与安装的边界。 */
    const val DOWNLOAD_BOUNDARY_NOTE: String =
        "下载走 HTTPS 并校验大小与 SHA-256；Android 安装由系统安装器确认，应用不会静默安装。"

    /** 空字符串表示“未配置”，原样保留；其余情况去掉首尾空白。 */
    fun normalizeManifestUrl(raw: String): String = raw.trim()

    /** 是否已经配置发布清单地址。 */
    fun isConfigured(manifestUrl: String): Boolean = normalizeManifestUrl(manifestUrl).isNotEmpty()

    /**
     * 校验发布清单地址。
     *
     * 空字符串合法（表示未配置）；其余必须是 http(s) URL 或绝对路径。
     *
     * @return 错误文案；null 表示通过。
     */
    fun validateManifestUrl(raw: String): String? {
        val url = normalizeManifestUrl(raw)
        if (url.isEmpty()) return null
        if (url.length > MAX_MANIFEST_URL_LENGTH) {
            return "发布清单地址不能超过 $MAX_MANIFEST_URL_LENGTH 个字符"
        }
        if (url.contains(' ')) return "发布清单地址不能包含空格"
        return if (isHttpUrl(url) || isAbsolutePath(url)) null else {
            "发布清单地址必须是 http(s) URL 或本机绝对路径"
        }
    }

    /**
     * 校验 GitHub 仓库 slug（`owner/repo`）。
     *
     * 空字符串合法（表示未配置仓库）；其余必须恰好一个斜杠，两段字符只能包含字母、
     * 数字与 `-_.`，且不以点开头或结尾。与内核 `validate_github_repo` 一致。
     *
     * @return 错误文案；null 表示通过。
     */
    fun validateGithubRepo(raw: String): String? {
        val repo = normalizeGithubRepo(raw)
        if (repo.isEmpty()) return null
        if (repo.length > MAX_GITHUB_REPO_LENGTH) {
            return "GitHub 仓库不能超过 $MAX_GITHUB_REPO_LENGTH 个字符"
        }
        val parts = repo.split('/')
        if (parts.size != 2) return "GitHub 仓库必须是 owner/repo 形式"
        return if (parts.all(::isSafeRepoPart)) null else "GitHub 仓库只能包含字母、数字、-、_、.，且不以点开头或结尾"
    }

    /** 空字符串表示“未配置”，其余去掉首尾空白。 */
    fun normalizeGithubRepo(raw: String): String = raw.trim()

    /** 展示用仓库标签：空串表示未配置。 */
    fun githubRepoLabel(repo: String): String {
        val normalized = normalizeGithubRepo(repo)
        return normalized.ifEmpty { "（未配置）" }
    }

    /** 检查结果来源的中文标签。 */
    fun describeSource(source: String): String = when (source.trim().lowercase(Locale.ROOT)) {
        "github" -> "GitHub Release"
        "manifest" -> "发布清单"
        else -> "—"
    }

    /** 检查结果来源与可下载性的简短说明。 */
    fun describeUpdateSource(result: UpdateCheckResult?): String {
        if (result == null) return "尚未检查"
        val label = describeSource(result.source)
        val suffix = if (!result.downloadUrl.isNullOrBlank()) {
            "可直接下载更新包"
        } else {
            "仅比较版本，不提供直接下载地址"
        }
        return "$label · $suffix"
    }

    /** 排序/展示用：把平台名规范成小写，空串表示“不指定”。 */
    fun normalizePlatform(platform: String): String = platform.trim().lowercase(Locale.ROOT)

    /** 检查结果的短状态。 */
    fun statusLabel(available: Boolean): String = if (available) "有新版本" else "已是最新"

    /** 资产条目的一行摘要；没有资产时说明缺省而不是猜测。 */
    fun assetSummary(asset: ReleaseAsset?): String {
        if (asset == null) return "清单未附带 Android 资产"
        val file = asset.file.trim()
        val name = if (file.isEmpty()) "（未命名文件）" else file
        return "$name · ${formatBytes(asset.bytes)}"
    }

    /** 字节数 → 便于阅读的 KB/MB/GB 文案。 */
    fun formatBytes(bytes: Long): String {
        if (bytes < 1024L) return "$bytes B"
        val kb = bytes / 1024.0
        if (kb < 1024.0) return String.format(Locale.ROOT, "%.1f KB", kb)
        val mb = kb / 1024.0
        if (mb < 1024.0) return String.format(Locale.ROOT, "%.1f MB", mb)
        return String.format(Locale.ROOT, "%.1f GB", mb / 1024.0)
    }

    /**
     * 把一次调用失败翻译成界面文案。
     *
     * 内核缺少 RPC（打包的 JNI 仍是 0.14.0）时固定返回 [MISSING_CORE_MESSAGE]，
     * 其余情况带 code 便于排查，绝不假装成功。
     */
    fun describeFailure(subject: String, failure: Throwable): String {
        val core = failure as? CoreException
        if (core != null) {
            if (CoreAvailability.isMissing(core.code)) return MISSING_CORE_MESSAGE
            val code = core.code.trim()
            val message = core.message?.trim().orEmpty()
            return when {
                code.isNotEmpty() && message.isNotEmpty() -> "${subject}失败：$message（$code）"
                message.isNotEmpty() -> "${subject}失败：$message"
                code.isNotEmpty() -> "${subject}失败：$code"
                else -> "${subject}失败"
            }
        }
        val message = failure.message?.trim().orEmpty()
        return if (message.isEmpty()) "${subject}失败" else "${subject}失败：$message"
    }

    private fun isSafeRepoPart(part: String): Boolean {
        if (part.isEmpty() || part == "." || part == "..") return false
        if (part.startsWith('.') || part.endsWith('.')) return false
        return part.all { ch ->
            (ch in 'a'..'z') || (ch in 'A'..'Z') || (ch in '0'..'9') ||
                ch == '-' || ch == '_' || ch == '.'
        }
    }

    private fun isHttpUrl(url: String): Boolean {
        if (!url.startsWith("http://") && !url.startsWith("https://")) return false
        return try {
            val uri = java.net.URI(url)
            !uri.host.isNullOrBlank()
        } catch (_: Exception) {
            false
        }
    }

    private fun isAbsolutePath(path: String): Boolean {
        if (path.startsWith("/")) return true
        return path.length >= 3 &&
            path[0].isLetter() &&
            path[1] == ':' &&
            (path[2] == '/' || path[2] == '\\')
    }
}
