package com.sciark.android.data

/**
 * Pure editing model for the 0.22 structured draft editor (成稿).
 *
 * The [DocumentEnvelope] from core is the persisted snapshot. Local fields may run ahead of
 * [persistedTitle]/[persistedSections] while edits wait for debounce; [dirty] is derived from
 * that difference so a successful save never clears newer keystrokes.
 */
data class CompanionDocumentState(
    val id: String = "",
    val title: String = "未命名文稿",
    val sections: List<DraftSection> = listOf(DraftSection("section-1", "第 1 节", "")),
    val latexSource: String = "",
    val templateId: String? = null,
    val revision: Int = 0,
    val headRevisionId: String? = null,
    val mode: String = "structured",
    val createdAt: String = "",
    val updatedAt: String = "",
    val persistedTitle: String = "未命名文稿",
    val persistedSections: Map<String, String> = linkedMapOf("section-1" to ""),
    val persistedSectionTitles: Map<String, String> = linkedMapOf("section-1" to "第 1 节"),
    val persistedLatexSource: String = "",
    val isNew: Boolean = true,
    val selectedSectionKey: String? = "section-1",
    val saving: Boolean = false,
    val autosavePending: Boolean = false,
    val saveError: String? = null,
    val saveNotice: String? = null,
    val lastSavedAt: String = "",
    val conflictCurrentRevision: Int? = null,
) {
    fun selectedSection(): DraftSection? =
        sections.firstOrNull { it.key == selectedSectionKey } ?: sections.firstOrNull()

    val dirtySections: List<DraftSection>
        get() = sections.filter { section ->
            persistedSections[section.key] != section.content ||
                persistedSectionTitles[section.key] != section.title
        }

    val structureDirty: Boolean
        get() = sections.map { it.key } != persistedSections.keys.toList()

    val dirty: Boolean
        get() = title.trim() != persistedTitle ||
            latexSource != persistedLatexSource || structureDirty || dirtySections.isNotEmpty()

    /** New/unsaved documents must be created with document.apply; existing ones only for structural edits. */
    val requiresApply: Boolean
        get() = dirty && (isNew || title.trim() != persistedTitle ||
            latexSource != persistedLatexSource || structureDirty)
}

sealed interface DocumentSaveAction {
    val baseRevision: Int

    data class Apply(
        val title: String,
        val sections: List<DraftSection>,
        val latexSource: String,
        val templateId: String?,
        override val baseRevision: Int,
    ) : DocumentSaveAction

    data class Patch(
        val sectionKey: String,
        val title: String?,
        val content: String,
        override val baseRevision: Int,
    ) : DocumentSaveAction
}

object CompanionDocumentRules {
    const val AUTOSAVE_DEBOUNCE_MS: Long = 900L

    fun blank(): CompanionDocumentState = CompanionDocumentState()

    fun fromEnvelope(
        envelope: DocumentEnvelope,
        selectedKey: String? = null,
    ): CompanionDocumentState {
        val sections = envelope.sections
        val persistedContents = linkedMapOf<String, String>()
        val persistedTitles = linkedMapOf<String, String>()
        sections.forEach { section ->
            persistedContents[section.key] = section.content
            persistedTitles[section.key] = section.title
        }
        val selected = selectedKey?.takeIf { key -> sections.any { it.key == key } }
            ?: sections.firstOrNull()?.key
        return CompanionDocumentState(
            id = envelope.id,
            title = envelope.title,
            sections = sections,
            latexSource = envelope.latexSource,
            templateId = envelope.templateId,
            revision = envelope.revision,
            headRevisionId = envelope.headRevisionId,
            mode = envelope.mode,
            createdAt = envelope.createdAt,
            updatedAt = envelope.updatedAt,
            persistedTitle = envelope.title,
            persistedSections = persistedContents,
            persistedSectionTitles = persistedTitles,
            persistedLatexSource = envelope.latexSource,
            isNew = envelope.id.isBlank(),
            selectedSectionKey = selected,
            lastSavedAt = envelope.updatedAt,
        )
    }

    fun withTitle(state: CompanionDocumentState, title: String): CompanionDocumentState =
        state.copy(title = title, saveError = null, saveNotice = null)

    fun withSectionContent(
        state: CompanionDocumentState,
        key: String,
        content: String,
    ): CompanionDocumentState {
        if (state.sections.none { it.key == key }) return state
        return state.copy(
            sections = state.sections.map { section ->
                if (section.key == key) section.copy(content = content, wordCount = null) else section
            },
            saveError = null,
            saveNotice = null,
        )
    }

    fun withSectionTitle(
        state: CompanionDocumentState,
        key: String,
        title: String,
    ): CompanionDocumentState {
        if (state.sections.none { it.key == key }) return state
        return state.copy(
            sections = state.sections.map { section ->
                if (section.key == key) section.copy(title = title) else section
            },
            saveError = null,
            saveNotice = null,
        )
    }

    fun selectSection(state: CompanionDocumentState, key: String): CompanionDocumentState =
        if (state.sections.any { it.key == key }) state.copy(selectedSectionKey = key) else state

    fun addSection(state: CompanionDocumentState): CompanionDocumentState {
        val used = state.sections.mapTo(mutableSetOf()) { it.key }
        var ordinal = state.sections.size + 1
        while ("section-$ordinal" in used) ordinal += 1
        val key = "section-$ordinal"
        val section = DraftSection(key = key, title = "第 $ordinal 节", content = "")
        return state.copy(
            sections = state.sections + section,
            selectedSectionKey = key,
            saveError = null,
            saveNotice = null,
        )
    }

    /**
     * Chooses the next CAS save. Title/latex/section-set changes need document.apply;
     * ordinary text autosave uses document.patchSection for exactly one dirty section at a time.
     */
    fun nextSaveAction(state: CompanionDocumentState): DocumentSaveAction? {
        if (!state.dirty) return null
        if (state.requiresApply) {
            return DocumentSaveAction.Apply(
                title = state.title.trim().ifEmpty { "未命名文稿" },
                sections = state.sections.map { it.copy(wordCount = null) },
                latexSource = state.latexSource,
                templateId = state.templateId,
                baseRevision = if (state.isNew) 0 else state.revision,
            )
        }
        val section = state.dirtySections.firstOrNull() ?: return null
        val titleChanged = state.persistedSectionTitles[section.key] != section.title
        return DocumentSaveAction.Patch(
            sectionKey = section.key,
            title = section.title.takeIf { titleChanged },
            content = section.content,
            baseRevision = state.revision,
        )
    }

    /**
     * Merges a saved envelope into local state. Fields edited again while the request was in
     * flight stay ahead of the persisted snapshot (dirty remains true) and are saved next.
     */
    fun applySaved(
        state: CompanionDocumentState,
        sent: CompanionDocumentState,
        envelope: DocumentEnvelope,
        keepSaving: Boolean = false,
        notice: String? = null,
    ): CompanionDocumentState {
        val server = fromEnvelope(envelope, state.selectedSectionKey)
        val sentByKey = sent.sections.associateBy { it.key }
        val sentTitle = sent.title.trim().ifEmpty { "未命名文稿" }
        val localTitle = state.title.trim().ifEmpty { "未命名文稿" }
        val mergedTitle = if (localTitle != sentTitle) state.title else server.title
        val serverByKey = server.sections.associateBy { it.key }
        val mergedSections = mutableListOf<DraftSection>()
        server.sections.forEach { serverSection ->
            val local = state.sections.firstOrNull { it.key == serverSection.key }
            val sentSection = sentByKey[serverSection.key]
            val editedMeanwhile = local != null && sentSection != null &&
                (local.content != sentSection.content || local.title != sentSection.title)
            mergedSections += if (editedMeanwhile) local!!.copy(wordCount = null) else serverSection
        }
        // A section added while a save was in flight is not on the server yet; keep it locally.
        state.sections.forEach { local ->
            if (local.key !in serverByKey && sentByKey[local.key] == null) {
                mergedSections += local
            }
        }
        val selected = state.selectedSectionKey?.takeIf { key -> mergedSections.any { it.key == key } }
            ?: mergedSections.firstOrNull()?.key
        val quick = state.copy(
            id = server.id,
            title = mergedTitle,
            sections = mergedSections,
            latexSource = if (state.latexSource != sent.latexSource) state.latexSource else server.latexSource,
            templateId = server.templateId ?: state.templateId,
            revision = server.revision,
            headRevisionId = server.headRevisionId,
            mode = server.mode,
            createdAt = server.createdAt,
            updatedAt = server.updatedAt,
            persistedTitle = server.persistedTitle,
            persistedSections = server.persistedSections,
            persistedSectionTitles = server.persistedSectionTitles,
            persistedLatexSource = server.persistedLatexSource,
            isNew = server.isNew,
            selectedSectionKey = selected,
            saving = keepSaving,
            autosavePending = false,
            saveError = null,
            saveNotice = notice ?: state.saveNotice,
            lastSavedAt = server.updatedAt.ifBlank { state.lastSavedAt },
            conflictCurrentRevision = null,
        )
        return quick
    }
}
