import { useEffect, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';

interface PaperRow {
  id: string;
  title: string;
  authors?: string[];
  year?: number | null;
  venue?: string;
}

interface SearchHit {
  passageId: string;
  text: string;
  score?: number;
  title?: string;
}

interface EvidenceCard {
  id: string;
  quote: string;
  status?: string;
  paperTitle?: string;
}

export function ReadingStation({ project }: { project: ProjectSummary | null }) {
  const [papers, setPapers] = useState<PaperRow[]>([]);
  const [evidence, setEvidence] = useState<EvidenceCard[]>([]);
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [status, setStatus] = useState('');

  useEffect(() => {
    if (project?.id) void refresh(project.id);
  }, [project?.id]);

  async function refresh(projectId: string) {
    try {
      const [pRes, eRes] = await Promise.all([
        invokeCore<{ papers?: PaperRow[] }>('papers.list', { projectId, limit: 50 }),
        invokeCore<{ cards?: EvidenceCard[] }>('evidence.list', { projectId }).catch(() => ({ cards: [] })),
      ]);
      setPapers(pRes.papers ?? []);
      setEvidence(eRes.cards ?? []);
    } catch (e) {
      setStatus(`加载研读数据失败：${String(e)}`);
    }
  }

  async function searchPassages() {
    if (!project || !query.trim()) return;
    try {
      const res = await invokeCore<{ hits?: SearchHit[] }>('search.query', {
        projectId: project.id,
        query: query.trim(),
        limit: 12,
      });
      setHits(res.hits ?? []);
      setStatus(`检索到 ${res.hits?.length ?? 0} 个原文段落。`);
    } catch (e) {
      setStatus(`段落检索失败：${String(e)}`);
    }
  }

  async function revalidateAll() {
    if (!project) return;
    try {
      const res = await invokeCore<{ checked?: number; stale?: number }>('evidence.revalidateAll', {
        projectId: project.id,
      });
      setStatus(`批量重验完成：检查 ${res.checked ?? 0} 条，过期 ${res.stale ?? 0} 条。`);
      await refresh(project.id);
    } catch (e) {
      setStatus(`重验失败：${String(e)}`);
    }
  }

  return (
    <div className="p-6 space-y-6 max-w-5xl">
      <div>
        <div className="text-[11px] font-semibold tracking-wider text-[#D97706]">03 研读 · 原文段落与证据卡</div>
        <h1 className="text-2xl font-bold text-[#0F172A] mt-1">文献库与证据溯源</h1>
      </div>

      {status && <div className="px-3 py-2 rounded-lg bg-[#CCFBF1] text-[#0F766E] text-xs">{status}</div>}

      <section className="card-raised p-5 space-y-3">
        <h2 className="text-sm font-semibold text-[#0F172A]">BM25 + 向量混合段落检索</h2>
        <div className="flex gap-2">
          <input
            className="input-field"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="输入关键词检索本地段落…"
            onKeyDown={(e) => e.key === 'Enter' && searchPassages()}
          />
          <button type="button" className="btn-primary shrink-0" disabled={!project} onClick={searchPassages}>
            检索段落
          </button>
        </div>
        <div className="space-y-2">
          {hits.map((h) => (
            <div key={h.passageId} className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-sm">
              <div className="text-xs text-[#64748B] mb-1 font-mono-code">
                {h.title || h.passageId} {typeof h.score === 'number' ? `· score ${h.score.toFixed(3)}` : ''}
              </div>
              <div className="text-[#0F172A] leading-relaxed">{h.text}</div>
            </div>
          ))}
        </div>
      </section>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <section className="card-raised p-5 space-y-3">
          <div className="flex justify-between items-center">
            <h2 className="text-sm font-semibold text-[#0F172A]">已收录文献（{papers.length}）</h2>
            {project && (
              <button type="button" className="btn-secondary text-xs py-1" onClick={() => refresh(project.id)}>
                刷新
              </button>
            )}
          </div>
          <ul className="divide-y divide-[#E2E8F0] max-h-80 overflow-y-auto">
            {papers.map((p) => (
              <li key={p.id} className="py-2">
                <div className="text-sm font-medium text-[#0F172A]">{p.title}</div>
                <div className="text-xs text-[#64748B]">
                  {(p.authors ?? []).slice(0, 3).join(', ')} {p.year ? `· ${p.year}` : ''}
                </div>
              </li>
            ))}
            {papers.length === 0 && <li className="py-4 text-center text-xs text-[#64748B]">暂无文献</li>}
          </ul>
        </section>

        <section className="card-raised p-5 space-y-3">
          <div className="flex justify-between items-center">
            <h2 className="text-sm font-semibold text-[#0F172A]">证据卡（{evidence.length}）</h2>
            <button type="button" className="btn-secondary text-xs py-1" disabled={!project} onClick={revalidateAll}>
              批量重验
            </button>
          </div>
          <div className="space-y-2 max-h-80 overflow-y-auto">
            {evidence.map((c) => (
              <div key={c.id} className="p-3 rounded-lg border-l-[3px] border-[#D97706] bg-[#FEF3C7]/40 text-sm">
                <div className="flex justify-between text-[11px] text-[#92400E] mb-1">
                  <span>{c.paperTitle || '来源文献'}</span>
                  <span className="font-mono-code">{c.status || 'active'}</span>
                </div>
                <div className="text-[#0F172A]">{c.quote}</div>
              </div>
            ))}
            {evidence.length === 0 && <div className="py-4 text-center text-xs text-[#64748B]">暂无证据卡</div>}
          </div>
        </section>
      </div>
    </div>
  );
}
