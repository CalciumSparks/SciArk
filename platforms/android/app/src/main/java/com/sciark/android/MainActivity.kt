package com.sciark.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.sciark.android.data.AiKeyStores
import com.sciark.android.data.CampusSessionStore
import com.sciark.android.data.LanAndroidStores
import com.sciark.android.ui.AppViewModel
import com.sciark.android.ui.SciArkApp
import com.sciark.android.ui.theme.SciArkTheme
import com.sciark.core.NativeCore
import java.io.File

class MainActivity : ComponentActivity() {
    /** M2.3.0：会话记录注入 ViewModel，确保进程重启后仍能读取本机状态（不含 Cookie/令牌）。 */
    private val viewModel: AppViewModel by viewModels {
        viewModelFactory {
            initializer {
                AppViewModel(
                    campusSessionStore = CampusSessionStore(applicationContext),
                    // M4.1：API Key 只写入 Android Keystore 加密的私有存储。
                    aiKeyStore = AiKeyStores.from(applicationContext),
                    // M4.3：配对 grant 密钥写入 Keystore；元数据只存 prefs（无 secret）。
                    lanStores = LanAndroidStores.from(applicationContext),
                    // 0.24：更新包暂存在应用私有 cacheDir，校验后才交给系统安装器。
                    updateCacheDir = applicationContext.cacheDir,
                )
            }
        }
    }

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

    /** M4.3：发现只在协作页前台运行；退到后台立刻停止 UDP 广播与监听。 */
    override fun onStart() {
        super.onStart()
        viewModel.onAppForeground()
    }

    override fun onStop() {
        viewModel.onAppBackground()
        super.onStop()
    }
}
