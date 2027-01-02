import { useEffect, useRef, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { importMultipleBrowserFiles } from '../lib/fileImport';
import { useShortcuts } from '../lib/shortcuts';
import type { WorkspaceTarget } from '../lib/workbench';
import { CampusControlPanel } from '../components/CampusControlPanel';

type ModeId = 'search' | 'campus' | 'prisma';

interface SourceDef {
  id: string;
  name: string;
  enabled: boolean;
  campus: boolean;
}

interface SourceReport {
  source: string;
  status: string;
  count: number;
  ms: number;
  message?: string;
  rateLimited?: boolean;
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
  authors?: string;
  year?: string;
  doi?: string;
  stage: 'title_abstract' | 'fulltext' | string;
  decision: 'include' | 'maybe' | 'exclude' | string;
  reason?: string;
}

const DEFAULT_FAST_SOURCES = ['crossref', 'openalex', 'arxiv', 'europepmc', 'pubmed', 'doaj', 'semanticscholar'];
const EXCLUDE_REASONS = ['研究对象不符', '方法/设计不符', '非实证/综述', '数据不完整', '重复文献', '语言/全文不可得'];

export function DiscoverStation({
  project,
  devMode,
  target,
  onNavigateTarget,
}: {
  project: ProjectSummary | null;
  devMode: boolean;
  target: Extract<WorkspaceTarget, { station: 'discover' }> | null;
  onNavigateTarget: (next: WorkspaceTarget) => void;
}) {
  const [mode, setMode] = useState<ModeId>('search');
  const [sources, setSources] = useState<SourceDef[]>([]);
  const [selectedSources, setSelectedSources] = useState<string[]>(DEFAULT_FAST_SOURCES);
  const [limit, setLimit] = useState(15);
  const [query, setQuery] = useState('');
  const [records, setRecords] = useState<SearchRecord[]>([]);
  const [reports, setReports] = useState<SourceReport[]>([]);
  const [dedupeStats, setDedupeStats] = useState<{ before: number; unique: number; removed: number } | null>(null);
  const [importedKeys, setImportedKeys] = useState<Record<string, boolean>>({});
  const [expandedAbs, setExpandedAbs] = useState<Record<string, boolean>>({});

  // PRISMA triage state
  const [prisma, setPrisma] = useState<PrismaPayload | null>(null);
  const [decisions, setDecisions] = useState<ScreeningDecisionRow[]>([]);
  const [triageFilter, setTriageFilter] = useState<'maybe' | 'all' | 'include' | 'exclude'>('maybe');
  const [activeTriageIdx, setActiveTriageIdx] = useState(0);
  const [reasonDraft, setReasonDraft] = useState('');
  const [showFunnelModal, setShowFunnelModal] = useState(false);
  const [prismaCsv, setPrismaCsv] = useState('');

  const [dragOver, setDragOver] = useState(false);
  const [status, setStatus] = useState('');
  const [statusKind, setStatusKind] = useState<'info' | 'warn' | 'error'>('info');
  const [busy, setBusy] = useState(false);

  const searchRef = useRef<HTMLInputElement>(null);
  const fileInputRef = useRef<HTMLInputElement>(null);

  function notify(msg: string, kind: 'info' | 'warn' | 'error' = 'info') {
    setStatus(msg);
    setStatusKind(kind);
  }

  const visibleTriage = decisions.filter((d) =>
    triageFilter === 'all' ? true : d.decision === triageFilter,
  );
  const currentTriage = visibleTriage[Math.min(activeTriageIdx, Math.max(0, visibleTriage.length - 1))] ?? null;

  useShortcuts([
    {
      key: 'l',
      ctrl: true,
      handler: () => {
        setMode('search');
        window.setTimeout(() => searchRef.current?.focus(), 0);
      },
    },
    {
      key: '/',
      allowInInput: false,
      handler: () => {
        setMode('search');
        window.setTimeout(() => searchRef.current?.focus(), 0);
      },
    },
    {
      key: 'i',
      allowInInput: false,
      when: () => mode === 'prisma' && Boolean(currentTriage),
      handler: () => currentTriage && void decideTriage(currentTriage, 'include'),
    },
    {
      key: 'm',
      allowInInput: false,
      when: () => mode === 'prisma' && Boolean(currentTriage),
      handler: () => currentTriage && void decideTriage(currentTriage, 'maybe'),
    },
    {
      key: 'e',
      allowInInput: false,
      when: () => mode === 'prisma' && Boolean(currentTriage),
      handler: () => currentTriage && void decideTriage(currentTriage, 'exclude'),
    },
    {
      key: 'ArrowDown',
      allowInInput: false,
      when: () => mode === 'prisma' && visibleTriage.length > 0,
      handler: () => setActiveTriageIdx((i) => Math.min(visibleTriage.length - 1, i + 1)),
    },
    {
      key: 'ArrowUp',
      allowInInput: false,
      when: () => mode === 'prisma' && visibleTriage.length > 0,
      handler: () => setActiveTriageIdx((i) => Math.max(0, i - 1)),
    },
  ]);

  useEffect(() => {
    void invokeCore<{ sources?: SourceDef[] }>('literature.sources')
      .then((res) => setSources((res.sources ?? []).filter((s) => s.enabled && !s.campus)))
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (target?.mode) setMode(target.mode);
    if (target?.query) setQuery(target.query);
  }, [target]);

  useEffect(() => {
    setRecords([]);
    setReports([]);
    setDedupeStats(null);
    setImportedKeys({});
    setPrisma(null);
    setDecisions([]);
    setActiveTriageIdx(0);
    if (project?.id) void loadPrisma(project.id);
  }, [project?.id]);

  async function loadPrisma(projectId = project?.id ?? '') {
    if (!projectId) return;
    try {
      const [pRes, lRes] = await Promise.all([
        invokeCore<PrismaPayload>('screening.prisma', { projectId }),
        invokeCore<{ decisions?: ScreeningDecisionRow[] }>('screening.list', { projectId }),
      ]);
      setPrisma(pRes);
      setDecisions(lRes.decisions ?? []);
    } catch {
      // ignore
    }
  }

  async function handleFiles(files: FileList | File[]) {
    if (!project) {
      notify('请先选择或创建课题。', 'warn');
      return;
    }
    const outcomes = await importMultipleBrowserFiles(project.id, files);
    const okCount = outcomes.filter((o) => o.ok).length;
    const summary = outcomes.map((o) => o.message).join(' · ');
    notify(summary, okCount === outcomes.length ? 'info' : okCount > 0 ? 'warn' : 'error');
  }

  async function runSearch() {
    const q = query.trim();
    if (q.length < 2) {
      notify('检索词至少需要 2 个字符。', 'warn');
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
      }>('literature.search', { query: q, sources: selectedSources, limit });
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
        `检索完成：${list.length} 条去重结果（成功源 ${okCount}${errCount > 0 ? ` · 失败 ${errCount}` : ''}）。`,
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
      await invokeCore('papers.import', { projectId: project.id, records: [rec] });
      await invokeCore('index.sync', { projectId: project.id }).catch(() => {});
      setImportedKeys((prev) => ({ ...prev, [recKey(rec)]: true }));
      notify(`已收入课题：${rec.title}`);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      notify(`收入失败：${String(e)}`, 'error');
    }
  }

  async function importAll() {
    if (!project || records.length === 0) return;
    try {
      const res = await invokeCore<{ imported?: number; duplicates?: number }>('papers.import', {
        projectId: project.id,
        records,
      });
      await invokeCore('index.sync', { projectId: project.id }).catch(() => {});
      const next: Record<string, boolean> = {};
      for (const r of records) next[recKey(r)] = true;
      setImportedKeys((prev) => ({ ...prev, ...next }));
      notify(`批量收入完成：新增 ${res.imported ?? 0} 条，重复 ${res.duplicates ?? 0} 条。`);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      notify(`批量收入失败：${String(e)}`, 'error');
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
      notify(`送入筛选失败：${String(e)}`, 'error');
    }
  }

  async function importProjectPapersToPrisma() {
    if (!project) return;
    try {
      const res = await invokeCore<{
        papers?: Array<{ title: string; doi?: string; authors?: string[]; year?: number; source?: string }>;
      }>('papers.list', { projectId: project.id, limit: 100 });
      const existing = new Set(decisions.map((d) => d.paperKey));
      let added = 0;
      for (const p of res.papers ?? []) {
        const key = (p.doi || p.title || '').trim().slice(0, 200);
        if (!key || existing.has(key)) continue;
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
      notify(`已将 ${added} 篇课题文献导入待筛队列。`);
      await loadPrisma(project.id);
    } catch (e) {
      notify(`导入失败：${String(e)}`, 'error');
    }
  }

  async function decideTriage(
    row: ScreeningDecisionRow,
    decision: 'include' | 'maybe' | 'exclude',
    reason?: string,
  ) {
    if (!project) return;
    try {
      await invokeCore('screening.set', {
        projectId: project.id,
        paperKey: row.paperKey,
        title: row.title || row.paperKey,
        stage: row.stage === 'fulltext' ? 'fulltext' : 'title_abstract',
        decision,
        reason: (reason ?? reasonDraft).trim() || undefined,
      });
      setReasonDraft('');
      notify(`已标记为「${decision === 'include' ? '纳入' : decision === 'exclude' ? '排除' : '待定'}」`);
      await loadPrisma(project.id);
      setActiveTriageIdx((i) => Math.max(0, i));
    } catch (e) {
      notify(`保存失败：${String(e)}`, 'error');
    }
  }

  async function openFunnelAndCsv() {
    if (!project) return;
    setShowFunnelModal(true);
    try {
      const res = await invokeCore<{ csv?: string }>('screening.exportCsv', { projectId: project.id });
      setPrismaCsv(res.csv ?? '');
    } catch {
      setPrismaCsv('');
    }
  }

  const pCounts = {
    identified: prisma?.counts?.titleAbstractScreened ?? prisma?.counts?.identified ?? 0,
    maybe: decisions.filter((d) => d.decision === 'maybe').length,
    included: prisma?.counts?.included ?? 0,
    excluded: (prisma?.counts?.titleAbstractExcluded ?? 0) + (prisma?.counts?.fulltextExcluded ?? 0),
  };

  return (
    <div
      className={`p-5 space-y-4 max-w-6xl mx-auto w-full ${dragOver ? 'dropzone-overlay rounded-xl' : ''}`}
      onDragOver={(e) => {
        e.preventDefault();
        setDragOver(true);
      }}
      onDragLeave={() => setDragOver(false)}
      onDrop={(e) => {
        e.preventDefault();
        setDragOver(false);
        if (e.dataTransfer.files?.length) void handleFiles(e.dataTransfer.files);
      }}
    >
      <input
        ref={fileInputRef}
        type="file"
        multiple
        accept=".pdf,.docx,.ris,.bib,.bibtex,.md,.txt,.json"
        className="hidden"
        onChange={(e) => {
          if (e.target.files?.length) void handleFiles(e.target.files);
          e.target.value = '';
        }}
      />

      {/* Unified header + intake mode switcher */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="station-eyebrow">02 发现 · 多渠道采集与极速分诊</div>
          <h1 className="text-xl font-bold text-[#0F172A] mt-0.5">文献发现与筛选漏斗</h1>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div className="tab-bar">
            {([
              ['search', '开放学术检索'],
              ['campus', '高校校园网'],
              ['prisma', `PRISMA 分诊 (${pCounts.maybe})`],
            ] as Array<[ModeId, string]>).map(([id, label]) => (
              <button
                key={id}
                type="button"
                onClick={() => setMode(id)}
                className={`tab-pill ${mode === id ? 'tab-pill-active' : ''}`}
              >
                {label}
              </button>
            ))}
          </div>
          <button
            type="button"
            className="btn-secondary text-xs py-1.5"
            disabled={!project}
            onClick={() => fileInputRef.current?.click()}
          >
            导入本地文件
          </button>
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
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>
            ×
          </button>
        </div>
      )}

      {mode === 'search' && (
        <div className="space-y-4">
          <section className="card-raised p-4 space-y-3">
            <div className="flex gap-2">
              <input
                ref={searchRef}
                className="input-field"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="输入中英文检索词，支持拖拽 PDF / RIS / BibTeX / Zotero JSON 到此页… (Ctrl+L)"
                onKeyDown={(e) => e.key === 'Enter' && void runSearch()}
              />
              <select
                className="input-field max-w-[100px] text-xs"
                value={limit}
                onChange={(e) => setLimit(Number(e.target.value))}
              >
                <option value={10}>10 条</option>
                <option value={15}>15 条</option>
                <option value={25}>25 条</option>
                <option value={40}>40 条</option>
              </select>
              <button type="button" className="btn-primary shrink-0" disabled={busy} onClick={() => void runSearch()}>
                {busy ? '检索中…' : '检索'}
              </button>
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
                    onClick={() =>
                      setSelectedSources((prev) =>
                        prev.includes(s.id)
                          ? prev.length > 1
                            ? prev.filter((x) => x !== s.id)
                            : prev
                          : [...prev, s.id],
                      )
                    }
                    className={`px-2.5 py-0.5 rounded-full text-[11px] font-medium border cursor-pointer ${
                      active
                        ? 'bg-[#CCFBF1] border-[#0D9488] text-[#0F766E]'
                        : 'bg-[#F8FAFC] border-[#CBD5E1] text-[#64748B]'
                    }`}
                  >
                    {active ? '✓ ' : ''}
                    {s.name}
                  </button>
                );
              })}
            </div>

            {reports.length > 0 && (
              <div className="flex flex-wrap items-center gap-1.5 text-[11px]">
                {dedupeStats && (
                  <span className="badge badge-indigo">
                    原始 {dedupeStats.before} → 唯一 {dedupeStats.unique}（去重 {dedupeStats.removed}）
                  </span>
                )}
                {reports.map((rep) => (
                  <span
                    key={rep.source}
                    className={`badge font-mono-code ${
                      rep.status === 'ok' ? 'badge-green' : rep.status === 'empty' ? 'badge-slate' : 'badge-amber'
                    }`}
                  >
                    {rep.source}: {rep.status === 'error' ? (rep.rateLimited ? '限流' : '失败') : rep.count}
                  </span>
                ))}
              </div>
            )}
          </section>

          <section className="card-raised p-4 space-y-2">
            <div className="flex items-center justify-between gap-2 pb-1">
              <span className="text-sm font-semibold text-[#0F172A]">检索结果（{records.length}）</span>
              <div className="flex items-center gap-2">
                {Object.keys(importedKeys).length > 0 && (
                  <button
                    type="button"
                    className="btn-ghost text-[#0F766E]"
                    onClick={() => onNavigateTarget({ station: 'reading' })}
                  >
                    前往 03 研读 →
                  </button>
                )}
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
              <div className="py-10 text-center text-xs text-[#64748B]">
                输入关键词开始检索公开学术库，或直接拖入本机 PDF / RIS / BibTeX / Zotero 文件。
              </div>
            ) : (
              <div className="divide-y divide-[#E2E8F0]">
                {records.map((rec, i) => {
                  const key = recKey(rec);
                  const isImported = Boolean(importedKeys[key]);
                  const showAbs = Boolean(expandedAbs[key]);
                  return (
                    <article key={`${key}-${i}`} className="py-3 flex items-start justify-between gap-4">
                      <div className="min-w-0 flex-1 space-y-1">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <span className="text-sm font-semibold text-[#0F172A] leading-snug">{rec.title}</span>
                          {rec.source && <span className="badge badge-indigo font-mono-code">{rec.source}</span>}
                          {rec.year && <span className="badge badge-slate font-mono-code">{rec.year}</span>}
                        </div>
                        <div className="text-xs text-[#64748B]">
                          {(rec.authors ?? []).slice(0, 4).join(', ') || '作者未知'}
                          {rec.venue ? ` · ${rec.venue}` : ''}
                          {rec.doi ? <span className="ml-2 font-mono-code text-[11px] text-[#0F766E]">{rec.doi}</span> : null}
                        </div>
                        {rec.abstract && (
                          <div className="text-xs text-[#475569] leading-relaxed">
                            <p className={showAbs ? '' : 'line-clamp-2'}>{rec.abstract}</p>
                            {rec.abstract.length > 160 && (
                              <button
                                type="button"
                                className="text-[#0F766E] font-medium cursor-pointer hover:underline"
                                onClick={() => setExpandedAbs((prev) => ({ ...prev, [key]: !showAbs }))}
                              >
                                {showAbs ? '收起' : '展开摘要'}
                              </button>
                            )}
                          </div>
                        )}
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <button
                          type="button"
                          className="btn-secondary text-xs py-1 px-2.5"
                          disabled={!project}
                          onClick={() => void sendToPrisma(rec)}
                        >
                          待筛
                        </button>
                        {isImported ? (
                          <button
                            type="button"
                            className="btn-secondary text-xs py-1 px-2.5 text-[#059669]"
                            onClick={() => onNavigateTarget({ station: 'reading' })}
                          >
                            已收入 · 去读
                          </button>
                        ) : (
                          <button
                            type="button"
                            className="btn-primary text-xs py-1 px-2.5"
                            disabled={!project}
                            onClick={() => void importOne(rec)}
                          >
                            收入课题
                          </button>
                        )}
                      </div>
                    </article>
                  );
                })}
              </div>
            )}
          </section>
        </div>
      )}

      {mode === 'campus' && (
        <CampusControlPanel
          projectId={project?.id ?? ''}
          devMode={devMode}
          onPapersImported={() => {
            window.dispatchEvent(new CustomEvent('sciark:refresh'));
          }}
          onGoToReading={() => onNavigateTarget({ station: 'reading' })}
        />
      )}

      {mode === 'prisma' && (
        <section className="card-raised overflow-hidden">
          {/* Mini funnel top bar */}
          <div className="px-4 py-2.5 border-b border-[#E2E8F0] bg-[#F8FAFC] flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-semibold text-[#0F172A]">
                识别 {pCounts.identified} › 待定 {pCounts.maybe} › 纳入{' '}
                <span className="text-[#059669]">{pCounts.included}</span> · 排除{' '}
                <span className="text-[#DC2626]">{pCounts.excluded}</span>
              </span>
              <div className="flex gap-1">
                {([
                  ['maybe', '待定'],
                  ['include', '已纳入'],
                  ['exclude', '已排除'],
                  ['all', '全部'],
                ] as const).map(([f, label]) => (
                  <button
                    key={f}
                    type="button"
                    onClick={() => {
                      setTriageFilter(f);
                      setActiveTriageIdx(0);
                    }}
                    className={`px-2 py-0.5 rounded-full text-[11px] font-semibold cursor-pointer ${
                      triageFilter === f ? 'bg-[#0D9488] text-white' : 'bg-white border border-[#E2E8F0] text-[#475569]'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </div>
            <div className="flex items-center gap-2">
              <button type="button" className="btn-secondary text-[11px] py-1 px-2.5" disabled={!project} onClick={() => void importProjectPapersToPrisma()}>
                导入课题文献待筛
              </button>
              <button type="button" className="btn-secondary text-[11px] py-1 px-2.5" disabled={!project} onClick={() => void openFunnelAndCsv()}>
                漏斗图与 CSV
              </button>
              <button type="button" className="btn-primary text-[11px] py-1 px-2.5" onClick={() => onNavigateTarget({ station: 'reading' })}>
                精读已纳入 →
              </button>
            </div>
          </div>

          {/* 2-pane keyboard triage */}
          <div className="grid grid-cols-1 md:grid-cols-[300px_1fr] min-h-[420px]">
            <div className="border-r border-[#E2E8F0] overflow-y-auto max-h-[520px] divide-y divide-[#E2E8F0]">
              {visibleTriage.map((d, idx) => (
                <button
                  key={d.id}
                  type="button"
                  onClick={() => setActiveTriageIdx(idx)}
                  className={`w-full text-left px-3.5 py-2.5 cursor-pointer transition-colors ${
                    idx === activeTriageIdx ? 'bg-[#F0FDFA]' : 'hover:bg-[#F8FAFC]'
                  }`}
                >
                  <div className="text-xs font-semibold text-[#0F172A] line-clamp-2">{d.title || d.paperKey}</div>
                  <div className="mt-1 flex items-center gap-1.5 text-[10.5px]">
                    <span
                      className={`badge ${
                        d.decision === 'include'
                          ? 'badge-green'
                          : d.decision === 'exclude'
                            ? 'badge-red'
                            : 'badge-amber'
                      }`}
                    >
                      {d.decision === 'include' ? '纳入' : d.decision === 'exclude' ? '排除' : '待定'}
                    </span>
                    <span className="text-[#64748B] truncate">{d.stage === 'fulltext' ? '全文复筛' : '题录初筛'}</span>
                  </div>
                </button>
              ))}
              {visibleTriage.length === 0 && (
                <div className="p-8 text-center text-xs text-[#64748B]">该筛选分组下暂无文献</div>
              )}
            </div>

            <div className="p-5 flex flex-col justify-between gap-4">
              {currentTriage ? (
                <>
                  <div className="space-y-2.5">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="badge badge-indigo">
                        {currentTriage.stage === 'fulltext' ? '全文复筛' : '题录初筛'}
                      </span>
                      {currentTriage.year && <span className="badge badge-slate font-mono-code">{currentTriage.year}</span>}
                      {currentTriage.doi && <span className="font-mono-code text-[11px] text-[#0F766E]">{currentTriage.doi}</span>}
                    </div>
                    <h2 className="text-lg font-bold text-[#0F172A] leading-snug">
                      {currentTriage.title || currentTriage.paperKey}
                    </h2>
                    {currentTriage.authors && (
                      <div className="text-xs text-[#64748B]">{currentTriage.authors}</div>
                    )}
                    {currentTriage.reason && (
                      <div className="p-2.5 rounded-lg bg-[#FEF2F2] text-[#991B1B] text-xs">
                        当前备注/排除原因：{currentTriage.reason}
                      </div>
                    )}
                  </div>

                  <div className="space-y-3 pt-4 border-t border-[#E2E8F0]">
                    <div className="flex flex-wrap gap-1.5 items-center">
                      <span className="text-[11px] text-[#64748B]">快捷排除理由：</span>
                      {EXCLUDE_REASONS.map((r) => (
                        <button
                          key={r}
                          type="button"
                          onClick={() => void decideTriage(currentTriage, 'exclude', r)}
                          className="px-2 py-0.5 rounded-full text-[11px] border border-[#FECACA] bg-[#FEF2F2] text-[#991B1B] hover:bg-[#FEE2E2] cursor-pointer"
                        >
                          {r}
                        </button>
                      ))}
                    </div>
                    <input
                      className="input-field text-xs"
                      value={reasonDraft}
                      onChange={(e) => setReasonDraft(e.target.value)}
                      placeholder="可选：自定义纳入/排除备注…"
                    />
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex gap-2">
                        <button type="button" className="btn-primary text-xs py-1.5 px-4" onClick={() => void decideTriage(currentTriage, 'include')}>
                          纳入 <kbd className="ml-1 opacity-75 font-mono-code">I</kbd>
                        </button>
                        <button type="button" className="btn-secondary text-xs py-1.5 px-3" onClick={() => void decideTriage(currentTriage, 'maybe')}>
                          待定 <kbd className="ml-1 opacity-75 font-mono-code">M</kbd>
                        </button>
                        <button type="button" className="btn-danger text-xs py-1.5 px-3" onClick={() => void decideTriage(currentTriage, 'exclude')}>
                          排除 <kbd className="ml-1 opacity-75 font-mono-code">E</kbd>
                        </button>
                      </div>
                      <span className="text-[11px] text-[#94A3B8]">↑/↓ 切换上一篇/下一篇</span>
                    </div>
                  </div>
                </>
              ) : (
                <div className="py-16 text-center text-xs text-[#64748B]">
                  从检索结果点击「待筛」，或点击右上角「导入课题文献待筛」开始键盘极速分诊。
                </div>
              )}
            </div>
          </div>
        </section>
      )}

      {showFunnelModal && (
        <div
          className="fixed inset-0 z-50 bg-[#0F172A]/45 flex items-center justify-center p-4"
          onClick={() => setShowFunnelModal(false)}
        >
          <div
            className="w-full max-w-3xl bg-white rounded-2xl border border-[#CBD5E1] shadow-2xl p-5 space-y-4 max-h-[85vh] overflow-y-auto"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-[#0F172A]">PRISMA 流程图与 CSV 导出</h3>
              <button type="button" className="btn-secondary text-xs py-1" onClick={() => setShowFunnelModal(false)}>
                关闭
              </button>
            </div>
            {prisma?.svg && (
              <div className="border border-[#E2E8F0] rounded-xl p-3 bg-white flex justify-center">
                <img
                  alt="PRISMA 流程图"
                  className="max-w-full h-auto"
                  src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(prisma.svg)}`}
                />
              </div>
            )}
            {prismaCsv && (
              <div className="space-y-1.5">
                <div className="flex items-center justify-between text-xs">
                  <span className="font-semibold text-[#334155]">CSV 明细</span>
                  <button
                    type="button"
                    className="btn-ghost text-[#0F766E]"
                    onClick={() => {
                      void navigator.clipboard?.writeText(prismaCsv);
                      notify('已复制 PRISMA CSV。');
                    }}
                  >
                    复制 CSV
                  </button>
                </div>
                <pre className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-[11px] font-mono-code max-h-48 overflow-auto whitespace-pre-wrap text-[#334155]">
                  {prismaCsv}
                </pre>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
