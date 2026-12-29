package com.sciark.android.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

/**
 * M11 LG-1 长文规划的只读契约（`longform.get` / `longform.progress` / `longform.digests`）。
 *
 * 内核 `longform.rs` 用 serde camelCase 序列化，这里逐字段写 [SerialName] 与线上键对齐，
 * 并给全部字段默认值：旧内核缺字段时解码不会失败。
 *
 * 关键差异：`longform.get` 在课题还没有蓝图时返回 `{"blueprint": null}`（字段存在但为 null），
 * 因此 [LongformBlueprintResult.blueprint] 必须可空；[LongformProgress.nextChapter] 在计划
 * 全部完成时由内核省略，同样可空。
 *
 * Android 只读：不调用 `longform.build` / `save` / `chapter` / `digest`，规划生成、章节状态
 * 推进与摘要写入都在桌面端完成。
 */
@Serializable
data class LongformEvidence(
    @SerialName("papers") val papers: Int = 0,
    @SerialName("citations") val citations: Int = 0,
    @SerialName("figures") val figures: Int = 0,
)

/** 蓝图里的卷（部）；[order] 只存在于章节，卷按数组顺序展示。 */
@Serializable
data class LongformVolume(
    @SerialName("id") val id: String = "",
    @SerialName("title") val title: String = "",
    @SerialName("targetWords") val targetWords: Int = 0,
)

/**
 * 一个章节计划。[status] 取 `planned` / `drafting` / `done`，未知值由界面层原样展示；
 * [contract] 是该章的引用预算，[purpose] 与 [note] 是给写作者的提纲与备注。
 */
@Serializable
data class LongformChapter(
    @SerialName("id") val id: String = "",
    @SerialName("order") val order: Int = 0,
    @SerialName("volumeId") val volumeId: String = "",
    @SerialName("title") val title: String = "",
    /** 与桌面端草稿章节的关联键；LG-1 只存不校验，可能为空。 */
    @SerialName("sectionKey") val sectionKey: String = "",
    @SerialName("targetWords") val targetWords: Int = 0,
    @SerialName("status") val status: String = "",
    @SerialName("contract") val contract: LongformEvidence = LongformEvidence(),
    @SerialName("purpose") val purpose: String = "",
    @SerialName("note") val note: String = "",
    /** 该章已写字数；由桌面端在摘要/章节更新时维护。 */
    @SerialName("words") val words: Int = 0,
)

/**
 * LG-1 蓝图：卷、章节、字数目标与引用预算的整体计划。
 * [draftId] 在独立规划（未绑定草稿）时为 null。
 */
@Serializable
data class LongformBlueprint(
    @SerialName("schema") val schema: String = "",
    @SerialName("projectId") val projectId: String = "",
    @SerialName("title") val title: String = "",
    @SerialName("draftId") val draftId: String? = null,
    @SerialName("volumes") val volumes: List<LongformVolume> = emptyList(),
    @SerialName("chapters") val chapters: List<LongformChapter> = emptyList(),
    @SerialName("generatedAt") val generatedAt: String = "",
    @SerialName("updatedAt") val updatedAt: String = "",
)

/** `longform.get` 的响应：课题还没有规划时 [blueprint] 为 null（不是错误）。 */
@Serializable
data class LongformBlueprintResult(
    @SerialName("blueprint") val blueprint: LongformBlueprint? = null,
)

/** 进度卡里的“下一章”提示；没有待写章节时内核省略该字段。 */
@Serializable
data class LongformNextChapter(
    @SerialName("id") val id: String = "",
    @SerialName("title") val title: String = "",
    @SerialName("volumeId") val volumeId: String = "",
    @SerialName("status") val status: String = "",
    @SerialName("targetWords") val targetWords: Int = 0,
)

/**
 * `longform.progress` 的响应。
 *
 * [built] 为 false 时表示课题还没有蓝图，其余计数全为 0；[percent] 是计划完成度
 * （done 章节占比），不是成稿字数占比。内核已把 [percent] 归一到 0..100，
 * 界面层仍再夹取一次，避免旧内核或手写响应越界。
 */
@Serializable
data class LongformProgress(
    @SerialName("schema") val schema: String = "",
    @SerialName("built") val built: Boolean = false,
    @SerialName("chapters") val chapters: Int = 0,
    @SerialName("planned") val planned: Int = 0,
    @SerialName("drafting") val drafting: Int = 0,
    @SerialName("done") val done: Int = 0,
    @SerialName("words") val words: Int = 0,
    @SerialName("targetWords") val targetWords: Int = 0,
    @SerialName("percent") val percent: Int = 0,
    @SerialName("evidence") val evidence: LongformEvidence = LongformEvidence(),
    @SerialName("nextChapter") val nextChapter: LongformNextChapter? = null,
    @SerialName("updatedAt") val updatedAt: String = "",
)

/** 一条章节摘要（append-only）；[citations] 与 [words] 是写入时的计数快照。 */
@Serializable
data class LongformDigest(
    @SerialName("id") val id: String = "",
    @SerialName("projectId") val projectId: String = "",
    @SerialName("chapterId") val chapterId: String = "",
    @SerialName("summary") val summary: String = "",
    @SerialName("citations") val citations: Int = 0,
    @SerialName("words") val words: Int = 0,
    @SerialName("createdAt") val createdAt: String = "",
)

/** `longform.digests` 的响应：newest first。 */
@Serializable
data class LongformDigestsResult(
    @SerialName("digests") val digests: List<LongformDigest> = emptyList(),
)
