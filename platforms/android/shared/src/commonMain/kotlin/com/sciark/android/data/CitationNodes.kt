package com.sciark.android.data

import kotlinx.serialization.Serializable

/**
 * M3.3 结构化引用节点（native-core-v1「M3.3 additions」）。
 *
 * 与旧的 `papers.bibtex` + `\cite{...}` 不同，引用节点把「正文标记」与「参考文献条目」
 * 分开保存：marker 默认按 `papers.list` 中的 1 基位置生成 `[P<n>]`，locator 记录页码/章节，
 * prefix/suffix 是引用前后的说明文字。正文里保留 marker，原生 PDF 排版时按 marker 生成参考文献表。
 */

@Serializable
data class CitationNode(
    val id: String = "",
    val paperId: String = "",
    /** 例如 [P3]；为空时由内核按 papers.list 位置补齐。 */
    val marker: String = "",
    /** 可选的 BibTeX 键。 */
    val key: String = "",
    val prefix: String = "",
    val suffix: String = "",
    /** 页码、章节等定位信息。 */
    val locator: String = "",
    val createdAt: String = "",
)

@Serializable
data class DraftCitationsParams(
    val projectId: String,
    val draftId: String,
)

@Serializable
data class DraftCitationsResult(
    val citations: List<CitationNode> = emptyList(),
)

@Serializable
data class SaveCitationParams(
    val projectId: String,
    val draftId: String,
    val citation: CitationNode,
)

@Serializable
data class SaveCitationResult(
    val citation: CitationNode = CitationNode(),
    val citations: List<CitationNode> = emptyList(),
)

@Serializable
data class DeleteCitationParams(
    val projectId: String,
    val draftId: String,
    val id: String,
)

@Serializable
data class DeleteCitationResult(
    val deleted: Boolean = false,
    val citations: List<CitationNode> = emptyList(),
)

/** 引用节点的纯函数工具：标记生成、文本收敛与光标插入。 */
object CitationNodes {
    const val MAX_TEXT = 200
    private val MARKER = Regex("^\\[P(\\d+)]$")

    fun clampText(value: String): String = value.trim().take(MAX_TEXT)

    /** 按 `papers.list` 顺序生成默认标记；找不到文献时返回空串。 */
    fun defaultMarker(papers: List<StoredPaper>, paperId: String): String {
        if (paperId.isBlank()) return ""
        val index = papers.indexOfFirst { it.id == paperId }
        return if (index >= 0) "[P${index + 1}]" else ""
    }

    fun markerNumber(marker: String): Int? =
        MARKER.matchEntire(marker.trim())?.groupValues?.getOrNull(1)?.toIntOrNull()

    fun normalize(node: CitationNode, papers: List<StoredPaper> = emptyList()): CitationNode {
        val paperId = node.paperId.trim()
        val marker = clampText(node.marker).ifBlank { defaultMarker(papers, paperId) }
        return node.copy(
            id = node.id.trim(),
            paperId = paperId,
            marker = marker,
            key = clampText(node.key),
            prefix = clampText(node.prefix),
            suffix = clampText(node.suffix),
            locator = clampText(node.locator),
            createdAt = node.createdAt.trim(),
        )
    }

    /** 按标记编号排序；无编号的节点排在末尾并保持原顺序。 */
    fun sorted(citations: List<CitationNode>): List<CitationNode> =
        citations.sortedWith(
            compareBy(
                { markerNumber(it.marker) ?: Int.MAX_VALUE },
                { it.createdAt },
            ),
        )

    fun label(node: CitationNode): String {
        val marker = node.marker.ifBlank { "[P?]" }
        return if (node.locator.isBlank()) marker else "$marker · ${node.locator}"
    }

    fun summary(citations: List<CitationNode>): String =
        if (citations.isEmpty()) "尚未插入结构化引用" else "已插入 ${citations.size} 条结构化引用"

    /**
     * 在光标处插入 `[P<n>]`：前一个字符不是空白时补一个空格，光标停在标记之后。
     * 与 `CitationText.insertCitation` 的行为保持一致，便于两种引用方式共存。
     */
    fun insertMarker(source: String, cursor: Int, marker: String): CitationInsertion? {
        val token = marker.trim()
        if (token.isEmpty()) return null
        val bounded = cursor.coerceIn(0, source.length)
        val needsSpace = bounded > 0 && !source[bounded - 1].isWhitespace()
        val inserted = buildString {
            if (needsSpace) append(' ')
            append(token)
        }
        val text = source.substring(0, bounded) + inserted + source.substring(bounded)
        return CitationInsertion(text = text, cursor = bounded + inserted.length)
    }
}
