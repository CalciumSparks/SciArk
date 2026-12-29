import { useEffect, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

type TabId = 'matrix' | 'conflicts' | 'recompute' | 'consensus';

interface ClaimRow {
  id?: string;
  claim?: string;
  sectionKey?: string;
  blockIndex?: number;
  relation?: string;
  status?: string;
  confidence?: number;
  evidenceCount?: number;
}

interface ConflictItem {
  claim?: string;
  summary?: string;
  explanation?: string;
  supportCount?: number;
  contradictCount?: number;
}

interface RecomputeItem {
  kind?: string;
  status?: string;
  claim?: string;
  detail?: string;
}

interface ExtractionTable {
  id: string;
  name?: string;
  title?: string;
  columns?: unknown[];
}

export function SynthesisStation({ project }: { project: ProjectSummary | null }) {
  const [tab, setTab] = useState<TabId>('matrix');
  const [matrix, setMatrix] = useState<ClaimRow[]>([]);
  const [conflicts, setConflicts] = useState<ConflictItem[]>([]);
  const [recompute, setRecompute] = useState<RecomputeItem[]>([]);
  const [tables, setTables] = useState<ExtractionTable[]>([]);
  const [consensus, setConsensus] = useState<Record<string, unknown> | null>(null);
  const [rawJson, setRawJson] = useState('');
  const [status, setStatus] = useState('');

  useShortcuts([
    { key: '1', alt: true, handler: () => setTab('matrix') },
    { key: '2', alt: true, handler: () => setTab('conflicts') },
    { key: '3', alt: true, handler: () => setTab('recompute') },
    { key: '4', alt: true, handler: () => setTab('consensus') },
    {
      key: 'r',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) void loadAll(project.id);
      },
    },
  ]);

  useEffect(() => {
    if (project?.id) {
      void loadAll(project.id);
    }
  }, [project?.id]);

  async function loadAll(projectId: string) {
    try {
      const [mRes, cRes, rRes, tRes, csRes] = await Promise.all([
        invokeCore<{ rows?: ClaimRow[]; claims?: ClaimRow[] }>('synthesis.matrix', { projectId }).catch(() => ({})),
        invokeCore<{ conflicts?: ConflictItem[] }>('synthesis.conflicts', { projectId }).catch(() => ({})),
        invokeCore<{ items?: RecomputeItem[] }>('synthesis.recompute', { projectId }).catch(() => ({})),
        invokeCore<{ tables?: ExtractionTable[] }>('extract.tables.list', { projectId }).catch(() => ({})),
        invokeCore<Record<string, unknown>>('citations.consensus', { projectId }).catch(() => null),
      ]);
      const mData = mRes as { rows?: ClaimRow[]; claims?: ClaimRow[] };
      const cData = cRes as { conflicts?: ConflictItem[] };
      const rData = rRes as { items?: RecomputeItem[] };
      const tData = tRes as { tables?: ExtractionTable[] };
      setMatrix(mData.rows ?? mData.claims ?? []);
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

  async function decideClaim(id: string, decision: 'accepted' | 'rejected') {
    if (!project || !id) return;
    try {
      await invokeCore('claims.decide', { projectId: project.id, id, decision });
      setStatus(`已将断言标记为「${decision === 'accepted' ? '已接受' : '已拒绝'}」。`);
      await loadAll(project.id);
    } catch (e) {
      setStatus(`更新断言失败：${String(e)}`);
    }
  }

  const support = Number(consensus?.support ?? consensus?.supported ?? 0);
  const contradict = Number(consensus?.contradict ?? consensus?.contradicted ?? 0);
  const mention = Number(consensus?.mention ?? consensus?.inconclusive ?? 0);
  const totalVotes = Math.max(support + contradict + mention, 0);

  return (
    <div className="p-6 space-y-5 max-w-6xl mx-auto">
      <div className="flex items-start justify-between gap-4">
        <div>
          <div className="text-[11px] font-semibold tracking-wider text-[#D97706]">04 综合 · 证据矩阵、冲突与重算</div>
          <h1 className="text-2xl font-bold text-[#0F172A] mt-1">论证矩阵与确定性核验</h1>
        </div>
        {project && (
          <button type="button" className="btn-secondary text-xs" onClick={() => loadAll(project.id)}>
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

      {status && <div className="px-3 py-2 rounded-lg bg-[#CCFBF1] text-[#0F766E] text-xs">{status}</div>}

      <div className="flex flex-wrap gap-2 border-b border-[#E2E8F0] pb-2">
        {[
          { id: 'matrix' as const, label: '证据矩阵', key: 'Alt+1' },
          { id: 'conflicts' as const, label: '多源冲突', key: 'Alt+2' },
          { id: 'recompute' as const, label: '确定性重算', key: 'Alt+3' },
          { id: 'consensus' as const, label: '抽取表与共识', key: 'Alt+4' },
        ].map((t) => (
          <button
            key={t.id}
            type="button"
            title={`${t.label} (${t.key})`}
            onClick={() => setTab(t.id)}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
              tab === t.id ? 'bg-[#0D9488] text-white' : 'bg-[#F1F5F9] text-[#334155]'
            }`}
          >
            {t.label} <span className="font-mono-code text-[10px] opacity-75 ml-1">{t.key}</span>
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
              <div key={row.id ?? idx} className="p-3 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] flex flex-col gap-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2 text-[11px] font-mono-code">
                    <span className="px-1.5 py-0.5 rounded bg-[#E0E7FF] text-[#4338CA]">{row.relation || 'support'}</span>
                    <span className="px-1.5 py-0.5 rounded bg-[#F1F5F9] text-[#334155]">{row.status || 'proposed'}</span>
                    {row.sectionKey && <span className="text-[#64748B]">{row.sectionKey}</span>}
                  </div>
                  {row.id && (
                    <div className="flex gap-1.5">
                      <button type="button" className="btn-secondary text-[11px] py-0.5 px-2" onClick={() => decideClaim(row.id!, 'accepted')}>
                        接受
                      </button>
                      <button type="button" className="btn-secondary text-[11px] py-0.5 px-2 text-[#DC2626]" onClick={() => decideClaim(row.id!, 'rejected')}>
                        拒绝
                      </button>
                    </div>
                  )}
                </div>
                <div className="text-sm text-[#0F172A]">{row.claim || '（未提供断言文本）'}</div>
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
              <div key={idx} className="p-3 rounded-lg border-l-[3px] border-[#D97706] bg-[#FEF3C7]/40 space-y-1">
                <div className="text-sm font-medium text-[#0F172A]">{item.claim || item.summary || `冲突条目 #${idx + 1}`}</div>
                <div className="text-xs text-[#334155]">{item.explanation || '同时存在支持与矛盾证据，建议回到原文人工核查适用条件与样本差异。'}</div>
                <div className="text-[11px] font-mono-code text-[#92400E]">
                  支持 {item.supportCount ?? 0} · 矛盾 {item.contradictCount ?? 0}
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
                <th className="px-3 py-2">类型</th>
                <th className="px-3 py-2">状态</th>
                <th className="px-3 py-2">主张/算式</th>
                <th className="px-3 py-2">核验说明</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#E2E8F0]">
              {recompute.length === 0 ? (
                <tr>
                  <td colSpan={4} className="px-3 py-6 text-center text-[#64748B]">暂无重算结果。</td>
                </tr>
              ) : (
                recompute.map((it, idx) => {
                  const badge =
                    it.status === 'match'
                      ? 'bg-[#D1FAE5] text-[#059669]'
                      : it.status === 'mismatch'
                        ? 'bg-[#FEE2E2] text-[#DC2626]'
                        : 'bg-[#F1F5F9] text-[#475569]';
                  return (
                    <tr key={idx}>
                      <td className="px-3 py-2 font-mono-code">{it.kind || 'calc'}</td>
                      <td className="px-3 py-2">
                        <span className={`px-1.5 py-0.5 rounded font-mono-code ${badge}`}>{it.status || 'cannot_verify'}</span>
                      </td>
                      <td className="px-3 py-2 text-[#0F172A]">{it.claim || '—'}</td>
                      <td className="px-3 py-2 text-[#475569]">{it.detail || '—'}</td>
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

          <section className="card-raised p-4 space-y-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">可验证证据抽取表（{tables.length}）</h2>
            {tables.length === 0 ? (
              <div className="text-xs text-[#64748B]">尚未创建自定义列证据抽取表。</div>
            ) : (
              <ul className="divide-y divide-[#E2E8F0] text-sm">
                {tables.map((t) => (
                  <li key={t.id} className="py-2 flex justify-between">
                    <span className="font-medium text-[#0F172A]">{t.title || t.name || t.id}</span>
                    <span className="text-xs font-mono-code text-[#64748B]">{t.columns?.length ?? 0} 列</span>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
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
