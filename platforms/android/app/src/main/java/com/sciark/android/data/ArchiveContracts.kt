package com.sciark.android.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Core 0.25（Phase 2）资料库契约：证据卡汇总与差异、学习材料导入与快照差异、
 * 笔记/截图/归档、术语表与精讲历史。
 *
 * Wire 字段与 Rust serde camelCase 输出一致；所有结果 DTO 给默认值并按宽松解析
 * 忽略未知字段。参数构造由 [ArchiveParams] 统一完成：可选字段为空或空白时省略，
 * 避免触发内核 deny_unknown_fields / 校验错误。
 */

// ── 证据卡：汇总 / 全部重验 / 差异 ──────────────────────────────────────────────

@Serializable
data class EvidenceStatusCount(
    val status: String = "",
    val count: Int = 0,
)

@Serializable
data class EvidenceSourceTypeCount(
    val sourceType: String = "",
    val count: Int = 0,
)

@Serializable
data class EvidencePaperSummary(
    val paperId: String = "",
    val paperTitle: String = "",
    val total: Int = 0,
    val active: Int = 0,
    val stale: Int = 0,
)

@Serializable
data class EvidenceSummaryDto(
    val schema: String = "sciark-evidence@1",
    val total: Int = 0,
    val active: Int = 0,
    val stale: Int = 0,
    val byStatus: List<EvidenceStatusCount> = emptyList(),
    val bySourceType: List<EvidenceSourceTypeCount> = emptyList(),
    val byPaper: List<EvidencePaperSummary> = emptyList(),
)

@Serializable
data class EvidenceRevalidateItem(
    val id: String = "",
    val paperId: String = "",
    val beforeStatus: String = "",
    val afterStatus: String = "",
    val reason: String = "",
)

@Serializable
data class EvidenceRevalidateAllResult(
    val revalidated: Int = 0,
    val active: Int = 0,
    val stale: Int = 0,
    val items: List<EvidenceRevalidateItem> = emptyList(),
)

@Serializable
data class EvidenceDiffExplanation(
    val status: String = "",
    val reason: String = "",
    val quoteFound: Boolean = false,
    val passageExists: Boolean = false,
    val beforeQuoteHash: String = "",
    val currentPassageHash: String? = null,
    val currentSnippet: String? = null,
    val message: String = "",
)

@Serializable
data class EvidenceDiffResult(
    val card: EvidenceCardDto = EvidenceCardDto(),
    val explanation: EvidenceDiffExplanation = EvidenceDiffExplanation(),
)

// ── 学习材料与快照 ──────────────────────────────────────────────────────────────

@Serializable
data class MaterialDto(
    val id: String = "",
    val projectId: String = "",
    val paperId: String = "",
    /** pdf | docx | md | txt | bibtex | ris */
    val kind: String = "",
    val fileName: String = "",
    val mime: String = "",
    val source: String = "",
    val storedPath: String = "",
    val sha256: String = "",
    val bytes: Long = 0L,
    val parserVersion: String = "",
    /** parsed | needs_manual | failed */
    val status: String = "parsed",
    val errorCode: String = "",
    val errorMessage: String = "",
    val pageCount: Long = 0L,
    val charCount: Long = 0L,
    val ingestedAt: String = "",
    val updatedAt: String = "",
)

@Serializable
data class MaterialListResult(
    val materials: List<MaterialDto> = emptyList(),
)

@Serializable
data class MaterialResult(
    val material: MaterialDto = MaterialDto(),
)

@Serializable
data class MaterialReadResult(
    val material: MaterialDto = MaterialDto(),
    val text: String = "",
)

@Serializable
data class MaterialCapabilityFormat(
    val id: String = "",
    val label: String = "",
    val input: String = "",
    val extractsText: Boolean = false,
)

@Serializable
data class MaterialCapabilityOcr(
    val available: Boolean = false,
    val note: String = "",
)

@Serializable
data class MaterialCapabilityLimits(
    val maxBytes: Long = 0L,
    val maxTextChars: Long = 0L,
)

@Serializable
data class MaterialCapabilities(
    val schema: String = "",
    val parserVersion: String = "",
    val formats: List<MaterialCapabilityFormat> = emptyList(),
    val ocr: MaterialCapabilityOcr = MaterialCapabilityOcr(),
    val limits: MaterialCapabilityLimits = MaterialCapabilityLimits(),
    val passageChars: Int = 0,
)

@Serializable
data class MaterialSnapshotMeta(
    val id: String = "",
    val projectId: String = "",
    val materialId: String = "",
    val capturedAt: String = "",
    val source: String = "",
    val sha256: String = "",
    val parserVersion: String = "",
    val contentHash: String = "",
    val passageCount: Int = 0,
)

@Serializable
data class MaterialSnapshotsResult(
    val snapshots: List<MaterialSnapshotMeta> = emptyList(),
)

@Serializable
data class MaterialSnapshotResult(
    val snapshot: MaterialSnapshotMeta = MaterialSnapshotMeta(),
)

@Serializable
data class MaterialDiffAdded(
    val ordinal: Int = 0,
    val textHash: String = "",
    val snippet: String = "",
)

@Serializable
data class MaterialDiffModified(
    val ordinal: Int = 0,
    val beforeHash: String = "",
    val afterHash: String = "",
    val snippet: String = "",
)

@Serializable
data class MaterialDiffRemoved(
    val ordinal: Int = 0,
    val textHash: String = "",
    val snippet: String = "",
)

@Serializable
data class MaterialDiffResult(
    val materialId: String = "",
    val from: MaterialSnapshotMeta? = null,
    val to: MaterialSnapshotMeta = MaterialSnapshotMeta(),
    val added: List<MaterialDiffAdded> = emptyList(),
    val modified: List<MaterialDiffModified> = emptyList(),
    val removed: List<MaterialDiffRemoved> = emptyList(),
    val unchanged: Int = 0,
    val summary: String = "",
)

@Serializable
data class MaterialImportText(
    val chars: Int = 0,
    val preview: String = "",
)

@Serializable
data class MaterialImportResult(
    val material: MaterialDto = MaterialDto(),
    val text: MaterialImportText = MaterialImportText(),
    val snapshot: MaterialSnapshotMeta = MaterialSnapshotMeta(),
    val passageCount: Int = 0,
    val paperId: String = "",
    val imported: Int? = null,
    val duplicates: Int? = null,
    val createdPaper: Boolean? = null,
)

// ── 笔记 / 截图 / 归档 ──────────────────────────────────────────────────────────

@Serializable
data class NoteLinkDto(
    val targetType: String = "",
    val targetId: String = "",
)

@Serializable
data class NoteDto(
    val id: String = "",
    val projectId: String = "",
    /** note | screenshot | archive */
    val kind: String = "note",
    val title: String = "",
    val body: String = "",
    val folder: String = "",
    val paperId: String = "",
    val evidenceCardId: String = "",
    val fileName: String = "",
    val storedPath: String = "",
    val sha256: String = "",
    val bytes: Long = 0L,
    val mime: String = "",
    val tags: List<String> = emptyList(),
    val links: List<NoteLinkDto> = emptyList(),
    val createdAt: String = "",
    val updatedAt: String = "",
)

@Serializable
data class NoteResult(
    val note: NoteDto = NoteDto(),
)

@Serializable
data class NoteListResult(
    val notes: List<NoteDto> = emptyList(),
)

@Serializable
data class NoteKindCount(
    val kind: String = "",
    val count: Int = 0,
)

@Serializable
data class NoteFolderSummary(
    val folder: String = "",
    val count: Int = 0,
    val kinds: List<NoteKindCount> = emptyList(),
)

@Serializable
data class NoteFoldersResult(
    val folders: List<NoteFolderSummary> = emptyList(),
    val total: Int = 0,
)

// ── 术语表 ──────────────────────────────────────────────────────────────────────

@Serializable
data class GlossaryTermDto(
    val id: String = "",
    val projectId: String = "",
    val term: String = "",
    val definition: String = "",
    val aliases: List<String> = emptyList(),
    val sourcePaperId: String = "",
    val sourcePassageId: String = "",
    val createdAt: String = "",
    val updatedAt: String = "",
)

@Serializable
data class GlossaryTermResult(
    val term: GlossaryTermDto = GlossaryTermDto(),
)

@Serializable
data class GlossaryListResult(
    val terms: List<GlossaryTermDto> = emptyList(),
)

// ── 精讲历史 ────────────────────────────────────────────────────────────────────

@Serializable
data class ExplainEntryDto(
    val id: String = "",
    val projectId: String = "",
    val paperId: String = "",
    val passageId: String = "",
    val sourceType: String = "",
    val sourceId: String = "",
    val sentence: String = "",
    /** sentence | term | formula | figure | table */
    val kind: String = "sentence",
    val context: String = "",
    val background: String = "",
    val answer: String = "",
    val modelId: String = "",
    val verified: Boolean = false,
    val createdAt: String = "",
)

@Serializable
data class ExplainEntryResult(
    val entry: ExplainEntryDto = ExplainEntryDto(),
)

@Serializable
data class ExplainHistoryResult(
    val entries: List<ExplainEntryDto> = emptyList(),
)

/** Request parameter DTOs kept for callers that prefer typed objects over builders. */
@Serializable
data class ProjectOnlyParams(
    val projectId: String,
)

@Serializable
data class MaterialIdParams(
    val projectId: String,
    val materialId: String,
)

@Serializable
data class MaterialDiffParams(
    val projectId: String,
    val materialId: String,
    val fromSnapshotId: String? = null,
    val toSnapshotId: String? = null,
)

/**
 * 0.25 参数构造器：只发送非空必需字段与用户提供的可选字段。
 * 所有 projectId / id 等做 trim；可选字符串为 null 或空白时省略；列表去空去重。
 */
object ArchiveParams {
    const val DEFAULT_MATERIALS_LIMIT: Int = 50
    const val MAX_MATERIALS_LIMIT: Int = 200
    const val DEFAULT_SNAPSHOTS_LIMIT: Int = 50
    const val MAX_SNAPSHOTS_LIMIT: Int = 200
    const val DEFAULT_NOTES_LIMIT: Int = 100
    const val MAX_NOTES_LIMIT: Int = 200
    const val DEFAULT_GLOSSARY_LIMIT: Int = 100
    const val MAX_GLOSSARY_LIMIT: Int = 200
    const val DEFAULT_EXPLAIN_LIMIT: Int = 50
    const val MAX_EXPLAIN_LIMIT: Int = 100

    private fun JsonObjectBuilder.putIfPresent(key: String, value: String?) {
        val trimmed = value?.trim()
        if (!trimmed.isNullOrEmpty()) put(key, trimmed)
    }

    private fun cleanList(values: List<String>?): List<String> =
        values.orEmpty().map { it.trim() }.filter { it.isNotEmpty() }.distinct()

    private fun JsonObjectBuilder.putStringList(key: String, values: List<String>) {
        put(key, buildJsonArray { values.forEach { add(JsonPrimitive(it)) } })
    }

    fun projectOnlyParams(projectId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
    }

    fun evidenceSummaryParams(projectId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
    }

    fun evidenceRevalidateAllParams(projectId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
    }

    fun evidenceDiffParams(projectId: String, id: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("id", id.trim())
    }

    fun materialsListParams(
        projectId: String,
        kind: String? = null,
        paperId: String? = null,
        limit: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("kind", kind)
        putIfPresent("paperId", paperId)
        limit?.let { put("limit", it.coerceIn(1, MAX_MATERIALS_LIMIT)) }
    }

    fun materialIdParams(projectId: String, id: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("id", id.trim())
    }

    fun materialImportParams(
        projectId: String,
        format: String,
        fileName: String? = null,
        sourcePath: String? = null,
        text: String? = null,
        title: String? = null,
        authors: List<String>? = null,
        year: Int? = null,
        doi: String? = null,
        source: String? = null,
        ocr: Boolean? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("format", format.trim().lowercase())
        putIfPresent("fileName", fileName)
        putIfPresent("sourcePath", sourcePath)
        // text 保留原文空白（Markdown / 纯文本的缩进与换行有语义），仅空串省略。
        text?.takeIf { it.isNotEmpty() }?.let { put("text", it) }
        putIfPresent("title", title)
        cleanList(authors).takeIf { it.isNotEmpty() }?.let { putStringList("authors", it) }
        year?.let { put("year", it) }
        putIfPresent("doi", doi)
        putIfPresent("source", source)
        ocr?.let { put("ocr", it) }
    }

    fun materialSnapshotsParams(
        projectId: String,
        materialId: String? = null,
        limit: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("materialId", materialId)
        limit?.let { put("limit", it.coerceIn(1, MAX_SNAPSHOTS_LIMIT)) }
    }

    fun materialSnapshotParams(projectId: String, materialId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("materialId", materialId.trim())
    }

    fun materialDiffParams(
        projectId: String,
        materialId: String,
        fromSnapshotId: String? = null,
        toSnapshotId: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("materialId", materialId.trim())
        putIfPresent("fromSnapshotId", fromSnapshotId)
        putIfPresent("toSnapshotId", toSnapshotId)
    }

    fun notesListParams(
        projectId: String,
        kind: String? = null,
        folder: String? = null,
        paperId: String? = null,
        evidenceCardId: String? = null,
        targetType: String? = null,
        targetId: String? = null,
        query: String? = null,
        limit: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("kind", kind)
        // folder != null is an explicit filter: "" selects uncategorized notes.
        folder?.let { put("folder", it.trim()) }
        putIfPresent("paperId", paperId)
        putIfPresent("evidenceCardId", evidenceCardId)
        putIfPresent("targetType", targetType)
        putIfPresent("targetId", targetId)
        putIfPresent("query", query)
        limit?.let { put("limit", it.coerceIn(1, MAX_NOTES_LIMIT)) }
    }

    fun noteCreateParams(
        projectId: String,
        kind: String? = null,
        title: String,
        body: String? = null,
        folder: String? = null,
        paperId: String? = null,
        evidenceCardId: String? = null,
        tags: List<String>? = null,
        sourcePath: String? = null,
        fileName: String? = null,
        mime: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("kind", kind)
        put("title", title.trim())
        putIfPresent("body", body)
        putIfPresent("folder", folder)
        putIfPresent("paperId", paperId)
        putIfPresent("evidenceCardId", evidenceCardId)
        cleanList(tags).takeIf { it.isNotEmpty() }?.let { putStringList("tags", it) }
        putIfPresent("sourcePath", sourcePath)
        putIfPresent("fileName", fileName)
        putIfPresent("mime", mime)
    }

    fun noteUpdateParams(
        projectId: String,
        id: String,
        title: String? = null,
        body: String? = null,
        folder: String? = null,
        tags: List<String>? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("id", id.trim())
        putIfPresent("title", title)
        // 为空串时仍发送：用户明确清空正文/文件夹。
        body?.let { put("body", it.trim()) }
        folder?.let { put("folder", it.trim()) }
        tags?.let { putStringList("tags", cleanList(it)) }
    }

    fun noteIdParams(projectId: String, id: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("id", id.trim())
    }

    fun noteLinkParams(
        projectId: String,
        noteId: String,
        targetType: String,
        targetId: String,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("noteId", noteId.trim())
        put("targetType", targetType.trim())
        put("targetId", targetId.trim())
    }

    fun glossaryAddParams(
        projectId: String,
        term: String,
        definition: String,
        aliases: List<String>? = null,
        sourcePaperId: String? = null,
        sourcePassageId: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("term", term.trim())
        put("definition", definition.trim())
        cleanList(aliases).takeIf { it.isNotEmpty() }?.let { putStringList("aliases", it) }
        putIfPresent("sourcePaperId", sourcePaperId)
        putIfPresent("sourcePassageId", sourcePassageId)
    }

    fun glossaryListParams(
        projectId: String,
        query: String? = null,
        limit: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("query", query)
        limit?.let { put("limit", it.coerceIn(1, MAX_GLOSSARY_LIMIT)) }
    }

    fun explainRecordParams(
        projectId: String,
        sentence: String,
        answer: String,
        paperId: String? = null,
        passageId: String? = null,
        sourceType: String? = null,
        sourceId: String? = null,
        kind: String? = null,
        context: String? = null,
        background: String? = null,
        modelId: String? = null,
        verified: Boolean? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("paperId", paperId)
        putIfPresent("passageId", passageId)
        putIfPresent("sourceType", sourceType)
        putIfPresent("sourceId", sourceId)
        put("sentence", sentence.trim())
        putIfPresent("kind", kind)
        putIfPresent("context", context)
        putIfPresent("background", background)
        put("answer", answer.trim())
        putIfPresent("modelId", modelId)
        verified?.let { put("verified", it) }
    }

    fun explainHistoryParams(
        projectId: String,
        passageId: String? = null,
        paperId: String? = null,
        kind: String? = null,
        limit: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("passageId", passageId)
        putIfPresent("paperId", paperId)
        putIfPresent("kind", kind)
        limit?.let { put("limit", it.coerceIn(1, MAX_EXPLAIN_LIMIT)) }
    }
}

/** Pure display/format helpers for the 0.25 reading archive UI (no Android dependencies). */
object ArchiveLabels {
    const val FORMAT_PDF = "pdf"
    const val FORMAT_DOCX = "docx"
    const val FORMAT_MD = "md"
    const val FORMAT_TXT = "txt"
    const val FORMAT_BIBTEX = "bibtex"
    const val FORMAT_RIS = "ris"

    /** Supported material formats in UI display order. */
    val supportedFormats: List<String> = listOf(
        FORMAT_PDF, FORMAT_DOCX, FORMAT_MD, FORMAT_TXT, FORMAT_BIBTEX, FORMAT_RIS,
    )

    /** MIME filters handed to SAF OpenDocument for material import. */
    val materialMimeTypes: Array<String> = arrayOf(
        "application/pdf",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "text/markdown",
        "text/plain",
        "application/x-bibtex",
        "application/x-research-info-systems",
        "application/octet-stream",
    )

    /** Infer material format from a display/file name; null when unsupported. */
    fun formatFromFileName(name: String?): String? {
        val lower = name?.trim()?.substringAfterLast('/')?.substringAfterLast('\\')?.lowercase().orEmpty()
        val ext = when {
            lower.endsWith(".pdf") -> FORMAT_PDF
            lower.endsWith(".docx") -> FORMAT_DOCX
            lower.endsWith(".markdown") || lower.endsWith(".md") -> FORMAT_MD
            lower.endsWith(".txt") -> FORMAT_TXT
            lower.endsWith(".bibtex") || lower.endsWith(".bib") -> FORMAT_BIBTEX
            lower.endsWith(".ris") -> FORMAT_RIS
            else -> null
        }
        return ext
    }

    /** Fallback from MIME type when the display name has no recognizable extension. */
    fun formatFromMime(mime: String?): String? = when (mime?.trim()?.lowercase()) {
        "application/pdf" -> FORMAT_PDF
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" -> FORMAT_DOCX
        "text/markdown", "text/x-markdown" -> FORMAT_MD
        "text/plain" -> FORMAT_TXT
        "application/x-bibtex", "application/x-bibtex-text", "text/x-bibtex" -> FORMAT_BIBTEX
        "application/x-research-info-systems" -> FORMAT_RIS
        else -> null
    }

    fun formatLabel(format: String): String = when (format.trim().lowercase()) {
        FORMAT_PDF -> "PDF"
        FORMAT_DOCX -> "DOCX"
        FORMAT_MD -> "Markdown"
        FORMAT_TXT -> "纯文本"
        FORMAT_BIBTEX -> "BibTeX"
        FORMAT_RIS -> "RIS"
        else -> format.ifBlank { "文件" }
    }

    /** Sanitized lowercase extension for cache filenames; null when unknown. */
    fun cacheExtension(format: String): String? = format.trim().lowercase()
        .takeIf { it in supportedFormats }

    fun materialStatusLabel(status: String): String = when (status) {
        "parsed" -> "已解析"
        "needs_manual" -> "需人工"
        "failed" -> "失败"
        else -> status.ifBlank { "未知" }
    }

    fun materialStatusPill(status: String): String = when (status) {
        "parsed" -> "已解析"
        "needs_manual" -> "需人工"
        "failed" -> "失败"
        else -> status.ifBlank { "未知" }
    }

    fun noteKindLabel(kind: String): String = when (kind) {
        "note" -> "笔记"
        "screenshot" -> "截图"
        "archive" -> "归档"
        else -> kind.ifBlank { "笔记" }
    }

    fun noteTargetTypeLabel(targetType: String): String = when (targetType) {
        "evidence" -> "证据"
        "material" -> "材料"
        "paper" -> "文献"
        else -> targetType.ifBlank { "对象" }
    }

    val noteTargetTypes: List<String> = listOf("evidence", "material", "paper")

    fun explainKindLabel(kind: String): String = when (kind) {
        "sentence" -> "原句"
        "term" -> "术语"
        "formula" -> "公式"
        "figure" -> "图表"
        "table" -> "表格"
        else -> kind.ifBlank { "原句" }
    }

    /** User-facing label for evidence.diff explanation.reason (unknown reasons pass through). */
    fun evidenceDiffReasonLabel(reason: String): String = when (reason) {
        "exact_match" -> "与原文一致"
        "quote_missing" -> "摘录已不在原文段落中"
        "quote_changed" -> "原文段落已变化，摘录不再精确匹配"
        "passage_missing" -> "原段落已不存在（可能文献或索引已更新）"
        "passage_gone" -> "原段落已不存在（可能文献或索引已更新）"
        "paper_missing" -> "来源文献已不存在"
        "insufficient_context" -> "原文上下文不足，无法定位"
        "empty_quote" -> "摘录为空，无法比对"
        "" -> "未提供原因"
        else -> reason
    }

    fun evidenceStatusLabel(status: String): String = when (status) {
        "active" -> "有效 · 与原文匹配"
        "stale" -> "待复核 · 需重新验证"
        else -> status.ifBlank { "未知" }
    }

    /** Split note/tag drafts on ASCII/Chinese commas, semicolons and newlines. */
    fun parseTags(raw: String): List<String> =
        raw.split(',', '，', ';', '；', '\n')
            .map { it.trim().take(60) }
            .filter { it.isNotEmpty() }
            .distinct()
            .take(20)

    /** Short hash prefix for compact UI metadata. */
    fun shortHash(hash: String, length: Int = 8): String =
        hash.trim().take(length).ifEmpty { "—" }

    /** Plain-text copy block describing a note's provenance for sharing. */
    fun noteCitation(note: NoteDto): String {
        val title = note.title.trim().ifEmpty { "未命名资料" }
        val header = "【${noteKindLabel(note.kind)}】$title"
        val meta = buildList {
            if (note.folder.isNotBlank()) add("文件夹：${note.folder}")
            if (note.tags.isNotEmpty()) add("标签：${note.tags.joinToString("、")}")
            if (note.fileName.isNotBlank()) add("附件：${note.fileName}")
            if (note.sha256.isNotBlank()) add("SHA-256：${note.sha256}")
            if (note.updatedAt.isNotBlank()) add("更新：${note.updatedAt}")
            if (note.id.isNotBlank()) add("资料编号：${note.id}")
        }.joinToString("\n")
        val body = note.body.trim().take(600)
        return buildString {
            append(header)
            if (meta.isNotBlank()) append("\n").append(meta)
            if (body.isNotBlank()) append("\n").append(body)
        }
    }
}

/** 0.25 note kind constants shared by state and UI. */
object ArchiveKindRules {
    const val NOTE: String = "note"
    const val SCREENSHOT: String = "screenshot"
    const val ARCHIVE: String = "archive"
    val noteKinds: List<String> = listOf(NOTE, SCREENSHOT, ARCHIVE)
}
