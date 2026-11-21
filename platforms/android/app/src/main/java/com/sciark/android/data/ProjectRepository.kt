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

    /** M2：可用数据源目录（crossref / openalex 等，含不可用原因）。 */
    fun literatureSources(): LiteratureSourcesResult = call(
        method = "literature.sources",
        serializer = LiteratureSourcesResult.serializer(),
    )

    /** M2：跨源检索。sources 为空时由内核使用默认数据源。 */
    fun searchLiterature(
        query: String,
        sources: List<String>,
        limit: Int,
    ): LiteratureSearchResult = call(
        method = "literature.search",
        params = CoreContract.literatureSearchParams(query, sources, limit),
        serializer = LiteratureSearchResult.serializer(),
    )

    /** M2：把选中的规范化记录写入当前项目（由内核负责去重与 SQLite 落库）。 */
    fun importPapers(
        projectId: String,
        records: List<PaperRecord>,
    ): ImportResult = call(
        method = "papers.import",
        params = CoreContract.importPapersParams(projectId, records),
        serializer = ImportResult.serializer(),
    )

    /** M2.1：读取课题内已存文献（`papers.list`），total 为课题总篇数。 */
    fun listPapers(
        projectId: String,
        limit: Int = CoreContract.DEFAULT_PAPERS_LIMIT,
        offset: Int = 0,
    ): StoredPapersResult = call(
        method = "papers.list",
        params = CoreContract.papersListParams(projectId, limit, offset),
        serializer = StoredPapersResult.serializer(),
    )

    /** M3：课题草稿列表（`drafts.list`），由内核按 updatedAt 倒序返回。 */
    fun listDrafts(projectId: String): DraftListResult = call(
        method = "drafts.list",
        params = CoreContract.draftsListParams(projectId),
        serializer = DraftListResult.serializer(),
    )

    /** M3：读取草稿（`drafts.get`）；draftId 为空时由内核返回最新草稿。 */
    fun getDraft(projectId: String, draftId: String? = null): DraftDocument = call(
        method = "drafts.get",
        params = CoreContract.draftGetParams(projectId, draftId),
        serializer = DraftDocument.serializer(),
    )

    /** M3：新建或更新草稿（`drafts.save`），返回内核重算字数与时间戳后的完整草稿。 */
    fun saveDraft(projectId: String, draft: DraftSaveRequest): DraftDocument = call(
        method = "drafts.save",
        params = CoreContract.draftSaveParams(projectId, draft),
        serializer = DraftDocument.serializer(),
    )

    /**
     * M3.1 排版能力探测；Android 内核固定报告桌面端专属。
     * 旧版内核没有该方法时仓库会抛出 unknown_method，由 UI 如实显示“状态未知”。
     */
    fun latexStatus(): LatexStatus = call(
        method = "latex.status",
        serializer = LatexStatus.serializer(),
    )

    private fun <T> call(
        method: String,
        params: JsonObject = JsonObject(emptyMap()),
        serializer: KSerializer<T>,
    ): T {
        val request = CoreContract.encodeRequest(newRequestId(), method, params)
        val raw = try {
            core.invoke(request)
        } catch (e: CoreException) {
            // 内核实现（例如 DemoCore 的 unsupported）可以直接抛带 code 的错误，保留原语义。
            throw e
        } catch (t: Throwable) {
            throw CoreException(
                code = "transport_error",
                message = "无法调用共享内核：${t.message ?: t::class.java.simpleName}",
            )
        }
        return CoreContract.requireResult(CoreContract.parseResponse(raw), serializer)
    }
}
