import { useRef, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';
import { CampusControlPanel } from '../components/CampusControlPanel';

interface PrismaPayload {
  identified?: number;
  maybe?: number;
  included?: number;
  excluded?: number;
  svg?: string;
  counts?: { identified?: number; maybe?: number; included?: number; excluded?: number };
}

interface SearchRecord {
  title: string;
  authors?: string[];
  year?: number;
  venue?: string;
  doi?: string;
  source?: string;
}

export function DiscoverStation({ project }: { project: ProjectSummary | null }) {
  const [query, setQuery] = useState('');
  const [records, setRecords] = useState<SearchRecord[]>([]);
  const [prisma, setPrisma] = useState<PrismaPayload | null>(null);
  const [screenKey, setScreenKey] = useState('');
  const [status, setStatus] = useState('');
  const [busy, setBusy] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);

  useShortcuts([
    { key: 'l', ctrl: true, handler: () => searchRef.current?.focus() },
    { key: '/', allowInInput: false, handler: () => searchRef.current?.focus() },
    {
      key: 'p',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) void loadPrisma();
      },
    },
  ]);

  async function runSearch() {
    if (!query.trim()) return;
    setBusy(true);
    setStatus('正在聚合检索开放学术源…');
    try {
      const res = await invokeCore<{ records?: SearchRecord[]; totalUnique?: number }>('literature.search', {
        query: query.trim(),
        limit: 12,
      });
      setRecords(res.records ?? []);
      setStatus(`检索完成：去重后返回 ${res.totalUnique ?? (res.records?.length ?? 0)} 条。`);
    } catch (e) {
      setStatus(`检索失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  }

  async function importOne(rec: SearchRecord) {
    if (!project) return;
    try {
      const res = await invokeCore<{ imported?: number; duplicates?: number }>('papers.import', {
        projectId: project.id,
        records: [rec],
      });
      setStatus(`已收入课题：新导入 ${res.imported ?? 0} 条，重复 ${res.duplicates ?? 0} 条。`);
    } catch (e) {
      setStatus(`导入失败：${String(e)}`);
    }
  }

  async function loadPrisma() {
    if (!project) return;
    try {
      setPrisma(await invokeCore<PrismaPayload>('screening.prisma', { projectId: project.id }));
    } catch (e) {
      setStatus(`加载 PRISMA 失败：${String(e)}`);
    }
  }

  async function addScreening(decision: 'include' | 'maybe' | 'exclude') {
    if (!project || !screenKey.trim()) return;
    try {
      await invokeCore('screening.set', {
        projectId: project.id,
        paperKey: screenKey.trim(),
        title: screenKey.trim(),
        stage: 'title_abstract',
        decision,
      });
      setScreenKey('');
      await loadPrisma();
    } catch (e) {
      setStatus(`保存筛选失败：${String(e)}`);
    }
  }

  const pCounts = {
    identified: prisma?.counts?.identified ?? prisma?.identified ?? 0,
    maybe: prisma?.counts?.maybe ?? prisma?.maybe ?? 0,
    included: prisma?.counts?.included ?? prisma?.included ?? 0,
    excluded: prisma?.counts?.excluded ?? prisma?.excluded ?? 0,
  };

  return (
    <div className="p-6 space-y-6 max-w-6xl mx-auto">
      <div>
        <div className="text-[11px] font-semibold tracking-wider text-[#D97706]">02 发现 · 检索、校园隔离窗与筛选</div>
        <h1 className="text-2xl font-bold text-[#0F172A] mt-1">文献发现与 PRISMA 筛选</h1>
      </div>

      {status && (
        <div className="px-3 py-2 rounded-lg bg-[#CCFBF1] text-[#0F766E] text-xs">{status}</div>
      )}

      <CampusControlPanel projectId={project?.id ?? ''} />

      <section className="card-raised p-5 space-y-3">
        <h2 className="text-sm font-semibold text-[#0F172A]">免费学术源聚合检索</h2>
        <div className="flex gap-2">
          <input
            ref={searchRef}
            className="input-field"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="输入中英文检索式（Crossref / OpenAlex / arXiv / PubMed…） · Ctrl+L 或 / 聚焦"
            onKeyDown={(e) => e.key === 'Enter' && runSearch()}
          />
          <button type="button" className="btn-primary shrink-0" disabled={busy} onClick={runSearch}>
            {busy ? '检索中…' : '检索'}
          </button>
        </div>
        <ul className="divide-y divide-[#E2E8F0]">
          {records.map((rec, i) => (
            <li key={`${rec.doi ?? rec.title}-${i}`} className="py-2.5 flex items-start justify-between gap-3">
              <div className="min-w-0">
                <div className="text-sm font-medium text-[#0F172A]">{rec.title}</div>
                <div className="text-xs text-[#64748B]">
                  {(rec.authors ?? []).slice(0, 3).join(', ')} {rec.year ? `· ${rec.year}` : ''} {rec.venue ? `· ${rec.venue}` : ''}
                </div>
              </div>
              <button
                type="button"
                className="btn-secondary text-xs py-1 shrink-0"
                disabled={!project}
                onClick={() => importOne(rec)}
              >
                收入课题
              </button>
            </li>
          ))}
        </ul>
      </section>

      <section className="card-raised p-5 space-y-4">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold text-[#0F172A]">PRISMA 两轮筛选漏斗（可视化渲染）</h2>
          <button type="button" className="btn-secondary text-xs py-1" title="刷新 PRISMA (Ctrl+Shift+P)" onClick={loadPrisma} disabled={!project}>
            刷新 PRISMA
          </button>
        </div>

        <div className="flex flex-wrap gap-2">
          <input
            className="input-field max-w-sm text-xs"
            value={screenKey}
            onChange={(e) => setScreenKey(e.target.value)}
            placeholder="文献键（DOI 或标题）"
          />
          <button type="button" className="btn-primary text-xs py-1" onClick={() => addScreening('include')}>纳入</button>
          <button type="button" className="btn-secondary text-xs py-1" onClick={() => addScreening('maybe')}>待定</button>
          <button type="button" className="btn-secondary text-xs py-1 text-[#DC2626]" onClick={() => addScreening('exclude')}>排除</button>
        </div>

        <div className="grid grid-cols-4 gap-3">
          {[
            { label: '识别 (Identified)', val: pCounts.identified, color: '#0F172A' },
            { label: '待定 (Maybe)', val: pCounts.maybe, color: '#D97706' },
            { label: '纳入 (Included)', val: pCounts.included, color: '#059669' },
            { label: '排除 (Excluded)', val: pCounts.excluded, color: '#DC2626' },
          ].map((tile) => (
            <div key={tile.label} className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-center">
              <div className="text-xl font-bold" style={{ color: tile.color }}>{tile.val}</div>
              <div className="text-[11px] text-[#64748B]">{tile.label}</div>
            </div>
          ))}
        </div>

        {/* Safe SVG preview rendered as an isolated data-URI image (zero script execution) */}
        {prisma?.svg && (
          <div className="border border-[#E2E8F0] rounded-lg p-3 bg-white flex justify-center">
            <img
              alt="PRISMA 流程图"
              className="max-w-full h-auto"
              src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(prisma.svg)}`}
            />
          </div>
        )}
      </section>
    </div>
  );
}
