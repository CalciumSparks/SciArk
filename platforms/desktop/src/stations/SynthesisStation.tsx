import { useEffect, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

type TabId = 'matrix' | 'conflicts' | 'recompute' | 'consensus' | 'map';

interface ClaimRow {
  id?: string;
  claimText?: string;
  sectionKey?: string;
  blockIndex?: number;
  relation?: string;
  status?: string;
  sourceStatus?: string;
  confidence?: number;
  evidence?: {
    paperTitle?: string;
    quote?: string | null;
    passageText?: string;
  } | null;
}

interface ConflictItem {
  id?: string;
  claimText?: string;
  summary?: string;
  alternative?: string;
  question?: string;
  supports?: unknown[];
  contradicts?: unknown[];
}

interface RecomputeItem {
  id?: string;
  kind?: string;
  verdict?: string;
  claim?: string;
  detail?: string;
}

interface ExtractionTable {
  id: string;
  name?: string;
  title?: string;
  columns?: string[];
}

interface ExtractionCell {
  id?: string;
  paperId: string;
  columnName: string;
  value: string;
  status: string;
  exactQuote?: string;
  verified?: boolean;
}

interface ResearchMapView {
  counts?: Record<string, number>;
  topics?: Array<{ topic: string; paperCount: number; evidenceCount: number }>;
  gaps?: Array<{ topic: string; kind: string; detail: string }>;
}

export function SynthesisStation({ project }: { project: ProjectSummary | null }) {
  const [tab, setTab] = useState<TabId>('matrix');
  const [matrix, setMatrix] = useState<ClaimRow[]>([]);
  const [conflicts, setConflicts] = useState<ConflictItem[]>([]);
  const [recompute, setRecompute] = useState<RecomputeItem[]>([]);
  const [tables, setTables] = useState<ExtractionTable[]>([]);
  const [activeTable, setActiveTable] = useState<ExtractionTable | null>(null);
  const [tableCells, setTableCells] = useState<ExtractionCell[]>([]);
  const [tableCsv, setTableCsv] = useState('');
  const [newTableTitle, setNewTableTitle] = useState('');
  const [newTableCols, setNewTableCols] = useState('样本量,方法,结论');
  const [cellPaperId, setCellPaperId] = useState('');
  const [cellCol, setCellCol] = useState('');
  const [cellVal, setCellVal] = useState('');
  const [cellQuote, setCellQuote] = useState('');
  const [consensus, setConsensus] = useState<Record<string, unknown> | null>(null);
  const [researchMap, setResearchMap] = useState<ResearchMapView | null>(null);
  const [rawJson, setRawJson] = useState('');
  const [status, setStatus] = useState('');

  useShortcuts([
    { key: '1', alt: true, handler: () => setTab('matrix') },
    { key: '2', alt: true, handler: () => setTab('conflicts') },
    { key: '3', alt: true, handler: () => setTab('recompute') },
    { key: '4', alt: true, handler: () => setTab('consensus') },
    { key: '5', alt: true, handler: () => setTab('map') },
  ]);

  useEffect(() => {
    setActiveTable(null);
    setTableCells([]);
    setTableCsv('');
    setResearchMap(null);
    if (project?.id) {
      void loadAll(project.id);
    }
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id) void loadAll(project.id);
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id]);

  async function loadAll(projectId: string) {
    try {
      const [mRes, cRes, rRes, tRes, csRes] = await Promise.all([
        invokeCore<{ rows?: ClaimRow[] }>('synthesis.matrix', { projectId }).catch(() => ({})),
        invokeCore<{ conflicts?: ConflictItem[] }>('synthesis.conflicts', { projectId }).catch(() => ({})),
        invokeCore<{ items?: RecomputeItem[] }>('synthesis.recompute', { projectId }).catch(() => ({})),
        invokeCore<{ tables?: ExtractionTable[] }>('extract.table.list', { projectId }).catch(() => ({})),
        invokeCore<Record<string, unknown>>('citations.graph.consensus', { projectId }).catch(() => null),
      ]);
      const mData = mRes as { rows?: ClaimRow[] };
      const cData = cRes as { conflicts?: ConflictItem[] };
      const rData = rRes as { items?: RecomputeItem[] };
      const tData = tRes as { tables?: ExtractionTable[] };
      setMatrix(mData.rows ?? []);
      setConflicts(cData.conflicts ?? []);
      setRecompute(rData.items ?? []);
      setTables(tData.tables ?? []);
      setConsensus(csRes);
      setRawJson(JSON.stringify({ matrix: mRes, conflicts: cRes, recompute: rRes, tables: tRes, consensus: csRes }, null, 2));
      setStatus('已刷新本地确定性综合视图（不联网、不调用模型）。');
    } catch (e) {
      setStatus(`加载综合数据失败：${String(e)}`);
    }
  }

  async function decideClaim(id: string, decision: 'accept' | 'reject') {
    if (!project || !id) return;
    try {
      await invokeCore('claims.decide', { projectId: project.id, id, decision });
      setStatus(`已将断言标记为「${decision === 'accept' ? '已接受' : '已拒绝'}」。`);
      await loadAll(project.id);
    } catch (e) {
      setStatus(`更新断言失败：${String(e)}`);
    }
  }

  async function createExtractionTable() {
    if (!project || !newTableTitle.trim()) return;
    const columns = newTableCols
      .split(/[,，]/)
      .map((c) => c.trim())
      .filter(Boolean);
    if (columns.length === 0) {
      setStatus('请至少填写一个列名（以逗号分隔）。');
      return;
    }
    try {
      await invokeCore('extract.table.create', {
        projectId: project.id,
        title: newTableTitle.trim(),
        columns,
      });
      setNewTableTitle('');
      setStatus('已新建可验证证据抽取表。');
      await loadAll(project.id);
    } catch (e) {
      setStatus(`创建抽取表失败：${String(e)}`);
    }
  }

  async function openTable(t: ExtractionTable) {
    if (!project) return;
    try {
      const res = await invokeCore<{ table?: ExtractionTable; cells?: ExtractionCell[] }>(
        'extract.table.get',
        { projectId: project.id, tableId: t.id },
      );
      setActiveTable(res.table ?? t);
      setTableCells(res.cells ?? []);
      setCellCol((res.table?.columns ?? t.columns ?? [])[0] ?? '');
      setTableCsv('');
    } catch (e) {
      setStatus(`读取抽取表失败：${String(e)}`);
    }
  }

  async function addTableCell() {
    if (!project || !activeTable || !cellPaperId.trim() || !cellCol.trim()) return;
    try {
      await invokeCore('extract.table.setCell', {
        projectId: project.id,
        tableId: activeTable.id,
        paperId: cellPaperId.trim(),
        columnName: cellCol.trim(),
        value: cellVal.trim(),
        status: cellQuote.trim() ? 'extracted' : 'not_reported',
        exactQuote: cellQuote.trim() || undefined,
      });
      setCellVal('');
      setCellQuote('');
      setStatus('已写入抽取表单元格。');
      await openTable(activeTable);
    } catch (e) {
      setStatus(`写入单元格失败：${String(e)}`);
    }
  }

  async function verifyActiveTable() {
    if (!project || !activeTable) return;
    try {
      const res = await invokeCore<{ verified?: number; unverified?: number }>(
        'extract.table.verify',
        { projectId: project.id, tableId: activeTable.id },
      );
      setStatus(`核验完成：已验证 ${res.verified ?? 0} 格，待补原文 ${res.unverified ?? 0} 格。`);
      await openTable(activeTable);
    } catch (e) {
      setStatus(`核验失败：${String(e)}`);
    }
  }

  async function exportTableCsv() {
    if (!project || !activeTable) return;
    try {
      const res = await invokeCore<{ csv?: string }>('extract.table.exportCsv', {
        projectId: project.id,
        tableId: activeTable.id,
      });
      setTableCsv(res.csv ?? '');
      setStatus('已生成抽取表 CSV。');
    } catch (e) {
      setStatus(`导出 CSV 失败：${String(e)}`);
    }
  }

  async function generateResearchMap(save = false) {
    if (!project) return;
    try {
      const method = save ? 'researchmap.save' : 'researchmap.generate';
      const res = await invokeCore<ResearchMapView & { map?: ResearchMapView }>(method, {
        projectId: project.id,
      });
      setResearchMap(res.map ?? res);
      setStatus(save ? '已生成并保存研究版图快照。' : '已生成当前课题确定性研究版图。');
    } catch (e) {
      setStatus(`生成研究版图失败：${String(e)}`);
    }
  }

  const support = Number(consensus?.support ?? consensus?.supported ?? 0);
  const contradict = Number(consensus?.contradict ?? consensus?.contradicted ?? 0);
  const mention = Number(consensus?.mention ?? consensus?.inconclusive ?? 0);
  const totalVotes = Math.max(support + contradict + mention, 0);

  return (
    <div className="p-6 space-y-5 max-w-6xl mx-auto">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <div className="station-eyebrow">04 综合 · 证据矩阵、冲突、抽取表与研究版图</div>
          <h1 className="text-2xl font-bold text-[#0F172A] mt-1">论证矩阵与确定性核验</h1>
        </div>
        {project && (
          <button type="button" className="btn-secondary text-xs" onClick={() => void loadAll(project.id)}>
            刷新全部
          </button>
        )}
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
        <div className="card-raised p-3 text-center">
          <div className="text-xl font-bold text-[#0D9488]">{matrix.length}</div>
          <div className="text-[11px] text-[#64748B]">矩阵断言</div>
        </div>
        <div className="card-raised p-3 text-center">
          <div className="text-xl font-bold text-[#D97706]">{conflicts.length}</div>
          <div className="text-[11px] text-[#64748B]">中性冲突</div>
        </div>
        <div className="card-raised p-3 text-center">
          <div className="text-xl font-bold text-[#6366F1]">{recompute.length}</div>
          <div className="text-[11px] text-[#64748B]">重算线索</div>
        </div>
        <div className="card-raised p-3 text-center">
          <div className="text-xl font-bold text-[#0F172A]">{tables.length}</div>
          <div className="text-[11px] text-[#64748B]">抽取模板</div>
        </div>
      </div>

      {status && (
        <div className="status-banner">
          <span>{status}</span>
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
        </div>
      )}

      <div className="tab-bar">
        {[
          { id: 'matrix' as const, label: '证据矩阵', key: 'Alt+1' },
          { id: 'conflicts' as const, label: '多源冲突', key: 'Alt+2' },
          { id: 'recompute' as const, label: '确定性重算', key: 'Alt+3' },
          { id: 'consensus' as const, label: '抽取表与共识', key: 'Alt+4' },
          { id: 'map' as const, label: '研究版图', key: 'Alt+5' },
        ].map((t) => (
          <button
            key={t.id}
            type="button"
            onClick={() => setTab(t.id)}
            className={`tab-pill ${tab === t.id ? 'tab-pill-active' : ''}`}
          >
            <span>{t.label}</span>
            <span className="font-mono-code text-[10px] opacity-65">{t.key}</span>
          </button>
        ))}
      </div>

      {tab === 'matrix' && (
        <section className="card-raised p-4 space-y-2.5">
          {matrix.length === 0 ? (
            <div className="py-6 text-center text-xs text-[#64748B]">
              当前课题暂无断言矩阵记录。可先创建离线示范课题或运行证据关联分析。
            </div>
          ) : (
            matrix.map((row, idx) => (
              <div key={row.id ?? idx} className="card-interactive p-3.5 flex flex-col gap-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-[11px] font-mono-code">
                    <span className="badge badge-indigo">{row.relation || 'support'}</span>
                    <span className={`badge ${row.status === 'accepted' ? 'badge-green' : row.status === 'rejected' ? 'badge-red' : 'badge-slate'}`}>
                      {row.status || 'proposed'}
                    </span>
                    {row.sourceStatus && <span className="badge badge-teal">{row.sourceStatus}</span>}
                    {row.sectionKey && <span className="text-[#64748B]">{row.sectionKey}</span>}
                  </div>
                  {row.id && (
                    <div className="flex gap-1.5">
                      <button type="button" className="btn-secondary text-[11px] py-0.5 px-2" onClick={() => void decideClaim(row.id!, 'accept')}>
                        接受
                      </button>
                      <button type="button" className="btn-danger text-[11px] py-0.5 px-2" onClick={() => void decideClaim(row.id!, 'reject')}>
                        拒绝
                      </button>
                    </div>
                  )}
                </div>
                <div className="text-sm font-medium text-[#0F172A]">{row.claimText || '（未提供断言文本）'}</div>
                {row.evidence && (
                  <div className="text-xs text-[#475569] bg-[#F8FAFC] border border-[#E2E8F0] rounded-lg px-2.5 py-1.5">
                    <span className="font-semibold text-[#0F172A]">{row.evidence.paperTitle || '来源文献'}：</span>
                    <span>{row.evidence.quote || row.evidence.passageText || '—'}</span>
                  </div>
                )}
              </div>
            ))
          )}
        </section>
      )}

      {tab === 'conflicts' && (
        <section className="card-raised p-4 space-y-2.5">
          {conflicts.length === 0 ? (
            <div className="py-6 text-center text-xs text-[#64748B]">未检测到同主张方向冲突。</div>
          ) : (
            conflicts.map((item, idx) => (
              <div key={item.id ?? idx} className="p-3.5 rounded-xl border-l-[3px] border-[#D97706] bg-[#FEF3C7]/40 space-y-1">
                <div className="text-sm font-semibold text-[#0F172A]">{item.claimText || item.summary || `冲突条目 #${idx + 1}`}</div>
                {item.summary && <div className="text-xs text-[#334155]"><strong>观察：</strong>{item.summary}</div>}
                {item.alternative && <div className="text-xs text-[#475569]"><strong>可能的合理解释：</strong>{item.alternative}</div>}
                <div className="text-xs text-[#0F766E]"><strong>建议核查：</strong>{item.question || '建议回到原文人工核查适用条件与样本差异。'}</div>
                <div className="text-[11px] font-mono-code text-[#92400E]">
                  支持 {item.supports?.length ?? 0} · 矛盾 {item.contradicts?.length ?? 0}
                </div>
              </div>
            ))
          )}
        </section>
      )}

      {tab === 'recompute' && (
        <section className="card-raised overflow-x-auto">
          <table className="w-full text-left text-xs">
            <thead className="bg-[#F1F5F9] text-[#475569]">
              <tr>
                <th className="px-3 py-2.5">类型</th>
                <th className="px-3 py-2.5">状态</th>
                <th className="px-3 py-2.5">主张/算式</th>
                <th className="px-3 py-2.5">核验说明</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#E2E8F0]">
              {recompute.length === 0 ? (
                <tr>
                  <td colSpan={4} className="px-3 py-6 text-center text-[#64748B]">暂无重算结果。</td>
                </tr>
              ) : (
                recompute.map((it, idx) => {
                  const verdict = it.verdict || 'cannot_verify';
                  const badge = verdict === 'match' ? 'badge-green' : verdict === 'mismatch' ? 'badge-red' : 'badge-slate';
                  return (
                    <tr key={it.id ?? idx}>
                      <td className="px-3 py-2.5 font-mono-code">{it.kind || 'calc'}</td>
                      <td className="px-3 py-2.5"><span className={`badge font-mono-code ${badge}`}>{verdict}</span></td>
                      <td className="px-3 py-2.5 text-[#0F172A]">{it.claim || '—'}</td>
                      <td className="px-3 py-2.5 text-[#475569]">{it.detail || '—'}</td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </section>
      )}

      {tab === 'consensus' && (
        <div className="space-y-4">
          <section className="card-raised p-4 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">领域共识仪表（仅统计本课题已确认断言）</h2>
            {totalVotes === 0 ? (
              <div className="text-xs text-[#64748B]">暂无可统计的支持/矛盾/提及分布。</div>
            ) : (
              <div className="space-y-2">
                <div className="h-4 w-full rounded-full overflow-hidden flex bg-[#E2E8F0]">
                  <div className="bg-[#059669]" style={{ width: `${(support / totalVotes) * 100}%` }} />
                  <div className="bg-[#D97706]" style={{ width: `${(mention / totalVotes) * 100}%` }} />
                  <div className="bg-[#DC2626]" style={{ width: `${(contradict / totalVotes) * 100}%` }} />
                </div>
                <div className="flex gap-4 text-xs text-[#334155]">
                  <span>支持 {support}</span>
                  <span>提及/不确定 {mention}</span>
                  <span>矛盾 {contradict}</span>
                </div>
              </div>
            )}
          </section>

          <section className="card-raised p-4 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">可验证证据抽取表（{tables.length}）</h2>
            <div className="flex flex-wrap gap-2">
              <input className="input-field max-w-xs text-xs" value={newTableTitle} onChange={(e) => setNewTableTitle(e.target.value)} placeholder="新抽取表标题，如 方法对比表" />
              <input className="input-field max-w-sm text-xs" value={newTableCols} onChange={(e) => setNewTableCols(e.target.value)} placeholder="列名（逗号分隔），如 样本量,方法,结论" />
              <button type="button" className="btn-primary text-xs py-1" disabled={!project || !newTableTitle.trim()} onClick={() => void createExtractionTable()}>
                新建抽取表
              </button>
            </div>
            {tables.length === 0 ? (
              <div className="text-xs text-[#64748B]">尚未创建自定义列证据抽取表。</div>
            ) : (
              <ul className="divide-y divide-[#E2E8F0] text-sm">
                {tables.map((t) => (
                  <li key={t.id} className="py-2 flex items-center justify-between gap-2">
                    <span className="font-medium text-[#0F172A]">{t.title || t.name || t.id}</span>
                    <div className="flex items-center gap-2">
                      <span className="text-xs font-mono-code text-[#64748B]">{t.columns?.length ?? 0} 列</span>
                      <button type="button" className="btn-secondary text-[11px] py-0.5 px-2" onClick={() => void openTable(t)}>
                        展开编辑
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            )}

            {activeTable && (
              <div className="p-3.5 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] space-y-3 text-xs">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="font-semibold text-[#0F172A]">抽取表：{activeTable.title}</div>
                  <div className="flex gap-1.5">
                    <button type="button" className="btn-secondary text-[11px] py-1 px-2" onClick={() => void verifyActiveTable()}>确定性核验</button>
                    <button type="button" className="btn-secondary text-[11px] py-1 px-2" onClick={() => void exportTableCsv()}>导出 CSV</button>
                  </div>
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-4 gap-2">
                  <input className="input-field text-xs" value={cellPaperId} onChange={(e) => setCellPaperId(e.target.value)} placeholder="文献 ID/标识" />
                  <select className="input-field text-xs" value={cellCol} onChange={(e) => setCellCol(e.target.value)}>
                    {(activeTable.columns ?? []).map((c) => <option key={c} value={c}>{c}</option>)}
                  </select>
                  <input className="input-field text-xs" value={cellVal} onChange={(e) => setCellVal(e.target.value)} placeholder="提取值" />
                  <button type="button" className="btn-primary text-xs py-1" onClick={() => void addTableCell()}>写入单元格</button>
                </div>
                <input className="input-field text-xs" value={cellQuote} onChange={(e) => setCellQuote(e.target.value)} placeholder="原文逐字引文（可选，未填则标记 not_reported）" />
                {tableCells.length > 0 && (
                  <ul className="divide-y divide-[#E2E8F0]">
                    {tableCells.map((c, idx) => (
                      <li key={c.id ?? idx} className="py-1.5 flex justify-between gap-2">
                        <span><strong>{c.paperId}</strong> · {c.columnName} = {c.value}</span>
                        <span className={`badge ${c.verified ? 'badge-green' : 'badge-amber'}`}>{c.verified ? 'verified' : c.status}</span>
                      </li>
                    ))}
                  </ul>
                )}
                {tableCsv && (
                  <pre className="p-2.5 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code overflow-x-auto max-h-36">
                    {tableCsv}
                  </pre>
                )}
              </div>
            )}
          </section>
        </div>
      )}

      {tab === 'map' && (
        <section className="card-raised p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold text-[#0F172A]">确定性研究版图（主题覆盖与研究空白）</h2>
              <p className="text-xs text-[#64748B]">纯本地聚合课题文献、分析、证据与断言分布，不调用外部模型。</p>
            </div>
            <div className="flex gap-2">
              <button type="button" className="btn-secondary text-xs py-1" disabled={!project} onClick={() => void generateResearchMap(false)}>生成预览</button>
              <button type="button" className="btn-primary text-xs py-1" disabled={!project} onClick={() => void generateResearchMap(true)}>保存快照</button>
            </div>
          </div>
          {researchMap ? (
            <div className="space-y-3 text-xs">
              {researchMap.counts && (
                <div className="flex flex-wrap gap-2">
                  {Object.entries(researchMap.counts).map(([k, v]) => (
                    <span key={k} className="badge badge-slate font-mono-code">{k}: {v}</span>
                  ))}
                </div>
              )}
              {(researchMap.topics ?? []).length > 0 && (
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
                  {researchMap.topics!.map((tp) => (
                    <div key={tp.topic} className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0]">
                      <div className="font-semibold text-[#0F172A]">{tp.topic}</div>
                      <div className="text-[#64748B] mt-1 font-mono-code">文献 {tp.paperCount} · 证据 {tp.evidenceCount}</div>
                    </div>
                  ))}
                </div>
              )}
              {(researchMap.gaps ?? []).length > 0 && (
                <ul className="divide-y divide-[#E2E8F0] border border-[#E2E8F0] rounded-xl px-3 bg-[#FFFBEB]">
                  {researchMap.gaps!.map((g, i) => (
                    <li key={i} className="py-2 text-[#92400E]">
                      <strong>{g.topic}</strong> ({g.kind})：{g.detail}
                    </li>
                  ))}
                </ul>
              )}
            </div>
          ) : (
            <div className="py-8 text-center text-xs text-[#64748B]">点击「生成预览」查看主题覆盖度与研究空白报告。</div>
          )}
        </section>
      )}

      <details className="card-raised p-3">
        <summary className="text-xs font-semibold text-[#475569] cursor-pointer">展开原始 JSON 检查器</summary>
        <pre className="mt-2 text-[11px] font-mono-code text-[#0F172A] overflow-x-auto max-h-64 whitespace-pre-wrap">
          {rawJson || '{}'}
        </pre>
      </details>
    </div>
  );
}
