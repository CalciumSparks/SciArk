package com.sciark.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * M9 ED-1：写作诊断的只读契约（`editor.diagnostics` / `editor.listSuggestions` /
 * `editor.provenance`）。
 *
 * 内核用 serde camelCase 序列化，这里逐字段写 [SerialName] 与线上键对齐，并给全部字段
 * 默认值：旧内核缺字段时解码不会失败。Android 只读，不调用 `editor.suggest` /
 * `editor.decide` 这类写入方法。
 */
@Serializable
data class EditorDiagnostic(
    /** long_sentence / hedge_stack / stock_phrase / list_of_three。 */
    @SerialName("kind") val kind: String = "",
    /** warn / info。 */
    @SerialName("severity") val severity: String = "",
    @SerialName("message") val message: String = "",
    @SerialName("hint") val hint: String = "",
)

/**
 * 一段被标记的正文。
 *
 * [blockIndex] 是草稿内的绝对段落序号；内核只返回有诊断的段落，因此它与展示顺序一致，
 * 但不能重编号。 [chars] 为该段字符数，[sentenceCount] 为分句结果。
 */
@Serializable
data class EditorParagraph(
    @SerialName("blockIndex") val blockIndex: Int = 0,
    @SerialName("chars") val chars: Int = 0,
    @SerialName("sentenceCount") val sentenceCount: Int = 0,
    @SerialName("excerpt") val excerpt: String = "",
    @SerialName("diagnostics") val diagnostics: List<EditorDiagnostic> = emptyList(),
)

/** `editor.diagnostics` 的响应：某章节的段落级写法诊断。 */
@Serializable
data class EditorDiagnosticsResult(
    @SerialName("schema") val schema: String = "",
    @SerialName("draftId") val draftId: String = "",
    @SerialName("sectionKey") val sectionKey: String = "",
    @SerialName("paragraphCount") val paragraphCount: Int = 0,
    @SerialName("flaggedCount") val flaggedCount: Int = 0,
    @SerialName("paragraphs") val paragraphs: List<EditorParagraph> = emptyList(),
)

/**
 * 一条待处理的改写建议；[decidedAt] 只在 accepted / rejected 后存在。
 *
 * [baseHash] 是提出建议时的段落内容摘要，正文被改过后建议会变成 stale。
 */
@Serializable
data class EditorSuggestion(
    @SerialName("id") val id: String = "",
    @SerialName("projectId") val projectId: String = "",
    @SerialName("draftId") val draftId: String = "",
    @SerialName("sectionKey") val sectionKey: String = "",
    @SerialName("blockIndex") val blockIndex: Int = 0,
    @SerialName("baseHash") val baseHash: String = "",
    @SerialName("originalText") val originalText: String = "",
    @SerialName("proposedText") val proposedText: String = "",
    @SerialName("rationale") val rationale: String = "",
    /** rule / ai / manual。 */
    @SerialName("source") val source: String = "",
    /** pending / accepted / rejected / stale。 */
    @SerialName("status") val status: String = "",
    @SerialName("createdAt") val createdAt: String = "",
    @SerialName("updatedAt") val updatedAt: String = "",
    @SerialName("decidedAt") val decidedAt: String? = null,
)

/** `editor.listSuggestions` 的响应：[total] 是过滤后的总数。 */
@Serializable
data class EditorSuggestionsResult(
    @SerialName("schema") val schema: String = "",
    @SerialName("draftId") val draftId: String = "",
    @SerialName("total") val total: Int = 0,
    @SerialName("suggestions") val suggestions: List<EditorSuggestion> = emptyList(),
)

/**
 * 溯源汇总。
 *
 * core 0.19.0 的 `editor.provenance` 只回 aiDraft / humanEdited / mixed /
 * acceptedSuggestion 四项；[paragraphs] 与 [untracked] 按契约保留并默认 0，兼容后续版本。
 */
@Serializable
data class ProvenanceSummary(
    @SerialName("paragraphs") val paragraphs: Int = 0,
    @SerialName("aiDraft") val aiDraft: Int = 0,
    @SerialName("humanEdited") val humanEdited: Int = 0,
    @SerialName("mixed") val mixed: Int = 0,
    @SerialName("acceptedSuggestion") val acceptedSuggestion: Int = 0,
    @SerialName("untracked") val untracked: Int = 0,
)

/** 一段正文的来源记录；[provenance] 取值 ai_draft / human_edited / mixed / accepted_suggestion。 */
@Serializable
data class ProvenanceRow(
    @SerialName("sectionKey") val sectionKey: String = "",
    @SerialName("blockIndex") val blockIndex: Int = 0,
    @SerialName("provenance") val provenance: String = "",
    @SerialName("updatedAt") val updatedAt: String = "",
)

/** `editor.provenance` 的响应：人机共改比例的计数与逐段来源。 */
@Serializable
data class ProvenanceResult(
    @SerialName("schema") val schema: String = "",
    @SerialName("draftId") val draftId: String = "",
    @SerialName("summary") val summary: ProvenanceSummary = ProvenanceSummary(),
    @SerialName("paragraphs") val paragraphs: List<ProvenanceRow> = emptyList(),
)
