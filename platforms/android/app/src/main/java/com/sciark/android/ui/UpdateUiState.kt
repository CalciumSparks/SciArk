package com.sciark.android.ui

import com.sciark.android.data.UpdateCheckResult

/**
 * M5.1 / 0.24 更新界面状态。
 *
 * [storedUrl] / [githubRepo] 是内核返回的已保存设置；[draft] / [githubRepoDraft] 是输入框里
 * 的编辑副本，未保存前不回写已保存值。检查结果只来自内核，客户端不推断版本号。
 * 下载与校验的状态由客户端维护，只有校验通过的 APK 才会记录在 [downloadedPath]。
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
    /** 已保存的 GitHub `owner/repo`（空串表示未配置）。 */
    val githubRepo: String = "",
    /** 仓库输入框的编辑副本。 */
    val githubRepoDraft: String = "",
    val autoCheck: Boolean = true,
    val autoUpdate: Boolean = true,
    /** 输入框内容与已保存设置不同。 */
    val settingsDirty: Boolean = false,
    val savingSettings: Boolean = false,
    val settingsError: String? = null,
    val downloading: Boolean = false,
    val downloadedBytes: Long = 0L,
    val downloadTotalBytes: Long = 0L,
    val downloadedVersion: String = "",
    val downloadedPath: String? = null,
    val downloadError: String? = null,
    val installError: String? = null,
    val installNotice: String? = null,
    /** 启动时自动检查只执行一次。 */
    val autoChecked: Boolean = false,
    /** 当前结果来自自动检查（界面用弱提示而非错误横幅）。 */
    val lastCheckAutomatic: Boolean = false,
    /** 自动检查未完成时的弱提示（不打断用户，也不伪造结果）。 */
    val autoCheckNote: String? = null,
)
