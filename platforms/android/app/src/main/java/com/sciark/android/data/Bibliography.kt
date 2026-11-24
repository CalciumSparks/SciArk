package com.sciark.android.data

import kotlinx.serialization.Serializable

/**
 * M3.4 参考文献与引用重编号（native-core-v1「M3.4 additions」）。
 *
 * - `drafts.bibliography` 由内核按正文中 `[P<n>]` 首次出现顺序收集；
 *   同一文献的多个节点合并为一条，后续标记进入 `aliases`；
 * - `drafts.renumberCitations` 只改写 ASCII `[P<数字>]`，跳过 Markdown 链接、
 *   `\cite{}` 与围栏代码块；客户端在用户确认后才写回正文；
 * - 本文件里的 latex / plainText 渲染与合并逻辑是纯 Kotlin 兜底：
 *   内核已给出结果时优先用内核文本，绝不替换内核编号。
 */

@Serializable
data class BibliographyEntry(
    /** 正文中首次出现的引用标记，如 `[P3]`。 */
    val marker: String = "",
    val paperId: String = "",
    /** `\bibitem` 使用的键；内核缺省回退 `p<paperId>`。 */
    val key: String = "",
    val authors: String = "",
    val title: String = "",
    val venue: String = "",
    val year: Long? = null,
    val doi: String? = null,
    val url: String? = null,
    /** `Authors. Title. Venue, Year.` 形式的完整条目。 */
    val text: String = "",
    /** 同一文献的其它标记（第一标记之外的 `[P<n>]`）。 */
    val aliases: List<String> = emptyList(),
)

@Serializable
data class BibliographyParams(
    val projectId: String,
    val draftId: String,
)

@Serializable
data class BibliographyResult(
    val entries: List<BibliographyEntry> = emptyList(),
    val latex: String = "",
    val plainText: String = "",
    val missingPapers: List<String> = emptyList(),
)

@Serializable
data class RenumberMapping(
    val id: String = "",
    val from: Int = 0,
    val to: Int = 0,
)

@Serializable
data class RenumberCitationsParams(
    val projectId: String,
    val draftId: String,
    val text: String,
)

@Serializable
data class RenumberCitationsResult(
    val text: String = "",
    val changed: Boolean = false,
    val mapping: List<RenumberMapping> = emptyList(),
    val orphans: List<String> = emptyList(),
)

/** 参考文献面板 / 重编号确认框的状态。 */
data class BibliographyUiState(
    val open: Boolean = false,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val entries: List<BibliographyEntry> = emptyList(),
    val latex: String = "",
    val plainText: String = "",
    val missingPapers: List<String> = emptyList(),
    val error: String? = null,
    val inserting: Boolean = false,
    val insertError: String? = null,
    val lastInserted: String = "",
    val renumberOpen: Boolean = false,
    val renumberLoading: Boolean = false,
    val renumberError: String? = null,
    val renumberChanged: Boolean = false,
    val renumberMapping: List<RenumberMapping> = emptyList(),
    val renumberOrphans: List<String> = emptyList(),
    val renumberReady: Boolean = false,
    /** 预览时请求所基于的原文，确认时若正文已变则需重新预览。 */
    val renumberSource: String = "",
    /** 内核返回的新正文，确认后才写回编辑器。 */
    val renumberText: String = "",
) {
    val total: Int get() = entries.size

    val hasRenumber: Boolean get() = renumberReady

    /** 孤立标记提示：正文里引用了但引用账本中没有的标记。 */
    val orphanNotice: String? get() = Bibliography.orphanNotice(renumberOrphans)

    val missingNotice: String? get() = Bibliography.missingNotice(missingPapers)

    fun previewLatex(): String = latex.ifBlank { Bibliography.latex(entries) }

    fun previewPlainText(): String = plainText.ifBlank { Bibliography.plainText(entries) }

    /** 预览是否仍与当前正文一致（不一致时应重新预览）。 */
    fun renumberMatches(source: String): Boolean =
        renumberReady && renumberSource == source && renumberText.isNotEmpty()
}

/** 参考文献的纯逻辑渲染与合并；不依赖 Android，可直接单测。 */
object Bibliography {
    const val MAX_ENTRIES: Int = 500
    const val MAX_ENTRY_TEXT: Int = 2000
    const val MAX_AUTHORS_BEFORE_ET_AL: Int = 6
    const val ET_AL: String = ", et al."
    const val LATEX_BEGIN: String = "\\begin{thebibliography}{99}"
    const val LATEX_END: String = "\\end{thebibliography}"

    /** 合并同一条文献（paperId 优先，其次 key）：保留首次出现位置，aliases 累积去重。 */
    fun merge(entries: List<BibliographyEntry>): List<BibliographyEntry> {
        val order = mutableListOf<String>()
        val byKey = LinkedHashMap<String, BibliographyEntry>()
        for (entry in entries.take(MAX_ENTRIES)) {
            val identity = entry.paperId.trim().ifEmpty { entry.key.trim().ifEmpty { entry.marker.trim() } }
            val existing = byKey[identity]
            if (existing == null) {
                order += identity
                byKey[identity] = entry.copy(
                    marker = entry.marker.trim(),
                    aliases = entry.aliases.map { it.trim() }.filter { it.isNotEmpty() }.distinct(),
                    text = entry.text.take(MAX_ENTRY_TEXT),
                )
            } else {
                val aliases = LinkedHashSet(existing.aliases)
                val marker = entry.marker.trim()
                if (marker.isNotEmpty() && marker != existing.marker) aliases += marker
                entry.aliases.forEach { alias ->
                    val trimmed = alias.trim()
                    if (trimmed.isNotEmpty() && trimmed != existing.marker) aliases += trimmed
                }
                byKey[identity] = existing.copy(aliases = aliases.toList())
            }
        }
        return order.mapNotNull { byKey[it] }
    }

    /** `\bibitem` 键：内核键优先，否则 `p<paperId>`，再否则标记去掉方括号。 */
    fun keyOf(entry: BibliographyEntry): String {
        val key = entry.key.trim()
        if (key.isNotEmpty()) return key
        val paperId = entry.paperId.trim()
        if (paperId.isNotEmpty()) return "p$paperId"
        val marker = entry.marker.trim().removePrefix("[").removeSuffix("]")
        return marker.ifEmpty { "entry" }
    }

    /** 转义 LaTeX 特殊字符（含反斜杠，先处理）。 */
    fun escapeLatex(value: String): String {
        if (value.isEmpty()) return value
        val builder = StringBuilder(value.length + 8)
        for (ch in value) {
            when (ch) {
                '\\' -> builder.append("\\textbackslash{}")
                '&' -> builder.append("\\&")
                '%' -> builder.append("\\%")
                '$' -> builder.append("\\$")
                '#' -> builder.append("\\#")
                '_' -> builder.append("\\_")
                '{' -> builder.append("\\{")
                '}' -> builder.append("\\}")
                '~' -> builder.append("\\textasciitilde{}")
                '^' -> builder.append("\\textasciicircum{}")
                else -> builder.append(ch)
            }
        }
        return builder.toString()
    }

    /** 条目正文：内核 text 优先，否则按 `Authors. Title. Venue, Year.` 组合。 */
    fun renderText(entry: BibliographyEntry): String {
        val provided = entry.text.trim().take(MAX_ENTRY_TEXT)
        if (provided.isNotEmpty()) return provided
        val parts = mutableListOf<String>()
        val authors = entry.authors.trim()
        val title = entry.title.trim()
        val year = entry.year?.takeIf { it > 0 }?.toString().orEmpty()
        val venue = entry.venue.trim()
        if (authors.isNotEmpty()) {
            parts += if (authors.endsWith(".") || authors.endsWith("。")) authors else "$authors."
        }
        if (title.isNotEmpty()) {
            parts += if (title.endsWith(".") || title.endsWith("。")) title else "$title."
        }
        val tail = when {
            venue.isNotEmpty() && year.isNotEmpty() -> "$venue, $year."
            venue.isNotEmpty() -> "$venue."
            year.isNotEmpty() -> "$year."
            else -> ""
        }
        if (tail.isNotEmpty()) parts += tail
        if (parts.isEmpty()) return entry.paperId.trim().ifEmpty { entry.marker.trim() }
        return parts.joinToString(" ").take(MAX_ENTRY_TEXT)
    }

    /** 条目首行的作者缩写：超过 6 位作者时取前六位 + `, et al.`。 */
    fun authorsLine(entry: BibliographyEntry): String {
        val authors = entry.authors.trim()
        if (authors.isEmpty()) return ""
        val split = authors.split(';', '；')
            .map { it.trim() }
            .filter { it.isNotEmpty() }
        if (split.size > MAX_AUTHORS_BEFORE_ET_AL) {
            return split.take(MAX_AUTHORS_BEFORE_ET_AL).joinToString("; ") + ET_AL
        }
        return authors
    }

    /** 编号纯文本：`[1] …` 每行一条。 */
    fun plainText(entries: List<BibliographyEntry>): String =
        merge(entries).mapIndexed { index, entry ->
            "[${index + 1}] ${renderText(entry)}"
        }.joinToString("\n")

    /** 完整 `thebibliography` 块；与内核输出保持同一形状。 */
    fun latex(entries: List<BibliographyEntry>): String {
        val merged = merge(entries)
        if (merged.isEmpty()) return ""
        val builder = StringBuilder()
        builder.append(LATEX_BEGIN).append('\n')
        merged.forEach { entry ->
            builder.append("\\bibitem{").append(escapeLatex(keyOf(entry))).append("} ")
            builder.append(escapeLatex(renderText(entry))).append('\n')
        }
        builder.append(LATEX_END)
        return builder.toString()
    }

    /** 追加一段文本（参考文献块）到源码/正文末尾，保持原有内容不变。 */
    fun insertBlock(source: String, block: String): String {
        val trimmedBlock = block.trim()
        if (trimmedBlock.isEmpty()) return source
        if (source.isBlank()) return "$trimmedBlock\n"
        return source.trimEnd() + "\n\n" + trimmedBlock + "\n"
    }

    fun missingNotice(missingPapers: List<String>): String? {
        val ids = missingPapers.map { it.trim() }.filter { it.isNotEmpty() }
        if (ids.isEmpty()) return null
        val suffix = if (ids.size > 3) ids.take(3).joinToString("、") + " 等 ${ids.size} 篇" else ids.joinToString("、")
        return "以下文献缺少题名，按 paperId 原样列出：$suffix"
    }

    fun orphanNotice(orphans: List<String>): String? {
        val markers = orphans.map { it.trim() }.filter { it.isNotEmpty() }.distinct()
        if (markers.isEmpty()) return null
        val suffix = if (markers.size > 6) markers.take(6).joinToString("、") + " 等 ${markers.size} 个" else markers.joinToString("、")
        return "正文中的 $suffix 没有对应引用节点，请先补齐或删除后再编号"
    }

    /** 列表行：`[P3] 作者. 标题（2020）`。 */
    fun entryLabel(entry: BibliographyEntry): String {
        val marker = entry.marker.trim()
        val text = renderText(entry)
        return if (marker.isEmpty()) text else "$marker $text"
    }

    /** 条目别名是否包含指定标记。 */
    fun matchesMarker(entry: BibliographyEntry, marker: String): Boolean {
        val target = marker.trim()
        if (target.isEmpty()) return false
        return entry.marker.trim() == target || entry.aliases.any { it.trim() == target }
    }
}
