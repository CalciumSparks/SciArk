package com.sciark.android.data

import com.sciark.core.NativeCore

/** 与 native-core-v1 内核交互的最小接口：一次 JSON 请求 → 一次 JSON 响应。 */
interface SciArkCoreClient {
    fun invoke(request: String): String
}

/** JNI 实现；只有 libsciark_jni.so 已加载时才允许实例化。 */
class NativeCoreClient : SciArkCoreClient {
    init {
        check(NativeCore.isAvailable) {
            "libsciark_jni.so 尚未加载，不能使用 NativeCoreClient"
        }
    }

    override fun invoke(request: String): String {
        // 防御：prepare() 可能尚未执行过，确保 JVM 在解析 native 方法前已加载动态库。
        check(NativeCore.load()) {
            "libsciark_jni.so 尚未加载，不能调用共享内核"
        }
        return NativeCore.invoke(request)
    }
}

/**
 * 默认内核选择：JNI 可用时走共享 Rust 内核，否则使用纯 Kotlin 的内存 DemoCore。
 * UI 上会显示实际来源，避免让演示数据看起来像真实项目库。
 */
object DefaultCore {
    val client: SciArkCoreClient by lazy {
        if (NativeCore.isAvailable) NativeCoreClient() else DemoCore()
    }
}
