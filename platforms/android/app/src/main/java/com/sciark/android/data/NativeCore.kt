package com.sciark.android.data

/**
 * native-core-v1 的 Android 入口。
 *
 * `libsciark_core.so` 由 core/jni 提供（M0 阶段尚未并入本仓库的构建）。
 * 库不存在时 [isAvailable] 为 false，仓库层自动回退到 [DemoCore]，界面仍可运行。
 *
 * 期望的 JNI 符号（见 README 的 JNI 小节）：
 * `Java_com_sciark_android_data_NativeCore_invoke(JNIEnv*, jobject, jstring)`
 */
object NativeCore {
    private const val LIBRARY_NAME = "sciark_core"

    // 在 object 初始化时只尝试一次；失败不抛出，让 DemoCore 接管。
    private val loadResult: Result<Unit> = runCatching { System.loadLibrary(LIBRARY_NAME) }

    val isAvailable: Boolean
        get() = loadResult.isSuccess

    val loadError: String?
        get() = loadResult.exceptionOrNull()?.message

    external fun invoke(request: String): String
}
