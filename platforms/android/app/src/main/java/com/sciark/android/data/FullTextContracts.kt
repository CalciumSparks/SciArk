package com.sciark.android.data

import kotlinx.serialization.Serializable

/**
 * M7：全文获取的只读契约（`fulltext.capabilities` / `fulltext.list` / `fulltext.get` /
 * `fulltext.attempts`）。
 *
 * 内核用 serde camelCase 序列化，Kotlin 属性与线上键同名，因此不需要额外的
 * `@SerialName`；所有字段都带默认值，旧内核缺少字段时不会解码失败。Android 只读：
 * 不抓取、不校验、不归档，也不调用 `fulltext.begin` / `fulltext.finish` 这类写入方法。
 */
@Serializable
data class FullTextSourceCapability(
    /** 内核登记的数据源 id（arxiv / europepmc / openalex 等）。 */
    val id: String = "",
    val name: String = "",
    /** 是否为校园/机构来源（依赖用户在桌面端登录）。 */
    val campus: Boolean = false,
    /** full / hybrid / metadata。 */
    val access: String = "",
    /** direct_pdf / oa_lookup / landing / manual。 */
    val acquisition: String = "",
    val note: String = "",
)

/** `fulltext.capabilities` 的响应：schema 版本与正文长度门槛。 */
@Serializable
data class FullTextCapabilities(
    val schema: String = "",
    val minChars: Int = 0,
    val maxChars: Int = 0,
    val sources: List<FullTextSourceCapability> = emptyList(),
)

/**
 * 一篇文献的全文记录。
 *
 * [state] 取值 queued / fetching / parsed / needs_manual / failed / cancelled；
 * [fetchedAt] 只在成功抓取后存在，其余时间为 null。
 */
@Serializable
data class FullTextRecord(
    val projectId: String = "",
    val paperId: String = "",
    val state: String = "",
    val acquisition: String = "",
    val source: String = "",
    val url: String = "",
    val sha256: String = "",
    val bytes: Long = 0,
    val pages: Long = 0,
    val chars: Long = 0,
    val errorCode: String = "",
    val errorMessage: String = "",
    val attempts: Long = 0,
    val fetchedAt: String? = null,
    val createdAt: String = "",
    val updatedAt: String = "",
)

/** `fulltext.get` 的响应：没有记录时 [record] 为 null（不是错误）。 */
@Serializable
data class FullTextRecordResult(
    val record: FullTextRecord? = null,
)

/** `fulltext.list` 的响应：按 updatedAt 倒序，最多 100 条。 */
@Serializable
data class FullTextListResult(
    val records: List<FullTextRecord> = emptyList(),
)

/** 一次抓取尝试；[httpStatus] 只在真正发出 HTTP 请求后存在。 */
@Serializable
data class FullTextAttempt(
    val id: String = "",
    val projectId: String = "",
    val paperId: String = "",
    val attempt: Long = 0,
    /** started / ok / failed / needs_manual / cancelled。 */
    val outcome: String = "",
    val httpStatus: Long? = null,
    val url: String = "",
    val errorCode: String = "",
    val note: String = "",
    val createdAt: String = "",
)

/** `fulltext.attempts` 的响应：最新在前。 */
@Serializable
data class FullTextAttemptsResult(
    val attempts: List<FullTextAttempt> = emptyList(),
)
