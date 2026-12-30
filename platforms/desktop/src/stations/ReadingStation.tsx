import { useEffect, useRef, useState } from 'react';
import { base64ToBlobUrl, desktopApi, invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

type TabId = 'library' | 'search';

interface PaperRow {
  id: string;
  title: string;
  authors?: string[];
  year?: number | null;
  venue?: string;
  doi?: string | null;
  abstract?: string;
  hasPdf?: boolean;
  pdfSize?: number;
}

interface PaperAnalysisView {
  design?: string;
  stance?: string;
  evidence?: string;
  replicability?: string;
  methods?: string[];
  findings?: string[];
  missing?: string[];
  confidence?: number;
}

interface SearchHit {
  passageId: string;
  paperId?: string;
  sourceType?: string;
  text: string;
  scores?: { fused?: number; lexical?: number; vector?: number };
  matchedBy?: string[];
}

interface EvidenceCard {
  id: string;
  quote: string;
  status?: string;
  paperTitle?: string;
}

interface PaperAnnotation {
  id: string;
  page: number;
  kind: string;
  color: string;
  opacity: number;
  note?: string | null;
  quote?: string | null;
  rect?: { x: number; y: number; w: number; h: number } | null;
}

const ANN_COLORS = [
  { hex: '#c8a24a', name: '金' },
  { hex: '#3f6e5a', name: '松绿' },
  { hex: '#b3452f', name: '朱红' },
  { hex: '#3b5c8a', name: '靛蓝' },
  { hex: '#6b4c8a', name: '紫' },
];

export function ReadingStation({ project }: { project: ProjectSummary | null }) {
  const [tab, setTab] = useState<TabId>('library');
  const [papers, setPapers] = useState<PaperRow[]>([]);
  const [paperFilter, setPaperFilter] = useState('');
  const [analyses, setAnalyses] = useState<Record<string, PaperAnalysisView>>({});
  const [evidence, setEvidence] = useState<EvidenceCard[]>([]);
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [pdfImportPath, setPdfImportPath] = useState('');
  const [risImportPath, setRisImportPath] = useState('');
  const [showZotero, setShowZotero] = useState(false);
  const [zoteroJson, setZoteroJson] = useState('');
  const [bibtexOut, setBibtexOut] = useState('');
  const [status, setStatus] = useState('');

  // PDF viewer & annotations drawer
  const [activePaper, setActivePaper] = useState<PaperRow | null>(null);
  const [pdfBlobUrl, setPdfBlobUrl] = useState<string | null>(null);
  const [pdfFileName, setPdfFileName] = useState('');
  const [annotations, setAnnotations] = useState<PaperAnnotation[]>([]);
  const [annPage, setAnnPage] = useState('1');
  const [annKind, setAnnKind] = useState<'highlight' | 'note' | 'rect'>('highlight');
  const [annColor, setAnnColor] = useState('#c8a24a');
  const [annQuote, setAnnQuote] = useState('');
  const [annNote, setAnnNote] = useState('');
  const [exportPages, setExportPages] = useState('');
  const [includeNotes, setIncludeNotes] = useState(true);
  const [lastExportPath, setLastExportPath] = useState('');
  const blobRef = useRef<string | null>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);

  useShortcuts([
    { key: '1', alt: true, handler: () => setTab('library') },
    { key: '2', alt: true, handler: () => setTab('search') },
    {
      key: 'l',
      ctrl: true,
      handler: () => {
        setTab('search');
        window.setTimeout(() => searchInputRef.current?.focus(), 0);
      },
    },
    {
      key: '/',
      allowInInput: false,
      handler: () => {
        setTab('search');
        window.setTimeout(() => searchInputRef.current?.focus(), 0);
      },
    },
    {
      key: 'v',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) void revalidateAll();
      },
    },
    {
      key: 's',
      ctrl: true,
      handler: () => {
        if (project && activePaper) void saveAnnotation();
      },
    },
    {
      key: 'e',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project && activePaper) void exportAnnotatedPdf();
      },
    },
    {
      key: 'Escape',
      when: () => Boolean(activePaper),
      handler: () => {
        if (activePaper) closePdf();
      },
    },
  ]);

  function replacePdfUrl(next: string | null) {
    if (blobRef.current) URL.revokeObjectURL(blobRef.current);
    blobRef.current = next;
    setPdfBlobUrl(next);
  }

  useEffect(() => {
    return () => {
      if (blobRef.current) URL.revokeObjectURL(blobRef.current);
    };
  }, []);

  useEffect(() => {
    if (project?.id) {
      void refresh(project.id);
      closePdf();
      setHits([]);
      setAnalyses({});
      setBibtexOut('');
    }
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id) void refresh(project.id);
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id]);

  function closePdf() {
    replacePdfUrl(null);
    setActivePaper(null);
    setAnnotations([]);
    setPdfFileName('');
    setLastExportPath('');
  }

  async function refresh(projectId: string) {
    try {
      const [pRes, eRes] = await Promise.all([
        invokeCore<{ papers?: PaperRow[] }>('papers.list', { projectId, limit: 100 }),
        invokeCore<{ cards?: EvidenceCard[] }>('evidence.list', { projectId }).catch(() => ({ cards: [] })),
      ]);
      setPapers(pRes.papers ?? []);
      setEvidence(eRes.cards ?? []);
    } catch (e) {
      setStatus(`加载研读数据失败：${String(e)}`);
    }
  }

  async function runPaperAnalysis(paper: PaperRow) {
    if (!project) return;
    try {
      const res = await invokeCore<{ analysis?: PaperAnalysisView }>('analysis.run', {
        projectId: project.id,
        paperId: paper.id,
      });
      const view = res.analysis ?? (res as unknown as PaperAnalysisView);
      setAnalyses((prev) => ({ ...prev, [paper.id]: view }));
      setStatus(`已完成规则结构化分析：${paper.title}`);
    } catch (e) {
      setStatus(`分析失败：${String(e)}`);
    }
  }

  async function exportBibtex() {
    if (!project) return;
    if (papers.length === 0) {
      setStatus('当前课题暂无文献可导出。');
      return;
    }
    try {
      const res = await invokeCore<{
        entries?: Array<{ paperId: string; key: string; bibtex: string }>;
        thebibliography?: string;
        bibtex?: string;
        count?: number;
      }>('papers.bibtex', {
        projectId: project.id,
        ids: papers.map((p) => p.id),
      });
      const text =
        res.bibtex ??
        (res.entries && res.entries.length > 0
          ? res.entries.map((e) => e.bibtex.trim()).join('\n\n')
          : (res.thebibliography ?? ''));
      setBibtexOut(text);
      const count = res.entries?.length ?? res.count ?? papers.length;
      setStatus(`已生成 BibTeX（${count} 篇文献）。`);
    } catch (e) {
      setStatus(`导出 BibTeX 失败：${String(e)}`);
    }
  }

  async function importZotero() {
    if (!project || !zoteroJson.trim()) return;
    try {
      const res = await invokeCore<{ imported?: number; skipped?: number }>('migrate.zotero', {
        projectId: project.id,
        cslJson: zoteroJson.trim(),
      });
      setZoteroJson('');
      setShowZotero(false);
      setStatus(`Zotero 导入完成：新增 ${res.imported ?? 0} 条，跳过 ${res.skipped ?? 0} 条。`);
      await refresh(project.id);
    } catch (e) {
      setStatus(`Zotero 导入失败：${String(e)}`);
    }
  }

  async function importPdf() {
    if (!project || !pdfImportPath.trim()) return;
    try {
      const res = await invokeCore<{ title?: string; duplicate?: boolean }>('papers.importPdf', {
        projectId: project.id,
        sourcePath: pdfImportPath.trim(),
      });
      setPdfImportPath('');
      setStatus(res.duplicate ? `已挂到已有文献：${res.title ?? ''}` : `已导入 PDF：${res.title ?? ''}`);
      await refresh(project.id);
    } catch (e) {
      setStatus(`导入 PDF 失败：${String(e)}`);
    }
  }

  async function importRis() {
    if (!project || !risImportPath.trim()) return;
    try {
      const res = await desktopApi.importRisFile(project.id, risImportPath.trim());
      setRisImportPath('');
      const imported = Number(res.imported ?? 0);
      const duplicates = Number(res.duplicates ?? 0);
      const parsed = Number(res.parsed ?? imported + duplicates);
      setStatus(`RIS 导入完成：解析 ${parsed} 条，新导入 ${imported} 条，重复 ${duplicates} 条。`);
      await refresh(project.id);
    } catch (e) {
      setStatus(`导入 RIS 失败：${String(e)}`);
    }
  }

  async function openPaperPdf(paper: PaperRow) {
    if (!project) return;
    try {
      const [pdfRes, annRes] = await Promise.all([
        desktopApi.readPaperPdf(project.id, paper.id),
        invokeCore<{ annotations?: PaperAnnotation[] }>('papers.annotations', {
          projectId: project.id,
          paperId: paper.id,
        }).catch(() => ({ annotations: [] })),
      ]);
      replacePdfUrl(base64ToBlobUrl(pdfRes.base64, 'application/pdf'));
      setPdfFileName(pdfRes.fileName);
      setActivePaper(paper);
      setAnnotations(annRes.annotations ?? []);
      setLastExportPath('');
      setStatus(`已打开本机附件副本：${pdfRes.fileName}（${Math.round(pdfRes.bytes / 1024)} KB）`);
    } catch (e) {
      setStatus(`打开 PDF 失败：${String(e)}`);
    }
  }

  async function saveAnnotation() {
    if (!project || !activePaper) return;
    const pageNum = Math.max(1, Number(annPage) || 1);
    try {
      const res = await invokeCore<{ annotations?: PaperAnnotation[] }>('papers.saveAnnotation', {
        projectId: project.id,
        paperId: activePaper.id,
        annotation: {
          page: pageNum,
          kind: annKind,
          color: annColor,
          opacity: annKind === 'highlight' ? 0.35 : 0.85,
          rect: { x: 0.1, y: 0.15, w: 0.8, h: annKind === 'note' ? 0.06 : 0.08 },
          quote: annQuote.trim() || undefined,
          note: annNote.trim() || undefined,
        },
      });
      setAnnotations(res.annotations ?? []);
      setAnnQuote('');
      setAnnNote('');
      setStatus(`已保存第 ${pageNum} 页标注。`);
    } catch (e) {
      setStatus(`保存标注失败：${String(e)}`);
    }
  }

  async function deleteAnnotation(id: string) {
    if (!project || !activePaper) return;
    try {
      const res = await invokeCore<{ annotations?: PaperAnnotation[] }>('papers.deleteAnnotation', {
        projectId: project.id,
        paperId: activePaper.id,
        id,
      });
      setAnnotations(res.annotations ?? []);
      setStatus('已删除标注。');
    } catch (e) {
      setStatus(`删除标注失败：${String(e)}`);
    }
  }

  async function exportAnnotatedPdf() {
    if (!project || !activePaper) return;
    try {
      const pagesParam = exportPages.trim() || undefined;
      const res = await invokeCore<{ path?: string; pages?: number; annotations?: number }>(
        'papers.annotatedPdf',
        {
          projectId: project.id,
          paperId: activePaper.id,
          pages: pagesParam,
          includeNotes,
        },
      );
      setLastExportPath(res.path ?? '');
      setStatus(`已导出标注 PDF：${res.pages ?? 0} 页 · ${res.annotations ?? 0} 条标注。`);
    } catch (e) {
      setStatus(`导出标注 PDF 失败：${String(e)}`);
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

  async function syncIndex() {
    if (!project) return;
    try {
      const res = await invokeCore<{ passages?: number; created?: number; updated?: number }>(
        'index.sync',
        { projectId: project.id },
      );
      setStatus(
        `索引已同步：共 ${res.passages ?? 0} 个段落（新增 ${res.created ?? 0}，更新 ${res.updated ?? 0}）。`,
      );
    } catch (e) {
      setStatus(`同步索引失败：${String(e)}`);
    }
  }

  async function createEvidenceFromHit(hit: SearchHit) {
    if (!project) return;
    try {
      await invokeCore('evidence.create', {
        projectId: project.id,
        passageId: hit.passageId,
        quote: hit.text.trim(),
      });
      setStatus('已从检索段落摘录为证据卡。');
      await refresh(project.id);
    } catch (e) {
      setStatus(`摘录证据卡失败：${String(e)}`);
    }
  }

  async function deleteEvidenceCard(id: string) {
    if (!project) return;
    try {
      await invokeCore('evidence.delete', { projectId: project.id, id });
      setStatus('已删除证据卡。');
      await refresh(project.id);
    } catch (e) {
      setStatus(`删除证据卡失败：${String(e)}`);
    }
  }

  async function revalidateAll() {
    if (!project) return;
    try {
      const res = await invokeCore<{ revalidated?: number; active?: number; stale?: number }>(
        'evidence.revalidateAll',
        { projectId: project.id },
      );
      setStatus(
        `批量重验完成：重验 ${res.revalidated ?? 0} 条，有效 ${res.active ?? 0} 条，过期 ${res.stale ?? 0} 条。`,
      );
      await refresh(project.id);
    } catch (e) {
      setStatus(`重验失败：${String(e)}`);
    }
  }

  const pf = paperFilter.trim().toLowerCase();
  const visiblePapers = pf
    ? papers.filter(
        (p) =>
          p.title.toLowerCase().includes(pf) ||
          (p.authors ?? []).some((a) => a.toLowerCase().includes(pf)) ||
          (p.venue ?? '').toLowerCase().includes(pf),
      )
    : papers;

  return (
    <div className="p-6 space-y-5 max-w-7xl mx-auto">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <div className="station-eyebrow">03 研读 · PDF 阅读/标注、结构化分析与证据溯源</div>
          <h1 className="text-2xl font-bold text-[#0F172A] mt-1">文献库、标注导出与证据卡</h1>
        </div>
        <div className="tab-bar">
          {[
            { id: 'library' as const, label: `文献库 (${papers.length})`, key: 'Alt+1' },
            { id: 'search' as const, label: `检索与证据卡 (${evidence.length})`, key: 'Alt+2' },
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
        <div className="status-banner">
          <span>{status}</span>
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
        </div>
      )}

      {activePaper && pdfBlobUrl && (
        <section className="card-raised p-4 space-y-3 border border-[#0D9488]/40">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="text-xs font-semibold text-[#0F766E]">PDF 阅读与标注 · {pdfFileName}</div>
              <div className="text-sm font-bold text-[#0F172A]">{activePaper.title}</div>
            </div>
            <button type="button" className="btn-secondary text-xs py-1" onClick={closePdf}>
              关闭阅读器
            </button>
          </div>

          <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
            <div className="lg:col-span-2 h-[480px] rounded-xl overflow-hidden border border-[#E2E8F0] bg-[#F8FAFC]">
              <iframe title="PDF 预览" src={pdfBlobUrl} className="w-full h-full border-0" />
            </div>

            <div className="space-y-3 text-xs">
              <div className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] space-y-2">
                <div className="font-semibold text-[#0F172A]">新增归一化标注</div>
                <div className="flex gap-2">
                  <select
                    className="input-field text-xs"
                    value={annKind}
                    onChange={(e) => setAnnKind(e.target.value as 'highlight' | 'note' | 'rect')}
                  >
                    <option value="highlight">荧光高亮</option>
                    <option value="note">页边备注</option>
                    <option value="rect">矩形框</option>
                  </select>
                  <input
                    className="input-field text-xs w-20"
                    value={annPage}
                    onChange={(e) => setAnnPage(e.target.value)}
                    placeholder="页码"
                  />
                </div>
                <div className="flex gap-1.5">
                  {ANN_COLORS.map((c) => (
                    <button
                      key={c.hex}
                      type="button"
                      title={c.name}
                      onClick={() => setAnnColor(c.hex)}
                      className={`w-6 h-6 rounded-full cursor-pointer border-2 ${
                        annColor === c.hex ? 'border-[#0F172A]' : 'border-transparent'
                      }`}
                      style={{ backgroundColor: c.hex }}
                    />
                  ))}
                </div>
                <input className="input-field text-xs" value={annQuote} onChange={(e) => setAnnQuote(e.target.value)} placeholder="原文摘录（可选）" />
                <input className="input-field text-xs" value={annNote} onChange={(e) => setAnnNote(e.target.value)} placeholder="批注备注（可选）" />
                <button type="button" className="btn-primary text-xs w-full" title="保存标注 (Ctrl+S)" onClick={() => void saveAnnotation()}>
                  保存标注
                </button>
              </div>

              <div className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] space-y-2">
                <div className="font-semibold text-[#0F172A]">导出标注 PDF（压平副本，不改原件）</div>
                <input className="input-field text-xs font-mono-code" value={exportPages} onChange={(e) => setExportPages(e.target.value)} placeholder="页码范围如 1,3-5（留空为全部）" />
                <label className="flex items-center gap-2 text-[#334155]">
                  <input type="checkbox" checked={includeNotes} onChange={(e) => setIncludeNotes(e.target.checked)} />
                  包含备注标记
                </label>
                <div className="flex gap-2">
                  <button type="button" className="btn-secondary text-xs flex-1" title="导出标注 PDF (Ctrl+Shift+E)" onClick={() => void exportAnnotatedPdf()}>
                    导出 PDF
                  </button>
                  {lastExportPath && (
                    <button type="button" className="btn-secondary text-xs" onClick={() => desktopApi.revealFile(lastExportPath).catch((e) => setStatus(String(e)))}>
                      定位文件
                    </button>
                  )}
                </div>
              </div>

              <div className="max-h-48 overflow-y-auto space-y-1.5">
                {annotations.map((a) => (
                  <div key={a.id} className="p-2 rounded-lg border border-[#E2E8F0] bg-white flex justify-between gap-2">
                    <div className="min-w-0">
                      <div className="font-mono-code text-[11px] flex items-center gap-1.5">
                        <span className="inline-block w-2.5 h-2.5 rounded-full" style={{ backgroundColor: a.color }} />
                        P{a.page} · {a.kind}
                      </div>
                      {(a.quote || a.note) && <div className="text-[#334155] truncate">{a.note || a.quote}</div>}
                    </div>
                    <button type="button" className="text-[#DC2626] text-[11px] cursor-pointer shrink-0" onClick={() => void deleteAnnotation(a.id)}>
                      删
                    </button>
                  </div>
                ))}
                {annotations.length === 0 && <div className="text-center text-[#64748B] py-2">暂无标注</div>}
              </div>
            </div>
          </div>
        </section>
      )}

      {tab === 'library' && (
        <div className="space-y-4">
          <section className="card-raised p-4 space-y-3">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <div className="flex gap-2">
                <input className="input-field text-xs font-mono-code" value={pdfImportPath} onChange={(e) => setPdfImportPath(e.target.value)} placeholder="本机 PDF 绝对路径…" />
                <button type="button" className="btn-secondary text-xs shrink-0" disabled={!project} onClick={() => void importPdf()}>导入 PDF</button>
              </div>
              <div className="flex gap-2">
                <input className="input-field text-xs font-mono-code" value={risImportPath} onChange={(e) => setRisImportPath(e.target.value)} placeholder="本机 .ris 文件绝对路径…" />
                <button type="button" className="btn-secondary text-xs shrink-0" disabled={!project} onClick={() => void importRis()}>导入 RIS</button>
              </div>
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[#E2E8F0]">
              <input
                className="input-field text-xs max-w-xs"
                value={paperFilter}
                onChange={(e) => setPaperFilter(e.target.value)}
                placeholder="筛选已收录文献（标题 / 作者 / 期刊）…"
              />
              <div className="flex flex-wrap gap-2">
                <button type="button" className="btn-secondary text-xs py-1" disabled={!project} onClick={() => setShowZotero((v) => !v)}>
                  导入 Zotero CSL-JSON
                </button>
                <button type="button" className="btn-secondary text-xs py-1" disabled={!project} onClick={() => void exportBibtex()}>
                  导出 BibTeX
                </button>
                {project && (
                  <button type="button" className="btn-secondary text-xs py-1" onClick={() => void refresh(project.id)}>刷新</button>
                )}
              </div>
            </div>
            {showZotero && (
              <div className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] space-y-2">
                <textarea
                  className="input-field text-xs font-mono-code min-h-[80px]"
                  value={zoteroJson}
                  onChange={(e) => setZoteroJson(e.target.value)}
                  placeholder='粘贴 Zotero 导出的 CSL-JSON 数组，例如 [{"title":"...","author":[{"family":"Zhang","given":"A"}]}]'
                />
                <div className="flex justify-end gap-2">
                  <button type="button" className="btn-ghost" onClick={() => setShowZotero(false)}>取消</button>
                  <button type="button" className="btn-primary text-xs py-1" onClick={() => void importZotero()}>确认导入</button>
                </div>
              </div>
            )}
            {bibtexOut && (
              <div className="space-y-1.5">
                <div className="flex justify-between items-center text-xs">
                  <span className="font-semibold text-[#0F172A]">BibTeX 输出</span>
                  <button type="button" className="btn-ghost" onClick={() => { void navigator.clipboard?.writeText(bibtexOut); setStatus('已复制 BibTeX。'); }}>复制</button>
                </div>
                <pre className="p-3 rounded-xl bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code max-h-48 overflow-auto whitespace-pre-wrap">
                  {bibtexOut}
                </pre>
              </div>
            )}
          </section>

          <section className="card-raised p-5 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">已收录文献（{visiblePapers.length}）</h2>
            <div className="space-y-2.5">
              {visiblePapers.map((p) => {
                const ana = analyses[p.id];
                return (
                  <article key={p.id} className="card-interactive p-3.5 space-y-2">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <div className="min-w-0 flex-1">
                        <div className="text-sm font-semibold text-[#0F172A]">{p.title}</div>
                        <div className="text-xs text-[#64748B] mt-0.5">
                          {(p.authors ?? []).slice(0, 4).join(', ')} {p.year ? `· ${p.year}` : ''} {p.venue ? `· ${p.venue}` : ''}
                          {p.hasPdf && (
                            <span className="ml-2 badge badge-green font-mono-code">
                              PDF {p.pdfSize ? `· ${Math.max(1, Math.round(p.pdfSize / 1024))} KB` : ''}
                            </span>
                          )}
                        </div>
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <button type="button" className="btn-secondary text-[11px] py-1 px-2" onClick={() => void runPaperAnalysis(p)}>
                          结构化分析
                        </button>
                        {p.hasPdf && (
                          <button type="button" className="btn-primary text-[11px] py-1 px-2" onClick={() => void openPaperPdf(p)}>
                            打开 PDF / 标注
                          </button>
                        )}
                      </div>
                    </div>
                    {ana && (
                      <div className="p-2.5 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-xs space-y-1">
                        <div className="flex flex-wrap gap-1.5">
                          <span className="badge badge-indigo">设计: {ana.design ?? 'unknown'}</span>
                          <span className="badge badge-teal">倾向: {ana.stance ?? 'unclear'}</span>
                          <span className="badge badge-amber">证据: {ana.evidence ?? 'unknown'}</span>
                          <span className="badge badge-slate">可复现: {ana.replicability ?? 'unknown'}</span>
                        </div>
                        {(ana.missing ?? []).length > 0 && (
                          <div className="text-[11px] text-[#64748B]">待补充项：{ana.missing!.join('、')}</div>
                        )}
                      </div>
                    )}
                  </article>
                );
              })}
              {visiblePapers.length === 0 && (
                <div className="py-8 text-center text-xs text-[#64748B]">暂无匹配文献。</div>
              )}
            </div>
          </section>
        </div>
      )}

      {tab === 'search' && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
          <section className="card-raised p-5 space-y-3">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-semibold text-[#0F172A]">BM25 + 向量混合段落检索</h2>
              <button type="button" className="btn-secondary text-xs py-1" disabled={!project} onClick={() => void syncIndex()}>
                同步索引
              </button>
            </div>
            <div className="flex gap-2">
              <input
                ref={searchInputRef}
                className="input-field"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="输入关键词检索本地段落… (Ctrl+L 或 / 聚焦)"
                onKeyDown={(e) => e.key === 'Enter' && void searchPassages()}
              />
              <button type="button" className="btn-primary shrink-0 text-xs" disabled={!project} onClick={() => void searchPassages()}>
                检索段落
              </button>
            </div>
            <div className="space-y-2 max-h-[420px] overflow-y-auto">
              {hits.map((h) => {
                const paperTitle = papers.find((p) => p.id === h.paperId)?.title;
                const score = h.scores?.fused ?? h.scores?.lexical;
                return (
                  <div key={h.passageId} className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] text-sm space-y-2">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="text-[11px] text-[#64748B] font-mono-code">
                        {paperTitle || h.passageId}
                        {h.sourceType ? ` · ${h.sourceType}` : ''}
                        {typeof score === 'number' ? ` · score ${score.toFixed(4)}` : ''}
                      </div>
                      <button type="button" className="btn-secondary text-[11px] py-0.5 px-2 shrink-0" disabled={!project} onClick={() => void createEvidenceFromHit(h)}>
                        摘为证据卡
                      </button>
                    </div>
                    <div className="text-[#0F172A] leading-relaxed text-xs">{h.text}</div>
                  </div>
                );
              })}
              {hits.length === 0 && (
                <div className="py-8 text-center text-xs text-[#64748B]">输入关键词检索已同步的原文段落。</div>
              )}
            </div>
          </section>

          <section className="card-raised p-5 space-y-3">
            <div className="flex justify-between items-center">
              <h2 className="text-sm font-semibold text-[#0F172A]">证据卡账本（{evidence.length}）</h2>
              <button type="button" className="btn-secondary text-xs py-1" title="批量重验 (Ctrl+Shift+V)" disabled={!project} onClick={() => void revalidateAll()}>
                批量重验
              </button>
            </div>
            <div className="space-y-2 max-h-[460px] overflow-y-auto">
              {evidence.map((c) => (
                <div key={c.id} className="p-3 rounded-xl border-l-[3px] border-[#D97706] bg-[#FEF3C7]/40 text-xs">
                  <div className="flex justify-between items-center gap-2 text-[11px] text-[#92400E] mb-1">
                    <span className="truncate font-semibold">{c.paperTitle || '来源文献'}</span>
                    <div className="flex items-center gap-2 shrink-0">
                      <span className={`badge ${c.status === 'stale' ? 'badge-red' : 'badge-green'}`}>{c.status || 'active'}</span>
                      <button type="button" className="text-[#DC2626] cursor-pointer" onClick={() => void deleteEvidenceCard(c.id)}>删</button>
                    </div>
                  </div>
                  <div className="text-[#0F172A] leading-relaxed">{c.quote}</div>
                </div>
              ))}
              {evidence.length === 0 && <div className="py-8 text-center text-xs text-[#64748B]">暂无证据卡</div>}
            </div>
          </section>
        </div>
      )}
    </div>
  );
}
