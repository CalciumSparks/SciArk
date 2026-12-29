package com.sciark.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * M10 GV-1：课题本地版本历史的只读契约（`vcs.status` / `vcs.log` / `vcs.events`）。
 *
 * 内核用 serde camelCase 序列化，这里逐字段写 [SerialName] 与线上键对齐，并给全部字段
 * 默认值：旧内核缺字段时解码不会失败。[VcsStatus] 的 branch / head / headShort /
 * headMessage / headAt 在仓库尚未初始化时由内核返回 null，因此全部声明为可空。
 *
 * Android 只读：不调用 `vcs.init` / `vcs.commit` / `vcs.diff` / `vcs.restore`，
 * 版本提交与恢复在桌面端完成。
 */
@Serializable
data class VcsStatus(
    @SerialName("schema") val schema: String = "",
    @SerialName("projectId") val projectId: String = "",
    /** 仓库实际路径：`<dataDir>/vcs/<projectId>`。 */
    @SerialName("repoPath") val repoPath: String = "",
    /** 本机是否找到可执行的 git；false 时其余字段只说明原因。 */
    @SerialName("gitAvailable") val gitAvailable: Boolean = false,
    /** 仓库是否已经 `git init` 并有第一版提交。 */
    @SerialName("initialized") val initialized: Boolean = false,
    @SerialName("branch") val branch: String? = null,
    @SerialName("head") val head: String? = null,
    @SerialName("headShort") val headShort: String? = null,
    @SerialName("headMessage") val headMessage: String? = null,
    @SerialName("headAt") val headAt: String? = null,
    /** 工作区是否有未提交改动；只统计 `.sciark/state.json`。 */
    @SerialName("dirty") val dirty: Boolean = false,
    /** 提交总数（内核按 `git rev-list --count HEAD` 统计）。 */
    @SerialName("commits") val commits: Int = 0,
)

/** `vcs.log` 的一条提交；[shortHash] 由内核生成，[hash] 保留完整值。 */
@Serializable
data class VcsCommitEntry(
    @SerialName("hash") val hash: String = "",
    @SerialName("shortHash") val shortHash: String = "",
    @SerialName("message") val message: String = "",
    @SerialName("author") val author: String = "",
    @SerialName("at") val at: String = "",
)

/** `vcs.log` 的响应：newest first。 */
@Serializable
data class VcsLog(
    @SerialName("commits") val commits: List<VcsCommitEntry> = emptyList(),
)

/**
 * 一条版本操作事件（init / commit / restore）。
 *
 * [hash] 在事件没有对应提交时为 null；[kind] 保留内核字面值，中文标签由界面层映射。
 */
@Serializable
data class VcsEvent(
    @SerialName("eventId") val eventId: String = "",
    @SerialName("kind") val kind: String = "",
    @SerialName("hash") val hash: String? = null,
    @SerialName("message") val message: String = "",
    @SerialName("createdAt") val createdAt: String = "",
)

/** `vcs.events` 的响应：newest first。 */
@Serializable
data class VcsEvents(
    @SerialName("events") val events: List<VcsEvent> = emptyList(),
)
