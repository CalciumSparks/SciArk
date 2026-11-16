import type { ResearchCapabilityCategory } from './research'

export type SlashWorkflow = 'invoke' | 'literature' | 'cluster' | 'manuscript'

export interface SlashCommand {
  slash: string
  label: string
  category: ResearchCapabilityCategory
  description: string
  argsHint: string
  capability: string
  workflow: SlashWorkflow
  argMode: 'query' | 'json' | 'none'
  argKey?: string
}

export const SLASH_COMMANDS: SlashCommand[] = [
  { slash: 'query', label: '智能文献检索', category: 'literature', description: '中文/英文改写 → 免费与校园来源检索 → AI 相关度排序。', argsHint: '研究问题', capability: 'literature.smartSearch', workflow: 'literature', argMode: 'query' },
  { slash: 'library', label: '检索本地文献库', category: 'literature', description: '在当前课题已收入文献中检索。', argsHint: '关键词', capability: 'papers.search', workflow: 'invoke', argMode: 'query' },
  { slash: 'papers', label: '列出文献库', category: 'literature', description: '列出当前课题的题录。', argsHint: '[limit]', capability: 'papers.list', workflow: 'invoke', argMode: 'none' },
  { slash: 'literature', label: '外部文献检索', category: 'literature', description: '直接调用外部来源检索。', argsHint: '英文/中文查询式', capability: 'literature.search', workflow: 'invoke', argMode: 'query' },
  { slash: 'campus', label: '校园智能检索', category: 'literature', description: '用校园登录会话在隐藏浏览器检索知网/万方/Scholar。', argsHint: '关键词', capability: 'literature.campusSearch', workflow: 'invoke', argMode: 'query' },
  { slash: 'rag', label: '文献库证据检索', category: 'literature', description: '在全文索引中检索证据段落。', argsHint: '关键词', capability: 'rag.search', workflow: 'invoke', argMode: 'query' },
  { slash: 'ask', label: '文献库问答', category: 'literature', description: '基于全文索引回答并给出引用。', argsHint: '问题', capability: 'rag.ask', workflow: 'invoke', argMode: 'query', argKey: 'question' },
  { slash: 'annotations', label: '读取 PDF 批注', category: 'literature', description: '读取某篇文献的批注。', argsHint: 'paperId 或留空取最近', capability: 'pdf.annotations', workflow: 'invoke', argMode: 'query', argKey: 'paperId' },
  { slash: 'project', label: '课题概况', category: 'project', description: '研究问题、类型、阶段与资料计数。', argsHint: '无', capability: 'project.brief', workflow: 'invoke', argMode: 'none' },
  { slash: 'activity', label: '最近活动', category: 'project', description: '最近研究活动记录。', argsHint: '无', capability: 'project.activity', workflow: 'invoke', argMode: 'none' },
  { slash: 'notes', label: '列出笔记', category: 'knowledge', description: '知识库笔记标题、标签与片段。', argsHint: '[limit]', capability: 'notes.list', workflow: 'invoke', argMode: 'none' },
  { slash: 'note', label: '写入笔记', category: 'knowledge', description: '新建知识库笔记，参数用 JSON。', argsHint: '{"title":"…","content":"…"}', capability: 'notes.create', workflow: 'invoke', argMode: 'json' },
  { slash: 'analyses', label: '列出分析', category: 'analysis', description: '统计分析记录与结果摘要。', argsHint: '[limit]', capability: 'analyses.list', workflow: 'invoke', argMode: 'none' },
  { slash: 'charts', label: '列出图表', category: 'analysis', description: '图表标题、类型与图注。', argsHint: '[limit]', capability: 'charts.list', workflow: 'invoke', argMode: 'none' },
  { slash: 'figure', label: '出版级图表规范', category: 'analysis', description: 'scientific-figure-making 调色板、模板与导出规格。', argsHint: '无', capability: 'figure.guide', workflow: 'invoke', argMode: 'none' },
  { slash: 'drafts', label: '列出文稿', category: 'writing', description: '写作舱文稿、章节与字数。', argsHint: '[limit]', capability: 'drafts.list', workflow: 'invoke', argMode: 'none' },
  { slash: 'section', label: '写入文稿章节', category: 'writing', description: '把 Markdown 写入指定文稿章节，参数用 JSON。', argsHint: '{"draftId":"…","title":"讨论","content":"…"}', capability: 'draft.section', workflow: 'invoke', argMode: 'json' },
  { slash: 'manuscript', label: '一键成稿', category: 'writing', description: '生成大纲、逐节写正文并保存到写作舱。', argsHint: '[标题/重点]', capability: 'manuscript', workflow: 'manuscript', argMode: 'query' },
  { slash: 'longform', label: '生成长文架构', category: 'writing', description: '生成多中心、分部/章的长文蓝图，参数用 JSON。', argsHint: '{"targetChars":60000,"centersHint":"三个中心"}', capability: 'writing.longformPlan', workflow: 'invoke', argMode: 'json' },
  { slash: 'longform-next', label: '起草下一章', category: 'writing', description: '按长文蓝图起草下一章并建立快照。', argsHint: '[chapterId]', capability: 'writing.longformChapter', workflow: 'invoke', argMode: 'query', argKey: 'chapterId' },
  { slash: 'longform-audit', label: '长文结构审计', category: 'writing', description: '检查缺章、篇幅、引用、跨章重复与中心覆盖。', argsHint: '无', capability: 'writing.longformAudit', workflow: 'invoke', argMode: 'none' },
  { slash: 'longform-status', label: '长文进度', category: 'writing', description: '读取长文架构、已起草章数与下一章。', argsHint: '无', capability: 'writing.longformStatus', workflow: 'invoke', argMode: 'none' },
  { slash: 'jobs', label: '列出计算任务', category: 'compute', description: 'Python/R 任务与状态。', argsHint: '[limit]', capability: 'jobs.list', workflow: 'invoke', argMode: 'none' },
  { slash: 'run-code', label: '提交计算任务', category: 'compute', description: '提交 Python/R 脚本；执行前需确认。', argsHint: '{"kind":"python","title":"…","code":"…"}', capability: 'jobs.create', workflow: 'invoke', argMode: 'json' },
  { slash: 'runs', label: '列出深度研究', category: 'runtime', description: '持久深度研究运行与状态。', argsHint: '[limit]', capability: 'runs.list', workflow: 'invoke', argMode: 'none' },
  { slash: 'research', label: '启动深度研究', category: 'runtime', description: '启动持久研究，离开页面也不中断。', argsHint: '研究问题', capability: 'runs.start', workflow: 'invoke', argMode: 'query', argKey: 'question' },
  { slash: 'usage', label: '用量与成本', category: 'runtime', description: 'Token、缓存命中与估算成本。', argsHint: '[days]', capability: 'usage.summary', workflow: 'invoke', argMode: 'none' },
  { slash: 'lan', label: '协作网络状态', category: 'collaboration', description: '设备、成员、负责人与动态密码。', argsHint: '无', capability: 'lan.status', workflow: 'invoke', argMode: 'none' },
  { slash: 'smiles', label: '解析 SMILES', category: 'molecule', description: '解析结构并返回分子式/分子量/原子键数。', argsHint: 'CCO', capability: 'molecule.smiles', workflow: 'invoke', argMode: 'query', argKey: 'smiles' },
  { slash: 'settings', label: '设置摘要', category: 'settings', description: '模型、主题、来源等非敏感设置。', argsHint: '无', capability: 'settings.summary', workflow: 'invoke', argMode: 'none' },
  { slash: 'ester-open', label: '在 Ester 中打开项目', category: 'collaboration', description: '用 Ester-Studio 打开 .es 项目；可用 ESTER_EXE 指定可执行文件。', argsHint: 'D:/papers/demo/demo.es', capability: 'interop.esterOpen', workflow: 'invoke', argMode: 'query', argKey: 'path' },
  { slash: 'papilot-open', label: '在 Papilot 中打开', category: 'collaboration', description: '启动本地 Papilot 并打开一个 LaTeX 项目文件夹。', argsHint: 'D:/papers/papilot-demo', capability: 'interop.papilotOpen', workflow: 'invoke', argMode: 'query', argKey: 'folder' },
  { slash: 'papilot-task', label: '向 Papilot 提交任务', category: 'collaboration', description: '在 Papilot 中打开项目并提交写作任务，参数用 JSON。会修改外部项目。', argsHint: '{"folder":"D:/papers/papilot-demo","prompt":"把摘要改得更具体"}', capability: 'interop.papilotTask', workflow: 'invoke', argMode: 'json' },
  { slash: 'papilot-state', label: 'Papilot 状态', category: 'collaboration', description: '启动并读取 Papilot 的项目与任务状态。', argsHint: '无', capability: 'interop.papilotState', workflow: 'invoke', argMode: 'none' },
  { slash: 'cluster', label: '多智能体集群', category: 'analysis', description: '四个角色并行论证并综合。', argsHint: '研究问题', capability: 'cluster', workflow: 'cluster', argMode: 'query' }
]

export const SLASH_BY_COMMAND = new Map(SLASH_COMMANDS.map((command) => [command.slash, command]))

export interface ParsedSlash {
  command: SlashCommand
  args: string
  raw: string
}

export function parseSlash(input: string): ParsedSlash | null {
  const text = input.trim()
  if (!text.startsWith('/')) return null
  const match = text.match(/^\/([a-z][a-z0-9-]*)(?:\s+([\s\S]*))?$/i)
  if (!match) return null
  const command = SLASH_BY_COMMAND.get(match[1].toLowerCase())
  if (!command) return null
  return { command, args: (match[2] ?? '').trim(), raw: text }
}

export function slashArgs(command: SlashCommand, args: string): Record<string, unknown> {
  const text = args.trim()
  if (command.argMode === 'none' || !text) return {}
  if (command.argMode === 'json') {
    try {
      const parsed = JSON.parse(text) as unknown
      return parsed && typeof parsed === 'object' ? (parsed as Record<string, unknown>) : {}
    } catch {
      return { text }
    }
  }
  return { [command.argKey ?? 'query']: text }
}

export function slashMatches(query: string): SlashCommand[] {
  const value = query.trim().replace(/^\//, '').toLowerCase()
  if (!value) return SLASH_COMMANDS
  return SLASH_COMMANDS.filter(
    (command) =>
      command.slash.includes(value) ||
      command.label.toLowerCase().includes(value) ||
      command.capability.toLowerCase().includes(value)
  )
}

