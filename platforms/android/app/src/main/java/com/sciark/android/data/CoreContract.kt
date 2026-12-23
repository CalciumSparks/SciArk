package com.sciark.android.data

import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put

/**
 * native-core-v1 JSON 信封。
 * 字段与 protocol/native-core-v1.md 一一对应；新增字段解析时会忽略。
 */
@Serializable
data class CoreRequest(
    val id: String,
    val method: String,
    val params: JsonObject = JsonObject(emptyMap()),
)

@Serializable
data class CoreError(
    val code: String,
    val message: String,
    /** 目前只有 storage_error 携带：dataDir / dbPath / storage.kind / projects。 */
    val data: JsonObject? = null,
)

@Serializable
data class CoreResponse(
    val id: String? = null,
    val ok: Boolean,
    val result: JsonElement? = null,
    val error: CoreError? = null,
)

@Serializable
data class ProjectSummary(
    val id: String,
    val title: String,
    val field: String = "",
    val question: String = "",
    val summary: String = "",
    val researchType: String = "empirical",
    val stage: String = "question",
    val filePath: String? = null,
    /** 0.24：由内核解析的项目文件夹（导出/附件/任务产物）；旧内核缺省为 null。 */
    val workspaceDir: String? = null,
    val updatedAt: String = "",
)

@Serializable
data class Settings(
    val theme: String = "voyage",
    val locale: String = "zh-CN",
    val onboarded: Boolean = true,
)

@Serializable
data class BootstrapResult(
    val projects: List<ProjectSummary> = emptyList(),
    val settings: Settings = Settings(),
    val dataDir: String = "",
)

@Serializable
data class CoreVersion(
    val version: String = "",
    val contract: Int = 1,
)

@Serializable
data class CreateProjectParams(
    val title: String,
    val field: String,
    val question: String,
    val summary: String = "",
    val researchType: String,
    val stage: String,
    /** 0.24：可选绝对目录；为空时省略，由内核使用 `<数据目录>/projects/<项目ID>`。 */
    val workspaceDir: String? = null,
)

/**
 * 文献雷达（native-core-v1 M2）的数据模型。
 * 字段与 core/sciark-core/src/literature.rs、papers.rs 的 serde 输出一致。
 */
@Serializable
data class LiteratureSource(
    val id: String,
    val name: String,
    val enabled: Boolean = false,
    val campus: Boolean = false,
    val reason: String? = null,
)

@Serializable
data class LiteratureSourcesResult(
    val sources: List<LiteratureSource> = emptyList(),
)

/** M2.3 校园源目录；只提供入口 URL，不在客户端保存任何登录态。 */
@Serializable
data class CampusSource(
    val id: String,
    val label: String,
    val group: String = "",
    val searchUrl: String = "",
    val manual: Boolean = false,
)

@Serializable
data class CampusSourcesResult(
    val sources: List<CampusSource> = emptyList(),
)

/** 一条规范化文献记录；`abstract` 是 Java 关键字，用 SerialName 映射。 */
@Serializable
data class PaperRecord(
    val title: String,
    val authors: List<String> = emptyList(),
    val year: Long? = null,
    val venue: String = "",
    val doi: String? = null,
    @SerialName("abstract") val abstractText: String = "",
    val url: String? = null,
    val source: String = "",
)

@Serializable
data class SourceReport(
    val source: String,
    /** ok | empty | error */
    val status: String = "ok",
    val count: Int = 0,
    val ms: Long = 0,
    val message: String? = null,
    /** 0.23：来源是否被限流（仍可返回部分结果）。 */
    val rateLimited: Boolean = false,
    /** 0.23：来源或内核给出的中文修复提示。 */
    val suggestion: String? = null,
)

/** 0.23 `literature.search` 的来源贡献：单次检索中每个来源原始/唯一/合并条数。 */
@Serializable
data class LiteratureSourceContribution(
    val source: String = "",
    val beforeDedupe: Int = 0,
    val unique: Int = 0,
    val merged: Int = 0,
)

@Serializable
data class LiteratureSearchResult(
    val query: String = "",
    val results: List<PaperRecord> = emptyList(),
    val reports: List<SourceReport> = emptyList(),
    val totalBeforeDedupe: Int = 0,
    val duplicatesRemoved: Int = 0,
    val contributions: List<LiteratureSourceContribution> = emptyList(),
    val totalUnique: Int = 0,
)

@Serializable
data class LiteratureSearchParams(
    val query: String,
    val sources: List<String> = emptyList(),
    val limit: Int = 10,
)

@Serializable
data class ImportPapersParams(
    val projectId: String,
    val records: List<PaperRecord>,
)

@Serializable
data class ImportResult(
    val imported: Int = 0,
    val duplicates: Int = 0,
)

/**
 * M2.2 `papers.importPdf` 参数：源文件必须是本机可读的 `.pdf`。
 * `sourcePath` 由 Android 端先经 SAF 复制到应用缓存，再交给内核复制到 attachments。
 * 可选题录字段用于 PDF 内没有元数据时的补全；为空时序列化会省略。
 */
@Serializable
data class ImportPdfParams(
    val projectId: String,
    val sourcePath: String,
    val title: String? = null,
    val authors: List<String>? = null,
    val year: Long? = null,
    val doi: String? = null,
)

/** `papers.importPdf` 的响应；`duplicate=true` 表示已把 PDF 附着到既有文献。 */
@Serializable
data class ImportPdfResult(
    val paperId: String = "",
    val title: String = "",
    val hasPdf: Boolean = false,
    val pdfSize: Long? = null,
    val duplicate: Boolean = false,
)

/**
 * M2.3a `papers.importRis` 参数：RIS 文本由 Android 端从 SAF 读入后直接提交。
 * `source` / `tags` 标记校园数据库来源；内核负责解析、去重与 SQLite 落库。
 */
@Serializable
data class ImportRisParams(
    val projectId: String,
    val ris: String,
    val source: String = "campus",
    val tags: List<String> = emptyList(),
)

/**
 * `papers.importRis` 的响应。
 *
 * 与 `papers.import` 一致：`imported` 是本次新增条数，`duplicates` 是被跳过的
 * 既有记录数。两者都来自内核真实去重结果，客户端不得自行补算。
 */
@Serializable
data class ImportRisResult(
    val imported: Int = 0,
    val duplicates: Int = 0,
)

@Serializable
data class PaperPdfParams(
    val projectId: String,
    val paperId: String,
)

/** `papers.pdf` 返回的真实本地文件；内核保证文件存在且属于该课题。 */
@Serializable
data class PaperPdfResult(
    val path: String = "",
    val size: Long? = null,
    val fileName: String = "",
)

/** `papers.list` 的一条课题内已存文献；M2.2 新增 `hasPdf` / `pdfSize`。 */
@Serializable
data class StoredPaper(
    val id: String = "",
    val title: String = "",
    val authors: List<String> = emptyList(),
    val year: Long? = null,
    val venue: String = "",
    val doi: String? = null,
    @SerialName("abstract") val abstractText: String = "",
    val source: String = "",
    val citationCount: Long = 0,
    val tags: List<String> = emptyList(),
    val addedAt: String = "",
    val hasPdf: Boolean = false,
    val pdfSize: Long? = null,
)

/** `papers.list` 结果：total 是课题内总篇数（不受 limit/offset 影响）。 */
@Serializable
data class StoredPapersResult(
    val total: Int = 0,
    val papers: List<StoredPaper> = emptyList(),
)

/** `papers.list` 参数；limit 由内核限制为 1..200，默认 50。 */
@Serializable
data class PapersListParams(
    val projectId: String,
    val limit: Int = CoreContract.DEFAULT_PAPERS_LIMIT,
    val offset: Int = 0,
)

/**
 * 写作舱（native-core-v1 M3，内核 0.4）的数据模型。
 *
 * `drafts.save` 接受同一份 [DraftSection]：`wordCount` 由内核按 CJK 规则重算，
 * 客户端回传时保留 null（序列化时会省略）即可。
 */
@Serializable
data class DraftSection(
    val key: String = "",
    val title: String = "",
    val content: String = "",
    val wordCount: Int? = null,
)

/** `drafts.list` 的一条摘要；updatedAt 为 ISO-8601，newest first。 */
@Serializable
data class DraftSummary(
    val id: String = "",
    val title: String = "",
    val updatedAt: String = "",
    val templateId: String? = null,
    val wordCount: Int = 0,
    val sectionCount: Int = 0,
)

@Serializable
data class DraftListResult(
    val drafts: List<DraftSummary> = emptyList(),
)

/** `drafts.get` / `drafts.save` 的完整草稿；缺省字段按宽松解析兼容旧数据。 */
@Serializable
data class DraftDocument(
    val id: String = "",
    val projectId: String = "",
    val title: String = "",
    val sections: List<DraftSection> = emptyList(),
    val latexSource: String = "",
    val templateId: String? = null,
    val createdAt: String = "",
    val updatedAt: String = "",
)

@Serializable
data class DraftListParams(
    val projectId: String,
)

/** draftId 为空时省略，由内核返回最新草稿（没有则 not_found）。 */
@Serializable
data class DraftGetParams(
    val projectId: String,
    val draftId: String? = null,
)

@Serializable
data class DraftSaveParams(
    val projectId: String,
    val draft: DraftSaveRequest,
)

/** `drafts.save` 的草稿载荷：id 为空表示新建，内核生成 id 与时间戳。 */
@Serializable
data class DraftSaveRequest(
    val id: String? = null,
    val title: String = "",
    val sections: List<DraftSection> = emptyList(),
    val latexSource: String = "",
    val templateId: String? = null,
)

/** M3.2 `drafts.templates` 的一份内置模板；latexSource 是完整可编译文档。 */
@Serializable
data class DraftTemplate(
    val id: String = "",
    val name: String = "",
    val description: String = "",
    /** en | zh */
    val language: String = "en",
    val latexSource: String = "",
    val sectionTitles: List<String> = emptyList(),
)

@Serializable
data class DraftTemplatesResult(
    val templates: List<DraftTemplate> = emptyList(),
)

/** M3.2 `drafts.versions` / `drafts.snapshot` 的一条历史摘要。 */
@Serializable
data class DraftVersionSummary(
    val id: String = "",
    val draftId: String = "",
    val label: String = "",
    val title: String = "",
    val wordCount: Int = 0,
    val createdAt: String = "",
)

@Serializable
data class DraftVersionsResult(
    val versions: List<DraftVersionSummary> = emptyList(),
)

@Serializable
data class DraftVersionsParams(
    val projectId: String,
    val draftId: String,
)

@Serializable
data class DraftSnapshotParams(
    val projectId: String,
    val draftId: String,
    val label: String? = null,
)

@Serializable
data class DraftSnapshotResult(
    val version: DraftVersionSummary = DraftVersionSummary(),
)

@Serializable
data class DraftRestoreParams(
    val projectId: String,
    val draftId: String,
    val versionId: String,
)

/** `drafts.restore` 返回恢复后的完整草稿。 */
@Serializable
data class DraftRestoreResult(
    val draft: DraftDocument = DraftDocument(),
)

/** M3.2 `papers.bibtex` 的一条条目与内核生成的 BibTeX 文本。 */
@Serializable
data class BibtexEntry(
    val paperId: String = "",
    val key: String = "",
    val bibtex: String = "",
)

@Serializable
data class BibtexResult(
    val entries: List<BibtexEntry> = emptyList(),
    val thebibliography: String = "",
)

@Serializable
data class BibtexParams(
    val projectId: String,
    val ids: List<String> = emptyList(),
)

/**
 * `latex.status` 的能力描述（native-core-v1 M3.1）。
 *
 * Android 构建以 `SCIARK_NO_TECTONIC` 编译内核，正常情况下返回
 * `available=false` 与 `reason="typesetting is desktop-only in M3.1"`。
 * 客户端只展示这份事实，不自行推断或假装可以编译 PDF。
 */
@Serializable
data class LatexStatus(
    val available: Boolean = false,
    val engine: String = "",
    /** 内核在不可用/Android 构建下返回 null。 */
    val binary: String? = null,
    val cacheDir: String = "",
    val reason: String? = null,
)

/** 契约层错误：code 来自内核，message 可直接展示给用户。 */
class CoreException(
    val code: String,
    message: String,
    val data: JsonObject? = null,
) : Exception(message)

/**
 * 请求构造与响应解析。
 * UI / 仓库只通过这里接触 JSON，Rust 内核接入后这一层不需要修改。
 */
object CoreContract {
    /** `papers.list` 默认页大小，与内核契约一致。 */
    const val DEFAULT_PAPERS_LIMIT: Int = 50

    /** 内核允许的单页上限；超出时由内核返回 invalid_params。 */
    const val MAX_PAPERS_LIMIT: Int = 200

    /** M4.2 `jobs.list` 默认条数，与内核契约一致。 */
    const val DEFAULT_JOBS_LIMIT: Int = 50

    /** M4.2 `jobs.list` 允许的最大条数；超出时由内核返回 invalid_params。 */
    const val MAX_JOBS_LIMIT: Int = 200

    /** M4.2 `jobs.create` 的默认超时秒数；Android 只读，这里仅用于展示缺省值。 */
    const val DEFAULT_JOB_TIMEOUT_SECONDS: Int = 900

    /** 宽松解析：核心未来加入字段时，旧客户端不应崩溃。 */
    val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        explicitNulls = false
    }

    fun encodeRequest(
        id: String,
        method: String,
        params: JsonObject = JsonObject(emptyMap()),
    ): String = json.encodeToString(
        CoreRequest.serializer(),
        CoreRequest(id = id, method = method, params = params),
    )

    fun parseResponse(raw: String): CoreResponse {
        return try {
            json.decodeFromString(CoreResponse.serializer(), raw)
        } catch (e: SerializationException) {
            throw CoreException(
                code = "invalid_response",
                message = "内核响应不是合法的 native-core-v1 JSON：${e.message ?: "解析失败"}",
            )
        }
    }

    fun <T> requireResult(response: CoreResponse, serializer: KSerializer<T>): T {
        if (!response.ok) {
            val error = response.error
            throw CoreException(
                code = error?.code ?: "core_error",
                message = error?.message ?: "内核调用失败，但没有返回错误信息",
                data = error?.data,
            )
        }
        val result = response.result
            ?: throw CoreException("invalid_response", "内核响应缺少 result 字段")
        return try {
            json.decodeFromJsonElement(serializer, result)
        } catch (e: SerializationException) {
            throw CoreException(
                code = "invalid_response",
                message = "result 字段不符合 native-core-v1：${e.message ?: "解析失败"}",
            )
        }
    }

    fun projectListSerializer() = ListSerializer(ProjectSummary.serializer())

    fun createParams(draft: NewProjectDraft): JsonObject = buildJsonObject {
        put("title", draft.title.trim())
        put("field", draft.field.trim())
        put("question", draft.question.trim())
        put("summary", draft.summary.trim())
        put("researchType", draft.researchType)
        put("stage", draft.stage)
        draft.workspaceDir.trim().takeIf { it.isNotEmpty() }?.let { put("workspaceDir", it) }
    }

    fun projectIdParams(id: String): JsonObject = buildJsonObject { put("id", id) }

    fun literatureSearchParams(
        query: String,
        sources: List<String>,
        limit: Int,
    ): JsonObject = json.encodeToJsonElement(
        LiteratureSearchParams.serializer(),
        LiteratureSearchParams(
            query = query.trim(),
            sources = sources.map { it.trim() }.filter { it.isNotEmpty() }.distinct(),
            limit = limit,
        ),
    ).jsonObject

    fun importPapersParams(projectId: String, records: List<PaperRecord>): JsonObject =
        json.encodeToJsonElement(
            ImportPapersParams.serializer(),
            ImportPapersParams(projectId = projectId, records = records),
        ).jsonObject

    fun papersListParams(
        projectId: String,
        limit: Int = DEFAULT_PAPERS_LIMIT,
        offset: Int = 0,
    ): JsonObject = json.encodeToJsonElement(
        PapersListParams.serializer(),
        PapersListParams(
            projectId = projectId.trim(),
            limit = limit,
            offset = offset,
        ),
    ).jsonObject

    fun importPdfParams(
        projectId: String,
        sourcePath: String,
        title: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        ImportPdfParams.serializer(),
        ImportPdfParams(
            projectId = projectId.trim(),
            sourcePath = sourcePath.trim(),
            title = title?.trim()?.takeIf { it.isNotEmpty() },
        ),
    ).jsonObject

    fun paperPdfParams(projectId: String, paperId: String): JsonObject =
        json.encodeToJsonElement(
            PaperPdfParams.serializer(),
            PaperPdfParams(
                projectId = projectId.trim(),
                paperId = paperId.trim(),
            ),
        ).jsonObject

    /**
     * M2.3a `papers.importRis` 参数。
     * RIS 正文原样提交（不 trim 行首空白/换行，避免破坏记录分隔）；来源与标签做去空去重。
     */
    fun importRisParams(
        projectId: String,
        ris: String,
        source: String = "campus",
        tags: List<String> = listOf("Campus"),
    ): JsonObject = json.encodeToJsonElement(
        ImportRisParams.serializer(),
        ImportRisParams(
            projectId = projectId.trim(),
            ris = ris,
            source = source.trim().ifEmpty { "campus" },
            tags = tags.map { it.trim() }.filter { it.isNotEmpty() }.distinct(),
        ),
    ).jsonObject

    fun draftsListParams(projectId: String): JsonObject = json.encodeToJsonElement(
        DraftListParams.serializer(),
        DraftListParams(projectId = projectId.trim()),
    ).jsonObject

    /** M2.4 `campus.searchSchools` 参数；limit 由内核兜底到 1..200。 */
    fun campusSearchSchoolsParams(query: String, limit: Int = 30): JsonObject = buildJsonObject {
        put("query", query.trim())
        put("limit", limit.coerceIn(1, 200))
    }

    fun campusSchoolParams(name: String): JsonObject = buildJsonObject { put("name", name.trim()) }

    fun campusApplySchoolParams(name: String): JsonObject = buildJsonObject { put("name", name.trim()) }

    /** M2.5 `campus.proposePageSchema` 参数：probe 先按契约裁剪再提交。 */
    fun campusProposePageSchemaParams(probe: CampusPageProbe): JsonObject = buildJsonObject {
        put(
            "probe",
            json.encodeToJsonElement(
                CampusPageProbe.serializer(),
                CampusPageBridge.sanitizeProbe(probe),
            ),
        )
    }

    fun campusSavePageSchemaParams(schema: CampusPageSchema): JsonObject = buildJsonObject {
        put(
            "schema",
            json.encodeToJsonElement(
                CampusPageSchema.serializer(),
                CampusPageBridge.sanitizeSchema(schema),
            ),
        )
    }

    fun campusDeletePageSchemaParams(id: String): JsonObject =
        buildJsonObject { put("id", id.trim()) }

    fun draftGetParams(projectId: String, draftId: String? = null): JsonObject =
        json.encodeToJsonElement(
            DraftGetParams.serializer(),
            DraftGetParams(
                projectId = projectId.trim(),
                draftId = draftId?.trim()?.takeIf { it.isNotEmpty() },
            ),
        ).jsonObject

    fun draftSaveParams(projectId: String, draft: DraftSaveRequest): JsonObject =
        json.encodeToJsonElement(
            DraftSaveParams.serializer(),
            DraftSaveParams(
                projectId = projectId.trim(),
                draft = DraftSaveRequest(
                    id = draft.id?.trim()?.takeIf { it.isNotEmpty() },
                    title = draft.title.trim(),
                    // 章节正文与 LaTeX 源码保留原始空白：写作内容不应被客户端改写。
                    // wordCount 一律交给内核重算，避免回传旧值。
                    sections = draft.sections.map { it.copy(wordCount = null) },
                    latexSource = draft.latexSource,
                    templateId = draft.templateId?.trim()?.takeIf { it.isNotEmpty() },
                ),
            ),
        ).jsonObject

    fun draftVersionsParams(projectId: String, draftId: String): JsonObject =
        json.encodeToJsonElement(
            DraftVersionsParams.serializer(),
            DraftVersionsParams(
                projectId = projectId.trim(),
                draftId = draftId.trim(),
            ),
        ).jsonObject

    /** 空白 label 不发送，由内核保存为「未命名快照」。 */
    fun draftSnapshotParams(
        projectId: String,
        draftId: String,
        label: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        DraftSnapshotParams.serializer(),
        DraftSnapshotParams(
            projectId = projectId.trim(),
            draftId = draftId.trim(),
            label = label?.trim()?.takeIf { it.isNotEmpty() },
        ),
    ).jsonObject

    fun draftRestoreParams(
        projectId: String,
        draftId: String,
        versionId: String,
    ): JsonObject = json.encodeToJsonElement(
        DraftRestoreParams.serializer(),
        DraftRestoreParams(
            projectId = projectId.trim(),
            draftId = draftId.trim(),
            versionId = versionId.trim(),
        ),
    ).jsonObject

    /**
     * `papers.bibtex` 参数：保持用户选择顺序、去掉空值与重复 id。
     * 内核单次最多接受 200 个 id；界面最多加载 200 篇，这里仍做一次防御性截断。
     */
    fun bibtexParams(projectId: String, ids: List<String>): JsonObject =
        json.encodeToJsonElement(
            BibtexParams.serializer(),
            BibtexParams(
                projectId = projectId.trim(),
                ids = ids.map { it.trim() }
                    .filter { it.isNotEmpty() }
                    .distinct()
                    .take(MAX_BIBTEX_IDS),
            ),
        ).jsonObject

    /**
     * M3.3 `papers.annotations` 参数；paperId 去空白，其余字段由内核按契约收敛。
     */
    fun paperAnnotationsParams(projectId: String, paperId: String): JsonObject =
        json.encodeToJsonElement(
            PaperAnnotationsParams.serializer(),
            PaperAnnotationsParams(
                projectId = projectId.trim(),
                paperId = paperId.trim(),
            ),
        ).jsonObject

    /**
     * M3.3 `papers.saveAnnotation` 参数。提交前在客户端做一次几何收敛
     * （0..1、opacity/strokeWidth 限幅、points 上限），减少无效请求。
     */
    fun savePaperAnnotationParams(
        projectId: String,
        paperId: String,
        annotation: PaperAnnotation,
    ): JsonObject = json.encodeToJsonElement(
        SavePaperAnnotationParams.serializer(),
        SavePaperAnnotationParams(
            projectId = projectId.trim(),
            paperId = paperId.trim(),
            annotation = AnnotationGeometry.sanitize(annotation, paperId.trim()),
        ),
    ).jsonObject

    fun deletePaperAnnotationParams(projectId: String, paperId: String, id: String): JsonObject =
        json.encodeToJsonElement(
            DeletePaperAnnotationParams.serializer(),
            DeletePaperAnnotationParams(
                projectId = projectId.trim(),
                paperId = paperId.trim(),
                id = id.trim(),
            ),
        ).jsonObject

    /**
     * M3.4 `papers.annotatedPdf` 参数：pages 为 1 起的子集（null 表示全部），
     * includeNotes=false 只导出几何图形。
     */
    fun annotatedPdfParams(
        projectId: String,
        paperId: String,
        pages: List<Int>? = null,
        includeNotes: Boolean = true,
    ): JsonObject = json.encodeToJsonElement(
        AnnotatedPdfParams.serializer(),
        AnnotatedPdfParams(
            projectId = projectId.trim(),
            paperId = paperId.trim(),
            pages = pages?.map { it }?.distinct()?.sorted()?.takeIf { it.isNotEmpty() },
            includeNotes = includeNotes,
        ),
    ).jsonObject

    /** M3.3 `drafts.citations` 参数。 */
    fun draftCitationsParams(projectId: String, draftId: String): JsonObject =
        json.encodeToJsonElement(
            DraftCitationsParams.serializer(),
            DraftCitationsParams(
                projectId = projectId.trim(),
                draftId = draftId.trim(),
            ),
        ).jsonObject

    /**
     * M3.3 `drafts.saveCitation` 参数：prefix/suffix/locator 截断到 200，
     * marker 为空时保留空串，由内核按 `papers.list` 位置补齐。
     */
    fun saveCitationParams(
        projectId: String,
        draftId: String,
        citation: CitationNode,
    ): JsonObject = json.encodeToJsonElement(
        SaveCitationParams.serializer(),
        SaveCitationParams(
            projectId = projectId.trim(),
            draftId = draftId.trim(),
            citation = CitationNodes.normalize(citation),
        ),
    ).jsonObject

    fun deleteCitationParams(projectId: String, draftId: String, id: String): JsonObject =
        json.encodeToJsonElement(
            DeleteCitationParams.serializer(),
            DeleteCitationParams(
                projectId = projectId.trim(),
                draftId = draftId.trim(),
                id = id.trim(),
            ),
        ).jsonObject

    /** M3.4 `drafts.bibliography` 参数。 */
    fun bibliographyParams(projectId: String, draftId: String): JsonObject =
        json.encodeToJsonElement(
            BibliographyParams.serializer(),
            BibliographyParams(
                projectId = projectId.trim(),
                draftId = draftId.trim(),
            ),
        ).jsonObject

    /** M3.4 `drafts.renumberCitations` 参数；正文原样提交，不做本地改写。 */
    fun renumberCitationsParams(projectId: String, draftId: String, text: String): JsonObject =
        json.encodeToJsonElement(
            RenumberCitationsParams.serializer(),
            RenumberCitationsParams(
                projectId = projectId.trim(),
                draftId = draftId.trim(),
                text = text,
            ),
        ).jsonObject

    /** M4.1 `ai.saveSettings` 参数；发送前按协议归一化（trim、去 baseUrl 末尾斜杠、夹取数值）。 */
    fun saveAiSettingsParams(settings: AiSettings): JsonObject =
        json.encodeToJsonElement(
            SaveAiSettingsParams.serializer(),
            SaveAiSettingsParams(settings = AiSettingsRules.normalize(settings)),
        ).jsonObject

    /** M4.2 `jobs.list` 参数：limit 按契约夹取到 1..200，避免内核返回 invalid_params。 */
    fun jobsListParams(
        projectId: String,
        limit: Int = DEFAULT_JOBS_LIMIT,
    ): JsonObject = json.encodeToJsonElement(
        JobsListParams.serializer(),
        JobsListParams(
            projectId = projectId.trim(),
            limit = limit.coerceIn(1, MAX_JOBS_LIMIT),
        ),
    ).jsonObject

    /** M4.2 `jobs.get` 参数：未知 jobId 由内核返回 CORE_NOT_FOUND。 */
    fun jobGetParams(projectId: String, jobId: String): JsonObject =
        json.encodeToJsonElement(
            JobGetParams.serializer(),
            JobGetParams(
                projectId = projectId.trim(),
                jobId = jobId.trim(),
            ),
        ).jsonObject

    /** M5.1 `app.updateSettings` 参数：无入参，显式空对象而不是缺省。 */
    fun updateSettingsParams(): JsonObject = JsonObject(emptyMap())

    /** M6 `trace.timeline` 参数：projectId + 条数上限（内核截到 1..500）。 */
    fun traceTimelineParams(projectId: String, limit: Int = 50): JsonObject = buildJsonObject {
        put("projectId", projectId)
        put("limit", limit)
    }

    /**
     * M5.1 `app.saveUpdateSettings` 参数；manifestUrl 允许空串，表示未配置。
     *
     * 四个字段都可缺省：null 不进入 JSON，内核保留已保存的值；githubRepo 为空串表示
     * 清除仓库，autoCheck / autoUpdate 只在非 null 时发送。
     */
    fun saveUpdateSettingsParams(
        manifestUrl: String? = null,
        githubRepo: String? = null,
        autoCheck: Boolean? = null,
        autoUpdate: Boolean? = null,
    ): JsonObject = json.encodeToJsonElement(
        SaveUpdateSettingsParams.serializer(),
        SaveUpdateSettingsParams(
            manifestUrl = manifestUrl?.let { UpdateRules.normalizeManifestUrl(it) },
            githubRepo = githubRepo?.let { UpdateRules.normalizeGithubRepo(it) },
            autoCheck = autoCheck,
            autoUpdate = autoUpdate,
        ),
    ).jsonObject

    /**
     * M5.1 `app.checkUpdate` 参数：空的 manifestUrl / platform 不发送，交给内核
     * 使用已保存的地址或缺省行为（asset 为 null）。
     *
     * source 缺省（null）时由内核按 `auto` 处理；refresh 缺省时不发送；githubRepo
     * 为本次检查覆盖已保存的仓库，空串不发送。
     */
    fun checkUpdateParams(
        manifestUrl: String,
        platform: String = UpdateRules.PLATFORM_ANDROID,
        source: String? = null,
        refresh: Boolean? = null,
        githubRepo: String? = null,
    ): JsonObject {
        val url = UpdateRules.normalizeManifestUrl(manifestUrl)
        val target = UpdateRules.normalizePlatform(platform)
        val mode = source?.trim()?.takeIf { it.isNotEmpty() }
        val repo = githubRepo?.let { UpdateRules.normalizeGithubRepo(it) }?.takeIf { it.isNotEmpty() }
        return json.encodeToJsonElement(
            CheckUpdateParams.serializer(),
            CheckUpdateParams(
                manifestUrl = url.takeIf { it.isNotEmpty() },
                platform = target.takeIf { it.isNotEmpty() },
                source = mode,
                refresh = refresh,
                githubRepo = repo,
            ),
        ).jsonObject
    }

    /** M7 `fulltext.capabilities` 参数：无入参，显式空对象而不是缺省。 */
    fun fulltextCapabilitiesParams(): JsonObject = JsonObject(emptyMap())

    /** M7 `fulltext.list` 参数：state 为空串表示不过滤；limit 夹取到 1..100。 */
    fun fulltextListParams(
        projectId: String,
        state: String = "",
        limit: Int = DEFAULT_FULLTEXT_LIMIT,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("state", state.trim())
        put("limit", limit.coerceIn(1, MAX_FULLTEXT_LIMIT))
    }

    /** M7 `fulltext.get` 参数；未知 paperId 由内核返回 `{record: null}` 而不是错误。 */
    fun fulltextGetParams(projectId: String, paperId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("paperId", paperId.trim())
    }

    /** M7 `fulltext.attempts` 参数：newest first，limit 夹取到 1..100。 */
    fun fulltextAttemptsParams(
        projectId: String,
        paperId: String,
        limit: Int = DEFAULT_FULLTEXT_ATTEMPTS_LIMIT,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("paperId", paperId.trim())
        put("limit", limit.coerceIn(1, MAX_FULLTEXT_LIMIT))
    }

    /** M8 `analysis.get` 参数；未分析的文献由内核返回 `{analysis: null}` 而不是错误。 */
    fun analysisGetParams(projectId: String, paperId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("paperId", paperId.trim())
    }

    /** M8 `analysis.list` 参数：newest first，limit 夹取到 1..100。 */
    fun analysisListParams(
        projectId: String,
        limit: Int = DEFAULT_ANALYSIS_LIMIT,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("limit", limit.coerceIn(1, MAX_ANALYSIS_LIMIT))
    }

    /** M8 `analysis.coverage` 参数：内核按首个人工标签聚合本课题全部文献。 */
    fun analysisCoverageParams(projectId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
    }

    /** M9 `editor.diagnostics` 参数：sectionKey 必须是草稿里存在的章节键。 */
    fun editorDiagnosticsParams(
        projectId: String,
        draftId: String,
        sectionKey: String,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("draftId", draftId.trim())
        put("sectionKey", sectionKey.trim())
    }

    /** M9 `editor.listSuggestions` 参数：status 为空表示不过滤；limit 夹取到 1..100。 */
    fun editorListSuggestionsParams(
        projectId: String,
        draftId: String,
        status: String? = null,
        limit: Int = DEFAULT_EDITOR_SUGGESTION_LIMIT,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("draftId", draftId.trim())
        status?.trim()?.takeIf { it.isNotEmpty() }?.let { put("status", it) }
        put("limit", limit.coerceIn(1, MAX_EDITOR_SUGGESTION_LIMIT))
    }

    /** M9 `editor.provenance` 参数：整份草稿的人机共改溯源。 */
    fun editorProvenanceParams(projectId: String, draftId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("draftId", draftId.trim())
    }

    /** M10 `vcs.status` 参数：只读仓库状态，不触发任何 Git 写操作。 */
    fun vcsStatusParams(projectId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
    }

    /** M10 `vcs.log` 参数：newest first，limit 夹取到 1..200。 */
    fun vcsLogParams(
        projectId: String,
        limit: Int = DEFAULT_VCS_LOG_LIMIT,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("limit", limit.coerceIn(1, MAX_VCS_LOG_LIMIT))
    }

    /** M10 `vcs.events` 参数：newest first，limit 夹取到 1..200。 */
    fun vcsEventsParams(
        projectId: String,
        limit: Int = DEFAULT_VCS_LOG_LIMIT,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("limit", limit.coerceIn(1, MAX_VCS_LOG_LIMIT))
    }

    /** M11 `longform.get` 参数：读取课题蓝图；没有规划时内核返回 null。 */
    fun longformGetParams(projectId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
    }

    /** M11 `longform.progress` 参数：计划完成度与计数。 */
    fun longformProgressParams(projectId: String): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
    }

    /** M11 `longform.digests` 参数：newest first，limit 夹取到 1..100。 */
    fun longformDigestsParams(
        projectId: String,
        limit: Int = DEFAULT_LONGFORM_DIGEST_LIMIT,
    ): JsonObject = buildJsonObject {
        put("projectId", projectId.trim())
        put("limit", limit.coerceIn(1, MAX_LONGFORM_DIGEST_LIMIT))
    }

    const val MAX_BIBTEX_IDS: Int = 200

    /** M10：`vcs.log` / `vcs.events` 默认条数与内核上限（超出内核返回 invalid_params）。 */
    const val DEFAULT_VCS_LOG_LIMIT: Int = 50
    const val MAX_VCS_LOG_LIMIT: Int = 200

    /** M11：`longform.digests` 默认条数与内核上限（超出内核返回 invalid_params）。 */
    const val DEFAULT_LONGFORM_DIGEST_LIMIT: Int = 20
    const val MAX_LONGFORM_DIGEST_LIMIT: Int = 100

    /** M9：`editor.listSuggestions` 默认条数与内核上限（超出内核返回 invalid_params）。 */
    const val DEFAULT_EDITOR_SUGGESTION_LIMIT: Int = 50
    const val MAX_EDITOR_SUGGESTION_LIMIT: Int = 100

    /** M7：`fulltext.list` 默认条数与内核上限（超出内核返回 invalid_params）。 */
    const val DEFAULT_FULLTEXT_LIMIT: Int = 50
    const val MAX_FULLTEXT_LIMIT: Int = 100

    /** M7：`fulltext.attempts` 默认条数。 */
    const val DEFAULT_FULLTEXT_ATTEMPTS_LIMIT: Int = 20

    /** M8：`analysis.list` 默认条数与内核上限（超出内核返回 invalid_params）。 */
    const val DEFAULT_ANALYSIS_LIMIT: Int = 50
    const val MAX_ANALYSIS_LIMIT: Int = 100

    // ── 0.22 companion contracts ───────────────────────────────────────────

    fun updateProjectParams(
        projectId: String,
        title: String? = null,
        field: String? = null,
        question: String? = null,
        summary: String? = null,
        researchType: String? = null,
        stage: String? = null,
        workspaceDir: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        UpdateProjectParams.serializer(),
        UpdateProjectParams(
            projectId = projectId.trim(),
            title = title,
            field = field,
            question = question,
            summary = summary,
            researchType = researchType,
            stage = stage,
            workspaceDir = workspaceDir,
        ),
    ).jsonObject

    fun documentGetParams(projectId: String, draftId: String? = null): JsonObject =
        json.encodeToJsonElement(DocumentHistoryParams.serializer(), DocumentHistoryParams(
            projectId = projectId.trim(),
            draftId = draftId?.trim()?.ifEmpty { null },
        )).jsonObject.let { obj ->
            buildJsonObject {
                put("projectId", obj["projectId"]!!)
                obj["draftId"]?.let { put("draftId", it) }
            }
        }

    fun documentApplyParams(
        projectId: String,
        baseRevision: Int,
        draftId: String? = null,
        title: String? = null,
        sections: List<DraftSection>? = null,
        latexSource: String? = null,
        templateId: String? = null,
        kind: String? = null,
        label: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        DocumentApplyParams.serializer(),
        DocumentApplyParams(
            projectId = projectId.trim(),
            draftId = draftId?.trim()?.ifEmpty { null },
            title = title,
            sections = sections,
            latexSource = latexSource,
            templateId = templateId,
            baseRevision = baseRevision,
            kind = kind,
            label = label,
        ),
    ).jsonObject

    fun documentPatchSectionParams(
        projectId: String,
        draftId: String,
        sectionKey: String,
        baseRevision: Int,
        content: String,
        title: String? = null,
        kind: String? = null,
        label: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        DocumentPatchSectionParams.serializer(),
        DocumentPatchSectionParams(
            projectId = projectId.trim(),
            draftId = draftId,
            sectionKey = sectionKey,
            baseRevision = baseRevision,
            title = title,
            content = content,
            kind = kind,
            label = label,
        ),
    ).jsonObject

    fun documentHistoryParams(projectId: String, draftId: String? = null, limit: Int? = null): JsonObject =
        json.encodeToJsonElement(
            DocumentHistoryParams.serializer(),
            DocumentHistoryParams(projectId.trim(), draftId?.trim()?.ifEmpty { null }, limit?.coerceIn(1, 200)),
        ).jsonObject

    fun documentRestoreParams(
        projectId: String,
        revisionId: String,
        baseRevision: Int,
        draftId: String? = null,
        label: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        DocumentRestoreParams.serializer(),
        DocumentRestoreParams(
            projectId = projectId.trim(),
            draftId = draftId?.trim()?.ifEmpty { null },
            revisionId = revisionId,
            baseRevision = baseRevision,
            label = label,
        ),
    ).jsonObject

    fun searchQueryParams(
        projectId: String,
        query: String,
        limit: Int? = null,
        modelId: String? = null,
        queryVector: List<Float>? = null,
        paperId: String? = null,
        sourceType: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        SearchQueryParams.serializer(),
        SearchQueryParams(
            projectId = projectId.trim(),
            query = query.trim(),
            limit = limit?.coerceIn(1, 50),
            modelId = modelId?.trim()?.ifEmpty { null },
            queryVector = queryVector,
            paperId = paperId?.trim()?.ifEmpty { null },
            sourceType = sourceType?.trim()?.ifEmpty { null },
        ),
    ).jsonObject

    /** 0.22 shared AI task: typed copilot.answer inputs encoded without lossy field renaming. */
    fun copilotAnswerInputs(
        question: String,
        researchQuestion: String,
        evidence: List<AiEvidenceInput>,
    ): JsonObject = json.encodeToJsonElement(
        CopilotAnswerInputs.serializer(),
        CopilotAnswerInputs(
            question = question.trim(),
            researchQuestion = researchQuestion.trim(),
            evidence = evidence,
        ),
    ).jsonObject

    /** 0.22 ai.tasks.prepare wrapper: { taskId, inputs }. */
    fun aiTaskPrepareParams(taskId: String, inputs: JsonObject): JsonObject =
        json.encodeToJsonElement(
            AiTaskPrepareParams.serializer(),
            AiTaskPrepareParams(taskId = taskId.trim(), inputs = inputs),
        ).jsonObject

    /** Convenience wrapper for the shared copilot.answer task. */
    fun copilotAnswerPrepareParams(
        question: String,
        researchQuestion: String,
        evidence: List<AiEvidenceInput>,
    ): JsonObject = aiTaskPrepareParams(
        AiTaskContracts.TASK_COPILOT_ANSWER,
        copilotAnswerInputs(question, researchQuestion, evidence),
    )

    /**
     * 0.23 shared AI task: sentence-level three-tier explanation (copilot.explain).
     *
     * 0.25：`kind` 缺省为 sentence（term/formula/figure/table 走同一任务）；`referenceNote`
     * 非空时发送（≤300 字，超出按上限截断），空串时由 explicitNulls/encodeDefaults 策略省略。
     */
    fun copilotExplainInputs(
        sentence: String,
        context: String,
        background: String,
        researchQuestion: String,
        evidence: List<AiEvidenceInput>,
        kind: String = AiTaskContracts.EXPLAIN_KIND_SENTENCE,
        referenceNote: String = "",
    ): JsonObject {
        val normalizedKind = kind.trim().lowercase()
            .takeIf { AiTaskContracts.isExplainKind(it) } ?: AiTaskContracts.EXPLAIN_KIND_SENTENCE
        val note = referenceNote.trim().take(AiTaskContracts.MAX_EXPLAIN_REFERENCE_NOTE_CHARS)
        return buildJsonObject {
            put("sentence", sentence.trim())
            put("context", context.trim())
            put("background", background.trim())
            put("researchQuestion", researchQuestion.trim())
            put("evidence", json.encodeToJsonElement(
                kotlinx.serialization.builtins.ListSerializer(AiEvidenceInput.serializer()),
                evidence,
            ))
            put("kind", normalizedKind)
            if (note.isNotEmpty()) put("referenceNote", note)
        }
    }

    /** Convenience wrapper for the shared copilot.explain task. */
    fun copilotExplainPrepareParams(
        sentence: String,
        context: String,
        background: String,
        researchQuestion: String,
        evidence: List<AiEvidenceInput> = emptyList(),
        kind: String = AiTaskContracts.EXPLAIN_KIND_SENTENCE,
        referenceNote: String = "",
    ): JsonObject = aiTaskPrepareParams(
        AiTaskContracts.TASK_COPILOT_EXPLAIN,
        copilotExplainInputs(sentence, context, background, researchQuestion, evidence, kind, referenceNote),
    )

    /** 0.22 ai.verify wrapper: { taskId, payload }. */
    fun aiVerifyParams(taskId: String, payload: JsonObject): JsonObject =
        json.encodeToJsonElement(
            AiVerifyParams.serializer(),
            AiVerifyParams(taskId = taskId.trim(), payload = payload),
        ).jsonObject

    /** copilot.answer verification payload: { answer, evidenceIds }. */
    fun copilotAnswerVerifyParams(answer: String, evidenceIds: List<String>): JsonObject =
        json.encodeToJsonElement(
            CopilotAnswerVerifyPayload.serializer(),
            CopilotAnswerVerifyPayload(answer = answer, evidenceIds = evidenceIds),
        ).jsonObject

    /** 0.22 `ai.usage.record` wrapper: sanitized fields with optional values omitted. */
    fun aiUsageRecordParams(params: AiUsageRecordParams): JsonObject =
        json.encodeToJsonElement(
            AiUsageRecordParams.serializer(),
            AiUsageRules.sanitizeRecordParams(params),
        ).jsonObject

    /** 0.22 `ai.usage.summary` wrapper: project scope plus optional inclusive lower bound. */
    fun aiUsageSummaryParams(projectId: String? = null, since: String? = null): JsonObject =
        json.encodeToJsonElement(
            AiUsageSummaryParams.serializer(),
            AiUsageSummaryParams(
                projectId = projectId?.trim()?.ifEmpty { null },
                since = since?.trim()?.ifEmpty { null },
            ),
        ).jsonObject

    /** 0.22 `ai.budget.get` wrapper: no parameters, explicit empty object. */
    fun aiBudgetGetParams(): JsonObject = JsonObject(emptyMap())

    /** 0.22 `ai.budget.set` wrapper; rejects values outside 0..1_000_000_000 before dispatch. */
    fun aiBudgetSetParams(dailyTokenLimit: Long): JsonObject {
        val problem = AiUsageRules.validateDailyTokenLimitValue(dailyTokenLimit)
        require(problem == null) { problem!! }
        return json.encodeToJsonElement(
            AiBudgetSetParams.serializer(),
            AiBudgetSetParams(dailyTokenLimit = dailyTokenLimit),
        ).jsonObject
    }

    fun evidenceCreateParams(
        projectId: String,
        passageId: String,
        quote: String? = null,
        note: String? = null,
        tags: List<String>? = null,
    ): JsonObject = json.encodeToJsonElement(
        CreateEvidenceParams.serializer(),
        CreateEvidenceParams(projectId.trim(), passageId.trim(), quote, note, tags?.map { it.trim() }?.filter { it.isNotEmpty() }),
    ).jsonObject

    fun evidenceListParams(
        projectId: String,
        paperId: String? = null,
        status: String? = null,
        limit: Int? = null,
    ): JsonObject = json.encodeToJsonElement(
        ListEvidenceParams.serializer(),
        ListEvidenceParams(projectId.trim(), paperId?.trim()?.ifEmpty { null }, status?.trim()?.ifEmpty { null }, limit?.coerceIn(1, 200)),
    ).jsonObject

    fun evidenceUpdateParams(
        projectId: String,
        id: String,
        note: String? = null,
        tags: List<String>? = null,
    ): JsonObject = json.encodeToJsonElement(
        UpdateEvidenceParams.serializer(),
        UpdateEvidenceParams(projectId.trim(), id.trim(), note, tags?.map { it.trim() }?.filter { it.isNotEmpty() }),
    ).jsonObject

    fun evidenceIdParams(projectId: String, id: String): JsonObject = json.encodeToJsonElement(
        EvidenceIdParams.serializer(),
        EvidenceIdParams(projectId.trim(), id.trim()),
    ).jsonObject

    fun claimsCreateParams(
        projectId: String,
        draftId: String,
        sectionKey: String,
        blockIndex: Int,
        claimText: String,
        passageId: String,
        evidenceCardId: String? = null,
        relation: String? = null,
        score: Double? = null,
        modelId: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        CreateClaimParams.serializer(),
        CreateClaimParams(
            projectId = projectId.trim(),
            draftId = draftId,
            sectionKey = sectionKey,
            blockIndex = blockIndex,
            claimText = claimText,
            passageId = passageId,
            evidenceCardId = evidenceCardId?.trim()?.ifEmpty { null },
            relation = relation,
            score = score,
            modelId = modelId,
        ),
    ).jsonObject

    fun claimsListParams(
        projectId: String,
        draftId: String? = null,
        status: String? = null,
        limit: Int? = null,
    ): JsonObject = json.encodeToJsonElement(
        ListClaimsParams.serializer(),
        ListClaimsParams(projectId.trim(), draftId?.trim()?.ifEmpty { null }, status?.trim()?.ifEmpty { null }, limit?.coerceIn(1, 500)),
    ).jsonObject

    fun claimsDecideParams(projectId: String, id: String, decision: String): JsonObject =
        json.encodeToJsonElement(
            DecideClaimParams.serializer(),
            DecideClaimParams(projectId.trim(), id.trim(), decision),
        ).jsonObject

    fun reviewRunParams(projectId: String, draftId: String? = null): JsonObject =
        json.encodeToJsonElement(
            ReviewRunParams.serializer(),
            ReviewRunParams(projectId.trim(), draftId?.trim()?.ifEmpty { null }),
        ).jsonObject

    fun reviewDecideParams(
        projectId: String,
        fingerprint: String,
        disposition: String,
        note: String? = null,
    ): JsonObject = json.encodeToJsonElement(
        ReviewDecideParams.serializer(),
        ReviewDecideParams(
            projectId = projectId.trim(),
            fingerprint = fingerprint.trim(),
            disposition = disposition.trim(),
            note = note?.trim()?.ifEmpty { null },
        ),
    ).jsonObject

    fun profilesSaveParams(params: SaveProfileParams): JsonObject =
        json.encodeToJsonElement(SaveProfileParams.serializer(), params).jsonObject

    fun profileDeleteParams(id: String): JsonObject =
        json.encodeToJsonElement(DeleteProfileParams.serializer(), DeleteProfileParams(id.trim())).jsonObject

    fun editorDecideParams(
        projectId: String,
        draftId: String? = null,
        suggestionId: String,
        decision: String,
    ): JsonObject = json.encodeToJsonElement(
        EditorDecideParams.serializer(),
        EditorDecideParams(projectId.trim(), draftId?.trim()?.ifEmpty { null }, suggestionId.trim(), decision),
    ).jsonObject
}

/** 新建项目表单的领域对象，与 Compose 无关，便于单元测试。 */
data class NewProjectDraft(
    val title: String,
    val field: String,
    val question: String,
    val summary: String,
    val researchType: String,
    val stage: String,
    /** 0.24：可选的项目文件夹绝对路径；留空使用内核默认目录。 */
    val workspaceDir: String = "",
)
