package com.sciark.android.data

import java.time.Instant
import java.util.UUID
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerializationException
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

/**
 * 纯 Kotlin 的 native-core-v1 演示实现。
 *
 * - 数据只存在内存中：不读写 SQLite，不读写用户文件；
 * - 实现 phase 1 的六个方法，行为尽量与 Rust 内核一致；
 * - 仅用于 JNI 就绪前让完整 UI 可预览；界面上会明确标注 `DemoCore`。
 */
class DemoCore(
    seedDemoProjects: Boolean = true,
    private val now: () -> Long = System::currentTimeMillis,
) : SciArkCoreClient {

    private val lock = Any()
    private val projects = mutableListOf<ProjectSummary>()
    private val settings = Settings()

    init {
        if (seedDemoProjects) {
            projects += seedProjects()
        }
    }

    override fun invoke(request: String): String = synchronized(lock) {
        val parsed = try {
            CoreContract.json.decodeFromString(CoreRequest.serializer(), request)
        } catch (e: SerializationException) {
            return@synchronized errorResponse(
                id = "",
                code = "invalid_request",
                message = "请求不是合法的 native-core-v1 JSON：${e.message ?: "解析失败"}",
            )
        }

        val result: JsonElement = try {
            when (parsed.method) {
                "core.version" -> encode(
                    CoreVersion.serializer(),
                    CoreVersion(version = "0.1.0-demo", contract = 1),
                )

                "app.bootstrap" -> encode(
                    BootstrapResult.serializer(),
                    BootstrapResult(
                        projects = sortedProjects(),
                        settings = settings,
                        dataDir = "memory://sciark-demo",
                    ),
                )

                "projects.list" -> encode(CoreContract.projectListSerializer(), sortedProjects())

                "projects.open" -> encode(
                    ProjectSummary.serializer(),
                    openProject(requireId(parsed.params)),
                )

                "projects.create" -> encode(
                    ProjectSummary.serializer(),
                    createProject(parsed.params),
                )

                "settings.get" -> encode(Settings.serializer(), settings)

                // M2 文献检索、M2.1 文献库与 M3 草稿依赖共享内核的联网实现与 SQLite 存储。
                // DemoCore 绝不返回编造的检索结果、文献或草稿，只给出明确的“未接入”错误。
                "literature.sources", "literature.search", "papers.import", "papers.list" ->
                    throw CoreException(
                        code = "unsupported",
                        message = "DemoCore 预览内核不提供文献检索、导入与文献库读取；请安装包含 " +
                            "libsciark_jni.so 的原生构建",
                    )

                "drafts.list", "drafts.get", "drafts.save",
                "drafts.templates", "drafts.versions", "drafts.snapshot", "drafts.restore" ->
                    throw CoreException(
                        code = "unsupported",
                        message = "DemoCore 预览内核不提供草稿模板、历史与读写；请安装包含 " +
                            "libsciark_jni.so 的原生构建",
                    )

                // M2.2 PDF 必须来自真实内核的 attachments；DemoCore 不伪造文件或预览。
                "papers.importPdf", "papers.pdf" ->
                    throw CoreException(
                        code = "unsupported",
                        message = "DemoCore 预览内核不提供 PDF 导入与预览；请安装包含 " +
                            "libsciark_jni.so 的原生构建",
                    )

                // M2.3a RIS 的解析、去重与落库同样由共享内核完成；DemoCore 不解析也不伪造题录。
                "papers.importRis" ->
                    throw CoreException(
                        code = "unsupported",
                        message = "DemoCore 预览内核不提供 RIS 导入；请安装包含 " +
                            "libsciark_jni.so 的原生构建",
                    )

                "papers.bibtex" ->
                    throw CoreException(
                        code = "unsupported",
                        message = "DemoCore 预览内核不提供文献引用导出；请安装包含 " +
                            "libsciark_jni.so 的原生构建",
                    )

                // M3.1 排版状态也必须来自真实内核；DemoCore 不编造 available=true。
                "latex.status", "latex.compile" ->
                    throw CoreException(
                        code = "unsupported",
                        message = "DemoCore 预览内核不提供 LaTeX 排版；Android M3.1 仅编辑源码，" +
                            "排版预览请使用桌面端",
                    )

                // M3.3 标注与标注副本由原生内核落盘；DemoCore 不伪造几何或 PDF 文件。
                "papers.annotations", "papers.saveAnnotation",
                "papers.deleteAnnotation", "papers.annotatedPdf" ->
                    throw CoreException(
                        code = "unsupported",
                        message = "DemoCore 预览内核不提供 PDF 标注与标注导出；请安装包含 " +
                            "libsciark_jni.so 的原生构建",
                    )

                // M3.3 结构化引用节点同样由内核持久化；DemoCore 不编造 [P<n>] 编号。
                "drafts.citations", "drafts.saveCitation", "drafts.deleteCitation" ->
                    throw CoreException(
                        code = "unsupported",
                        message = "DemoCore 预览内核不提供结构化引用节点；请安装包含 " +
                            "libsciark_jni.so 的原生构建",
                    )

                else -> throw CoreException(
                    code = "unsupported_method",
                    message = "DemoCore 尚未实现方法 ${parsed.method}",
                )
            }
        } catch (e: CoreException) {
            return@synchronized errorResponse(parsed.id, e.code, e.message ?: "调用失败")
        } catch (t: Throwable) {
            return@synchronized errorResponse(
                parsed.id,
                "internal_error",
                t.message ?: "DemoCore 内部错误",
            )
        }

        CoreContract.json.encodeToString(
            CoreResponse.serializer(),
            CoreResponse(id = parsed.id, ok = true, result = result),
        )
    }

    private fun <T> encode(serializer: KSerializer<T>, value: T): JsonElement =
        CoreContract.json.encodeToJsonElement(serializer, value)

    private fun sortedProjects(): List<ProjectSummary> =
        projects.sortedByDescending { it.updatedAt }

    private fun requireId(params: JsonObject): String {
        val id = (params["id"] as? JsonPrimitive)?.contentOrNull?.trim().orEmpty()
        if (id.isEmpty()) {
            throw CoreException("invalid_params", "projects.open 需要非空的 id 参数")
        }
        return id
    }

    private fun openProject(id: String): ProjectSummary =
        projects.firstOrNull { it.id == id }
            ?: throw CoreException("not_found", "没有找到 id 为 $id 的项目")

    private fun createProject(params: JsonObject): ProjectSummary {
        fun text(key: String): String =
            (params[key] as? JsonPrimitive)?.contentOrNull?.trim().orEmpty()

        val title = text("title")
        val field = text("field")
        val question = text("question")
        if (title.isEmpty()) throw CoreException("invalid_params", "title 不能为空")
        if (field.isEmpty()) throw CoreException("invalid_params", "field 不能为空")
        if (question.isEmpty()) throw CoreException("invalid_params", "question 不能为空")

        val project = ProjectSummary(
            id = UUID.randomUUID().toString(),
            title = title,
            field = field,
            question = question,
            summary = text("summary"),
            researchType = text("researchType").ifEmpty { "empirical" },
            stage = text("stage").ifEmpty { "question" },
            filePath = null,
            updatedAt = Instant.ofEpochMilli(now()).toString(),
        )
        projects += project
        return project
    }

    private fun errorResponse(id: String, code: String, message: String): String =
        CoreContract.json.encodeToString(
            CoreResponse.serializer(),
            CoreResponse(
                id = id,
                ok = false,
                error = CoreError(code = code, message = message),
            ),
        )

    /**
     * 三条明确标注为演示的项目，用于展示启动页。它们不是用户数据，
     * 每次冷启动都会重新生成，不会落盘。
     */
    private fun seedProjects(): List<ProjectSummary> {
        val base = now()
        fun updated(daysAgo: Long): String =
            Instant.ofEpochMilli(base - daysAgo * 86_400_000L).toString()

        return listOf(
            ProjectSummary(
                id = "demo-urban-heat",
                title = "城市热岛与通风廊道",
                field = "建筑与城市规划",
                question = "高密度城区的通风廊道应如何布局，才能在不牺牲步行舒适度的前提下缓解夏季热岛？",
                summary = "以三个气候区的街区样本，比较通风廊道形态与地表温度的关系。",
                researchType = "empirical",
                stage = "literature",
                filePath = null,
                updatedAt = updated(0),
            ),
            ProjectSummary(
                id = "demo-paper-acid",
                title = "古籍纸张的酸化与修复决策",
                field = "文物保护",
                question = "不同酸化程度的纸张，在脱酸处理后的机械强度会如何变化？",
                summary = "整理近二十年的脱酸处理实验数据，建立修复优先级的判断表。",
                researchType = "review",
                stage = "design",
                filePath = null,
                updatedAt = updated(1),
            ),
            ProjectSummary(
                id = "demo-tone-merge",
                title = "方言接触中的声调合并",
                field = "语言学",
                question = "普通话的高强度接触，是否加速了吴语声调系统的合并？",
                summary = "以两个吴语方言点为样本，追踪三代发音人的声调产出。",
                researchType = "case",
                stage = "data",
                filePath = null,
                updatedAt = updated(2),
            ),
        )
    }
}
