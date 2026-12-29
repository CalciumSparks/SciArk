package com.sciark.android.data

import kotlinx.serialization.Serializable

/**
 * M4.2 计算任务（native-core-v1，契约版本仍为 1）。
 *
 * Android 是只读端：只调用 `jobs.list` / `jobs.get` 读取桌面端运行后同步过来的记录，
 * 不创建、不运行、不取消任务。字段与 protocol/native-core-v1.md 的
 * 「M4.2 additions (compute jobs, contract still 1)」一一对应；`exitCode` 与时间
 * 都可能是 null（任务未结束或旧数据缺失）。
 */
@Serializable
data class JobArtifact(
    /** 相对产物目录的文件名，由内核扫描目录得到。 */
    val name: String = "",
    val bytes: Long = 0,
)

@Serializable
data class ComputeJob(
    val id: String = "",
    val projectId: String = "",
    /** python | r | shell */
    val kind: String = "",
    val title: String = "",
    val scriptPath: String = "",
    val args: List<String> = emptyList(),
    val timeoutSeconds: Int = CoreContract.DEFAULT_JOB_TIMEOUT_SECONDS,
    /** 相对项目目录的产物目录；未指定时内核返回 null。 */
    val artifactsDir: String? = null,
    /** queued | running | succeeded | failed | cancelled | interrupted */
    val status: String = "",
    /** 尚未结束（或内核未记录）的任务为 null。 */
    val exitCode: Int? = null,
    /** 失败原因、取消说明等中文/英文短消息；无则为空串。 */
    val message: String = "",
    /** 内核只保留最后 200000 字符；被截断时首行是固定标记。 */
    val logTail: String = "",
    /** 累计输出字节数（不受截断影响）。 */
    val logBytes: Long = 0,
    val artifacts: List<JobArtifact> = emptyList(),
    val createdAt: String = "",
    val startedAt: String? = null,
    val finishedAt: String? = null,
    val updatedAt: String = "",
)

/** `jobs.list` 结果：newest first，最多 200 条。 */
@Serializable
data class JobsListResult(
    val jobs: List<ComputeJob> = emptyList(),
)

/** `jobs.get` 结果：单条任务记录（含完整日志尾部）。 */
@Serializable
data class JobRecordResult(
    val job: ComputeJob = ComputeJob(),
)

/** `jobs.list` 参数；limit 由内核限制为 1..200，默认 50。 */
@Serializable
data class JobsListParams(
    val projectId: String,
    val limit: Int = CoreContract.DEFAULT_JOBS_LIMIT,
)

/** `jobs.get` 参数；jobId 未知时内核返回 CORE_NOT_FOUND。 */
@Serializable
data class JobGetParams(
    val projectId: String,
    val jobId: String,
)
