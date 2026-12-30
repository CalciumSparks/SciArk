import { useEffect, useRef, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';
import { CampusControlPanel } from '../components/CampusControlPanel';

type TabId = 'search' | 'campus' | 'prisma';

interface SourceDef {
  id: string;
  name: string;
  enabled: boolean;
  campus: boolean;
}

interface SourceReport {
  source: string;
  status: 'ok' | 'empty' | 'error' | string;
  count: number;
  ms: number;
  message?: string;
  rateLimited?: boolean;
  suggestion?: string;
}

interface SearchRecord {
  title: string;
  authors?: string[];
  year?: number | null;
  venue?: string;
  doi?: string | null;
  abstract?: string;
  url?: string | null;
  source?: string;
}

interface PrismaPayload {
  svg?: string;
  counts?: {
    identified?: number | null;
    titleAbstractScreened?: number;
    titleAbstractExcluded?: number;
    fulltextAssessed?: number | null;
    fulltextExcluded?: number;
    included?: number | null;
  };
}

interface ScreeningDecisionRow {
  id: string;
  paperKey: string;
  title: string;
  stage: 'title_abstract' | 'fulltext' | string;
  decision: 'include' | 'maybe' | 'exclude' | string;
  reason?: string;
}

interface DiscoverReportRow {
  id?: string;
  query?: string;
  totalUnique?: number;
  createdAt?: string;
}

const DEFAULT_FAST_SOURCES = ['crossref', 'openalex', 'arxiv', 'europepmc', 'pubmed', 'doaj', 'semanticscholar'];

export function DiscoverStation({ project }: { project: ProjectSummary | null }) {
  const [tab, setTab] = useState<TabId>('search');
  const [sources, setSources] = useState<SourceDef[]>([]);
  const [selectedSources, setSelectedSources] = useState<string[]>(DEFAULT_FAST_SOURCES);
  const [limit, setLimit] = useState(15);
  const [query, setQuery] = useState('');
  const [records, setRecords] = useState<SearchRecord[]>([]);
  const [reports, setReports] = useState<SourceReport[]>([]);
  const [dedupeStats, setDedupeStats] = useState<{ before: number; unique: number; removed: number } | null>(null);
  const [importedKeys, setImportedKeys] = useState<Record<string, boolean>>({});
  const [savedReports, setSavedReports] = useState<DiscoverReportRow[]>([]);
  const [expandedAbs, setExpandedAbs] = useState<Record<string, boolean>>({});

  const [prisma, setPrisma] = useState<PrismaPayload | null>(null);
  const [decisions, setDecisions] = useState<ScreeningDecisionRow[]>([]);
  const [screenKey, setScreenKey] = useState('');
  const [screenStage, setScreenStage] = useState<'title_abstract' | 'fulltext'>('title_abstract');
  const [screenReason, setScreenReason] = useState('');
  const [prismaCsv, setPrismaCsv] = useState('');

  const [status, setStatus] = useState('');
  const [statusKind, setStatusKind] = useState<'info' | 'warn' | 'error'>('info');
  const [busy, setBusy] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);

  function notify(msg: string, kind: 'info' | 'warn' | 'error' = 'info') {
    setStatus(msg);
    setStatusKind(kind);
  }

  useShortcuts([
    { key: '1', alt: true, handler: () => setTab('search') },
    { key: '2', alt: true, handler: () => setTab('campus') },
    { key: '3', alt: true, handler: () => setTab('prisma') },
    {
      key: 'l',
      ctrl: true,
      handler: () => {
        setTab('search');
        window.setTimeout(() => searchRef.current?.focus(), 0);
      },
    },
    {
      key: '/',
      allowInInput: false,
      handler: () => {
        setTab('search');
        window.setTimeout(() => searchRef.current?.focus(), 0);
      },
    },
    {
      key: 'p',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) void loadPrisma(project.id);
      },
    },
  ]);

  useEffect(() => {
    void loadSources();
  }, []);

  useEffect(() => {
    setRecords([]);
    setReports([]);
    setDedupeStats(null);
    setImportedKeys({});
    setPrisma(null);
    setDecisions([]);
    setPrismaCsv('');
    if (project?.id) {
      void loadPrisma(project.id);
      void loadSavedReports(project.id);
    }
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id) {
        void loadPrisma(project.id);
        void loadSavedReports(project.id);
      }
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id]);

  async function loadSources() {
    try {
      const res = await invokeCore<{ sources?: SourceDef[] }>('literature.sources');
      const free = (res.sources ?? []).filter((s) => s.enabled && !s.campus);
      setSources(free);
    } catch {
      // Fallback chips
    }
  }

  async function loadSavedReports(projectId: string) {
    try {
      const res = await invokeCore<{ reports?: DiscoverReportRow[] }>('discover.reports.list', {
        projectId,
        limit: 10,
      });
      setSavedReports(res.reports ?? []);
    } catch {
      setSavedReports([]);
    }
  }

  function toggleSource(id: string) {
    setSelectedSources((prev) =>
      prev.includes(id)
        ? prev.length > 1
          ? prev.filter((x) => x !== id)
          : prev
        : [...prev, id],
    );
  }

  async function runSearch() {
    const q = query.trim();
    if (q.length < 2) {
      notify('检索式至少需要 2 个字符。', 'warn');
      return;
    }
    setBusy(true);
    setReports([]);
    setDedupeStats(null);
    notify(`正在并行检索 ${selectedSources.length} 个开放学术源…`);
    try {
      const res = await invokeCore<{
        results?: SearchRecord[];
        reports?: SourceReport[];
        totalBeforeDedupe?: number;
        duplicatesRemoved?: number;
        totalUnique?: number;
      }>('literature.search', {
        query: q,
        sources: selectedSources,
        limit,
      });
      const list = res.results ?? [];
      setRecords(list);
      setReports(res.reports ?? []);
      setDedupeStats({
        before: res.totalBeforeDedupe ?? list.length,
        unique: res.totalUnique ?? list.length,
        removed: res.duplicatesRemoved ?? 0,
      });
      const okCount = (res.reports ?? []).filter((r) => r.status === 'ok').length;
      const errCount = (res.reports ?? []).filter((r) => r.status === 'error').length;
      notify(
        `检索完成：返回 ${list.length} 条去重文献（成功来源 ${okCount}${errCount > 0 ? ` · 失败 ${errCount}` : ''}）。`,
        list.length === 0 && errCount > 0 ? 'warn' : 'info',
      );
    } catch (e) {
      notify(`检索失败：${String(e)}`, 'error');
    } finally {
      setBusy(false);
    }
  }

  function recKey(rec: SearchRecord): string {
    return (rec.doi || rec.title || '').toLowerCase();
  }

  async function importOne(rec: SearchRecord) {
    if (!project) return;
    try {
      const res = await invokeCore<{ imported?: number; duplicates?: number }>('papers.import', {
        projectId: project.id,
        records: [rec],
      });
      setImportedKeys((prev) => ({ ...prev, [recKey(rec)]: true }));
      notify(`已收入课题：新导入 ${res.imported ?? 0} 条，重复 ${res.duplicates ?? 0} 条。`);
    } catch (e) {
      notify(`导入失败：${String(e)}`, 'error');
    }
  }

  async function importAll() {
    if (!project || records.length === 0) return;
    try {
      const res = await invokeCore<{ imported?: number; duplicates?: number }>('papers.import', {
        projectId: project.id,
        records,
      });
      const next: Record<string, boolean> = {};
      for (const r of records) next[recKey(r)] = true;
      setImportedKeys((prev) => ({ ...prev, ...next }));
      notify(`批量收入完成：新导入 ${res.imported ?? 0} 条，重复 ${res.duplicates ?? 0} 条。`);
    } catch (e) {
      notify(`批量导入失败：${String(e)}`, 'error');
    }
  }

  async function sendToPrisma(rec: SearchRecord) {
    if (!project) return;
    const key = (rec.doi || rec.title).trim().slice(0, 200);
    if (!key) return;
    try {
      await invokeCore('screening.set', {
        projectId: project.id,
        paperKey: key,
        title: rec.title,
        authors: (rec.authors ?? []).slice(0, 5).join(', '),
        year: rec.year ? String(rec.year) : '',
        doi: rec.doi ?? '',
        source: rec.source ?? '',
        stage: 'title_abstract',
        decision: 'maybe',
      });
      notify(`已送入 PRISMA 待筛队列：${rec.title}`);
      await loadPrisma(project.id);
    } catch (e) {
      notify(`送入 PRISMA 失败：${String(e)}`, 'error');
    }
  }

  async function saveDiscoverReport() {
    if (!project || !query.trim() || records.length === 0) return;
    try {
      await invokeCore('discover.report.save', {
        projectId: project.id,
        kind: 'search',
        query: query.trim(),
        payload: {
          query: query.trim(),
          sources: selectedSources,
          results: records,
          reports,
          totalUnique: dedupeStats?.unique ?? records.length,
        },
      });
      notify('已保存本次检索报告到课题数据库。');
      await loadSavedReports(project.id);
    } catch (e) {
      notify(`保存检索报告失败：${String(e)}`, 'error');
    }
  }

  async function loadPrisma(projectId = project?.id ?? '') {
    if (!projectId) return;
    try {
      const [pRes, lRes] = await Promise.all([
        invokeCore<PrismaPayload>('screening.prisma', { projectId }),
        invokeCore<{ decisions?: ScreeningDecisionRow[] }>('screening.list', { projectId }),
      ]);
      setPrisma(pRes);
      setDecisions(lRes.decisions ?? []);
    } catch (e) {
      notify(`加载 PRISMA 失败：${String(e)}`, 'error');
    }
  }

  async function addScreening(
    decision: 'include' | 'maybe' | 'exclude',
    overrideKey?: string,
    overrideStage?: 'title_abstract' | 'fulltext',
  ) {
    const key = (overrideKey ?? screenKey).trim();
    const stage = overrideStage ?? screenStage;
    if (!project || !key) return;
    try {
      await invokeCore('screening.set', {
        projectId: project.id,
        paperKey: key,
        title: key,
        stage,
        decision,
        reason: screenReason.trim() || undefined,
      });
      if (!overrideKey) {
        setScreenKey('');
        setScreenReason('');
      }
      notify(`已保存筛选记录（${stage === 'fulltext' ? '全文复筛' : '题录初筛'} · ${decision}）。`);
      await loadPrisma(project.id);
    } catch (e) {
      notify(`保存筛选失败：${String(e)}`, 'error');
    }
  }

  async function importProjectPapersToPrisma() {
    if (!project) return;
    try {
      const res = await invokeCore<{ papers?: Array<{ title: string; doi?: string; authors?: string[]; year?: number; source?: string }> }>(
        'papers.list',
        { projectId: project.id, limit: 100 },
      );
      const existingKeys = new Set(decisions.map((d) => d.paperKey));
      let added = 0;
      for (const p of res.papers ?? []) {
        const key = (p.doi || p.title || '').trim().slice(0, 200);
        if (!key || existingKeys.has(key)) continue;
        await invokeCore('screening.set', {
          projectId: project.id,
          paperKey: key,
          title: p.title,
          authors: (p.authors ?? []).slice(0, 5).join(', '),
          year: p.year ? String(p.year) : '',
          doi: p.doi ?? '',
          source: p.source ?? '',
          stage: 'title_abstract',
          decision: 'maybe',
        });
        added += 1;
      }
      notify(`已将 ${added} 篇课题文献导入 PRISMA 初筛待定队列。`);
      await loadPrisma(project.id);
    } catch (e) {
      notify(`导入 PRISMA 失败：${String(e)}`, 'error');
    }
  }

  async function exportPrismaCsv() {
    if (!project) return;
    try {
      const res = await invokeCore<{ csv?: string; count?: number }>('screening.exportCsv', {
        projectId: project.id,
      });
      setPrismaCsv(res.csv ?? '');
      notify(`已生成 PRISMA 筛选 CSV（${res.count ?? 0} 条记录）。`);
    } catch (e) {
      notify(`导出 CSV 失败：${String(e)}`, 'error');
    }
  }

  const pCounts = {
    identified: prisma?.counts?.titleAbstractScreened ?? prisma?.counts?.identified ?? 0,
    maybe: decisions.filter((d) => d.decision === 'maybe').length,
    included: prisma?.counts?.included ?? 0,
    excluded: (prisma?.counts?.titleAbstractExcluded ?? 0) + (prisma?.counts?.fulltextExcluded ?? 0),
  };

  return (
    <div className="p-6 space-y-5 max-w-6xl mx-auto">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <div className="station-eyebrow">02 发现 · 聚合检索、校园登录与筛选</div>
          <h1 className="text-2xl font-bold text-[#0F172A] mt-1">文献发现与 PRISMA 筛选</h1>
        </div>
        <div className="tab-bar">
          {[
            { id: 'search' as const, label: '开放学术检索', key: 'Alt+1' },
            { id: 'campus' as const, label: '校园登录与抓取', key: 'Alt+2' },
            { id: 'prisma' as const, label: `PRISMA 筛选 (${decisions.length})`, key: 'Alt+3' },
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
      </div>

      {status && (
        <div
          className={`status-banner ${
            statusKind === 'error'
              ? 'status-banner-error'
              : statusKind === 'warn'
                ? 'status-banner-warn'
                : ''
          }`}
        >
          <span>{status}</span>
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
        </div>
      )}

      {tab === 'search' && (
        <div className="space-y-4">
          <section className="card-raised p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-sm font-semibold text-[#0F172A]">免费学术源并行聚合检索</h2>
                <p className="text-xs text-[#64748B]">
                  直连公开学术 API（零密钥/零登录），自动按 DOI 与规范化标题去重。默认跳过 Google 源以避免国内网络超时。
                </p>
              </div>
              <select
                className="input-field max-w-[110px] text-xs py-1"
                value={limit}
                onChange={(e) => setLimit(Number(e.target.value))}
              >
                <option value={10}>返回 10 条</option>
                <option value={15}>返回 15 条</option>
                <option value={25}>返回 25 条</option>
                <option value={40}>返回 40 条</option>
              </select>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {(sources.length > 0
                ? sources
                : DEFAULT_FAST_SOURCES.map((id) => ({ id, name: id, enabled: true, campus: false }))
              ).map((s) => {
                const active = selectedSources.includes(s.id);
                return (
                  <button
                    key={s.id}
                    type="button"
                    onClick={() => toggleSource(s.id)}
                    className={`px-2.5 py-1 rounded-full text-xs font-medium border transition-colors cursor-pointer ${
                      active
                        ? 'bg-[#CCFBF1] border-[#0D9488] text-[#0F766E]'
                        : 'bg-[#F8FAFC] border-[#CBD5E1] text-[#64748B] hover:border-[#94A3B8]'
                    }`}
                  >
                    {active ? '✓ ' : ''}
                    {s.name}
                  </button>
                );
              })}
            </div>

            <div className="flex gap-2">
              <input
                ref={searchRef}
                className="input-field"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="输入中英文检索词，如 microplastic deposition / 大气微塑料… (Ctrl+L 聚焦)"
                onKeyDown={(e) => e.key === 'Enter' && void runSearch()}
              />
              <button type="button" className="btn-primary shrink-0" disabled={busy} onClick={() => void runSearch()}>
                {busy ? '检索中…' : '检索'}
              </button>
            </div>

            {reports.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5 pt-1 text-[11px]">
                {dedupeStats && (
                  <span className="badge badge-indigo mr-1">
                    原始 {dedupeStats.before} → 唯一 {dedupeStats.unique}（去重 {dedupeStats.removed}）
                  </span>
                )}
                {reports.map((rep) => (
                  <span
                    key={rep.source}
                    title={rep.message || rep.suggestion || ''}
                    className={`badge font-mono-code ${
                      rep.status === 'ok'
                        ? 'badge-green'
                        : rep.status === 'empty'
                          ? 'badge-slate'
                          : 'badge-amber'
                    }`}
                  >
                    {rep.source}: {rep.status === 'error' ? (rep.rateLimited ? '限流' : '失败') : rep.count} · {rep.ms}ms
                  </span>
                ))}
              </div>
            )}
          </section>

          <section className="card-raised p-5 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-semibold text-[#0F172A]">检索结果（{records.length}）</h2>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  className="btn-secondary text-xs py-1"
                  disabled={!project || records.length === 0}
                  onClick={() => void saveDiscoverReport()}
                >
                  保存检索报告
                </button>
                <button
                  type="button"
                  className="btn-primary text-xs py-1"
                  disabled={!project || records.length === 0}
                  onClick={() => void importAll()}
                >
                  全部收入课题
                </button>
              </div>
            </div>

            {records.length === 0 ? (
              <div className="py-10 text-center space-y-1.5">
                <div className="text-sm font-semibold text-[#334155]">输入关键词开始聚合检索</div>
                <p className="text-xs text-[#64748B]">
                  支持 Crossref、OpenAlex、arXiv、Europe PMC、PubMed、DOAJ、Semantic Scholar 等免费开放源。
                </p>
              </div>
            ) : (
              <div className="space-y-2.5">
                {records.map((rec, i) => {
                  const key = recKey(rec);
                  const isImported = Boolean(importedKeys[key]);
                  const showAbs = Boolean(expandedAbs[key]);
                  return (
                    <article key={`${key}-${i}`} className="card-interactive p-4 space-y-2">
                      <div className="flex items-start justify-between gap-3">
                        <div className="min-w-0 space-y-1">
                          <div className="flex flex-wrap items-center gap-1.5">
                            {rec.source && <span className="badge badge-indigo font-mono-code">{rec.source}</span>}
                            {rec.year && <span className="badge badge-slate font-mono-code">{rec.year}</span>}
                            {rec.venue && <span className="text-[11px] text-[#64748B] truncate max-w-md">{rec.venue}</span>}
                          </div>
                          <div className="text-sm font-semibold text-[#0F172A] leading-snug">{rec.title}</div>
                          <div className="text-xs text-[#475569]">
                            {(rec.authors ?? []).slice(0, 5).join(', ') || '作者未知'}
                            {rec.doi && (
                              <span className="ml-2 font-mono-code text-[11px] text-[#0F766E]">DOI: {rec.doi}</span>
                            )}
                          </div>
                        </div>
                        <div className="flex flex-col sm:flex-row gap-1.5 shrink-0">
                          <button
                            type="button"
                            className="btn-secondary text-xs py-1 px-2.5"
                            disabled={!project}
                            onClick={() => void sendToPrisma(rec)}
                          >
                            送入筛选
                          </button>
                          <button
                            type="button"
                            className={isImported ? 'btn-secondary text-xs py-1 px-2.5 text-[#059669]' : 'btn-primary text-xs py-1 px-2.5'}
                            disabled={!project}
                            onClick={() => void importOne(rec)}
                          >
                            {isImported ? '已收入' : '收入课题'}
                          </button>
                        </div>
                      </div>
                      {rec.abstract && (
                        <div className="text-xs text-[#475569] leading-relaxed">
                          <p className={showAbs ? '' : 'line-clamp-2'}>{rec.abstract}</p>
                          {rec.abstract.length > 160 && (
                            <button
                              type="button"
                              className="text-[#0F766E] font-medium mt-0.5 cursor-pointer hover:underline"
                              onClick={() => setExpandedAbs((prev) => ({ ...prev, [key]: !showAbs }))}
                            >
                              {showAbs ? '收起摘要' : '展开摘要'}
                            </button>
                          )}
                        </div>
                      )}
                    </article>
                  );
                })}
              </div>
            )}
          </section>

          {savedReports.length > 0 && (
            <section className="card-raised p-4 space-y-2 text-xs">
              <h3 className="font-semibold text-[#0F172A]">已保存检索报告（{savedReports.length}）</h3>
              <ul className="divide-y divide-[#E2E8F0]">
                {savedReports.map((r, i) => (
                  <li key={r.id ?? i} className="py-1.5 flex items-center justify-between gap-2">
                    <span className="font-medium text-[#0F172A]">{r.query || '未命名检索'}</span>
                    <span className="font-mono-code text-[#64748B]">
                      {r.totalUnique ?? 0} 条 · {r.createdAt ?? ''}
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          )}
        </div>
      )}

      {tab === 'campus' && (
        <CampusControlPanel
          projectId={project?.id ?? ''}
          onPapersImported={() => {
            window.dispatchEvent(new CustomEvent('sciark:refresh'));
          }}
        />
      )}

      {tab === 'prisma' && (
        <section className="card-raised p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">PRISMA 两轮筛选漏斗（可视化渲染）</h2>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                className="btn-secondary text-xs py-1"
                disabled={!project}
                onClick={() => void importProjectPapersToPrisma()}
              >
                导入课题文献待筛
              </button>
              <button
                type="button"
                className="btn-secondary text-xs py-1"
                disabled={!project}
                onClick={() => void exportPrismaCsv()}
              >
                导出 CSV
              </button>
              <button
                type="button"
                className="btn-secondary text-xs py-1"
                title="刷新 PRISMA (Ctrl+Shift+P)"
                onClick={() => void loadPrisma()}
                disabled={!project}
              >
                刷新 PRISMA
              </button>
            </div>
          </div>

          <div className="flex flex-wrap gap-2 items-center">
            <select
              className="input-field max-w-[140px] text-xs"
              value={screenStage}
              onChange={(e) => setScreenStage(e.target.value as 'title_abstract' | 'fulltext')}
            >
              <option value="title_abstract">题录初筛</option>
              <option value="fulltext">全文复筛</option>
            </select>
            <input
              className="input-field max-w-xs text-xs"
              value={screenKey}
              onChange={(e) => setScreenKey(e.target.value)}
              placeholder="文献键（DOI 或标题）"
            />
            <input
              className="input-field max-w-[200px] text-xs"
              value={screenReason}
              onChange={(e) => setScreenReason(e.target.value)}
              placeholder="排除/备注理由（可选）"
            />
            <button type="button" className="btn-primary text-xs py-1" disabled={!project} onClick={() => void addScreening('include')}>纳入</button>
            <button type="button" className="btn-secondary text-xs py-1" disabled={!project} onClick={() => void addScreening('maybe')}>待定</button>
            <button type="button" className="btn-danger text-xs py-1" disabled={!project} onClick={() => void addScreening('exclude')}>排除</button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
            {[
              { label: '题录初筛 (Identified)', val: pCounts.identified, color: '#0F172A' },
              { label: '待定 (Maybe)', val: pCounts.maybe, color: '#D97706' },
              { label: '全文纳入 (Included)', val: pCounts.included, color: '#059669' },
              { label: '排除 (Excluded)', val: pCounts.excluded, color: '#DC2626' },
            ].map((tile) => (
              <div key={tile.label} className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] text-center">
                <div className="text-xl font-bold" style={{ color: tile.color }}>{tile.val}</div>
                <div className="text-[11px] text-[#64748B]">{tile.label}</div>
              </div>
            ))}
          </div>

          {decisions.length > 0 && (
            <ul className="divide-y divide-[#E2E8F0] text-xs max-h-64 overflow-y-auto border border-[#E2E8F0] rounded-xl px-3 bg-[#F8FAFC]">
              {decisions.map((d) => (
                <li key={d.id} className="py-2 flex flex-wrap items-center justify-between gap-2">
                  <div className="min-w-0">
                    <span className="badge badge-slate mr-2">
                      {d.stage === 'fulltext' ? '全文' : '初筛'}
                    </span>
                    <span className="font-medium text-[#0F172A]">{d.title || d.paperKey}</span>
                    <span className="ml-2 font-mono-code text-[#64748B]">{d.decision}</span>
                    {d.reason && <span className="ml-2 text-[#64748B]">（{d.reason}）</span>}
                  </div>
                  {d.stage === 'title_abstract' && d.decision !== 'exclude' && (
                    <div className="flex gap-1.5 shrink-0">
                      <button
                        type="button"
                        className="btn-secondary text-[11px] py-0.5 px-2 text-[#059669]"
                        onClick={() => void addScreening('include', d.paperKey, 'fulltext')}
                      >
                        全文纳入
                      </button>
                      <button
                        type="button"
                        className="btn-danger text-[11px] py-0.5 px-2"
                        onClick={() => void addScreening('exclude', d.paperKey, 'fulltext')}
                      >
                        全文排除
                      </button>
                    </div>
                  )}
                </li>
              ))}
            </ul>
          )}

          {prismaCsv && (
            <pre className="p-3 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code overflow-x-auto max-h-44 whitespace-pre-wrap">
              {prismaCsv}
            </pre>
          )}

          {prisma?.svg && (
            <div className="border border-[#E2E8F0] rounded-xl p-3 bg-white flex justify-center">
              <img
                alt="PRISMA 流程图"
                className="max-w-full h-auto"
                src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(prisma.svg)}`}
              />
            </div>
          )}
        </section>
      )}
    </div>
  );
}
