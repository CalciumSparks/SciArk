package com.sciark.android.data

import java.util.UUID
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.JsonObject

/**
 * UI 唯一的数据入口：构造 native-core-v1 请求、解析信封、把错误翻译成 [CoreException]。
 * Compose 层不接触 JSON，后续切换到 JNI 时界面不需要修改。
 */
class ProjectRepository(
    private val core: SciArkCoreClient = DefaultCore.client,
    private val newRequestId: () -> String = { UUID.randomUUID().toString() },
) {
    val coreLabel: String
        get() = when (core) {
            is DemoCore -> "DemoCore"
            is NativeCoreClient -> "NativeCore"
            else -> "自定义内核"
        }

    fun bootstrap(): BootstrapResult = call(
        method = "app.bootstrap",
        serializer = BootstrapResult.serializer(),
    )

    fun listProjects(): List<ProjectSummary> = call(
        method = "projects.list",
        serializer = CoreContract.projectListSerializer(),
    )

    fun openProject(id: String): ProjectSummary = call(
        method = "projects.open",
        params = CoreContract.projectIdParams(id),
        serializer = ProjectSummary.serializer(),
    )

    fun createProject(draft: NewProjectDraft): ProjectSummary = call(
        method = "projects.create",
        params = CoreContract.createParams(draft),
        serializer = ProjectSummary.serializer(),
    )

    fun getSettings(): Settings = call(
        method = "settings.get",
        serializer = Settings.serializer(),
    )

    private fun <T> call(
        method: String,
        params: JsonObject = JsonObject(emptyMap()),
        serializer: KSerializer<T>,
    ): T {
        val request = CoreContract.encodeRequest(newRequestId(), method, params)
        val raw = try {
            core.invoke(request)
        } catch (t: Throwable) {
            throw CoreException(
                code = "transport_error",
                message = "无法调用共享内核：${t.message ?: t::class.java.simpleName}",
            )
        }
        return CoreContract.requireResult(CoreContract.parseResponse(raw), serializer)
    }
}
