package com.sciark.android.data

import java.time.Instant
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/*
 * M2.4 / M2.5 校园契约（详见 protocol/native-core-v1.md）。
 *
 * - M2.4：学校注册表检索、应用学校、校园源 WebVPN 模板。
 * - M2.5：共享页面桥 `platforms/shared/campus-page.js`，以及内核的页面结构提案。
 *
 * 这一层只做 JSON 映射与清洗，不依赖 Android，方便 JVM 单元测试；
 * WebView 的注入脚本也在 [CampusPageBridge] 里以字符串形式给出。
 */

@Serializable
data class CampusSchoolSummary(
    val name: String = "",
    val roots: List<String> = emptyList(),
    val vpnHost: String = "",
    val vpnProduct: String = "",
    val carsiIdp: String = "",
    val entryCount: Int = 0,
    /** webvpn / carsi / portal / none */
    val access: String = "none",
)

@Serializable
data class CampusSchoolSearchResult(
    val query: String = "",
    val total: Int = 0,
    val schools: List<CampusSchoolSummary> = emptyList(),
)

@Serializable
data class CampusSchoolSelection(
    val name: String = "",
    val roots: List<String> = emptyList(),
    val vpnHost: String = "",
    val vpnType: String = "",
    val vpnLogin: String = "",
    val carsiIdp: String = "",
    /** `campus-db-1..30`、`cnki`、`wanfang`、`scholar` → 学校专属 WebVPN 地址。 */
    val templates: Map<String, String> = emptyMap(),
    val entries: Map<String, String> = emptyMap(),
    val derivedAt: String = "",
)

@Serializable
data class CampusApplySchoolResult(
    val school: CampusSchoolSelection = CampusSchoolSelection(),
    val settings: JsonObject? = null,
)

@Serializable
data class CampusSelectedSchoolResult(
    val school: CampusSchoolSelection? = null,
)

@Serializable
data class CampusPageFormInput(
    val name: String = "",
    val type: String = "",
    val placeholder: String = "",
    val selector: String = "",
)

@Serializable
data class CampusPageForm(
    val selector: String = "",
    val action: String = "",
    val method: String = "",
    val inputs: List<CampusPageFormInput> = emptyList(),
)

@Serializable
data class CampusPageCandidate(
    val selector: String = "",
    val count: Int = 0,
    val sampleTitles: List<String> = emptyList(),
)

/** `sciarkCampus.probe()` 的返回值；由 [CampusPageBridge.parseProbe] 清洗后提交内核。 */
@Serializable
data class CampusPageProbe(
    val url: String = "",
    val title: String = "",
    val source: String = "",
    val platformId: String = "",
    val loginWall: Boolean = false,
    val captcha: Boolean = false,
    val forms: List<CampusPageForm> = emptyList(),
    val candidates: List<CampusPageCandidate> = emptyList(),
    val text: String = "",
    val capturedAt: String = "",
)

/** `campus.pageSchemaContract` 约定的十个选择器 + 元数据。 */
@Serializable
data class CampusPageSchema(
    val id: String = "",
    val school: String = "",
    val source: String = "",
    val platformId: String = "",
    val url: String = "",
    val title: String = "",
    val queryInputSelector: String = "",
    val submitSelector: String = "",
    val itemSelector: String = "",
    val titleSelector: String = "",
    val linkSelector: String = "",
    val authorsSelector: String = "",
    val yearSelector: String = "",
    val venueSelector: String = "",
    val abstractSelector: String = "",
    val nextPageSelector: String = "",
    val generatedBy: String = "heuristic",
    val confidence: Double = 0.0,
    val aiModel: String = "",
    val capturedAt: String = "",
    val notes: String = "",
) {
    /** 供界面展示的“标题或地址”，避免空标题时出现空行。 */
    val displayName: String
        get() = title.trim().ifEmpty { url.trim().ifEmpty { source.ifEmpty { "未命名页面" } } }
}

@Serializable
data class CampusProposePageSchemaResult(
    val schema: CampusPageSchema = CampusPageSchema(),
    val confidence: Double = 0.0,
    val notes: String = "",
)

@Serializable
data class CampusPageSchemasResult(
    val schemas: List<CampusPageSchema> = emptyList(),
)

@Serializable
data class CampusSavePageSchemaResult(
    val schema: CampusPageSchema = CampusPageSchema(),
    val schemas: List<CampusPageSchema> = emptyList(),
)

@Serializable
data class CampusDeletePageSchemaResult(
    val deleted: Boolean = false,
    val schemas: List<CampusPageSchema> = emptyList(),
)

/**
 * `sciarkCampus.extract(limit)` 的单条记录，字段与 `papers.import` 一致。
 * 桥脚本把未知年份写成 0，映射到 [PaperRecord] 时需要还原为 null。
 */
@Serializable
data class CampusExtractRecord(
    val title: String = "",
    val authors: List<String> = emptyList(),
    val year: Long? = null,
    val venue: String = "",
    val doi: String = "",
    @SerialName("abstract") val abstractText: String = "",
    val url: String = "",
)

/** Result of `window.sciarkCampus.autoSearch(query)`. */
@Serializable
data class CampusAutoSearchResult(
    val submitted: Boolean = false,
    /** clicked | form-submit | enter-key | login-wall | captcha | no-search-input | ... */
    val reason: String = "",
    val selector: String = "",
)

@Serializable
data class CampusExtractResult(
    val url: String = "",
    val title: String = "",
    /** dom / none */
    val extraction: String = "none",
    val records: List<CampusExtractRecord> = emptyList(),
    val warning: String = "",
)

object CampusPageBridge {
    const val VERSION: String = "sciark-campus-page@1"

    const val DEFAULT_EXTRACT_LIMIT: Int = 50
    const val MAX_RECORDS: Int = 50
    const val MAX_PAGE_TEXT: Int = 8000
    const val MAX_FORMS: Int = 10
    const val MAX_FORM_INPUTS: Int = 20
    const val MAX_CANDIDATES: Int = 8
    const val MAX_SAMPLE_TITLES: Int = 5
    const val MAX_SELECTOR: Int = 400
    const val MAX_TITLE: Int = 300

    const val EMPTY_EXTRACT_HINT: String =
        "未在当前页识别到文献条目：请确认已打开检索结果页，或改用 RIS 导入。"
    const val LOGIN_WALL_HINT: String =
        "当前页面看起来是登录页：请先在该窗口完成学校登录，再回到结果页提取。"
    const val CAPTCHA_HINT: String =
        "当前页面包含验证码：请先在浏览器中手动完成验证，再回到结果页提取。"

    /** 文件名；使用 assets 而不是在 Kotlin 里复制 17 KB 脚本。 */
    const val ASSET_NAME: String = "campus-page.js"

    fun nowIso(): String = Instant.now().toString()

    /**
     * `WebView.evaluateJavascript` 的回调值永远是 JSON 文本；当脚本返回
     * `JSON.stringify(obj)` 时会出现“字符串里再套一段 JSON”的双重编码。
     * 这里统一解到真正的 [JsonElement]；空值或 `null` 返回 null。
     */
    fun decodeJsValue(raw: String?): JsonElement? {
        val text = raw?.trim().orEmpty()
        if (text.isEmpty() || text == "null") return null
        val first = runCatching { CoreContract.json.parseToJsonElement(text) }.getOrNull() ?: return null
        if (first is JsonPrimitive && first.isString) {
            val inner = first.content.trim()
            if (inner.startsWith("{") || inner.startsWith("[")) {
                return runCatching { CoreContract.json.parseToJsonElement(inner) }.getOrNull() ?: first
            }
            return first
        }
        return first
    }

    /**
     * 把桥脚本的 `probe()` 结果转成强类型对象并做防御性清洗。
     * 脚本本身已经裁剪过数量上限，这里再兜底一次，避免内核收到异常大的文本。
     */
    fun parseProbe(
        raw: String?,
        source: String,
        platformId: String,
        capturedAt: String = nowIso(),
    ): CampusPageProbe {
        val element = decodeJsValue(raw)
            ?: throw CoreException("bridge_error", "页面脚本没有返回结果，请等页面加载完成后再试。")
        rejectBridgeError(element)
        val probe = try {
            CoreContract.json.decodeFromJsonElement(CampusPageProbe.serializer(), element)
        } catch (e: SerializationException) {
            throw CoreException("invalid_response", "页面结构数据不合法：${e.message ?: "解析失败"}")
        }
        return sanitizeProbe(
            probe.copy(source = source, platformId = platformId, capturedAt = capturedAt),
        )
    }

    /** 解析 `autoSearch(query)` 的结果；登录墙、验证码和表单状态都如实返回。 */
    fun parseAutoSearch(raw: String?): CampusAutoSearchResult {
        val element = decodeJsValue(raw)
            ?: throw CoreException("bridge_error", "自动检索没有返回结果，请等页面加载完成后重试。")
        rejectBridgeError(element)
        return try {
            CoreContract.json.decodeFromJsonElement(CampusAutoSearchResult.serializer(), element)
        } catch (e: SerializationException) {
            throw CoreException("invalid_response", "自动检索结果不合法：${e.message ?: "解析失败"}")
        }
    }

    /** 在入口页填写检索框并触发站点自己的搜索控件；不读取密码、不绕过登录/验证码。 */
    fun autoSearchScript(query: String): String {
        val literal = JsonPrimitive(query.trim()).toString()
        return "(function(){try{" +
            "if(!window.sciarkCampus||typeof window.sciarkCampus.autoSearch!=='function')" +
            "{return JSON.stringify({error:'bridge-missing'});}" +
            "return JSON.stringify(window.sciarkCampus.autoSearch($literal));" +
            "}catch(e){return JSON.stringify({error:String(e&&e.message?e.message:e)});}})()"
    }

    /** 把 `extract(limit)` 的结果转成强类型对象。 */
    fun parseExtract(raw: String?): CampusExtractResult {
        val element = decodeJsValue(raw)
            ?: throw CoreException("bridge_error", "页面脚本没有返回结果，请等页面加载完成后再试。")
        rejectBridgeError(element)
        val result = try {
            CoreContract.json.decodeFromJsonElement(CampusExtractResult.serializer(), element)
        } catch (e: SerializationException) {
            throw CoreException("invalid_response", "文献提取结果不合法：${e.message ?: "解析失败"}")
        }
        return sanitizeExtract(result)
    }

    private fun rejectBridgeError(element: JsonElement) {
        val obj = element as? JsonObject ?: return
        val error = (obj["error"] as? JsonPrimitive)?.contentOrNullSafe()?.trim().orEmpty()
        if (error.isNotEmpty()) {
            throw CoreException("bridge_error", "页面脚本执行失败：$error")
        }
    }

    private fun JsonPrimitive.contentOrNullSafe(): String? = if (isString) content else null

    fun sanitizeProbe(probe: CampusPageProbe): CampusPageProbe = probe.copy(
        url = probe.url.trim(),
        title = probe.title.trim().take(MAX_TITLE),
        source = probe.source.trim(),
        platformId = probe.platformId.trim(),
        forms = probe.forms.take(MAX_FORMS).map { sanitizeForm(it) },
        candidates = probe.candidates.take(MAX_CANDIDATES).map { candidate ->
            candidate.copy(
                selector = candidate.selector.trim().take(MAX_SELECTOR),
                count = candidate.count.coerceAtLeast(0),
                sampleTitles = candidate.sampleTitles
                    .map { it.trim() }
                    .filter { it.isNotEmpty() }
                    .take(MAX_SAMPLE_TITLES),
            )
        },
        text = collapseWhitespace(probe.text).take(MAX_PAGE_TEXT),
        capturedAt = probe.capturedAt.trim(),
    )

    private fun sanitizeForm(form: CampusPageForm): CampusPageForm = form.copy(
        selector = form.selector.trim().take(MAX_SELECTOR),
        action = form.action.trim().take(MAX_SELECTOR),
        method = form.method.trim().lowercase(),
        inputs = form.inputs.take(MAX_FORM_INPUTS).map { input ->
            input.copy(
                name = input.name.trim().take(MAX_SELECTOR),
                type = input.type.trim().lowercase(),
                placeholder = input.placeholder.trim().take(MAX_SELECTOR),
                selector = input.selector.trim().take(MAX_SELECTOR),
            )
        },
    )

    fun sanitizeExtract(result: CampusExtractResult): CampusExtractResult = result.copy(
        url = result.url.trim(),
        title = result.title.trim().take(MAX_TITLE),
        records = result.records.take(MAX_RECORDS).map { record ->
            record.copy(
                title = record.title.trim().take(MAX_TITLE),
                authors = record.authors.map { it.trim() }.filter { it.isNotEmpty() }.distinct(),
                venue = record.venue.trim(),
                doi = record.doi.trim(),
                abstractText = record.abstractText.trim(),
                url = record.url.trim(),
            )
        },
        warning = result.warning.trim(),
    )

    /** 页面结构规则保存前统一裁剪选择器，和内核 400 字符上限保持一致。 */
    fun sanitizeSchema(schema: CampusPageSchema): CampusPageSchema = schema.copy(
        id = schema.id.trim(),
        school = schema.school.trim(),
        source = schema.source.trim(),
        platformId = schema.platformId.trim(),
        url = schema.url.trim().take(MAX_SELECTOR),
        title = schema.title.trim().take(MAX_TITLE),
        queryInputSelector = schema.queryInputSelector.trim().take(MAX_SELECTOR),
        submitSelector = schema.submitSelector.trim().take(MAX_SELECTOR),
        itemSelector = schema.itemSelector.trim().take(MAX_SELECTOR),
        titleSelector = schema.titleSelector.trim().take(MAX_SELECTOR),
        linkSelector = schema.linkSelector.trim().take(MAX_SELECTOR),
        authorsSelector = schema.authorsSelector.trim().take(MAX_SELECTOR),
        yearSelector = schema.yearSelector.trim().take(MAX_SELECTOR),
        venueSelector = schema.venueSelector.trim().take(MAX_SELECTOR),
        abstractSelector = schema.abstractSelector.trim().take(MAX_SELECTOR),
        nextPageSelector = schema.nextPageSelector.trim().take(MAX_SELECTOR),
        notes = schema.notes.trim().take(MAX_SELECTOR),
    )

    /**
     * 提取结果 → `papers.import` 记录。
     * 年份 0 / 空字符串按未知处理；按 DOI（优先）或标题去重。
     */
    fun toPaperRecords(result: CampusExtractResult, source: String = "campus"): List<PaperRecord> {
        val seen = mutableSetOf<String>()
        return result.records.mapNotNull { record ->
            val title = record.title.trim()
            if (title.isEmpty()) return@mapNotNull null
            val key = record.doi.trim().lowercase().ifEmpty { titleKey(title) }
            if (!seen.add(key)) return@mapNotNull null
            PaperRecord(
                title = title,
                authors = record.authors.map { it.trim() }.filter { it.isNotEmpty() }.distinct(),
                year = record.year?.takeIf { it > 0 },
                venue = record.venue.trim(),
                doi = record.doi.trim().ifEmpty { null },
                abstractText = record.abstractText.trim(),
                url = record.url.trim().ifEmpty { null },
                source = source,
            )
        }
    }

    private fun titleKey(title: String): String =
        "title:" + title.lowercase().replace(Regex("\\s+"), " ").trim()

    fun extractSummary(result: CampusExtractResult): String {
        if (result.records.isNotEmpty()) {
            return "识别到 ${result.records.size} 条文献记录，可收入当前课题。"
        }
        return result.warning.trim().ifEmpty { EMPTY_EXTRACT_HINT }
    }

    fun importSummary(imported: Int, duplicates: Int): String = when {
        duplicates > 0 -> "已收入 $imported 篇文献，跳过 $duplicates 篇重复记录"
        else -> "已收入 $imported 篇文献"
    }

    /** 登录/验证码提示；没有明显登录墙时返回 null。 */
    fun loginHint(probe: CampusPageProbe): String? = when {
        probe.loginWall -> LOGIN_WALL_HINT
        probe.captcha -> CAPTCHA_HINT
        else -> null
    }

    fun probeSummary(probe: CampusPageProbe): String {
        val maxItems = probe.candidates.maxOfOrNull { it.count } ?: 0
        val title = probe.title.trim().ifEmpty { "未命名页面" }
        return "页面「$title」：表单 ${probe.forms.size} 个，候选容器 ${probe.candidates.size} 个（最多 $maxItems 条）。"
    }

    fun accessLabel(access: String): String = when (access.trim().lowercase()) {
        "webvpn" -> "WebVPN"
        "carsi" -> "CARSI"
        "portal" -> "门户"
        "none" -> "未收录"
        else -> access.trim().ifEmpty { "未知" }
    }

    fun accessHint(access: String): String = when (access.trim().lowercase()) {
        "webvpn" -> "已收录学校 WebVPN，校园源会自动改写到学校域名。"
        "carsi" -> "学校支持 CARSI，校园源入口可能需要机构登录。"
        "portal" -> "仅有学校门户入口，需要手动完成登录。"
        else -> "该校暂未收录，校园源将使用通用地址。"
    }

    fun injectScript(bridgeJs: String): String =
        "(function(){try{\n$bridgeJs\n;return 'ok';}catch(e){return 'error:'+(e&&e.message?e.message:String(e));}})()"

    /** 先确认桥已注入，再调用 `extract(limit)`；任何异常都转成 JSON 里的 error。 */
    fun extractScript(limit: Int = DEFAULT_EXTRACT_LIMIT): String {
        val safeLimit = limit.coerceIn(1, MAX_RECORDS)
        return "(function(){try{" +
            "if(!window.sciarkCampus||typeof window.sciarkCampus.extract!=='function')" +
            "{return JSON.stringify({error:'bridge-missing'});}" +
            "return JSON.stringify(window.sciarkCampus.extract($safeLimit));" +
            "}catch(e){return JSON.stringify({error:String(e&&e.message?e.message:e)});}})()"
    }

    fun probeScript(): String = "(function(){try{" +
        "if(!window.sciarkCampus||typeof window.sciarkCampus.probe!=='function')" +
        "{return JSON.stringify({error:'bridge-missing'});}" +
        "return JSON.stringify(window.sciarkCampus.probe());" +
        "}catch(e){return JSON.stringify({error:String(e&&e.message?e.message:e)});}})()"

    private fun collapseWhitespace(text: String): String =
        text.replace(Regex("\\s+"), " ").trim()
}

/** 校园源地址解析：优先用所选学校的 WebVPN 模板，否则退回目录里的通用地址。 */
/** Resolved campus query target: URL already carrying the encoded query, or an entry page. */
data class CampusQueryTarget(
    val url: String,
    val embeddedQuery: Boolean,
)

object CampusLinks {
    // Android 的 ICU 正则实现要求花括号成对转义（JVM 桌面实现较宽松），
    // 因此这里把 `}` 也转义，避免 CampusLinks 初始化时 PatternSyntaxException。
    private val PLACEHOLDER = Regex("\\{[^}]+\\}")

    /** Map catalogue source ids to the core's `campus.school.templates` keys. */
    fun templateKey(sourceId: String): String = when (sourceId) {
        "campus-cnki" -> "cnki"
        "campus-wanfang" -> "wanfang"
        "campus-scholar" -> "scholar"
        else -> sourceId
    }

    /** 去掉模板里的 `{q}` 之类占位符；打开纯检索页由用户在页面内输入关键词。 */
    fun stripPlaceholder(url: String): String = url.replace(PLACEHOLDER, "").trim()

    fun resolve(
        sourceId: String,
        templates: Map<String, String>,
        fallback: String,
    ): String {
        val derived = templates[templateKey(sourceId)]?.trim().orEmpty()
        return stripPlaceholder(derived.ifEmpty { fallback })
    }

    /** 该校园源是否有学校专属入口（决定界面上是否提示“通用地址”）。 */
    fun hasTemplate(sourceId: String, templates: Map<String, String>): Boolean =
        !templates[templateKey(sourceId)]?.trim().isNullOrEmpty()

    /**
     * Resolve a campus source for automated search. A `{q}` placeholder is replaced with the
     * percent-encoded query; an entry-only page is returned as-is so the browser can fill and
     * submit the site's own search field through `sciarkCampus.autoSearch`.
     */
    fun resolveForQuery(
        sourceId: String,
        templates: Map<String, String>,
        fallback: String,
        query: String,
    ): CampusQueryTarget? {
        val raw = templates[templateKey(sourceId)]?.trim().orEmpty().ifEmpty { fallback.trim() }
        if (raw.isEmpty()) return null
        val trimmed = query.trim()
        val encoded = java.net.URLEncoder.encode(trimmed, "UTF-8").replace("+", "%20")
        val target = if (raw.contains("{q}")) {
            raw.replace("{q}", encoded)
        } else {
            stripPlaceholder(raw)
        }
        val normalized = normalizeAddress(target)
        if (!normalized.startsWith("https://") && !normalized.startsWith("http://")) return null
        return CampusQueryTarget(
            url = normalized,
            embeddedQuery = raw.contains("{q}") && trimmed.isNotEmpty(),
        )
    }

    fun normalizeAddress(input: String): String {
        val trimmed = input.trim()
        if (trimmed.isEmpty()) return ""
        if (trimmed.startsWith("http://") || trimmed.startsWith("https://")) return trimmed
        return "https://$trimmed"
    }
}
