package com.sciark.android.ui

import com.sciark.android.data.UpdateCheckResult

/**
 * M5.1 更新检查界面状态。
 *
 * [storedUrl] 是内核返回的已保存地址；[draft] 是输入框里的编辑副本，未保存前
 * 不回写 [storedUrl]。检查结果只来自内核，客户端不推断版本号。
 */
data class UpdateUiState(
    val loading: Boolean = true,
    val storedUrl: String = "",
    val draft: String = "",
    val loadError: String? = null,
    /** 内核缺少 app.updateSettings 等 RPC（打包 JNI 仍是 0.14.0）。 */
    val missingCore: Boolean = false,
    val saving: Boolean = false,
    val saveError: String? = null,
    val saveNotice: String? = null,
    val checking: Boolean = false,
    val result: UpdateCheckResult? = null,
    val checkError: String? = null,
)
