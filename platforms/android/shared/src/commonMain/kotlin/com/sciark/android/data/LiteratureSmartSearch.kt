package com.sciark.android.data

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray

/**
 * Pure planning helpers for aggregated literature search. The Rust core owns provider network
 * calls, prompt assembly and deterministic verification; this file parses bounded model replies,
 * supplies a local lexical fallback, merges already-fetched records and resolves campus queries.
 */
data class LiteratureExpandPlan(
    val english: String = "",
    val chinese: String = "",
    val concepts: List<String> = emptyList(),
) {
    fun queries(original: String): List<String> {
        val result = mutableListOf<String>()
        fun add(value: String?) {
            val trimmed = value?.trim().orEmpty()
            if (trimmed.length in 2..500 && result.none { it.equals(trimmed, ignoreCase = true) }) {
                result += trimmed
            }
        }
        add(original)
        add(english)
        add(chinese)
        return result.take(3)
    }
}

data class LiteratureRankEntry(
    val index: Int,
    val score: Double,
    val reason: String,
)

data class LiteratureRankPlan(
    val summary: String,
    val items: List<LiteratureRankEntry>,
)

data class RankedPaper(
    val record: PaperRecord,
    val score: Double,
    val reason: String,
)

object LiteratureSmartSearch {
    const val MAX_RANK_CANDIDATES: Int = 30
    const val SEARCH_REPORT_SCHEMA: String = "sciark-discovery-search-report@1"
    private const val MAX_CONCEPTS: Int = 8
    private val TERM_REGEX = Regex("[a-z0-9]{2,}|[\\u4e00-\\u9fff]{2,}")
    private val TITLE_STRIP_REGEX = Regex("[^\\p{L}\\p{N}]+")
    private val PRETTY_JSON = Json {
        prettyPrint = true
        encodeDefaults = true
        explicitNulls = false
    }
    private val PAYLOAD_JSON = Json {
        encodeDefaults = true
        explicitNulls = true
    }

    /**
     * 0.23 排序同分时的来源优先级（与内核 tie-break 一致）：
     * crossref 0 < openalex 1 < europepmc 2 < pubmed 3 < arxiv 4 < doaj 5 <
     * semanticscholar 6 < google-scholar 7 < google-research 8 < 其他已知 15 <
     * 空白 16 < campus-* 20。
     */
    fun sourcePriority(source: String?): Int {
        val normalized = source?.trim()?.lowercase().orEmpty()
        return when {
            normalized.isEmpty() -> 16
            normalized == "crossref" -> 0
            normalized == "openalex" -> 1
            normalized == "europepmc" -> 2
            normalized == "pubmed" -> 3
            normalized == "arxiv" -> 4
            normalized == "doaj" -> 5
            normalized == "semanticscholar" -> 6
            normalized == "google-scholar" -> 7
            normalized == "google-research" -> 8
            normalized.startsWith("campus-") -> 20
            else -> 15
        }
    }

    /** 0.23：记录是否带有可点击的开放获取 http/https 链接。 */
    fun supportsOpenAccessLink(record: PaperRecord): Boolean {
        val url = record.url?.trim()?.lowercase().orEmpty()
        return url.startsWith("http://") || url.startsWith("https://")
    }

    fun extractJsonObject(reply: String?): String? {
        val text = reply?.trim().orEmpty()
        val start = text.indexOf('{')
        val end = text.lastIndexOf('}')
        return if (start >= 0 && end > start) text.substring(start, end + 1) else null
    }

    fun parseExpand(reply: String?): LiteratureExpandPlan? {
        val slice = extractJsonObject(reply) ?: return null
        val obj = runCatching { CoreContract.json.parseToJsonElement(slice) as? JsonObject }.getOrNull() ?: return null
        fun stringField(name: String): String? {
            val element = obj[name] ?: return null
            val primitive = element as? JsonPrimitive ?: return null
            return if (primitive.isString) primitive.content else null
        }
        val english = stringField("english")?.trim().orEmpty()
        val chinese = stringField("chinese")?.trim().orEmpty()
        if (english.isEmpty() && chinese.isEmpty()) return null
        if (english.length > 500 || chinese.length > 500) return null
        val concepts = mutableListOf<String>()
        val conceptsElement = obj["concepts"]
        if (conceptsElement != null && conceptsElement !is JsonNull) {
            val array = conceptsElement as? JsonArray ?: return null
            for (item in array) {
                val primitive = item as? JsonPrimitive ?: return null
                if (!primitive.isString) return null
                val value = primitive.content.trim()
                if (value.isNotEmpty() && value.length <= 120 &&
                    concepts.none { it.equals(value, ignoreCase = true) }
                ) {
                    concepts += value
                }
                if (concepts.size >= MAX_CONCEPTS) break
            }
        }
        return LiteratureExpandPlan(english = english, chinese = chinese, concepts = concepts)
    }

    fun parseRank(reply: String?, candidateCount: Int): LiteratureRankPlan? {
        if (candidateCount <= 0 || candidateCount > MAX_RANK_CANDIDATES * 2) return null
        val slice = extractJsonObject(reply) ?: return null
        val obj = runCatching { CoreContract.json.parseToJsonElement(slice) as? JsonObject }.getOrNull() ?: return null
        val summary = ((obj["summary"] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: "").trim()
        if (summary.isEmpty() || summary.length > 600) return null
        val itemsArray = obj["items"] as? JsonArray ?: return null
        if (itemsArray.isEmpty() || itemsArray.size > MAX_RANK_CANDIDATES * 2) return null
        val seen = mutableSetOf<Int>()
        val items = mutableListOf<LiteratureRankEntry>()
        for (element in itemsArray) {
            val item = element as? JsonObject ?: return null
            val index = (item["index"] as? JsonPrimitive)?.takeIf { !it.isString }?.content?.toIntOrNull() ?: return null
            if (index !in 0 until candidateCount || !seen.add(index)) return null
            val score = (item["score"] as? JsonPrimitive)?.takeIf { !it.isString }?.content?.toDoubleOrNull() ?: return null
            if (!score.isFinite() || score < 0.0 || score > 1.0) return null
            val reason = ((item["reason"] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: "").trim()
            if (reason.isEmpty() || reason.length > 400) return null
            items += LiteratureRankEntry(index = index, score = score, reason = reason)
        }
        return LiteratureRankPlan(summary = summary, items = items)
    }

    /**
     * 0.23 排序 tie-break：分数高者优先；同分按来源优先级、年份新者优先（未知年份最后）、
     * 有开放获取链接者优先，最后保持原顺序。
     */
    private fun rankedTieBreak(
        left: Pair<Int, RankedPaper>,
        right: Pair<Int, RankedPaper>,
    ): Int {
        val byScore = right.second.score.compareTo(left.second.score)
        if (byScore != 0) return byScore
        val bySource = sourcePriority(left.second.record.source).compareTo(
            sourcePriority(right.second.record.source),
        )
        if (bySource != 0) return bySource
        val leftYear = left.second.record.year
        val rightYear = right.second.record.year
        val byYear = when {
            leftYear == null && rightYear == null -> 0
            leftYear == null -> 1
            rightYear == null -> -1
            else -> rightYear.compareTo(leftYear)
        }
        if (byYear != 0) return byYear
        val leftOa = supportsOpenAccessLink(left.second.record)
        val rightOa = supportsOpenAccessLink(right.second.record)
        if (leftOa != rightOa) return if (leftOa) -1 else 1
        return left.first.compareTo(right.first)
    }

    fun heuristicRank(question: String, records: List<PaperRecord>): List<RankedPaper> {
        val terms = tokenize(question)
        return records
            .mapIndexed { index, record -> index to heuristicScore(record, terms) }
            .sortedWith { left, right -> rankedTieBreak(left, right) }
            .map { it.second }
    }

    fun applyRankPlan(
        question: String,
        records: List<PaperRecord>,
        plan: LiteratureRankPlan,
    ): List<RankedPaper> {
        val byIndex = plan.items
            .filter { it.index in records.indices }
            .groupBy { it.index }
            .mapValues { it.value.first() }
        val local = heuristicRank(question, records)
        val result = records.mapIndexed { index, record ->
            val item = byIndex[index]
            if (item != null) {
                RankedPaper(record, item.score.coerceIn(0.0, 1.0), item.reason)
            } else {
                RankedPaper(
                    record = record,
                    score = (local[index].score * 0.5).coerceIn(0.0, 1.0),
                    reason = "模型未给出评分；按本地关键词匹配保留。",
                )
            }
        }
        return result
            .mapIndexed { index, ranked -> index to ranked }
            .sortedWith { left, right -> rankedTieBreak(left, right) }
            .map { it.second }
    }

    fun buildRankCandidates(
        records: List<PaperRecord>,
        max: Int = MAX_RANK_CANDIDATES,
    ): List<JsonObject> = records.take(max.coerceIn(1, MAX_RANK_CANDIDATES)).mapIndexed { index, record ->
        buildJsonObject {
            put("index", index)
            put("title", record.title.trim())
            putJsonArray("authors") { record.authors.forEach { add(it) } }
            put("year", record.year?.let { JsonPrimitive(it) } ?: JsonNull)
            put("venue", record.venue.trim())
            put("abstract", record.abstractText.trim())
            put("source", record.source.trim())
        }
    }

    /** Merge records from free providers and campus pages, filling gaps and keeping longer abstracts. */
    fun mergeAndDedupe(records: Iterable<PaperRecord>): List<PaperRecord> {
        val merged = mutableListOf<PaperRecord>()
        val byDoi = mutableMapOf<String, Int>()
        val byTitle = mutableMapOf<String, Int>()
        for (source in records) {
            val title = source.title.trim()
            if (title.isEmpty()) continue
            val doi = normalizeDoi(source.doi)
            val titleKey = titleKey(source, title)
            val matchIndex = (doi.takeIf { it.isNotEmpty() }?.let { byDoi[it] })
                ?: (titleKey.takeIf { it.isNotEmpty() }?.let { byTitle[it] })
            if (matchIndex == null) {
                val copy = source.copy(
                    title = title,
                    authors = source.authors.toList(),
                    doi = doi.ifEmpty { source.doi },
                )
                val position = merged.size
                merged += copy
                if (doi.isNotEmpty()) byDoi[doi] = position
                if (titleKey.isNotEmpty()) byTitle[titleKey] = position
                continue
            }
            val target = merged[matchIndex]
            val mergedRecord = target.copy(
                authors = target.authors.ifEmpty { source.authors.toList() },
                year = target.year ?: source.year,
                venue = target.venue.ifBlank { source.venue },
                doi = target.doi?.takeIf { it.isNotBlank() } ?: doi.ifEmpty { source.doi },
                abstractText = if (source.abstractText.length > target.abstractText.length) source.abstractText else target.abstractText,
                url = target.url?.takeIf { it.isNotBlank() } ?: source.url,
            )
            merged[matchIndex] = mergedRecord
            if (doi.isNotEmpty()) byDoi[doi] = matchIndex
            if (titleKey.isNotEmpty() && titleKey !in byTitle) byTitle[titleKey] = matchIndex
        }
        return merged
    }

    private fun heuristicScore(record: PaperRecord, queryTerms: List<String>): RankedPaper {
        if (queryTerms.isEmpty()) {
            return RankedPaper(record, 0.1, "本地回退：检索词没有可匹配的字母或中文词。")
        }
        val title = record.title.lowercase()
        val abstractText = record.abstractText.lowercase()
        val venue = record.venue.lowercase()
        var matched = 0
        var total = 0.0
        for (term in queryTerms) {
            val weight = when {
                title.contains(term) -> 3
                abstractText.contains(term) -> 1
                venue.contains(term) -> 1
                else -> 0
            }
            if (weight > 0) {
                matched += 1
                total += weight
            }
        }
        val maxWeight = queryTerms.size * 3.0
        val raw = if (maxWeight > 0) (total / maxWeight).coerceIn(0.0, 1.0) else 0.0
        val score = if (raw > 0) (0.15 + raw * 0.85).coerceIn(0.0, 1.0) else 0.05
        val rounded = kotlin.math.round(score * 1000.0) / 1000.0
        val reason = if (matched > 0) {
            "本地关键词匹配：命中 $matched/${queryTerms.size} 个检索词。"
        } else {
            "本地回退：标题与摘要未命中检索词。"
        }
        return RankedPaper(record, rounded, reason)
    }

    private fun tokenize(text: String?): List<String> {
        if (text.isNullOrBlank()) return emptyList()
        val terms = linkedSetOf<String>()
        for (match in TERM_REGEX.findAll(text.lowercase())) {
            val token = match.value
            if (token.isEmpty()) continue
            val first = token[0]
            if (first in '\u4e00'..'\u9fff' && token.length >= 2) {
                for (i in 0 until token.length - 1) terms += token.substring(i, i + 2)
                if (token.length <= 8) terms += token
            } else {
                terms += token
            }
        }
        return terms.toList()
    }

    private fun normalizeDoi(value: String?): String {
        var doi = value?.trim()?.lowercase().orEmpty()
        for (prefix in listOf("https://doi.org/", "http://doi.org/", "https://dx.doi.org/", "doi:")) {
            if (doi.startsWith(prefix)) {
                doi = doi.removePrefix(prefix).trim()
                break
            }
        }
        return doi.trimEnd('.', ',', ';')
    }

    /**
     * 0.23 检索报告载荷（供 `discover.report.save` 与剪贴板导出使用）。
     * 字段全部为 camelCase；`reports` 中可空的 `message` / `suggestion` 显式写成 JSON null。
     */
    fun buildSearchReportPayload(
        query: String,
        queries: List<String>,
        smart: Boolean,
        modelExpandUsed: Boolean,
        modelRankUsed: Boolean,
        reports: List<SourceReport>,
        contributions: List<LiteratureSourceContribution>,
        totalBeforeDedupe: Int,
        duplicatesRemoved: Int,
        totalUnique: Int,
        returned: Int,
        notes: List<String>,
    ): JsonObject {
        val reportArray = JsonArray(
            reports.map { PAYLOAD_JSON.encodeToJsonElement(SourceReport.serializer(), it) },
        )
        val contributionArray = JsonArray(
            contributions.map {
                PAYLOAD_JSON.encodeToJsonElement(LiteratureSourceContribution.serializer(), it)
            },
        )
        return buildJsonObject {
            put("schema", SEARCH_REPORT_SCHEMA)
            put("query", query.trim())
            putJsonArray("queries") { queries.forEach { add(it) } }
            put("smart", smart)
            put("modelExpandUsed", modelExpandUsed)
            put("modelRankUsed", modelRankUsed)
            put("reports", reportArray)
            put("contributions", contributionArray)
            put("totalBeforeDedupe", totalBeforeDedupe)
            put("duplicatesRemoved", duplicatesRemoved)
            put("totalUnique", totalUnique)
            put("returned", returned)
            putJsonArray("notes") { notes.forEach { add(it) } }
        }
    }

    /** 把保存后的发现报告格式化为缩进 JSON，供剪贴板复制/人工核对。 */
    fun formatReportJson(report: DiscoveryReport): String =
        PRETTY_JSON.encodeToString(DiscoveryReport.serializer(), report)

    /** [formatReportJson] 的简短别名。 */
    fun reportJson(report: DiscoveryReport): String = formatReportJson(report)

    /**
     * 0.23：当内核未返回 contributions（旧内核或仅有校园批次）时，从展示结果近似构造来源贡献。
     * `beforeDedupe` 取 `totalBeforeDedupe`（无法归属时按结果数），`unique` 为各来源保留条数，
     * `merged` 为差值（不小于 0）。
     */
    fun buildContributionsFromRecords(
        records: List<PaperRecord>,
        totalBeforeDedupe: Int = records.size,
    ): List<LiteratureSourceContribution> {
        if (records.isEmpty()) return emptyList()
        val counts = linkedMapOf<String, Int>()
        for (record in records) {
            val source = record.source.trim().ifEmpty { "unknown" }
            counts[source] = (counts[source] ?: 0) + 1
        }
        val uniqueSum = counts.values.sum()
        val beforeTotal = if (totalBeforeDedupe > uniqueSum) totalBeforeDedupe else uniqueSum
        val extra = beforeTotal - uniqueSum
        val entries = counts.entries.toList()
        return entries.mapIndexed { index, (source, unique) ->
            val merged = if (index == 0) extra else 0
            LiteratureSourceContribution(
                source = source,
                beforeDedupe = unique + merged,
                unique = unique,
                merged = merged,
            )
        }
    }

    /** 把任意 JSON 载荷格式化为缩进 JSON。 */
    fun formatPayloadForClipboard(payload: JsonElement): String =
        PRETTY_JSON.encodeToString(JsonElement.serializer(), payload)

    private fun titleKey(record: PaperRecord, title: String): String {
        val normalized = title.lowercase().replace(TITLE_STRIP_REGEX, "")
        if (normalized.isEmpty()) return ""
        val author = record.authors.firstOrNull { it.isNotBlank() }?.trim().orEmpty()
        val surname = author.split(Regex("[\\s,，　]+")).filter { it.isNotEmpty() }.lastOrNull()?.lowercase().orEmpty()
        return "$normalized|$surname|${record.year ?: ""}"
    }
}
