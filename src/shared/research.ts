export type ResearchCapabilityCategory =
  | 'project'
  | 'literature'
  | 'knowledge'
  | 'analysis'
  | 'writing'
  | 'compute'
  | 'molecule'
  | 'collaboration'
  | 'runtime'
  | 'settings'

export interface ResearchCapability {
  id: string
  label: string
  category: ResearchCapabilityCategory
  description: string
  argumentsHint?: string
  dangerous?: boolean
}

export interface ResearchInvokeResult {
  capability: string
  summary: string
  data: unknown
}

export interface ClusterRoleResult {
  role: string
  label: string
  content: string
}

export interface ClusterResult {
  question: string
  roles: ClusterRoleResult[]
  synthesis: string
  model: string
}

export interface ManuscriptSectionResult {
  key: string
  title: string
  chars: number
}

export interface ManuscriptResult {
  draftId: string
  title: string
  sections: ManuscriptSectionResult[]
  chars: number
  model: string
}

export interface ClusterRequest {
  question?: string
  roles?: string[]
}

export interface ManuscriptRequest {
  title?: string
  focus?: string
}

export const RESEARCH_CATEGORY_LABEL: Record<ResearchCapabilityCategory, string> = {
  project: '研究航程',
  literature: '文献雷达',
  knowledge: '知识协作',
  analysis: '数据与图表',
  writing: '论文写作',
  compute: '计算任务',
  molecule: '分子工作台',
  collaboration: '协作网络',
  runtime: '运行与用量',
  settings: '设置与主题'
}
