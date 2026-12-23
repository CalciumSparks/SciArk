package com.sciark.android.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * Core 0.27（Phase 4）写作扩展契约：差异预览与部分采纳、撤回已采纳建议、长文蓝图与章节审计、
 * 双语对照、参考文献线索联网核查。
 *
 * Wire 字段与 Rust serde camelCase 输出一致；所有结果 DTO 带默认值并按宽松解析忽略未知字段。
 * 参数构造由 [WritingParams] 统一完成：可选字段为 null 或空白时省略，列表字段以 JSON 数组发送。
 */

// ── 差异预览与部分采纳（editor.previewDiff / editor.applyPartial / editor.revert） ──

/** 差异片段：kind 取 equal / insert / delete；[original] 与 [proposed] 是两侧文本。 */
@Serializable
data class DiffHunk(
    val index: Int = 0,
    /** equal | insert | delete */
    val kind: String = "",
    val original: String = "",
    val proposed: String = "",
)

@Serializable
data class DiffStats(
    val originalChars: Int = 0,
    val proposedChars: Int = 0,
    val equalChars: Int = 0,
    val insertedChars: Int = 0,
    val deletedChars: Int = 0,
)

@Serializable
data class DiffViolation(
    val code: String = "",
    val detail: String = "",
)

/** 保真校验结果；[ok] 为 false 时内核拒绝采纳（applyPartial 会返回错误）。 */
@Serializable
data class DiffGuard(
    val ok: Boolean = true,
    val violations: List<DiffViolation> = emptyList(),
    val summary: String = "",
)

/** `editor.previewDiff` 的响应。 */
@Serializable
data class EditorDiffPreviewResult(
    val schema: String = "sciark-editor@1",
    val same: Boolean = false,
    val hunks: List<DiffHunk> = emptyList(),
    val stats: DiffStats = DiffStats(),
    val guard: DiffGuard = DiffGuard(),
)

/** `editor.applyPartial` 的响应；stale 时 applied=false 且 suggestion.status 为 stale。 */
@Serializable
data class EditorApplyPartialResult(
    val suggestion: EditorSuggestion = EditorSuggestion(),
    val applied: Boolean = false,
    val draft: DraftDocument? = null,
    val appliedHunks: List<Int> = emptyList(),
    val skippedHunks: List<Int> = emptyList(),
    val mergedText: String = "",
)

/** `editor.revert` 的响应；冲突时内核返回 code=conflict 且 error.data.currentRevision。 */
@Serializable
data class EditorRevertResult(
    val suggestion: EditorSuggestion = EditorSuggestion(),
    val reverted: Boolean = false,
    val draft: DraftDocument? = null,
    val reason: String = "",
)

// ── 长文审计与章节写入（longform.audit / longform.build / longform.chapter / longform.digest） ──

@Serializable
data class LongformChapterWarning(
    val kind: String = "",
    val message: String = "",
)

/** 审计中的一章：合同预算、实际用量、字数与警告。 */
@Serializable
data class LongformAuditChapter(
    val chapterId: String = "",
    val title: String = "",
    val order: Int = 0,
    val sectionKey: String = "",
    /** planned | drafting | done */
    val status: String = "",
    val words: Int = 0,
    val actualWords: Int = 0,
    val targetWords: Int = 0,
    val percent: Int = 0,
    val contract: LongformEvidence = LongformEvidence(),
    val actual: LongformEvidence = LongformEvidence(),
    val warnings: List<LongformChapterWarning> = emptyList(),
)

@Serializable
data class LongformAuditSummary(
    val chapters: Int = 0,
    val done: Int = 0,
    val planned: Int = 0,
    val drafting: Int = 0,
    val words: Int = 0,
    val targetWords: Int = 0,
    val percent: Int = 0,
)

/** `longform.audit` 的响应：蓝图审计与完稿阻断提示。 */
@Serializable
data class LongformAuditResult(
    val schema: String = "sciark-longform@1",
    val projectId: String = "",
    val built: Boolean = false,
    val chapters: List<LongformAuditChapter> = emptyList(),
    val warnings: List<String> = emptyList(),
    val completeBlocked: Boolean = false,
    val summary: LongformAuditSummary = LongformAuditSummary(),
)

/** `longform.chapter` 的响应。 */
@Serializable
data class LongformChapterResult(
    val chapter: LongformChapter = LongformChapter(),
    val updatedAt: String = "",
)

/** `longform.digest` 的响应。 */
@Serializable
data class LongformDigestResult(
    val digest: LongformDigest = LongformDigest(),
    val chapter: LongformChapter = LongformChapter(),
    val updatedAt: String = "",
)

// ── 双语写作（bilingual.save / list / delete / compare） ───────────────────────

@Serializable
data class BilingualPair(
    val id: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val sectionKey: String = "",
    val sectionTitle: String = "",
    val blockIndex: Int = 0,
    val lang: String = "",
    val text: String = "",
    val textHash: String = "",
    val sourceText: String = "",
    val sourceHash: String = "",
    val currentSourceHash: String = "",
    val sourceChanged: Boolean = false,
    val updatedAt: String = "",
)

/** `bilingual.save` 的响应。 */
@Serializable
data class BilingualSaveResult(
    val pair: BilingualPair = BilingualPair(),
)

@Serializable
data class BilingualListSummary(
    val pairs: Int = 0,
    val sourceChanged: Int = 0,
)

/** `bilingual.list` 的响应。 */
@Serializable
data class BilingualListResult(
    val schema: String = "sciark-bilingual@1",
    val projectId: String = "",
    val draftId: String = "",
    val pairs: List<BilingualPair> = emptyList(),
    val summary: BilingualListSummary = BilingualListSummary(),
)

@Serializable
data class BilingualIssue(
    /** missing_translation | source_changed | number | citation | url | term | negation | possibility | reporting | limitation */
    val kind: String = "",
    val detail: String = "",
    val source: String? = null,
    val target: String? = null,
)

/** 一段的双语对照；status 取 missing / aligned / needs_review。 */
@Serializable
data class BilingualComparison(
    val id: String = "",
    val projectId: String = "",
    val draftId: String = "",
    val sectionKey: String = "",
    val sectionTitle: String = "",
    val blockIndex: Int = 0,
    val lang: String = "",
    val sourceLang: String = "",
    val sourceText: String = "",
    val translatedText: String = "",
    val sourceHash: String = "",
    val currentSourceHash: String = "",
    val sourceChanged: Boolean = false,
    /** missing | aligned | needs_review */
    val status: String = "",
    val issues: List<BilingualIssue> = emptyList(),
)

@Serializable
data class BilingualCompareSummary(
    val paragraphs: Int = 0,
    val translated: Int = 0,
    val missing: Int = 0,
    val aligned: Int = 0,
    val needsReview: Int = 0,
)

/** `bilingual.compare` 的响应。 */
@Serializable
data class BilingualCompareResult(
    val schema: String = "sciark-bilingual@1",
    val projectId: String = "",
    val draftId: String = "",
    val pairs: List<BilingualComparison> = emptyList(),
    val summary: BilingualCompareSummary = BilingualCompareSummary(),
)

// ── 参考文献线索核查（reference.check，联网） ──────────────────────────────────

@Serializable
data class ReferenceCandidate(
    val index: Int = 0,
    val title: String = "",
    val authors: List<String> = emptyList(),
    val year: Int? = null,
    val venue: String = "",
    val doi: String? = null,
    val url: String? = null,
    val source: String = "",
    /** doi_match | title_match | unconfirmed */
    val match: String = "unconfirmed",
)

/** `reference.check` 的响应：候选仅作线索提示，原始来源报告随附；报告可能已保存本机。 */
@Serializable
data class ReferenceCheckResult(
    val schema: String = "sciark-reference-check@1",
    val query: String = "",
    val doi: String? = null,
    val title: String? = null,
    val candidates: List<ReferenceCandidate> = emptyList(),
    val reports: List<SourceReport> = emptyList(),
    val savedReportId: String? = null,
    val boundary: String = "",
)

/** 0.27 参数构造器：必需字段做 trim；可选字段为 null 或空白时省略。 */
object WritingParams {
    private fun JsonObjectBuilder.putIfPresent(key: String, value: String?) {
        val trimmed = value?.trim()
        if (!trimmed.isNullOrEmpty()) put(key, trimmed)
    }

    fun previewDiffParams(
        projectId: String,
        suggestionId: String? = null,
        originalText: String? = null,
        proposedText: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("suggestionId", suggestionId)
        putIfPresent("originalText", originalText)
        putIfPresent("proposedText", proposedText)
    }

    fun applyPartialParams(
        projectId: String,
        suggestionId: String,
        selectedHunks: List<Int>,
        draftId: String? = null,
        label: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
        put("suggestionId", suggestionId.trim())
        put("selectedHunks", JsonArray(selectedHunks.map { JsonPrimitive(it) }))
        putIfPresent("label", label)
    }

    fun revertParams(
        projectId: String,
        suggestionId: String,
        draftId: String? = null,
        baseRevision: Int? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
        put("suggestionId", suggestionId.trim())
        baseRevision?.let { put("baseRevision", it) }
    }

    fun longformAuditParams(projectId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
    }

    fun longformBuildParams(
        projectId: String,
        draftId: String? = null,
        title: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
        putIfPresent("title", title)
    }

    fun longformChapterParams(
        projectId: String,
        chapterId: String,
        status: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("chapterId", chapterId.trim())
        putIfPresent("status", status)
    }

    fun longformDigestParams(
        projectId: String,
        chapterId: String,
        summary: String,
        citations: Int? = null,
        words: Int? = null,
        markDone: Boolean = false,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("chapterId", chapterId.trim())
        put("summary", summary.trim())
        citations?.let { put("citations", it) }
        words?.let { put("words", it) }
        put("markDone", markDone)
    }

    fun bilingualSaveParams(
        projectId: String,
        draftId: String? = null,
        sectionKey: String,
        blockIndex: Int,
        lang: String,
        text: String,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
        put("sectionKey", sectionKey.trim())
        put("blockIndex", blockIndex)
        put("lang", lang.trim())
        put("text", text.trim())
    }

    fun bilingualListParams(
        projectId: String,
        draftId: String? = null,
        lang: String? = null,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        putIfPresent("draftId", draftId)
        putIfPresent("lang", lang)
    }

    fun bilingualDeleteParams(projectId: String, id: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("id", id.trim())
    }

    fun bilingualCompareParams(
        projectId: String,
        draftId: String? = null,
        lang: String? = null,
    ): JsonObject = bilingualListParams(projectId, draftId, lang)

    fun referenceCheckParams(
        projectId: String? = null,
        doi: String? = null,
        title: String? = null,
        query: String? = null,
    ): JsonObject = buildJsonObject {
        putIfPresent("projectId", projectId)
        putIfPresent("doi", doi)
        putIfPresent("title", title)
        putIfPresent("query", query)
    }
}

/** Pure display/format helpers for the 0.27 writing extras UI (no Android dependencies). */
object WritingLabels {
    const val DIAGNOSTICS_UNSUPPORTED_MESSAGE: String =
        "当前内核版本不支持写作诊断扩展（需要 0.27.0）"
    const val UNSUPPORTED_CORE_MESSAGE: String = "当前内核版本不支持写作扩展（需要 0.27.0）"

    // ── 写作诊断 ────────────────────────────────────────────────────────────────

    fun diagnosticKindLabel(kind: String): String = when (kind.trim().lowercase()) {
        "long_sentence" -> "长句"
        "hedge_stack" -> "限定词堆叠"
        "stock_phrase" -> "套语"
        "list_of_three" -> "三段式罗列"
        "template_tone" -> "模板化表达"
        "repeated_sentence" -> "重复句"
        "repeated_phrase" -> "重复词组"
        "long_paragraph" -> "段落过长"
        else -> kind.trim().ifEmpty { "未知诊断" }
    }

    fun severityLabel(severity: String): String = when (severity.trim().lowercase()) {
        "warn" -> "提醒"
        "info" -> "提示"
        "error" -> "问题"
        else -> severity.trim().ifEmpty { "提示" }
    }

    fun diagnosticsSummaryText(result: EditorDiagnosticsResult): String =
        "本节省 ${result.paragraphCount.coerceAtLeast(0)} 段，标记 ${result.flaggedCount.coerceAtLeast(0)} 段"

    fun diagnosticParagraphTitle(paragraph: EditorParagraph): String {
        val index = paragraph.blockIndex.coerceAtLeast(0) + 1
        val excerpt = paragraph.excerpt.trim()
        return if (excerpt.isEmpty()) "第 $index 段" else "第 $index 段 · $excerpt"
    }

    // ── 差异与部分采纳 ──────────────────────────────────────────────────────────

    fun hunkKindLabel(kind: String): String = when (kind.trim().lowercase()) {
        "equal" -> "相同"
        "insert" -> "新增"
        "delete" -> "删除"
        else -> kind.trim().ifEmpty { "变更" }
    }

    fun isChangedHunk(hunk: DiffHunk): Boolean = hunk.kind.trim().lowercase() != "equal"

    fun changedHunkIndices(hunks: List<DiffHunk>): List<Int> =
        hunks.filter { isChangedHunk(it) }.map { it.index }

    fun defaultSelectedHunks(hunks: List<DiffHunk>): Set<Int> =
        changedHunkIndices(hunks).toSet()

    fun insertedHunkIndices(hunks: List<DiffHunk>): Set<Int> =
        hunks.filter { it.kind.trim().lowercase() == "insert" }.map { it.index }.toSet()

    fun hunkDisplayText(hunk: DiffHunk): String = when (hunk.kind.trim().lowercase()) {
        "delete" -> "− " + hunk.original.ifEmpty { hunk.proposed }
        "insert" -> "+ " + hunk.proposed.ifEmpty { hunk.original }
        else -> hunk.original.ifEmpty { hunk.proposed }
    }

    fun diffStatsText(stats: DiffStats): String =
        "原 ${stats.originalChars.coerceAtLeast(0)} 字 → 改后 ${stats.proposedChars.coerceAtLeast(0)} 字" +
            " · 相同 ${stats.equalChars.coerceAtLeast(0)}" +
            " · 新增 ${stats.insertedChars.coerceAtLeast(0)}" +
            " · 删除 ${stats.deletedChars.coerceAtLeast(0)}"

    fun guardTitle(guard: DiffGuard): String = if (guard.ok) "保真校验通过" else "保真校验未通过"

    fun guardSummaryLine(guard: DiffGuard): String {
        val title = guardTitle(guard)
        val summary = guard.summary.trim()
        return if (summary.isEmpty()) title else "$title：$summary"
    }

    fun violationLine(violation: DiffViolation): String =
        "${violation.code.trim().ifEmpty { "违规" }}：${violation.detail.trim()}"

    fun diffGuardBlocksApply(guard: DiffGuard): Boolean = !guard.ok

    fun suggestionDiffSummaryText(insertedChars: Int, deletedChars: Int, guardOk: Boolean): String =
        "+${insertedChars.coerceAtLeast(0)} −${deletedChars.coerceAtLeast(0)} · 保真${if (guardOk) "通过" else "未通过"}"

    fun applyPartialButtonText(selectedChangedCount: Int): String =
        "部分采纳所选（${selectedChangedCount.coerceAtLeast(0)} 处）"

    // ── 长文蓝图与章节审计 ──────────────────────────────────────────────────────

    fun longformAuditSummaryText(audit: LongformAuditResult): String {
        if (!audit.built) return "尚未生成蓝图（不会显示为完成）"
        val s = audit.summary
        val percent = s.percent.coerceIn(0, 100)
        return "共 ${s.chapters.coerceAtLeast(0)} 章 · 计划中 ${s.planned.coerceAtLeast(0)}" +
            " · 写作中 ${s.drafting.coerceAtLeast(0)} · 已完成 ${s.done.coerceAtLeast(0)}" +
            " · ${s.words.coerceAtLeast(0)} / 目标 ${s.targetWords.coerceAtLeast(0)} 字 · $percent%"
    }

    fun auditChapterWordsText(chapter: LongformAuditChapter): String =
        "已写 ${chapter.actualWords.coerceAtLeast(0)} / 目标 ${chapter.targetWords.coerceAtLeast(0)} 字" +
            " · ${chapter.percent.coerceIn(0, 100)}%"

    fun chapterBudgetText(contract: LongformEvidence, actual: LongformEvidence): String =
        "文献 ${actual.papers.coerceAtLeast(0)}/${contract.papers.coerceAtLeast(0)}" +
            " · 引用 ${actual.citations.coerceAtLeast(0)}/${contract.citations.coerceAtLeast(0)}" +
            " · 图表 ${actual.figures.coerceAtLeast(0)}/${contract.figures.coerceAtLeast(0)}"

    /** True when any positive contract budget is under-used by the actual counts. */
    fun chapterBudgetHasDeficit(contract: LongformEvidence, actual: LongformEvidence): Boolean =
        (contract.papers > 0 && actual.papers < contract.papers) ||
            (contract.citations > 0 && actual.citations < contract.citations) ||
            (contract.figures > 0 && actual.figures < contract.figures)

    fun chapterWarningText(warning: LongformChapterWarning): String =
        warning.message.trim().ifEmpty { warning.kind.trim().ifEmpty { "章节警告" } }

    // ── 双语写作 ────────────────────────────────────────────────────────────────

    fun bilingualStatusLabel(status: String): String = when (status.trim().lowercase()) {
        "missing" -> "缺失译文"
        "aligned" -> "一致"
        "needs_review" -> "待复核"
        else -> status.trim().ifEmpty { "未知" }
    }

    fun bilingualIssueLabel(kind: String): String = when (kind.trim().lowercase()) {
        "missing_translation" -> "缺失译文"
        "source_changed" -> "源段落已修改"
        "number" -> "数字"
        "citation" -> "引用"
        "url" -> "链接"
        "term" -> "术语"
        "negation" -> "否定语气"
        "possibility" -> "可能性语气"
        "reporting" -> "报道/关联语气"
        "limitation" -> "限定语气"
        else -> kind.trim().ifEmpty { "问题" }
    }

    fun bilingualIssueLine(issue: BilingualIssue): String =
        "• ${bilingualIssueLabel(issue.kind)}：${issue.detail}"

    fun comparisonHeaderText(comparison: BilingualComparison): String {
        val title = comparison.sectionTitle.trim().ifEmpty {
            comparison.sectionKey.trim().ifEmpty { "未命名节" }
        }
        val index = comparison.blockIndex.coerceAtLeast(0) + 1
        val from = comparison.sourceLang.trim().ifEmpty { "源语言" }
        val to = comparison.lang.trim().ifEmpty { "目标语言" }
        return "$title · 第 $index 段 · $from → $to"
    }

    fun bilingualSummaryText(summary: BilingualCompareSummary): String =
        "段落 ${summary.paragraphs.coerceAtLeast(0)} · 已翻译 ${summary.translated.coerceAtLeast(0)}" +
            " · 缺失 ${summary.missing.coerceAtLeast(0)} · 一致 ${summary.aligned.coerceAtLeast(0)}" +
            " · 待复核 ${summary.needsReview.coerceAtLeast(0)}"

    fun locateBlockNotice(sectionTitle: String, sectionKey: String, blockIndex: Int): String {
        val title = sectionTitle.trim().ifEmpty { sectionKey.trim().ifEmpty { "未命名节" } }
        return "已定位第 ${blockIndex.coerceAtLeast(0) + 1} 段：$title"
    }

    // ── 参考文献线索核查 ────────────────────────────────────────────────────────

    fun referenceMatchLabel(match: String): String = when (match.trim().lowercase()) {
        "doi_match" -> "DOI 匹配"
        "title_match" -> "标题匹配"
        "unconfirmed" -> "未确认"
        else -> match.trim().ifEmpty { "未确认" }
    }

    fun referenceCandidatesSummary(count: Int): String =
        "已核查线索：找到 ${count.coerceAtLeast(0)} 条候选（仅作线索提示）"

    fun sourceStatusLabel(status: String): String = when (status.trim().lowercase()) {
        "ok" -> "正常"
        "empty" -> "无结果"
        "error" -> "出错"
        else -> status.trim().ifEmpty { "未知" }
    }

    fun referenceReportLine(report: SourceReport): String {
        val parts = mutableListOf(
            report.source.ifBlank { "来源" },
            sourceStatusLabel(report.status),
            "${report.count.coerceAtLeast(0)} 条",
        )
        if (report.rateLimited) parts += "限流"
        val message = report.message?.trim().orEmpty()
        if (message.isNotEmpty()) parts += message
        return parts.joinToString(" · ")
    }

    fun referenceCandidateMeta(candidate: ReferenceCandidate): String {
        val parts = mutableListOf<String>()
        if (candidate.authors.isNotEmpty()) {
            val authors = candidate.authors.take(3).joinToString("、")
            parts += if (candidate.authors.size > 3) "$authors 等" else authors
        }
        candidate.year?.let { parts += it.toString() }
        if (candidate.venue.isNotBlank()) parts += candidate.venue.trim()
        if (candidate.source.isNotBlank()) parts += candidate.source.trim()
        return parts.joinToString(" · ")
    }

    fun referenceDoiUrl(doi: String?): String? {
        val trimmed = doi?.trim().orEmpty()
        return if (trimmed.isEmpty()) null else "https://doi.org/$trimmed"
    }

    fun isOpenableHttpUrl(url: String?): Boolean {
        val trimmed = url?.trim().orEmpty()
        if (!trimmed.startsWith("http://", ignoreCase = true) &&
            !trimmed.startsWith("https://", ignoreCase = true)
        ) {
            return false
        }
        return runCatching { java.net.URI(trimmed) }.getOrNull()?.let { !it.host.isNullOrBlank() } ?: false
    }

    fun savedReportNote(savedReportId: String?): String? {
        val id = savedReportId?.trim().orEmpty()
        return if (id.isEmpty()) null else "已保存核查报告到本机（#${id.take(8)}）"
    }

    // ── 内核不支持提示 ──────────────────────────────────────────────────────────

    /** Handle a missing RPC on an older core honestly; returns null for other failures. */
    fun unsupportedMessage(failure: Throwable): String? {
        val code = (failure as? CoreException)?.code ?: return null
        return when (code) {
            "unknown_method", "unsupported_method", "unsupported" -> UNSUPPORTED_CORE_MESSAGE
            else -> null
        }
    }

    /** Specific hint for the diagnostics section, mentioning 0.27.0. */
    fun diagnosticsUnsupportedMessage(failure: Throwable): String? {
        val code = (failure as? CoreException)?.code ?: return null
        return when (code) {
            "unknown_method", "unsupported_method", "unsupported" -> DIAGNOSTICS_UNSUPPORTED_MESSAGE
            else -> null
        }
    }
}
