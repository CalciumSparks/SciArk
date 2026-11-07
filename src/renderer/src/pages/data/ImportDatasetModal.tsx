import { useEffect, useState } from 'react'
import { ArrowRight, CheckCircle, Table } from '@phosphor-icons/react'
import type { DatasetColumn } from '@shared/types'
import type { ParsedDatasetFile } from '@/lib/dataImport'
import { Modal } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { Field } from '@/components/ui/Field'
import { formatCell } from '@shared/data'

export function ImportDatasetModal({
  open,
  onOpenChange,
  parsed,
  busy,
  onConfirm
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  parsed: ParsedDatasetFile | null
  busy: boolean
  onConfirm: (name: string) => Promise<void>
}): React.JSX.Element {
  const [name, setName] = useState('')
  useEffect(() => {
    if (parsed) setName(parsed.name)
  }, [parsed])

  return (
    <Modal
      open={open}
      onOpenChange={onOpenChange}
      title="确认数据集"
      description={parsed ? `${parsed.fileName}${parsed.sheetName ? ` · 工作表 ${parsed.sheetName}` : ''}` : undefined}
      size="wide"
      footer={
        <>
          <Button variant="ghost" disabled={busy} onClick={() => onOpenChange(false)}>取消</Button>
          <Button
            variant="primary"
            loading={busy}
            icon={<ArrowRight size={15} />}
            disabled={!parsed || !name.trim()}
            onClick={() => void onConfirm(name)}
          >
            收入工作台
          </Button>
        </>
      }
    >
      {parsed ? (
        <div className="dataset-import">
          <div className="dataset-import__summary">
            <div><span className="display">{parsed.rows.length.toLocaleString('zh-CN')}</span><small>行</small></div>
            <div><span className="display">{parsed.columns.length}</span><small>列</small></div>
            <div><span className="display">{parsed.columns.filter((c) => c.type === 'number').length}</span><small>数值列</small></div>
            <div><span className="display">{parsed.columns.reduce((s, c) => s + c.missing, 0).toLocaleString('zh-CN')}</span><small>缺失值</small></div>
          </div>
          <Field label="数据集名称">
            <input className="input" value={name} onChange={(event) => setName(event.currentTarget.value)} maxLength={120} />
          </Field>
          {parsed.warnings.length ? (
            <div className="dataset-import__warnings">
              {parsed.warnings.map((warning) => <span key={warning}>{warning}</span>)}
            </div>
          ) : null}
          <div className="dataset-import__section">
            <div className="row row--between">
              <span className="eyebrow">COLUMN TYPES / 列类型</span>
              <span className="hint">导入后可在清洗中调整处理方式</span>
            </div>
            <div className="import-columns">
              {parsed.columns.map((column) => (
                <ColumnChip key={column.key} column={column} />
              ))}
            </div>
          </div>
          <div className="dataset-import__section">
            <div className="row row--between">
              <span className="eyebrow">FIRST ROWS / 数据预览</span>
              <span className="hint"><Table size={12} /> 前 5 行</span>
            </div>
            <div className="table-wrap dataset-preview-table">
              <table className="data-table">
                <thead>
                  <tr>{parsed.columns.slice(0, 10).map((column) => <th key={column.key}>{column.name}</th>)}</tr>
                </thead>
                <tbody>
                  {parsed.rows.slice(0, 5).map((row, index) => (
                    <tr key={index}>
                      {parsed.columns.slice(0, 10).map((column) => (
                        <td key={column.key}>{formatCell(row[column.key] ?? null) || '—'}</td>
                      ))}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {parsed.columns.length > 10 ? <div className="hint" style={{ marginTop: 4 }}>另有 {parsed.columns.length - 10} 列未在此预览。</div> : null}
          </div>
          <div className="dataset-import__note">
            <CheckCircle size={15} />
            <span>原始文件不会被修改。清洗和转换会生成新的数据集版本。</span>
          </div>
        </div>
      ) : null}
    </Modal>
  )
}

function ColumnChip({ column }: { column: DatasetColumn }): React.JSX.Element {
  return (
    <span className="import-column">
      <span className={`import-column__type type-${column.type}`}>{column.type === 'number' ? 'NUM' : column.type === 'date' ? 'DATE' : column.type === 'boolean' ? 'BOOL' : 'TXT'}</span>
      <span>{column.name}</span>
      {column.missing ? <small>{column.missing} 缺失</small> : null}
    </span>
  )
}
