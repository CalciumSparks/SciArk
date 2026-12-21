package com.sciark.android.ui.workspace

/** 工作区模块定义。M1 只提供导航壳，真实能力随共享内核逐项接入。 */
data class WorkModule(
    val id: String,
    val code: String,
    val title: String,
    val shortTitle: String,
    val description: String,
    val status: ModuleStatus,
)

enum class ModuleStatus(val label: String) {
    ACTIVE("M1 可用"),
    M2_ACTIVE("M2 可用"),
    M3_ACTIVE("M3 可用"),
    M4_ACTIVE("M4 可用"),
    M6_ACTIVE("M6 可用"),
    M7_ACTIVE("M7 可用"),
    M8_ACTIVE("M8 可用"),
    M9_ACTIVE("M9 可用"),
    M10_ACTIVE("M10 可用"),
    M11_ACTIVE("M11 可用"),
    PLANNED("规划中"),
    SETTINGS("本地设置"),
}

object WorkModules {
    val overview = WorkModule(
        id = "overview",
        code = "00",
        title = "项目概览",
        shortTitle = "概览",
        description = "研究问题、阶段进度与项目档案",
        status = ModuleStatus.ACTIVE,
    )

    val literature = WorkModule(
        id = "literature",
        code = "M2",
        title = "文献雷达",
        shortTitle = "文献",
        description = "跨源检索文献并收入当前课题",
        status = ModuleStatus.M2_ACTIVE,
    )

    val writing = WorkModule(
        id = "writing",
        code = "M3",
        title = "写作舱",
        shortTitle = "写作",
        description = "草稿模板、自动保存、历史版本、引用插入与 LaTeX 源码编辑；排版预览仅桌面端",
        status = ModuleStatus.M3_ACTIVE,
    )

    val compute = WorkModule(
        id = "compute",
        code = "M4",
        title = "计算任务",
        shortTitle = "计算任务",
        description = "桌面端运行的分析脚本及其运行记录；Android 只读展示同步过来的任务与日志尾部",
        status = ModuleStatus.M4_ACTIVE,
    )

    val assistant = WorkModule(
        id = "assistant",
        code = "AI",
        title = "研究助理",
        shortTitle = "助理",
        description = "基于项目语境的问答与草稿协作",
        status = ModuleStatus.PLANNED,
    )

    val collaboration = WorkModule(
        id = "collaboration",
        code = "CO",
        title = "协作与审阅",
        shortTitle = "协作",
        description = "局域网发现、凭加入码换取只读授权并查看项目摘要；托管与转让仅在桌面端",
        status = ModuleStatus.M4_ACTIVE,
    )

    val trace = WorkModule(
        id = "trace",
        code = "M6",
        title = "连接器与轨迹",
        shortTitle = "连接器",
        description = "内核内置的外部工具连接器目录，以及本课题的运行与连接器事件时间线；只读，不发起外部调用",
        status = ModuleStatus.M6_ACTIVE,
    )

    val fullText = WorkModule(
        id = "fullText",
        code = "M7",
        title = "全文获取",
        shortTitle = "全文",
        description = "内核登记的全文来源能力矩阵与本课题已有抓取记录；只读，抓取、校验与归档在桌面端完成",
        status = ModuleStatus.M7_ACTIVE,
    )

    val analysis = WorkModule(
        id = "analysis",
        code = "M8",
        title = "结构化分析",
        shortTitle = "分析",
        description = "AN-1 结构化论文分析与主题覆盖：设计、方向、证据、可复现性和覆盖缺口；只读，规则运行与保存由桌面端完成",
        status = ModuleStatus.M8_ACTIVE,
    )

    val editor = WorkModule(
        id = "editor",
        code = "M9",
        title = "写作诊断",
        shortTitle = "诊断",
        description = "ED-1 写作诊断与建议：章节段落的长句、限定词堆叠、套语与三段式诊断，pending 改写建议的前后对照与人机共改溯源；只读，建议生成与裁决由桌面端完成",
        status = ModuleStatus.M9_ACTIVE,
    )

    val settings = WorkModule(
        id = "settings",
        code = "M1",
        title = "设置",
        shortTitle = "设置",
        description = "内核来源、外观与本地数据",
        status = ModuleStatus.SETTINGS,
    )

    val vcs = WorkModule(
        id = "vcs",
        code = "M10",
        title = "版本历史",
        shortTitle = "版本",
        description = "GV-1 课题本地 Git 版本库：仓库状态、提交记录与 init/commit/restore 事件；只读，提交与恢复在桌面端完成",
        status = ModuleStatus.M10_ACTIVE,
    )

    val longform = WorkModule(
        id = "longform",
        code = "M11",
        title = "长文规划",
        shortTitle = "规划",
        description = "LG-1 长文蓝图、章节引用合同与计划进度：卷、章节、字数目标、证据预算与章节摘要；只读，规划生成与写作在桌面端完成",
        status = ModuleStatus.M11_ACTIVE,
    )

    val all: List<WorkModule> = listOf(
        overview,
        literature,
        writing,
        compute,
        assistant,
        collaboration,
        trace,
        fullText,
        analysis,
        editor,
        vcs,
        // 0.22: longform left the Android navigation; generation and planning are Windows-only.
        settings,
    )

    fun find(id: String): WorkModule = all.firstOrNull { it.id == id } ?: overview
}
