import { useMemo, useState } from 'react'
import { Check, MagnifyingGlass, Sparkle, X } from '@phosphor-icons/react'
import type { ImportRecord } from '@shared/types'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { useAppStore } from '@/store/app'
import { Button } from '@/components/ui/Button'

export function SmartSearchPanel({ projectId }: { projectId: string }): React.JSX.Element | null {
  const session = useAppStore((state) => state.smartSearch)
  const toggle = useAppStore((state) => state.toggleSmartSearchSelected)
  const selectAll = useAppStore((state) => state.selectAllSmartSearch)
  const complete = useAppStore((state) => state.completeSmartSearch)
  const setPage = useAppStore((state) => state.setPage)
  const [busy, setBusy] = useState(false)

  const selected = useMemo(() => new Set(session?.selected ?? []), [session])
  if (!session) return null
  const { result } = session
  const allKeys = result.items.map((item) => item.doi || `${item.title}|${item.year ?? ''}`)
  const allSelected = allKeys.length > 0 && allKeys.every((key) => selected.has(key))

  const finish = (summary: string): void => {
    complete(summary)
    setPage('workbench')
    toast.success(summary)
  }

  const importSelected = async (): Promise<void> => {
    const chosen = result.items.filter((item) => selected.has(item.doi || `${item.title}|${item.year ?? ''}`))
    if (!chosen.length) {
      toast.info('先勾选要收入的文献。')
      return
    }
    setBusy(true)
    try {
      const records: ImportRecord[] = chosen.map((item) => ({
        title: item.title,
        authors: item.authors,
        year: item.year,
        venue: item.venue,
        doi: item.doi,
        abstract: item.abstract,
        url: item.url,
        pdfUrl: null,
        source: item.source,
        openAccess: false,
        metadata: { smartQuery: result.rawQuery, relevance: item.score, relevanceReason: item.reason }
      }))
      const added = await getAPI().papers.addRecords(projectId, records)
      finish(`已收入 ${added.added.length} 篇（重复 ${added.duplicates}）。本轮检索结束。`)
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  return (
    <section className="smart-search" aria-label="智能文献检索候选">
      <header className="smart-search__head">
        <div>
          <span className="eyebrow">SMART SEARCH / AI RANKED</span>
          <h2><Sparkle size={16} /> 智能检索候选</h2>
          <p>原始问题：{result.rawQuery} · AI 已按相关度排序，请勾选要收入项目证据池的文献。</p>
        </div>
        <button type="button" className="smart-search__close" onClick={() => finish('已取消本轮智能检索，未收入文献。')} aria-label="结束本轮">
          <X size={15} />
        </button>
      </header>
      <div className="smart-search__queries">
        {result.queries.english ? <span>EN · {result.queries.english}</span> : null}
        {result.queries.chinese ? <span>中文 · {result.queries.chinese}</span> : null}
      </div>
      {result.warnings.length ? (
        <div className="smart-search__warnings">{result.warnings.map((warning) => <span key={warning}>{warning}</span>)}</div>
      ) : null}
      <div className="smart-search__toolbar">
        <button type="button" className="link-btn" onClick={selectAll}>
          {allSelected ? '取消全选' : `全选 ${result.items.length} 条`}
        </button>
        <span className="mono">已选 {selected.size} / {result.items.length} · {result.tookMs}ms</span>
      </div>
      <div className="smart-search__list">
        {result.items.map((item) => {
          const key = item.doi || `${item.title}|${item.year ?? ''}`
          return (
            <label key={key} className="smart-search__item">
              <input type="checkbox" checked={selected.has(key)} onChange={() => toggle(key)} />
              <span className="smart-search__score mono">{Math.round(item.score * 100)}</span>
              <span className="smart-search__body">
                <b>{item.title}</b>
                <small>{[item.authors.slice(0, 4).join(', '), item.year, item.venue].filter(Boolean).join(' · ')}</small>
                <small className="smart-search__reason">{item.reason}</small>
              </span>
              <span className="smart-search__source mono">{item.source}</span>
            </label>
          )
        })}
      </div>
      <footer className="smart-search__foot">
        <span><MagnifyingGlass size={13} /> 选择完成后回到研究工作台，本轮对话会自动总结并结束。</span>
        <div>
          <Button variant="ghost" onClick={() => finish('已结束本轮检索，未收入文献。')}>结束本轮</Button>
          <Button variant="primary" loading={busy} icon={<Check size={14} />} onClick={() => void importSelected()}>
            收入已选并总结（{selected.size}）
          </Button>
        </div>
      </footer>
    </section>
  )
}
