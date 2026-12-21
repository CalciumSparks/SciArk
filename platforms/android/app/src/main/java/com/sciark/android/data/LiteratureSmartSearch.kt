package com.sciark.android.data

import kotlinx.serialization.json.JsonArray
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
    private const val MAX_CONCEPTS: Int = 8
    private val TERM_REGEX = Regex("[a-z0-9]{2,}|[\\u4e00-\\u9fff]{2,}")
    private val TITLE_STRIP_REGEX = Regex("[^\\p{L}\\p{N}]+")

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

    fun heuristicRank(question: String, records: List<PaperRecord>): List<RankedPaper> {
        val terms = tokenize(question)
        return records
            .mapIndexed { index, record -> index to heuristicScore(record, terms) }
            .sortedWith(compareByDescending<Pair<Int, RankedPaper>> { it.second.score }.thenBy { it.first })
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
            .sortedWith(compareByDescending<Pair<Int, RankedPaper>> { it.second.score }.thenBy { it.first })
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

    private fun titleKey(record: PaperRecord, title: String): String {
        val normalized = title.lowercase().replace(TITLE_STRIP_REGEX, "")
        if (normalized.isEmpty()) return ""
        val author = record.authors.firstOrNull { it.isNotBlank() }?.trim().orEmpty()
        val surname = author.split(Regex("[\\s,，　]+")).filter { it.isNotEmpty() }.lastOrNull()?.lowercase().orEmpty()
        return "$normalized|$surname|${record.year ?: ""}"
    }
}
