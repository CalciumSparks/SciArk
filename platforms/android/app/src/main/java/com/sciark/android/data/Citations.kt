package com.sciark.android.data

import java.util.LinkedHashMap

/** M3.2 引用插入面板：文献来自 `papers.list`，BibTeX 来自 `papers.bibtex`。 */
data class CitationUiState(
    val open: Boolean = false,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
    val papers: List<StoredPaper> = emptyList(),
    val query: String = "",
    /** 按点击顺序保存，保证 `\cite{a,b}` 与 `papers.bibtex` 请求顺序稳定。 */
    val selectedIds: List<String> = emptyList(),
    val inserting: Boolean = false,
    val insertError: String? = null,
    val lastInsertedKeys: List<String> = emptyList(),
    // M3.3 结构化引用节点（drafts.citations）：与上面的 \cite 面板共存。
    val structuredOpen: Boolean = false,
    val nodes: List<CitationNode> = emptyList(),
    val nodesLoading: Boolean = false,
    val nodesLoaded: Boolean = false,
    val nodesError: String? = null,
    val nodeSaving: Boolean = false,
    val nodeError: String? = null,
    val nodePaperId: String = "",
    val nodeLocator: String = "",
    val nodePrefix: String = "",
    val nodeSuffix: String = "",
    val lastInsertedMarker: String = "",
)

/** 插入引用后的文本与新的光标位置。 */
data class CitationInsertion(
    val text: String,
    val cursor: Int,
)

/**
 * 引用插入与 thebibliography 合并的纯逻辑（无 Android/Compose 依赖，可直接单测）。
 *
 * 设计约束：
 * - 引用键去空、去重并保持选择顺序；
 * - 光标位置越界时夹到 [0, source.length]；
 * - 全篇只保留一个 `thebibliography` 块，恢复/插入不会产生第二份；
 * - 合并时保留历史条目，按 `\bibitem{key}` 去重，新条目追加在后。
 */
object CitationText {
    private const val BIB_BEGIN = "\\begin{thebibliography}"
    private const val BIB_END = "\\end{thebibliography}"
    // Android 的 ICU 正则不接受 `[^\]]` 写法，改用首字符为 `]` 的字符类，保持跨 JVM/ICU 一致。
    private val BIBITEM = Regex("""\\bibitem(?:\[[^]]*\])?\{([^}]*)\}""")

    fun sanitizeKeys(keys: List<String>): List<String> = keys
        .map { it.trim() }
        .filter { it.isNotEmpty() }
        .distinct()

    fun citeCommand(keys: List<String>): String {
        val clean = sanitizeKeys(keys)
        return if (clean.isEmpty()) "" else "\\cite{${clean.joinToString(",")}}"
    }

    /** 在光标处插入 `\cite{...}`；必要时补一个前导空格，避免与上一个单词粘连。 */
    fun insertCitation(source: String, cursor: Int, keys: List<String>): CitationInsertion {
        val command = citeCommand(keys)
        val position = cursor.coerceIn(0, source.length)
        if (command.isEmpty()) return CitationInsertion(source, position)
        val needsSpace = position > 0 && !source[position - 1].isWhitespace()
        val insertion = if (needsSpace) " $command" else command
        return CitationInsertion(
            text = source.substring(0, position) + insertion + source.substring(position),
            cursor = position + insertion.length,
        )
    }

    fun bibitemKeys(text: String): List<String> =
        BIBITEM.findAll(text).map { it.groupValues[1].trim() }.filter { it.isNotEmpty() }.toList()

    /**
     * 把内核返回的 thebibliography 合并进源码：有旧块则原位替换，没有则追加；
     * 旧条目按原顺序保留，新条目按请求顺序追加，重复 key 不重复写入。
     */
    fun mergeBibliography(source: String, block: String): String {
        val newItems = bibliographyItems(block)
        val beginIndex = source.indexOf(BIB_BEGIN)
        val endIndex = if (beginIndex >= 0) source.indexOf(BIB_END, beginIndex) else -1
        val hasExisting = beginIndex >= 0 && endIndex >= 0
        val existingItems = if (hasExisting) {
            bibliographyItems(source.substring(beginIndex, endIndex + BIB_END.length))
        } else {
            emptyList()
        }
        val merged = LinkedHashMap<String, String>()
        existingItems.forEach { (key, item) -> merged[key] = item }
        newItems.forEach { (key, item) -> if (!merged.containsKey(key)) merged[key] = item }
        if (merged.isEmpty()) return source

        val mergedBlock = buildString {
            append(BIB_BEGIN)
            append("{200}\n")
            append(merged.values.joinToString("\n"))
            append("\n")
            append(BIB_END)
        }
        return if (hasExisting) {
            source.replaceRange(beginIndex, endIndex + BIB_END.length, mergedBlock)
        } else {
            source.trimEnd() + "\n\n" + mergedBlock + "\n"
        }
    }

    fun filterPapers(papers: List<StoredPaper>, query: String): List<StoredPaper> {
        val needle = query.trim().lowercase()
        if (needle.isEmpty()) return papers
        return papers.filter { paper ->
            paper.title.lowercase().contains(needle) ||
                paper.authors.joinToString(" ").lowercase().contains(needle) ||
                paper.venue.lowercase().contains(needle) ||
                paper.year?.toString()?.contains(needle) == true
        }
    }

    fun paperLabel(paper: StoredPaper): String {
        val author = paper.authors.firstOrNull()?.trim().orEmpty()
        val year = paper.year?.toString().orEmpty()
        return listOf(author, year).filter { it.isNotEmpty() }.joinToString(" · ")
    }

    private fun bibliographyItems(block: String): List<Pair<String, String>> {
        val matches = BIBITEM.findAll(block).toList()
        if (matches.isEmpty()) return emptyList()
        val end = block.indexOf(BIB_END).takeIf { it >= 0 } ?: block.length
        return matches.mapIndexedNotNull { index, match ->
            val stop = matches.getOrNull(index + 1)?.range?.first ?: end
            val key = match.groupValues[1].trim()
            if (key.isEmpty()) return@mapIndexedNotNull null
            key to block.substring(match.range.first, stop).trim()
        }
    }
}
