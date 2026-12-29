package com.sciark.android.data

/**
 * `drafts.renumberCitations` 的客户端演示/兜底实现：只改写 ASCII `[P<数字>]`。
 *
 * 与契约一致：
 * - 只处理 `[P` + 数字 + `]`，按正文首次出现顺序从 1 连续编号；
 * - 跳过 Markdown 链接 `[P1](#anchor)`、`\cite{...}`、围栏代码块；
 * - `orphans` 只报告「正文有、引用账本没有」的标记；账本未知时为空；
 * - 幂等：已经连续编号的正文不再变化（changed=false）。
 *
 * 真正的写回仍由用户在确认后通过 `drafts.save` 完成；本文件不触碰草稿。
 */
object CitationRenumber {

    data class Result(
        val text: String,
        val changed: Boolean,
        val mapping: List<RenumberMapping>,
        val orphans: List<String>,
    )

    private data class Marker(val start: Int, val end: Int, val number: Int)

    fun renumber(text: String, known: Set<Int> = emptySet()): Result {
        if (text.isEmpty()) return Result("", false, emptyList(), emptyList())
        val protected = protectedRanges(text)
        val markers = collect(text, protected)
        if (markers.isEmpty()) {
            return Result(text, false, emptyList(), orphans(emptyList(), known))
        }

        val order = LinkedHashSet<Int>()
        markers.forEach { order += it.number }
        val targets = LinkedHashMap<Int, Int>()
        var next = 1
        order.forEach { from ->
            targets[from] = next
            next += 1
        }

        val changed = order.any { from -> targets[from] != from }
        val builder = StringBuilder(text.length + 8)
        var cursor = 0
        markers.forEach { marker ->
            builder.append(text, cursor, marker.start)
            builder.append("[P").append(targets.getValue(marker.number)).append(']')
            cursor = marker.end
        }
        builder.append(text, cursor, text.length)

        val mapping = order.map { from ->
            RenumberMapping(id = "P$from", from = from, to = targets.getValue(from))
        }
        return Result(
            text = builder.toString(),
            changed = changed,
            mapping = mapping,
            orphans = orphans(order.toList(), known),
        )
    }

    private fun orphans(order: List<Int>, known: Set<Int>): List<String> {
        if (known.isEmpty()) return emptyList()
        return order.filter { it !in known }.map { "[P$it]" }
    }

    private fun collect(text: String, protected: List<IntRange>): List<Marker> {
        val markers = mutableListOf<Marker>()
        var index = 0
        while (index < text.length) {
            if (text[index] != '[' || index + 2 >= text.length || text[index + 1] != 'P') {
                index += 1
                continue
            }
            var digitEnd = index + 2
            while (digitEnd < text.length && text[digitEnd].isDigit()) digitEnd += 1
            if (digitEnd == index + 2 || digitEnd >= text.length || text[digitEnd] != ']') {
                index += 1
                continue
            }
            val end = digitEnd + 1
            val number = text.substring(index + 2, digitEnd).toIntOrNull()
            val isLink = text.getOrNull(end) == '('
            val inProtected = protected.any { index in it }
            if (number != null && !isLink && !inProtected) {
                markers += Marker(index, end, number)
            }
            index = end
        }
        return markers
    }

    /** 围栏代码块与 `\cite{...}` 的区间，区间内的标记原样保留。 */
    private fun protectedRanges(text: String): List<IntRange> {
        val ranges = mutableListOf<IntRange>()
        var inFence = false
        var fenceStart = 0
        var offset = 0
        text.split('\n').forEach { line ->
            val lineStart = offset
            if (line.trimStart().startsWith("```")) {
                if (inFence) {
                    inFence = false
                    ranges += fenceStart..(lineStart + line.length)
                } else {
                    inFence = true
                    fenceStart = lineStart
                }
            }
            offset += line.length + 1
        }
        if (inFence) ranges += fenceStart..text.length

        val token = "\\cite{"
        var cursor = text.indexOf(token)
        while (cursor >= 0) {
            var depth = 1
            var index = cursor + token.length
            while (index < text.length && depth > 0) {
                when (text[index]) {
                    '{' -> depth += 1
                    '}' -> depth -= 1
                }
                index += 1
            }
            val end = (index - 1).coerceAtMost(text.length - 1)
            ranges += cursor..end
            cursor = text.indexOf(token, end + 1)
        }
        return ranges
    }
}
