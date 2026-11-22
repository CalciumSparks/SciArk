import { randomUUID } from 'node:crypto'
import type { AIService } from './ai'
import type { AnnotationsService } from './annotations'
import type { CampusSearchService } from './campusSearch'
import type { CampusRegistryService } from './campusRegistry'
import type { ExternalAppsService } from './externalApps'
import type { SciArkDB } from './db'
import type { JobService } from './jobs'
import type { LanService } from './lan'
import type { LiteratureService } from './literature'
import type { LiteratureSmartService } from './literatureSmart'
import type { LongformService } from './longform'
import type { ProjectStore } from './projectStore'
import type { RagService } from './rag'
import type { RunService } from './runs'
import type { SettingsStore } from './settings'
import type { UsageLedger } from './usage'
import type { Note, CampusSchoolAccess } from '../shared/types'
import { SOURCE_BY_ID } from '../shared/sources'
import { normalizeCampusSearchSource } from '../shared/campusSearch'
import { CAMPUS_PAGE_FIELD_LABEL, CAMPUS_PAGE_FIELDS } from '../shared/campusRegistry'
import { parseSmiles } from '../shared/smiles'
import { estimateMolecularFormula, molecularWeight } from '../shared/molecule'
import { FIGURE_DEFAULT_COLORS, FIGURE_RULES, FIGURE_STYLE, FIGURE_TEMPLATES, FIGURE_GUIDE_PATH } from '../shared/figureSkill'
import type {
  ResearchCapability,
  ResearchInvokeResult
} from '../shared/research'

interface CapabilityDeps {
  db: SciArkDB
  projects: ProjectStore
  settings: SettingsStore
  ai: AIService
  literature: LiteratureService
  literatureSmart: LiteratureSmartService
  rag: RagService
  usage: UsageLedger
  jobs: JobService
  runs: RunService
  lan: () => LanService | null
  annotations: AnnotationsService
  longform: LongformService
  campusSearch?: CampusSearchService | null
  campusRegistry?: CampusRegistryService | null
  external?: ExternalAppsService | null
}

const SPECS: ResearchCapability[] = [
  { id: 'project.brief', label: '课题概况', category: 'project', description: '读取当前课题的研究问题、类型、阶段与资料计数。' },
  { id: 'project.activity', label: '最近活动', category: 'project', description: '读取当前课题最近的研究活动记录。' },
  { id: 'papers.list', label: '列出文献', category: 'literature', description: '列出文献库题录，可传 limit（默认 20，最多 100）。', argumentsHint: '{"limit":20}' },
  { id: 'papers.search', label: '本地文献检索', category: 'literature', description: '在当前课题文献库中按关键词检索标题、摘要、作者和期刊。', argumentsHint: '{"query":"hard carbon","limit":8}' },
  { id: 'literature.search', label: '外部文献检索', category: 'literature', description: '调用 Crossref/PubMed/arXiv 等来源检索外部文献，可传 query、sources、limit。', argumentsHint: '{"query":"sodium anode","limit":10}' },
  { id: 'literature.smartSearch', label: '智能文献检索', category: 'literature', description: '把研究问题改写为中英文查询式，跨免费与校园来源检索，并由 AI 按相关度排序。', argumentsHint: '{"query":"hard carbon anode first-cycle efficiency"}' },
  { id: 'literature.campusSearch', label: '校园智能检索', category: 'literature', description: '使用已登录的校园会话在隐藏浏览器中检索任一校园来源（30 个订阅库与知网/万方/Google Scholar），并由 AI 提取当前页题录。source 可用 cnki、wanfang、scholar 或 campus-db-1…campus-db-30。', argumentsHint: '{"query":"硬碳 首效","source":"campus-db-2","limit":10}' },
  { id: 'literature.campusSchools', label: '搜索高校 WebVPN 入口', category: 'literature', description: '在全国高校 WebVPN 入口库（3,278 所学校）中按名称、域名或别名检索，返回可用方式与已推导模板数。access 可为 webvpn、carsi、portal、none。', argumentsHint: '{"query":"青岛科技大学","limit":10,"access":"webvpn"}' },
  { id: 'literature.campusSchool', label: '查看或应用学校入口', category: 'literature', description: '读取指定学校的 WebVPN 主机、登录入口与 33 个数据库模板；传 apply:true 会写入校园设置并替换当前学校（可随时清除）。', argumentsHint: '{"name":"青岛科技大学","apply":false}' },
  { id: 'literature.campusPageSchema', label: '校园页面结构契约', category: 'literature', description: '读取 Gate M4 页面结构契约（10 个选择器字段、生成方式与已保存的页面结构），供 AI 提取校园结果页使用。', argumentsHint: '{}' },
  { id: 'rag.search', label: '文献库 RAG 检索', category: 'literature', description: '在全文分块索引中检索证据段落，返回 [R#] 引用。', argumentsHint: '{"query":"首效 硬碳","limit":8}' },
  { id: 'rag.ask', label: '文献库 RAG 问答', category: 'literature', description: '基于全文索引回答问题并给出引用；可能耗时。', argumentsHint: '{"question":"这批文献的方法分歧是什么？"}' },
  { id: 'notes.list', label: '列出笔记', category: 'knowledge', description: '列出知识库笔记标题、标签与片段。', argumentsHint: '{"limit":20}' },
  { id: 'notes.create', label: '写入笔记', category: 'knowledge', description: '新建一条知识库笔记。', argumentsHint: '{"title":"标题","content":"正文","tags":["综述"]}' },
  { id: 'analyses.list', label: '列出分析', category: 'analysis', description: '列出数据分析记录与结果摘要。', argumentsHint: '{"limit":10}' },
  { id: 'charts.list', label: '列出图表', category: 'analysis', description: '列出图表标题、类型与图注。', argumentsHint: '{"limit":10}' },
  { id: 'drafts.list', label: '列出文稿', category: 'writing', description: '列出写作舱文稿、章节数与字数。', argumentsHint: '{"limit":10}' },
  { id: 'draft.section', label: '插入文稿章节', category: 'writing', description: '把一段 Markdown 写入指定文稿的章节（新建或覆盖）。', argumentsHint: '{"draftId":"...","title":"讨论","content":"..."}' },
  { id: 'writing.longformStatus', label: '长文进度', category: 'writing', description: '读取当前文稿的长文架构、已起草章数与下一章。', argumentsHint: '{"draftId":"可选"}' },
  { id: 'writing.longformPlan', label: '生成长文架构', category: 'writing', description: '为当前文稿生成层级长文蓝图，含中心主题、部/章、章节合同与字数预算。可能耗时。', argumentsHint: '{"targetChars":60000,"centersHint":"三个中心主题"}' },
  { id: 'writing.longformChapter', label: '起草长文章节', category: 'writing', description: '按蓝图起草下一章或指定章节；会写入文稿并建立快照。可能耗时数分钟。', argumentsHint: '{"chapterId":"可选"}' },
  { id: 'writing.longformAudit', label: '长文结构审计', category: 'writing', description: '检查缺章、篇幅、引用、跨章重复与中心主题覆盖，并给出 AI 主编意见。', argumentsHint: '{"draftId":"可选"}' },
  { id: 'jobs.list', label: '列出计算任务', category: 'compute', description: '列出 Python/R 计算任务与状态。', argumentsHint: '{"limit":10}' },
  { id: 'jobs.create', label: '提交计算任务', category: 'compute', description: '提交一个 Python 或 R 脚本到本地计算队列。执行代码前必须先向用户确认。', argumentsHint: '{"kind":"python","title":"绘图","code":"print(1)"}', dangerous: true },
  { id: 'runs.list', label: '列出深度研究', category: 'runtime', description: '列出持久深度研究运行与状态。', argumentsHint: '{"limit":10}' },
  { id: 'runs.start', label: '启动深度研究', category: 'runtime', description: '启动一次持久深度研究运行；关闭页面不会中断。', argumentsHint: '{"question":"..."}' },
  { id: 'usage.summary', label: '用量与成本', category: 'runtime', description: '读取近 N 天 token、缓存命中与估算成本。', argumentsHint: '{"days":30}' },
  { id: 'lan.status', label: '协作网络状态', category: 'collaboration', description: '读取协作设备、成员、负责人和动态密码状态。', argumentsHint: '{}' },
  { id: 'pdf.annotations', label: '读取 PDF 批注', category: 'literature', description: '按文献 id 读取批注，可传 paperId。', argumentsHint: '{"paperId":"..."}' },
  { id: 'molecule.smiles', label: '解析 SMILES', category: 'molecule', description: '把 SMILES 解析为分子并返回分子式、分子量、原子/键数。', argumentsHint: '{"smiles":"CCO"}' },
  { id: 'settings.summary', label: '设置摘要', category: 'settings', description: '读取模型、主题、文献源等非敏感设置。', argumentsHint: '{}' },
  { id: 'figure.guide', label: '出版级图表规范', category: 'analysis', description: '返回 scientific-figure-making 的调色板、模板、导出规格与规范。', argumentsHint: '{}' },
  { id: 'interop.esterOpen', label: '在 Ester 中打开项目', category: 'collaboration', description: '用 Ester-Studio 打开一个 .es 项目；未配置 ESTER_EXE 时回退到系统关联。', argumentsHint: '{"path":"D:/papers/demo/demo.es"}' },
  { id: 'interop.papilotOpen', label: '在 Papilot 中打开文稿', category: 'collaboration', description: '启动本地 Papilot（如未运行）并在其中打开一个 LaTeX 文件夹。', argumentsHint: '{"folder":"D:/papers/papilot-demo"}' },
  { id: 'interop.papilotTask', label: '向 Papilot 提交任务', category: 'collaboration', description: '在 Papilot 中打开文稿并提交一条写作/修订任务，由 Papilot 的 Codex Agent 执行。会修改外部项目。', argumentsHint: '{"folder":"D:/papers/papilot-demo","prompt":"把摘要改得更具体"}', dangerous: true },
  { id: 'interop.papilotState', label: '读取 Papilot 状态', category: 'collaboration', description: '启动并读取 Papilot 的本地状态、项目与任务。', argumentsHint: '{}' }
]

export class CapabilityRegistry {
  constructor(private deps: CapabilityDeps) {}

  list(): ResearchCapability[] {
    return SPECS.map((spec) => ({ ...spec }))
  }

  async invoke(
    projectId: string,
    capabilityId: string,
    input: Record<string, unknown> = {}
  ): Promise<ResearchInvokeResult> {
    const deps = this.deps
    const project = deps.db.getProject(projectId)
    if (!project) throw new Error('当前没有打开的课题。')
    const limit = (fallback: number, max = 100): number => {
      const value = Number(input.limit)
      return Number.isFinite(value) ? Math.max(1, Math.min(max, Math.floor(value))) : fallback
    }
    const text = (key: string): string =>
      typeof input[key] === 'string' ? (input[key] as string).trim() : ''

    switch (capabilityId) {
      case 'project.brief': {
        const papers = deps.db.listPapers(projectId)
        const notes = deps.db.listNotes(projectId)
        const analyses = deps.db.listAnalyses(projectId)
        const drafts = deps.db.listDrafts(projectId)
        return {
          capability: capabilityId,
          summary: `${project.title}：${papers.length} 篇文献、${notes.length} 条笔记、${analyses.length} 项分析、${drafts.length} 份文稿。`,
          data: {
            project,
            counts: { papers: papers.length, notes: notes.length, analyses: analyses.length, drafts: drafts.length }
          }
        }
      }
      case 'project.activity':
        return {
          capability: capabilityId,
          summary: `最近 ${limit(12, 50)} 条活动。`,
          data: deps.db.listActivities(projectId, limit(12, 50))
        }
      case 'papers.list':
        return {
          capability: capabilityId,
          summary: `列出 ${limit(20)} 篇文献。`,
          data: deps.db.listPapers(projectId).slice(0, limit(20)).map((paper) => ({
            id: paper.id,
            title: paper.title,
            authors: paper.authors,
            year: paper.year,
            venue: paper.venue,
            doi: paper.doi,
            source: paper.source
          }))
        }
      case 'papers.search': {
        const query = text('query').toLowerCase()
        const papers = deps.db
          .listPapers(projectId)
          .filter((paper) => {
            if (!query) return true
            return [paper.title, paper.abstract, paper.venue, paper.authors.join(' '), paper.notes]
              .join(' ')
              .toLowerCase()
              .includes(query)
          })
          .slice(0, limit(8, 30))
        return {
          capability: capabilityId,
          summary: query ? `本地检索“${query}”命中 ${papers.length} 篇。` : `返回 ${papers.length} 篇文献。`,
          data: papers.map((paper) => ({
            id: paper.id,
            title: paper.title,
            authors: paper.authors,
            year: paper.year,
            venue: paper.venue,
            doi: paper.doi,
            source: paper.source,
            abstract: paper.abstract.slice(0, 500)
          }))
        }
      }
      case 'literature.search': {
        const query = text('query')
        if (!query) throw new Error('请提供 query。')
        const enabled = deps.settings.getAll().literature.enabledSources
        const sources = Array.isArray(input.sources) && input.sources.length
          ? (input.sources.filter((item) => typeof item === 'string') as typeof enabled)
          : enabled
        const response = await deps.literature.search({
          query,
          sources,
          limit: limit(10, 50)
        })
        return {
          capability: capabilityId,
          summary: `外部检索“${query}”得到 ${response.results.length} 条（去重 ${response.duplicatesRemoved}）。`,
          data: {
            query,
            reports: response.reports,
            results: response.results.slice(0, limit(10, 30)).map((item) => ({
              title: item.title,
              authors: item.authors,
              year: item.year,
              venue: item.venue,
              doi: item.doi
            }))
          }
        }
      }
      case 'literature.smartSearch': {
        const smartQuery = text('query')
        if (!smartQuery) throw new Error('请提供 query。')
        const smart = await deps.literatureSmart.search(deps.projects.currentProject()?.id ?? '', smartQuery)
        return {
          capability: capabilityId,
          summary: `检索到 ${smart.items.length} 条候选，已按相关度排序。`,
          data: smart
        }
      }
      case 'literature.campusSearch': {
        if (!deps.campusSearch) throw new Error('校园隐藏检索仅在桌面版可用。')
        const query = text('query')
        if (!query) throw new Error('请提供 query。')
        const source = normalizeCampusSearchSource(text('source') || 'cnki')
        if (!source) {
          throw new Error('不支持的校园来源。请使用 cnki、wanfang、scholar 或 campus-db-1…campus-db-30。')
        }
        const response = await deps.campusSearch.search({
          query,
          source,
          limit: limit(10, 20)
        })
        return {
          capability: capabilityId,
          summary: response.warning
            ? response.warning
            : `校园检索“${query}”提取 ${response.records.length} 条（${response.extractedBy}）。`,
          data: {
            url: response.url,
            title: response.title,
            extractedBy: response.extractedBy,
            warning: response.warning,
            results: response.records.slice(0, limit(10, 20)).map((item) => ({
              title: item.title,
              authors: item.authors,
              year: item.year,
              venue: item.venue,
              url: item.url
            }))
          }
        }
      }
      case 'literature.campusSchools': {
        if (!deps.campusRegistry) throw new Error('校园入口库仅在桌面版可用。')
        const accessInput = text('access')
        const access: CampusSchoolAccess | 'all' =
          accessInput === 'webvpn' || accessInput === 'carsi' || accessInput === 'portal' || accessInput === 'none'
            ? accessInput
            : 'all'
        const result = deps.campusRegistry.searchSchools(text('query'), limit(30, 200), access)
        return {
          capability: capabilityId,
          summary: `匹配 ${result.total} 所学校，返回 ${result.schools.length} 所。`,
          data: result
        }
      }
      case 'literature.campusSchool': {
        if (!deps.campusRegistry) throw new Error('校园入口库仅在桌面版可用。')
        const name = text('name') || text('school')
        if (!name) throw new Error('请提供学校名称。')
        const detail = deps.campusRegistry.schoolDetail(name)
        if (input.apply !== true) {
          return {
            capability: capabilityId,
            summary: `${detail.name}：${detail.access}，已推导 ${Object.keys(detail.templates).length} 个数据库模板。传 apply:true 可应用。`,
            data: detail
          }
        }
        const applied = deps.campusRegistry.applySchool(detail.name)
        return {
          capability: capabilityId,
          summary: `已应用 ${detail.name} 的校园入口，${Object.keys(detail.templates).length} 个数据库模板已就绪。`,
          data: {
            applied: true,
            vpnUrl: applied.campus.vpnUrl,
            school: applied.campus.school,
            entryCount: Object.keys(detail.entries).length
          }
        }
      }
      case 'literature.campusPageSchema': {
        const campusSettings = deps.settings.getAll().campus
        return {
          capability: capabilityId,
          summary: `页面结构契约 v1：${CAMPUS_PAGE_FIELDS.length} 个字段，已保存 ${campusSettings.pageSchemas.length} 份。`,
          data: {
            version: 1,
            fields: CAMPUS_PAGE_FIELDS.map((field) => ({ field, label: CAMPUS_PAGE_FIELD_LABEL[field] })),
            generatedBy: ['heuristic', 'ai', 'user'],
            school: campusSettings.school?.name ?? '',
            pageSchemas: campusSettings.pageSchemas
          }
        }
      }
      case 'rag.search': {
        const query = text('query')
        if (!query) throw new Error('请提供 query。')
        const result = deps.rag.search(projectId, query, limit(8, 20))
        return { capability: capabilityId, summary: `RAG 检索命中 ${result.hits.length} 段。`, data: result }
      }
      case 'rag.ask': {
        const question = text('question') || text('query')
        if (!question) throw new Error('请提供 question。')
        const result = await deps.rag.ask(projectId, question)
        return { capability: capabilityId, summary: `RAG 问答完成，${result.citations.length} 条引用。`, data: result }
      }
      case 'notes.list':
        return {
          capability: capabilityId,
          summary: `${deps.db.listNotes(projectId).length} 条笔记。`,
          data: deps.db.listNotes(projectId).slice(0, limit(20, 100)).map((note) => ({
            id: note.id,
            title: note.title,
            tags: note.tags,
            excerpt: note.content.slice(0, 400)
          }))
        }
      case 'notes.create': {
        const title = text('title')
        const content = text('content')
        if (!title || !content) throw new Error('请提供 title 与 content。')
        const stamp = new Date().toISOString()
        const note: Note = {
          id: randomUUID(),
          projectId,
          title: title.slice(0, 160),
          content: content.slice(0, 80_000),
          tags: Array.isArray(input.tags) ? input.tags.filter((tag): tag is string => typeof tag === 'string').slice(0, 12) : [],
          sourceType: 'note',
          sourceId: null,
          createdAt: stamp,
          updatedAt: stamp
        }
        deps.db.saveNote(projectId, note)
        return { capability: capabilityId, summary: `已写入笔记「${note.title}」。`, data: note }
      }
      case 'analyses.list':
        return {
          capability: capabilityId,
          summary: `${deps.db.listAnalyses(projectId).length} 项分析。`,
          data: deps.db.listAnalyses(projectId).slice(0, limit(10, 50))
        }
      case 'charts.list':
        return {
          capability: capabilityId,
          summary: `${deps.db.listCharts(projectId).length} 张图表。`,
          data: deps.db.listCharts(projectId).slice(0, limit(10, 50)).map((chart) => ({
            id: chart.id,
            title: chart.title,
            chartType: chart.chartType,
            caption: chart.caption
          }))
        }
      case 'drafts.list':
        return {
          capability: capabilityId,
          summary: `${deps.db.listDrafts(projectId).length} 份文稿。`,
          data: deps.db.listDrafts(projectId).slice(0, limit(10, 50)).map((draft) => ({
            id: draft.id,
            title: draft.title,
            sections: draft.sections.map((section) => ({ title: section.title, chars: section.wordCount })),
            updatedAt: draft.updatedAt
          }))
        }
      case 'draft.section': {
        const draftId = text('draftId')
        const title = text('title')
        const content = text('content')
        if (!draftId || !title || !content) throw new Error('请提供 draftId、title 与 content。')
        const draft = deps.db.getDraft(projectId, draftId)
        if (!draft) throw new Error('文稿不存在。')
        const key = title.replace(/[^a-zA-Z0-9_-]/g, '').toLowerCase() || `section-${draft.sections.length + 1}`
        const nextSections = [...draft.sections]
        const existing = nextSections.findIndex((section) => section.key === key || section.title === title)
        const section = { key, title, content, wordCount: content.replace(/\s+/g, '').length }
        if (existing >= 0) nextSections[existing] = section
        else nextSections.push(section)
        const saved = deps.db.saveDraft(projectId, { ...draft, sections: nextSections, updatedAt: new Date().toISOString() })
        return { capability: capabilityId, summary: `已写入「${saved.title}」的「${title}」。`, data: saved }
      }
      case 'writing.longformStatus': {
        const draftId = text('draftId') || deps.db.listDrafts(projectId)[0]?.id
        if (!draftId) throw new Error('当前课题还没有文稿。')
        const status = await deps.longform.status(projectId, draftId)
        return {
          capability: capabilityId,
          summary: status.plan
            ? `「${status.plan.title}」已起草 ${status.progress.draftedChapters}/${status.progress.totalChapters} 章。`
            : '该文稿还没有长文架构。',
          data: status
        }
      }
      case 'writing.longformPlan': {
        const draftId = text('draftId') || deps.db.listDrafts(projectId)[0]?.id
        if (!draftId) throw new Error('当前课题还没有文稿。')
        const targetChars = Number(input.targetChars) || 60_000
        const result = await deps.longform.plan(projectId, draftId, {
          targetChars,
          kind: typeof input.kind === 'string' ? (input.kind as 'thesis' | 'book' | 'report' | 'review') : undefined,
          centersHint: text('centersHint') || undefined,
          audience: text('audience') || undefined,
          extra: text('extra') || undefined
        })
        return {
          capability: capabilityId,
          summary: result.plan
            ? `已生成 ${result.plan.chapters.length} 章长文架构（目标 ${result.plan.spec.targetChars} 字）。`
            : '长文架构已生成。',
          data: result
        }
      }
      case 'writing.longformChapter': {
        const draftId = text('draftId') || deps.db.listDrafts(projectId)[0]?.id
        if (!draftId) throw new Error('当前课题还没有文稿。')
        const result = await deps.longform.draftChapter(projectId, draftId, text('chapterId') || undefined, Boolean(input.force))
        return {
          capability: capabilityId,
          summary: `已起草「${result.title}」${result.chars} 字，剩余 ${result.remaining} 章。`,
          data: result
        }
      }
      case 'writing.longformAudit': {
        const draftId = text('draftId') || deps.db.listDrafts(projectId)[0]?.id
        if (!draftId) throw new Error('当前课题还没有文稿。')
        const result = await deps.longform.audit(projectId, draftId)
        return {
          capability: capabilityId,
          summary: `长文审计完成：${result.findings.length} 条问题（${result.findings.filter((finding) => finding.severity === 'error').length} 个错误）。`,
          data: result
        }
      }
      case 'jobs.list':
        return {
          capability: capabilityId,
          summary: `${deps.jobs.list(projectId).length} 个计算任务。`,
          data: deps.jobs.list(projectId).slice(0, limit(10, 50)).map((job) => ({
            id: job.id,
            title: job.title,
            kind: job.kind,
            status: job.status,
            exitCode: job.exitCode
          }))
        }
      case 'jobs.create': {
        const kind = input.kind === 'r' ? 'r' : 'python'
        const code = text('code')
        const title = text('title') || 'Pi 提交的计算任务'
        if (!code) throw new Error('请提供 code。')
        const job = deps.jobs.create(projectId, { kind, title, code })
        return { capability: capabilityId, summary: `已提交计算任务「${title}」（${job.id}）。`, data: job }
      }
      case 'runs.list':
        return {
          capability: capabilityId,
          summary: `${deps.runs.list(projectId).length} 次深度研究。`,
          data: deps.runs.list(projectId).slice(0, limit(10, 30))
        }
      case 'runs.start': {
        const question = text('question')
        if (!question) throw new Error('请提供 question。')
        const run = deps.runs.start(projectId, { question })
        return { capability: capabilityId, summary: `已启动深度研究「${run.title}」。`, data: run }
      }
      case 'usage.summary': {
        const days = limit(30, 365)
        return { capability: capabilityId, summary: `近 ${days} 天用量。`, data: deps.usage.summary(projectId, days) }
      }
      case 'lan.status': {
        const lan = deps.lan()
        if (!lan) return { capability: capabilityId, summary: '协作网络尚未启动。', data: null }
        return { capability: capabilityId, summary: '协作网络状态。', data: await lan.status() }
      }
      case 'pdf.annotations':
        return {
          capability: capabilityId,
          summary: '读取批注。',
          data: deps.annotations.list(projectId, text('paperId') || undefined)
        }
      case 'molecule.smiles': {
        const smiles = text('smiles')
        if (!smiles) throw new Error('请提供 smiles。')
        const result = parseSmiles(smiles)
        return {
          capability: capabilityId,
          summary: result.error
            ? `SMILES 解析失败：${result.error}`
            : `解析得到 ${result.atomCount} 个原子、${result.bondCount} 根键。`,
          data: result.error
            ? { error: result.error }
            : {
                formula: estimateMolecularFormula(result.molecule),
                weight: molecularWeight(result.molecule),
                atoms: result.atomCount,
                bonds: result.bondCount
              }
        }
      }
      case 'figure.guide':
        return {
          capability: capabilityId,
          summary: `${FIGURE_TEMPLATES.length} 个出版级模板，${FIGURE_RULES.length} 条图表规范。`,
          data: {
            palette: FIGURE_DEFAULT_COLORS,
            style: FIGURE_STYLE,
            templates: FIGURE_TEMPLATES,
            rules: FIGURE_RULES,
            guide: FIGURE_GUIDE_PATH
          }
        }
      case 'interop.esterOpen': {
        const path = text('path')
        if (!deps.external) throw new Error('当前运行方式不支持启动外部应用。')
        const result = await deps.external.openEster(path)
        return {
          capability: capabilityId,
          summary: result.message,
          data: result
        }
      }
      case 'interop.papilotOpen': {
        const folder = text('folder')
        if (!deps.external) throw new Error('当前运行方式不支持启动外部应用。')
        if (!folder) throw new Error('请提供 folder（Papilot 项目文件夹）。')
        const result = await deps.external.openProject(folder)
        return {
          capability: capabilityId,
          summary: result.project
            ? `已在 Papilot 中打开「${result.project.name}」。`
            : '已在 Papilot 中打开文件夹。',
          data: result
        }
      }
      case 'interop.papilotTask': {
        const folder = text('folder')
        const prompt = text('prompt')
        if (!deps.external) throw new Error('当前运行方式不支持启动外部应用。')
        if (!folder) throw new Error('请提供 folder（Papilot 项目文件夹）。')
        if (!prompt) throw new Error('请提供 prompt。')
        const result = await deps.external.createTask(folder, prompt, text('title') || undefined)
        return {
          capability: capabilityId,
          summary: `已在 Papilot 提交任务 ${result.taskId}，由 Papilot Agent 执行。`,
          data: result
        }
      }
      case 'interop.papilotState': {
        if (!deps.external) throw new Error('当前运行方式不支持读取外部应用状态。')
        const state = await deps.external.state()
        return {
          capability: capabilityId,
          summary: '已读取 Papilot 状态。',
          data: state
        }
      }
      case 'settings.summary': {
        const settings = deps.settings.getAll()
        return {
          capability: capabilityId,
          summary: `模型 ${settings.ai.model}，主题 ${settings.ui.theme}。`,
          data: {
            ai: { provider: settings.ai.provider, model: settings.ai.model, temperature: settings.ai.temperature, maxTokens: settings.ai.maxTokens },
            ui: settings.ui,
            literature: { enabledSources: settings.literature.enabledSources },
            campus: { vpnUrl: settings.campus.vpnUrl }
          }
        }
      }
      default:
        throw new Error(`未知能力：${capabilityId}`)
    }
  }
}

export function capabilityIds(): string[] {
  return SPECS.map((spec) => spec.id)
}


