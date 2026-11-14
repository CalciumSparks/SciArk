import { useMemo, useRef, useState } from 'react'
import {
  ArrowRight,
  FileArrowUp,
  GraduationCap,
  LinkSimple,
  ListMagnifyingGlass,
  UploadSimple
} from '@phosphor-icons/react'
import type { ImportRecord } from '@shared/types'
import { parseImportText, type ParsedImport } from '@shared/importers'
import { decodeTextBytes } from '@shared/encoding'
import { Modal } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { Tabs } from '@/components/ui/Tabs'
import { useActiveProject } from '@/store/app'
import { getAPI, readableError } from '@/lib/api'
import { toast } from '@/store/toast'
import { clamp } from '@/lib/format'
import { openCampus } from '@/components/layout/Sidebar'

type TabId = 'paste' | 'file' | 'campus'

const EXAMPLE = `TY  - JOUR
TI  - 睡眠限制对大学生抑制控制的影响
AU  - 张明
AU  - 李华
JO  - 心理学报
PY  - 2024
DO  - 10.1000/example
AB  - 这里粘贴摘要。
ER  -`

export function ImportDialog({
  open,
  onOpenChange,
  onImported
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  onImported: (summary: { added: number; duplicates: number; skipped: number }) => void
}): React.JSX.Element {
  const project = useActiveProject()
  const [tab, setTab] = useState<TabId>('paste')
  const [text, setText] = useState('')
  const [fileName, setFileName] = useState('')
  const [parsed, setParsed] = useState<ParsedImport | null>(null)
  const [busy, setBusy] = useState(false)
  const [progress, setProgress] = useState('')
  const [error, setError] = useState('')
  const fileRef = useRef<HTMLInputElement | null>(null)

  const reset = (): void => {
    setText('')
    setFileName('')
    setParsed(null)
    setError('')
    setProgress('')
    setBusy(false)
  }

  const parse = (value: string, name = ''): ParsedImport => {
    const next = parseImportText(value)
    setParsed(next)
    setFileName(name)
    if (next.format === 'unknown') setError('无法识别格式。请粘贴 RIS、BibTeX、EndNote 题录或 DOI 列表。')
    else setError('')
    return next
  }

  const handleFile = async (file: File): Promise<void> => {
    setError('')
    if (file.size > 25 * 1024 * 1024) {
      setError('文件超过 25 MB。请拆分后导入。')
      return
    }
    try {
      const buffer = await file.arrayBuffer()
      const content = decodeTextBytes(buffer)
      setText(content)
      setTab('file')
      const result = parse(content, file.name)
      if (result.records.length + result.dois.length > 0) {
        toast.success(`已读取 ${file.name}。请确认预览后收入文献库。`)
      }
    } catch (err) {
      setError(`读取文件失败：${readableError(err)}`)
    }
  }

  const resolveDois = async (dois: string[]): Promise<ImportRecord[]> => {
    const found: ImportRecord[] = []
    let skipped = 0
    for (let i = 0; i < dois.length; i++) {
      setProgress(`正在解析 DOI ${i + 1} / ${dois.length}…`)
      try {
        const record = await getAPI().papers.resolveDoi(dois[i])
        if (record) {
          found.push({
            title: record.title,
            authors: record.authors,
            year: record.year,
            venue: record.venue,
            doi: record.doi,
            abstract: record.abstract,
            url: record.url,
            pdfUrl: record.pdfUrl,
            source: record.source,
            openAccess: record.openAccess,
            metadata: record.metadata
          })
        } else skipped++
      } catch {
        skipped++
      }
    }
    setProgress(skipped ? `有 ${skipped} 个 DOI 未解析成功。` : '')
    return found
  }

  const importRecords = async (): Promise<void> => {
    if (!project || !parsed) return
    setBusy(true)
    setError('')
    try {
      let records = parsed.records
      let skipped = 0
      if (!records.length && parsed.dois.length) {
        records = await resolveDois(parsed.dois)
        skipped = parsed.dois.length - records.length
      }
      if (!records.length) {
        setError('没有可导入的题录。请检查文件或 DOI。')
        return
      }
      const result = await getAPI().papers.addRecords(project.id, records)
      onImported({ added: result.added.length, duplicates: result.duplicates, skipped })
      toast.success(`收入 ${result.added.length} 篇文献${result.duplicates ? `，跳过重复 ${result.duplicates} 篇` : ''}。`)
      reset()
      onOpenChange(false)
    } catch (err) {
      setError(readableError(err))
    } finally {
      setBusy(false)
    }
  }

  const previewRows = parsed?.records.slice(0, 5) ?? []
  const summary = useMemo(() => {
    if (!parsed) return ''
    if (parsed.records.length) {
      return `${parsed.format.toUpperCase()} · 解析到 ${parsed.records.length} 条题录${parsed.records.length > 5 ? '（预览前 5 条）' : ''}`
    }
    if (parsed.dois.length) return `DOI 列表 · ${parsed.dois.length} 个标识符，导入时会向 Crossref 补全题录`
    return ''
  }, [parsed])

  return (
    <Modal
      open={open}
      onOpenChange={(next) => {
        if (!busy) {
          if (!next) reset()
          onOpenChange(next)
        }
      }}
      title="导入题录"
      description="支持 RIS、BibTeX、EndNote 与 DOI 列表；重复文献会自动跳过。"
      size="wide"
      footer={
        <>
          <Button variant="ghost" disabled={busy} onClick={() => onOpenChange(false)}>取消</Button>
          <Button
            variant="primary"
            loading={busy}
            disabled={!parsed || (!parsed.records.length && !parsed.dois.length)}
            icon={<ArrowRight size={15} />}
            onClick={() => void importRecords()}
          >
            收入文献库
          </Button>
        </>
      }
    >
      <Tabs
        items={[
          { id: 'paste', label: <><ListMagnifyingGlass size={14} /> 粘贴题录</> },
          { id: 'file', label: <><FileArrowUp size={14} /> 从文件读取</> },
          { id: 'campus', label: <><GraduationCap size={14} /> 知网 / 校园</> }
        ]}
        value={tab}
        onChange={(id) => setTab(id as TabId)}
      />

      {tab === 'paste' ? (
        <div className="import-section">
          <div className="import-hint-row">
            <span>自动识别 RIS / BibTeX / EndNote / DOI。也可以直接粘贴知网“导出参考文献”的内容。</span>
            <button type="button" className="link-btn" onClick={() => { setText(EXAMPLE); parse(EXAMPLE) }}>填入格式示例</button>
          </div>
          <textarea
            className="textarea textarea--code"
            rows={9}
            placeholder={'粘贴题录文本，或每行一个 DOI：\n10.1000/xyz123\n10.1016/j.example.2024.01.001'}
            value={text}
            onChange={(event) => {
              setText(event.currentTarget.value)
              setParsed(null)
              setError('')
            }}
          />
          <div className="row" style={{ marginTop: 10, justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
            <Button
              size="sm"
              icon={<ListMagnifyingGlass size={14} />}
              disabled={!text.trim()}
              onClick={() => parse(text)}
            >
              解析并预览
            </Button>
            <span className="hint">最多一次导入 300 条；DOI 列表最多解析 30 个。</span>
          </div>
        </div>
      ) : null}

      {tab === 'file' ? (
        <div className="import-section">
          <button
            type="button"
            className="import-dropzone"
            onClick={() => fileRef.current?.click()}
            onDragOver={(event) => event.preventDefault()}
            onDrop={(event) => {
              event.preventDefault()
              const file = event.dataTransfer.files?.[0]
              if (file) void handleFile(file)
            }}
          >
            <UploadSimple size={26} />
            <strong>{fileName || '选择或拖入题录文件'}</strong>
            <span>支持 .ris / .bib / .enw / .nbib / .txt，最大 25 MB</span>
          </button>
          <input
            ref={fileRef}
            type="file"
            accept=".ris,.bib,.bibtex,.enw,.nbib,.txt"
            hidden
            onChange={(event) => {
              const file = event.currentTarget.files?.[0]
              if (file) void handleFile(file)
              event.currentTarget.value = ''
            }}
          />
          {parsed && parsed.records.length ? (
            <div className="hint" style={{ marginTop: 10 }}>已读取并解析 {parsed.records.length} 条题录，可在下方确认预览。</div>
          ) : null}
          <div className="row" style={{ marginTop: 12, gap: 8 }}>
            <Button
              size="sm"
              variant="ghost"
              icon={<GraduationCap size={14} />}
              onClick={openCampus}
            >
              打开校园通道并导出 RIS
            </Button>
          </div>
        </div>
      ) : null}

      {tab === 'campus' ? (
        <div className="import-section">
          <div className="campus-steps">
            <div className="campus-step"><span>01</span><div><b>登录学校 VPN</b><p>在独立校园浏览窗口中输入你所在学校的统一身份认证。SciArk 不读取、不保存你的学校账号。</p></div></div>
            <div className="campus-step"><span>02</span><div><b>进入知网并检索</b><p>从学校数据库门户进入中国知网等已购资源，按平常方式检索文献。</p></div></div>
            <div className="campus-step"><span>03</span><div><b>导出题录</b><p>勾选文献 → 导出/参考文献 → 选择 RIS 或 EndNote → 下载题录文件。</p></div></div>
            <div className="campus-step"><span>04</span><div><b>回到 SciArk 导入</b><p>切换到“从文件读取”或粘贴题录。全文 PDF 请按学校规定合法下载与使用。</p></div></div>
          </div>
          <div className="row" style={{ marginTop: 14 }}>
            <Button icon={<GraduationCap size={15} />} onClick={openCampus}>打开校园通道</Button>
            <Button variant="ghost" icon={<LinkSimple size={14} />} onClick={() => setTab('paste')}>去粘贴题录</Button>
          </div>
          <div className="hint" style={{ marginTop: 12 }}>
            校园通道只是普通浏览器，不会自动抓取登录信息，也不会绕过知网的访问控制。能否下载全文取决于学校订阅与数据库许可。
          </div>
        </div>
      ) : null}

      {error ? <div className="inline-error" style={{ marginTop: 14, marginBottom: 0 }}>{error}</div> : null}
      {summary ? (
        <div className="import-preview">
          <div className="import-preview__head">
            <span className="eyebrow">IMPORT PREVIEW</span>
            <span className="text-xs muted">{summary}</span>
          </div>
          {previewRows.length ? (
            <div className="import-preview__rows">
              {previewRows.map((record, i) => (
                <div key={`${record.title}-${i}`} className="import-preview__row">
                  <span className="mono text-xs">{String(i + 1).padStart(2, '0')}</span>
                  <div>
                    <b>{record.title}</b>
                    <span>
                      {record.authors.slice(0, 3).join('、') || '作者未知'} · {record.year ?? '年份未知'} · {record.venue || '来源未知'}
                      {record.doi ? ` · ${record.doi}` : ''}
                    </span>
                  </div>
                </div>
              ))}
            </div>
          ) : parsed?.dois.length ? (
            <div className="import-doi-list">
              {parsed.dois.slice(0, 12).map((doi) => <span key={doi} className="tag">{doi}</span>)}
              {parsed.dois.length > 12 ? <span className="hint">等 {parsed.dois.length} 个</span> : null}
            </div>
          ) : null}
          {progress ? <div className="hint" style={{ marginTop: 9 }}>{progress}</div> : null}
        </div>
      ) : null}
      {parsed?.format === 'unknown' && text ? (
        <div className="hint" style={{ marginTop: 10 }}>
          未识别到结构化题录。请检查首行是否为 <span className="code">TY  - JOUR</span> 或 <span className="code">@article</span>。
        </div>
      ) : null}
    </Modal>
  )
}

