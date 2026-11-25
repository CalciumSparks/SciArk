package com.sciark.android.data

import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** AI 细化失败：message 直接展示给用户；调用方保留启发式规则。 */
class AiRefinementException(message: String, cause: Throwable? = null) : Exception(message, cause)

/**
 * M4.1 Gate：把 `CampusPageProbe` 压成严格 JSON 交给模型，再把返回的选择器合并回启发式规则。
 *
 * 安全边界：
 * - 摘要只含 title/url/source、表单选择器、候选容器与样例标题；**绝不含页面正文**。
 * - 摘要 ≤ [MAX_SUMMARY_CHARS] 字符。
 * - 只接受真正出现在 probe 里的选择器；模型编造的一律丢弃，缺失字段继续用启发式值。
 */
object AiRefinement {
    const val MAX_SUMMARY_CHARS: Int = 2500
    const val MAX_FORMS: Int = 10
    const val MAX_CANDIDATES: Int = 8
    const val MAX_SAMPLE_TITLES: Int = 3
    const val MAX_FORM_INPUTS: Int = 5

    val FIELD_NAMES: List<String> = listOf(
        "queryInput",
        "submit",
        "item",
        "title",
        "link",
        "authors",
        "year",
        "venue",
        "abstract",
        "nextPage",
    )

    const val SYSTEM_PROMPT: String =
        "你是校园文献检索页面的结构识别助手。只输出一个 JSON 对象，不要 Markdown 围栏、不要解释。\n" +
            "输出格式：{\"fields\":{\"queryInput\":\"选择器或 null\",...},\"notes\":\"简短中文说明\"}。\n" +
            "fields 的键只能取：" + "queryInput, submit, item, title, link, authors, year, venue, abstract, nextPage。\n" +
            "每个值必须是页面探针 JSON 中出现过的 CSS 选择器字符串；无法确定时写 null。禁止编造选择器。"

    data class Result(
        val schema: CampusPageSchema,
        val applied: Int,
        val rejected: Int,
        val missing: Int,
        val summaryChars: Int,
        val notes: String,
    )

    /**
     * 严格 JSON 摘要：只保留标题/URL/来源、前 10 个表单与 8 个候选容器（每个最多 3 条样例标题）。
     * 超长时先删样例标题，再删候选，最后删表单。
     */
    fun summaryJson(probe: CampusPageProbe): String {
        val safe = CampusPageBridge.sanitizeProbe(probe)
        val forms = safe.forms.take(MAX_FORMS).map { form ->
            buildJsonObject {
                put("selector", form.selector)
                if (form.action.isNotBlank()) put("action", form.action)
                if (form.method.isNotBlank()) put("method", form.method)
                val inputs = form.inputs
                    .map { it.selector.trim() }
                    .filter { it.isNotEmpty() }
                    .take(MAX_FORM_INPUTS)
                if (inputs.isNotEmpty()) {
                    put("inputs", buildJsonArray { inputs.forEach { add(it) } })
                }
            }
        }.toMutableList()
        val candidates = safe.candidates.take(MAX_CANDIDATES).map { candidate ->
            buildJsonObject {
                put("selector", candidate.selector)
                put("count", candidate.count)
                val titles = candidate.sampleTitles
                    .map { it.trim() }
                    .filter { it.isNotEmpty() }
                    .take(MAX_SAMPLE_TITLES)
                if (titles.isNotEmpty()) {
                    put("sampleTitles", buildJsonArray { titles.forEach { add(it) } })
                }
            }
        }.toMutableList()

        fun render(): String = buildJsonObject {
            put("title", safe.title.take(CampusPageBridge.MAX_TITLE))
            put("url", safe.url)
            put("source", safe.source)
            if (forms.isNotEmpty()) {
                put("forms", buildJsonArray { forms.forEach { add(it) } })
            }
            if (candidates.isNotEmpty()) {
                put("candidates", buildJsonArray { candidates.forEach { add(it) } })
            }
        }.toString()

        var text = render()
        while (text.length > MAX_SUMMARY_CHARS) {
            val withTitles = candidates.indexOfLast { candidate ->
                val titles = candidate["sampleTitles"] as? JsonArray
                titles != null && titles.isNotEmpty()
            }
            when {
                withTitles >= 0 -> {
                    val candidate = candidates[withTitles]
                    val titles = (candidate["sampleTitles"] as JsonArray).dropLast(1)
                    candidates[withTitles] = buildJsonObject {
                        candidate.forEach { (key, value) ->
                            if (key != "sampleTitles") put(key, value)
                        }
                        if (titles.isNotEmpty()) {
                            put("sampleTitles", buildJsonArray { titles.forEach { add(it) } })
                        }
                    }
                }

                candidates.isNotEmpty() -> candidates.removeAt(candidates.lastIndex)
                forms.isNotEmpty() -> forms.removeAt(forms.lastIndex)
                else -> break
            }
            text = render()
        }
        return text
    }

    fun messages(probe: CampusPageProbe): List<AiChatMessage> = listOf(
        AiChatMessage(role = "system", content = SYSTEM_PROMPT),
        AiChatMessage(role = "user", content = "页面探针 JSON：\n${summaryJson(probe)}"),
    )

    /** probe 中出现过的所有选择器（表单、输入框、候选容器）。 */
    fun selectors(probe: CampusPageProbe): Set<String> {
        val safe = CampusPageBridge.sanitizeProbe(probe)
        val result = linkedSetOf<String>()
        safe.forms.forEach { form ->
            if (form.selector.isNotBlank()) result += form.selector
            form.inputs.forEach { input ->
                if (input.selector.isNotBlank()) result += input.selector
            }
        }
        safe.candidates.forEach { candidate ->
            if (candidate.selector.isNotBlank()) result += candidate.selector
        }
        return result
    }

    /**
     * 合并模型回复。任何解析问题都抛 [AiRefinementException]，调用方据此保留原启发式规则。
     */
    fun apply(
        reply: String,
        probe: CampusPageProbe,
        heuristic: CampusPageSchema,
        model: String,
    ): Result {
        val obj = extractObject(reply)
        val fields = obj["fields"] as? JsonObject
            ?: throw AiRefinementException("AI 回复的 JSON 缺少 fields 对象。")
        val notes = (obj["notes"] as? JsonPrimitive)
            ?.takeIf { it.isString }
            ?.content
            ?.trim()
            .orEmpty()
        val allowed = selectors(probe)
        val base = CampusPageBridge.sanitizeSchema(heuristic)

        var applied = 0
        var rejected = 0
        var missing = 0

        fun pick(name: String, current: String): String {
            val raw = fields[name]
            val selector = (raw as? JsonPrimitive)
                ?.takeIf { it.isString }
                ?.content
                ?.trim()
                .orEmpty()
            if (selector.isEmpty()) {
                missing += 1
                return current
            }
            if (selector.length > CampusPageBridge.MAX_SELECTOR || selector !in allowed) {
                rejected += 1
                return current
            }
            applied += 1
            return selector
        }

        val merged = base.copy(
            queryInputSelector = pick("queryInput", base.queryInputSelector),
            submitSelector = pick("submit", base.submitSelector),
            itemSelector = pick("item", base.itemSelector),
            titleSelector = pick("title", base.titleSelector),
            linkSelector = pick("link", base.linkSelector),
            authorsSelector = pick("authors", base.authorsSelector),
            yearSelector = pick("year", base.yearSelector),
            venueSelector = pick("venue", base.venueSelector),
            abstractSelector = pick("abstract", base.abstractSelector),
            nextPageSelector = pick("nextPage", base.nextPageSelector),
            generatedBy = "ai",
            aiModel = model.trim().take(CampusPageBridge.MAX_TITLE),
        )
        val combinedNotes = buildNotes(base.notes, notes, missing, rejected)
        return Result(
            schema = CampusPageBridge.sanitizeSchema(merged.copy(notes = combinedNotes)),
            applied = applied,
            rejected = rejected,
            missing = missing,
            summaryChars = summaryJson(probe).length,
            notes = notes,
        )
    }

    private fun buildNotes(
        heuristicNotes: String,
        aiNotes: String,
        missing: Int,
        rejected: Int,
    ): String {
        val parts = mutableListOf<String>()
        if (heuristicNotes.isNotBlank()) parts += heuristicNotes.trim()
        if (aiNotes.isNotBlank()) parts += "AI：${aiNotes.take(260)}"
        if (missing > 0 || rejected > 0) {
            parts += "AI 未提供或无效的字段沿用启发式（缺失 $missing 项，过滤 $rejected 个选择器）"
        }
        return parts.joinToString("；").take(CampusPageBridge.MAX_SELECTOR)
    }

    /** 容忍模型包一层 Markdown 围栏或前后说明，取第一个 `{` 到最后一个 `}`。 */
    private fun extractObject(reply: String): JsonObject {
        var text = reply.trim()
        if (text.startsWith("```")) {
            text = text.removePrefix("```json").removePrefix("```")
            if (text.endsWith("```")) text = text.removeSuffix("```")
            text = text.trim()
        }
        val start = text.indexOf('{')
        val end = text.lastIndexOf('}')
        if (start < 0 || end <= start) {
            throw AiRefinementException("AI 回复里没有 JSON 对象。")
        }
        return try {
            CoreContract.json.parseToJsonElement(text.substring(start, end + 1)) as? JsonObject
                ?: throw AiRefinementException("AI 回复的顶层不是 JSON 对象。")
        } catch (e: AiRefinementException) {
            throw e
        } catch (e: SerializationException) {
            throw AiRefinementException("AI 回复的 JSON 无法解析：${e.message ?: "格式错误"}", e)
        } catch (e: IllegalArgumentException) {
            throw AiRefinementException("AI 回复的 JSON 无法解析。", e)
        }
    }
}
