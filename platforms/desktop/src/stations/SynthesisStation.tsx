import { useEffect, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';
import type { WorkspaceTarget } from '../lib/workbench';

type ViewId = 'matrix' | 'claims' | 'map';

interface PaperRow {
  id: string;
  title: string;
  year?: number | null;
  authors?: string[];
}

interface EvidenceCard {
  id: string;
  paperId?: string;
  passageId?: string;
  quote: string;
  paperTitle?: string;
}

interface ClaimRow {
  id: string;
  claimText?: string;
  sectionKey?: string;
  blockIndex?: number;
  relation?: string;
  status?: string;
  sourceStatus?: string;
  passageId?: string;
  evidence?: {
    paperId?: string;
    paperTitle?: string;
    passageId?: string;
    quote?: string | null;
    passageText?: string;
  } | null;
}

interface ConflictSource {
  claimId?: string;
  paperId?: string;
  paperTitle?: string;
  passageId?: string;
  quote?: string;
}

interface ConflictItem {
  id?: string;
  claimText?: string;
  sectionKey?: string;
  blockIndex?: number;
  summary?: string;
  alternative?: string;
  question?: string;
  supports?: ConflictSource[];
  contradicts?: ConflictSource[];
}

interface RecomputeItem {
  id?: string;
  kind?: string;
  verdict?: string;
  claim?: string;
  detail?: string;
  anchor?: {
    sectionKey?: string;
    blockIndex?: number;
  };
}

interface ExtractionTable {
  id: string;
  title?: string;
  name?: string;
  columns?: string[];
}

interface ExtractionCell {
  id?: string;
  paperId: string;
  columnName: string;
  value: string;
  status: string;
  passageId?: string;
  exactQuote?: string;
  verified?: boolean;
}

interface ResearchMapView {
  id?: string;
  label?: string;
  counts?: Record<string, number>;
  topics?: Array<{ topic: string; paperCount: number; evidenceCount: number }>;
  gaps?: Array<{ topic: string; kind: string; detail: string }>;
}

export function SynthesisStation({
  project,
  devMode,
  target,
  onNavigateTarget,
}: {
  project: ProjectSummary | null;
  devMode: boolean;
  target: Extract<WorkspaceTarget, { station: 'synthesis' }> | null;
  onNavigateTarget: (next: WorkspaceTarget) => void;
}) {
  const [view, setView] = useState<ViewId>('matrix');
  const [papers, setPapers] = useState<PaperRow[]>([]);
  const [evidence, setEvidence] = useState<EvidenceCard[]>([]);
  const [matrix, setMatrix] = useState<ClaimRow[]>([]);
  const [conflicts, setConflicts] = useState<ConflictItem[]>([]);
  const [recompute, setRecompute] = useState<RecomputeItem[]>([]);
  const [consensus, setConsensus] = useState<Record<string, unknown> | null>(null);

  // Extraction tables (bound to real papers)
  const [tables, setTables] = useState<ExtractionTable[]>([]);
  const [activeTableId, setActiveTableId] = useState('');
  const [activeTable, setActiveTable] = useState<ExtractionTable | null>(null);
  const [tableCells, setTableCells] = useState<ExtractionCell[]>([]);
  const [newTableTitle, setNewTableTitle] = useState('');
  const [newTableCols, setNewTableCols] = useState('研究设计,样本量,方法,核心结论');
  const [showNewTable, setShowNewTable] = useState(false);
  const [selectedCell, setSelectedCell] = useState<{ paper: PaperRow; column: string } | null>(null);
  const [cellVal, setCellVal] = useState('');
  const [cellQuote, setCellQuote] = useState('');
  const [cellPassageId, setCellPassageId] = useState('');
  const [tableCsv, setTableCsv] = useState('');

  // Research map & citation traversal
  const [researchMap, setResearchMap] = useState<ResearchMapView | null>(null);
  const [seedPaperKey, setSeedPaperKey] = useState('');
  const [traverseResult, setTraverseResult] = useState<Record<string, unknown> | null>(null);
  const [rawJson, setRawJson] = useState('');
  const [status, setStatus] = useState('');

  useShortcuts([
    { key: '1', alt: true, handler: () => setView('matrix') },
    { key: '2', alt: true, handler: () => setView('claims') },
    { key: '3', alt: true, handler: () => setView('map') },
  ]);

  useEffect(() => {
    if (target?.view) setView(target.view);
    if (target?.tableId) setActiveTableId(target.tableId);
  }, [target]);

  useEffect(() => {
    setSelectedCell(null);
    setTableCsv('');
    setResearchMap(null);
    setTraverseResult(null);
    if (project?.id) void loadAll(project.id);
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id) void loadAll(project.id);
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id]);

  useEffect(() => {
    if (project?.id && activeTableId) {
      const found = tables.find((t) => t.id === activeTableId);
      if (found) void openTable(found);
    }
  }, [activeTableId, tables.length]);

  async function loadAll(projectId: string) {
    try {
      const [pRes, eRes, mRes, cRes, rRes, tRes, csRes] = await Promise.all([
        invokeCore<{ papers?: PaperRow[] }>('papers.list', { projectId, limit: 100 }).catch(() => ({ papers: [] })),
        invokeCore<{ cards?: EvidenceCard[] }>('evidence.list', { projectId }).catch(() => ({ cards: [] })),
        invokeCore<{ rows?: ClaimRow[] }>('synthesis.matrix', { projectId }).catch(() => ({ rows: [] })),
        invokeCore<{ conflicts?: ConflictItem[] }>('synthesis.conflicts', { projectId }).catch(() => ({ conflicts: [] })),
        invokeCore<{ items?: RecomputeItem[] }>('synthesis.recompute', { projectId }).catch(() => ({ items: [] })),
        invokeCore<{ tables?: ExtractionTable[] }>('extract.table.list', { projectId }).catch(() => ({ tables: [] })),
        invokeCore<Record<string, unknown>>('citations.graph.consensus', { projectId }).catch(() => null),
      ]);
      const pList = pRes.papers ?? [];
      setPapers(pList);
      if (!seedPaperKey && pList[0]?.id) setSeedPaperKey(pList[0].id);
      setEvidence(eRes.cards ?? []);
      setMatrix(mRes.rows ?? []);
      setConflicts(cRes.conflicts ?? []);
      setRecompute(rRes.items ?? []);
      const tList = tRes.tables ?? [];
      setTables(tList);
      if (!activeTableId && tList[0]?.id) {
        setActiveTableId(tList[0].id);
      } else if (activeTableId && tList.some((t) => t.id === activeTableId)) {
        const cur = tList.find((t) => t.id === activeTableId);
        if (cur) void openTable(cur);
      }
      setConsensus(csRes);
      if (devMode) {
        setRawJson(JSON.stringify({ matrix: mRes, conflicts: cRes, recompute: rRes, consensus: csRes }, null, 2));
      }
    } catch (e) {
      setStatus(`加载综合数据失败：${String(e)}`);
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
    } catch (e) {
      setStatus(`读取抽取表失败：${String(e)}`);
    }
  }

  async function createTable() {
    if (!project || !newTableTitle.trim()) return;
    const columns = newTableCols.split(/[,，]/).map((c) => c.trim()).filter(Boolean);
    if (columns.length === 0) return;
    try {
      const res = await invokeCore<{ table?: ExtractionTable; id?: string }>('extract.table.create', {
        projectId: project.id,
        title: newTableTitle.trim(),
        columns,
      });
      setNewTableTitle('');
      setShowNewTable(false);
      setStatus('已创建证据抽取表。');
      await loadAll(project.id);
      const nextId = res.table?.id ?? res.id;
      if (nextId) setActiveTableId(nextId);
    } catch (e) {
      setStatus(`创建失败：${String(e)}`);
    }
  }

  function selectMatrixCell(paper: PaperRow, column: string) {
    const existing = tableCells.find((c) => c.paperId === paper.id && c.columnName === column);
    setSelectedCell({ paper, column });
    setCellVal(existing?.value ?? '');
    setCellQuote(existing?.exactQuote ?? '');
    setCellPassageId(existing?.passageId ?? '');
  }

  async function saveSelectedCell() {
    if (!project || !activeTable || !selectedCell) return;
    try {
      await invokeCore('extract.table.setCell', {
        projectId: project.id,
        tableId: activeTable.id,
        paperId: selectedCell.paper.id,
        columnName: selectedCell.column,
        value: cellVal.trim(),
        status: cellQuote.trim() ? 'extracted' : 'not_reported',
        passageId: cellPassageId.trim() || undefined,
        exactQuote: cellQuote.trim() || undefined,
      });
      setStatus(`已保存「${selectedCell.paper.title.slice(0, 14)}… · ${selectedCell.column}」。`);
      await openTable(activeTable);
    } catch (e) {
      setStatus(`保存单元格失败：${String(e)}`);
    }
  }

  async function verifyActiveTable() {
    if (!project || !activeTable) return;
    try {
      const res = await invokeCore<{ verified?: number; unverified?: number }>('extract.table.verify', {
        projectId: project.id,
        tableId: activeTable.id,
      });
      setStatus(`核验完成：已验证 ${res.verified ?? 0} 格，待补原文 ${res.unverified ?? 0} 格。`);
      await openTable(activeTable);
    } catch (e) {
      setStatus(`核验失败：${String(e)}`);
    }
  }

  async function decideClaim(id: string, decision: 'accept' | 'reject') {
    if (!project) return;
    try {
      await invokeCore('claims.decide', { projectId: project.id, id, decision });
      setStatus(`断言已标记为「${decision === 'accept' ? '已接受' : '已拒绝'}」。`);
      await loadAll(project.id);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`更新失败：${String(e)}`);
    }
  }

  async function generateMap(save = false) {
    if (!project) return;
    try {
      const res = await invokeCore<ResearchMapView & { map?: ResearchMapView }>(
        save ? 'researchmap.save' : 'researchmap.generate',
        { projectId: project.id },
      );
      setResearchMap(res.map ?? res);
      setStatus(save ? '已保存研究版图快照。' : '已生成当前研究版图预览。');
    } catch (e) {
      setStatus(`生成研究版图失败：${String(e)}`);
    }
  }

  async function traverseCitations() {
    if (!project || !seedPaperKey) return;
    try {
      const res = await invokeCore<Record<string, unknown>>('citations.graph.traverse', {
        projectId: project.id,
        seedPaperKey,
        maxHops: 2,
      });
      setTraverseResult(res);
      setStatus('已完成局部引文网络遍历。');
    } catch (e) {
      setStatus(`引文遍历失败：${String(e)}`);
    }
  }

  const support = Number(consensus?.support ?? consensus?.supported ?? 0);
  const contradict = Number(consensus?.contradict ?? consensus?.contradicted ?? 0);
  const mention = Number(consensus?.mention ?? consensus?.inconclusive ?? 0);
  const totalVotes = Math.max(support + contradict + mention, 0);

  const selectedPaperEvidence = selectedCell
    ? evidence.filter((c) => c.paperId === selectedCell.paper.id)
    : [];

  return (
    <div className="workbench-shell flex-col">
      {/* Top compact header */}
      <div className="px-5 py-3 border-b border-[#E2E8F0] bg-white flex flex-wrap items-center justify-between gap-3 shrink-0">
        <div className="flex items-center gap-3">
          <div>
            <div className="station-eyebrow">04 综合 · 矩阵对比与论证裁决</div>
            <h1 className="text-lg font-bold text-[#0F172A]">证据矩阵与冲突工作板</h1>
          </div>
          <div className="hidden lg:flex items-center gap-2 text-[11px] pl-3 border-l border-[#E2E8F0]">
            <span className="badge badge-teal">文献 {papers.length}</span>
            <span className="badge badge-indigo">断言 {matrix.length}</span>
            <span className={conflicts.length > 0 ? 'badge badge-amber' : 'badge badge-slate'}>
              冲突 {conflicts.length}
            </span>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <div className="tab-bar">
            {([
              ['matrix', '证据抽取矩阵'],
              ['claims', `论证与冲突 (${matrix.length})`],
              ['map', '研究版图与引文'],
            ] as Array<[ViewId, string]>).map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => setView(id)}
                className={`tab-pill ${view === id ? 'tab-pill-active' : ''}`}
              >
                {label}
              </button>
            ))}
          </div>
          {project && (
            <button type="button" className="btn-secondary text-xs py-1.5" onClick={() => void loadAll(project.id)}>
              刷新
            </button>
          )}
        </div>
      </div>

      {status && (
        <div className="mx-5 mt-2.5 px-3 py-1.5 rounded-lg bg-[#F0FDFA] border border-[#99F6E4] text-[#0F766E] text-xs flex justify-between items-center shrink-0">
          <span>{status}</span>
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
        </div>
      )}

      {/* Main Content */}
      {view === 'matrix' && (
        <div className="flex-1 min-h-0 flex overflow-hidden">
          {/* Matrix Table Area */}
          <div className="flex-1 min-w-0 flex flex-col overflow-hidden p-4 gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2 shrink-0">
              <div className="flex items-center gap-2">
                <select
                  className="input-field text-xs py-1 w-auto min-w-[180px]"
                  value={activeTableId}
                  onChange={(e) => setActiveTableId(e.target.value)}
                >
                  {tables.length === 0 && <option value="">尚未创建抽取表</option>}
                  {tables.map((t) => (
                    <option key={t.id} value={t.id}>{t.title || t.name || t.id}</option>
                  ))}
                </select>
                <button type="button" className="btn-secondary text-xs py-1" disabled={!project} onClick={() => setShowNewTable((v) => !v)}>
                  + 新建抽取表
                </button>
              </div>
              {activeTable && (
                <div className="flex items-center gap-1.5">
                  <button type="button" className="btn-secondary text-xs py-1" onClick={() => void verifyActiveTable()}>
                    确定性核验
                  </button>
                  <button
                    type="button"
                    className="btn-secondary text-xs py-1"
                    onClick={() =>
                      project &&
                      void invokeCore<{ csv?: string }>('extract.table.exportCsv', {
                        projectId: project.id,
                        tableId: activeTable.id,
                      }).then((res) => setTableCsv(res.csv ?? ''))
                    }
                  >
                    导出 CSV
                  </button>
                </div>
              )}
            </div>

            {showNewTable && (
              <div className="card-raised p-3 flex flex-wrap items-center gap-2 text-xs shrink-0">
                <input className="input-field text-xs max-w-[180px]" value={newTableTitle} onChange={(e) => setNewTableTitle(e.target.value)} placeholder="表标题，如 方法对比表" />
                <input className="input-field text-xs flex-1 min-w-[220px]" value={newTableCols} onChange={(e) => setNewTableCols(e.target.value)} placeholder="维度列（逗号分隔）" />
                <button type="button" className="btn-primary text-xs py-1" onClick={() => void createTable()}>创建</button>
                <button type="button" className="btn-ghost py-1" onClick={() => setShowNewTable(false)}>取消</button>
              </div>
            )}

            <div className="flex-1 min-h-0 overflow-auto card-raised">
              {activeTable && papers.length > 0 ? (
                <table className="w-full text-left text-xs border-collapse">
                  <thead className="bg-[#F1F5F9] text-[#475569] sticky top-0 z-10">
                    <tr>
                      <th className="px-3 py-2.5 border-b border-r border-[#E2E8F0] min-w-[220px]">课题文献</th>
                      {(activeTable.columns ?? []).map((col) => (
                        <th key={col} className="px-3 py-2.5 border-b border-r border-[#E2E8F0] min-w-[150px]">
                          {col}
                        </th>
                      ))}
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-[#E2E8F0]">
                    {papers.map((p) => (
                      <tr key={p.id} className="hover:bg-[#F8FAFC]">
                        <td className="px-3 py-2.5 border-r border-[#E2E8F0] align-top">
                          <div className="font-semibold text-[#0F172A] line-clamp-2">{p.title}</div>
                          <div className="text-[10.5px] text-[#64748B] mt-0.5">{p.year || '—'} · {(p.authors ?? [])[0] || ''}</div>
                        </td>
                        {(activeTable.columns ?? []).map((col) => {
                          const cell = tableCells.find((c) => c.paperId === p.id && c.columnName === col);
                          const isSel = selectedCell?.paper.id === p.id && selectedCell?.column === col;
                          return (
                            <td
                              key={col}
                              onClick={() => selectMatrixCell(p, col)}
                              className={`px-3 py-2.5 border-r border-[#E2E8F0] align-top cursor-pointer transition-colors ${
                                isSel ? 'bg-[#CCFBF1]/60 ring-1 ring-inset ring-[#0D9488]' : ''
                              }`}
                            >
                              {cell?.value ? (
                                <div className="space-y-1">
                                  <div className="text-[#0F172A] line-clamp-2">{cell.value}</div>
                                  <span className={`inline-block w-2 h-2 rounded-full ${cell.verified ? 'bg-[#059669]' : 'bg-[#D97706]'}`} title={cell.verified ? '已核验原文' : cell.status} />
                                </div>
                              ) : (
                                <span className="text-[#94A3B8] italic">点击填写…</span>
                              )}
                            </td>
                          );
                        })}
                      </tr>
                    ))}
                  </tbody>
                </table>
              ) : (
                <div className="py-16 text-center text-xs text-[#64748B] space-y-2">
                  <div>{papers.length === 0 ? '课题暂无文献，请先前往「02 发现」收集文献。' : '点击上方「+ 新建抽取表」建立文献 × 维度对比矩阵。'}</div>
                </div>
              )}
            </div>

            {tableCsv && (
              <pre className="p-2.5 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-[11px] font-mono-code max-h-28 overflow-auto whitespace-pre-wrap shrink-0 text-[#334155]">
                {tableCsv}
              </pre>
            )}
          </div>

          {/* Right Cell Grounding Inspector */}
          <aside className="w-[330px] shrink-0 workbench-inspector p-4 overflow-y-auto space-y-3 text-xs">
            {selectedCell ? (
              <>
                <div>
                  <div className="text-[10.5px] font-bold text-[#0F766E]">单元格溯源编辑</div>
                  <div className="text-sm font-bold text-[#0F172A] mt-0.5 line-clamp-2">{selectedCell.paper.title}</div>
                  <div className="badge badge-indigo mt-1.5">{selectedCell.column}</div>
                </div>

                <div className="space-y-1.5">
                  <label className="font-semibold text-[#475569]">提取值</label>
                  <input className="input-field text-xs" value={cellVal} onChange={(e) => setCellVal(e.target.value)} placeholder="如：n = 1,240" />
                </div>

                <div className="space-y-1.5">
                  <label className="font-semibold text-[#475569]">原文逐字引文（用于确定性核验）</label>
                  <textarea className="input-field text-xs min-h-[78px]" value={cellQuote} onChange={(e) => setCellQuote(e.target.value)} placeholder="从下方证据卡点选，或留空标记 not_reported" />
                </div>

                <div className="flex gap-2">
                  <button type="button" className="btn-primary text-xs py-1.5 flex-1" onClick={() => void saveSelectedCell()}>
                    保存单元格
                  </button>
                  <button
                    type="button"
                    className="btn-secondary text-xs py-1.5"
                    onClick={() =>
                      onNavigateTarget({
                        station: 'reading',
                        paperId: selectedCell.paper.id,
                        passageId: cellPassageId || undefined,
                        highlightQuote: cellQuote || undefined,
                      })
                    }
                  >
                    回跳原文 →
                  </button>
                </div>

                <div className="pt-3 border-t border-[#E2E8F0] space-y-2">
                  <div className="font-semibold text-[#0F172A]">该文献已有证据卡（点选绑定）</div>
                  {selectedPaperEvidence.map((ev) => (
                    <button
                      key={ev.id}
                      type="button"
                      onClick={() => {
                        setCellQuote(ev.quote);
                        setCellPassageId(ev.passageId ?? '');
                      }}
                      className="w-full text-left evidence-card hover:bg-[#FEF3C7] cursor-pointer"
                    >
                      <div className="line-clamp-3 text-[#0F172A]">{ev.quote}</div>
                    </button>
                  ))}
                  {selectedPaperEvidence.length === 0 && (
                    <div className="text-[#64748B]">该文献暂无证据卡，可先去「03 研读」划词摘录。</div>
                  )}
                </div>
              </>
            ) : (
              <div className="py-16 text-center text-[#64748B] leading-relaxed">
                点击左侧表格中的任意单元格，即可绑定原文证据卡、进行确定性核验或回跳 PDF 原文。
              </div>
            )}
          </aside>
        </div>
      )}

      {view === 'claims' && (
        <div className="flex-1 min-h-0 flex overflow-hidden">
          <div className="flex-1 overflow-y-auto p-5 space-y-4">
            {/* Conflicts pinned on top */}
            {conflicts.length > 0 && (
              <section className="space-y-2.5">
                <h2 className="text-xs font-bold tracking-wider text-[#92400E]">多源方向冲突（需优先核查 · {conflicts.length}）</h2>
                {conflicts.map((item, idx) => (
                  <div key={item.id ?? idx} className="p-4 rounded-xl border-l-[3px] border-[#D97706] bg-[#FFFBEB] border border-[#FDE68A] space-y-1.5 text-xs">
                    <div className="text-sm font-bold text-[#0F172A]">{item.claimText || item.summary}</div>
                    {item.summary && <div className="text-[#334155]"><strong>观察：</strong>{item.summary}</div>}
                    {item.alternative && <div className="text-[#475569]"><strong>可能的合理解释：</strong>{item.alternative}</div>}
                    <div className="text-[#0F766E]"><strong>建议核查：</strong>{item.question || '建议回到原文核查研究条件与样本差异。'}</div>
                    <div className="flex flex-wrap gap-2 pt-1">
                      {item.sectionKey && (
                        <button
                          type="button"
                          className="btn-secondary text-[11px] py-0.5 px-2"
                          onClick={() =>
                            onNavigateTarget({
                              station: 'draft',
                              sectionKey: item.sectionKey,
                              blockIndex: item.blockIndex,
                            })
                          }
                        >
                          定位正文段落 →
                        </button>
                      )}
                      {item.supports?.[0]?.paperId && (
                        <button
                          type="button"
                          className="btn-ghost text-[#059669] py-0.5 px-1.5"
                          onClick={() =>
                            onNavigateTarget({
                              station: 'reading',
                              paperId: item.supports![0].paperId,
                              passageId: item.supports![0].passageId,
                            })
                          }
                        >
                          查看支持原文 →
                        </button>
                      )}
                      {item.contradicts?.[0]?.paperId && (
                        <button
                          type="button"
                          className="btn-ghost text-[#DC2626] py-0.5 px-1.5"
                          onClick={() =>
                            onNavigateTarget({
                              station: 'reading',
                              paperId: item.contradicts![0].paperId,
                              passageId: item.contradicts![0].passageId,
                            })
                          }
                        >
                          查看矛盾原文 →
                        </button>
                      )}
                    </div>
                  </div>
                ))}
              </section>
            )}

            {/* Claims list */}
            <section className="space-y-2.5">
              <h2 className="text-xs font-bold tracking-wider text-[#475569]">断言—证据连接 ({matrix.length})</h2>
              {matrix.map((row) => (
                <div key={row.id} className="card-interactive p-4 space-y-2">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                      <span className="badge badge-indigo">{row.relation || 'support'}</span>
                      <span className={`badge ${row.status === 'accepted' ? 'badge-green' : row.status === 'rejected' ? 'badge-red' : 'badge-amber'}`}>
                        {row.status === 'accepted' ? '已接受' : row.status === 'rejected' ? '已拒绝' : row.status === 'stale' ? '已过期' : '待确认'}
                      </span>
                      {row.sectionKey && <span className="font-mono-code text-[#64748B]">{row.sectionKey} · ¶{(row.blockIndex ?? 0) + 1}</span>}
                    </div>
                    <div className="flex gap-1.5">
                      <button type="button" className="btn-secondary text-[11px] py-0.5 px-2 text-[#059669]" onClick={() => void decideClaim(row.id, 'accept')}>接受</button>
                      <button type="button" className="btn-danger text-[11px] py-0.5 px-2" onClick={() => void decideClaim(row.id, 'reject')}>拒绝</button>
                    </div>
                  </div>
                  <div className="text-sm font-medium text-[#0F172A]">{row.claimText || '（未提供断言文本）'}</div>
                  {row.evidence && (
                    <div className="text-xs text-[#475569] bg-[#F8FAFC] border border-[#E2E8F0] rounded-lg px-3 py-2">
                      <strong className="text-[#0F172A]">{row.evidence.paperTitle || '来源文献'}：</strong>
                      {row.evidence.quote || row.evidence.passageText || '—'}
                    </div>
                  )}
                  <div className="flex gap-3 text-[11px] pt-0.5">
                    {row.evidence?.paperId && (
                      <button
                        type="button"
                        className="text-[#0F766E] hover:underline cursor-pointer font-medium"
                        onClick={() =>
                          onNavigateTarget({
                            station: 'reading',
                            paperId: row.evidence!.paperId,
                            passageId: row.evidence!.passageId ?? row.passageId,
                            highlightQuote: row.evidence!.quote ?? undefined,
                          })
                        }
                      >
                        查看原文证据 →
                      </button>
                    )}
                    {row.sectionKey && (
                      <button
                        type="button"
                        className="text-[#4F46E5] hover:underline cursor-pointer font-medium"
                        onClick={() =>
                          onNavigateTarget({
                            station: 'draft',
                            sectionKey: row.sectionKey,
                            blockIndex: row.blockIndex,
                          })
                        }
                      >
                        定位正文段落 →
                      </button>
                    )}
                  </div>
                </div>
              ))}
              {matrix.length === 0 && (
                <div className="py-12 text-center text-xs text-[#64748B] card-raised">
                  暂无断言连接记录；可先在「03 研读」摘录证据卡或体验离线示范课题。
                </div>
              )}
            </section>
          </div>

          {/* Right rail: Consensus meter + Deterministic recompute */}
          <aside className="w-[320px] shrink-0 workbench-inspector p-4 overflow-y-auto space-y-4 text-xs">
            <section className="space-y-2">
              <h3 className="font-bold text-[#0F172A]">本课题共识仪表</h3>
              {totalVotes === 0 ? (
                <div className="text-[#64748B]">暂无已确认的支持/矛盾分布。</div>
              ) : (
                <div className="space-y-2">
                  <div className="h-3.5 w-full rounded-full overflow-hidden flex bg-[#E2E8F0]">
                    <div className="bg-[#059669]" style={{ width: `${(support / totalVotes) * 100}%` }} />
                    <div className="bg-[#D97706]" style={{ width: `${(mention / totalVotes) * 100}%` }} />
                    <div className="bg-[#DC2626]" style={{ width: `${(contradict / totalVotes) * 100}%` }} />
                  </div>
                  <div className="flex justify-between text-[11px] text-[#334155]">
                    <span>支持 {support}</span>
                    <span>提及 {mention}</span>
                    <span>矛盾 {contradict}</span>
                  </div>
                </div>
              )}
            </section>

            <section className="pt-3 border-t border-[#E2E8F0] space-y-2">
              <h3 className="font-bold text-[#0F172A]">确定性重算 ({recompute.length})</h3>
              <div className="space-y-2">
                {recompute.map((it, idx) => (
                  <div
                    key={it.id ?? idx}
                    onClick={() =>
                      it.anchor?.sectionKey &&
                      onNavigateTarget({
                        station: 'draft',
                        sectionKey: it.anchor.sectionKey,
                        blockIndex: it.anchor.blockIndex,
                      })
                    }
                    className={`p-2.5 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] space-y-1 ${
                      it.anchor?.sectionKey ? 'cursor-pointer hover:border-[#0D9488]' : ''
                    }`}
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-mono-code text-[10.5px] text-[#64748B]">{it.kind || 'calc'}</span>
                      <span className={`badge ${it.verdict === 'match' ? 'badge-green' : it.verdict === 'mismatch' ? 'badge-red' : 'badge-slate'}`}>
                        {it.verdict || 'cannot_verify'}
                      </span>
                    </div>
                    <div className="text-[#0F172A]">{it.claim || '—'}</div>
                    {it.detail && <div className="text-[#64748B] text-[11px]">{it.detail}</div>}
                  </div>
                ))}
                {recompute.length === 0 && <div className="text-[#64748B]">未检测到待重算算式或数值。</div>}
              </div>
            </section>
          </aside>
        </div>
      )}

      {view === 'map' && (
        <div className="flex-1 overflow-y-auto p-5 space-y-4 max-w-5xl w-full mx-auto text-xs">
          <section className="card-raised p-5 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-sm font-bold text-[#0F172A]">确定性研究版图</h2>
                <p className="text-[#64748B]">聚合本课题主题覆盖度与研究空白，不调用外部模型。</p>
              </div>
              <div className="flex gap-2">
                <button type="button" className="btn-secondary text-xs py-1" disabled={!project} onClick={() => void generateMap(false)}>生成预览</button>
                <button type="button" className="btn-primary text-xs py-1" disabled={!project} onClick={() => void generateMap(true)}>保存快照</button>
              </div>
            </div>
            {researchMap ? (
              <div className="space-y-3">
                {researchMap.topics && researchMap.topics.length > 0 && (
                  <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-2.5">
                    {researchMap.topics.map((tp) => (
                      <div key={tp.topic} className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0]">
                        <div className="font-semibold text-[#0F172A]">{tp.topic}</div>
                        <div className="text-[#64748B] mt-1">文献 {tp.paperCount} · 证据 {tp.evidenceCount}</div>
                      </div>
                    ))}
                  </div>
                )}
                {researchMap.gaps && researchMap.gaps.length > 0 && (
                  <div className="space-y-1.5">
                    {researchMap.gaps.map((g, i) => (
                      <div key={i} className="p-2.5 rounded-lg bg-[#FFFBEB] border border-[#FDE68A] text-[#92400E]">
                        <strong>{g.topic}</strong> ({g.kind})：{g.detail}
                      </div>
                    ))}
                  </div>
                )}
              </div>
            ) : (
              <div className="py-8 text-center text-[#64748B]">点击「生成预览」查看主题覆盖度与研究空白。</div>
            )}
          </section>

          <section className="card-raised p-5 space-y-3">
            <h2 className="text-sm font-bold text-[#0F172A]">局部引文网络遍历（2 跳）</h2>
            <div className="flex flex-wrap gap-2">
              <select
                className="input-field text-xs flex-1 min-w-[220px]"
                value={seedPaperKey}
                onChange={(e) => setSeedPaperKey(e.target.value)}
              >
                {papers.length === 0 && <option value="">暂无文献</option>}
                {papers.map((p) => (
                  <option key={p.id} value={p.id}>{p.title}</option>
                ))}
              </select>
              <button type="button" className="btn-primary text-xs py-1.5" disabled={!project || !seedPaperKey} onClick={() => void traverseCitations()}>
                开始遍历
              </button>
            </div>
            {traverseResult && (
              <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1 text-[#334155]">
                <div>已发现节点数：<strong>{Array.isArray(traverseResult.nodes) ? traverseResult.nodes.length : 0}</strong></div>
                <div>枢纽文献数：<strong>{Array.isArray(traverseResult.hubs) ? traverseResult.hubs.length : 0}</strong></div>
              </div>
            )}
          </section>

          {devMode && (
            <details className="card-raised p-3">
              <summary className="text-xs font-semibold text-[#475569] cursor-pointer">开发者调试 · 原始 JSON 检查器</summary>
              <pre className="mt-2 text-[11px] font-mono-code text-[#0F172A] overflow-x-auto max-h-60 whitespace-pre-wrap">
                {rawJson || '{}'}
              </pre>
            </details>
          )}
        </div>
      )}
    </div>
  );
}
