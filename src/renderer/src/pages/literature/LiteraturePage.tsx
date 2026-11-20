import { useEffect, useMemo, useState } from 'react'
import { FileArrowUp, FilePdf, GraduationCap, Sparkle, Books } from '@phosphor-icons/react'
import type { Paper, SearchHistoryEntry, WorkflowRun } from '@shared/types'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { openCampus } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Tabs } from '@/components/ui/Tabs'
import { SearchView } from './SearchView'
import { LibraryView } from './LibraryView'
import { ReviewView } from './ReviewView'
import { RagView } from './RagView'
import { DirectionReviewView } from './DirectionReviewView'
import { ImportDialog } from './ImportDialog'

type LiteratureTab = 'search' | 'library' | 'review' | 'rag' | 'directions'

export function LiteraturePage(): React.JSX.Element {
  const project = useActiveProject()
  const intent = useAppStore((s) => s.intent)
  const clearIntent = useAppStore((s) => s.clearIntent)
  const [tab, setTab] = useState<LiteratureTab>('search')
  const [papers, setPapers] = useState<Paper[]>([])
  const [history, setHistory] = useState<SearchHistoryEntry[]>([])
  const [runs, setRuns] = useState<WorkflowRun[]>([])
  const [loading, setLoading] = useState(true)
  const [selectedIds, setSelectedIds] = useState<string[]>([])
  const [importOpen, setImportOpen] = useState(false)

  const loadAll = async (): Promise<void> => {
    if (!project) return
    setLoading(true)
    try {
      const [nextPapers, nextHistory, nextRuns] = await Promise.all([
        getAPI().papers.list(project.id),
        getAPI().papers.history(project.id),
        getAPI().workflows.list(project.id)
      ])
      setPapers(nextPapers)
      setHistory(nextHistory)
      setRuns(nextRuns)
    } catch (error) {
      toast.error(readableError(error))
    } finally {
      setLoading(false)
    }
  }

  useEffect(() => {
    void loadAll()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id])

  useEffect(() => {
    if (!project || !intent) return
    if (intent.target === 'review') setTab('review')
    else if (intent.target === 'library') setTab('library')
    else if (intent.target === 'search') setTab('search')
    else if (intent.target === 'import') {
      setTab('search')
      setImportOpen(true)
    }
    clearIntent()
  }, [intent, project, clearIntent])

  const refreshPapers = async (): Promise<void> => {
    if (!project) return
    try {
      const [nextPapers, nextHistory] = await Promise.all([
        getAPI().papers.list(project.id),
        getAPI().papers.history(project.id)
      ])
      setPapers(nextPapers)
      setHistory(nextHistory)
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  const refreshRuns = async (): Promise<void> => {
    if (!project) return
    try {
      setRuns(await getAPI().workflows.list(project.id))
    } catch (error) {
      toast.error(readableError(error))
    }
  }

  useEffect(() => {
    const onPapersChanged = (): void => {
      void refreshPapers()
    }
    window.addEventListener('sciark:papers-changed', onPapersChanged)
    return () => window.removeEventListener('sciark:papers-changed', onPapersChanged)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id])

  useEffect(() => {
    setSelectedIds((prev) => prev.filter((id) => papers.some((p) => p.id === id)))
  }, [papers])

  const reviewed = useMemo(() => papers.filter((p) => p.readingStatus === 'read').length, [papers])
  const reviewRuns = useMemo(() => runs.filter((r) => r.kind === 'literature-review'), [runs])

  if (!project) return <div className="page" />

  return (
    <div className="page literature-page">
      <PageHead
        index="02"
        kicker="LITERATURE RADAR · EVIDENCE IN"
        title={<>文献雷达<span className="dot">.</span></>}
        lede={
          <>
            从开放来源扫出题录，筛选后收入项目证据池。当前 {papers.length} 篇 · 已读 {reviewed} 篇 ·
            开放获取优先，学校订阅资源通过自己的校园通道访问。
          </>
        }
        actions={
          <>
            <Button variant="ghost" icon={<GraduationCap size={15} />} onClick={openCampus}>
              校园通道
            </Button>
            <Button
              variant="ghost"
              icon={<FilePdf size={15} />}
              onClick={async () => {
                try {
                  const paper = await getAPI().papers.importPdf(project.id)
                  if (!paper) return
                  await refreshPapers()
                  toast.success(`已解析 PDF 全文：${paper.title.slice(0, 30)}（${paper.metadata?.pages ?? '?'} 页）`)
                } catch (error) {
                  toast.error(readableError(error))
                }
              }}
            >
              导入 PDF 全文
            </Button>
            <Button icon={<FileArrowUp size={15} />} onClick={() => setImportOpen(true)}>
              导入题录
            </Button>
          </>
        }
      />

      <div className="literature-tabs">
        <Tabs
          items={[
            { id: 'search', label: '检索题录' },
            { id: 'library', label: '我的文献', count: papers.length },
            { id: 'review', label: '证据综述', count: reviewRuns.length },
            { id: 'directions', label: '方向评估' },
            { id: 'rag', label: '文献问答' }
          ]}
          value={tab}
          onChange={(next) => setTab(next as LiteratureTab)}
        />
        <div className="literature-tabs__meta">
          {papers.length ? (
            <>
              <Books size={14} />
              <span>库内 {papers.filter((p) => p.openAccess).length} 篇 OA</span>
            </>
          ) : (
            <span className="hint">先检索或导入题录</span>
          )}
        </div>
      </div>

      {tab === 'search' ? (
        <SearchView
          project={project}
          papers={papers}
          history={history}
          onOpenImport={() => setImportOpen(true)}
          onPapersChanged={refreshPapers}
          onOpenLibrary={() => setTab('library')}
          onOpenReview={() => setTab('review')}
        />
      ) : null}

      {tab === 'library' ? (
        <LibraryView
          project={project}
          papers={papers}
          loading={loading}
          selectedIds={selectedIds}
          setSelectedIds={setSelectedIds}
          onRefresh={refreshPapers}
          onOpenImport={() => setImportOpen(true)}
          onOpenReview={() => setTab('review')}
          onOpenSearch={() => setTab('search')}
        />
      ) : null}

      {tab === 'review' ? (
        <ReviewView
          project={project}
          papers={papers}
          selectedPaperIds={selectedIds}
          runs={runs}
          onRefreshRuns={refreshRuns}
          onGoLibrary={() => setTab('library')}
          onGoSearch={() => setTab('search')}
        />
      ) : null}

      {tab === 'directions' ? <DirectionReviewView papers={papers} projectId={project?.id} /> : null}

      {tab === 'rag' ? <RagView project={project} paperCount={papers.length} /> : null}

      <ImportDialog
        open={importOpen}
        onOpenChange={setImportOpen}
        onImported={async () => {
          await refreshPapers()
          setTab('library')
        }}
      />

      <div className="lit-footnote">
        <Sparkle size={11} />
        <span>免费来源只保证题录可检索；开放获取与全文权限以来源页面为准。</span>
      </div>
    </div>
  )
}
