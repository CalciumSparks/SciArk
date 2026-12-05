package com.sciark.android.ui

import com.sciark.android.data.VcsCommitEntry
import com.sciark.android.data.VcsStatus
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter

/**
 * M10 GV-1：版本历史页的中文文案。
 *
 * 纯函数、无 Android 依赖，单元测试直接覆盖。未知取值一律回退为原始字符串，
 * 不猜测、不伪造；时间解析失败时退回截断的 ISO 文本。
 */

private val vcsTimeFormatter: DateTimeFormatter = DateTimeFormatter.ofPattern("MM-dd HH:mm")

/** 提交/事件时间：`MM-dd HH:mm`；空值给「时间未知」，解析失败退回截断文本。 */
fun vcsTime(iso: String): String {
    if (iso.isBlank()) return "时间未知"
    return runCatching { Instant.parse(iso) }
        .getOrNull()
        ?.atZone(ZoneId.systemDefault())
        ?.format(vcsTimeFormatter)
        ?: iso.take(16).replace('T', ' ')
}

/** 版本事件类型：init / commit / restore；未知 kind 原样展示。 */
fun vcsEventKind(kind: String): String = when (kind.trim().lowercase()) {
    "init" -> "初始化"
    "commit" -> "提交"
    "restore" -> "恢复"
    else -> kind.trim().ifEmpty { "事件" }
}

/** 提交元信息：`作者 · 时间 · 短哈希`。 */
fun commitMeta(entry: VcsCommitEntry): String {
    val author = entry.author.trim().ifEmpty { "未知作者" }
    val shortHash = entry.shortHash.trim()
        .ifEmpty { entry.hash.trim().take(8) }
        .ifEmpty { "无哈希" }
    return "$author · ${vcsTime(entry.at)} · $shortHash"
}

/**
 * 仓库状态的一句话结论：未初始化 / 干净 / 有未提交改动 / 不可用。
 *
 * Git 不可用优先于初始化状态：没有 git 时其余字段只说明原因，不能报「干净」。
 */
fun statusHeadline(status: VcsStatus): String = when {
    !status.gitAvailable -> "不可用"
    !status.initialized -> "未初始化"
    status.dirty -> "有未提交改动"
    else -> "干净"
}

/** 仓库状态卡里的分支与 HEAD 摘要：`main · 3f2a1b9c`。 */
fun statusBranchHead(status: VcsStatus): String {
    val branch = status.branch?.trim().orEmpty().ifEmpty { "分支未知" }
    val head = status.headShort?.trim().orEmpty()
        .ifEmpty { status.head?.trim().orEmpty().take(8) }
        .ifEmpty { "无提交" }
    return "$branch · $head"
}

/** 仓库状态卡里的最新提交摘要：`初始化版本库 · 12-01 10:03`。 */
fun statusHeadCommit(status: VcsStatus): String {
    val message = status.headMessage?.trim().orEmpty().ifEmpty { "暂无提交说明" }
    return "$message · ${vcsTime(status.headAt.orEmpty())}"
}

/** 状态头像的副标题：交代仓库是否可读与提交总数。 */
fun statusDetail(status: VcsStatus): String {
    if (!status.gitAvailable) return "本机未检测到可用的 Git 可执行文件"
    if (!status.initialized) return "还没有为这个课题初始化版本库"
    val commits = status.commits.coerceAtLeast(0)
    val suffix = if (status.dirty) " · 工作区有未提交改动" else " · 工作区干净"
    return "共 $commits 次提交$suffix"
}
