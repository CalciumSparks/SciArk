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

    /** M2.3：33 个校园源目录；登录仍由用户在浏览器完成。 */
    fun campusSources(): CampusSourcesResult = call(
        method = "literature.campusSources",
        serializer = CampusSourcesResult.serializer(),
    )

    /** M2.4：按名称/别名/根域名检索内置学校注册表（默认最多 30 条）。 */
    fun searchCampusSchools(query: String, limit: Int = 30): CampusSchoolSearchResult = call(
        method = "campus.searchSchools",
        params = CoreContract.campusSearchSchoolsParams(query, limit),
        serializer = CampusSchoolSearchResult.serializer(),
    )

    /** M2.4：内核里已保存的学校选择；没有选择时 school 为 null。 */
    fun selectedCampusSchool(): CampusSelectedSchoolResult = call(
        method = "campus.selectedSchool",
        serializer = CampusSelectedSchoolResult.serializer(),
    )

    /** M2.4：应用学校并把选择写入内核 settings（返回学校与最新 settings）。 */
    fun applyCampusSchool(name: String): CampusApplySchoolResult = call(
        method = "campus.applySchool",
        params = CoreContract.campusApplySchoolParams(name),
        serializer = CampusApplySchoolResult.serializer(),
    )

    /**
     * 清除学校选择。
     *
     * 0.8.0 / 0.9.0 契约里没有 `campus.clearSchool`（legacy desktop 是直接改写 settings）。
     * 这里仍先尝试该 RPC：内核新增后即可生效；旧内核会返回 `unknown_method`，
     * 由 ViewModel 退化为“本机隐藏选择”，并向用户如实说明。
     */
    fun clearCampusSchool(): JsonObject = call(
        method = "campus.clearSchool",
        serializer = JsonObject.serializer(),
    )

    /** M2.5：把浏览器探测到的页面结构交给内核生成十个选择器（启发式，确定性）。 */
    fun proposeCampusPageSchema(probe: CampusPageProbe): CampusProposePageSchemaResult = call(
        method = "campus.proposePageSchema",
        params = CoreContract.campusProposePageSchemaParams(probe),
        serializer = CampusProposePageSchemaResult.serializer(),
    )

    /** M2.5：已保存的页面结构规则（最多 100 条，legacy desktop 兼容）。 */
    fun campusPageSchemas(): CampusPageSchemasResult = call(
        method = "campus.pageSchemas",
        serializer = CampusPageSchemasResult.serializer(),
    )

    /** M2.5：保存/覆盖页面结构规则；id 为空时由内核生成 UUID。 */
    fun saveCampusPageSchema(schema: CampusPageSchema): CampusSavePageSchemaResult = call(
        method = "campus.savePageSchema",
        params = CoreContract.campusSavePageSchemaParams(schema),
        serializer = CampusSavePageSchemaResult.serializer(),
    )

    fun deleteCampusPageSchema(id: String): CampusDeletePageSchemaResult = call(
        method = "campus.deletePageSchema",
        params = CoreContract.campusDeletePageSchemaParams(id),
        serializer = CampusDeletePageSchemaResult.serializer(),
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

    /**
     * M2.2：把缓存中的 PDF 交给内核导入。
     * 内核负责校验大小/存在性、复制到 attachments、去重并把 PDF 附着到既有文献。
     */
    fun importPdf(
        projectId: String,
        sourcePath: String,
        title: String? = null,
    ): ImportPdfResult = call(
        method = "papers.importPdf",
        params = CoreContract.importPdfParams(projectId, sourcePath, title),
        serializer = ImportPdfResult.serializer(),
    )

    /**
     * M2.3a：把 SAF 读到的 RIS 文本交给内核（`papers.importRis`）。
     * Android 端只做 10 MB 与记录标记的预校验；解析、去重与落库全部由内核完成。
     */
    fun importRis(
        projectId: String,
        ris: String,
        source: String = RisFiles.SOURCE,
        tags: List<String> = listOf(RisFiles.TAG),
    ): ImportRisResult = call(
        method = "papers.importRis",
        params = CoreContract.importRisParams(projectId, ris, source, tags),
        serializer = ImportRisResult.serializer(),
    )

    /** M2.2：读取某篇课题文献的 PDF 本地路径（`papers.pdf`）。 */
    fun paperPdf(projectId: String, paperId: String): PaperPdfResult = call(
        method = "papers.pdf",
        params = CoreContract.paperPdfParams(projectId, paperId),
        serializer = PaperPdfResult.serializer(),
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

    /** M3.2：内置模板目录（纯数据，不读写项目）。 */
    fun draftTemplates(): DraftTemplatesResult = call(
        method = "drafts.templates",
        serializer = DraftTemplatesResult.serializer(),
    )

    /** M3.2：某草稿的版本历史（newest first，最多 30 条）。 */
    fun draftVersions(projectId: String, draftId: String): DraftVersionsResult = call(
        method = "drafts.versions",
        params = CoreContract.draftVersionsParams(projectId, draftId),
        serializer = DraftVersionsResult.serializer(),
    )

    /** M3.2：为当前草稿创建快照；label 为空时由内核命名为「未命名快照」。 */
    fun snapshotDraft(
        projectId: String,
        draftId: String,
        label: String? = null,
    ): DraftSnapshotResult = call(
        method = "drafts.snapshot",
        params = CoreContract.draftSnapshotParams(projectId, draftId, label),
        serializer = DraftSnapshotResult.serializer(),
    )

    /** M3.2：恢复历史版本，返回恢复后的完整草稿（内核不会隐式生成恢复前快照）。 */
    fun restoreDraft(
        projectId: String,
        draftId: String,
        versionId: String,
    ): DraftRestoreResult = call(
        method = "drafts.restore",
        params = CoreContract.draftRestoreParams(projectId, draftId, versionId),
        serializer = DraftRestoreResult.serializer(),
    )

    /** M3.2：为选中文献生成 BibTeX 条目与唯一的 thebibliography 块。 */
    fun bibtex(projectId: String, ids: List<String>): BibtexResult = call(
        method = "papers.bibtex",
        params = CoreContract.bibtexParams(projectId, ids),
        serializer = BibtexResult.serializer(),
    )

    /** M3.3：某篇 PDF 的全部标注（几何已归一化到页面盒）。 */
    fun paperAnnotations(projectId: String, paperId: String): PaperAnnotationsResult = call(
        method = "papers.annotations",
        params = CoreContract.paperAnnotationsParams(projectId, paperId),
        serializer = PaperAnnotationsResult.serializer(),
    )

    /** M3.3：按 id upsert 一条标注；空 id 由内核生成 UUID，返回最新完整列表。 */
    fun savePaperAnnotation(
        projectId: String,
        paperId: String,
        annotation: PaperAnnotation,
    ): SavePaperAnnotationResult = call(
        method = "papers.saveAnnotation",
        params = CoreContract.savePaperAnnotationParams(projectId, paperId, annotation),
        serializer = SavePaperAnnotationResult.serializer(),
    )

    /** M3.3：删除标注；未知 id 幂等返回 deleted=false 与最新列表。 */
    fun deletePaperAnnotation(
        projectId: String,
        paperId: String,
        id: String,
    ): DeletePaperAnnotationResult = call(
        method = "papers.deleteAnnotation",
        params = CoreContract.deletePaperAnnotationParams(projectId, paperId, id),
        serializer = DeletePaperAnnotationResult.serializer(),
    )

    /**
     * M3.4：让内核把标注压平进 PDF 副本。
     * pages 为 1 起的页子集（null = 全部），includeNotes=false 只保留几何。
     */
    fun annotatedPdf(
        projectId: String,
        paperId: String,
        pages: List<Int>? = null,
        includeNotes: Boolean = true,
    ): AnnotatedPdfResult = call(
        method = "papers.annotatedPdf",
        params = CoreContract.annotatedPdfParams(projectId, paperId, pages, includeNotes),
        serializer = AnnotatedPdfResult.serializer(),
    )

    /** M3.3：某草稿的结构化引用节点（[P<n>]）。 */
    fun draftCitations(projectId: String, draftId: String): DraftCitationsResult = call(
        method = "drafts.citations",
        params = CoreContract.draftCitationsParams(projectId, draftId),
        serializer = DraftCitationsResult.serializer(),
    )

    /** M3.3：保存引用节点；marker 为空时由内核按 papers.list 位置补齐。 */
    fun saveCitation(
        projectId: String,
        draftId: String,
        citation: CitationNode,
    ): SaveCitationResult = call(
        method = "drafts.saveCitation",
        params = CoreContract.saveCitationParams(projectId, draftId, citation),
        serializer = SaveCitationResult.serializer(),
    )

    fun deleteCitation(projectId: String, draftId: String, id: String): DeleteCitationResult = call(
        method = "drafts.deleteCitation",
        params = CoreContract.deleteCitationParams(projectId, draftId, id),
        serializer = DeleteCitationResult.serializer(),
    )

    /** M3.4：按正文首次出现顺序生成参考文献（同一文献合并 aliases）。 */
    fun bibliography(projectId: String, draftId: String): BibliographyResult = call(
        method = "drafts.bibliography",
        params = CoreContract.bibliographyParams(projectId, draftId),
        serializer = BibliographyResult.serializer(),
    )

    /** M3.4：预览重新编号结果；只读，写回正文由调用方在用户确认后执行。 */
    fun renumberCitations(
        projectId: String,
        draftId: String,
        text: String,
    ): RenumberCitationsResult = call(
        method = "drafts.renumberCitations",
        params = CoreContract.renumberCitationsParams(projectId, draftId, text),
        serializer = RenumberCitationsResult.serializer(),
    )

    /** M4.1：读取非敏感 AI 设置；内核总会补全默认值。 */
    fun aiSettings(): AiSettings = call(
        method = "ai.settings",
        serializer = AiSettingsResult.serializer(),
    ).settings

    /** M4.1：保存非敏感 AI 设置；密钥不经过这里。 */
    fun saveAiSettings(settings: AiSettings): AiSettings = call(
        method = "ai.saveSettings",
        params = CoreContract.saveAiSettingsParams(settings),
        serializer = AiSettingsResult.serializer(),
    ).settings

    // ── 0.22 shared AI task contracts and deterministic verification ────────────────

    /** Versioned AI tasks known to the core (copilot.answer, review.paragraph, ...). */
    fun aiTasksList(): AiTasksListResult = call(
        method = "ai.tasks.list",
        serializer = AiTasksListResult.serializer(),
    )

    /** Prepare a versioned task: core validates inputs, bounds evidence and builds messages. */
    fun aiTasksPrepare(taskId: String, inputs: JsonObject): AiPreparedTask = call(
        method = "ai.tasks.prepare",
        params = CoreContract.aiTaskPrepareParams(taskId, inputs),
        serializer = AiPreparedTask.serializer(),
    )

    /** Prepare copilot.answer from the user's question, project question and retrieved hits. */
    fun aiTasksPrepareCopilot(
        question: String,
        researchQuestion: String,
        evidence: List<AiEvidenceInput>,
    ): AiPreparedTask = call(
        method = "ai.tasks.prepare",
        params = CoreContract.copilotAnswerPrepareParams(question, researchQuestion, evidence),
        serializer = AiPreparedTask.serializer(),
    )

    /** Prepare copilot.explain: selected sentence + optional context/background, no whole paper. */
    fun aiTasksPrepareExplain(
        sentence: String,
        context: String,
        background: String,
        researchQuestion: String,
        evidence: List<AiEvidenceInput> = emptyList(),
    ): AiPreparedTask = call(
        method = "ai.tasks.prepare",
        params = CoreContract.copilotExplainPrepareParams(sentence, context, background, researchQuestion, evidence),
        serializer = AiPreparedTask.serializer(),
    )

    /** Run a deterministic output guard for a versioned task. */
    fun aiVerify(taskId: String, payload: JsonObject): AiVerifyResult = call(
        method = "ai.verify",
        params = CoreContract.aiVerifyParams(taskId, payload),
        serializer = AiVerifyResult.serializer(),
    )

    /** Verify copilot.answer citations against the ordered evidence passage ids actually sent. */
    fun aiVerifyCopilot(answer: String, evidenceIds: List<String>): AiVerifyResult = call(
        method = "ai.verify",
        params = CoreContract.aiVerifyParams(
            AiTaskContracts.TASK_COPILOT_ANSWER,
            CoreContract.copilotAnswerVerifyParams(answer, evidenceIds),
        ),
        serializer = AiVerifyResult.serializer(),
    )

    /** Verify copilot.explain: three tiers, three-part structure and known evidence citations. */
    fun aiVerifyExplain(answer: String, evidenceIds: List<String>): AiVerifyResult = call(
        method = "ai.verify",
        params = CoreContract.aiVerifyParams(
            AiTaskContracts.TASK_COPILOT_EXPLAIN,
            CoreContract.copilotAnswerVerifyParams(answer, evidenceIds),
        ),
        serializer = AiVerifyResult.serializer(),
    )

    // ── 0.22 AI usage ledger and daily token budget ──────────────────────────────────

    /** Append one model-call accounting row; all token and elapsed values are clamped to the contract. */
    fun aiUsageRecord(
        projectId: String? = null,
        taskId: String,
        version: String? = null,
        modelId: String = "",
        promptTokens: Long = 0L,
        completionTokens: Long = 0L,
        totalTokens: Long = 0L,
        elapsedMs: Long = 0L,
        outcome: String = "ok",
    ): AiUsageRecordResult = call(
        method = "ai.usage.record",
        params = CoreContract.aiUsageRecordParams(
            AiUsageRecordParams(
                projectId = projectId,
                taskId = taskId,
                version = version,
                modelId = modelId,
                promptTokens = promptTokens,
                completionTokens = completionTokens,
                totalTokens = totalTokens,
                elapsedMs = elapsedMs,
                outcome = outcome,
            ),
        ),
        serializer = AiUsageRecordResult.serializer(),
    )

    /** Usage totals plus the budget window evaluated by the core from `since` (inclusive). */
    fun aiUsageSummary(projectId: String? = null, since: String? = null): AiUsageSummary = call(
        method = "ai.usage.summary",
        params = CoreContract.aiUsageSummaryParams(projectId, since),
        serializer = AiUsageSummary.serializer(),
    )

    /** Read the persisted non-secret daily token limit (0 = unlimited). */
    fun aiBudgetGet(): AiBudgetResult = call(
        method = "ai.budget.get",
        params = CoreContract.aiBudgetGetParams(),
        serializer = AiBudgetResult.serializer(),
    )

    /** Persist the daily token limit (0 = unlimited). Invalid values fail before dispatch. */
    fun aiBudgetSet(dailyTokenLimit: Long): AiBudgetResult {
        AiUsageRules.validateDailyTokenLimitValue(dailyTokenLimit)?.let { problem ->
            throw CoreException(code = "invalid_params", message = problem)
        }
        return call(
            method = "ai.budget.set",
            params = CoreContract.aiBudgetSetParams(dailyTokenLimit),
            serializer = AiBudgetResult.serializer(),
        )
    }

    // ── M5.1 / 0.24：更新源设置与更新检查（检查只读；下载与安装由客户端完成） ──

    /** M5.1：读取已保存的更新设置；空串表示未配置。 */
    fun updateSettings(): UpdateSettings = call(
        method = "app.updateSettings",
        serializer = UpdateSettingsResult.serializer(),
    ).settings

    /**
     * M5.1 / 0.24：保存更新设置。空串清除 manifestUrl / GitHub 仓库；
     * 其余参数为 null 时保持内核中已保存的值。
     */
    fun saveUpdateSettings(
        manifestUrl: String? = null,
        githubRepo: String? = null,
        autoCheck: Boolean? = null,
        autoUpdate: Boolean? = null,
    ): UpdateSettings = call(
        method = "app.saveUpdateSettings",
        params = CoreContract.saveUpdateSettingsParams(
            manifestUrl = manifestUrl,
            githubRepo = githubRepo,
            autoCheck = autoCheck,
            autoUpdate = autoUpdate,
        ),
        serializer = UpdateSettingsResult.serializer(),
    ).settings

    /**
     * M5.1 / 0.24：读取发布清单并与当前版本比较。
     *
     * Android 强制带上 `platform=android`，否则内核不返回资产条目。
     * 这里不传 currentVersion：当前版本由内核决定，客户端不伪造。
     * source 缺省（null）时内核按 `auto` 解析：优先 manifestUrl，否则 GitHub Release。
     */
    fun checkUpdate(
        manifestUrl: String,
        platform: String = UpdateRules.PLATFORM_ANDROID,
        source: String? = null,
        refresh: Boolean? = null,
        githubRepo: String? = null,
    ): UpdateCheckResult = call(
        method = "app.checkUpdate",
        params = CoreContract.checkUpdateParams(
            manifestUrl = manifestUrl,
            platform = platform,
            source = source,
            refresh = refresh,
            githubRepo = githubRepo,
        ),
        serializer = UpdateCheckResult.serializer(),
    )

    /**
     * M4.2：当前项目的计算任务记录（newest first）。
     * Android 只读：只列出桌面端运行后同步过来的记录，不创建、不运行、不取消。
     */
    fun jobs(
        projectId: String,
        limit: Int = CoreContract.DEFAULT_JOBS_LIMIT,
    ): JobsListResult = call(
        method = "jobs.list",
        params = CoreContract.jobsListParams(projectId, limit),
        serializer = JobsListResult.serializer(),
    )

    /** M4.2：单条任务记录（含完整日志尾部）；未知 jobId 抛出 CORE_NOT_FOUND。 */
    fun job(projectId: String, jobId: String): ComputeJob = call(
        method = "jobs.get",
        params = CoreContract.jobGetParams(projectId, jobId),
        serializer = JobRecordResult.serializer(),
    ).job

    // ── M4.3：局域网协作的非机密记录（Android 只读；密钥不进内核） ──────────────

    /** M4.3：本机设备身份与可选账号标签；首次调用由内核创建设备行。 */
    fun lanIdentity(): LanIdentityResult = call(
        method = "lan.identity",
        serializer = LanIdentityResult.serializer(),
    )

    /** M4.3：修改本机设备名（1..60 字符，内核去空白）。 */
    fun lanSaveIdentity(name: String): LanDevice = call(
        method = "lan.saveIdentity",
        params = LanParams.saveIdentity(name),
        serializer = LanDeviceResult.serializer(),
    ).device

    /** M4.3：设置账号标签（邮箱 + 显示名）；只存非机密标签，密码/令牌从不经过这里。 */
    fun lanSaveAccount(email: String, displayName: String = ""): LanAccount? = call(
        method = "lan.saveAccount",
        params = LanParams.saveAccount(email, displayName),
        serializer = LanAccountResult.serializer(),
    ).account

    /** M4.3：清除账号标签。 */
    fun lanClearAccount(): LanAccount? = call(
        method = "lan.clearAccount",
        serializer = LanAccountResult.serializer(),
    ).account

    /** M4.3：生成邀请码（桌面端专属）。Android 保留方法只为契约完整，UI 不调用。 */
    fun lanCreateInvite(
        projectId: String,
        role: String = LanContract.ROLE_PARTICIPANT,
        ttlMinutes: Int = 10,
    ): LanInvite = call(
        method = "lan.createInvite",
        params = LanParams.createInvite(projectId, role, ttlMinutes),
        serializer = LanInviteResult.serializer(),
    ).invite

    /** M4.3：兑换邀请码（宿主侧行为；Android 不调用）。 */
    fun lanRedeemInvite(inviteId: String, code: String, peer: LanRedeemPeer): LanRedeemInviteResult = call(
        method = "lan.redeemInvite",
        params = LanParams.redeemInvite(inviteId, code, peer),
        serializer = LanRedeemInviteResult.serializer(),
    )

    /** M4.3：加入成功后把主机授予的授权记录写入本机内核。 */
    fun lanImportGrant(params: LanImportGrantParams): LanGrant = call(
        method = "lan.importGrant",
        params = LanParams.importGrant(params),
        serializer = LanGrantResult.serializer(),
    ).grant

    /** M4.3：本机授权列表，newest first；不传 projectId 表示全部项目。 */
    fun lanGrants(projectId: String? = null): List<LanGrant> = call(
        method = "lan.grants",
        params = LanParams.grants(projectId),
        serializer = LanGrantsResult.serializer(),
    ).grants

    /** M4.3：撤销本机的一条授权（幂等）。 */
    fun lanRevokeGrant(projectId: String, grantId: String): LanGrant = call(
        method = "lan.revokeGrant",
        params = LanParams.revokeGrant(projectId, grantId),
        serializer = LanGrantResult.serializer(),
    ).grant

    /** M4.3：转让所有权（桌面端专属；Android 不调用，保留以对齐契约）。 */
    fun lanTransferOwnership(
        projectId: String,
        toGrantId: String,
        actorDeviceId: String,
    ): LanTransferOwnershipResult = call(
        method = "lan.transferOwnership",
        params = LanParams.transferOwnership(projectId, toGrantId, actorDeviceId),
        serializer = LanTransferOwnershipResult.serializer(),
    )

    /** M4.3：协作审计事件，newest first；limit 1..200。 */
    fun lanAudit(projectId: String? = null, limit: Int = 50): List<LanAuditEvent> = call(
        method = "lan.audit",
        params = LanParams.audit(projectId, limit),
        serializer = LanAuditResult.serializer(),
    ).events

    // ── M6：连接器目录与运行/事件时间线（只读，Android 不发起任何外部调用） ─────

    /** M6：内核内置的外部工具连接器目录（14 项，含模式、确认要求与边界）。 */
    fun connectorRegistry(): ConnectorRegistryResult = call(
        method = "connector.registry",
        serializer = ConnectorRegistryResult.serializer(),
    )

    /** M6：本课题的运行与连接器事件时间线，最新在前。 */
    fun traceTimeline(projectId: String, limit: Int = 50): TraceTimelineResult = call(
        method = "trace.timeline",
        params = CoreContract.traceTimelineParams(projectId, limit),
        serializer = TraceTimelineResult.serializer(),
    )

    // ── M7：全文能力矩阵与已有记录（只读；抓取/校验/归档在桌面端） ─────────────

    /** M7：内核登记的全文来源矩阵与正文长度门槛（`fulltext.capabilities`）。 */
    fun fulltextCapabilities(): FullTextCapabilities = call(
        method = "fulltext.capabilities",
        serializer = FullTextCapabilities.serializer(),
    )

    /** M7：本课题的全文记录，按 updatedAt 倒序；state 为空串表示不过滤。 */
    fun fulltextList(
        projectId: String,
        state: String = "",
        limit: Int = CoreContract.DEFAULT_FULLTEXT_LIMIT,
    ): FullTextListResult = call(
        method = "fulltext.list",
        params = CoreContract.fulltextListParams(projectId, state, limit),
        serializer = FullTextListResult.serializer(),
    )

    /** M7：单篇文献的全文记录；内核返回 `{record: null}` 表示还没有记录。 */
    fun fulltextGet(projectId: String, paperId: String): FullTextRecord? = call(
        method = "fulltext.get",
        params = CoreContract.fulltextGetParams(projectId, paperId),
        serializer = FullTextRecordResult.serializer(),
    ).record

    /** M7：单篇文献的抓取尝试，最新在前。 */
    fun fulltextAttempts(
        projectId: String,
        paperId: String,
        limit: Int = CoreContract.DEFAULT_FULLTEXT_ATTEMPTS_LIMIT,
    ): FullTextAttemptsResult = call(
        method = "fulltext.attempts",
        params = CoreContract.fulltextAttemptsParams(projectId, paperId, limit),
        serializer = FullTextAttemptsResult.serializer(),
    )

    // ── M8：结构化分析与主题覆盖（只读；运行与保存由桌面端完成） ───────────────

    /** M8：单篇文献的结构化分析；内核返回 `{analysis: null}` 表示尚未分析。 */
    fun analysisGet(projectId: String, paperId: String): StoredAnalysis? = call(
        method = "analysis.get",
        params = CoreContract.analysisGetParams(projectId, paperId),
        serializer = AnalysisResult.serializer(),
    ).analysis

    /** M8：本课题已保存的分析，按 updatedAt 倒序。 */
    fun analysisList(
        projectId: String,
        limit: Int = CoreContract.DEFAULT_ANALYSIS_LIMIT,
    ): AnalysisListResult = call(
        method = "analysis.list",
        params = CoreContract.analysisListParams(projectId, limit),
        serializer = AnalysisListResult.serializer(),
    )

    /** M8：主题覆盖报告（计数、缺口与 Markdown 声明）。 */
    fun analysisCoverage(projectId: String): CoverageReport = call(
        method = "analysis.coverage",
        params = CoreContract.analysisCoverageParams(projectId),
        serializer = CoverageReport.serializer(),
    )

    // ── M9 ED-1：写作诊断、改写建议与溯源（只读；建议的生成与裁决在桌面端） ─────

    /** M9：课题草稿列表（`drafts.list`），由内核按 updatedAt 倒序返回。 */
    fun draftsList(projectId: String): DraftListResult = listDrafts(projectId)

    /** M9：读取草稿（`drafts.get`）；draftId 为空时由内核返回最新草稿。 */
    fun draftGet(projectId: String, draftId: String? = null): DraftDocument =
        getDraft(projectId, draftId)

    /** M9：某章节的段落级写法诊断（`editor.diagnostics`）。 */
    fun editorDiagnostics(
        projectId: String,
        draftId: String,
        sectionKey: String,
    ): EditorDiagnosticsResult = call(
        method = "editor.diagnostics",
        params = CoreContract.editorDiagnosticsParams(projectId, draftId, sectionKey),
        serializer = EditorDiagnosticsResult.serializer(),
    )

    /** M9：草稿的改写建议（`editor.listSuggestions`）；status 为空表示不过滤。 */
    fun editorListSuggestions(
        projectId: String,
        draftId: String,
        status: String? = null,
        limit: Int = CoreContract.DEFAULT_EDITOR_SUGGESTION_LIMIT,
    ): EditorSuggestionsResult = call(
        method = "editor.listSuggestions",
        params = CoreContract.editorListSuggestionsParams(projectId, draftId, status, limit),
        serializer = EditorSuggestionsResult.serializer(),
    )

    /** M9：整份草稿的人机共改溯源（`editor.provenance`）。 */
    fun editorProvenance(projectId: String, draftId: String): ProvenanceResult = call(
        method = "editor.provenance",
        params = CoreContract.editorProvenanceParams(projectId, draftId),
        serializer = ProvenanceResult.serializer(),
    )

    // ── M10 GV-1：课题本地版本历史（只读；提交与恢复在桌面端） ────────────────

    /** M10：本课题本地 Git 仓库的状态（`vcs.status`）；仓库可能尚未初始化。 */
    fun vcsStatus(projectId: String): VcsStatus = call(
        method = "vcs.status",
        params = CoreContract.vcsStatusParams(projectId),
        serializer = VcsStatus.serializer(),
    )

    /** M10：提交记录（`vcs.log`），newest first。 */
    fun vcsLog(
        projectId: String,
        limit: Int = CoreContract.DEFAULT_VCS_LOG_LIMIT,
    ): VcsLog = call(
        method = "vcs.log",
        params = CoreContract.vcsLogParams(projectId, limit),
        serializer = VcsLog.serializer(),
    )

    /** M10：版本操作事件（`vcs.events`），newest first。 */
    fun vcsEvents(
        projectId: String,
        limit: Int = CoreContract.DEFAULT_VCS_LOG_LIMIT,
    ): VcsEvents = call(
        method = "vcs.events",
        params = CoreContract.vcsEventsParams(projectId, limit),
        serializer = VcsEvents.serializer(),
    )

    // ── M11 LG-1：长文规划（只读；蓝图生成、章节推进与摘要写入在桌面端） ──────

    /** M11：课题蓝图（`longform.get`）；课题还没有规划时返回 null 蓝图。 */
    fun longformGet(projectId: String): LongformBlueprintResult = call(
        method = "longform.get",
        params = CoreContract.longformGetParams(projectId),
        serializer = LongformBlueprintResult.serializer(),
    )

    /** M11：计划完成度（`longform.progress`）；未建蓝图时 built=false、计数为 0。 */
    fun longformProgress(projectId: String): LongformProgress = call(
        method = "longform.progress",
        params = CoreContract.longformProgressParams(projectId),
        serializer = LongformProgress.serializer(),
    )

    /** M11：章节摘要（`longform.digests`），newest first。 */
    fun longformDigests(
        projectId: String,
        limit: Int = CoreContract.DEFAULT_LONGFORM_DIGEST_LIMIT,
    ): LongformDigestsResult = call(
        method = "longform.digests",
        params = CoreContract.longformDigestsParams(projectId, limit),
        serializer = LongformDigestsResult.serializer(),
    )

    // ── 0.22 companion: project metadata, structured documents, evidence, search, claims ─────

    fun updateProject(
        projectId: String,
        title: String? = null,
        field: String? = null,
        question: String? = null,
        summary: String? = null,
        researchType: String? = null,
        stage: String? = null,
        workspaceDir: String? = null,
    ): ProjectSummary = call(
        method = "projects.update",
        params = CoreContract.updateProjectParams(
            projectId,
            title,
            field,
            question,
            summary,
            researchType,
            stage,
            workspaceDir,
        ),
        serializer = ProjectSummary.serializer(),
    )

    fun documentGet(projectId: String, draftId: String? = null): DocumentEnvelope = call(
        method = "document.get",
        params = CoreContract.documentGetParams(projectId, draftId),
        serializer = DocumentEnvelope.serializer(),
    )

    fun documentApply(params: DocumentApplyParams): DocumentEnvelope = call(
        method = "document.apply",
        params = CoreContract.documentApplyParams(
            projectId = params.projectId,
            baseRevision = params.baseRevision,
            draftId = params.draftId,
            title = params.title,
            sections = params.sections,
            latexSource = params.latexSource,
            templateId = params.templateId,
            kind = params.kind,
            label = params.label,
        ),
        serializer = DocumentEnvelope.serializer(),
    )

    fun documentPatchSection(params: DocumentPatchSectionParams): DocumentEnvelope = call(
        method = "document.patchSection",
        params = CoreContract.documentPatchSectionParams(
            projectId = params.projectId,
            draftId = params.draftId,
            sectionKey = params.sectionKey,
            baseRevision = params.baseRevision,
            content = params.content,
            title = params.title,
            kind = params.kind,
            label = params.label,
        ),
        serializer = DocumentEnvelope.serializer(),
    )

    fun documentHistory(projectId: String, draftId: String? = null, limit: Int = 50): DocumentHistoryResult = call(
        method = "document.history",
        params = CoreContract.documentHistoryParams(projectId, draftId, limit),
        serializer = DocumentHistoryResult.serializer(),
    )

    fun documentRestore(params: DocumentRestoreParams): DocumentEnvelope = call(
        method = "document.restore",
        params = CoreContract.documentRestoreParams(
            projectId = params.projectId,
            revisionId = params.revisionId,
            baseRevision = params.baseRevision,
            draftId = params.draftId,
            label = params.label,
        ),
        serializer = DocumentEnvelope.serializer(),
    )

    fun revisionsList(projectId: String, draftId: String? = null, limit: Int = 50): DocumentHistoryResult =
        documentHistory(projectId, draftId, limit)

    fun revisionsRestore(params: DocumentRestoreParams): DocumentEnvelope = documentRestore(params)

    fun indexSync(projectId: String): IndexSyncResult = call(
        method = "index.sync",
        params = CoreContract.documentGetParams(projectId),
        serializer = IndexSyncResult.serializer(),
    )

    fun indexStatus(projectId: String): IndexStatusResult = call(
        method = "index.status",
        params = CoreContract.documentGetParams(projectId),
        serializer = IndexStatusResult.serializer(),
    )

    fun indexPending(projectId: String, modelId: String, limit: Int? = null): IndexPendingResult = call(
        method = "index.pending",
        params = CoreContract.json.encodeToJsonElement(
            IndexPendingParams.serializer(),
            IndexPendingParams(projectId.trim(), modelId.trim(), limit?.coerceIn(1, 128)),
        ).let { it as JsonObject },
        serializer = IndexPendingResult.serializer(),
    )

    fun indexPutVectors(params: PutVectorsParams): PutVectorsResult = call(
        method = "index.putVectors",
        params = CoreContract.json.encodeToJsonElement(PutVectorsParams.serializer(), params).let { it as JsonObject },
        serializer = PutVectorsResult.serializer(),
    )

    fun searchQuery(
        projectId: String,
        query: String,
        limit: Int? = 8,
        modelId: String? = null,
        queryVector: List<Float>? = null,
        paperId: String? = null,
        sourceType: String? = null,
    ): SearchResult = call(
        method = "search.query",
        params = CoreContract.searchQueryParams(projectId, query, limit, modelId, queryVector, paperId, sourceType),
        serializer = SearchResult.serializer(),
    )

    fun evidenceCreate(params: CreateEvidenceParams): EvidenceCardDto = call(
        method = "evidence.create",
        params = CoreContract.evidenceCreateParams(
            params.projectId, params.passageId, params.quote, params.note, params.tags,
        ),
        serializer = EvidenceCardDto.serializer(),
    )

    fun evidenceList(params: ListEvidenceParams): EvidenceListResult = call(
        method = "evidence.list",
        params = CoreContract.evidenceListParams(params.projectId, params.paperId, params.status, params.limit),
        serializer = EvidenceListResult.serializer(),
    )

    fun evidenceUpdate(params: UpdateEvidenceParams): EvidenceCardDto = call(
        method = "evidence.update",
        params = CoreContract.evidenceUpdateParams(params.projectId, params.id, params.note, params.tags),
        serializer = EvidenceCardDto.serializer(),
    )

    fun evidenceDelete(projectId: String, id: String): DeletedResult = call(
        method = "evidence.delete",
        params = CoreContract.evidenceIdParams(projectId, id),
        serializer = DeletedResult.serializer(),
    )

    fun evidenceRevalidate(projectId: String, id: String): EvidenceCardDto = call(
        method = "evidence.revalidate",
        params = CoreContract.evidenceIdParams(projectId, id),
        serializer = EvidenceCardDto.serializer(),
    )

    fun claimsCreate(params: CreateClaimParams): ClaimLinkDto = call(
        method = "claims.create",
        params = CoreContract.claimsCreateParams(
            projectId = params.projectId,
            draftId = params.draftId,
            sectionKey = params.sectionKey,
            blockIndex = params.blockIndex,
            claimText = params.claimText,
            passageId = params.passageId,
            evidenceCardId = params.evidenceCardId,
            relation = params.relation,
            score = params.score,
            modelId = params.modelId,
        ),
        serializer = ClaimLinkDto.serializer(),
    )

    fun claimsList(params: ListClaimsParams): ClaimsListResult = call(
        method = "claims.list",
        params = CoreContract.claimsListParams(params.projectId, params.draftId, params.status, params.limit),
        serializer = ClaimsListResult.serializer(),
    )

    fun claimsDecide(projectId: String, id: String, decision: String): ClaimLinkDto = call(
        method = "claims.decide",
        params = CoreContract.claimsDecideParams(projectId, id, decision),
        serializer = ClaimLinkDto.serializer(),
    )

    fun reviewRun(projectId: String, draftId: String? = null): ReviewResultDto = call(
        method = "review.run",
        params = CoreContract.reviewRunParams(projectId, draftId),
        serializer = ReviewResultDto.serializer(),
    )

    fun reviewDecide(
        projectId: String,
        fingerprint: String,
        disposition: String,
        note: String? = null,
    ): ReviewDecisionDto = call(
        method = "review.decide",
        params = CoreContract.reviewDecideParams(projectId, fingerprint, disposition, note),
        serializer = ReviewDecisionDto.serializer(),
    )

    fun modelsProfilesGet(): ProfilesResult = call(
        method = "models.profiles.get",
        serializer = ProfilesResult.serializer(),
    )

    fun modelsProfileSave(params: SaveProfileParams): ModelProfile = call(
        method = "models.profiles.save",
        params = CoreContract.profilesSaveParams(params),
        serializer = SaveProfileResult.serializer(),
    ).profile

    fun modelsProfileDelete(id: String): DeletedResult = call(
        method = "models.profiles.delete",
        params = CoreContract.profileDeleteParams(id),
        serializer = DeletedResult.serializer(),
    )

    /** M9 follow-up: accept/reject a pending suggestion; returns the updated suggestion and draft. */
    fun editorDecide(
        projectId: String,
        draftId: String?,
        suggestionId: String,
        decision: String,
    ): EditorDecideResult = call(
        method = "editor.decide",
        params = CoreContract.editorDecideParams(projectId, draftId, suggestionId, decision),
        serializer = EditorDecideResult.serializer(),
    )

    // ── 0.23 discovery: campus calibration and persisted discovery reports ─────────────

    /** 0.23：校园站点适配器校准状态（只读）。旧内核返回 unknown_method/unsupported_method 时由 UI 忽略。 */
    fun campusCalibration(): CampusCalibrationResult = call(
        method = "campus.calibration",
        serializer = CampusCalibrationResult.serializer(),
    )

    /** 0.23：保存一份发现报告（检索/校园批量/AI 排序）；projectId 为空时不发送。 */
    fun saveDiscoveryReport(
        projectId: String?,
        kind: String,
        query: String,
        payload: JsonObject,
    ): DiscoveryReportSaveResult = call(
        method = "discover.report.save",
        params = DiscoveryParams.saveParams(projectId, kind, query, payload),
        serializer = DiscoveryReportSaveResult.serializer(),
    )

    /** 0.23：列出发现报告（newest first）；projectId 为空表示全部项目。 */
    fun listDiscoveryReports(
        projectId: String?,
        limit: Int = DiscoveryParams.DEFAULT_LIST_LIMIT,
    ): DiscoveryReportListResult = call(
        method = "discover.reports.list",
        params = DiscoveryParams.listParams(projectId, limit),
        serializer = DiscoveryReportListResult.serializer(),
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
