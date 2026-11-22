package com.sciark.android.data

import java.net.URLDecoder
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.Charset
import java.nio.charset.CodingErrorAction
import java.nio.charset.StandardCharsets
import java.util.Locale

/**
 * M2.3a RIS 导入的纯逻辑：不引用 Android 类，便于 JVM 单元测试。
 *
 * SAF 只给出 content:// URI；Android 端把文本读进内存后，直接把 RIS 文本交给
 * `papers.importRis`，由共享内核完成解析、去重与 SQLite 落库。这里只负责
 * 文件名、大小、编码与记录标记的预校验，绝不自行构造题录或伪造导入结果。
 */
object RisFiles {
    /** 与内核 `papers.importRis` 的 RIS 文本上限保持一致（10 MB）。 */
    const val MAX_BYTES: Long = 10L * 1024L * 1024L

    /** 内核单次解析上限；超出时让用户拆分，避免静默丢弃记录。 */
    const val MAX_RECORDS: Int = 500

    /** RIS 的注册 MIME；多数校园数据库导出时会标成 text/plain 或 octet-stream。 */
    const val MIME = "application/x-research-info-systems"

    const val MIME_TEXT = "text/plain"

    /** 扩展名兜底：选择器允许所有文件，随后由 [validate] 按内容判定。 */
    const val MIME_ANY = "*/*"

    /** 交给 `ActivityResultContracts.OpenDocument` 的 MIME 过滤链。 */
    val MIME_TYPES: Array<String> = arrayOf(MIME, MIME_TEXT, MIME_ANY)

    /** 校园数据库导入统一标记来源与标签，与内核契约保持一致。 */
    const val SOURCE: String = "campus"

    const val TAG: String = "Campus"

    private const val FALLBACK_NAME = "import.ris"

    private val RIS_START = Regex("(?m)^\\s*TY\\s{1,4}-")

    private val RIS_END = Regex("(?m)^\\s*ER\\s{1,4}-")

    private val UNSAFE_NAME = Regex("[\\u0000-\\u001f\"<>|:*?]")

    fun isRisName(name: String): Boolean = name.trim().endsWith(".ris", ignoreCase = true)

    /** 只保留用户可读文件名；不强制补 .ris 扩展名（扩展名只用于提示，内容才是判据）。 */
    fun displayName(raw: String?, fallback: String = FALLBACK_NAME): String {
        val cleaned = raw
            ?.substringAfterLast('/')
            ?.substringAfterLast('\\')
            ?.trim()
            ?.takeIf { it.isNotEmpty() && it != "." && it != ".." }
            ?: fallback
        return cleaned.replace(UNSAFE_NAME, "_")
    }

    /** SAF 的 URI 末段可能只是 document id；仅作为拿不到 DISPLAY_NAME 时的兜底。 */
    fun fallbackNameFromUri(uri: String?): String {
        val last = uri
            ?.substringBefore('?')
            ?.substringBefore('#')
            ?.substringAfterLast('/')
            ?.takeIf { it.isNotBlank() }
            ?: return FALLBACK_NAME
        val decoded = runCatching {
            URLDecoder.decode(last, StandardCharsets.UTF_8.name())
        }.getOrDefault(last)
        val name = decoded.substringAfterLast(':').ifBlank { decoded }
        return displayName(name)
    }

    /** UTF-8 BOM 在解码后仍会留下 U+FEFF，先去掉再判断记录标记。 */
    fun stripBom(text: String): String = text.removePrefix("\uFEFF")

    /** 至少出现一条 RIS 记录开始或结束标记，才允许提交给内核。 */
    fun looksLikeRis(text: String): Boolean {
        val cleaned = stripBom(text)
        return RIS_START.containsMatchIn(cleaned) || RIS_END.containsMatchIn(cleaned)
    }

    /**
     * 估算提交的记录条数，只用于界面提示。
     * 标准 RIS 每条记录恰有一个 `TY  -`；残缺文件缺少 TY 时退回统计 `ER  -`。
     */
    fun countRecords(text: String): Int {
        val cleaned = stripBom(text)
        val starts = RIS_START.findAll(cleaned).count()
        if (starts > 0) return starts
        return RIS_END.findAll(cleaned).count()
    }

    /**
     * 校园 RIS 常见编码是 UTF-8（WOS/Zotero）和 GB18030（部分中文数据库）。
     * 先按 BOM 解码，再严格尝试 UTF-8，失败后回退 GB18030；都失败时按 UTF-8
     * 尽力解码，让内核返回明确的解析错误，而不是在客户端静默丢弃。
     */
    fun decode(bytes: ByteArray): String {
        if (bytes.size >= 2) {
            if (bytes[0] == 0xFF.toByte() && bytes[1] == 0xFE.toByte()) {
                return stripBom(String(bytes, StandardCharsets.UTF_16LE))
            }
            if (bytes[0] == 0xFE.toByte() && bytes[1] == 0xFF.toByte()) {
                return stripBom(String(bytes, StandardCharsets.UTF_16BE))
            }
        }
        if (bytes.size >= 3 &&
            bytes[0] == 0xEF.toByte() &&
            bytes[1] == 0xBB.toByte() &&
            bytes[2] == 0xBF.toByte()
        ) {
            return stripBom(decodeStrict(bytes, StandardCharsets.UTF_8))
        }
        decodeStrictOrNull(bytes, StandardCharsets.UTF_8)?.let { return it }
        decodeStrictOrNull(bytes, GB18030)?.let { return it }
        return String(bytes, StandardCharsets.UTF_8)
    }

    /** 返回面向用户的错误；可以提交时返回 null。 */
    fun validate(name: String, size: Long, text: String): String? {
        if (size <= 0L) return "RIS 文件为空，未导入"
        if (size > MAX_BYTES) return "RIS 超过 10 MB 上限，未导入"
        if (text.isBlank()) return "RIS 文件没有可读文本，未导入"
        if (!looksLikeRis(text)) {
            return if (isRisName(name)) {
                "「${displayName(name)}」里没有 RIS 记录标记（TY  - / ER  -），未导入"
            } else {
                "所选文件不是 RIS：需要 .ris 扩展名或包含 TY  - 记录"
            }
        }
        val records = countRecords(text)
        if (records > MAX_RECORDS) {
            return "RIS 单次最多 $MAX_RECORDS 条记录（本文件约 $records 条），请拆分后再导入"
        }
        return null
    }

    private fun decodeStrict(bytes: ByteArray, charset: Charset): String =
        try {
            charset.newDecoder()
                .onMalformedInput(CodingErrorAction.REPORT)
                .onUnmappableCharacter(CodingErrorAction.REPORT)
                .decode(ByteBuffer.wrap(bytes))
                .toString()
        } catch (e: CharacterCodingException) {
            // 调用方已经排除了 BOM 分支，这里只可能是非法字节序列；保留错误语义。
            String(bytes, charset)
        }

    private fun decodeStrictOrNull(bytes: ByteArray, charset: Charset): String? =
        try {
            charset.newDecoder()
                .onMalformedInput(CodingErrorAction.REPORT)
                .onUnmappableCharacter(CodingErrorAction.REPORT)
                .decode(ByteBuffer.wrap(bytes))
                .toString()
        } catch (e: CharacterCodingException) {
            null
        }

    private val GB18030: Charset by lazy { Charset.forName("GB18030") }
}

/** 文献库「导入 RIS」的进度/结果/错误；与 PDF 导入状态分开，互不覆盖。 */
data class RisImportUiState(
    val importing: Boolean = false,
    val fileName: String = "",
    val outcome: RisImportOutcome? = null,
    val error: String? = null,
)

/**
 * 一次 RIS 导入的内核真实计数。
 *
 * `imported = 0` 时不能显示成“成功导入”：全部重复与完全没有可解析记录都会
 * 如实呈现，界面据此选择中性/警示色，绝不伪造成功态。
 */
data class RisImportOutcome(
    val imported: Int = 0,
    val duplicates: Int = 0,
    val submitted: Int = 0,
) {
    val hasImported: Boolean get() = imported > 0

    val duplicateOnly: Boolean get() = imported == 0 && duplicates > 0

    val empty: Boolean get() = imported == 0 && duplicates == 0

    val title: String
        get() = if (hasImported) "RIS 导入完成" else "没有新增文献"

    val message: String
        get() = buildString {
            when {
                hasImported && duplicates > 0 ->
                    append("新增 $imported 条文献，跳过 $duplicates 条重复记录。")

                hasImported ->
                    append("新增 $imported 条文献。")

                duplicateOnly ->
                    append("提交的 $duplicates 条记录都已在文献库中，没有重复写入。")

                else ->
                    append("内核没有从这份 RIS 中解析出可导入记录。")
            }
            if (submitted > 0) {
                append(" 共提交 $submitted 条记录。")
            }
        }
}
