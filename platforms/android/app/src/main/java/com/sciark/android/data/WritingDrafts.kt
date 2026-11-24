package com.sciark.android.data

/**
 * 写作舱（M3 基础）的界面状态与纯函数。
 *
 * 这里不依赖 Android / Compose / 协程，草稿编辑逻辑可以单独测试；
 * 真正的持久化由 [ProjectRepository.saveDraft] → 共享内核 SQLite 完成。
 */
enum class DraftEditorMode(val label: String) {
    /** 主编辑模式：直接编辑 LaTeX 源码，M3.1 再提供排版预览。 */
    LATEX("LaTeX 源码"),

    /** 分节正文编辑；适合不熟悉 LaTeX 的作者，与源码共用同一份草稿。 */
    SECTION("章节内容"),
}

/** 当前打开的草稿工作副本；dirty 表示还有未保存的修改。 */
data class DraftEditorState(
    val id: String? = null,
    val title: String = "",
    val sections: List<DraftSection> = emptyList(),
    val latexSource: String = "",
    /** LaTeX 编辑器的当前选区；引用插入严格使用这份位置。 */
    val latexSelectionStart: Int = 0,
    val latexSelectionEnd: Int = 0,
    val templateId: String? = null,
    val createdAt: String = "",
    val updatedAt: String = "",
    val mode: DraftEditorMode = DraftEditorMode.LATEX,
    val selectedSection: Int = 0,
    val dirty: Boolean = false,
)

/** 写作舱的完整界面状态；与 AppUiState 中的其他模块并列。 */
data class WritingUiState(
    val projectId: String = "",
    val drafts: List<DraftSummary> = emptyList(),
    val listLoading: Boolean = false,
    val listLoaded: Boolean = false,
    val listError: String? = null,
    val documentLoading: Boolean = false,
    val documentError: String? = null,
    val editor: DraftEditorState? = null,
    val saving: Boolean = false,
    val saveError: String? = null,
    val lastSavedAt: String = "",
    /** M3.2：2 秒防抖自动保存的待处理/最近一次成功状态。 */
    val autosave: AutosaveUiState = AutosaveUiState(),
    /** M3.2：`drafts.templates` 的内置模板目录与选择器开关。 */
    val templates: TemplatesUiState = TemplatesUiState(),
    /** M3.2：`drafts.versions/snapshot/restore` 的版本历史对话框状态。 */
    val versions: VersionsUiState = VersionsUiState(),
    /** M3.2：`papers.list` + `papers.bibtex` 的引用插入面板。 */
    val citations: CitationUiState = CitationUiState(),
    /** 恢复历史版本期间禁止自动保存、保存与切换，避免覆盖恢复结果。 */
    val restoring: Boolean = false,
    /** M3.1 桌面端排版能力；来自 `latex.status`，绝不伪造可用状态。 */
    val typeset: TypesetUiState = TypesetUiState(),
    /** M3.3 Android 原生 PDF（非 LaTeX）导出状态；与桌面端排版分开呈现。 */
    val nativeTypeset: com.sciark.android.typeset.NativeTypesetUiState =
        com.sciark.android.typeset.NativeTypesetUiState(),
    /** M3.4 `drafts.bibliography` + `drafts.renumberCitations` 的参考文献面板。 */
    val bibliography: BibliographyUiState = BibliographyUiState(),
)

/**
 * CJK 感知的字数统计：中日韩表意文字逐字计数，拉丁字母/数字按词计数。
 * 与内核 0.4 的 wordCount 规则保持同一口径，用于编辑中的即时显示。
 */
object WritingText {
    fun wordCount(text: String): Int {
        var count = 0
        var inLatinWord = false
        for (ch in text) {
            when {
                isCjk(ch) -> {
                    count += 1
                    inLatinWord = false
                }

                ch.isLetterOrDigit() -> {
                    if (!inLatinWord) count += 1
                    inLatinWord = true
                }

                // 词内撇号/连字符不断词，例如 don't、native-core。
                ch == '\'' || ch == '’' || ch == '-' -> Unit

                else -> inLatinWord = false
            }
        }
        return count
    }

    private fun isCjk(ch: Char): Boolean {
        val code = ch.code
        return code in 0x3400..0x4DBF ||
            code in 0x4E00..0x9FFF ||
            code in 0xF900..0xFAFF ||
            code in 0x3040..0x30FF // 日文假名按字计数
    }
}

object WritingDrafts {
    const val BLANK_TITLE: String = "未命名文稿"

    fun blankSection(index: Int): DraftSection = DraftSection(
        key = "section-$index",
        title = "第 $index 节",
        content = "",
    )

    /** 空项目打开写作舱时的本地空白草稿；首次保存时由内核生成 id 与时间戳。 */
    fun blankDraft(): DraftEditorState = DraftEditorState(
        title = BLANK_TITLE,
        sections = listOf(blankSection(1)),
        mode = DraftEditorMode.LATEX,
    )

    fun fromDocument(
        document: DraftDocument,
        mode: DraftEditorMode = DraftEditorMode.LATEX,
        selectedSection: Int = 0,
        latexSelectionStart: Int = 0,
        latexSelectionEnd: Int = 0,
    ): DraftEditorState = DraftEditorState(
        id = document.id.ifBlank { null },
        title = document.title,
        sections = document.sections,
        latexSource = document.latexSource,
        latexSelectionStart = latexSelectionStart.coerceIn(0, document.latexSource.length),
        latexSelectionEnd = latexSelectionEnd.coerceIn(0, document.latexSource.length),
        templateId = document.templateId,
        createdAt = document.createdAt,
        updatedAt = document.updatedAt,
        mode = mode,
        selectedSection = selectedSection.coerceIn(
            0,
            (document.sections.size - 1).coerceAtLeast(0),
        ),
        dirty = false,
    )

    fun withTitle(editor: DraftEditorState, title: String): DraftEditorState =
        editor.copy(title = title, dirty = true)

    fun withLatexSource(editor: DraftEditorState, source: String): DraftEditorState =
        editor.copy(
            latexSource = source,
            latexSelectionStart = editor.latexSelectionStart.coerceIn(0, source.length),
            latexSelectionEnd = editor.latexSelectionEnd.coerceIn(0, source.length),
            dirty = true,
        )

    fun withLatexSelection(
        editor: DraftEditorState,
        start: Int,
        end: Int,
    ): DraftEditorState = editor.copy(
        latexSelectionStart = start.coerceIn(0, editor.latexSource.length),
        latexSelectionEnd = end.coerceIn(0, editor.latexSource.length),
    )

    fun withMode(editor: DraftEditorState, mode: DraftEditorMode): DraftEditorState =
        editor.copy(mode = mode)

    fun withSelectedSection(editor: DraftEditorState, index: Int): DraftEditorState =
        editor.copy(selectedSection = index.coerceIn(0, lastSectionIndex(editor)))

    fun withSectionContent(
        editor: DraftEditorState,
        index: Int,
        content: String,
    ): DraftEditorState {
        if (index !in editor.sections.indices) return editor
        val sections = editor.sections.toMutableList()
        sections[index] = sections[index].copy(content = content, wordCount = null)
        return editor.copy(sections = sections, dirty = true)
    }

    fun withSectionTitle(
        editor: DraftEditorState,
        index: Int,
        title: String,
    ): DraftEditorState {
        if (index !in editor.sections.indices) return editor
        val sections = editor.sections.toMutableList()
        sections[index] = sections[index].copy(title = title)
        return editor.copy(sections = sections, dirty = true)
    }

    /** 新增一节并切换过去；key 保证在当前草稿内唯一。 */
    fun addSection(editor: DraftEditorState): DraftEditorState {
        val usedKeys = editor.sections.mapTo(mutableSetOf()) { it.key }
        var ordinal = editor.sections.size + 1
        while ("section-$ordinal" in usedKeys) ordinal += 1
        val section = blankSection(ordinal)
        return editor.copy(
            sections = editor.sections + section,
            selectedSection = editor.sections.size,
            mode = DraftEditorMode.SECTION,
            dirty = true,
        )
    }

    fun lastSectionIndex(editor: DraftEditorState): Int =
        (editor.sections.size - 1).coerceAtLeast(0)

    fun selectedSection(editor: DraftEditorState): DraftSection? =
        editor.sections.getOrNull(editor.selectedSection.coerceIn(0, lastSectionIndex(editor)))

    /**
     * 编辑中显示的正文字数：只统计章节正文，与内核一致；LaTeX 源码不计入。
     * 内核返回的 section.wordCount 优先，正在编辑的章节（wordCount 已清空）用本地同一口径估算。
     */
    fun totalWordCount(editor: DraftEditorState): Int =
        editor.sections.sumOf { section ->
            section.wordCount?.takeIf { it >= 0 } ?: WritingText.wordCount(section.content)
        }

    /** 保存载荷：清理纯空白标题，并让内核重算每节 wordCount。 */
    fun toSaveRequest(editor: DraftEditorState): DraftSaveRequest = DraftSaveRequest(
        id = editor.id,
        title = editor.title.trim().ifEmpty { BLANK_TITLE },
        sections = editor.sections.map { section ->
            DraftSection(
                key = section.key,
                title = section.title,
                content = section.content,
                wordCount = null,
            )
        },
        latexSource = editor.latexSource,
        templateId = editor.templateId,
    )

    /** 保存成功后由内核返回的草稿生成列表摘要（字数采用内核重算结果）。 */
    fun summaryOf(document: DraftDocument): DraftSummary = DraftSummary(
        id = document.id,
        title = document.title,
        updatedAt = document.updatedAt,
        templateId = document.templateId,
        wordCount = documentWordCount(document),
        sectionCount = document.sections.size,
    )

    fun documentWordCount(document: DraftDocument): Int =
        document.sections.sumOf { section ->
            section.wordCount?.takeIf { it >= 0 } ?: WritingText.wordCount(section.content)
        }

    /** 新保存的草稿移到列表首位，模拟内核的 newest-first 排序。 */
    fun upsertSummary(
        drafts: List<DraftSummary>,
        summary: DraftSummary,
    ): List<DraftSummary> {
        if (summary.id.isEmpty()) return drafts
        return listOf(summary) + drafts.filterNot { it.id == summary.id }
    }

    /** 保存后把内核返回的时间戳/字数合并回工作副本，保留编辑模式、选中节与光标。 */
    fun applySaved(editor: DraftEditorState, document: DraftDocument): DraftEditorState =
        fromDocument(
            document = document,
            mode = editor.mode,
            selectedSection = editor.selectedSection,
            latexSelectionStart = editor.latexSelectionStart,
            latexSelectionEnd = editor.latexSelectionEnd,
        )
}
