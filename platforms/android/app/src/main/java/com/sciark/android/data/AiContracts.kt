package com.sciark.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * M4.1 AI 设置的非敏感部分，与 `settings.json → ai` 一一对应（native-core-v1）。
 *
 * API Key **不在这里**：密钥只由 [AiKeyStore] 保存，内核与 JSON 请求都看不到它。
 */
@Serializable
data class AiSettings(
    val provider: String = AiSettingsRules.DEFAULT_PROVIDER,
    val baseUrl: String = AiSettingsRules.DEFAULT_BASE_URL,
    val model: String = AiSettingsRules.DEFAULT_MODEL,
    val temperature: Double = AiSettingsRules.DEFAULT_TEMPERATURE,
    val maxTokens: Int = AiSettingsRules.DEFAULT_MAX_TOKENS,
    val enabled: Boolean = AiSettingsRules.DEFAULT_ENABLED,
)

/** `ai.settings` / `ai.saveSettings` 的统一结果：`{ "settings": … }`。 */
@Serializable
data class AiSettingsResult(
    val settings: AiSettings = AiSettings(),
)

/** `ai.saveSettings` 的请求参数：`{ "settings": … }`。 */
@Serializable
data class SaveAiSettingsParams(
    val settings: AiSettings,
)

/**
 * 设置字段校验与归一化。
 *
 * 与协议一致：provider 只能是三个 id，baseUrl 必须是 http(s)，model 1..120 字符；
 * temperature / maxTokens 在发送前夹到协议范围，避免把明显越界的值递给内核。
 */
object AiSettingsRules {
    const val DEFAULT_PROVIDER: String = "tokendance"
    const val DEFAULT_BASE_URL: String = "https://tokendance.space/gateway/v1"
    const val DEFAULT_MODEL: String = "deepseek-flash-latest"
    const val DEFAULT_TEMPERATURE: Double = 0.7
    const val DEFAULT_MAX_TOKENS: Int = 2048
    const val DEFAULT_ENABLED: Boolean = false

    const val MAX_BASE_URL_LENGTH: Int = 300
    const val MAX_MODEL_LENGTH: Int = 120
    const val MIN_TEMPERATURE: Double = 0.0
    const val MAX_TEMPERATURE: Double = 2.0
    const val MIN_MAX_TOKENS: Int = 1
    const val MAX_MAX_TOKENS: Int = 32768

    val PROVIDERS: List<String> = listOf("tokendance", "deepseek", "openai", "custom")

    fun providerLabel(provider: String): String = when (provider.trim().lowercase()) {
        "tokendance" -> "TokenDance"
        "deepseek" -> "DeepSeek"
        "openai" -> "OpenAI"
        "custom" -> "自定义（OpenAI 兼容）"
        else -> provider.ifBlank { "未选择" }
    }

    /** 与协议相同的归一化：trim、provider 小写、去掉 baseUrl 末尾斜杠、数值夹取。 */
    fun normalize(settings: AiSettings): AiSettings = settings.copy(
        provider = settings.provider.trim().lowercase(),
        baseUrl = settings.baseUrl.trim().trimEnd('/'),
        model = settings.model.trim(),
        temperature = settings.temperature.coerceIn(MIN_TEMPERATURE, MAX_TEMPERATURE),
        maxTokens = settings.maxTokens.coerceIn(MIN_MAX_TOKENS, MAX_MAX_TOKENS),
    )

    /** 返回中文错误；null 表示可以提交。 */
    fun validate(raw: AiSettings): String? {
        if (!raw.temperature.isFinite()) return "temperature 必须是数字"
        val provider = raw.provider.trim().lowercase()
        if (provider !in PROVIDERS) return "provider 必须是 TokenDance、DeepSeek、OpenAI 或自定义兼容服务"
        val baseUrl = raw.baseUrl.trim()
        validateBaseUrl(baseUrl)?.let { return it }
        val model = raw.model.trim()
        if (model.isEmpty()) return "model 不能为空"
        if (model.length > MAX_MODEL_LENGTH) return "model 不能超过 $MAX_MODEL_LENGTH 个字符"
        if (raw.temperature < MIN_TEMPERATURE || raw.temperature > MAX_TEMPERATURE) {
            return "temperature 必须在 0 到 2 之间"
        }
        if (raw.maxTokens < MIN_MAX_TOKENS || raw.maxTokens > MAX_MAX_TOKENS) {
            return "maxTokens 必须在 1 到 32768 之间"
        }
        return null
    }

    private fun validateBaseUrl(baseUrl: String): String? {
        if (baseUrl.isEmpty()) return "baseUrl 不能为空"
        if (baseUrl.length > MAX_BASE_URL_LENGTH) {
            return "baseUrl 不能超过 $MAX_BASE_URL_LENGTH 个字符"
        }
        return EndpointPolicy.validateBaseUrl(baseUrl)
    }

    /**
     * Selecting another provider also switches the endpoint/model to that provider's defaults.
     * Custom clears both fields so the previous provider's URL/model is never silently reused.
     */
    fun applyProviderSelection(editor: AiSettingsEditor, provider: String): AiSettingsEditor {
        val normalized = provider.trim().lowercase()
        val preset = ProviderDefaults.forProvider(normalized)
        return editor.copy(
            provider = normalized,
            baseUrl = preset?.baseUrl.orEmpty(),
            model = preset?.model.orEmpty(),
        )
    }

    /** 把服务端返回值夹回合法范围：旧版本内核多给的字段/数值不应让界面崩溃。 */
    fun sanitize(settings: AiSettings): AiSettings = normalize(settings)
}

/**
 * 设置页的编辑态。数值用文本保存，才能在输入过程中保留 "0." / 空串等中间状态；
 * 提交时统一走 [error] + [toSettings]。
 */
data class AiSettingsEditor(
    val provider: String = AiSettingsRules.DEFAULT_PROVIDER,
    val baseUrl: String = AiSettingsRules.DEFAULT_BASE_URL,
    val model: String = AiSettingsRules.DEFAULT_MODEL,
    val temperature: String = AiSettingsRules.DEFAULT_TEMPERATURE.toString(),
    val maxTokens: String = AiSettingsRules.DEFAULT_MAX_TOKENS.toString(),
    val enabled: Boolean = AiSettingsRules.DEFAULT_ENABLED,
) {
    fun toSettings(): AiSettings? {
        val temperatureValue = temperature.trim().toDoubleOrNull() ?: return null
        val maxTokensValue = maxTokens.trim().toIntOrNull() ?: return null
        return AiSettings(
            provider = provider.trim().lowercase(),
            baseUrl = baseUrl.trim(),
            model = model.trim(),
            temperature = temperatureValue,
            maxTokens = maxTokensValue,
            enabled = enabled,
        )
    }

    /** 返回第一条中文错误；null 表示可提交。 */
    fun error(): String? {
        val temperatureValue = temperature.trim().toDoubleOrNull() ?: return "temperature 必须是数字"
        if (temperatureValue < 0.0 || temperatureValue > 2.0) return "temperature 必须在 0 到 2 之间"
        val maxTokensValue = maxTokens.trim().toIntOrNull() ?: return "maxTokens 必须是整数"
        if (maxTokensValue < 1 || maxTokensValue > 32768) return "maxTokens 必须在 1 到 32768 之间"
        if (provider.trim().lowercase() !in AiSettingsRules.PROVIDERS) {
            return "provider 必须是 TokenDance 或兼容服务"
        }
        val baseUrlValue = baseUrl.trim()
        if (baseUrlValue.isEmpty()) return "baseUrl 不能为空"
        if (baseUrlValue.length > AiSettingsRules.MAX_BASE_URL_LENGTH) {
            return "baseUrl 不能超过 ${AiSettingsRules.MAX_BASE_URL_LENGTH} 个字符"
        }
        EndpointPolicy.validateBaseUrl(baseUrlValue)?.let { return it }
        val modelValue = model.trim()
        if (modelValue.isEmpty()) return "model 不能为空"
        if (modelValue.length > AiSettingsRules.MAX_MODEL_LENGTH) {
            return "model 不能超过 ${AiSettingsRules.MAX_MODEL_LENGTH} 个字符"
        }
        return null
    }

    companion object {
        fun from(settings: AiSettings): AiSettingsEditor {
            val safe = AiSettingsRules.sanitize(settings)
            return AiSettingsEditor(
                provider = safe.provider,
                baseUrl = safe.baseUrl,
                model = safe.model,
                temperature = formatTemperature(safe.temperature),
                maxTokens = safe.maxTokens.toString(),
                enabled = safe.enabled,
            )
        }

        fun formatTemperature(value: Double): String {
            if (value == value.toLong().toDouble()) return value.toLong().toString()
            return value.toString()
        }
    }
}

/** 一次聊天调用（`ai.test` 与规则细化共用）。 */
@Serializable
data class AiChatMessage(
    val role: String,
    val content: String,
)

@Serializable
data class AiChatRequest(
    val model: String,
    val messages: List<AiChatMessage>,
    val temperature: Double,
    @SerialName("max_tokens") val maxTokens: Int,
    val stream: Boolean = false,
    @SerialName("stream_options") val streamOptions: AiStreamOptions? = null,
)

/** Requests the trailing usage-only chunk from OpenAI-compatible streaming responses. */
@Serializable
data class AiStreamOptions(
    @SerialName("include_usage") val includeUsage: Boolean = true,
)

@Serializable
data class AiUsage(
    @SerialName("prompt_tokens") val promptTokens: Int = 0,
    @SerialName("completion_tokens") val completionTokens: Int = 0,
    @SerialName("total_tokens") val totalTokens: Int = 0,
)

@Serializable
data class AiChatChoice(
    val message: AiChatMessage = AiChatMessage(role = "assistant", content = ""),
)

@Serializable
data class AiChatResponse(
    val model: String = "",
    val choices: List<AiChatChoice> = emptyList(),
    val usage: AiUsage? = null,
)

/** 归一化后的聊天结果（原始 JSON 不进入 UI）。 */
data class AiChatResult(
    val content: String,
    val model: String,
    val usage: AiUsage = AiUsage(),
    val elapsedMs: Long = 0,
)

/** OpenAI-compatible SSE chunk: choices[0].delta.content carries one streamed text fragment. */
@Serializable
data class AiStreamDelta(
    val role: String? = null,
    val content: String? = null,
)

@Serializable
data class AiStreamChoice(
    val index: Int = 0,
    val delta: AiStreamDelta? = null,
    @SerialName("finish_reason") val finishReason: String? = null,
)

@Serializable
data class AiStreamError(
    val message: String = "",
    val type: String = "",
    val code: String? = null,
)

@Serializable
data class AiStreamChunk(
    val id: String = "",
    val model: String = "",
    val choices: List<AiStreamChoice> = emptyList(),
    val usage: AiUsage? = null,
    val error: AiStreamError? = null,
)

/**
 * Model-list helpers for OpenAI-compatible `GET {baseUrl}/models`.
 *
 * Parsing accepts the common response shapes (`{"data":[...]}`, `{"models":[...]}`,
 * top-level arrays, entries as objects with `id` or plain strings), trims and dedupes ids
 * while dropping blank/control-character/over-long entries, and caps the result so a hostile
 * endpoint cannot bloat the editor state.
 */
object ModelListRules {
    const val MAX_MODELS: Int = 500
    const val MAX_MODEL_ID_LENGTH: Int = 200
    const val MAX_VISIBLE_MODELS: Int = 100
    const val MAX_MODEL_FILTER_LENGTH: Int = 120
    const val MAX_MODEL_LIST_BYTES: Int = AiClient.MAX_MODEL_LIST_BYTES
    const val MODEL_LIST_TIMEOUT_MS: Int = AiClient.MODEL_LIST_TIMEOUT_MS

    const val BASE_URL_REQUIRED_MESSAGE: String = "请先填写接口地址，再拉取模型列表。"
    const val UNSUPPORTED_MESSAGE: String =
        "该传输不支持拉取模型列表（仅 TokenDance 与 BYOK 的 OpenAI 兼容接口支持）。"
    const val BYOK_KEY_REQUIRED_MESSAGE: String =
        "请先填写 API Key（可在编辑区填写，或先在下方保存配置并保存 API Key）再拉取模型列表。"
    const val TOKENDANCE_KEY_REQUIRED_MESSAGE: String = "请先连接 TokenDance 账户并保存密钥，再拉取模型列表。"
    const val EMPTY_LIST_NOTICE: String = "服务商返回了空列表，请手动填写模型 ID。"
    const val EMPTY_FILTER_NOTE: String = "没有匹配的模型 ID，请调整筛选条件。"

    private val modelKinds: List<String> = listOf(
        ModelProfileRules.KIND_CHAT,
        ModelProfileRules.KIND_EMBEDDING,
        ModelProfileRules.KIND_RERANK,
    )

    /** Model-list fetch applies only to HTTP OpenAI-compatible profiles (TokenDance / BYOK). */
    fun supports(kind: String, transport: String): Boolean {
        val normalizedKind = kind.trim().lowercase()
        val normalizedTransport = transport.trim().lowercase()
        return normalizedKind in modelKinds &&
            (normalizedTransport == ModelProfileRules.TRANSPORT_OPENAI ||
                normalizedTransport == ModelProfileRules.TRANSPORT_BYOK)
    }

    fun modelListPath(baseUrl: String): String = "${baseUrl.trim().trimEnd('/')}/models"

    /**
     * Parses a model-list JSON payload. Returns null when the document is not JSON or has no
     * recognized list (`data` / `models` array, or a top-level array); a recognized but empty
     * list yields an empty result.
     */
    fun parseModelListJson(raw: String): List<String>? {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return null
        val root: JsonElement = try {
            CoreContract.json.parseToJsonElement(trimmed)
        } catch (e: IllegalArgumentException) {
            return null
        }
        val items: List<JsonElement> = when (root) {
            is JsonArray -> root
            is JsonObject -> {
                val array = listOf("data", "models")
                    .mapNotNull { key -> root[key] }
                    .firstOrNull { it is JsonArray } as? JsonArray
                array ?: return null
            }
            else -> return null
        }
        val ids = LinkedHashSet<String>()
        for (element in items) {
            val candidate = when (element) {
                is JsonPrimitive -> if (element.isString) element.content else null
                is JsonObject -> (element["id"] as? JsonPrimitive)?.takeIf { it.isString }?.content
                else -> null
            }?.trim() ?: continue
            if (!isAcceptableModelId(candidate)) continue
            ids.add(candidate)
            if (ids.size >= MAX_MODELS) break
        }
        return ids.toList()
    }

    private fun isAcceptableModelId(id: String): Boolean =
        id.isNotEmpty() && id.length <= MAX_MODEL_ID_LENGTH && id.none(Char::isISOControl)

    fun notice(count: Int): String = when {
        count <= 0 -> EMPTY_LIST_NOTICE
        count >= MAX_MODELS -> "已拉取 $count 个模型（仅保留前 $MAX_MODELS 个），点选即可填入模型 ID。"
        else -> "已拉取 $count 个模型，点选即可填入模型 ID。"
    }

    fun selectNotice(modelId: String): String = "已选择模型 ${modelId.trim()}"

    fun truncatedNote(): String = "仅显示前 $MAX_VISIBLE_MODELS 个，请用筛选缩小范围"

    /** Case-insensitive substring filter; blanks keep every model. Returns at most [limit] ids. */
    fun filterModels(models: List<String>, filter: String, limit: Int = MAX_VISIBLE_MODELS): List<String> =
        matchingModels(models, filter).take(limit.coerceAtLeast(0))

    /** Total number of models matching [filter], before any display cap. */
    fun filteredCount(models: List<String>, filter: String): Int = matchingModels(models, filter).size

    private fun matchingModels(models: List<String>, filter: String): List<String> {
        val needle = filter.trim().lowercase()
        if (needle.isEmpty()) return models
        return models.filter { it.lowercase().contains(needle) }
    }
}
