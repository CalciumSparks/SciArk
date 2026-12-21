package com.sciark.android.data

import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlinx.serialization.Serializable

/** `ai.usage.record` request DTO; nullable fields are omitted from JSON when null. */
@Serializable
data class AiUsageRecordParams(
    val projectId: String? = null,
    val taskId: String,
    val version: String? = null,
    val modelId: String = "",
    val promptTokens: Long? = null,
    val completionTokens: Long? = null,
    val totalTokens: Long? = null,
    val elapsedMs: Long? = null,
    val outcome: String? = null,
)

/** `ai.usage.record` result (`sciark-ai-usage@1`). */
@Serializable
data class AiUsageRecordResult(
    val schema: String = "",
    val id: String = "",
    val createdAt: String = "",
    val totalTokens: Long = 0L,
    val outcome: String = "",
)

/** `ai.usage.summary` request DTO. */
@Serializable
data class AiUsageSummaryParams(
    val projectId: String? = null,
    val since: String? = null,
)

@Serializable
data class AiUsageTaskTotal(
    val taskId: String = "",
    val calls: Long = 0L,
    val totalTokens: Long = 0L,
)

@Serializable
data class AiUsageModelTotal(
    val modelId: String = "",
    val calls: Long = 0L,
    val totalTokens: Long = 0L,
)

@Serializable
data class AiBudgetWindow(
    val dailyTokenLimit: Long = 0L,
    val windowStart: String = "",
    val usedInWindow: Long = 0L,
    val remaining: Long? = null,
    val exceeded: Boolean = false,
)

/** `ai.usage.summary` result (schema `sciark-ai-usage@1`). */
@Serializable
data class AiUsageSummary(
    val schema: String = "",
    val calls: Long = 0L,
    val promptTokens: Long = 0L,
    val completionTokens: Long = 0L,
    val totalTokens: Long = 0L,
    val elapsedMs: Long = 0L,
    val byTask: List<AiUsageTaskTotal> = emptyList(),
    val byModel: List<AiUsageModelTotal> = emptyList(),
    val budget: AiBudgetWindow = AiBudgetWindow(),
)

@Serializable
data class AiBudget(
    val dailyTokenLimit: Long = 0L,
)

/** `ai.budget.get` / `ai.budget.set` result. */
@Serializable
data class AiBudgetResult(
    val schema: String = "",
    val budget: AiBudget = AiBudget(),
)

@Serializable
data class AiBudgetSetParams(
    val dailyTokenLimit: Long,
)

/** Shared constants, validation, local-day window conversion and Copilot accounting helpers. */
object AiUsageRules {
    const val SCHEMA: String = "sciark-ai-usage@1"
    const val MAX_DAILY_TOKEN_LIMIT: Long = 1_000_000_000L
    const val MAX_TOKENS_PER_CALL: Long = 1_000_000_000L
    const val MAX_ELAPSED_MS: Long = 3_600_000L
    const val MAX_PROJECT_ID_LENGTH: Int = 80
    const val MAX_TASK_ID_LENGTH: Int = 80
    const val MAX_VERSION_LENGTH: Int = 40
    const val MAX_MODEL_ID_LENGTH: Int = 160
    val OUTCOMES: Set<String> = setOf("ok", "failed", "cancelled")

    private val UTC_MILLIS: DateTimeFormatter =
        DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.ROOT).withZone(ZoneOffset.UTC)

    /** Local calendar-day start converted to the UTC ISO form expected by ai.usage.summary. */
    fun localDayStartUtcIso(now: Instant = Instant.now(), zone: ZoneId = ZoneId.systemDefault()): String {
        val localStart = now.atZone(zone).toLocalDate().atStartOfDay(zone).toInstant()
        return UTC_MILLIS.format(localStart)
    }

    /** Returns a user-facing validation error, or null when raw is an integer in 0..1_000_000_000. */
    fun validateDailyTokenLimit(raw: String): String? {
        val text = raw.trim()
        if (text.isEmpty()) return "请输入每日 Token 上限（0 = 不限制）"
        val value = text.toLongOrNull() ?: return "每日 Token 上限必须是整数"
        return validateDailyTokenLimitValue(value)
    }

    fun validateDailyTokenLimitValue(value: Long): String? {
        if (value < 0L || value > MAX_DAILY_TOKEN_LIMIT) {
            return "每日 Token 上限必须在 0 到 $MAX_DAILY_TOKEN_LIMIT 之间"
        }
        return null
    }

    fun parseDailyTokenLimit(raw: String): Long? {
        val value = raw.trim().toLongOrNull() ?: return null
        return value.takeIf { validateDailyTokenLimitValue(it) == null }
    }

    fun budgetExceededMessage(used: Long, limit: Long): String =
        "今日 Token 预算已用完（已用 $used / 上限 $limit）"

    fun budgetLimitLabel(limit: Long): String = if (limit > 0L) "$limit tokens" else "不限制"

    fun copilotUsageLine(summary: AiUsageSummary?): String {
        if (summary == null) return "今日用量尚未读取"
        val used = summary.budget.usedInWindow
        val limit = summary.budget.dailyTokenLimit
        return if (limit > 0L) {
            "今日用量 $used/$limit tokens"
        } else {
            "今日用量 $used tokens（未设置预算上限）"
        }
    }

    fun withDailyTokenLimit(window: AiBudgetWindow, limit: Long): AiBudgetWindow {
        val safeLimit = limit.coerceIn(0L, MAX_DAILY_TOKEN_LIMIT)
        val used = window.usedInWindow.coerceAtLeast(0L)
        return window.copy(
            dailyTokenLimit = safeLimit,
            remaining = if (safeLimit > 0L) (safeLimit - used).coerceAtLeast(0L) else null,
            exceeded = safeLimit > 0L && used >= safeLimit,
        )
    }

    fun clampElapsedMs(value: Long): Long = value.coerceIn(0L, MAX_ELAPSED_MS)

    fun clampTokens(value: Long): Long = value.coerceIn(0L, MAX_TOKENS_PER_CALL)

    /** `<profileId>:<model>` with control characters removed and the wire limit applied. */
    fun normalizeModelId(profileId: String, model: String): String =
        "${profileId.trim()}:${model.trim()}"
            .filterNot { it.isISOControl() }
            .take(MAX_MODEL_ID_LENGTH)

    fun sanitizeRecordParams(params: AiUsageRecordParams): AiUsageRecordParams = params.copy(
        projectId = params.projectId?.trim()?.take(MAX_PROJECT_ID_LENGTH)?.ifEmpty { null },
        taskId = params.taskId.trim().take(MAX_TASK_ID_LENGTH),
        version = params.version?.trim()?.filterNot { it.isISOControl() }?.take(MAX_VERSION_LENGTH)?.ifEmpty { null },
        modelId = params.modelId.trim().filterNot { it.isISOControl() }.take(MAX_MODEL_ID_LENGTH),
        promptTokens = params.promptTokens?.let(::clampTokens),
        completionTokens = params.completionTokens?.let(::clampTokens),
        totalTokens = params.totalTokens?.let(::clampTokens),
        elapsedMs = params.elapsedMs?.let(::clampElapsedMs),
        outcome = params.outcome?.let { raw ->
            raw.trim().lowercase().takeIf { it in OUTCOMES } ?: "ok"
        },
    )

    /** Builds the exact record written after a Copilot call, with zeroes when usage is unavailable. */
    fun copilotRecordParams(
        projectId: String,
        version: String,
        profileId: String,
        model: String,
        outcome: String,
        usage: AiUsage?,
        elapsedMs: Long,
        taskId: String = AiTaskContracts.TASK_COPILOT_ANSWER,
    ): AiUsageRecordParams = sanitizeRecordParams(
        AiUsageRecordParams(
            projectId = projectId,
            taskId = taskId.trim().ifEmpty { AiTaskContracts.TASK_COPILOT_ANSWER },
            version = version,
            modelId = normalizeModelId(profileId, model),
            promptTokens = usage?.promptTokens?.toLong() ?: 0L,
            completionTokens = usage?.completionTokens?.toLong() ?: 0L,
            totalTokens = usage?.totalTokens?.toLong() ?: 0L,
            elapsedMs = elapsedMs,
            outcome = outcome.trim().lowercase().takeIf { it in OUTCOMES } ?: "failed",
        ),
    )
}
