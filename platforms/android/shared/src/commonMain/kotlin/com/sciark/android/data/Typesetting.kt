package com.sciark.android.data

/**
 * M3.1 排版能力状态：只描述内核 `latex.status` 返回的事实。
 *
 * 本版本 Android 端没有 `latex.compile` / PDF 预览实现，因此即使内核报告
 * `available=true`，界面也保持“桌面端排版”的禁用状态，绝不伪造 PDF。
 */
data class TypesetUiState(
    val loaded: Boolean = false,
    val loading: Boolean = false,
    val available: Boolean = false,
    val engine: String? = null,
    val binary: String? = null,
    val cacheDir: String? = null,
    val reason: String? = null,
    val error: String? = null,
)

object Typesetting {
    const val TITLE: String = "桌面端排版"

    /** 与协议文档一致的 Android 端说明。 */
    const val ANDROID_NOTE: String =
        "Android M3.1 不内置 Tectonic，不提供 PDF 编译或预览；LaTeX 源码仍可编辑、保存，排版请在桌面端进行。"

    /** 内核未给出 reason 时的兜底文案；不把“不可用”误报成“可用”。 */
    const val DEFAULT_DESKTOP_REASON: String = "typesetting is desktop-only in M3.1"

    fun loading(): TypesetUiState = TypesetUiState(loading = true)

    fun fromStatus(status: LatexStatus): TypesetUiState = TypesetUiState(
        loaded = true,
        loading = false,
        available = status.available,
        engine = status.engine.trim().ifEmpty { null },
        binary = status.binary?.trim()?.ifEmpty { null },
        cacheDir = status.cacheDir.trim().ifEmpty { null },
        reason = status.reason?.trim()?.ifEmpty { null },
    )

    /** `latex.status` 调用失败（旧内核 unknown_method、DemoCore unsupported 等）。 */
    fun failure(message: String): TypesetUiState = TypesetUiState(
        loaded = true,
        loading = false,
        error = message.trim().ifEmpty { "无法读取排版状态" },
    )

    fun isPending(state: TypesetUiState): Boolean = state.loading

    fun badge(state: TypesetUiState): String = when {
        state.loading -> "检查中…"
        !state.loaded -> "尚未检查"
        state.error != null -> "状态未知"
        state.available -> "内核报告可用"
        else -> "桌面端专属"
    }

    fun headline(state: TypesetUiState): String = when {
        state.loading -> "正在检查排版引擎…"
        !state.loaded -> "尚未检查排版引擎"
        state.error != null -> "无法读取排版状态"
        state.available -> "内核报告排版引擎可用"
        else -> "Android 端不提供排版"
    }

    fun detail(state: TypesetUiState): String = when {
        state.loading -> "正在调用 latex.status…"
        !state.loaded -> "尚未调用 latex.status；点击「检查排版状态」读取内核能力。"
        state.error != null ->
            "latex.status 调用失败：${state.error}。$ANDROID_NOTE"

        state.available -> {
            val engine = state.engine ?: "Tectonic"
            val binary = state.binary ?: "路径未知"
            "内核报告 $engine 可用（$binary）；Android 客户端 M3.1 仍不提供 PDF 预览，请使用桌面端。"
        }

        else -> "${state.reason ?: DEFAULT_DESKTOP_REASON}。$ANDROID_NOTE"
    }

    /**
     * 操作按钮始终禁用：Android M3.1 没有 `latex.compile` 与 PDF 渲染实现。
     * 这个函数存在的意义是让测试明确锁定“不可伪造预览”的产品约束。
     */
    @Suppress("UNUSED_PARAMETER")
    fun canCompile(state: TypesetUiState): Boolean = false

    fun actionLabel(state: TypesetUiState): String =
        if (state.loading) "正在检查排版引擎…" else "编译并预览 PDF（桌面端可用）"

    /** 是否应显示“重试”入口：失败、旧内核或尚未检查时都允许重新读取。 */
    fun canRetry(state: TypesetUiState): Boolean = !state.loading
}
