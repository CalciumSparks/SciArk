package com.sciark.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import com.sciark.android.ui.AppViewModel
import com.sciark.android.ui.SciArkApp
import com.sciark.android.ui.theme.SciArkTheme
import com.sciark.core.NativeCore
import java.io.File

class MainActivity : ComponentActivity() {
    private val viewModel: AppViewModel by viewModels()

    /**
     * 共享内核需要应用私有目录：先由 libsciark_env.so 写入 SCIARK_DATA_DIR，
     * 再加载 libsciark_jni.so，内核即可在 files/core 下创建 SQLite 数据库。
     * 任一原生库缺失时 NativeCore 报告不可用，界面自动退回明确标注的 DemoCore。
     */
    private val coreDataDir: String by lazy {
        File(filesDir, "core").apply { mkdirs() }.absolutePath
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        NativeCore.prepare(coreDataDir)
        enableEdgeToEdge()
        setContent {
            SciArkTheme {
                SciArkApp(viewModel)
            }
        }
    }
}
