package com.sciark.android.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * 0.23 发现空间的只读/落库契约：
 * - `campus.calibration`：校园站点适配器校准状态。
 * - `discover.report.save` / `discover.reports.list`：跨源检索、校园批量与 AI 排序的发现报告。
 *
 * 所有字段带默认值；内核新增字段时由 [CoreContract.json] 的 ignoreUnknownKeys 忽略。
 */
@Serializable
data class CampusCalibrationPlatform(
    val adapter: String = "",
    val database: String = "",
    val fixture: String = "",
    val rowsSelector: String = "",
    val entryMode: String = "",
    val calibrated: Boolean = false,
    val calibrationNotes: String = "",
)

@Serializable
data class CampusCalibrationResult(
    val schema: String = "",
    val platforms: List<CampusCalibrationPlatform> = emptyList(),
) {
    /** 适配器数量。 */
    val adapterCount: Int
        get() = platforms.size

    /** 带有夹具记录的适配器数量。 */
    val fixtureCount: Int
        get() = platforms.count { it.fixture.isNotBlank() }

    /** 尚未在真实站点上校准的适配器数量。 */
    val pendingCalibrationCount: Int
        get() = platforms.count { !it.calibrated }
}

/**
 * 一条发现报告。`payload` 保留任意 JSON 对象（检索报告、校园批次或 AI 排序载荷），
 * 客户端不裁剪也不重排其中的键。
 */
@Serializable
data class DiscoveryReport(
    val id: String = "",
    val projectId: String? = null,
    val kind: String = "",
    val query: String = "",
    val payload: JsonElement? = null,
    val createdAt: String = "",
)

@Serializable
data class DiscoveryReportSaveResult(
    val report: DiscoveryReport = DiscoveryReport(),
)

@Serializable
data class DiscoveryReportListResult(
    val reports: List<DiscoveryReport> = emptyList(),
)

/**
 * `discover.report.save` / `discover.reports.list` 的参数构造。
 * projectId 仅在非空白时发送；limit 仅在 1..[MAX_LIST_LIMIT] 时发送，其余交给内核默认值。
 */
object DiscoveryParams {
    const val DEFAULT_LIST_LIMIT: Int = 20
    const val MAX_LIST_LIMIT: Int = 200

    fun saveParams(
        projectId: String?,
        kind: String,
        query: String,
        payload: JsonObject,
    ): JsonObject = buildJsonObject {
        projectId?.trim()?.takeIf { it.isNotEmpty() }?.let { put("projectId", it) }
        put("kind", kind.trim())
        put("query", query.trim())
        put("payload", payload)
    }

    fun listParams(
        projectId: String? = null,
        limit: Int? = null,
    ): JsonObject = buildJsonObject {
        projectId?.trim()?.takeIf { it.isNotEmpty() }?.let { put("projectId", it) }
        limit?.takeIf { it in 1..MAX_LIST_LIMIT }?.let { put("limit", it) }
    }
}
