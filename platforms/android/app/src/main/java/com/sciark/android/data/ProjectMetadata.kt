package com.sciark.android.data

/** 研究类型 / 阶段选项，取值与 native-core-v1 一致；未知值保留原文而不是崩溃。 */
data class ProjectOption(
    val value: String,
    val label: String,
    val hint: String,
)

object ProjectMetadata {
    val researchTypes: List<ProjectOption> = listOf(
        ProjectOption("empirical", "实证研究", "一手数据与可复现的分析"),
        ProjectOption("review", "文献综述", "系统梳理与评价既有研究"),
        ProjectOption("theoretical", "理论研究", "概念、模型与论证推演"),
        ProjectOption("secondary", "二次分析", "复用公开数据、档案或统计"),
        ProjectOption("case", "案例研究", "对单一或少数案例深描"),
    )

    val stages: List<ProjectOption> = listOf(
        ProjectOption("question", "问题形成", "界定研究问题与边界"),
        ProjectOption("literature", "文献综述", "建立文献地图与缺口"),
        ProjectOption("design", "研究设计", "方法、样本与预注册"),
        ProjectOption("data", "数据收集", "采集、清洗与登记"),
        ProjectOption("writing", "写作", "结构、草稿与投稿"),
        ProjectOption("done", "已完成", "归档与复现材料"),
    )

    fun researchTypeLabel(value: String): String =
        researchTypes.firstOrNull { it.value == value }?.label ?: value.ifBlank { "未设定" }

    fun stageLabel(value: String): String =
        stages.firstOrNull { it.value == value }?.label ?: value.ifBlank { "未设定" }

    fun stageIndex(value: String): Int = stages.indexOfFirst { it.value == value }
}
