import { lazy, Suspense, useEffect, useMemo, useState } from 'react'
import {
  ArrowSquareOut,
  BookOpen,
  Books,
  Check,
  Copy,
  FileArrowUp,
  FilePdf,
  MagnifyingGlass,
  Star,
  Trash,
  X
} from '@phosphor-icons/react'
import type { Paper, Project, ReadingStatus } from '@shared/types'
import { useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { formatCitationList } from '@/lib/citations'
import { copyToClipboard } from '@/lib/clipboard'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { EmptyState } from '@/components/ui/Field'
import { Segmented } from '@/components/ui/Tabs'
import { cx, formatDate, splitAuthors } from '@/lib/format'
import { ZoteroImportDialog } from './ZoteroImportDialog'
import { FullTextPanel } from '@/components/literature/FullTextPanel'

const PaperReader = lazy(() => import('./PaperReader'))

type Filter = 'all' | 'unread' | 'reading' | 'read' | 'starred'

interface LibraryViewProps {
  project: Project
  papers: Paper[]
  loading: boolean
  selectedIds: string[]
  setSelectedIds: (ids: string[]) => void
  onRefresh: () => Promise<void>
  onOpenImport: () => void
  onOpenReview: () => void
  onOpenSearch: () => void
}

export function LibraryView({
  project,
  papers,
  loading,
  selectedIds,
  setSelectedIds,
  onRefresh,
  onOpenImport,
  onOpenReview,
  onOpenSearch
}: LibraryViewProps): React.JSX.Element {
  const setPage = useAppStore((s) => s.setPage)
  const [filter, setFilter] = useState<Filter>('all')
  const [query, setQuery] = useState('')
  const [activeId, setActiveId] = useState<string | null>(papers[0]?.id ?? null)
  const [note, setNote] = useState('')
  const [noteDirty, setNoteDirty] = useState(false)
  const [tagInput, setTagInput] = useState('')
  const [deleteArmed, setDeleteArmed] = useState(false)
  const [updating, setUpdating] = useState(false)
  const [sort, setSort] = useState<'added' | 'year' | 'title'>('added')
  const [readerOpen, setReaderOpen] = useState(false)
  const [bindingPdf, setBindingPdf] = useState(false)
  const [zoteroOpen, setZoteroOpen] = useState(false)

  const active = papers.find((paper) => paper.id === activeId) ?? papers[0] ?? null

  useEffect(() => {
    if (!papers.length) {
      setActiveId(null)
      return
    }
    if (!activeId || !papers.some((paper) => paper.id === activeId)) setActiveId(papers[0].id)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [papers])

  useEffect(() => {
    setNote(active?.notes ?? '')
    setNoteDirty(false)
    setDeleteArmed(false)
    setTagInput('')
  }, [active?.id, active?.notes])

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase()
    const list = papers.filter((paper) => {
      if (filter === 'starred' && !paper.starred) return false
      if (filter !== 'all' && filter !== 'starred' && paper.readingStatus !== filter) return false
      if (!q) return true
      return (
        paper.title.toLowerCase().includes(q) ||
        paper.authors.join(' ').toLowerCase().includes(q) ||
        paper.venue.toLowerCase().includes(q) ||
        paper.abstract.toLowerCase().includes(q) ||
        paper.tags.join(' ').toLowerCase().includes(q)
      )
    })
    if (sort === 'year') list.sort((a, b) => (b.year ?? 0) - (a.year ?? 0))
    else if (sort === 'title') list.sort((a, b) => a.title.localeCompare(b.title, 'zh-CN'))
    else list.sort((a, b) => Number(b.starred) - Number(a.starred) || b.addedAt.localeCompare(a.addedAt))
    return list
  }, [papers, filter, query, sort])

  const counts = useMemo(
    () => ({
      all: papers.length,
      unread: papers.filter((p) => p.readingStatus === 'unread').length,
      reading: papers.filter((p) => p.readingStatus === 'reading').length,
      read: papers.filter((p) => p.readingStatus === 'read').length,
      starred: papers.filter((p) => p.starred).length
    }),
    [papers]
  )

  if (!papers.length) {
    return (
      <div className="library-empty">
        <EmptyState
          index="02"
          title="文献库还空着。"
          description="从免费开放来源检索，或导入你在知网导出的 RIS/BibTeX 题录。文献库是综述、写作与知识问答的共同证据池。"
          action={
            <>
              <Button variant="primary" icon={<MagnifyingGlass size={14} />} onClick={onOpenSearch}>去检索</Button>
              <Button icon={<FileArrowUp size={14} />} onClick={onOpenImport}>导入题录</Button>
            </>
          }
        />
      </div>
    )
  }

  const updatePaper = async (patch: Partial<Paper>): Promise<void> => {
    if (!active) return
    setUpdating(true)
    try {
      await getAPI().papers.update(project.id, active.id, {
        tags: patch.tags,
        notes: patch.notes,
        readingStatus: patch.readingStatus,
        starred: patch.starred
      })
      await onRefresh()
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setUpdating(false)
    }
  }

  const saveNote = async (): Promise<void> => {
    if (!active || !noteDirty) return
    await updatePaper({ notes: note })
    setNoteDirty(false)
    toast.success('阅读笔记已保存。')
  }

  const toggleSelection = (id: string): void => {
    setSelectedIds(selectedIds.includes(id) ? selectedIds.filter((v) => v !== id) : [...selectedIds, id])
  }

  const selectAllFiltered = (): void => {
    const ids = filtered.map((p) => p.id)
    setSelectedIds(Array.from(new Set([...selectedIds, ...ids])))
  }

  const clearSelection = (): void => setSelectedIds([])

  const addTag = async (): Promise<void> => {
    if (!active) return
    const tag = tagInput.trim()
    if (!tag) return
    if (active.tags.includes(tag)) {
      setTagInput('')
      return
    }
    await updatePaper({ tags: [...active.tags, tag.slice(0, 30)] })
    setTagInput('')
  }

  const removeTag = async (tag: string): Promise<void> => {
    if (!active) return
    await updatePaper({ tags: active.tags.filter((t) => t !== tag) })
  }

  const copyCitation = async (): Promise<void> => {
    const chosen = selectedIds.length ? papers.filter((p) => selectedIds.includes(p.id)) : active ? [active] : []
    if (!chosen.length) return
    await copyToClipboard(formatCitationList(chosen))
    toast.success(`已复制 ${chosen.length} 条 GB/T 7714 近似题录。导出前请核对格式。`)
  }

  const removeActive = async (): Promise<void> => {
    if (!active) return
    if (!deleteArmed) {
      setDeleteArmed(true)
      return
    }
    try {
      await getAPI().papers.remove(project.id, active.id)
      setSelectedIds(selectedIds.filter((id) => id !== active.id))
      await onRefresh()
      toast.success('已从文献库移出。')
      setDeleteArmed(false)
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const bindPdf = async (): Promise<void> => {
    if (!active) return
    setBindingPdf(true)
    try {
      await getAPI().papers.bindPdf(project.id, active.id)
      await onRefresh()
      toast.success('PDF 已绑定，可以开始阅读、批注与按页问答。')
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setBindingPdf(false)
    }
  }

  return (
    <div className="library-view">
      <div className="library-toolbar">
        <div className="library-filters">
          <Segmented
            value={filter}
            onChange={(value) => setFilter(value as Filter)}
            options={[
              { value: 'all', label: `全部 ${counts.all}` },
              { value: 'unread', label: `未读 ${counts.unread}` },
              { value: 'reading', label: `在读 ${counts.reading}` },
              { value: 'read', label: `已读 ${counts.read}` },
              { value: 'starred', label: `星标 ${counts.starred}` }
            ]}
          />
        </div>
        <div className="library-tools">
          <div className="input-wrap library-search">
            <MagnifyingGlass size={14} className="input-wrap__icon" />
            <input
              className="input input--search"
              placeholder="在文献库中搜索标题、作者、摘要…"
              value={query}
              onChange={(event) => setQuery(event.currentTarget.value)}
            />
          </div>
          <select className="select-native library-sort" value={sort} onChange={(e) => setSort(e.currentTarget.value as typeof sort)} aria-label="排序">
            <option value="added">最近收入</option>
            <option value="year">发表年份</option>
            <option value="title">标题</option>
          </select>
          <Button size="sm" variant="ghost" icon={<FileArrowUp size={13} />} onClick={onOpenImport}>导入</Button>
          <Button size="sm" variant="ghost" icon={<Books size={13} />} onClick={() => setZoteroOpen(true)}>
            Zotero
          </Button>
        </div>
      </div>

      <div className="library-selectionbar">
        <div className="row" style={{ gap: 8 }}>
          <button type="button" className="link-btn" onClick={selectAllFiltered}>全选当前 {filtered.length} 篇</button>
          {selectedIds.length ? (
            <>
              <span className="selection-count">已选 {selectedIds.length} 篇</span>
              <button type="button" className="link-btn" onClick={clearSelection}>清除</button>
            </>
          ) : (
            <span className="hint">勾选文献可限定综述与引文范围；不勾选则使用全部文献。</span>
          )}
        </div>
        <div className="row" style={{ gap: 6 }}>
          <Button size="sm" variant="ghost" icon={<Copy size={13} />} onClick={() => void copyCitation()}>
            复制题录
          </Button>
          <Button size="sm" variant="primary" onClick={onOpenReview}>
            生成综述{selectedIds.length ? ` (${selectedIds.length})` : ''}
          </Button>
        </div>
      </div>

      <div className="library-split">
        <div className="library-list">
          <div className="library-list__head">
            <span className="eyebrow">LIBRARY / {filtered.length} RECORDS</span>
            <button
              type="button"
              className="link-btn"
              onClick={async () => {
                try {
                  await getAPI().papers.markAllRead(project.id)
                  await onRefresh()
                  toast.success('全部文献已标记为已读。')
                } catch (err) {
                  toast.error(readableError(err))
                }
              }}
            >
              全部标为已读
            </button>
          </div>
          {loading ? (
            <div className="library-loading">
              {[0, 1, 2, 3].map((i) => <div key={i} className="library-loading__row"><div className="skeleton" style={{ height: 11, width: `${72 - i * 8}%` }} /><div className="skeleton" style={{ height: 9, width: '46%', marginTop: 7 }} /></div>)}
            </div>
          ) : filtered.length ? (
            filtered.map((paper) => {
              const selected = selectedIds.includes(paper.id)
              return (
                <div
                  key={paper.id}
                  className={cx('library-row', active?.id === paper.id && 'is-active', selected && 'is-selected')}
                >
                  <button
                    type="button"
                    className="library-row__check"
                    aria-label={selected ? '取消选择用于综述' : '选择用于综述'}
                    onClick={() => toggleSelection(paper.id)}
                  >
                    {selected ? <Check size={10} /> : null}
                  </button>
                  <button
                    type="button"
                    className="library-row__main"
                    onClick={() => setActiveId(paper.id)}
                  >
                    <span className="library-row__title">{paper.title}</span>
                    <span className="library-row__meta">
                      {splitAuthors(paper.authors)} · {paper.year ?? 'n.d.'} · {paper.venue || '来源未知'}
                    </span>
                    <span className="library-row__tags">
                      {paper.tags.slice(0, 3).map((tag) => <span key={tag} className="tag">{tag}</span>)}
                      {paper.readingStatus === 'read' ? <span className="tag tag--signal">已读</span> : paper.readingStatus === 'reading' ? <span className="tag tag--sky">在读</span> : null}
                    </span>
                  </button>
                  <button
                    type="button"
                    className={cx('library-row__star', paper.starred && 'is-on')}
                    aria-label={paper.starred ? '取消星标' : '星标'}
                    onClick={() => void updatePaper({ starred: !paper.starred })}
                  >
                    <Star size={14} weight={paper.starred ? 'fill' : 'regular'} />
                  </button>
                </div>
              )
            })
          ) : (
            <EmptyState
              compact
              title="没有符合条件的文献"
              description="换一个筛选条件或清空搜索词。"
              action={<Button size="sm" variant="ghost" onClick={() => { setFilter('all'); setQuery('') }}>清除筛选</Button>}
            />
          )}
        </div>

        {active ? (
          <article className="library-detail">
            <div className="library-detail__top">
              <div className="result-meta-row">
                <span className={cx('result-source', `result-source--${active.source}`)}>{active.source === 'campus' ? '校园导入' : active.source}</span>
                {active.openAccess ? <span className="tag tag--signal">OA</span> : null}
                <span className="mono">{active.year ?? 'n.d.'}</span>
              </div>
              <div className="row" style={{ gap: 4 }}>
                <button
                  type="button"
                  className={cx('library-row__star', active.starred && 'is-on')}
                  onClick={() => void updatePaper({ starred: !active.starred })}
                  aria-label={active.starred ? '取消星标' : '星标'}
                  disabled={updating}
                >
                  <Star size={17} weight={active.starred ? 'fill' : 'regular'} />
                </button>
                {active.url ? (
                  <button type="button" className="topbar__icon-btn" onClick={() => void getAPI().app.openExternal(active.url!).catch(() => toast.error('无法打开来源页面。'))} title="打开来源页面">
                    <ArrowSquareOut size={16} />
                  </button>
                ) : null}
              </div>
            </div>
            <h2 className="library-detail__title">{active.title}</h2>
            <div className="library-detail__authors">{active.authors.join(', ') || '作者未提供'}</div>
            <div className="library-detail__publication">
              {active.venue || '来源未注明'} · {active.year ?? '年份未知'}
              {active.doi ? <> · <button type="button" className="link-btn" onClick={() => void getAPI().app.openExternal(`https://doi.org/${active.doi}`)}>DOI {active.doi}</button></> : null}
            </div>

            <div className="reading-control">
              <span className="eyebrow">READING STATE</span>
              <Segmented
                value={active.readingStatus}
                onChange={(value) => void updatePaper({ readingStatus: value as ReadingStatus })}
                options={[
                  { value: 'unread', label: '未读' },
                  { value: 'reading', label: '在读' },
                  { value: 'read', label: '已读' },
                  { value: 'archived', label: '搁置' }
                ]}
              />
              <span className="hint" style={{ marginLeft: 'auto' }}>收入于 {formatDate(active.addedAt)}</span>
            </div>

            <div className="reader-launch">
              {Boolean(active.metadata?.pdfFile) ? (
                <Button
                  size="sm"
                  variant="primary"
                  icon={<BookOpen size={14} />}
                  onClick={() => setReaderOpen(true)}
                >
                  阅读全文与批注
                </Button>
              ) : (
                <Button
                  size="sm"
                  variant="default"
                  icon={<FilePdf size={14} />}
                  onClick={() => void bindPdf()}
                  disabled={bindingPdf}
                >
                  {bindingPdf ? '正在解析 PDF…' : '绑定 PDF 全文'}
                </Button>
              )}
              <span className="hint">
                {active.fullText
                  ? `已提取 ${active.fullText.length.toLocaleString('zh-CN')} 字全文，可用于按页问答与引用。`
                  : '绑定后可在应用内阅读、四色高亮，并按页向 AI 提问。'}
              </span>
            </div>

            <FullTextPanel projectId={active.projectId} paperId={active.id} />

            <section className="library-section">
              <h3 className="library-section__title">摘要</h3>
              <p className="abstract-body">{active.abstract || '该来源没有提供摘要。请打开原文页面查看。'}</p>
            </section>

            <section className="library-section">
              <h3 className="library-section__title">阅读笔记</h3>
              <textarea
                className="textarea library-note"
                rows={5}
                value={note}
                onChange={(event) => { setNote(event.currentTarget.value); setNoteDirty(true) }}
                onBlur={() => void saveNote()}
                placeholder="记录这篇文献能支持/反驳哪个论点、方法和样本的限制、可引用的关键句…"
              />
              <div className="row row--between" style={{ marginTop: 7 }}>
                <span className="hint">{noteDirty ? '未保存的修改' : '离开输入框时自动保存'}</span>
                <Button size="sm" variant="default" disabled={!noteDirty || updating} onClick={() => void saveNote()}>保存笔记</Button>
              </div>
            </section>

            <section className="library-section">
              <h3 className="library-section__title">标签</h3>
              <div className="row" style={{ flexWrap: 'wrap', gap: 5 }}>
                {active.tags.map((tag) => (
                  <span key={tag} className="tag tag--pine">
                    {tag}
                    <button type="button" onClick={() => void removeTag(tag)} aria-label={`移除标签 ${tag}`} className="tag__remove"><X size={9} /></button>
                  </span>
                ))}
                <div className="tag-input">
                  <input
                    className="input"
                    value={tagInput}
                    placeholder="添加标签，回车确认"
                    onChange={(e) => setTagInput(e.currentTarget.value)}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter') {
                        event.preventDefault()
                        void addTag()
                      }
                    }}
                  />
                </div>
              </div>
            </section>

            <div className="library-detail__foot">
              <Button
                size="sm"
                variant={deleteArmed ? 'danger' : 'ghost'}
                icon={<Trash size={13} />}
                onClick={() => void removeActive()}
              >
                {deleteArmed ? '再次点击确认移出' : '从文献库移出'}
              </Button>
              <Button
                size="sm"
                variant="ghost"
                onClick={() => setPage('knowledge', { target: 'ask' })}
              >
                向知识馆员提问
              </Button>
            </div>
          </article>
        ) : null}
      </div>

      {readerOpen && active ? (
        <Suspense fallback={<div className="reader-loading">正在加载 PDF 阅读器…</div>}>
          <PaperReader projectId={project.id} paper={active} onClose={() => setReaderOpen(false)} />
        </Suspense>
      ) : null}

      <ZoteroImportDialog
        open={zoteroOpen}
        onOpenChange={setZoteroOpen}
        projectId={project.id}
        onImported={onRefresh}
      />
    </div>
  )
}
