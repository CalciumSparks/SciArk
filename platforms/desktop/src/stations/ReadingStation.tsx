import { useEffect, useRef, useState } from 'react';
import { base64ToBlobUrl, desktopApi, invokeCore, type ProjectSummary } from '../lib/core';
import { importMultipleBrowserFiles } from '../lib/fileImport';
import { useShortcuts } from '../lib/shortcuts';
import type { CopilotLaunchRequest, NormalizedRect, WorkspaceTarget } from '../lib/workbench';

type InspectorTab = 'evidence' | 'search' | 'notes' | 'glossary';
type ReaderMode = 'text' | 'pdf';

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

interface SearchHit {
  passageId: string;
  paperId?: string;
  sourceType?: string;
  text: string;
  scores?: { fused?: number; lexical?: number; vector?: number };
}

interface EvidenceCard {
  id: string;
  paperId?: string;
  passageId?: string;
  quote: string;
  note?: string;
  status?: string;
  paperTitle?: string;
  page?: number | null;
}

interface PaperAnnotation {
  id: string;
  page: number;
  kind: string;
  color: string;
  opacity: number;
  note?: string | null;
  quote?: string | null;
  rect?: NormalizedRect | null;
}

interface PaperAnalysisView {
  design?: string;
  stance?: string;
  evidence?: string;
  replicability?: string;
  missing?: string[];
}

interface NoteRow {
  id: string;
  title: string;
  body: string;
  folder?: string;
}

interface GlossaryRow {
  id: string;
  term: string;
  definition: string;
  aliases?: string[];
}

interface ExplainHistoryRow {
  id: string;
  kind?: string;
  sentence?: string;
  answer?: string;
  createdAt?: string;
}

interface SelectionPopoverState {
  x: number;
  y: number;
  text: string;
  passageId?: string;
  context?: string;
}

const ANN_COLORS = [
  { hex: '#c8a24a', name: '琥珀' },
  { hex: '#0d9488', name: '科研青' },
  { hex: '#b3452f', name: '朱红' },
  { hex: '#3b5c8a', name: '靛蓝' },
  { hex: '#6366f1', name: '紫' },
];

export function ReadingStation({
  project,
  target,
  onNavigateTarget: _onNavigateTarget,
  onLaunchCopilot,
}: {
  project: ProjectSummary | null;
  target: Extract<WorkspaceTarget, { station: 'reading' }> | null;
  onNavigateTarget: (next: WorkspaceTarget) => void;
  onLaunchCopilot: (req: CopilotLaunchRequest) => void;
}) {
  const [papers, setPapers] = useState<PaperRow[]>([]);
  const [paperFilter, setPaperFilter] = useState('');
  const [listChip, setListChip] = useState<'all' | 'pdf' | 'evidence'>('all');
  const [selectedPaperId, setSelectedPaperId] = useState('');
  const [readerMode, setReaderMode] = useState<ReaderMode>('text');
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>('evidence');
  const [onlyThisPaperEvidence, setOnlyThisPaperEvidence] = useState(true);

  const [evidence, setEvidence] = useState<EvidenceCard[]>([]);
  const [paperPassages, setPaperPassages] = useState<SearchHit[]>([]);
  const [highlightPassageId, setHighlightPassageId] = useState('');
  const [highlightQuote, setHighlightQuote] = useState('');
  const [analyses, setAnalyses] = useState<Record<string, PaperAnalysisView>>({});

  // Full-library search
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState<SearchHit[]>([]);

  // Notes & Glossary & Explain history (migrated from Desk)
  const [notes, setNotes] = useState<NoteRow[]>([]);
  const [noteTitle, setNoteTitle] = useState('');
  const [noteFolder, setNoteFolder] = useState('');
  const [noteBody, setNoteBody] = useState('');
  const [glossary, setGlossary] = useState<GlossaryRow[]>([]);
  const [glossTerm, setGlossTerm] = useState('');
  const [glossDef, setGlossDef] = useState('');
  const [glossAliases, setGlossAliases] = useState('');
  const [explainHistory, setExplainHistory] = useState<ExplainHistoryRow[]>([]);

  // PDF viewer & interactive bbox annotation overlay
  const [pdfBlobUrl, setPdfBlobUrl] = useState<string | null>(null);
  const [pdfPage, setPdfPage] = useState(1);
  const [annotations, setAnnotations] = useState<PaperAnnotation[]>([]);
  const [drawMode, setDrawMode] = useState(false);
  const [annKind, setAnnKind] = useState<'highlight' | 'note' | 'rect'>('highlight');
  const [annColor, setAnnColor] = useState('#c8a24a');
  const [draftRect, setDraftRect] = useState<NormalizedRect | null>(null);
  const [dragOrigin, setDragOrigin] = useState<{ x: number; y: number } | null>(null);
  const [pendingRect, setPendingRect] = useState<NormalizedRect | null>(null);
  const [pendingQuote, setPendingQuote] = useState('');
  const [pendingNote, setPendingNote] = useState('');
  const [exportPages, setExportPages] = useState('');
  const [lastExportPath, setLastExportPath] = useState('');
  const overlayRef = useRef<HTMLDivElement>(null);
  const blobRef = useRef<string | null>(null);

  // Selection micro-toolbar
  const [popover, setPopover] = useState<SelectionPopoverState | null>(null);

  // Drag-drop & utility modals
  const [dragOver, setDragOver] = useState(false);
  const [showZotero, setShowZotero] = useState(false);
  const [zoteroJson, setZoteroJson] = useState('');
  const [bibtexOut, setBibtexOut] = useState('');
  const [status, setStatus] = useState('');
  const [leftCollapsed, setLeftCollapsed] = useState(false);

  const fileInputRef = useRef<HTMLInputElement>(null);
  const searchInputRef = useRef<HTMLInputElement>(null);

  const selectedPaper = papers.find((p) => p.id === selectedPaperId) ?? papers[0] ?? null;

  useShortcuts([
    { key: '1', alt: true, handler: () => setInspectorTab('evidence') },
    { key: '2', alt: true, handler: () => setInspectorTab('search') },
    { key: '3', alt: true, handler: () => setInspectorTab('notes') },
    { key: '4', alt: true, handler: () => setInspectorTab('glossary') },
    {
      key: 'l',
      ctrl: true,
      handler: () => {
        setInspectorTab('search');
        window.setTimeout(() => searchInputRef.current?.focus(), 0);
      },
    },
    {
      key: '/',
      allowInInput: false,
      handler: () => {
        setInspectorTab('search');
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
      key: 'Escape',
      when: () => Boolean(popover || pendingRect || showZotero || bibtexOut),
      handler: () => {
        if (popover) setPopover(null);
        else if (pendingRect) setPendingRect(null);
        else if (showZotero) setShowZotero(false);
        else if (bibtexOut) setBibtexOut('');
      },
    },
  ]);

  function replacePdfUrl(next: string | null) {
    if (blobRef.current) URL.revokeObjectURL(blobRef.current);
    blobRef.current = next;
    setPdfBlobUrl(next);
  }

  useEffect(() => () => {
    if (blobRef.current) URL.revokeObjectURL(blobRef.current);
  }, []);

  useEffect(() => {
    setHits([]);
    setAnnotations([]);
    setPaperPassages([]);
    setPopover(null);
    replacePdfUrl(null);
    if (project?.id) {
      void refresh(project.id);
    } else {
      setPapers([]);
      setEvidence([]);
      setNotes([]);
      setGlossary([]);
    }
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id) void refresh(project.id);
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id]);

  // Handle cross-station deep links
  useEffect(() => {
    if (!target) return;
    if (target.inspectorTab) setInspectorTab(target.inspectorTab);
    if (target.readerMode) setReaderMode(target.readerMode);
    if (target.page && target.page > 0) setPdfPage(target.page);
    if (target.paperId) setSelectedPaperId(target.paperId);
    if (target.passageId) setHighlightPassageId(target.passageId);
    if (target.highlightQuote) setHighlightQuote(target.highlightQuote);
    if (target.filterHasEvidence) setListChip('evidence');
    if (target.bbox) {
      setReaderMode('pdf');
      setPendingRect(null);
    }
  }, [target]);

  // Load selected paper passages / PDF / annotations
  useEffect(() => {
    if (!project?.id || !selectedPaper) {
      setPaperPassages([]);
      setAnnotations([]);
      replacePdfUrl(null);
      return;
    }
    void loadPaperContext(project.id, selectedPaper);
  }, [project?.id, selectedPaper?.id]);

  async function refresh(projectId: string) {
    try {
      const [pRes, eRes, nRes, gRes, hRes] = await Promise.all([
        invokeCore<{ papers?: PaperRow[] }>('papers.list', { projectId, limit: 150 }),
        invokeCore<{ cards?: EvidenceCard[] }>('evidence.list', { projectId }).catch(() => ({ cards: [] })),
        invokeCore<{ notes?: NoteRow[] }>('notes.list', { projectId }).catch(() => ({ notes: [] })),
        invokeCore<{ terms?: GlossaryRow[] }>('glossary.list', { projectId }).catch(() => ({ terms: [] })),
        invokeCore<{ items?: ExplainHistoryRow[]; history?: ExplainHistoryRow[] }>('explain.history', {
          projectId,
          limit: 20,
        }).catch((): { items?: ExplainHistoryRow[]; history?: ExplainHistoryRow[] } => ({ items: [] })),
      ]);
      const pList = pRes.papers ?? [];
      setPapers(pList);
      if (!selectedPaperId && pList[0]?.id) {
        setSelectedPaperId(pList[0].id);
      }
      setEvidence(eRes.cards ?? []);
      setNotes(nRes.notes ?? []);
      setGlossary(gRes.terms ?? []);
      setExplainHistory(hRes.items ?? hRes.history ?? []);
    } catch (e) {
      setStatus(`加载研读数据失败：${String(e)}`);
    }
  }

  async function loadPaperContext(projectId: string, paper: PaperRow) {
    setPopover(null);
    setPendingRect(null);
    setLastExportPath('');
    // Fetch indexed passages for this paper by searching its title keywords, fallback to abstract
    const querySeed = (paper.title || paper.abstract || 'a').slice(0, 60);
    const [searchRes, annRes] = await Promise.all([
      invokeCore<{ hits?: SearchHit[] }>('search.query', {
        projectId,
        query: querySeed,
        limit: 40,
      }).catch(() => ({ hits: [] })),
      paper.hasPdf
        ? invokeCore<{ annotations?: PaperAnnotation[] }>('papers.annotations', {
            projectId,
            paperId: paper.id,
          }).catch(() => ({ annotations: [] }))
        : Promise.resolve({ annotations: [] }),
    ]);
    const ownPassages = (searchRes.hits ?? []).filter((h) => h.paperId === paper.id);
    setPaperPassages(ownPassages);
    setAnnotations(annRes.annotations ?? []);

    if (paper.hasPdf) {
      try {
        const pdfRes = await desktopApi.readPaperPdf(projectId, paper.id);
        replacePdfUrl(base64ToBlobUrl(pdfRes.base64, 'application/pdf'));
      } catch {
        replacePdfUrl(null);
      }
    } else {
      replacePdfUrl(null);
      if (readerMode === 'pdf') setReaderMode('text');
    }
  }

  async function handleFiles(files: FileList | File[]) {
    if (!project) return;
    const outcomes = await importMultipleBrowserFiles(project.id, files);
    const summary = outcomes.map((o) => o.message).join(' · ');
    setStatus(summary);
    const firstPaperId = outcomes.find((o) => o.paperId)?.paperId;
    await refresh(project.id);
    if (firstPaperId) setSelectedPaperId(firstPaperId);
  }

  function handleProseMouseUp(passageId?: string, fullText?: string) {
    const sel = window.getSelection();
    const raw = sel?.toString().trim() ?? '';
    if (!sel || raw.length < 4 || sel.rangeCount === 0) {
      setPopover(null);
      return;
    }
    const rect = sel.getRangeAt(0).getBoundingClientRect();
    const x = Math.min(Math.max(12, rect.left + rect.width / 2 - 140), window.innerWidth - 360);
    const y = Math.max(48, rect.top - 44);
    setPopover({
      x,
      y,
      text: raw.slice(0, 1200),
      passageId,
      context: fullText?.slice(0, 1200),
    });
  }

  async function createEvidenceFromPopover() {
    if (!project || !popover) return;
    if (!popover.passageId) {
      setStatus('该段尚未同步进原文索引，正在为你同步索引，请稍后再试…');
      await invokeCore('index.sync', { projectId: project.id }).catch(() => {});
      if (selectedPaper) await loadPaperContext(project.id, selectedPaper);
      setPopover(null);
      return;
    }
    try {
      await invokeCore('evidence.create', {
        projectId: project.id,
        passageId: popover.passageId,
        quote: popover.text,
      });
      setPopover(null);
      setInspectorTab('evidence');
      setStatus('已摘录为证据卡（已绑定逐字原文锚点）。');
      await refresh(project.id);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`摘录失败：${String(e)}`);
    }
  }

  function explainFromPopover() {
    if (!popover) return;
    onLaunchCopilot({
      mode: 'explain',
      kind: 'sentence',
      sentence: popover.text,
      context: popover.context,
      paperId: selectedPaper?.id,
      passageId: popover.passageId,
    });
    setPopover(null);
  }

  function noteFromPopover() {
    if (!popover) return;
    setNoteTitle(selectedPaper ? `阅读笔记：${selectedPaper.title.slice(0, 18)}` : '划词笔记');
    setNoteBody((prev) => `${prev ? `${prev}\n\n` : ''}> ${popover.text}\n`);
    setInspectorTab('notes');
    setPopover(null);
  }

  function glossaryFromPopover() {
    if (!popover) return;
    setGlossTerm(popover.text.slice(0, 40));
    setInspectorTab('glossary');
    setPopover(null);
  }

  // Interactive rectangle drawing on PDF overlay
  function normPoint(e: React.MouseEvent<HTMLDivElement>): { x: number; y: number } | null {
    const el = overlayRef.current;
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return {
      x: Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)),
      y: Math.min(1, Math.max(0, (e.clientY - r.top) / r.height)),
    };
  }

  function handleOverlayDown(e: React.MouseEvent<HTMLDivElement>) {
    if (!drawMode) return;
    const pt = normPoint(e);
    if (!pt) return;
    setDragOrigin(pt);
    setDraftRect({ x: pt.x, y: pt.y, w: 0, h: 0 });
  }

  function handleOverlayMove(e: React.MouseEvent<HTMLDivElement>) {
    if (!drawMode || !dragOrigin) return;
    const pt = normPoint(e);
    if (!pt) return;
    setDraftRect({
      x: Math.min(dragOrigin.x, pt.x),
      y: Math.min(dragOrigin.y, pt.y),
      w: Math.abs(pt.x - dragOrigin.x),
      h: Math.abs(pt.y - dragOrigin.y),
    });
  }

  function handleOverlayUp() {
    if (!drawMode || !draftRect) {
      setDragOrigin(null);
      return;
    }
    setDragOrigin(null);
    if (draftRect.w > 0.02 && draftRect.h > 0.015) {
      setPendingRect(draftRect);
    }
    setDraftRect(null);
  }

  async function saveDrawnAnnotation() {
    if (!project || !selectedPaper || !pendingRect) return;
    try {
      const res = await invokeCore<{ annotations?: PaperAnnotation[] }>('papers.saveAnnotation', {
        projectId: project.id,
        paperId: selectedPaper.id,
        annotation: {
          page: pdfPage,
          kind: annKind,
          color: annColor,
          opacity: annKind === 'highlight' ? 0.35 : 0.85,
          rect: pendingRect,
          quote: pendingQuote.trim() || undefined,
          note: pendingNote.trim() || undefined,
        },
      });
      setAnnotations(res.annotations ?? []);
      setPendingRect(null);
      setPendingQuote('');
      setPendingNote('');
      setDrawMode(false);
      setStatus(`已保存第 ${pdfPage} 页真实坐标标注。`);
    } catch (e) {
      setStatus(`保存标注失败：${String(e)}`);
    }
  }

  async function deleteAnnotation(id: string) {
    if (!project || !selectedPaper) return;
    try {
      const res = await invokeCore<{ annotations?: PaperAnnotation[] }>('papers.deleteAnnotation', {
        projectId: project.id,
        paperId: selectedPaper.id,
        id,
      });
      setAnnotations(res.annotations ?? []);
    } catch (e) {
      setStatus(`删除标注失败：${String(e)}`);
    }
  }

  async function exportAnnotatedPdf() {
    if (!project || !selectedPaper) return;
    try {
      const res = await invokeCore<{ path?: string; pages?: number; annotations?: number }>(
        'papers.annotatedPdf',
        {
          projectId: project.id,
          paperId: selectedPaper.id,
          pages: exportPages.trim() || undefined,
          includeNotes: true,
        },
      );
      setLastExportPath(res.path ?? '');
      setStatus(`已导出标注 PDF：${res.pages ?? 0} 页 · ${res.annotations ?? 0} 条标注。`);
    } catch (e) {
      setStatus(`导出失败：${String(e)}`);
    }
  }

  async function searchPassages() {
    if (!project || !query.trim()) return;
    try {
      const res = await invokeCore<{ hits?: SearchHit[] }>('search.query', {
        projectId: project.id,
        query: query.trim(),
        limit: 16,
      });
      setHits(res.hits ?? []);
      setStatus(`检索到 ${res.hits?.length ?? 0} 个段落。`);
    } catch (e) {
      setStatus(`检索失败：${String(e)}`);
    }
  }

  async function revalidateAll() {
    if (!project) return;
    try {
      const res = await invokeCore<{ revalidated?: number; active?: number; stale?: number }>(
        'evidence.revalidateAll',
        { projectId: project.id },
      );
      setStatus(`重验完成：共 ${res.revalidated ?? 0} 条，有效 ${res.active ?? 0}，过期 ${res.stale ?? 0}。`);
      await refresh(project.id);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`重验失败：${String(e)}`);
    }
  }

  async function runPaperAnalysis(paper: PaperRow) {
    if (!project) return;
    try {
      const res = await invokeCore<{ analysis?: PaperAnalysisView }>('analysis.run', {
        projectId: project.id,
        paperId: paper.id,
      });
      setAnalyses((prev) => ({
        ...prev,
        [paper.id]: res.analysis ?? (res as unknown as PaperAnalysisView),
      }));
      setInspectorTab('glossary');
      setStatus(`已完成规则结构化分析：${paper.title}`);
    } catch (e) {
      setStatus(`分析失败：${String(e)}`);
    }
  }

  async function addNote() {
    if (!project || !noteTitle.trim()) return;
    try {
      const created = await invokeCore<{ id?: string }>('notes.create', {
        projectId: project.id,
        title: noteTitle.trim(),
        folder: noteFolder.trim() || undefined,
        body: noteBody.trim(),
        kind: 'note',
      });
      if (created?.id && selectedPaper?.id) {
        await invokeCore('notes.link', {
          projectId: project.id,
          noteId: created.id,
          targetType: 'paper',
          targetId: selectedPaper.id,
        }).catch(() => {});
      }
      setNoteTitle('');
      setNoteFolder('');
      setNoteBody('');
      setStatus('已保存研究笔记。');
      await refresh(project.id);
    } catch (e) {
      setStatus(`保存笔记失败：${String(e)}`);
    }
  }

  async function addGlossary() {
    if (!project || !glossTerm.trim() || !glossDef.trim()) return;
    try {
      await invokeCore('glossary.add', {
        projectId: project.id,
        term: glossTerm.trim(),
        definition: glossDef.trim(),
        aliases: glossAliases.split(/[,，]/).map((s) => s.trim()).filter(Boolean),
      });
      setGlossTerm('');
      setGlossDef('');
      setGlossAliases('');
      setStatus('已加入课题术语表。');
      await refresh(project.id);
    } catch (e) {
      setStatus(`添加术语失败：${String(e)}`);
    }
  }

  async function exportBibtex() {
    if (!project || papers.length === 0) return;
    try {
      const res = await invokeCore<{
        entries?: Array<{ bibtex: string }>;
        bibtex?: string;
        thebibliography?: string;
      }>('papers.bibtex', { projectId: project.id, ids: papers.map((p) => p.id) });
      setBibtexOut(
        res.bibtex ??
          (res.entries?.length
            ? res.entries.map((e) => e.bibtex.trim()).join('\n\n')
            : res.thebibliography ?? ''),
      );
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
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`Zotero 导入失败：${String(e)}`);
    }
  }

  const evidenceCountByPaper = new Map<string, number>();
  for (const c of evidence) {
    if (c.paperId) evidenceCountByPaper.set(c.paperId, (evidenceCountByPaper.get(c.paperId) ?? 0) + 1);
  }

  const pf = paperFilter.trim().toLowerCase();
  const visiblePapers = papers.filter((p) => {
    if (listChip === 'pdf' && !p.hasPdf) return false;
    if (listChip === 'evidence' && !(evidenceCountByPaper.get(p.id) ?? 0)) return false;
    if (!pf) return true;
    return (
      p.title.toLowerCase().includes(pf) ||
      (p.authors ?? []).some((a) => a.toLowerCase().includes(pf)) ||
      (p.venue ?? '').toLowerCase().includes(pf)
    );
  });

  const shownEvidence =
    onlyThisPaperEvidence && selectedPaper
      ? evidence.filter((c) => c.paperId === selectedPaper.id)
      : evidence;

  const pageAnnotations = annotations.filter((a) => a.page === pdfPage);

  return (
    <div
      className={`workbench-shell ${dragOver ? 'dropzone-overlay' : ''}`}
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

      {/* Selection floating micro-toolbar */}
      {popover && (
        <div
          className="selection-popover"
          style={{ left: popover.x, top: popover.y }}
          onMouseDown={(e) => e.preventDefault()}
        >
          <button type="button" onClick={() => void createEvidenceFromPopover()}>★ 摘为证据卡</button>
          <button type="button" onClick={explainFromPopover}>✦ 逐句精讲</button>
          <button type="button" onClick={noteFromPopover}>✎ 记笔记</button>
          <button type="button" onClick={glossaryFromPopover}>⚑ 术语</button>
          <button type="button" onClick={() => setPopover(null)} className="opacity-65">×</button>
        </div>
      )}

      {/* Left Pane: Paper & Material Directory */}
      <aside className={`${leftCollapsed ? 'w-10' : 'w-[268px]'} shrink-0 workbench-pane transition-[width] duration-150`}>
        <div className="p-2.5 border-b border-[#E2E8F0] space-y-2 shrink-0">
          <div className="flex items-center justify-between gap-1">
            {!leftCollapsed && (
              <span className="text-[11px] font-bold tracking-wider text-[#64748B]">
                文献目录 ({papers.length})
              </span>
            )}
            <button
              type="button"
              className="btn-ghost py-0.5 px-1.5 ml-auto"
              onClick={() => setLeftCollapsed((v) => !v)}
              title={leftCollapsed ? '展开文献栏' : '折叠文献栏'}
            >
              {leftCollapsed ? '»' : '«'}
            </button>
          </div>
          {!leftCollapsed && (
            <>
              <button
                type="button"
                disabled={!project}
                onClick={() => fileInputRef.current?.click()}
                className="w-full py-2 px-2 rounded-lg border border-dashed border-[#94A3B8] hover:border-[#0D9488] bg-[#F8FAFC] hover:bg-[#F0FDFA] text-[11.5px] font-medium text-[#334155] cursor-pointer transition-colors"
              >
                + 选择或拖入 PDF / RIS / DOCX
              </button>
              <input
                className="input-field text-xs py-1"
                value={paperFilter}
                onChange={(e) => setPaperFilter(e.target.value)}
                placeholder="筛选标题 / 作者 / 期刊…"
              />
              <div className="flex gap-1 text-[10.5px]">
                {([
                  ['all', '全部'],
                  ['pdf', '有 PDF'],
                  ['evidence', '已摘证'],
                ] as const).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    onClick={() => setListChip(id)}
                    className={`px-2 py-0.5 rounded-full font-semibold cursor-pointer ${
                      listChip === id ? 'bg-[#0D9488] text-white' : 'bg-[#F1F5F9] text-[#475569]'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
            </>
          )}
        </div>

        {!leftCollapsed && (
          <>
            <div className="flex-1 overflow-y-auto p-2 space-y-1">
              {visiblePapers.map((p) => {
                const evCount = evidenceCountByPaper.get(p.id) ?? 0;
                const active = selectedPaper?.id === p.id;
                return (
                  <div
                    key={p.id}
                    onClick={() => setSelectedPaperId(p.id)}
                    className={`reference-row ${active ? 'reference-row-active' : ''}`}
                  >
                    <div className="text-[12.5px] font-semibold text-[#0F172A] line-clamp-2 leading-snug">
                      {p.title}
                    </div>
                    <div className="mt-1 flex items-center gap-1.5 text-[10.5px] text-[#64748B]">
                      <span className="truncate">{p.year || '—'} · {(p.authors ?? [])[0] || '未知'}</span>
                      <div className="ml-auto flex gap-1 shrink-0">
                        {p.hasPdf && <span className="px-1 rounded bg-[#D1FAE5] text-[#047857] font-mono-code text-[9.5px]">PDF</span>}
                        {evCount > 0 && <span className="px-1 rounded bg-[#FEF3C7] text-[#92400E] font-mono-code text-[9.5px]">{evCount}证</span>}
                      </div>
                    </div>
                  </div>
                );
              })}
              {visiblePapers.length === 0 && (
                <div className="py-10 px-3 text-center text-xs text-[#64748B]">暂无匹配文献</div>
              )}
            </div>

            <div className="p-2 border-t border-[#E2E8F0] flex items-center justify-between gap-1 text-[11px] shrink-0">
              <button type="button" className="btn-ghost py-1 px-2" disabled={!project} onClick={() => setShowZotero(true)}>
                粘贴 Zotero
              </button>
              <button type="button" className="btn-ghost py-1 px-2" disabled={!project} onClick={() => void exportBibtex()}>
                导出 BibTeX
              </button>
            </div>
          </>
        )}
      </aside>

      {/* Center Pane: Immersive Reader Canvas */}
      <section className="flex-1 min-w-0 flex flex-col min-h-0 bg-[#F8FAFC]">
        {status && (
          <div className="mx-4 mt-2.5 px-3 py-1.5 rounded-lg bg-[#F0FDFA] border border-[#99F6E4] text-[#0F766E] text-xs flex justify-between items-center shrink-0">
            <span className="truncate">{status}</span>
            <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
          </div>
        )}

        {selectedPaper ? (
          <>
            <div className="px-5 py-3 border-b border-[#E2E8F0] bg-white flex flex-wrap items-center justify-between gap-3 shrink-0">
              <div className="min-w-0 flex-1">
                <h1 className="text-[15px] font-bold text-[#0F172A] truncate">{selectedPaper.title}</h1>
                <div className="text-[11.5px] text-[#64748B] truncate">
                  {(selectedPaper.authors ?? []).slice(0, 4).join(', ')}
                  {selectedPaper.year ? ` · ${selectedPaper.year}` : ''}
                  {selectedPaper.venue ? ` · ${selectedPaper.venue}` : ''}
                  {selectedPaper.doi ? ` · ${selectedPaper.doi}` : ''}
                </div>
              </div>
              <div className="flex items-center gap-2 shrink-0">
                <div className="tab-bar">
                  <button
                    type="button"
                    onClick={() => setReaderMode('text')}
                    className={`tab-pill ${readerMode === 'text' ? 'tab-pill-active' : ''}`}
                  >
                    原文划词精读
                  </button>
                  <button
                    type="button"
                    disabled={!selectedPaper.hasPdf}
                    onClick={() => setReaderMode('pdf')}
                    className={`tab-pill ${readerMode === 'pdf' ? 'tab-pill-active' : ''} disabled:opacity-40`}
                  >
                    PDF 框选标注
                  </button>
                </div>
                <button
                  type="button"
                  className="btn-secondary text-[11px] py-1 px-2.5"
                  onClick={() => void runPaperAnalysis(selectedPaper)}
                >
                  结构化分析
                </button>
              </div>
            </div>

            {readerMode === 'text' ? (
              <div className="flex-1 overflow-y-auto px-8 py-6 flex justify-center">
                <div className="w-full max-w-[72ch] space-y-5">
                  <div className="text-[11px] text-[#64748B] flex items-center justify-between gap-2">
                    <span>提示：在下方任意段落中<strong>划选 ≥4 个字符</strong>，即可弹出「摘证 / 精讲 / 记笔记 / 术语」微工具条。</span>
                    <button
                      type="button"
                      className="text-[#0F766E] hover:underline cursor-pointer shrink-0"
                      onClick={() =>
                        project &&
                        void invokeCore('index.sync', { projectId: project.id })
                          .then(() => loadPaperContext(project.id, selectedPaper))
                          .then(() => setStatus('已完成原文段落索引同步。'))
                      }
                    >
                      同步索引
                    </button>
                  </div>

                  {paperPassages.length > 0 ? (
                    paperPassages.map((ps, idx) => {
                      const isHit =
                        (highlightPassageId && ps.passageId === highlightPassageId) ||
                        (highlightQuote && ps.text.includes(highlightQuote.slice(0, 32)));
                      return (
                        <article
                          key={ps.passageId}
                          onMouseUp={() => handleProseMouseUp(ps.passageId, ps.text)}
                          className={`rounded-xl bg-white border p-5 space-y-2 transition-colors ${
                            isHit ? 'border-[#D97706] pulse-highlight' : 'border-[#E2E8F0]'
                          }`}
                        >
                          <div className="flex items-center justify-between text-[10.5px] font-mono-code text-[#64748B]">
                            <span>¶{idx + 1} · {ps.sourceType === 'fulltext' ? '全文段落' : '摘要段落'}</span>
                            <button
                              type="button"
                              className="text-[#4F46E5] hover:underline cursor-pointer font-sans font-semibold"
                              onClick={() =>
                                onLaunchCopilot({
                                  mode: 'explain',
                                  kind: 'sentence',
                                  sentence: ps.text.slice(0, 800),
                                  paperId: selectedPaper.id,
                                  passageId: ps.passageId,
                                })
                              }
                            >
                              ✦ 精讲此段
                            </button>
                          </div>
                          <p className="reading-prose">{ps.text}</p>
                        </article>
                      );
                    })
                  ) : (
                    <article
                      onMouseUp={() => handleProseMouseUp(undefined, selectedPaper.abstract)}
                      className="rounded-xl bg-white border border-[#E2E8F0] p-6 space-y-3"
                    >
                      <div className="text-[11px] font-semibold text-[#64748B]">题录摘要（点击右上角「同步索引」以启用字面摘证）</div>
                      <p className="reading-prose">{selectedPaper.abstract || '该文献暂无摘要文本。可拖入对应 PDF 文件或粘贴补充材料。'}</p>
                    </article>
                  )}
                </div>
              </div>
            ) : (
              <div className="flex-1 min-h-0 flex flex-col">
                {/* Compact PDF annotation toolbar */}
                <div className="px-4 py-2 border-b border-[#E2E8F0] bg-[#F1F5F9] flex flex-wrap items-center gap-2 text-xs shrink-0">
                  <label className="flex items-center gap-1 text-[#475569]">
                    页码
                    <input
                      type="number"
                      min={1}
                      className="input-field w-14 py-0.5 px-1.5 text-xs font-mono-code"
                      value={pdfPage}
                      onChange={(e) => setPdfPage(Math.max(1, Number(e.target.value) || 1))}
                    />
                  </label>
                  <button
                    type="button"
                    className={`px-2.5 py-1 rounded-md font-semibold cursor-pointer border ${
                      drawMode
                        ? 'bg-[#0D9488] border-[#0D9488] text-white'
                        : 'bg-white border-[#CBD5E1] text-[#334155]'
                    }`}
                    onClick={() => setDrawMode((v) => !v)}
                  >
                    {drawMode ? '框选中（在页面拖出矩形）' : '开启框选标注'}
                  </button>
                  <select
                    className="input-field w-24 py-0.5 text-xs"
                    value={annKind}
                    onChange={(e) => setAnnKind(e.target.value as 'highlight' | 'note' | 'rect')}
                  >
                    <option value="highlight">高亮框</option>
                    <option value="rect">矩形框</option>
                    <option value="note">备注锚</option>
                  </select>
                  <div className="flex items-center gap-1">
                    {ANN_COLORS.map((c) => (
                      <button
                        key={c.hex}
                        type="button"
                        title={c.name}
                        onClick={() => setAnnColor(c.hex)}
                        className={`w-4 h-4 rounded-full cursor-pointer border-2 ${
                          annColor === c.hex ? 'border-[#0F172A]' : 'border-transparent'
                        }`}
                        style={{ backgroundColor: c.hex }}
                      />
                    ))}
                  </div>
                  <div className="ml-auto flex items-center gap-1.5">
                    <input
                      className="input-field w-28 py-0.5 text-[11px] font-mono-code"
                      value={exportPages}
                      onChange={(e) => setExportPages(e.target.value)}
                      placeholder="导出页如 1,3-5"
                    />
                    <button type="button" className="btn-secondary text-[11px] py-1 px-2" onClick={() => void exportAnnotatedPdf()}>
                      导出标注 PDF
                    </button>
                    {lastExportPath && (
                      <button type="button" className="btn-ghost text-[#0F766E] py-1 px-2" onClick={() => void desktopApi.revealFile(lastExportPath)}>
                        定位
                      </button>
                    )}
                  </div>
                </div>

                {/* PDF frame + interactive bbox overlay */}
                <div className="flex-1 min-h-0 relative bg-[#334155]">
                  {pdfBlobUrl ? (
                    <iframe
                      key={`${selectedPaper.id}-${pdfPage}`}
                      title="PDF 阅读器"
                      src={`${pdfBlobUrl}#page=${pdfPage}`}
                      className="w-full h-full border-0 bg-white"
                    />
                  ) : (
                    <div className="w-full h-full flex items-center justify-center text-xs text-white/80">
                      正在加载 PDF…
                    </div>
                  )}

                  {/* Render saved bbox annotations & interactive drawing canvas */}
                  <div
                    ref={overlayRef}
                    onMouseDown={handleOverlayDown}
                    onMouseMove={handleOverlayMove}
                    onMouseUp={handleOverlayUp}
                    className={`absolute inset-0 ${drawMode ? 'cursor-crosshair bg-[#0F172A]/10' : 'pointer-events-none'}`}
                  >
                    {pageAnnotations.map((a) =>
                      a.rect ? (
                        <div
                          key={a.id}
                          title={a.note || a.quote || `P${a.page} 标注`}
                          style={{
                            position: 'absolute',
                            left: `${a.rect.x * 100}%`,
                            top: `${a.rect.y * 100}%`,
                            width: `${a.rect.w * 100}%`,
                            height: `${a.rect.h * 100}%`,
                            border: `2px solid ${a.color}`,
                            backgroundColor: `${a.color}33`,
                          }}
                        />
                      ) : null,
                    )}
                    {draftRect && (
                      <div
                        style={{
                          position: 'absolute',
                          left: `${draftRect.x * 100}%`,
                          top: `${draftRect.y * 100}%`,
                          width: `${draftRect.w * 100}%`,
                          height: `${draftRect.h * 100}%`,
                          border: `2px dashed ${annColor}`,
                          backgroundColor: `${annColor}33`,
                        }}
                      />
                    )}
                  </div>

                  {pendingRect && (
                    <div className="absolute bottom-4 right-4 w-72 rounded-xl bg-white border border-[#CBD5E1] shadow-2xl p-3 space-y-2 text-xs z-20">
                      <div className="font-bold text-[#0F172A]">保存第 {pdfPage} 页标注框</div>
                      <input
                        className="input-field text-xs"
                        value={pendingQuote}
                        onChange={(e) => setPendingQuote(e.target.value)}
                        placeholder="框内原文摘录（可选）"
                      />
                      <input
                        className="input-field text-xs"
                        value={pendingNote}
                        onChange={(e) => setPendingNote(e.target.value)}
                        placeholder="批注备注（可选）"
                      />
                      <div className="flex justify-end gap-1.5">
                        <button type="button" className="btn-secondary text-[11px] py-1 px-2" onClick={() => setPendingRect(null)}>
                          取消
                        </button>
                        <button type="button" className="btn-primary text-[11px] py-1 px-2.5" onClick={() => void saveDrawnAnnotation()}>
                          保存标注
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              </div>
            )}
          </>
        ) : (
          <div className="flex-1 flex flex-col items-center justify-center p-8 text-center space-y-3">
            <div className="text-base font-bold text-[#0F172A]">选择一篇文献开始沉浸精读</div>
            <p className="text-xs text-[#64748B] max-w-md leading-relaxed">
              可直接把 PDF、DOCX、RIS、BibTeX 或 Zotero JSON 文件拖入左侧窗口。阅读中划选任意文字即可一键摘证、精讲、记笔记或录入术语。
            </p>
            <button type="button" className="btn-primary text-xs" disabled={!project} onClick={() => fileInputRef.current?.click()}>
              选择本地文件导入
            </button>
          </div>
        )}
      </section>

      {/* Right Pane: Contextual Inspector */}
      <aside className="w-[336px] shrink-0 workbench-inspector">
        <div className="px-2 py-2 border-b border-[#E2E8F0] grid grid-cols-4 gap-1 bg-[#F8FAFC] shrink-0">
          {([
            ['evidence', '证据标注'],
            ['search', '全库检索'],
            ['notes', '笔记'],
            ['glossary', '术语分析'],
          ] as Array<[InspectorTab, string]>).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => setInspectorTab(id)}
              className={`icon-rail-tab ${inspectorTab === id ? 'icon-rail-tab-active' : ''}`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex-1 overflow-y-auto p-3 space-y-3 text-xs">
          {inspectorTab === 'evidence' && (
            <>
              <div className="flex items-center justify-between gap-2">
                <label className="flex items-center gap-1.5 text-[11px] text-[#475569] cursor-pointer">
                  <input
                    type="checkbox"
                    checked={onlyThisPaperEvidence}
                    onChange={(e) => setOnlyThisPaperEvidence(e.target.checked)}
                  />
                  仅看当前文献 ({shownEvidence.length})
                </label>
                <button type="button" className="btn-secondary text-[10.5px] py-0.5 px-2" disabled={!project} onClick={() => void revalidateAll()}>
                  批量重验
                </button>
              </div>

              <div className="space-y-2">
                {shownEvidence.map((c) => (
                  <div
                    key={c.id}
                    onClick={() => {
                      if (c.paperId) setSelectedPaperId(c.paperId);
                      if (c.passageId) setHighlightPassageId(c.passageId);
                      if (c.quote) setHighlightQuote(c.quote);
                      if (c.page) {
                        setPdfPage(c.page);
                        setReaderMode('pdf');
                      } else {
                        setReaderMode('text');
                      }
                    }}
                    className={`cursor-pointer space-y-1.5 ${
                      c.status === 'stale' ? 'evidence-card-stale' : 'evidence-card'
                    }`}
                  >
                    <div className="flex items-center justify-between gap-1 text-[10.5px]">
                      <span className="font-semibold text-[#92400E] truncate">{c.paperTitle || '来源文献'}</span>
                      <div className="flex items-center gap-1.5 shrink-0">
                        <span className={`badge ${c.status === 'stale' ? 'badge-red' : 'badge-green'}`}>
                          {c.status === 'stale' ? '待重验' : '有效'}
                        </span>
                        <button
                          type="button"
                          className="text-[#DC2626] cursor-pointer"
                          onClick={(e) => {
                            e.stopPropagation();
                            if (!project) return;
                            void invokeCore('evidence.delete', { projectId: project.id, id: c.id }).then(() => refresh(project.id));
                          }}
                        >
                          删
                        </button>
                      </div>
                    </div>
                    <div className="text-[#0F172A] leading-relaxed line-clamp-4">{c.quote}</div>
                  </div>
                ))}
                {shownEvidence.length === 0 && (
                  <div className="py-6 text-center text-[#64748B]">在中间阅读区划选文字即可摘录为证据卡。</div>
                )}
              </div>

              {selectedPaper?.hasPdf && (
                <div className="pt-3 border-t border-[#E2E8F0] space-y-2">
                  <div className="font-semibold text-[#0F172A]">本文 PDF 标注 ({annotations.length})</div>
                  {annotations.map((a) => (
                    <div
                      key={a.id}
                      onClick={() => {
                        setPdfPage(a.page);
                        setReaderMode('pdf');
                      }}
                      className="p-2 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] flex items-start justify-between gap-2 cursor-pointer"
                    >
                      <div className="min-w-0">
                        <div className="font-mono-code text-[10.5px] flex items-center gap-1.5">
                          <span className="w-2 h-2 rounded-full inline-block" style={{ backgroundColor: a.color }} />
                          P{a.page} · {a.kind}
                        </div>
                        {(a.note || a.quote) && <div className="text-[#334155] mt-0.5 line-clamp-2">{a.note || a.quote}</div>}
                      </div>
                      <button
                        type="button"
                        className="text-[#DC2626] text-[10.5px] cursor-pointer shrink-0"
                        onClick={(e) => {
                          e.stopPropagation();
                          void deleteAnnotation(a.id);
                        }}
                      >
                        删
                      </button>
                    </div>
                  ))}
                  {annotations.length === 0 && <div className="text-[#64748B]">切换至「PDF 框选标注」即可拖拽标框。</div>}
                </div>
              )}
            </>
          )}

          {inspectorTab === 'search' && (
            <div className="space-y-3">
              <div className="flex gap-1.5">
                <input
                  ref={searchInputRef}
                  className="input-field text-xs py-1.5"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="检索全课题段落… (Ctrl+L)"
                  onKeyDown={(e) => e.key === 'Enter' && void searchPassages()}
                />
                <button type="button" className="btn-primary text-xs py-1 px-2.5 shrink-0" disabled={!project} onClick={() => void searchPassages()}>
                  检索
                </button>
              </div>
              <div className="space-y-2">
                {hits.map((h) => (
                  <div key={h.passageId} className="p-2.5 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1.5">
                    <div className="text-[10.5px] text-[#64748B] truncate">
                      {papers.find((p) => p.id === h.paperId)?.title || h.passageId}
                    </div>
                    <div className="text-[#0F172A] leading-relaxed line-clamp-4">{h.text}</div>
                    <div className="flex gap-1.5 pt-1">
                      <button
                        type="button"
                        className="btn-secondary text-[10.5px] py-0.5 px-2"
                        onClick={() => {
                          if (!project) return;
                          void invokeCore('evidence.create', {
                            projectId: project.id,
                            passageId: h.passageId,
                            quote: h.text.trim(),
                          }).then(() => {
                            setStatus('已摘为证据卡。');
                            return refresh(project.id);
                          });
                        }}
                      >
                        摘为证据
                      </button>
                      <button
                        type="button"
                        className="btn-ghost text-[10.5px] py-0.5 px-1.5 text-[#4F46E5]"
                        onClick={() =>
                          onLaunchCopilot({
                            mode: 'explain',
                            kind: 'sentence',
                            sentence: h.text.slice(0, 800),
                            paperId: h.paperId,
                            passageId: h.passageId,
                          })
                        }
                      >
                        精讲
                      </button>
                      {h.paperId && (
                        <button
                          type="button"
                          className="btn-ghost text-[10.5px] py-0.5 px-1.5 text-[#0F766E] ml-auto"
                          onClick={() => {
                            setSelectedPaperId(h.paperId!);
                            setHighlightPassageId(h.passageId);
                            setReaderMode('text');
                          }}
                        >
                          打开原文
                        </button>
                      )}
                    </div>
                  </div>
                ))}
                {hits.length === 0 && <div className="py-6 text-center text-[#64748B]">输入关键词跨文献检索原文段落。</div>}
              </div>
            </div>
          )}

          {inspectorTab === 'notes' && (
            <div className="space-y-3">
              <div className="p-2.5 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-2">
                <input className="input-field text-xs py-1" value={noteTitle} onChange={(e) => setNoteTitle(e.target.value)} placeholder="笔记标题" />
                <input className="input-field text-xs py-1" value={noteFolder} onChange={(e) => setNoteFolder(e.target.value)} placeholder="分类文件夹（可选）" />
                <textarea className="input-field text-xs min-h-[84px]" value={noteBody} onChange={(e) => setNoteBody(e.target.value)} placeholder="记录想法或摘录（自动关联当前文献）…" />
                <button type="button" className="btn-primary text-xs py-1 w-full" disabled={!project || !noteTitle.trim()} onClick={() => void addNote()}>
                  保存笔记
                </button>
              </div>
              <div className="space-y-2">
                {notes.map((n) => (
                  <article key={n.id} className="p-2.5 rounded-lg bg-white border border-[#E2E8F0] space-y-1">
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-semibold text-[#0F172A] truncate">{n.title}</span>
                      <button
                        type="button"
                        className="text-[#DC2626] text-[10.5px] cursor-pointer shrink-0"
                        onClick={() => project && void invokeCore('notes.delete', { projectId: project.id, id: n.id }).then(() => refresh(project.id))}
                      >
                        删
                      </button>
                    </div>
                    {n.folder && <span className="badge badge-slate">{n.folder}</span>}
                    {n.body && <p className="text-[#334155] whitespace-pre-wrap leading-relaxed">{n.body}</p>}
                  </article>
                ))}
              </div>
            </div>
          )}

          {inspectorTab === 'glossary' && (
            <div className="space-y-4">
              {selectedPaper && analyses[selectedPaper.id] && (
                <div className="p-3 rounded-lg bg-[#F0FDFA] border border-[#99F6E4] space-y-1.5">
                  <div className="font-bold text-[#0F766E]">本文结构化分析</div>
                  <div className="flex flex-wrap gap-1">
                    <span className="badge badge-indigo">设计: {analyses[selectedPaper.id].design ?? '—'}</span>
                    <span className="badge badge-teal">倾向: {analyses[selectedPaper.id].stance ?? '—'}</span>
                    <span className="badge badge-amber">证据: {analyses[selectedPaper.id].evidence ?? '—'}</span>
                  </div>
                  {(analyses[selectedPaper.id].missing ?? []).length > 0 && (
                    <div className="text-[11px] text-[#475569]">待补充：{analyses[selectedPaper.id].missing!.join('、')}</div>
                  )}
                </div>
              )}

              <div className="p-2.5 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-2">
                <div className="font-semibold text-[#0F172A]">新增课题术语</div>
                <input className="input-field text-xs py-1" value={glossTerm} onChange={(e) => setGlossTerm(e.target.value)} placeholder="术语名称" />
                <input className="input-field text-xs py-1" value={glossAliases} onChange={(e) => setGlossAliases(e.target.value)} placeholder="别名 / 缩写（逗号分隔）" />
                <textarea className="input-field text-xs min-h-[60px]" value={glossDef} onChange={(e) => setGlossDef(e.target.value)} placeholder="定义与适用说明…" />
                <button type="button" className="btn-primary text-xs py-1 w-full" disabled={!project || !glossTerm.trim() || !glossDef.trim()} onClick={() => void addGlossary()}>
                  加入术语表
                </button>
              </div>

              <ul className="divide-y divide-[#E2E8F0]">
                {glossary.map((g) => (
                  <li key={g.id} className="py-2 flex items-start justify-between gap-2">
                    <div>
                      <div className="font-semibold text-[#0F172A]">
                        {g.term}
                        {(g.aliases ?? []).length > 0 && (
                          <span className="ml-1 font-normal text-[#64748B]">({g.aliases!.join('/')})</span>
                        )}
                      </div>
                      <div className="text-[#475569] mt-0.5">{g.definition}</div>
                    </div>
                    <button
                      type="button"
                      className="text-[#DC2626] text-[10.5px] cursor-pointer shrink-0"
                      onClick={() => project && void invokeCore('glossary.delete', { projectId: project.id, id: g.id }).then(() => refresh(project.id))}
                    >
                      删
                    </button>
                  </li>
                ))}
              </ul>

              {explainHistory.length > 0 && (
                <div className="pt-2 border-t border-[#E2E8F0] space-y-1.5">
                  <div className="font-semibold text-[#0F172A]">近期精讲记录 ({explainHistory.length})</div>
                  {explainHistory.slice(0, 6).map((h) => (
                    <button
                      key={h.id}
                      type="button"
                      onClick={() =>
                        onLaunchCopilot({
                          mode: 'explain',
                          sentence: h.sentence || '',
                          kind: (h.kind as CopilotLaunchRequest['kind']) || 'sentence',
                        })
                      }
                      className="w-full text-left p-2 rounded-lg bg-[#EEF2FF]/60 border border-[#C7D2FE] hover:bg-[#E0E7FF] cursor-pointer"
                    >
                      <div className="text-[#312E81] line-clamp-2">{h.sentence || '精讲条目'}</div>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      </aside>

      {/* Zotero paste modal */}
      {showZotero && (
        <div className="fixed inset-0 z-50 bg-[#0F172A]/45 flex items-center justify-center p-4" onClick={() => setShowZotero(false)}>
          <div className="w-full max-w-lg bg-white rounded-2xl border border-[#CBD5E1] shadow-xl p-5 space-y-3" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-bold text-[#0F172A]">导入 Zotero CSL-JSON</h3>
            <textarea
              className="input-field font-mono-code text-xs min-h-[140px]"
              value={zoteroJson}
              onChange={(e) => setZoteroJson(e.target.value)}
              placeholder='粘贴 CSL-JSON 数组…'
            />
            <div className="flex justify-end gap-2">
              <button type="button" className="btn-secondary text-xs" onClick={() => setShowZotero(false)}>取消</button>
              <button type="button" className="btn-primary text-xs" onClick={() => void importZotero()}>确认导入</button>
            </div>
          </div>
        </div>
      )}

      {/* BibTeX modal */}
      {bibtexOut && (
        <div className="fixed inset-0 z-50 bg-[#0F172A]/45 flex items-center justify-center p-4" onClick={() => setBibtexOut('')}>
          <div className="w-full max-w-2xl bg-white rounded-2xl border border-[#CBD5E1] shadow-xl p-5 space-y-3" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-[#0F172A]">课题 BibTeX 导出</h3>
              <div className="flex gap-2">
                <button
                  type="button"
                  className="btn-primary text-xs py-1"
                  onClick={() => {
                    void navigator.clipboard?.writeText(bibtexOut);
                    setStatus('已复制 BibTeX。');
                  }}
                >
                  复制全部
                </button>
                <button type="button" className="btn-secondary text-xs py-1" onClick={() => setBibtexOut('')}>关闭</button>
              </div>
            </div>
            <pre className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-[11px] font-mono-code max-h-96 overflow-auto whitespace-pre-wrap text-[#0F172A]">
              {bibtexOut}
            </pre>
          </div>
        </div>
      )}
    </div>
  );
}
