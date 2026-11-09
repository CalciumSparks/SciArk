import type { Project, ProjectStage, ResearchType } from './types'

export interface ResearchTypePreset {
  id: ResearchType
  label: string
  short: string
  description: string
  /** Stages that are not meaningful for this kind of study by default. */
  defaultSkipped: ProjectStage[]
}

export const RESEARCH_TYPES: ResearchTypePreset[] = [
  {
    id: 'review',
    label: '文献综述',
    short: '综述',
    description: '系统检索、筛选并综合已有研究；通常不设计实验，也不采集原始数据。',
    defaultSkipped: ['design', 'data']
  },
  {
    id: 'empirical',
    label: '实证研究',
    short: '实证',
    description: '提出假设、设计实验或调查、采集原始数据并做统计推断。',
    defaultSkipped: []
  },
  {
    id: 'theoretical',
    label: '理论思辨',
    short: '思辨',
    description: '概念界定、论证建构与反例检验；核心工作是论证而不是数据采集。',
    defaultSkipped: ['data']
  },
  {
    id: 'secondary',
    label: '二次数据分析',
    short: '二次',
    description: '使用公开数据或既有数据集做新问题分析，不重新设计实验。',
    defaultSkipped: ['design']
  },
  {
    id: 'case',
    label: '案例研究',
    short: '案例',
    description: '围绕案例收集访谈、档案与现场资料，形成机制解释或过程模型。',
    defaultSkipped: []
  }
]

/** Only these two stages may be switched off; question/literature/writing always stay. */
export const OPTIONAL_STAGES: ProjectStage[] = ['design', 'data']

export const ROUTE_STAGE_ORDER: ProjectStage[] = ['question', 'literature', 'design', 'data', 'writing']

export function researchTypePreset(type: ResearchType | string | undefined): ResearchTypePreset {
  return RESEARCH_TYPES.find((item) => item.id === type) ?? RESEARCH_TYPES[1]
}

export function normalizeResearchType(value: unknown): ResearchType {
  return RESEARCH_TYPES.find((item) => item.id === value)?.id ?? 'empirical'
}

export function defaultSkippedStages(type: ResearchType | string | undefined): ProjectStage[] {
  return [...researchTypePreset(type).defaultSkipped]
}

export function normalizeSkippedStages(value: unknown): ProjectStage[] {
  if (!Array.isArray(value)) return []
  return value.filter((item): item is ProjectStage => OPTIONAL_STAGES.includes(item as ProjectStage))
}

/** Whether a stage belongs to this project's route. */
export function stageEnabled(project: Pick<Project, 'skippedStages'>, stage: ProjectStage): boolean {
  if (!OPTIONAL_STAGES.includes(stage)) return true
  return !(project.skippedStages ?? []).includes(stage)
}

/** Enabled stages in canonical order (question → writing). */
export function enabledRoute(project: Pick<Project, 'skippedStages'>): ProjectStage[] {
  return ROUTE_STAGE_ORDER.filter((stage) => stageEnabled(project, stage))
}

/**
 * The stage the project should work on next: if the stored stage was switched
 * off for this research type, advance to the next enabled stage.
 */
export function effectiveStage(project: Pick<Project, 'stage' | 'skippedStages'>): ProjectStage {
  if (project.stage === 'done') return 'done'
  const enabled = enabledRoute(project)
  if (enabled.includes(project.stage)) return project.stage
  const storedIndex = ROUTE_STAGE_ORDER.indexOf(project.stage)
  const next = enabled.find((stage) => ROUTE_STAGE_ORDER.indexOf(stage) > storedIndex)
  return next ?? 'writing'
}

/** Type-aware short titles used by the route and dashboard. */
export function stageTitle(project: Pick<Project, 'researchType'>, stage: ProjectStage): string {
  const type = researchTypePreset(project.researchType).id
  switch (stage) {
    case 'question':
      return '选题'
    case 'literature':
      return '文献'
    case 'design':
      if (type === 'theoretical') return '论证'
      if (type === 'review') return '综述设计'
      if (type === 'case') return '案例方案'
      if (type === 'secondary') return '分析方案'
      return '研究设计'
    case 'data':
      if (type === 'case') return '资料'
      if (type === 'review') return '证据综合'
      if (type === 'theoretical') return '证据'
      return '数据'
    case 'writing':
      return '成稿'
    case 'done':
      return '完成'
  }
}

export function stageEnglish(project: Pick<Project, 'researchType'>, stage: ProjectStage): string {
  const type = researchTypePreset(project.researchType).id
  switch (stage) {
    case 'question':
      return 'QUESTION'
    case 'literature':
      return 'EVIDENCE'
    case 'design':
      if (type === 'theoretical') return 'ARGUMENT'
      if (type === 'review') return 'SYNTHESIS PLAN'
      return 'PROTOCOL'
    case 'data':
      if (type === 'case') return 'FIELD NOTES'
      if (type === 'review') return 'SYNTHESIS'
      return 'ANALYSIS'
    case 'writing':
      return 'MANUSCRIPT'
    case 'done':
      return 'ARCHIVE'
  }
}

export function stageSkippedReason(project: Pick<Project, 'researchType'>, stage: ProjectStage): string {
  const type = researchTypePreset(project.researchType).id
  if (stage === 'design') {
    if (type === 'review') return '文献综述不设计实验；检索与纳入标准在文献雷达中设置。'
    if (type === 'secondary') return '二次数据分析沿用既有数据，不需要重新设计实验。'
    return '当前研究类型不需要实验方案。'
  }
  if (stage === 'data') {
    if (type === 'review') return '综述的证据来自已发表研究，不需要导入原始数据。'
    if (type === 'theoretical') return '理论思辨以论证为主，不导入原始数据。'
    return '当前研究类型不需要采集原始数据。'
  }
  return '该步骤已从当前航线中跳过。'
}
