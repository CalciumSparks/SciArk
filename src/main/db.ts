import { DatabaseSync, type StatementSync } from 'node:sqlite'
import { randomUUID } from 'node:crypto'
import type {
  Activity,
  AnalysisRecord,
  AppSettings,
  ChartArtifact,
  ChartSpec,
  DashboardSummary,
  DataRow,
  Dataset,
  DatasetColumn,
  Draft,
  DraftSection,
  DraftVersion,
  EvolvedSkillDocument,
  EvolutionLearnInput,
  EvolutionSnapshot,
  ExperimentPlan,
  ImportRecord,
  LearnedExperience,
  Note,
  Paper,
  PaperTemplate,
  PaperTemplatePlan,
  PaperTemplateSection,
  Project,
  ProjectSnapshotData,
  ProjectStage,
  RawSearchResult,
  ReadingStatus,
  ResearchType,
  SearchHistoryEntry,
  SnapshotImportResult,
  WorkflowRun
} from '../shared/types'
import { defaultSkippedStages, normalizeSkippedStages } from '../shared/researchRoute'

type Row = Record<string, unknown>

function text(value: unknown, fallback = ''): string {
  return typeof value === 'string' ? value : fallback
}

function num(value: unknown, fallback = 0): number {
  return typeof value === 'number' && Number.isFinite(value) ? value : fallback
}

function numOrNull(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null
}

function bool(value: unknown): boolean {
  return value === 1 || value === true
}

function json<T>(value: unknown, fallback: T): T {
  if (typeof value !== 'string' || !value) return fallback
  try {
    return JSON.parse(value) as T
  } catch {
    return fallback
  }
}

function now(): string {
  return new Date().toISOString()
}

function normalizeTitle(title: string): string {
  return title
    .toLowerCase()
    .replace(/[\s\u3000]+/g, ' ')
    .replace(/[^\p{L}\p{N} ]/gu, '')
    .trim()
}

function charCount(content: string): number {
  return content.replace(/\s/g, '').length
}

export interface CreateProjectInput {
  title: string
  field?: string
  question?: string
  summary?: string
  researchType?: ResearchType
  skippedStages?: ProjectStage[]
  stage?: ProjectStage
  filePath?: string | null
  createdAt?: string
  id?: string
}

export interface AddPaperOptions {
  projectId: string
}

export class SciArkDB {
  private db: DatabaseSync
  readonly path: string

  constructor(path: string) {
    this.path = path
    this.db = new DatabaseSync(path)
    this.db.exec('PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;')
    this.migrate()
  }

  close(): void {
    try {
      this.db.close()
    } catch {
      // already closed
    }
  }

  private migrate(): void {
    this.db.exec(`
      CREATE TABLE IF NOT EXISTS meta (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
      );

      CREATE TABLE IF NOT EXISTS projects (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        field TEXT NOT NULL DEFAULT '',
        question TEXT NOT NULL DEFAULT '',
        summary TEXT NOT NULL DEFAULT '',
        stage TEXT NOT NULL DEFAULT 'question',
        research_type TEXT NOT NULL DEFAULT 'empirical',
        skipped_stages TEXT NOT NULL DEFAULT '[]',
        file_path TEXT,
        color TEXT NOT NULL DEFAULT '#244D40',
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        archived INTEGER NOT NULL DEFAULT 0
      );

      CREATE TABLE IF NOT EXISTS papers (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        authors TEXT NOT NULL DEFAULT '[]',
        year INTEGER,
        venue TEXT NOT NULL DEFAULT '',
        doi TEXT,
        abstract TEXT NOT NULL DEFAULT '',
        url TEXT,
        pdf_url TEXT,
        source TEXT NOT NULL DEFAULT 'manual',
        citation_count INTEGER,
        open_access INTEGER NOT NULL DEFAULT 0,
        tags TEXT NOT NULL DEFAULT '[]',
        notes TEXT NOT NULL DEFAULT '',
        reading_status TEXT NOT NULL DEFAULT 'unread',
        starred INTEGER NOT NULL DEFAULT 0,
        metadata TEXT NOT NULL DEFAULT '{}',
        full_text TEXT NOT NULL DEFAULT '',
        added_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_papers_project ON papers(project_id, added_at DESC);
      CREATE INDEX IF NOT EXISTS idx_papers_doi ON papers(project_id, doi);

      CREATE TABLE IF NOT EXISTS search_history (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        query TEXT NOT NULL,
        sources TEXT NOT NULL DEFAULT '[]',
        result_count INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_search_history_project ON search_history(project_id, created_at DESC);

      CREATE TABLE IF NOT EXISTS datasets (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        file_name TEXT NOT NULL DEFAULT '',
        columns TEXT NOT NULL DEFAULT '[]',
        rows TEXT NOT NULL DEFAULT '[]',
        row_count INTEGER NOT NULL DEFAULT 0,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_datasets_project ON datasets(project_id, updated_at DESC);

      CREATE TABLE IF NOT EXISTS analyses (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        dataset_id TEXT NOT NULL REFERENCES datasets(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        kind TEXT NOT NULL,
        config TEXT NOT NULL DEFAULT '{}',
        results TEXT NOT NULL DEFAULT '{}',
        created_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_analyses_project ON analyses(project_id, created_at DESC);

      CREATE TABLE IF NOT EXISTS charts (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        dataset_id TEXT NOT NULL REFERENCES datasets(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        chart_type TEXT NOT NULL,
        spec TEXT NOT NULL DEFAULT '{}',
        caption TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_charts_project ON charts(project_id, updated_at DESC);

      CREATE TABLE IF NOT EXISTS experiments (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'draft',
        content TEXT NOT NULL DEFAULT '{}',
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_experiments_project ON experiments(project_id, updated_at DESC);

      CREATE TABLE IF NOT EXISTS drafts (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        sections TEXT NOT NULL DEFAULT '[]',
        template_id TEXT,
        template_name TEXT,
        template_plan TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_drafts_project ON drafts(project_id, updated_at DESC);

      CREATE TABLE IF NOT EXISTS draft_versions (
        id TEXT PRIMARY KEY,
        draft_id TEXT NOT NULL REFERENCES drafts(id) ON DELETE CASCADE,
        label TEXT NOT NULL,
        sections TEXT NOT NULL DEFAULT '[]',
        template_id TEXT,
        template_name TEXT,
        template_plan TEXT,
        created_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_draft_versions_draft ON draft_versions(draft_id, created_at DESC);

      CREATE TABLE IF NOT EXISTS notes (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        content TEXT NOT NULL DEFAULT '',
        tags TEXT NOT NULL DEFAULT '[]',
        source_type TEXT NOT NULL DEFAULT 'note',
        source_id TEXT,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_notes_project ON notes(project_id, updated_at DESC);

      CREATE TABLE IF NOT EXISTS activities (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        kind TEXT NOT NULL,
        title TEXT NOT NULL,
        detail TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_activities_project ON activities(project_id, created_at DESC);

      CREATE TABLE IF NOT EXISTS workflow_runs (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        kind TEXT NOT NULL,
        title TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'running',
        input TEXT NOT NULL DEFAULT '{}',
        steps TEXT NOT NULL DEFAULT '[]',
        output TEXT NOT NULL DEFAULT '',
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_workflows_project ON workflow_runs(project_id, created_at DESC);

      CREATE TABLE IF NOT EXISTS learned_experiences (
        id TEXT PRIMARY KEY,
        agent_id TEXT NOT NULL,
        lesson TEXT NOT NULL,
        lesson_key TEXT NOT NULL,
        context TEXT NOT NULL DEFAULT '',
        signal TEXT NOT NULL DEFAULT 'accepted',
        accepted_count INTEGER NOT NULL DEFAULT 0,
        rejected_count INTEGER NOT NULL DEFAULT 0,
        before_hits INTEGER,
        after_hits INTEGER,
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL,
        UNIQUE(agent_id, lesson_key)
      );
      CREATE INDEX IF NOT EXISTS idx_experiences_agent ON learned_experiences(agent_id, updated_at DESC);

      CREATE TABLE IF NOT EXISTS paper_templates (
        id TEXT PRIMARY KEY,
        project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        name TEXT NOT NULL,
        file_name TEXT NOT NULL,
        format TEXT NOT NULL,
        title TEXT NOT NULL,
        sections TEXT NOT NULL DEFAULT '[]',
        created_at TEXT NOT NULL,
        updated_at TEXT NOT NULL
      );
      CREATE INDEX IF NOT EXISTS idx_templates_project ON paper_templates(project_id, updated_at DESC);
    `)

    // SQLite migrations: keep existing drafts working when template bindings
    // are introduced after the initial schema.
    const draftColumns = this.queryAll('PRAGMA table_info(drafts)').map((row) => text(row.name))
    for (const [column, type] of [
      ['template_id', 'TEXT'],
      ['template_name', 'TEXT'],
      ['template_plan', 'TEXT']
    ] as const) {
      if (!draftColumns.includes(column)) this.db.exec(`ALTER TABLE drafts ADD COLUMN ${column} ${type}`)
    }
    const versionColumns = this.queryAll('PRAGMA table_info(draft_versions)').map((row) => text(row.name))
    for (const [column, type] of [
      ['template_id', 'TEXT'],
      ['template_name', 'TEXT'],
      ['template_plan', 'TEXT']
    ] as const) {
      if (!versionColumns.includes(column)) this.db.exec(`ALTER TABLE draft_versions ADD COLUMN ${column} ${type}`)
    }

    // Projects gained a research type and an explicit list of skipped stages so
    // non-experimental studies (e.g. literature reviews) are not forced through
    // the experiment-design / data-collection waypoints.
    const projectColumns = this.queryAll('PRAGMA table_info(projects)').map((row) => text(row.name))
    for (const [column, type] of [
      ['research_type', "TEXT NOT NULL DEFAULT 'empirical'"],
      ['skipped_stages', "TEXT NOT NULL DEFAULT '[]'"],
      ['file_path', 'TEXT']
    ] as const) {
      if (!projectColumns.includes(column)) this.db.exec(`ALTER TABLE projects ADD COLUMN ${column} ${type}`)
    }
  }

  private exec(sql: string, ...params: (string | number | null)[]): void {
    this.db.prepare(sql).run(...params)
  }

  private queryOne(sql: string, ...params: (string | number | null)[]): Row | undefined {
    return this.db.prepare(sql).get(...params) as Row | undefined
  }

  private queryAll(sql: string, ...params: (string | number | null)[]): Row[] {
    return this.db.prepare(sql).all(...params) as Row[]
  }

  private mapProject(row: Row): Project {
    return {
      id: text(row.id),
      title: text(row.title),
      field: text(row.field),
      question: text(row.question),
      summary: text(row.summary),
      stage: text(row.stage, 'question') as ProjectStage,
      researchType: text(row.research_type, 'empirical') as ResearchType,
      skippedStages: normalizeSkippedStages(json<unknown>(row.skipped_stages, [])),
      filePath: (row.file_path as string | null) || null,
      color: text(row.color, '#244D40'),
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at),
      archived: bool(row.archived)
    }
  }

  /** Copy one project's rows from another SciArk database (used by migration). */
  copyProjectRowsFrom(legacyPath: string, projectId: string): void {
    const quoted = legacyPath.replace(/'/g, "''")
    const id = projectId.replace(/'/g, "''")
    this.db.exec(`ATTACH DATABASE '${quoted}' AS legacy`)
    try {
      const tables = [
        'papers',
        'datasets',
        'analyses',
        'charts',
        'experiments',
        'drafts',
        'notes',
        'paper_templates',
        'workflow_runs',
        'search_history',
        'activities'
      ]
      for (const table of tables) {
        this.db.exec(`INSERT OR IGNORE INTO main.${table} SELECT * FROM legacy.${table} WHERE project_id = '${id}'`)
      }
      this.db.exec(
        `INSERT OR IGNORE INTO main.draft_versions SELECT * FROM legacy.draft_versions WHERE draft_id IN (SELECT id FROM legacy.drafts WHERE project_id = '${id}')`
      )
    } finally {
      this.db.exec('DETACH DATABASE legacy')
    }
  }

  private mapPaper(row: Row): Paper {
    return {
      id: text(row.id),
      projectId: text(row.project_id),
      title: text(row.title),
      authors: json<string[]>(row.authors, []),
      year: numOrNull(row.year),
      venue: text(row.venue),
      doi: (row.doi as string | null) || null,
      abstract: text(row.abstract),
      url: (row.url as string | null) || null,
      pdfUrl: (row.pdf_url as string | null) || null,
      source: text(row.source, 'manual') as Paper['source'],
      citationCount: numOrNull(row.citation_count),
      openAccess: bool(row.open_access),
      tags: json<string[]>(row.tags, []),
      notes: text(row.notes),
      readingStatus: text(row.reading_status, 'unread') as ReadingStatus,
      starred: bool(row.starred),
      metadata: json<Record<string, unknown>>(row.metadata, {}),
      fullText: text(row.full_text),
      addedAt: text(row.added_at),
      updatedAt: text(row.updated_at)
    }
  }

  private mapDataset(row: Row, includeRows = false): Dataset {
    return {
      id: text(row.id),
      projectId: text(row.project_id),
      name: text(row.name),
      fileName: text(row.file_name),
      columns: json<DatasetColumn[]>(row.columns, []),
      rows: includeRows ? json<DataRow[]>(row.rows, []) : [],
      rowCount: num(row.row_count),
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at)
    }
  }

  private mapChart(row: Row): ChartArtifact {
    return {
      id: text(row.id),
      projectId: text(row.project_id),
      datasetId: text(row.dataset_id),
      title: text(row.title),
      chartType: text(row.chart_type, 'bar') as ChartArtifact['chartType'],
      spec: json<ChartSpec>(row.spec, {} as ChartSpec),
      caption: text(row.caption),
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at)
    }
  }

  private mapExperiment(row: Row): ExperimentPlan {
    const content = json<ExperimentPlan>(row.content, {} as ExperimentPlan)
    return {
      ...content,
      id: text(row.id),
      projectId: text(row.project_id),
      title: text(row.title),
      status: text(row.status, 'draft') as ExperimentPlan['status'],
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at)
    }
  }

  private mapDraft(row: Row): Draft {
    return {
      id: text(row.id),
      projectId: text(row.project_id),
      title: text(row.title),
      sections: json<DraftSection[]>(row.sections, []),
      templateId: row.template_id ? text(row.template_id) : undefined,
      templateName: row.template_name ? text(row.template_name) : undefined,
      templatePlan: row.template_plan ? json<PaperTemplatePlan | undefined>(row.template_plan, undefined) : undefined,
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at)
    }
  }

  private mapNote(row: Row): Note {
    return {
      id: text(row.id),
      projectId: text(row.project_id),
      title: text(row.title),
      content: text(row.content),
      tags: json<string[]>(row.tags, []),
      sourceType: text(row.source_type, 'note') as Note['sourceType'],
      sourceId: (row.source_id as string | null) || null,
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at)
    }
  }

  private mapTemplate(row: Row): PaperTemplate {
    return {
      id: text(row.id),
      projectId: text(row.project_id),
      name: text(row.name),
      fileName: text(row.file_name),
      format: text(row.format, 'md') as PaperTemplate['format'],
      title: text(row.title),
      sections: json<PaperTemplateSection[]>(row.sections, []),
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at)
    }
  }

  private mapExperience(row: Row): LearnedExperience {
    return {
      id: text(row.id),
      agentId: text(row.agent_id, 'editor') as LearnedExperience['agentId'],
      lesson: text(row.lesson),
      context: text(row.context),
      signal: text(row.signal, 'accepted') as LearnedExperience['signal'],
      acceptedCount: num(row.accepted_count),
      rejectedCount: num(row.rejected_count),
      beforeHits: numOrNull(row.before_hits),
      afterHits: numOrNull(row.after_hits),
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at)
    }
  }

  private mapActivity(row: Row): Activity {
    return {
      id: text(row.id),
      projectId: text(row.project_id),
      kind: text(row.kind) as Activity['kind'],
      title: text(row.title),
      detail: text(row.detail),
      createdAt: text(row.created_at)
    }
  }

  private mapWorkflow(row: Row): WorkflowRun {
    return {
      id: text(row.id),
      projectId: text(row.project_id),
      kind: text(row.kind) as WorkflowRun['kind'],
      title: text(row.title),
      status: text(row.status, 'running') as WorkflowRun['status'],
      input: json<Record<string, unknown>>(row.input, {}),
      steps: json<WorkflowRun['steps']>(row.steps, []),
      output: text(row.output),
      createdAt: text(row.created_at),
      updatedAt: text(row.updated_at)
    }
  }

  addActivity(projectId: string, kind: Activity['kind'], title: string, detail = ''): Activity {
    const activity: Activity = { id: randomUUID(), projectId, kind, title, detail, createdAt: now() }
    this.exec(
      'INSERT INTO activities (id, project_id, kind, title, detail, created_at) VALUES (?, ?, ?, ?, ?, ?)',
      activity.id,
      activity.projectId,
      activity.kind,
      activity.title,
      activity.detail,
      activity.createdAt
    )
    return activity
  }

  listProjects(includeArchived = false): Project[] {
    const rows = this.queryAll(
      `SELECT * FROM projects ${includeArchived ? '' : 'WHERE archived = 0'} ORDER BY updated_at DESC`
    )
    return rows.map((row) => this.mapProject(row))
  }

  getProject(id: string): Project | null {
    const row = this.queryOne('SELECT * FROM projects WHERE id = ?', id)
    return row ? this.mapProject(row) : null
  }

  createProject(input: CreateProjectInput): Project {
    const stamp = now()
    const researchType: ResearchType = input.researchType ?? 'empirical'
    const skippedStages =
      input.skippedStages !== undefined
        ? normalizeSkippedStages(input.skippedStages)
        : defaultSkippedStages(researchType)
    const project: Project = {
      id: input.id ?? randomUUID(),
      title: input.title.trim() || '未命名研究',
      field: input.field?.trim() ?? '',
      question: input.question?.trim() ?? '',
      summary: input.summary?.trim() ?? '',
      stage: input.stage ?? (input.question ? 'literature' : 'question'),
      researchType,
      skippedStages,
      filePath: input.filePath ?? null,
      color: '#244D40',
      createdAt: input.createdAt ?? stamp,
      updatedAt: stamp,
      archived: false
    }
    this.exec(
      `INSERT INTO projects (id, title, field, question, summary, stage, research_type, skipped_stages, file_path, color, created_at, updated_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      project.id,
      project.title,
      project.field,
      project.question,
      project.summary,
      project.stage,
      project.researchType,
      JSON.stringify(project.skippedStages),
      project.filePath ?? null,
      project.color,
      project.createdAt,
      project.updatedAt
    )
    this.addActivity(project.id, 'project', '研究课题建立', project.title)
    return project
  }

  /** Open a .sciarkproj descriptor: reuse the project when its id already exists. */
  openProjectFromFile(project: Project, filePath: string): Project {
    const existing = this.getProject(project.id)
    if (existing) {
      return this.updateProject(existing.id, { ...project, filePath })
    }
    return this.createProject({
      id: project.id,
      title: project.title,
      field: project.field,
      question: project.question,
      summary: project.summary,
      stage: project.stage,
      researchType: project.researchType,
      skippedStages: project.skippedStages,
      filePath,
      createdAt: project.createdAt
    })
  }

  updateProject(id: string, patch: Partial<Project>): Project {
    const project = this.getProject(id)
    if (!project) throw new Error('项目不存在')
    const researchType = patch.researchType ?? project.researchType
    const skippedStages =
      patch.skippedStages !== undefined
        ? normalizeSkippedStages(patch.skippedStages)
        : patch.researchType && patch.researchType !== project.researchType
          ? defaultSkippedStages(researchType)
          : project.skippedStages
    const next: Project = {
      ...project,
      title: patch.title?.trim() || project.title,
      field: patch.field ?? project.field,
      question: patch.question ?? project.question,
      summary: patch.summary ?? project.summary,
      stage: patch.stage ?? project.stage,
      researchType,
      skippedStages,
      filePath: patch.filePath !== undefined ? patch.filePath : project.filePath,
      archived: patch.archived ?? project.archived,
      updatedAt: now()
    }
    this.exec(
      `UPDATE projects SET title=?, field=?, question=?, summary=?, stage=?, research_type=?, skipped_stages=?, file_path=?, archived=?, updated_at=? WHERE id=?`,
      next.title,
      next.field,
      next.question,
      next.summary,
      next.stage,
      next.researchType,
      JSON.stringify(next.skippedStages),
      next.filePath ?? null,
      next.archived ? 1 : 0,
      next.updatedAt,
      id
    )
    return next
  }

  deleteProject(id: string): void {
    this.exec('DELETE FROM projects WHERE id = ?', id)
  }

  listPapers(projectId: string): Paper[] {
    return this.queryAll('SELECT * FROM papers WHERE project_id = ? ORDER BY starred DESC, added_at DESC', projectId).map(
      (row) => this.mapPaper(row)
    )
  }

  allPapersForProject(projectId: string): Paper[] {
    return this.listPapers(projectId)
  }

  addPaperRecords(projectId: string, records: (RawSearchResult | ImportRecord)[]): { added: Paper[]; duplicates: number } {
    const existing = this.queryAll('SELECT id, doi, title FROM papers WHERE project_id = ?', projectId)
    const doiSet = new Set(existing.map((r) => text(r.doi).toLowerCase()).filter(Boolean))
    const titleSet = new Set(existing.map((r) => normalizeTitle(text(r.title))).filter(Boolean))
    const added: Paper[] = []
    let duplicates = 0
    const stamp = now()
    for (const record of records) {
      const title = (record.title || '').trim()
      if (!title) continue
      const doi = (record.doi || '').toLowerCase().trim() || null
      const titleKey = normalizeTitle(title)
      if ((doi && doiSet.has(doi)) || titleSet.has(titleKey)) {
        duplicates++
        continue
      }
      const paper: Paper = {
        id: randomUUID(),
        projectId,
        title,
        authors: Array.isArray(record.authors) ? record.authors.filter(Boolean) : [],
        year: record.year ?? null,
        venue: record.venue ?? '',
        doi,
        abstract: record.abstract ?? '',
        url: record.url ?? null,
        pdfUrl: record.pdfUrl ?? null,
        source: record.source ?? 'manual',
        citationCount: 'citationCount' in record ? (record.citationCount ?? null) : null,
        openAccess: Boolean(record.openAccess),
        tags: [],
        notes: '',
        readingStatus: 'unread',
        starred: false,
        metadata: record.metadata ?? {},
        fullText: '',
        addedAt: stamp,
        updatedAt: stamp
      }
      this.exec(
        `INSERT INTO papers (id, project_id, title, authors, year, venue, doi, abstract, url, pdf_url, source,
          citation_count, open_access, tags, notes, reading_status, starred, metadata, full_text, added_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        paper.id,
        projectId,
        paper.title,
        JSON.stringify(paper.authors),
        paper.year,
        paper.venue,
        paper.doi,
        paper.abstract,
        paper.url,
        paper.pdfUrl,
        paper.source,
        paper.citationCount,
        paper.openAccess ? 1 : 0,
        '[]',
        '',
        'unread',
        0,
        JSON.stringify(paper.metadata),
        '',
        stamp,
        stamp
      )
      doiSet.add(doi ?? '')
      titleSet.add(titleKey)
      added.push(paper)
    }
    if (added.length) {
      this.addActivity(projectId, 'paper', `收入 ${added.length} 篇文献`, added[0]?.title ?? '')
      this.touchProject(projectId)
    }
    return { added, duplicates }
  }

  addPaper(projectId: string, record: RawSearchResult): Paper | null {
    return this.addPaperRecords(projectId, [record]).added[0] ?? null
  }

  updatePaper(projectId: string, paperId: string, patch: Partial<Paper>): Paper {
    const row = this.queryOne('SELECT * FROM papers WHERE id = ? AND project_id = ?', paperId, projectId)
    if (!row) throw new Error('文献不存在')
    const current = this.mapPaper(row)
    const next: Paper = {
      ...current,
      tags: patch.tags ?? current.tags,
      notes: patch.notes ?? current.notes,
      readingStatus: patch.readingStatus ?? current.readingStatus,
      starred: patch.starred ?? current.starred,
      abstract: patch.abstract ?? current.abstract,
      fullText: patch.fullText ?? current.fullText,
      updatedAt: now()
    }
    this.exec(
      'UPDATE papers SET tags=?, notes=?, reading_status=?, starred=?, abstract=?, full_text=?, updated_at=? WHERE id=?',
      JSON.stringify(next.tags),
      next.notes,
      next.readingStatus,
      next.starred ? 1 : 0,
      next.abstract,
      next.fullText,
      next.updatedAt,
      paperId
    )
    this.touchProject(projectId)
    return next
  }

  deletePaper(projectId: string, paperId: string): void {
    this.exec('DELETE FROM papers WHERE id = ? AND project_id = ?', paperId, projectId)
    this.touchProject(projectId)
  }

  markAllPapersRead(projectId: string): void {
    this.exec("UPDATE papers SET reading_status='read', updated_at=? WHERE project_id=?", now(), projectId)
  }

  getPaperTitles(projectId: string): { id: string; title: string }[] {
    return this.queryAll('SELECT id, title FROM papers WHERE project_id = ?', projectId).map((r) => ({
      id: text(r.id),
      title: text(r.title)
    }))
  }

  addSearchHistory(projectId: string, query: string, sources: string[], resultCount: number): void {
    this.exec(
      'INSERT INTO search_history (id, project_id, query, sources, result_count, created_at) VALUES (?, ?, ?, ?, ?, ?)',
      randomUUID(),
      projectId,
      query,
      JSON.stringify(sources),
      resultCount,
      now()
    )
    this.addActivity(projectId, 'search', `检索：${query}`, `${resultCount} 条结果`)
  }

  listSearchHistory(projectId: string, limit = 8): SearchHistoryEntry[] {
    return this.queryAll('SELECT * FROM search_history WHERE project_id = ? ORDER BY created_at DESC LIMIT ?', projectId, limit).map(
      (row) => ({
        id: text(row.id),
        projectId: text(row.project_id),
        query: text(row.query),
        sources: json<string[]>(row.sources, []) as SearchHistoryEntry['sources'],
        resultCount: num(row.result_count),
        createdAt: text(row.created_at)
      })
    )
  }

  listDatasets(projectId: string): Dataset[] {
    return this.queryAll('SELECT * FROM datasets WHERE project_id = ? ORDER BY updated_at DESC', projectId).map((row) =>
      this.mapDataset(row)
    )
  }

  getDataset(projectId: string, id: string): Dataset | null {
    const row = this.queryOne('SELECT * FROM datasets WHERE id = ? AND project_id = ?', id, projectId)
    return row ? this.mapDataset(row, true) : null
  }

  saveDataset(
    projectId: string,
    input: Pick<Dataset, 'name' | 'fileName' | 'columns' | 'rows'>,
    id?: string
  ): Dataset {
    const stamp = now()
    const datasetId = id || randomUUID()
    const existing = id
      ? this.queryOne('SELECT created_at FROM datasets WHERE id=? AND project_id=?', id, projectId)
      : undefined
    if (existing) {
      this.exec(
        'UPDATE datasets SET name=?, file_name=?, columns=?, rows=?, row_count=?, updated_at=? WHERE id=? AND project_id=?',
        input.name,
        input.fileName,
        JSON.stringify(input.columns),
        JSON.stringify(input.rows),
        input.rows.length,
        stamp,
        datasetId,
        projectId
      )
      this.addActivity(projectId, 'dataset', `更新数据集：${input.name}`, `${input.rows.length} 行`)
    } else {
      this.exec(
        `INSERT INTO datasets (id, project_id, name, file_name, columns, rows, row_count, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        datasetId,
        projectId,
        input.name,
        input.fileName,
        JSON.stringify(input.columns),
        JSON.stringify(input.rows),
        input.rows.length,
        stamp,
        stamp
      )
      this.addActivity(projectId, 'dataset', `导入数据集：${input.name}`, `${input.rows.length} 行 · ${input.columns.length} 列`)
    }
    this.touchProject(projectId)
    return {
      id: datasetId,
      projectId,
      name: input.name,
      fileName: input.fileName,
      columns: input.columns,
      rows: input.rows,
      rowCount: input.rows.length,
      createdAt: text(existing?.created_at, stamp),
      updatedAt: stamp
    }
  }

  deleteDataset(projectId: string, id: string): void {
    this.exec('DELETE FROM datasets WHERE id = ? AND project_id = ?', id, projectId)
    this.touchProject(projectId)
  }

  listAnalyses(projectId: string): AnalysisRecord[] {
    return this.queryAll('SELECT * FROM analyses WHERE project_id = ? ORDER BY created_at DESC', projectId).map((row) => ({
      id: text(row.id),
      projectId: text(row.project_id),
      datasetId: text(row.dataset_id),
      title: text(row.title),
      kind: text(row.kind) as AnalysisRecord['kind'],
      config: json<Record<string, unknown>>(row.config, {}),
      results: json<AnalysisRecord['results']>(row.results, {}),
      createdAt: text(row.created_at)
    }))
  }

  saveAnalysis(projectId: string, input: Omit<AnalysisRecord, 'id' | 'createdAt'>): AnalysisRecord {
    const record: AnalysisRecord = { ...input, id: randomUUID(), createdAt: now() }
    this.exec(
      'INSERT INTO analyses (id, project_id, dataset_id, title, kind, config, results, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)',
      record.id,
      projectId,
      record.datasetId,
      record.title,
      record.kind,
      JSON.stringify(record.config),
      JSON.stringify(record.results),
      record.createdAt
    )
    this.addActivity(projectId, 'analysis', `完成分析：${record.title}`, record.kind)
    this.touchProject(projectId)
    return record
  }

  deleteAnalysis(projectId: string, id: string): void {
    this.exec('DELETE FROM analyses WHERE id = ? AND project_id = ?', id, projectId)
  }

  listCharts(projectId: string): ChartArtifact[] {
    return this.queryAll('SELECT * FROM charts WHERE project_id = ? ORDER BY updated_at DESC', projectId).map((row) =>
      this.mapChart(row)
    )
  }

  saveChart(
    projectId: string,
    input: Pick<ChartArtifact, 'datasetId' | 'title' | 'chartType' | 'spec' | 'caption'>,
    id?: string
  ): ChartArtifact {
    const stamp = now()
    const chartId = id || randomUUID()
    const existing = id ? this.queryOne('SELECT created_at FROM charts WHERE id=? AND project_id=?', id, projectId) : undefined
    if (existing) {
      this.exec(
        'UPDATE charts SET dataset_id=?, title=?, chart_type=?, spec=?, caption=?, updated_at=? WHERE id=? AND project_id=?',
        input.datasetId,
        input.title,
        input.chartType,
        JSON.stringify(input.spec),
        input.caption,
        stamp,
        chartId,
        projectId
      )
      this.addActivity(projectId, 'chart', `更新图表：${input.title}`, input.chartType)
    } else {
      this.exec(
        `INSERT INTO charts (id, project_id, dataset_id, title, chart_type, spec, caption, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        chartId,
        projectId,
        input.datasetId,
        input.title,
        input.chartType,
        JSON.stringify(input.spec),
        input.caption,
        stamp,
        stamp
      )
      this.addActivity(projectId, 'chart', `生成图表：${input.title}`, input.chartType)
    }
    this.touchProject(projectId)
    return {
      id: chartId,
      projectId,
      datasetId: input.datasetId,
      title: input.title,
      chartType: input.chartType,
      spec: input.spec,
      caption: input.caption,
      createdAt: text(existing?.created_at, stamp),
      updatedAt: stamp
    }
  }

  deleteChart(projectId: string, id: string): void {
    this.exec('DELETE FROM charts WHERE id = ? AND project_id = ?', id, projectId)
  }

  listExperiments(projectId: string): ExperimentPlan[] {
    return this.queryAll('SELECT * FROM experiments WHERE project_id = ? ORDER BY updated_at DESC', projectId).map((row) =>
      this.mapExperiment(row)
    )
  }

  saveExperiment(projectId: string, plan: ExperimentPlan): ExperimentPlan {
    const stamp = now()
    const existing = this.queryOne('SELECT id FROM experiments WHERE id=? AND project_id=?', plan.id, projectId)
    if (existing) {
      this.exec(
        'UPDATE experiments SET title=?, status=?, content=?, updated_at=? WHERE id=? AND project_id=?',
        plan.title,
        plan.status,
        JSON.stringify(plan),
        stamp,
        plan.id,
        projectId
      )
      this.addActivity(projectId, 'experiment', `更新实验方案：${plan.title}`, plan.designType)
    } else {
      this.exec(
        'INSERT INTO experiments (id, project_id, title, status, content, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)',
        plan.id,
        projectId,
        plan.title,
        plan.status,
        JSON.stringify(plan),
        plan.createdAt || stamp,
        stamp
      )
      this.addActivity(projectId, 'experiment', `建立实验方案：${plan.title}`, plan.designType)
    }
    this.touchProject(projectId)
    return { ...plan, projectId, updatedAt: stamp }
  }

  deleteExperiment(projectId: string, id: string): void {
    this.exec('DELETE FROM experiments WHERE id = ? AND project_id = ?', id, projectId)
  }

  listDrafts(projectId: string): Draft[] {
    return this.queryAll('SELECT * FROM drafts WHERE project_id = ? ORDER BY updated_at DESC', projectId).map((row) =>
      this.mapDraft(row)
    )
  }

  getDraft(projectId: string, id: string): Draft | null {
    const row = this.queryOne('SELECT * FROM drafts WHERE id = ? AND project_id = ?', id, projectId)
    return row ? this.mapDraft(row) : null
  }

  saveDraft(projectId: string, draft: Draft): Draft {
    const stamp = now()
    const existing = this.queryOne('SELECT id FROM drafts WHERE id = ? AND project_id = ?', draft.id, projectId)
    if (existing) {
      this.exec(
        'UPDATE drafts SET title=?, sections=?, template_id=?, template_name=?, template_plan=?, updated_at=? WHERE id=? AND project_id=?',
        draft.title,
        JSON.stringify(draft.sections),
        draft.templateId ?? null,
        draft.templateName ?? null,
        draft.templatePlan ? JSON.stringify(draft.templatePlan) : null,
        stamp,
        draft.id,
        projectId
      )
    } else {
      this.exec(
        'INSERT INTO drafts (id, project_id, title, sections, template_id, template_name, template_plan, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)',
        draft.id,
        projectId,
        draft.title,
        JSON.stringify(draft.sections),
        draft.templateId ?? null,
        draft.templateName ?? null,
        draft.templatePlan ? JSON.stringify(draft.templatePlan) : null,
        draft.createdAt || stamp,
        stamp
      )
      this.addActivity(projectId, 'writing', `建立文稿：${draft.title}`, `${draft.sections.length} 个章节`)
    }
    this.touchProject(projectId)
    return { ...draft, projectId, updatedAt: stamp }
  }

  createDraftVersion(projectId: string, draftId: string, label: string): DraftVersion | null {
    const draft = this.getDraft(projectId, draftId)
    if (!draft) return null
    const version: DraftVersion = {
      id: randomUUID(),
      draftId,
      label,
      sections: draft.sections,
      templateId: draft.templateId,
      templateName: draft.templateName,
      templatePlan: draft.templatePlan,
      createdAt: now()
    }
    this.exec(
      'INSERT INTO draft_versions (id, draft_id, label, sections, template_id, template_name, template_plan, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)',
      version.id,
      version.draftId,
      version.label,
      JSON.stringify(version.sections),
      version.templateId ?? null,
      version.templateName ?? null,
      version.templatePlan ? JSON.stringify(version.templatePlan) : null,
      version.createdAt
    )
    return version
  }

  listDraftVersions(projectId: string, draftId: string): DraftVersion[] {
    const draft = this.getDraft(projectId, draftId)
    if (!draft) return []
    return this.queryAll('SELECT * FROM draft_versions WHERE draft_id = ? ORDER BY created_at DESC LIMIT 30', draftId).map(
      (row) => ({
        id: text(row.id),
        draftId: text(row.draft_id),
        label: text(row.label),
        sections: json<DraftSection[]>(row.sections, []),
        templateId: row.template_id ? text(row.template_id) : undefined,
        templateName: row.template_name ? text(row.template_name) : undefined,
        templatePlan: row.template_plan ? json<PaperTemplatePlan | undefined>(row.template_plan, undefined) : undefined,
        createdAt: text(row.created_at)
      })
    )
  }

  restoreDraftVersion(projectId: string, draftId: string, versionId: string): Draft | null {
    const version = this.queryOne('SELECT * FROM draft_versions WHERE id=? AND draft_id=?', versionId, draftId)
    if (!version) return null
    const draft = this.getDraft(projectId, draftId)
    if (!draft) return null
    this.createDraftVersion(projectId, draftId, '恢复前自动备份')
    const restored = {
      ...draft,
      sections: json<DraftSection[]>(version.sections, []),
      templateId: version.template_id ? text(version.template_id) : undefined,
      templateName: version.template_name ? text(version.template_name) : undefined,
      templatePlan: version.template_plan ? json<PaperTemplatePlan | undefined>(version.template_plan, undefined) : undefined
    }
    return this.saveDraft(projectId, restored)
  }

  listNotes(projectId: string): Note[] {
    return this.queryAll('SELECT * FROM notes WHERE project_id = ? ORDER BY updated_at DESC', projectId).map((row) =>
      this.mapNote(row)
    )
  }

  saveNote(projectId: string, note: Note): Note {
    const stamp = now()
    const existing = this.queryOne('SELECT id FROM notes WHERE id=? AND project_id=?', note.id, projectId)
    const payload = { ...note, projectId, updatedAt: stamp }
    if (existing) {
      this.exec(
        'UPDATE notes SET title=?, content=?, tags=?, source_type=?, source_id=?, updated_at=? WHERE id=? AND project_id=?',
        note.title,
        note.content,
        JSON.stringify(note.tags),
        note.sourceType,
        note.sourceId,
        stamp,
        note.id,
        projectId
      )
    } else {
      this.exec(
        `INSERT INTO notes (id, project_id, title, content, tags, source_type, source_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        note.id,
        projectId,
        note.title,
        note.content,
        JSON.stringify(note.tags),
        note.sourceType,
        note.sourceId,
        note.createdAt || stamp,
        stamp
      )
      this.addActivity(projectId, 'note', `新建笔记：${note.title}`, `${charCount(note.content)} 字`)
    }
    this.touchProject(projectId)
    return payload
  }

  deleteNote(projectId: string, id: string): void {
    this.exec('DELETE FROM notes WHERE id = ? AND project_id = ?', id, projectId)
  }

  listActivities(projectId: string, limit = 20): Activity[] {
    return this.queryAll('SELECT * FROM activities WHERE project_id = ? ORDER BY created_at DESC LIMIT ?', projectId, limit).map(
      (row) => this.mapActivity(row)
    )
  }

  listWorkflows(projectId: string): WorkflowRun[] {
    return this.queryAll('SELECT * FROM workflow_runs WHERE project_id = ? ORDER BY created_at DESC', projectId).map((row) =>
      this.mapWorkflow(row)
    )
  }

  getWorkflow(projectId: string, id: string): WorkflowRun | null {
    const row = this.queryOne('SELECT * FROM workflow_runs WHERE id=? AND project_id=?', id, projectId)
    return row ? this.mapWorkflow(row) : null
  }

  saveWorkflow(projectId: string, run: WorkflowRun): WorkflowRun {
    const stamp = now()
    const existing = this.queryOne('SELECT id FROM workflow_runs WHERE id=? AND project_id=?', run.id, projectId)
    const payload = { ...run, projectId, updatedAt: stamp }
    if (existing) {
      this.exec(
        'UPDATE workflow_runs SET title=?, status=?, input=?, steps=?, output=?, updated_at=? WHERE id=? AND project_id=?',
        run.title,
        run.status,
        JSON.stringify(run.input),
        JSON.stringify(run.steps),
        run.output,
        stamp,
        run.id,
        projectId
      )
    } else {
      this.exec(
        `INSERT INTO workflow_runs (id, project_id, kind, title, status, input, steps, output, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        run.id,
        projectId,
        run.kind,
        run.title,
        run.status,
        JSON.stringify(run.input),
        JSON.stringify(run.steps),
        run.output,
        run.createdAt || stamp,
        stamp
      )
      this.addActivity(projectId, 'workflow', `启动工作流：${run.title}`, run.kind)
    }
    this.touchProject(projectId)
    return payload
  }

  deleteWorkflow(projectId: string, id: string): void {
    this.exec('DELETE FROM workflow_runs WHERE id = ? AND project_id = ?', id, projectId)
  }

  touchProject(id: string): void {
    this.exec('UPDATE projects SET updated_at=? WHERE id=?', now(), id)
  }

  listTemplates(projectId: string): PaperTemplate[] {
    return this.queryAll('SELECT * FROM paper_templates WHERE project_id = ? ORDER BY updated_at DESC', projectId).map((row) =>
      this.mapTemplate(row)
    )
  }

  saveTemplate(projectId: string, template: PaperTemplate): PaperTemplate {
    const stamp = now()
    const existing = this.queryOne('SELECT id FROM paper_templates WHERE id = ? AND project_id = ?', template.id, projectId)
    if (existing) {
      this.exec(
        'UPDATE paper_templates SET name=?, file_name=?, format=?, title=?, sections=?, updated_at=? WHERE id=? AND project_id=?',
        template.name,
        template.fileName,
        template.format,
        template.title,
        JSON.stringify(template.sections),
        stamp,
        template.id,
        projectId
      )
    } else {
      this.exec(
        'INSERT INTO paper_templates (id, project_id, name, file_name, format, title, sections, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)',
        template.id,
        projectId,
        template.name,
        template.fileName,
        template.format,
        template.title,
        JSON.stringify(template.sections),
        template.createdAt || stamp,
        stamp
      )
    }
    this.touchProject(projectId)
    return { ...template, projectId, updatedAt: stamp }
  }

  deleteTemplate(projectId: string, id: string): void {
    this.exec('DELETE FROM paper_templates WHERE id = ? AND project_id = ?', id, projectId)
  }

  snapshotData(projectId: string): ProjectSnapshotData | null {
    const project = this.getProject(projectId)
    if (!project) return null
    return {
      schema: 1,
      project,
      papers: this.listPapers(projectId),
      datasets: this.listDatasets(projectId),
      analyses: this.listAnalyses(projectId),
      charts: this.listCharts(projectId),
      experiments: this.listExperiments(projectId),
      drafts: this.listDrafts(projectId),
      notes: this.listNotes(projectId),
      templates: this.listTemplates(projectId),
      workflows: this.listWorkflows(projectId)
    }
  }

  /**
   * Merge a project snapshot. Entities are matched by id; the newer updatedAt
   * wins. Conflicting ids with incomparable timestamps are reported instead of
   * silently overwritten.
   */
  importSnapshotData(data: ProjectSnapshotData): SnapshotImportResult {
    if (!data || data.schema !== 1 || !data.project?.id) throw new Error('快照格式无效或版本不兼容。')
    const added: Record<string, number> = {}
    const updated: Record<string, number> = {}
    const skipped: Record<string, number> = {}
    const conflicts: string[] = []
    const bump = (map: Record<string, number>, key: string): void => {
      map[key] = (map[key] ?? 0) + 1
    }

    const projectId = data.project.id
    const existingProject = this.queryOne('SELECT id FROM projects WHERE id = ?', projectId)
    let createdProject = false
    if (!existingProject) {
      this.exec(
        `INSERT INTO projects (id, title, field, question, summary, stage, color, created_at, updated_at, archived)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
        projectId,
        data.project.title,
        data.project.field ?? '',
        data.project.question ?? '',
        data.project.summary ?? '',
        data.project.stage ?? 'question',
        data.project.color ?? '#244D40',
        data.project.createdAt ?? now(),
        data.project.updatedAt ?? now(),
        data.project.archived ? 1 : 0
      )
      createdProject = true
      bump(added, 'project')
    } else {
      const current = this.getProject(projectId)!
      if (String(data.project.updatedAt ?? '') > String(current.updatedAt ?? '')) {
        this.exec(
          'UPDATE projects SET title=?, field=?, question=?, summary=?, stage=?, updated_at=? WHERE id=?',
          data.project.title,
          data.project.field ?? '',
          data.project.question ?? '',
          data.project.summary ?? '',
          data.project.stage ?? current.stage,
          data.project.updatedAt,
          projectId
        )
        bump(updated, 'project')
      } else {
        bump(skipped, 'project')
      }
    }

    const merge = (
      key: string,
      rows: { id: string }[],
      table: string,
      columns: string[],
      values: (row: never) => (string | number | null)[],
      compareColumn: string,
      stampOf: (row: never) => string
    ): void => {
      for (const row of rows) {
        const existing = this.queryOne(`SELECT ${compareColumn} AS stamp FROM ${table} WHERE id = ? AND project_id = ?`, row.id, projectId)
        const incomingStamp = stampOf(row as never)
        if (!existing) {
          this.exec(
            `INSERT INTO ${table} (${columns.join(', ')}) VALUES (${columns.map(() => '?').join(', ')})`,
            ...values(row as never)
          )
          bump(added, key)
          continue
        }
        const currentStamp = text(existing.stamp)
        if (!currentStamp || !incomingStamp || incomingStamp === currentStamp) {
          bump(skipped, key)
          continue
        }
        if (incomingStamp > currentStamp) {
          const assignments = columns
            .filter((column) => column !== 'id')
            .map((column) => `${column}=?`)
            .join(', ')
          const params = values(row as never).filter((_: unknown, index: number) => columns[index] !== 'id')
          this.exec(`UPDATE ${table} SET ${assignments} WHERE id = ? AND project_id = ?`, ...params, row.id, projectId)
          bump(updated, key)
        } else {
          bump(skipped, key)
        }
      }
    }

    merge(
      'papers',
      data.papers,
      'papers',
      ['id', 'project_id', 'title', 'authors', 'year', 'venue', 'doi', 'abstract', 'url', 'pdf_url', 'source', 'citation_count', 'open_access', 'tags', 'notes', 'reading_status', 'starred', 'metadata', 'full_text', 'added_at', 'updated_at'],
      (paper: Paper) => [
        paper.id, projectId, paper.title, JSON.stringify(paper.authors ?? []), paper.year ?? null, paper.venue ?? '',
        paper.doi ?? null, paper.abstract ?? '', paper.url ?? null, paper.pdfUrl ?? null, paper.source ?? 'manual',
        paper.citationCount ?? null, paper.openAccess ? 1 : 0, JSON.stringify(paper.tags ?? []), paper.notes ?? '',
        paper.readingStatus ?? 'unread', paper.starred ? 1 : 0, JSON.stringify(paper.metadata ?? {}), paper.fullText ?? '',
        paper.addedAt ?? now(), paper.updatedAt ?? now()
      ],
      'updated_at',
      (paper: Paper) => paper.updatedAt ?? ''
    )

    merge(
      'datasets',
      data.datasets,
      'datasets',
      ['id', 'project_id', 'name', 'file_name', 'columns', 'rows', 'row_count', 'created_at', 'updated_at'],
      (dataset: Dataset) => [
        dataset.id, projectId, dataset.name, dataset.fileName ?? '', JSON.stringify(dataset.columns ?? []),
        JSON.stringify(dataset.rows ?? []), dataset.rowCount ?? dataset.rows?.length ?? 0,
        dataset.createdAt ?? now(), dataset.updatedAt ?? now()
      ],
      'updated_at',
      (dataset: Dataset) => dataset.updatedAt ?? ''
    )

    merge(
      'analyses',
      data.analyses,
      'analyses',
      ['id', 'project_id', 'dataset_id', 'title', 'kind', 'config', 'results', 'created_at'],
      (analysis: AnalysisRecord) => [
        analysis.id, projectId, analysis.datasetId, analysis.title, analysis.kind,
        JSON.stringify(analysis.config ?? {}), JSON.stringify(analysis.results ?? {}), analysis.createdAt ?? now()
      ],
      'created_at',
      (analysis: AnalysisRecord) => analysis.createdAt ?? ''
    )

    merge(
      'charts',
      data.charts,
      'charts',
      ['id', 'project_id', 'dataset_id', 'title', 'chart_type', 'spec', 'caption', 'created_at', 'updated_at'],
      (chart: ChartArtifact) => [
        chart.id, projectId, chart.datasetId, chart.title, chart.chartType,
        JSON.stringify(chart.spec ?? {}), chart.caption ?? '', chart.createdAt ?? now(), chart.updatedAt ?? now()
      ],
      'updated_at',
      (chart: ChartArtifact) => chart.updatedAt ?? ''
    )

    merge(
      'experiments',
      data.experiments,
      'experiments',
      ['id', 'project_id', 'title', 'status', 'content', 'created_at', 'updated_at'],
      (plan: ExperimentPlan) => [
        plan.id, projectId, plan.title, plan.status ?? 'draft', JSON.stringify(plan), plan.createdAt ?? now(), plan.updatedAt ?? now()
      ],
      'updated_at',
      (plan: ExperimentPlan) => plan.updatedAt ?? ''
    )

    merge(
      'drafts',
      data.drafts,
      'drafts',
      ['id', 'project_id', 'title', 'sections', 'template_id', 'template_name', 'template_plan', 'created_at', 'updated_at'],
      (draft: Draft) => [
        draft.id, projectId, draft.title, JSON.stringify(draft.sections ?? []), draft.templateId ?? null,
        draft.templateName ?? null, draft.templatePlan ? JSON.stringify(draft.templatePlan) : null,
        draft.createdAt ?? now(), draft.updatedAt ?? now()
      ],
      'updated_at',
      (draft: Draft) => draft.updatedAt ?? ''
    )

    merge(
      'notes',
      data.notes,
      'notes',
      ['id', 'project_id', 'title', 'content', 'tags', 'source_type', 'source_id', 'created_at', 'updated_at'],
      (note: Note) => [
        note.id, projectId, note.title, note.content ?? '', JSON.stringify(note.tags ?? []),
        note.sourceType ?? 'note', note.sourceId ?? null, note.createdAt ?? now(), note.updatedAt ?? now()
      ],
      'updated_at',
      (note: Note) => note.updatedAt ?? ''
    )

    merge(
      'templates',
      data.templates,
      'paper_templates',
      ['id', 'project_id', 'name', 'file_name', 'format', 'title', 'sections', 'created_at', 'updated_at'],
      (template: PaperTemplate) => [
        template.id, projectId, template.name, template.fileName, template.format, template.title,
        JSON.stringify(template.sections ?? []), template.createdAt ?? now(), template.updatedAt ?? now()
      ],
      'updated_at',
      (template: PaperTemplate) => template.updatedAt ?? ''
    )

    merge(
      'workflows',
      data.workflows,
      'workflow_runs',
      ['id', 'project_id', 'kind', 'title', 'status', 'input', 'steps', 'output', 'created_at', 'updated_at'],
      (run: WorkflowRun) => [
        run.id, projectId, run.kind, run.title, run.status ?? 'running', JSON.stringify(run.input ?? {}),
        JSON.stringify(run.steps ?? []), run.output ?? '', run.createdAt ?? now(), run.updatedAt ?? now()
      ],
      'updated_at',
      (run: WorkflowRun) => run.updatedAt ?? ''
    )

    if (Object.values(added).some((count) => count > 0)) {
      this.addActivity(projectId, 'project', '合并外部快照', `${Object.values(added).reduce((sum, count) => sum + count, 0)} 项新增`)
    }
    this.touchProject(projectId)
    return { added, updated, skipped, conflicts, projectId, createdProject }
  }

  createPdfPaper(
    projectId: string,
    input: { title: string; authors: string[]; fullText: string; fileName: string; pages: number; chars: number }
  ): Paper {
    const stamp = now()
    const paper: Paper = {
      id: randomUUID(),
      projectId,
      title: input.title,
      authors: input.authors,
      year: null,
      venue: '',
      doi: null,
      abstract: input.fullText.replace(/\s+/g, ' ').slice(0, 600),
      url: null,
      pdfUrl: null,
      source: 'file',
      citationCount: null,
      openAccess: false,
      tags: ['PDF 全文'],
      notes: '',
      readingStatus: 'unread',
      starred: false,
      metadata: { importFormat: 'pdf', fileName: input.fileName, pages: input.pages, chars: input.chars },
      fullText: input.fullText,
      addedAt: stamp,
      updatedAt: stamp
    }
    this.exec(
      `INSERT INTO papers (id, project_id, title, authors, year, venue, doi, abstract, url, pdf_url, source,
        citation_count, open_access, tags, notes, reading_status, starred, metadata, full_text, added_at, updated_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      paper.id,
      projectId,
      paper.title,
      JSON.stringify(paper.authors),
      paper.year,
      paper.venue,
      paper.doi,
      paper.abstract,
      paper.url,
      paper.pdfUrl,
      paper.source,
      paper.citationCount,
      paper.openAccess ? 1 : 0,
      JSON.stringify(paper.tags),
      paper.notes,
      paper.readingStatus,
      0,
      JSON.stringify(paper.metadata),
      paper.fullText,
      stamp,
      stamp
    )
    this.addActivity(projectId, 'paper', `解析 PDF 全文：${paper.title}`, `${input.pages} 页 · ${input.chars} 字符`)
    this.touchProject(projectId)
    return paper
  }


  listExperiences(agentId?: string): LearnedExperience[] {
    const rows = agentId
      ? this.queryAll('SELECT * FROM learned_experiences WHERE agent_id = ? ORDER BY accepted_count DESC, updated_at DESC', agentId)
      : this.queryAll('SELECT * FROM learned_experiences ORDER BY accepted_count DESC, updated_at DESC')
    return rows.map((row) => this.mapExperience(row))
  }

  upsertExperience(input: {
    agentId: LearnedExperience['agentId']
    lesson: string
    lessonKey: string
    context: string
    signal: LearnedExperience['signal']
    beforeHits?: number | null
    afterHits?: number | null
  }): LearnedExperience {
    const stamp = now()
    const existing = this.queryOne(
      'SELECT * FROM learned_experiences WHERE agent_id = ? AND lesson_key = ?',
      input.agentId,
      input.lessonKey
    )
    if (existing) {
      const accepted = num(existing.accepted_count) + (input.signal === 'accepted' ? 1 : 0)
      const rejected = num(existing.rejected_count) + (input.signal === 'discarded' ? 1 : 0)
      this.exec(
        'UPDATE learned_experiences SET lesson=?, context=?, signal=?, accepted_count=?, rejected_count=?, before_hits=?, after_hits=?, updated_at=? WHERE id=?',
        input.lesson,
        input.context,
        input.signal,
        accepted,
        rejected,
        input.beforeHits ?? numOrNull(existing.before_hits),
        input.afterHits ?? numOrNull(existing.after_hits),
        stamp,
        text(existing.id)
      )
    } else {
      this.exec(
        'INSERT INTO learned_experiences (id, agent_id, lesson, lesson_key, context, signal, accepted_count, rejected_count, before_hits, after_hits, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)',
        randomUUID(),
        input.agentId,
        input.lesson,
        input.lessonKey,
        input.context,
        input.signal,
        input.signal === 'accepted' ? 1 : 0,
        input.signal === 'discarded' ? 1 : 0,
        input.beforeHits ?? null,
        input.afterHits ?? null,
        stamp,
        stamp
      )
    }
    const row = this.queryOne(
      'SELECT * FROM learned_experiences WHERE agent_id = ? AND lesson_key = ?',
      input.agentId,
      input.lessonKey
    )
    if (!row) throw new Error('经验写入失败。')
    return this.mapExperience(row)
  }

  clearExperiences(agentId?: string): void {
    if (agentId) this.exec('DELETE FROM learned_experiences WHERE agent_id = ?', agentId)
    else this.exec('DELETE FROM learned_experiences')
  }

  dashboard(projectId: string): DashboardSummary {
    const project = this.getProject(projectId)
    if (!project) throw new Error('项目不存在')
    const papers = this.listPapers(projectId)
    const datasets = this.listDatasets(projectId)
    const charts = this.listCharts(projectId)
    const notes = this.listNotes(projectId)
    const experiments = this.listExperiments(projectId)
    const drafts = this.listDrafts(projectId)
    const analyses = this.listAnalyses(projectId)
    const recentActivity = this.listActivities(projectId, 8)
    const words = drafts.reduce(
      (sum, d) =>
        sum +
        d.sections.reduce((s, sec) => s + (sec.key === 'references' ? 0 : charCount(sec.content)), 0),
      0
    )
    const reviewedPapers = papers.filter((p) => p.readingStatus === 'read').length
    const monthMap = new Map<string, number>()
    const today = new Date()
    for (let i = 5; i >= 0; i--) {
      const d = new Date(today.getFullYear(), today.getMonth() - i, 1)
      monthMap.set(`${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`, 0)
    }
    for (const p of papers) {
      const month = p.addedAt.slice(0, 7)
      if (monthMap.has(month)) monthMap.set(month, (monthMap.get(month) ?? 0) + 1)
    }
    return {
      papers: papers.length,
      reviewedPapers,
      datasets: datasets.length,
      charts: charts.length,
      notes: notes.length,
      words,
      experiments: experiments.length,
      artifacts: papers.length + datasets.length + charts.length + notes.length + experiments.length + drafts.length + analyses.length,
      recentActivity,
      paperGrowth: Array.from(monthMap.entries()).map(([label, value]) => ({ label, value })),
      stageCounts: {
        question: project.question ? 1 : 0,
        literature: papers.length,
        design: experiments.length,
        data: datasets.length + analyses.length,
        writing: words > 0 ? 1 : 0,
        done: 0
      }
    }
  }

  count(): { projects: number; papers: number; notes: number; datasets: number; charts: number; words: number } {
    const countOf = (table: string): number => {
      const row = this.queryOne(`SELECT COUNT(*) AS c FROM ${table}`)
      return num(row?.c)
    }
    let words = 0
    for (const row of this.queryAll('SELECT sections FROM drafts')) {
      const sections = json<DraftSection[]>(row.sections, [])
      words += sections.reduce((s, sec) => s + charCount(sec.content), 0)
    }
    return {
      projects: countOf('projects'),
      papers: countOf('papers'),
      notes: countOf('notes'),
      datasets: countOf('datasets'),
      charts: countOf('charts'),
      words
    }
  }

  exportSnapshot(): {
    projects: Project[]
    papers: Paper[]
    datasets: Dataset[]
    analyses: AnalysisRecord[]
    charts: ChartArtifact[]
    experiments: ExperimentPlan[]
    drafts: Draft[]
    notes: Note[]
    activities: Activity[]
    workflows: WorkflowRun[]
  } {
    const projects = this.listProjects(true)
    const all: ReturnType<SciArkDB['exportSnapshot']> = {
      projects,
      papers: [],
      datasets: [],
      analyses: [],
      charts: [],
      experiments: [],
      drafts: [],
      notes: [],
      activities: [],
      workflows: []
    }
    for (const project of projects) {
      all.papers.push(...this.listPapers(project.id))
      all.datasets.push(...this.listDatasets(project.id).map((d) => this.getDataset(project.id, d.id)).filter(Boolean) as Dataset[])
      all.analyses.push(...this.listAnalyses(project.id))
      all.charts.push(...this.listCharts(project.id))
      all.experiments.push(...this.listExperiments(project.id))
      all.drafts.push(...this.listDrafts(project.id))
      all.notes.push(...this.listNotes(project.id))
      all.activities.push(...this.listActivities(project.id, 100))
      all.workflows.push(...this.listWorkflows(project.id))
    }
    return all
  }
}

export { normalizeTitle, charCount, text, num, bool, json }

