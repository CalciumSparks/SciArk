package com.sciark.android.data

/** `drafts.templates` 的界面状态；模板目录是内核级只读数据。 */
data class TemplatesUiState(
    val open: Boolean = false,
    val loading: Boolean = false,
    val loaded: Boolean = false,
    val error: String? = null,
    val templates: List<DraftTemplate> = emptyList(),
)

object WritingTemplates {
    /**
     * 用模板创建一份尚未落库的草稿：LaTeX 源码与章节标题都来自模板，
     * 章节正文为空，templateId 会随首次 `drafts.save` 一起写入。模板草稿标记为
     * dirty，保证用户选中后即使不再编辑也会被自动保存。
     */
    fun editorFrom(template: DraftTemplate): DraftEditorState {
        val titles = template.sectionTitles
            .map { it.trim() }
            .filter { it.isNotEmpty() }
        val sections = if (titles.isEmpty()) {
            listOf(WritingDrafts.blankSection(1))
        } else {
            titles.mapIndexed { index, title ->
                DraftSection(
                    key = "section-${index + 1}",
                    title = title,
                    content = "",
                )
            }
        }
        return DraftEditorState(
            title = WritingDrafts.BLANK_TITLE,
            sections = sections,
            latexSource = template.latexSource,
            templateId = template.id.ifBlank { null },
            mode = DraftEditorMode.LATEX,
            selectedSection = 0,
            dirty = true,
        )
    }

    fun languageLabel(language: String): String = if (language == "zh") "中文" else "英文"

    fun templateName(templateId: String?, templates: List<DraftTemplate>): String {
        if (templateId.isNullOrBlank()) return "空白草稿"
        return templates.firstOrNull { it.id == templateId }?.name ?: templateId
    }
}
