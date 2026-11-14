import type {
  StudioAnnotation,
  StudioNotificationSettings,
  StudioReviewSettings,
  StudioSettings,
  StudioSkill
} from './types'

export const DEFAULT_STUDIO_ANNOTATIONS: StudioAnnotation[] = [
  {
    id: 'polish',
    label: '润色',
    prompt: '只润色这一句：改语法、用词和语气，不改意思和长度。'
  },
  {
    id: 'condense',
    label: '精简',
    prompt: '说得更简洁：去掉重复和多余的话，意思不变。'
  },
  {
    id: 'orphan',
    label: '孤行',
    prompt: '这段最后一行只剩一两个词，微调措辞把它收回去。'
  },
  {
    id: 'transition',
    label: '衔接',
    prompt: '和上一句接不上。补一句过渡，或者呼应前面提过的内容。'
  },
  {
    id: 'verify',
    label: '核实',
    prompt: '对照引用的文献或原始来源核实这里。只在确实有误时修改，并说明核对了什么。'
  }
]

export const DEFAULT_STUDIO_SKILLS: StudioSkill[] = [
  {
    id: 'ai-review',
    name: 'AI 审阅',
    description: '只读论文并留下 PDF 批注，不修改原稿',
    prompt: '只做审阅，输出具体批注与修改建议，不重写全文，不虚构引文。',
    builtin: true,
    enabled: true,
    scope: 'global'
  },
  {
    id: 'math-check',
    name: '检查数学',
    description: '检查符号、公式和证明中的错误',
    prompt: '检查选中段落中的符号、公式与推导；指出错误位置，给出最小修正，不要编造结果。',
    builtin: true,
    enabled: true,
    scope: 'global'
  },
  {
    id: 'unify-terms',
    name: '统一表述',
    description: '统一术语、符号、拼写和引用',
    prompt: '统一选中段落的术语、符号、拼写与引用格式；保留原有事实与数字。',
    builtin: true,
    enabled: true,
    scope: 'global'
  },
  {
    id: 'fix-latex',
    name: '修复 LaTeX 警告',
    description: '修复未定义的引用、内容溢出等编译警告',
    prompt: '修复这段 LaTeX 中未定义引用、重复标签或内容溢出问题；不改变论证与数据。',
    builtin: true,
    enabled: true,
    scope: 'paper'
  },
  {
    id: 'polish',
    name: '润色',
    description: '保留原意，让表达更清晰、行文更流畅',
    prompt: '保留原意，让表达更清晰、行文更流畅；不增加新的事实或结论。',
    builtin: true,
    enabled: true,
    scope: 'global'
  },
  {
    id: 'proofread',
    name: '校对',
    description: '修正错别字、语法和标点，不改写原文',
    prompt: '只修正错别字、语法和标点，不改写原文，不调整段落结构。',
    builtin: true,
    enabled: true,
    scope: 'global'
  },
  {
    id: 'respond-review',
    name: '回应审稿意见',
    description: '根据审稿意见修改论文，并起草逐条回复',
    prompt: '根据审稿意见修改选中内容，并起草逐条回复；每条回复说明改了什么、在哪里改。',
    builtin: true,
    enabled: true,
    scope: 'paper'
  },
  {
    id: 'condense',
    name: '精简',
    description: '保留内容，精简篇幅',
    prompt: '保留全部信息与限定条件，删去重复和空话，压缩篇幅。',
    builtin: true,
    enabled: true,
    scope: 'global'
  }
]

export function createDefaultStudioSettings(): StudioSettings {
  return {
    notifications: {
      enabled: true,
      sound: true,
      scenarios: { reply: 'push', approval: 'push', review: 'push', complete: 'push', error: 'push' }
    },
    review: {
      alternatives: 1,
      defaultView: 'changes',
      verifyReferences: true,
      trackIndirect: false
    },
    annotations: DEFAULT_STUDIO_ANNOTATIONS.map((item) => ({ ...item })),
    skills: DEFAULT_STUDIO_SKILLS.map((item) => ({ ...item }))
  }
}

function annotationFallback(index: number): StudioAnnotation {
  const base = DEFAULT_STUDIO_ANNOTATIONS[index % DEFAULT_STUDIO_ANNOTATIONS.length]
  return { ...base, id: `${base.id}-${index}`, label: `${base.label} ${index + 1}` }
}

function skillFallback(index: number): StudioSkill {
  const base = DEFAULT_STUDIO_SKILLS[index % DEFAULT_STUDIO_SKILLS.length]
  return { ...base, id: `${base.id}-${index}`, name: `${base.name} ${index + 1}`, builtin: false }
}

/** 旧设置可能缺失小节或被手工改坏；统一补齐为可用结构，不丢用户自定义条目。 */
export function normalizeStudioSettings(raw: unknown): StudioSettings {
  const defaults = createDefaultStudioSettings()
  const input = raw && typeof raw === 'object' ? (raw as Partial<StudioSettings>) : {}
  const notifications = (input.notifications && typeof input.notifications === 'object'
    ? input.notifications
    : {}) as Partial<StudioNotificationSettings>
  const review = (input.review && typeof input.review === 'object' ? input.review : {}) as Partial<StudioReviewSettings>
  const scenarios = (notifications.scenarios && typeof notifications.scenarios === 'object'
    ? notifications.scenarios
    : {}) as Partial<StudioNotificationSettings['scenarios']>

  const annotations = (Array.isArray(input.annotations) ? input.annotations : [])
    .map((item, index) =>
      item && typeof item === 'object' && typeof item.label === 'string'
        ? { ...annotationFallback(index), ...item }
        : null
    )
    .filter((item): item is StudioAnnotation => Boolean(item))

  const skills = (Array.isArray(input.skills) ? input.skills : [])
    .map((item, index) =>
      item && typeof item === 'object' && typeof item.name === 'string'
        ? { ...skillFallback(index), ...item }
        : null
    )
    .filter((item): item is StudioSkill => Boolean(item))

  return {
    notifications: {
      enabled: notifications.enabled !== false,
      sound: notifications.sound !== false,
      scenarios: {
        reply: scenarios.reply === 'off' ? 'off' : 'push',
        approval: scenarios.approval === 'off' ? 'off' : 'push',
        review: scenarios.review === 'off' ? 'off' : 'push',
        complete: scenarios.complete === 'off' ? 'off' : 'push',
        error: scenarios.error === 'off' ? 'off' : 'push'
      }
    },
    review: {
      alternatives:
        review.alternatives === undefined
          ? defaults.review.alternatives
          : Math.min(3, Math.max(0, Math.round(Number(review.alternatives) || 0))),
      defaultView: review.defaultView === 'pdf' ? 'pdf' : 'changes',
      verifyReferences: review.verifyReferences !== false,
      trackIndirect: review.trackIndirect === true
    },
    annotations: annotations.length ? annotations : defaults.annotations,
    skills: skills.length ? skills : defaults.skills
  }
}
