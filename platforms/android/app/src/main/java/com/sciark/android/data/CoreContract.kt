package com.sciark.android.data

import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/**
 * native-core-v1 JSON 信封。
 * 字段与 protocol/native-core-v1.md 一一对应；新增字段解析时会忽略。
 */
@Serializable
data class CoreRequest(
    val id: String,
    val method: String,
    val params: JsonObject = JsonObject(emptyMap()),
)

@Serializable
data class CoreError(
    val code: String,
    val message: String,
)

@Serializable
data class CoreResponse(
    val id: String? = null,
    val ok: Boolean,
    val result: JsonElement? = null,
    val error: CoreError? = null,
)

@Serializable
data class ProjectSummary(
    val id: String,
    val title: String,
    val field: String = "",
    val question: String = "",
    val summary: String = "",
    val researchType: String = "empirical",
    val stage: String = "question",
    val filePath: String? = null,
    val updatedAt: String = "",
)

@Serializable
data class Settings(
    val theme: String = "voyage",
    val locale: String = "zh-CN",
    val onboarded: Boolean = true,
)

@Serializable
data class BootstrapResult(
    val projects: List<ProjectSummary> = emptyList(),
    val settings: Settings = Settings(),
    val dataDir: String = "",
)

@Serializable
data class CoreVersion(
    val version: String = "",
    val contract: Int = 1,
)

@Serializable
data class CreateProjectParams(
    val title: String,
    val field: String,
    val question: String,
    val summary: String = "",
    val researchType: String,
    val stage: String,
)

/** 契约层错误：code 来自内核，message 可直接展示给用户。 */
class CoreException(val code: String, message: String) : Exception(message)

/**
 * 请求构造与响应解析。
 * UI / 仓库只通过这里接触 JSON，Rust 内核接入后这一层不需要修改。
 */
object CoreContract {
    /** 宽松解析：核心未来加入字段时，旧客户端不应崩溃。 */
    val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
    }

    fun encodeRequest(
        id: String,
        method: String,
        params: JsonObject = JsonObject(emptyMap()),
    ): String = json.encodeToString(
        CoreRequest.serializer(),
        CoreRequest(id = id, method = method, params = params),
    )

    fun parseResponse(raw: String): CoreResponse {
        return try {
            json.decodeFromString(CoreResponse.serializer(), raw)
        } catch (e: SerializationException) {
            throw CoreException(
                code = "invalid_response",
                message = "内核响应不是合法的 native-core-v1 JSON：${e.message ?: "解析失败"}",
            )
        }
    }

    fun <T> requireResult(response: CoreResponse, serializer: KSerializer<T>): T {
        if (!response.ok) {
            val error = response.error
            throw CoreException(
                code = error?.code ?: "core_error",
                message = error?.message ?: "内核调用失败，但没有返回错误信息",
            )
        }
        val result = response.result
            ?: throw CoreException("invalid_response", "内核响应缺少 result 字段")
        return try {
            json.decodeFromJsonElement(serializer, result)
        } catch (e: SerializationException) {
            throw CoreException(
                code = "invalid_response",
                message = "result 字段不符合 native-core-v1：${e.message ?: "解析失败"}",
            )
        }
    }

    fun projectListSerializer() = ListSerializer(ProjectSummary.serializer())

    fun createParams(draft: NewProjectDraft): JsonObject = json.encodeToJsonElement(
        CreateProjectParams.serializer(),
        CreateProjectParams(
            title = draft.title.trim(),
            field = draft.field.trim(),
            question = draft.question.trim(),
            summary = draft.summary.trim(),
            researchType = draft.researchType,
            stage = draft.stage,
        ),
    ).jsonObject

    fun projectIdParams(id: String): JsonObject = buildJsonObject { put("id", id) }
}

/** 新建项目表单的领域对象，与 Compose 无关，便于单元测试。 */
data class NewProjectDraft(
    val title: String,
    val field: String,
    val question: String,
    val summary: String,
    val researchType: String,
    val stage: String,
)
