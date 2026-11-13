import { useEffect, useState } from 'react'
import { Books, CheckCircle, CircleNotch, Copy, FolderSimple, WarningCircle } from '@phosphor-icons/react'
import type { ZoteroCollection, ZoteroDetectResult } from '@shared/zotero'
import type { ImportRecord } from '@shared/types'
import { getAPI, readableError } from '@/lib/api'
import { copyToClipboard } from '@/lib/clipboard'
import { toast } from '@/store/toast'
import { Button } from '@/components/ui/Button'
import { Modal } from '@/components/ui/Modal'

interface ZoteroImportDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  projectId: string
  onImported: () => Promise<void>
}

/**
 * Zotero 本地库导入。
 *
 * 只读探测 Zotero 的数据目录；导入后把条目写进当前课题文献库，
 * 并把标签、条目类型等保留在 metadata 中，便于后续 BibTeX 导出。
 */
export function ZoteroImportDialog({
  open,
  onOpenChange,
  projectId,
  onImported
}: ZoteroImportDialogProps): React.JSX.Element {
  const api = getAPI()
  const [detect, setDetect] = useState<ZoteroDetectResult | null>(null)
  const [collections, setCollections] = useState<ZoteroCollection[]>([])
  const [selected, setSelected] = useState<number | null>(null)
  const [loading, setLoading] = useState(false)
  const [importing, setImporting] = useState(false)
  const [error, setError] = useState('')
  const [result, setResult] = useState<ImportRecord[] | null>(null)

  useEffect(() => {
    if (!open) return
    let cancelled = false
    setLoading(true)
    setError('')
    setResult(null)
    Promise.all([api.zotero.detect(), api.zotero.collections()])
      .then(([info, list]) => {
        if (cancelled) return
        setDetect(info)
        setCollections(list)
        setSelected(list[0]?.id ?? null)
      })
      .catch((cause) => {
        if (!cancelled) setError(readableError(cause))
      })
      .finally(() => {
        if (!cancelled) setLoading(false)
      })
    return () => {
      cancelled = true
    }
  }, [api, open])

  const importCollection = async (): Promise<void> => {
    if (selected == null || importing) return
    setImporting(true)
    setError('')
    try {
      const records = await api.zotero.importCollection(projectId, selected)
      setResult(records)
      await onImported()
      toast.success(
        records.length
          ? `已从 Zotero 导入 ${records.length} 条题录；重复条目已自动跳过。`
          : '这个分类里没有可导入的常规条目。'
      )
    } catch (cause) {
      setError(readableError(cause))
    } finally {
      setImporting(false)
    }
  }

  const copyBibtex = async (): Promise<void> => {
    try {
      const text = await api.zotero.exportBibtex(projectId)
      if (!text.trim()) {
        toast.info('当前文献库还没有可导出的条目。')
        return
      }
      await copyToClipboard(text)
      toast.success('已复制当前文献库的 BibTeX。')
    } catch (cause) {
      toast.error(readableError(cause))
    }
  }

  const current = collections.find((item) => item.id === selected) ?? null

  return (
    <Modal
      open={open}
      onOpenChange={onOpenChange}
      title="从 Zotero 导入题录"
      description="只读连接本机 Zotero 数据库，按分类导入；不会修改或同步 Zotero 原库。"
      size="wide"
      footer={
        <>
          <Button variant="ghost" icon={<Copy size={14} />} onClick={() => void copyBibtex()}>
            复制全库 BibTeX
          </Button>
          <div className="row" style={{ gap: 8, marginLeft: 'auto' }}>
            <Button variant="ghost" onClick={() => onOpenChange(false)}>
              关闭
            </Button>
            <Button
              variant="primary"
              disabled={selected == null || importing || !collections.length}
              icon={importing ? <CircleNotch className="spin" size={14} /> : <Books size={14} />}
              onClick={() => void importCollection()}
            >
              {importing ? '正在读取 Zotero…' : current ? `导入「${current.name}」` : '选择分类'}
            </Button>
          </div>
        </>
      }
    >
      <div className="zotero-dialog">
        <div className={`zotero-detect ${detect?.available ? 'is-ok' : 'is-warn'}`}>
          {detect?.available ? <CheckCircle size={17} weight="fill" /> : <WarningCircle size={17} weight="fill" />}
          <div>
            <strong>{detect?.available ? '已找到 Zotero 本地库' : '没有找到可用的 Zotero 数据库'}</strong>
            <span>
              {detect?.available
                ? `${detect.path}${detect.version ? ` · schema ${detect.version}` : ''}`
                : '请先安装并打开一次 Zotero，或用 ZOTERO_DATA_DIR 指向数据目录。'}
            </span>
          </div>
        </div>

        {loading ? (
          <div className="zotero-empty">
            <CircleNotch className="spin" size={17} />
            正在读取分类…
          </div>
        ) : null}

        {!loading && collections.length === 0 && detect?.available ? (
          <div className="zotero-empty">Zotero 库里还没有分类。可以先用 Zotero 建一个分类再回来。</div>
        ) : null}

        {collections.length ? (
          <div className="zotero-collections" role="listbox" aria-label="Zotero 分类">
            {collections.map((collection) => (
              <button
                key={collection.id}
                type="button"
                role="option"
                aria-selected={selected === collection.id}
                className={`zotero-collection ${selected === collection.id ? 'is-active' : ''}`}
                onClick={() => setSelected(collection.id)}
              >
                <FolderSimple size={16} />
                <span>{collection.name}</span>
                <em>{collection.itemCount} 条</em>
              </button>
            ))}
          </div>
        ) : null}

        {error ? <div className="zotero-error">{error}</div> : null}

        {result ? (
          <div className="zotero-result">
            <CheckCircle size={16} weight="fill" />
            本次读取 {result.length} 条；文献库已刷新。
          </div>
        ) : null}
      </div>
    </Modal>
  )
}
