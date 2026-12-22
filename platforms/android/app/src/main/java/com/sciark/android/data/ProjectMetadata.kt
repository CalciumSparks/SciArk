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

/**
 * 0.24 项目文件夹规则：与内核 `validate_workspace_dir` 对齐（纯 Kotlin，便于单元测试）。
 *
 * 留空表示由内核使用默认目录 `<数据目录>/projects/<项目ID>`；非空必须是绝对路径
 * （以 `/`、盘符 `C:\` / `C:/` 或 UNC `\\` 开头），不超过 1000 字符且不含控制字符。
 */
object ProjectWorkspaceRules {
    const val MAX_DIR_CHARS: Int = 1000
    const val INVALID_MESSAGE: String = "项目文件夹必须是绝对路径（以 / 或盘符开头）"
    const val INVALID_DESK_MESSAGE: String = "项目文件夹必须是绝对路径（留空恢复默认目录）"

    fun isAbsolute(raw: String): Boolean {
        val value = raw.trim()
        if (value.isEmpty()) return false
        if (value.startsWith("/") || value.startsWith("\\\\")) return true
        if (value.length < 3 || value[1] != ':') return false
        val drive = value[0]
        val isDriveLetter = drive in 'A'..'Z' || drive in 'a'..'z'
        return isDriveLetter && (value[2] == '/' || value[2] == '\\')
    }

    /** 返回中文错误；留空返回 null（允许使用默认目录）。 */
    fun validate(raw: String, invalidMessage: String = INVALID_MESSAGE): String? {
        val value = raw.trim()
        if (value.isEmpty()) return null
        if (value.length > MAX_DIR_CHARS) return "项目文件夹不能超过 $MAX_DIR_CHARS 个字符"
        if (value.any { it.isControlChar() }) return "项目文件夹不能包含控制字符"
        if (!isAbsolute(value)) return invalidMessage
        return null
    }

    /** 默认目录标签：数据目录为空时用占位符而不是拼出错误路径。 */
    fun defaultDirLabel(dataDir: String, projectId: String): String {
        val root = dataDir.trim().trimEnd('/', '\\')
        return if (root.isEmpty()) {
            "<数据目录>/projects/$projectId"
        } else {
            "$root/projects/$projectId"
        }
    }

    /** 当前生效的项目文件夹：优先内核返回的 workspaceDir，否则推导默认目录。 */
    fun resolvedLabel(project: ProjectSummary, dataDir: String = ""): String {
        val explicit = project.workspaceDir?.trim()?.takeIf { it.isNotEmpty() }
        return explicit ?: defaultDirLabel(dataDir, project.id)
    }

    /** 保存后内核可能返回 null（旧版本内核），此时沿用输入或默认目录。 */
    fun resolvedLabel(workspaceDir: String?, projectId: String, dataDir: String): String {
        val explicit = workspaceDir?.trim()?.takeIf { it.isNotEmpty() }
        return explicit ?: defaultDirLabel(dataDir, projectId)
    }

    private fun Char.isControlChar(): Boolean =
        Character.getType(this.code) == Character.CONTROL.toInt()
}
