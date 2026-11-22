import { useEffect, useMemo, useState } from 'react'
import {
  ArrowRight,
  ArrowSquareOut,
  CaretDown,
  Check,
  ClockCounterClockwise,
  Funnel,
  Globe,
  GraduationCap,
  MagnifyingGlass,
  Plus,
  Sparkle,
  SpinnerGap,
  WarningCircle,
  X
} from '@phosphor-icons/react'
import type {
  LiteratureSourceId,
  Paper,
  Project,
  SearchHistoryEntry,
  SearchResponse,
  SearchResultPaper,
  SearchSourceReport
} from '@shared/types'
import { LITERATURE_SOURCES, SOURCE_BY_ID } from '@shared/sources'
import { campusSearchAccess } from '@shared/campusSearch'
import { effectiveCampusTemplates } from '@shared/campusRegistry'
import { buildSearchStrategyMessages } from '@shared/prompts'
import { SmartSearchPanel } from '@/components/literature/SmartSearchPanel'
import { combineSearchResponses } from '@shared/searchMerge'
import { extractQueryTerms } from '@shared/queryClean'
import { parseSearchStrategy, type SearchStrategy } from '@shared/validation'
import { buildLocalSearchStrategy, buildThesaurusQuery, collectThesaurusTerms } from '@shared/searchStrategy'
import { useAppStore } from '@/store/app'
import { getAPI, readableError, userFacingError } from '@/lib/api'
import { runAI } from '@/lib/ai'
import { copyToClipboard } from '@/lib/clipboard'
import { openCampus } from '@/components/layout/Sidebar'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { Spinner } from '@/components/ui/Field'
import { EmptyState } from '@/components/ui/Field'
import { Segmented } from '@/components/ui/Tabs'
import { cx, formatShortDate, splitAuthors, timeAgo } from '@/lib/format'

const CHIP_STOPWORDS = new Set(['还是', '是', '的', '和', '与', '在', '中', '对', '了', '吗', '呢', '一个', '什么', '如何', '这个', '那个'])

const SUGGESTIONS = [
  { label: '睡眠限制如何影响大学生抑制控制？', query: 'sleep restriction inhibitory control young adults' },
  { label: '肠道菌群与抑郁症的关联证据', query: 'gut microbiome depression systematic review' },
  { label: '大语言模型在学术写作中的可靠性', query: 'large language models academic writing reliability' },
  { label: '钙钛矿太阳能电池的稳定性瓶颈', query: 'perovskite solar cell stability degradation' }
]

interface SearchViewProps {
  project: Project
  papers: Paper[]
  history: SearchHistoryEntry[]
  initialTarget?: string
  onOpenImport: () => void
  onPapersChanged: () => Promise<void>
  onOpenLibrary: () => void
  onOpenReview: () => void
}


export function SearchView({
  project,
  papers,
  history,
  onOpenImport,
  onPapersChanged,
  onOpenLibrary,
  onOpenReview
}: SearchViewProps): React.JSX.Element {
  const settings = useAppStore((s) => s.settings)!
  const setSettings = useAppStore((s) => s.setSettings)
  const setPage = useAppStore((s) => s.setPage)
  const setHelpOpen = useAppStore((s) => s.setHelpOpen)
  const [sources, setSources] = useState<LiteratureSourceId[]>(settings.literature.enabledSources)
  const [query, setQuery] = useState(project.title || '')
  const [yearFrom, setYearFrom] = useState('')
  const [yearTo, setYearTo] = useState('')
  const [openOnly, setOpenOnly] = useState(settings.literature.defaultOpenAccessOnly)
  const [subjectFirst, setSubjectFirst] = useState(true)
  const [showFilters, setShowFilters] = useState(false)
  const [searching, setSearching] = useState(false)
  const [response, setResponse] = useState<SearchResponse | null>(null)
  const [error, setError] = useState('')
  const [selected, setSelected] = useState<string[]>([])
  const [expanded, setExpanded] = useState<string | null>(null)
  const [adding, setAdding] = useState(false)
  const [sort, setSort] = useState<'relevance' | 'year' | 'citations'>('relevance')
  const [strategy, setStrategy] = useState<SearchStrategy | null>(null)
  const [strategyOpen, setStrategyOpen] = useState(false)
  const [strategyLoading, setStrategyLoading] = useState(false)
  const [strategyRaw, setStrategyRaw] = useState('')
  const [strategyError, setStrategyError] = useState('')
  const [resultFilter, setResultFilter] = useState('')
  const [activeKeywords, setActiveKeywords] = useState<string[]>([])

  useEffect(() => {
    setQuery(project.title || '')
    setResponse(null)
    setSelected([])
    setActiveKeywords([])
  }, [project.id])
  const isEntitled = Boolean(settings.ai.hasApiKey)

  const addedKeys = useMemo(() => {
    const keys = new Set<string>()
    for (const paper of papers) {
      if (paper.doi) keys.add(paper.doi.toLowerCase())
      keys.add(paper.title.toLowerCase().replace(/[^\p{L}\p{N}]/gu, ''))
    }
    return keys
  }, [papers])

  const isAdded = (result: SearchResultPaper): boolean =>
    Boolean(result.alreadyAdded) ||
    (result.doi ? addedKeys.has(result.doi.toLowerCase()) : false) ||
    addedKeys.has(result.title.toLowerCase().replace(/[^\p{L}\p{N}]/gu, ''))

  const campusTemplates = useMemo(
    () => effectiveCampusTemplates(settings.campus),
    [settings.campus]
  )

  const campusAccess = (id: LiteratureSourceId): 'auto' | 'manual' =>
    campusSearchAccess(id, campusTemplates)

  const toggleSource = (id: LiteratureSourceId): void => {
    const next = sources.includes(id) ? sources.filter((source) => source !== id) : [...sources, id]
    setSources(next)
    void getAPI()
      .settings.save({ literature: { enabledSources: next } })
      .then(setSettings)
      .catch(() => undefined)
  }

  const runSearch = async (searchQuery = query, extraQueries: string[] = []): Promise<void> => {
    const primary = searchQuery
      .split(/\s*\|\|\s*|\n+/)
      .map((item) => item.trim())
      .filter(Boolean)
    const queries = [...primary, ...extraQueries].map((item) => item.trim()).filter((item) => item.length >= 2)
    const thesaurusQueries = subjectFirst
      ? queries
          .filter((item) => /[A-Za-z]/.test(item))
          .map((item) => buildThesaurusQuery(strategy, item))
          .filter((item): item is string => typeof item === 'string' && item.length > 0 && !queries.includes(item))
      : []
    const effectiveQueries = [...queries, ...thesaurusQueries]
    if (!queries.length) {
      setError('检索式至少需要 2 个字符；可用 || 分隔中英文两条检索式一起搜索。')
      return
    }
    if (!sources.length) {
      setError('至少选择一个文献来源。')
      return
    }
    setSearching(true)
    setError('')
    setResponse(null)
    setSelected([])
    setExpanded(null)
    setResultFilter('')
    setActiveKeywords([])
    try {
      const responses: SearchResponse[] = []
      for (const item of effectiveQueries) {
        responses.push(
          await getAPI().papers.search(project.id, {
            query: item,
            sources,
            yearFrom: yearFrom ? Number(yearFrom) : null,
            yearTo: yearTo ? Number(yearTo) : null,
            openAccessOnly: openOnly,
            limit: settings.literature.maxResultsPerSource
          })
        )
      }
      const result = responses.length === 1 ? responses[0] : combineSearchResponses(responses, effectiveQueries)
      setResponse(result)
      await onPapersChanged().catch(() => undefined)
      if (!result.results.length) {
        const failed = result.reports.filter((r) => r.status === 'error')
        setError(
          failed.length
            ? `没有检索到结果；${failed.length} 个来源暂时不可用。可调整关键词或稍后重试。`
            : '没有检索到结果。尝试更宽泛的英文关键词，或关闭年份筛选。'
        )
      }
    } catch (err) {
      setError(userFacingError(err))
    } finally {
      setSearching(false)
    }
  }

  const sortedResults = useMemo(() => {
    const results = [...(response?.results ?? [])]
    if (sort === 'year') results.sort((a, b) => (b.year ?? 0) - (a.year ?? 0))
    else if (sort === 'citations') results.sort((a, b) => (b.citationCount ?? 0) - (a.citationCount ?? 0))
    return results
  }, [response, sort])

  const keyFor = (result: SearchResultPaper): string =>
    result.doi?.toLowerCase() ||
    `${result.title.toLowerCase().replace(/[^\p{L}\p{N}]/gu, '')}|${result.year ?? ''}|${result.source}`

  const selectedResults = useMemo(
    () => sortedResults.filter((result) => selected.includes(keyFor(result))),
    [sortedResults, selected]
  )

  const filterTerms = resultFilter.trim().toLowerCase().split(/\s+/).filter(Boolean)
  const keywordOptions = useMemo(() => {
    const source = [
      ...(strategy ? strategy.concepts.flatMap((concept) => concept.terms) : []),
      ...extractQueryTerms(query, 20)
    ]
    const seen = new Set<string>()
    const options: string[] = []
    for (const raw of source) {
      const term = raw.trim()
      if (!term) continue
      const key = term.toLowerCase()
      if (seen.has(key)) continue
      seen.add(key)
      options.push(term)
    }
    const haystacks = sortedResults.map((result) =>
      [result.title, result.abstract, result.venue, ...(result.authors ?? [])].join(' ').toLowerCase()
    )
    const withCounts = options.map((term) => ({
      term,
      count: haystacks.filter((text) => text.includes(term.toLowerCase())).length
    }))
    return withCounts
      .filter((item) => item.count > 0 && !CHIP_STOPWORDS.has(item.term))
      .sort((a, b) => b.count - a.count)
      .slice(0, 24)
  }, [strategy, query, sortedResults])

  const visibleResults = useMemo(() => {
    if (!filterTerms.length && !activeKeywords.length) return sortedResults
    return sortedResults.filter((result) => {
      const haystack = [result.title, result.abstract, result.venue, ...(result.authors ?? [])]
        .join(' ')
        .toLowerCase()
      if (filterTerms.length && !filterTerms.every((term) => haystack.includes(term))) return false
      if (activeKeywords.length && !activeKeywords.some((term) => haystack.includes(term.toLowerCase()))) return false
      return true
    })
  }, [sortedResults, resultFilter, activeKeywords])

  const toggleKeyword = (term: string): void => {
    setActiveKeywords((prev) => (prev.includes(term) ? prev.filter((item) => item !== term) : [...prev, term]))
  }

  const allVisibleSelected =
    visibleResults.length > 0 && visibleResults.every((result) => selected.includes(keyFor(result)))

  const toggleSelectAll = (): void => {
    const keys = visibleResults.map(keyFor)
    setSelected((prev) => {
      if (keys.every((key) => prev.includes(key))) return prev.filter((key) => !keys.includes(key))
      return [...new Set([...prev, ...keys])]
    })
  }

  const addResults = async (results: SearchResultPaper[]): Promise<void> => {
    if (!results.length) return
    setAdding(true)
    try {
      const payload = results.map(({ alreadyAdded: _already, ...rest }) => rest)
      const added = await getAPI().papers.add(project.id, payload)
      await onPapersChanged()
      setSelected([])
      toast.success(
        `收入 ${added.added.length} 篇文献${added.duplicates ? `，跳过重复 ${added.duplicates} 篇` : ''}。`
      )
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setAdding(false)
    }
  }

  const loadStrategy = async (): Promise<void> => {
    if (!query.trim()) {
      setError('先写一个研究问题或关键词，再让 AI 拆解检索式。')
      return
    }
    if (!isEntitled) {
      toast.info('AI 检索式设计需要连接模型。也可以直接检索或手动扩充关键词。')
      setPage('settings')
      return
    }
    setStrategyLoading(true)
    setStrategyError('')
    setStrategy(null)
    setStrategyRaw('')
    setStrategyOpen(true)
    try {
      const raw = await runAI({
        messages: buildSearchStrategyMessages(query, project.field),
        agentId: 'scout',
        json: true
      })
      setStrategyRaw(raw)
      const parsed = parseSearchStrategy(raw)
      if (parsed) setStrategy(parsed)
      else setStrategyError('模型这次没有返回可解析的结构。可以重新生成，或从下方原始输出里手动取用检索式。')
    } catch (err) {
      setStrategyError(readableError(err))
    } finally {
      setStrategyLoading(false)
    }
  }

  const applyStrategy = (text: string): void => {
    setQuery(text)
    setStrategyOpen(false)
    toast.info('检索式已填入。确认来源后开始检索。')
  }

  const total = response?.results.length ?? 0
  const showLanding = !searching && !response && !error

  return (
    <div className="search-view">
      <SmartSearchPanel projectId={project.id} />
      <section className="search-console" aria-label="文献检索">
        <div className="search-console__head">
          <div className="row" style={{ gap: 8 }}>
            <span className="status-dot status-dot--live" />
            <span className="eyebrow">LITERATURE RADAR / 文献雷达</span>
          </div>
          <div className="search-console__sources-count">
            已启用 {sources.length} / {LITERATURE_SOURCES.length} 个来源 · 开放获取优先
          </div>
        </div>
        <form
          className="search-bar"
          onSubmit={(event) => {
            event.preventDefault()
            void runSearch()
          }}
        >
          <MagnifyingGlass size={21} className="search-bar__icon" />
          <input
            className="search-bar__input"
            value={query}
            onChange={(event) => setQuery(event.currentTarget.value)}
            placeholder="输入研究问题、关键词或布尔检索式…（中英文两式可用 || 分隔）"
            aria-label="文献检索式"
          />
          {query ? (
            <button type="button" className="search-bar__clear" onClick={() => setQuery('')} aria-label="清空检索式">
              <X size={14} />
            </button>
          ) : null}
          <Button
            type="submit"
            variant="primary"
            size="lg"
            loading={searching}
            icon={<MagnifyingGlass size={16} />}
          >
            检索
          </Button>
        </form>

        <div className="search-console__tools">
          <div className="source-picker" aria-label="文献来源">
            {LITERATURE_SOURCES.filter((source) => !source.campus).map((source) => (
              <button
                type="button"
                key={source.id}
                className={cx('source-toggle', sources.includes(source.id) && 'is-on')}
                onClick={() => toggleSource(source.id)}
                title={source.description}
              >
                <span className="source-toggle__check">
                  {sources.includes(source.id) ? <Check size={9} /> : null}
                </span>
                {source.shortName}
              </button>
            ))}
          </div>
          <details className="source-campus-picker">
            <summary>
              <GraduationCap size={13} /> 校园订阅来源 · {LITERATURE_SOURCES.filter((source) => source.campus).length} 个
            </summary>
            <div className="source-picker source-picker--campus" aria-label="校园文献来源">
              {LITERATURE_SOURCES.filter((source) => source.campus).map((source) => {
                const access = campusAccess(source.id)
                return (
                  <button
                    type="button"
                    key={source.id}
                    className={cx('source-toggle', sources.includes(source.id) && 'is-on')}
                    onClick={() => toggleSource(source.id)}
                    title={source.description}
                  >
                    <span className="source-toggle__check">
                      {sources.includes(source.id) ? <Check size={9} /> : null}
                    </span>
                    {source.shortName}
                    <span
                      className={cx('source-access', `source-access--${access}`)}
                      title={
                        access === 'auto'
                          ? '内置检索地址或已配置检索模板，可由 AI Agent 自动检索'
                          : '没有稳定的 GET 检索入口；需先在校园窗口打开该库'
                      }
                    >
                      {access === 'auto' ? '自动检索' : '手动进入'}
                    </span>
                  </button>
                )
              })}
            </div>
            {settings.campus.school ? (
              <p className="source-campus-school">
                <GraduationCap size={12} /> 已选择 {settings.campus.school.name}：这些校园来源会自动使用学校 WebVPN 派生的检索模板。
              </p>
            ) : null}
            <p className="source-campus-note">
              30 个学校订阅库与知网 / 万方 / Google Scholar 都是独立来源，可分别启闭。<br />
              <b>自动检索</b>：有内置入口或已配置模板，AI Agent 可直接查询；
              <b>手动进入</b>：先打开校园窗口中的该库页面，再调用当前页接管。
            </p>
          </details>
          <div className="search-console__tool-actions">
            <button type="button" className="tool-btn" onClick={() => setShowFilters((v) => !v)}>
              <Funnel size={13} /> 筛选
              <CaretDown size={11} style={{ transform: showFilters ? 'rotate(180deg)' : undefined, transition: 'transform .15s' }} />
            </button>
            <button type="button" className="tool-btn tool-btn--ai" onClick={() => void loadStrategy()}>
              {strategyLoading ? <Spinner size={12} /> : <Sparkle size={13} />}
              AI 拆解检索式
            </button>
          </div>
        </div>

        {showFilters ? (
          <div className="search-filters">
            <Field label="年份从">
              <input className="input" inputMode="numeric" placeholder="不限" value={yearFrom} onChange={(e) => setYearFrom(e.currentTarget.value.replace(/\D/g, '').slice(0, 4))} />
            </Field>
            <Field label="年份到">
              <input className="input" inputMode="numeric" placeholder="不限" value={yearTo} onChange={(e) => setYearTo(e.currentTarget.value.replace(/\D/g, '').slice(0, 4))} />
            </Field>
            <Field label="全文偏好">
              <label className="check" style={{ paddingTop: 8 }}>
                <input type="checkbox" checked={openOnly} onChange={(e) => setOpenOnly(e.currentTarget.checked)} />
                <span>只返回标注为开放获取的记录</span>
              </label>
            </Field>
            <Field label="主题词">
              <label className="check" style={{ paddingTop: 8 }}>
                <input
                  type="checkbox"
                  checked={subjectFirst}
                  onChange={(e) => setSubjectFirst(e.currentTarget.checked)}
                  disabled={!strategy}
                />
                <span>优先用 MeSH / LCSH / FAST 追加一轮检索</span>
              </label>
            </Field>
            <div className="search-filter-note">
              <Globe size={14} />
              <span>免费源只保证题录可检索；开放获取状态来自来源标注，存在滞后。</span>
            </div>
          </div>
        ) : null}

        {strategyOpen ? (
          <div className="strategy-card">
            <div className="strategy-card__head">
              <div className="row" style={{ gap: 8 }}>
                <Sparkle size={14} style={{ color: 'var(--red)' }} />
                <b>检索策略建议</b>
                <span className="tag tag--signal">文献侦察员</span>
              </div>
              <button type="button" className="modal__close" style={{ width: 24, height: 24 }} onClick={() => setStrategyOpen(false)} aria-label="关闭检索策略">
                <X size={14} />
              </button>
            </div>
            {strategyLoading ? (
              <div className="strategy-loading">
                <Spinner size={18} />
                <div>
                  <b>正在拆解概念与同义词…</b>
                  <span>把中文问题转成可执行的跨语言检索式</span>
                </div>
              </div>
            ) : strategyError ? (
              <div className="strategy-error">
                <span>{strategyError}</span>
                <div className="row" style={{ gap: 8, margin: '8px 0' }}>
                  <Button size="sm" variant="primary" loading={strategyLoading} onClick={() => void loadStrategy()}>
                    重新生成
                  </Button>
                  <Button
                    size="sm"
                    onClick={() => {
                      const fallback = buildLocalSearchStrategy(query)
                      if (fallback) {
                        setStrategy(fallback)
                        setStrategyError('')
                        toast.info('已用本地规则拆出检索式；建议再人工补充同义词。')
                      }
                    }}
                  >
                    用本地规则生成
                  </Button>
                  {strategyRaw ? (
                    <Button
                      size="sm"
                      onClick={() => {
                        void copyToClipboard(strategyRaw).then((copied) => {
                          if (copied) toast.info('已复制原始输出。')
                        })
                      }}
                    >
                      复制原始输出
                    </Button>
                  ) : null}
                </div>
                {strategyRaw ? <pre>{strategyRaw}</pre> : null}
              </div>
            ) : strategy ? (
              <div className="strategy-body">
                <div className="strategy-concepts">
                  {strategy.concepts.map((concept, i) => (
                    <div key={`${concept.label}-${i}`} className="strategy-concept">
                      <span className="eyebrow">{concept.label || `概念 ${i + 1}`}</span>
                      <div className="row" style={{ flexWrap: 'wrap', gap: 4 }}>
                        {concept.terms.map((term) => <span key={term} className="tag">{term}</span>)}
                        {concept.mesh.map((term) => <span key={term} className="tag tag--sky">MeSH · {term}</span>)}
                        {(concept.lcsh ?? []).map((term) => <span key={term} className="tag tag--sky">LCSH · {term}</span>)}
                        {(concept.fast ?? []).map((term) => <span key={term} className="tag tag--sky">FAST · {term}</span>)}
                      </div>
                    </div>
                  ))}
                </div>
                <div className="strategy-query">
                  <span className="eyebrow">BOOLEAN / 英文检索式</span>
                  <code>{strategy.booleanQuery || '未生成'}</code>
                  <div className="row" style={{ gap: 7, marginTop: 8, flexWrap: 'wrap' }}>
                    <Button size="sm" variant="primary" onClick={() => applyStrategy(strategy.booleanQuery)}>使用英文检索式</Button>
                    {strategy.chineseQuery ? (
                      <Button size="sm" onClick={() => applyStrategy(strategy.chineseQuery)}>使用中文检索式</Button>
                    ) : null}
                    {strategy.chineseQuery && strategy.booleanQuery ? (
                      <Button
                        size="sm"
                        variant="default"
                        onClick={() => {
                          setStrategyOpen(false)
                          setQuery(strategy.booleanQuery)
                          void runSearch(strategy.booleanQuery, [strategy.chineseQuery])
                        }}
                      >
                        中英文一起检索
                      </Button>
                    ) : null}
                  </div>
                </div>
                <div className="strategy-scope-grid">
                  <div>
                    <span className="label">建议纳入</span>
                    <ul>{strategy.inclusion.map((item) => <li key={item}>{item}</li>)}</ul>
                  </div>
                  <div>
                    <span className="label">建议排除</span>
                    <ul>{strategy.exclusion.map((item) => <li key={item}>{item}</li>)}</ul>
                  </div>
                </div>
                {strategy.warnings.length ? (
                  <div className="strategy-warning">
                    <WarningCircle size={14} />
                    <span>{strategy.warnings.join('；')}</span>
                  </div>
                ) : null}
              </div>
            ) : null}
          </div>
        ) : null}

        {error ? (
          <div className="inline-error" style={{ margin: '14px 0 0' }}>
            <span>{error}</span>
            {response ? <button type="button" className="link-btn" onClick={() => setError('')}>保留结果</button> : null}
          </div>
        ) : null}
      </section>

      {showLanding ? (
        <div className="search-landing">
          <div className="search-start">
            <div className="eyebrow">START A SWEEP / 开始一次扫描</div>
            <h2 className="search-start__title">从一个问题开始，而不是一条空白检索式。</h2>
            <p>
              默认查询 6 个免费开放来源；题录合并去重后进入同一张证据表。你可以在结果页选择文献、收入项目库，再交给综述编纂员。
            </p>
            <div className="suggestion-list">
              {SUGGESTIONS.map((suggestion, i) => (
                <button
                  type="button"
                  key={suggestion.label}
                  className="suggestion-row"
                  onClick={() => {
                    setQuery(suggestion.query)
                    void runSearch(suggestion.query)
                  }}
                >
                  <span className="mono">0{i + 1}</span>
                  <span>{suggestion.label}</span>
                  <ArrowRight size={13} />
                </button>
              ))}
            </div>
          </div>
          <div className="search-side">
            <div className="search-hist">
              <div className="search-side__head">
                <div className="row" style={{ gap: 7 }}><ClockCounterClockwise size={14} /><b>最近检索</b></div>
                <span className="mono text-xs muted">{history.length}</span>
              </div>
              {history.length ? (
                history.slice(0, 5).map((item) => (
                  <button
                    key={item.id}
                    type="button"
                    className="search-hist__row"
                    onClick={() => {
                      setQuery(item.query)
                      void runSearch(item.query)
                    }}
                  >
                    <div>
                      <span className="search-hist__q">{item.query}</span>
                      <span className="search-hist__meta">{item.resultCount} 条结果 · {formatShortDate(item.createdAt)}</span>
                    </div>
                    <ArrowRight size={12} />
                  </button>
                ))
              ) : (
                <div className="search-side__empty">还没有检索记录。<br />上面的问题可以直接开始。</div>
              )}
            </div>
            <div className="search-source-map">
              <div className="search-side__head">
                <div className="row" style={{ gap: 7 }}><Globe size={14} /><b>开放来源</b></div>
                <span className="tag tag--signal">默认免费</span>
              </div>
              <div className="source-map-grid">
                {LITERATURE_SOURCES.map((source) => (
                  <div key={source.id} className="source-map-cell">
                    <span className="source-map-cell__name">{source.shortName}</span>
                    <span>{source.domain}</span>
                  </div>
                ))}
              </div>
              <button type="button" className="link-btn" onClick={onOpenImport}>
                <GraduationCap size={13} /> 知网题录从这里导入
              </button>
              <button type="button" className="link-btn" onClick={() => setHelpOpen(true, 'sources')}>
                <Globe size={13} /> 查看全部开放资源
              </button>
            </div>
          </div>
        </div>
      ) : null}

      {searching ? (
        <section className="search-loading">
          <div className="search-loading__head">
            <div>
              <div className="eyebrow" style={{ color: 'var(--red)' }}>SWEEPING / 扫描中</div>
              <h2 className="serif">正在穿过开放文献库…</h2>
            </div>
            <span className="mono text-xs muted">{sources.length} SOURCES</span>
          </div>
          <div className="scan-grid">
            {sources.map((source, index) => (
              <div key={source} className="scan-cell" style={{ animationDelay: `${index * 80}ms` }}>
                <span className="scan-cell__dot" />
                <span>{SOURCE_BY_ID[source]?.name}</span>
                <span className="mono">读取中</span>
              </div>
            ))}
          </div>
          <div className="scan-line"><span /></div>
        </section>
      ) : null}

      {response && !searching ? (
        <div className="search-results">
          <div className="search-results__main">
            <div className="results-head">
              <div>
                <div className="eyebrow">RESULT SET / 结果</div>
                <h2 className="results-title">
                  {visibleResults.length !== response.results.length
                    ? `${visibleResults.length} / ${response.results.length} 条`
                    : `${response.results.length} 条`}
                  <span className="results-title__sub"> · {response.tookMs} ms</span>
                </h2>
                <div className="results-meta">
                  检索「{response.query}」· 合并前 {response.totalBeforeDedupe} 条 · 去重 {response.duplicatesRemoved} 条
                </div>
              </div>
              <div className="results-head__tools">
                <div className="results-filter">
                  <MagnifyingGlass size={12} />
                  <input
                    value={resultFilter}
                    onChange={(event) => setResultFilter(event.currentTarget.value)}
                    placeholder="筛选标题 / 摘要 / 作者"
                    aria-label="筛选检索结果"
                  />
                  {resultFilter ? (
                    <button type="button" onClick={() => setResultFilter('')} aria-label="清除筛选">
                      <X size={11} />
                    </button>
                  ) : null}
                </div>
                <Button
                  size="sm"
                  variant={allVisibleSelected ? 'default' : 'ghost'}
                  disabled={!visibleResults.length}
                  onClick={toggleSelectAll}
                >
                  {allVisibleSelected ? '取消全选' : `全选${resultFilter ? '筛选结果' : ''}`}
                </Button>
                <SelectSort value={sort} onChange={setSort} />
                <Button
                  size="sm"
                  variant="default"
                  disabled={!selectedResults.length || adding}
                  loading={adding}
                  icon={<Plus size={13} />}
                  onClick={() => void addResults(selectedResults)}
                >
                  收入已选{selectedResults.length ? ` (${selectedResults.length})` : ''}
                </Button>
              </div>
            </div>
            {keywordOptions.length ? (
              <div className="result-keywords">
                <span className="eyebrow">按检索词筛选</span>
                {keywordOptions.map((option) => (
                  <button
                    key={option.term}
                    type="button"
                    className={cx('keyword-chip', activeKeywords.includes(option.term) && 'is-on')}
                    onClick={() => toggleKeyword(option.term)}
                  >
                    {option.term}
                    <span className="keyword-chip__count">{option.count}</span>
                  </button>
                ))}
                {activeKeywords.length ? (
                  <button type="button" className="link-btn" onClick={() => setActiveKeywords([])}>清除关键词</button>
                ) : null}
              </div>
            ) : null}
            <div className="result-list">
              {visibleResults.map((result, index) => {
                const key = keyFor(result)
                const active = selected.includes(key)
                const added = isAdded(result)
                const expandedHere = expanded === key
                return (
                  <article key={key} className={cx('result-row', active && 'is-selected', added && 'is-added')}>
                    <button
                      type="button"
                      className="result-check"
                      aria-label={active ? '取消选择' : '选择文献'}
                      onClick={() => setSelected((prev) => (prev.includes(key) ? prev.filter((k) => k !== key) : [...prev, key]))}
                    >
                      {active ? <Check size={11} /> : null}
                    </button>
                    <div className="result-main">
                      <div className="result-meta-row">
                        <span className={cx('result-source', `result-source--${result.source}`)}>{SOURCE_BY_ID[result.source]?.shortName ?? result.source}</span>
                        {result.openAccess ? <span className="tag tag--signal">OA</span> : null}
                        {result.type ? <span className="tag">{result.type}</span> : null}
                        <span className="mono">{result.year ?? 'n.d.'}</span>
                        {result.citationCount !== null ? <span className="muted">被引 {result.citationCount}</span> : null}
                      </div>
                      <button type="button" className="result-title" onClick={() => setExpanded(expandedHere ? null : key)}>
                        {result.title}
                      </button>
                      <div className="result-sub">
                        <span>{splitAuthors(result.authors)}</span>
                        {result.venue ? <><span className="result-sep">·</span><span>{result.venue}</span></> : null}
                      </div>
                      {expandedHere ? (
                        <div className="result-expanded">
                          <p>{result.abstract || '该来源没有提供摘要。可打开原文或 DOI 页面进一步判断。'}</p>
                          <div className="result-actions">
                            {added ? (
                              <span className="result-added"><Check size={12} /> 已在文献库</span>
                            ) : (
                              <Button size="sm" variant="primary" loading={adding} onClick={() => void addResults([result])}>
                                收入文献库
                              </Button>
                            )}
                            {result.url ? (
                              <Button size="sm" variant="ghost" icon={<ArrowSquareOut size={12} />} onClick={() => void getAPI().app.openExternal(result.url!).catch(() => toast.error('无法打开链接。'))}>
                                打开来源页面
                              </Button>
                            ) : null}
                            {result.pdfUrl ? (
                              <Button size="sm" variant="ghost" icon={<ArrowSquareOut size={12} />} onClick={() => void getAPI().app.openExternal(result.pdfUrl!).catch(() => toast.error('无法打开 PDF。'))}>
                                PDF
                              </Button>
                            ) : null}
                          </div>
                        </div>
                      ) : result.abstract ? (
                        <p className="result-abstract">{result.abstract}</p>
                      ) : (
                        <p className="result-abstract result-abstract--empty">该来源未提供摘要。</p>
                      )}
                    </div>
                    <div className="result-side">
                      {added ? (
                        <span className="result-added result-added--compact"><Check size={11} /> 已收入</span>
                      ) : (
                        <Button
                          size="sm"
                          variant="ghost"
                          className="result-add"
                          onClick={() => void addResults([result])}
                          disabled={adding}
                        >
                          <Plus size={12} /> 收入
                        </Button>
                      )}
                      <button type="button" className="result-expand" onClick={() => setExpanded(expandedHere ? null : key)} aria-label="展开摘要">
                        <CaretDown size={14} style={{ transform: expandedHere ? 'rotate(180deg)' : undefined }} />
                      </button>
                    </div>
                  </article>
                )
              })}
            </div>
            {!visibleResults.length ? (
              resultFilter ? (
                <EmptyState
                  compact
                  title="没有匹配筛选词的结果"
                  description={`当前筛选：${resultFilter}。可换个词，或清除筛选查看全部 ${response.results.length} 条。`}
                  action={<Button onClick={() => setResultFilter('')} size="sm">清除筛选</Button>}
                />
              ) : (
                <EmptyState
                  compact
                  title="这次扫描没有带回题录"
                  description={error || '尝试更短、更通用的英文关键词，或扩大年份范围与来源数量。'}
                  action={<Button onClick={() => void runSearch()} size="sm">用相同检索式重试</Button>}
                />
              )
            ) : null}
          </div>
          <aside className="search-results__side">
            <div className="panel search-report">
              <div className="panel__head">
                <div className="panel__title"><Globe size={14} /> 本 次 检 索</div>
                <span className="mono text-xs muted">{response.tookMs} ms</span>
              </div>
              <div className="search-report__summary">
                <div><span className="display">{response.results.length}</span><small>去重后</small></div>
                <div><span className="display">{response.duplicatesRemoved}</span><small>重复合并</small></div>
              </div>
              <div className="source-reports">
                {response.reports.map((report) => (
                  <div key={report.source} className="source-report">
                    <span className={cx('status-dot', report.status === 'ok' ? 'status-dot--live' : report.status === 'error' ? 'status-dot--red' : 'status-dot--muted')} />
                    <span className="source-report__name">{SOURCE_BY_ID[report.source]?.name}</span>
                    <span className="source-report__meta mono">
                      {report.status === 'ok' ? `${report.count} 条 · ${report.ms}ms` : report.status === 'empty' ? '无结果' : report.status === 'error' ? '不可用' : '跳过'}
                    </span>
                  </div>
                ))}
                {response.reports.filter((r) => r.status === 'error').map((report) => (
                  <div key={`${report.source}-error`} className="source-error">{SOURCE_BY_ID[report.source]?.shortName}: {report.message}</div>
                ))}
                {response.reports.filter((r) => r.status !== 'error' && r.message).map((report) => (
                  <div key={`${report.source}-warning`} className="source-warning">{SOURCE_BY_ID[report.source]?.shortName}: {report.message}</div>
                ))}
              </div>
              <div className="search-report__foot">
                <span>来源状态不一致时，结果仍可用。</span>
              </div>
            </div>
            <div className="panel search-next">
              <div className="panel__head">
                <div className="panel__title"><Sparkle size={14} /> 下一步</div>
              </div>
              <div className="search-next__body">
                <p>把选中的题录收入文献库，通读后再生成证据矩阵。</p>
                <Button variant="primary" block size="sm" icon={<ArrowRight size={14} />} onClick={onOpenLibrary}>
                  打开文献库
                </Button>
                <Button variant="ghost" block size="sm" onClick={onOpenReview}>
                  查看已有综述
                </Button>
              </div>
            </div>
            <button type="button" className="campus-inline" onClick={openCampus}>
              <div><GraduationCap size={18} /><span><b>知网 / 学校订阅</b><small>通过自己的 VPN 正常访问，再导出 RIS 导入</small></span></div>
              <ArrowRight size={14} />
            </button>
          </aside>
        </div>
      ) : null}
    </div>
  )
}

function SelectSort({ value, onChange }: { value: 'relevance' | 'year' | 'citations'; onChange: (v: 'relevance' | 'year' | 'citations') => void }): React.JSX.Element {
  return (
    <select className="select-native results-sort" value={value} onChange={(event) => onChange(event.currentTarget.value as typeof value)} aria-label="排序方式">
      <option value="relevance">按相关度</option>
      <option value="year">按年份</option>
      <option value="citations">按被引次数</option>
    </select>
  )
}



