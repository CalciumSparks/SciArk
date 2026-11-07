import { useEffect, useRef, useState } from 'react'
import {
  ChartLineUp,
  Database,
  DownloadSimple,
  FileArrowUp,
  Plus,
  SpinnerGap,
  Table,
  Trash,
  UploadSimple
} from '@phosphor-icons/react'
import type { AnalysisRecord, Dataset } from '@shared/types'
import { useActiveProject, useAppStore } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { parseDatasetFile, type ParsedDatasetFile } from '@/lib/dataImport'
import { toCsv } from '@shared/data'
import { toast } from '@/store/toast'
import { PageHead } from '@/components/layout/Sidebar'
import { Button } from '@/components/ui/Button'
import { Tabs } from '@/components/ui/Tabs'
import { Spinner } from '@/components/ui/Field'
import { formatDate, timeAgo } from '@/lib/format'
import { ImportDatasetModal } from './ImportDatasetModal'
import { DatasetProfile } from './DatasetProfile'
import { CleanPanel } from './CleanPanel'
import { AnalysisPanel } from './AnalysisPanel'

type DataTab = 'profile' | 'clean' | 'analysis'

export function DataPage(): React.JSX.Element {
  const project = useActiveProject()
  const intent = useAppStore((s) => s.intent)
  const clearIntent = useAppStore((s) => s.clearIntent)
  const [datasets, setDatasets] = useState<Dataset[]>([])
  const [activeId, setActiveId] = useState<string | null>(null)
  const [dataset, setDataset] = useState<Dataset | null>(null)
  const [analyses, setAnalyses] = useState<AnalysisRecord[]>([])
  const [tab, setTab] = useState<DataTab>('profile')
  const [loading, setLoading] = useState(true)
  const [importOpen, setImportOpen] = useState(false)
  const [parsed, setParsed] = useState<ParsedDatasetFile | null>(null)
  const [importBusy, setImportBusy] = useState(false)
  const [creating, setCreating] = useState(false)
  const [error, setError] = useState('')
  const [deleteArmed, setDeleteArmed] = useState(false)
  const [dragging, setDragging] = useState(false)
  const fileRef = useRef<HTMLInputElement | null>(null)

  const loadList = async (preferredId?: string): Promise<void> => {
    if (!project) return
    setLoading(true)
    try {
      const [nextDatasets, nextAnalyses] = await Promise.all([
        getAPI().datasets.list(project.id),
        getAPI().analyses.list(project.id)
      ])
      setDatasets(nextDatasets)
      setAnalyses(nextAnalyses)
      const id = preferredId || activeId || nextDatasets[0]?.id || null
      setActiveId(id)
      if (id) await loadDataset(id)
      else setDataset(null)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setLoading(false)
    }
  }

  const loadDataset = async (id: string): Promise<void> => {
    if (!project) return
    const full = await getAPI().datasets.get(project.id, id)
    setDataset(full)
  }

  useEffect(() => {
    void loadList()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [project?.id])

  useEffect(() => {
    if (!intent) return
    if (intent.target === 'import') {
      window.setTimeout(() => fileRef.current?.click(), 120)
    } else if (intent.target === 'profile') {
      setTab('profile')
    }
    clearIntent()
  }, [intent, clearIntent])

  if (!project) return <div className="page" />

  const selectDataset = async (id: string): Promise<void> => {
    setActiveId(id)
    setDeleteArmed(false)
    try {
      await loadDataset(id)
      setTab('profile')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const readFile = async (file: File): Promise<void> => {
    setError('')
    if (file.size > 80 * 1024 * 1024) {
      setError('文件超过 80 MB。请先抽样或拆分。')
      return
    }
    try {
      const parsedFile = await parseDatasetFile(file)
      setParsed(parsedFile)
      setImportOpen(true)
    } catch (err) {
      setError(readableError(err))
    }
  }

  const confirmImport = async (name: string): Promise<void> => {
    if (!parsed) return
    setImportBusy(true)
    try {
      const saved = await getAPI().datasets.save(project.id, {
        name,
        fileName: parsed.fileName,
        columns: parsed.columns,
        rows: parsed.rows
      })
      await loadList(saved.id)
      setDataset(saved)
      setImportOpen(false)
      setParsed(null)
      setTab('profile')
      if (!['data', 'writing', 'done'].includes(project.stage)) {
        const updated = await getAPI().projects.update(project.id, { stage: 'data' })
        useAppStore.setState({ projects: useAppStore.getState().projects.map((p) => (p.id === updated.id ? updated : p)) })
      }
      toast.success(`数据集已收入工作台：${saved.rowCount} 行。`)
    } catch (err) {
      setError(readableError(err))
      toast.error(readableError(err))
    } finally {
      setImportBusy(false)
    }
  }

  const createCleaned = async (input: { name: string; fileName: string; columns: Dataset['columns']; rows: Dataset['rows'] }): Promise<void> => {
    setCreating(true)
    try {
      const saved = await getAPI().datasets.save(project.id, input)
      await loadList(saved.id)
      await loadDataset(saved.id)
      setTab('profile')
      toast.success('已生成清洗后的新数据集，原始版本保留。')
    } catch (err) {
      toast.error(readableError(err))
    } finally {
      setCreating(false)
    }
  }

  const exportCsv = async (): Promise<void> => {
    if (!dataset) return
    try {
      const result = await getAPI().app.saveAs({
        suggestedName: `${dataset.name}.csv`,
        data: new TextEncoder().encode(toCsv(dataset.columns, dataset.rows)),
        filters: [{ name: 'CSV', extensions: ['csv'] }]
      })
      if (!result.canceled) toast.success('数据集已导出为 CSV。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const removeDataset = async (): Promise<void> => {
    if (!dataset) return
    if (!deleteArmed) {
      setDeleteArmed(true)
      return
    }
    try {
      await getAPI().datasets.remove(project.id, dataset.id)
      setDeleteArmed(false)
      setDataset(null)
      setActiveId(null)
      await loadList()
      toast.success('数据集及其关联图表、分析已删除。')
    } catch (err) {
      toast.error(readableError(err))
    }
  }

  const hasData = datasets.length > 0
  return (
    <div className="page data-page">
      <PageHead
        index="04"
        kicker="DATA WORKBENCH · PROFILING"
        title={<>数据工作台<span className="dot">.</span></>}
        lede="导入数据、检查剖面、在本地完成清洗与统计，再把结果变成图表和文稿。原始文件永远保留。"
        actions={
          <>
            {dataset ? (
              <Button variant="ghost" icon={<DownloadSimple size={15} />} onClick={() => void exportCsv()}>导出 CSV</Button>
            ) : null}
            <Button variant="primary" icon={<UploadSimple size={15} />} onClick={() => fileRef.current?.click()}>
              导入数据
            </Button>
          </>
        }
      />
      <input
        ref={fileRef}
        type="file"
        hidden
        accept=".csv,.tsv,.txt,.xlsx,.xlsm"
        onChange={(event) => {
          const file = event.currentTarget.files?.[0]
          if (file) void readFile(file)
          event.currentTarget.value = ''
        }}
      />

      {error ? (
        <div className="inline-error">
          <span>{error}</span>
          <button type="button" className="link-btn" onClick={() => setError('')}>关闭</button>
        </div>
      ) : null}

      {!hasData ? (
        <div
          className={`data-dropzone ${dragging ? 'is-dragging' : ''}`}
          onDragOver={(event) => { event.preventDefault(); setDragging(true) }}
          onDragLeave={() => setDragging(false)}
          onDrop={(event) => {
            event.preventDefault()
            setDragging(false)
            const file = event.dataTransfer.files?.[0]
            if (file) void readFile(file)
          }}
          onClick={() => fileRef.current?.click()}
        >
          <div className="data-dropzone__grid" aria-hidden />
          <div className="data-dropzone__glyph"><Database size={38} weight="thin" /><span className="mono">04</span></div>
          <div className="eyebrow">DATA / EMPTY HOLD</div>
          <h2 className="data-dropzone__title">把第一组数据放上船。</h2>
          <p>支持 CSV、TSV 与 Excel。导入后会先预览列类型、缺失与数据结构，再决定是否入库。</p>
          <div className="data-dropzone__formats">
            <span className="tag">.csv</span><span className="tag">.tsv</span><span className="tag">.xlsx</span>
            <span className="hint">最大 80 MB · 行标题在第一行</span>
          </div>
          <Button variant="primary" size="lg" icon={<FileArrowUp size={16} />}>选择数据文件</Button>
          <div className="data-dropzone__tip">已有数据需要处理？也可以在分析后直接进入图表工坊。</div>
        </div>
      ) : (
        <div className="data-layout">
          <aside className="data-sidebar">
            <div className="data-sidebar__head">
              <span className="eyebrow">DATASETS / {datasets.length}</span>
              <button type="button" className="topbar__icon-btn" title="导入新数据" onClick={() => fileRef.current?.click()}>
                <Plus size={15} />
              </button>
            </div>
            <div className="dataset-list">
              {datasets.map((item) => (
                <button
                  type="button"
                  key={item.id}
                  className={`dataset-item ${activeId === item.id ? 'is-active' : ''}`}
                  onClick={() => void selectDataset(item.id)}
                >
                  <span className="dataset-item__icon"><Table size={13} /></span>
                  <span className="dataset-item__main">
                    <b>{item.name}</b>
                    <span>{item.rowCount.toLocaleString('zh-CN')} 行 · {item.columns.length} 列 · {timeAgo(item.updatedAt)}</span>
                  </span>
                </button>
              ))}
            </div>
            <div className="data-sidebar__analysis">
              <span className="eyebrow">ANALYSES</span>
              <div className="data-sidebar__analysis-row">
                <ChartLineUp size={14} />
                <span>{analyses.length} 条已保存分析</span>
              </div>
              <p>分析结果会自动落盘，可在分析页再打开。</p>
            </div>
            <div className="data-sidebar__drop" onClick={() => fileRef.current?.click()}>
              <UploadSimple size={15} />
              <span>导入另一份数据</span>
            </div>
          </aside>

          <main className="data-main">
            {loading || !dataset ? (
              <div className="data-loading"><Spinner size={20} /><span>正在读取数据集…</span></div>
            ) : (
              <>
                <div className="dataset-header">
                  <div>
                    <div className="row" style={{ gap: 8, flexWrap: 'wrap' }}>
                      <span className="eyebrow">ACTIVE DATASET / 当前数据</span>
                      <span className="tag">{dataset.fileName || '手动导入'}</span>
                      {dataset.fileName.includes('demo') ? <span className="tag tag--signal">演示合成数据</span> : null}
                    </div>
                    <h2 className="dataset-title">{dataset.name}</h2>
                    <div className="dataset-meta">
                      {dataset.rowCount.toLocaleString('zh-CN')} 行 × {dataset.columns.length} 列 · 导入于 {formatDate(dataset.createdAt, true)}
                    </div>
                  </div>
                  <div className="dataset-actions">
                    <Button size="sm" variant="ghost" icon={<DownloadSimple size={13} />} onClick={() => void exportCsv()}>CSV</Button>
                    <Button
                      size="sm"
                      variant={deleteArmed ? 'danger' : 'ghost'}
                      icon={<Trash size={13} />}
                      onClick={() => void removeDataset()}
                    >
                      {deleteArmed ? '确认删除' : '删除'}
                    </Button>
                  </div>
                </div>
                <Tabs
                  items={[
                    { id: 'profile', label: '数据剖面' },
                    { id: 'clean', label: '清洗' },
                    { id: 'analysis', label: '统计分析', count: analyses.filter((a) => a.datasetId === dataset.id).length }
                  ]}
                  value={tab}
                  onChange={(next) => setTab(next as DataTab)}
                  className="dataset-tabs"
                />
                {tab === 'profile' ? <DatasetProfile dataset={dataset} /> : null}
                {tab === 'clean' ? <CleanPanel dataset={dataset} onCreateDataset={createCleaned} creating={creating} /> : null}
                {tab === 'analysis' ? (
                  <AnalysisPanel
                    dataset={dataset}
                    project={project}
                    analyses={analyses}
                    onSaved={(record) => setAnalyses((prev) => [record, ...prev])}
                  />
                ) : null}
              </>
            )}
          </main>
        </div>
      )}

      <ImportDatasetModal
        open={importOpen}
        onOpenChange={(next) => {
          if (!importBusy) {
            setImportOpen(next)
            if (!next) setParsed(null)
          }
        }}
        parsed={parsed}
        busy={importBusy}
        onConfirm={confirmImport}
      />

      <div className="data-footnote">
        <Database size={11} />
        <span>统计分析在本地完成，不把原始数据发送给模型。AI 仅在你主动请求时读取计算结果。</span>
      </div>
    </div>
  )
}
