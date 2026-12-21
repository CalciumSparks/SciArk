package com.sciark.android.ui

import com.sciark.android.data.AiSettings
import com.sciark.android.data.AiSettingsEditor
import com.sciark.android.data.AiUsage

/**
 * M4.1 AI 设置界面状态。
 *
 * 只保存「非敏感」设置的编辑副本；API Key 永远不进入这里，界面只知道是否已配置。
 */
data class AiUiState(
    val loading: Boolean = true,
    val saving: Boolean = false,
    val loadError: String? = null,
    val settings: AiSettings = AiSettings(),
    val editor: AiSettingsEditor = AiSettingsEditor.from(AiSettings()),
    val saveError: String? = null,
    val saveNotice: String? = null,
    val keyDraft: String = "",
    val hasKey: Boolean = false,
    val keySaving: Boolean = false,
    val keyError: String? = null,
    val keyNotice: String? = null,
    val tokenDanceVerifier: String? = null,
    val tokenDanceCodeDraft: String = "",
    val tokenDanceBusy: Boolean = false,
    val testing: Boolean = false,
    val test: AiTestUiResult? = null,
    val testError: String? = null,
)

/** 一次成功的连接测试；[reply] 已截断，只用于界面展示。 */
data class AiTestUiResult(
    val elapsedMs: Long,
    val model: String,
    val reply: String,
    val usage: AiUsage,
)
