package com.sciark.core

/**
 * native-core-v1 的 Android JNI 入口。
 *
 * 与共享内核仓库中的 `core/sciark-jni` 对应：
 * - 包名必须是 `com.sciark.core`（Rust 导出的符号为
 *   `Java_com_sciark_core_NativeCore_invoke`）；
 * - 动态库名是 `libsciark_jni.so`，由 `app/src/main/jniLibs/<abi>/` 提供；
 * - `libsciark_env.so` 是一个极小的 NDK 辅助库，只负责在加载内核前把
 *   `SCIARK_DATA_DIR` 指向应用私有目录。Rust 内核按环境变量解析数据目录，
 *   而 Android 进程默认的 HOME/temp 路径不可写，因此这一步不能省略。
 *
 * 任何一步失败都不会抛出到界面：仓库层检测到 [isAvailable] 为 false 时
 * 自动回退到纯 Kotlin 的 DemoCore，并在 UI 上明确标注内核来源。
 */
object NativeCore {
    private const val CORE_LIBRARY = "sciark_jni"
    private const val ENV_LIBRARY = "sciark_env"

    @Volatile
    private var loadResult: Result<Unit>? = null

    @Volatile
    private var envInstalled = false

    /**
     * 在第一次调用内核之前执行：
     * 1. 加载 `libsciark_env.so` 并把应用私有数据目录写入 `SCIARK_DATA_DIR`；
     * 2. 加载 `libsciark_jni.so`。
     *
     * @param dataDir 建议使用 `context.filesDir/core`，目录需事先创建。
     */
    fun prepare(dataDir: String) {
        if (!envInstalled) {
            envInstalled = runCatching {
                System.loadLibrary(ENV_LIBRARY)
                setDataDir(dataDir)
            }.isSuccess
        }
        load()
    }

    /** 幂等加载；返回内核 JNI 是否可用。 */
    fun load(): Boolean {
        loadResult?.let { return it.isSuccess }
        return synchronized(this) {
            val current = loadResult
            if (current != null) {
                current.isSuccess
            } else {
                runCatching { System.loadLibrary(CORE_LIBRARY) }
                    .also { loadResult = it }
                    .isSuccess
            }
        }
    }

    val isAvailable: Boolean
        get() = load()

    val loadError: String?
        get() {
            load()
            return loadResult?.exceptionOrNull()?.message
        }

    /** 同步调用共享内核：native-core-v1 JSON 请求 → JSON 响应。 */
    external fun invoke(request: String): String

    /** 由 `libsciark_env.so` 实现：`setenv("SCIARK_DATA_DIR", path, 1)`。 */
    private external fun setDataDir(path: String)
}
