import { useEffect, useMemo, useRef, useState } from 'react';
import { base64ToBlobUrl, desktopApi, invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';
import type { CopilotLaunchRequest, WorkspaceTarget } from '../lib/workbench';

type LeftTab = 'outline' | 'materials';
type CanvasMode = 'write' | 'preview' | 'bilingual';
type InspectorTab = 'problems' | 'suggestions' | 'refs' | 'export';

interface DraftSummary {
  id: string;
  title?: string;
}

interface DocSection {
  key?: string;
  sectionKey?: string;
  title?: string;
  content?: string;
}

interface DocumentView {
  draftId?: string;
  title?: string;
  revision?: number;
  sections?: DocSection[];
}

interface DraftTemplate {
  id: string;
  name?: string;
  language?: string;
  description?: string;
  latexSource?: string;
  sectionTitles?: string[];
}

interface DraftVersion {
  id: string;
  label?: string;
  wordCount?: number;
  createdAt?: string;
}

interface EvidenceCard {
  id: string;
  paperId?: string;
  passageId?: string;
  quote: string;
  paperTitle?: string;
}

interface PaperRow {
  id: string;
  title: string;
  authors?: string[];
  year?: number | null;
}

interface DataBindingRow {
  id: string;
  targetAnchor: string;
  artifactPath: string;
  boundValue: string;
  status: string;
}

interface SuggestionRow {
  id: string;
  sectionKey: string;
  blockIndex: number;
  originalText: string;
  proposedText: string;
  rationale: string;
  status: string;
}

interface DiffHunk {
  index: number;
  kind: string;
  oldText?: string;
  newText?: string;
  text?: string;
}

interface ReviewFinding {
  fingerprint: string;
  severity: string;
  category: string;
  title: string;
  anchor?: {
    sectionKey?: string;
    sectionTitle?: string;
    paragraphIndex?: number;
  };
  observation: string;
}

interface DiagnosticItem {
  kind?: string;
  severity?: string;
  blockIndex?: number;
  message?: string;
  hint?: string;
}

interface BilingualRow {
  sectionKey: string;
  blockIndex: number;
  sourceText: string;
  translatedText: string;
  status: string;
  issues?: string[];
}

function buildLatexFromDocument(doc: DocumentView | null): string {
  if (!doc) return '\\documentclass{article}\n\\begin{document}\n\\end{document}\n';
  const body = (doc.sections ?? [])
    .map((s) => `\\section{${s.title || s.sectionKey || 'Section'}}\n${(s.content || '').trim()}\n`)
    .join('\n');
  return `\\documentclass[UTF8]{ctexart}\n\\title{${doc.title || 'SciArk Draft'}}\n\\begin{document}\n\\maketitle\n\n${body}\\end{document}\n`;
}

export function DraftStation({
  project,
  target,
  onNavigateTarget,
  onLaunchCopilot,
}: {
  project: ProjectSummary | null;
  target: Extract<WorkspaceTarget, { station: 'draft' }> | null;
  onNavigateTarget: (next: WorkspaceTarget) => void;
  onLaunchCopilot: (req: CopilotLaunchRequest) => void;
}) {
  const [leftTab, setLeftTab] = useState<LeftTab>('outline');
  const [canvasMode, setCanvasMode] = useState<CanvasMode>('write');
  const [inspectorTab, setInspectorTab] = useState<InspectorTab>('problems');
  const [leftCollapsed, setLeftCollapsed] = useState(false);

  const [drafts, setDrafts] = useState<DraftSummary[]>([]);
  const [selectedDraftId, setSelectedDraftId] = useState('');
  const [doc, setDoc] = useState<DocumentView | null>(null);
  const [selectedSectionKey, setSelectedSectionKey] = useState('');
  const [editorText, setEditorText] = useState('');
  const [saveState, setSaveState] = useState<'saved' | 'dirty' | 'saving' | 'conflict'>('saved');
  const [highlightedBlock, setHighlightedBlock] = useState<number | null>(null);

  // Materials sidebar
  const [evidence, setEvidence] = useState<EvidenceCard[]>([]);
  const [papers, setPapers] = useState<PaperRow[]>([]);
  const [bindings, setBindings] = useState<DataBindingRow[]>([]);
  const [matFilter, setMatFilter] = useState('');

  // Problems inspector
  const [reviewFindings, setReviewFindings] = useState<ReviewFinding[]>([]);
  const [diagnostics, setDiagnostics] = useState<DiagnosticItem[]>([]);
  const [lintFindings, setLintFindings] = useState<Array<{ severity: string; line: number; rule: string; detail?: string; message?: string }>>([]);

  // Suggestions & Diff
  const [suggestions, setSuggestions] = useState<SuggestionRow[]>([]);
  const [diffTarget, setDiffTarget] = useState<SuggestionRow | null>(null);
  const [diffHunks, setDiffHunks] = useState<DiffHunk[]>([]);
  const [selectedHunks, setSelectedHunks] = useState<number[]>([]);

  // Preview (derived single source of truth)
  const [previewKind, setPreviewKind] = useState<'latex' | 'typst'>('latex');
  const [customSourceMode, setCustomSourceMode] = useState(false);
  const [customLatex, setCustomLatex] = useState('');
  const [typstOut, setTypstOut] = useState('');
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [compileLog, setCompileLog] = useState('');
  const [compileBusy, setCompileBusy] = useState(false);
  const previewRef = useRef<string | null>(null);

  // Bilingual
  const [bilingualLang, setBilingualLang] = useState('en');
  const [bilingualItems, setBilingualItems] = useState<BilingualRow[]>([]);
  const [translationDrafts, setTranslationDrafts] = useState<Record<string, string>>({});

  // References
  const [style, setStyle] = useState('gb-t-7714-2015-numeric');
  const [refsOut, setRefsOut] = useState('');

  // Export & Letters
  const [exportRecords, setExportRecords] = useState<Array<{ format: string; path: string }>>([]);
  const [letterKind, setLetterKind] = useState<'cover' | 'rebuttal'>('cover');
  const [letterJournal, setLetterJournal] = useState('Nature');
  const [letterOut, setLetterOut] = useState('');

  // History / Templates / Git drawer
  const [historyDrawerOpen, setHistoryDrawerOpen] = useState(false);
  const [templates, setTemplates] = useState<DraftTemplate[]>([]);
  const [versions, setVersions] = useState<DraftVersion[]>([]);
  const [snapLabel, setSnapLabel] = useState('');
  const [vcsStatus, setVcsStatus] = useState<Record<string, unknown> | null>(null);
  const [vcsLog, setVcsLog] = useState<Array<{ hash?: string; shortHash?: string; message?: string; at?: string }>>([]);
  const [commitMsg, setCommitMsg] = useState('');

  const [status, setStatus] = useState('');
  const editorRef = useRef<HTMLTextAreaElement>(null);
  const autosaveTimerRef = useRef<number | null>(null);

  const derivedLatex = useMemo(() => buildLatexFromDocument(doc), [doc]);
  const activeLatex = customSourceMode ? customLatex : derivedLatex;

  useShortcuts([
    { key: '1', alt: true, handler: () => setInspectorTab('problems') },
    { key: '2', alt: true, handler: () => setInspectorTab('suggestions') },
    { key: '3', alt: true, handler: () => setInspectorTab('refs') },
    { key: '4', alt: true, handler: () => setInspectorTab('export') },
    {
      key: 's',
      ctrl: true,
      handler: () => {
        if (project && selectedDraftId && selectedSectionKey) void saveSection(false);
      },
    },
    {
      key: 'b',
      ctrl: true,
      shift: true,
      handler: () => {
        setCanvasMode('preview');
        if (!compileBusy) void compileLatex();
      },
    },
  ]);

  function replacePreviewUrl(next: string | null) {
    if (previewRef.current) URL.revokeObjectURL(previewRef.current);
    previewRef.current = next;
    setPreviewUrl(next);
  }

  useEffect(() => () => {
    if (previewRef.current) URL.revokeObjectURL(previewRef.current);
    if (autosaveTimerRef.current) window.clearTimeout(autosaveTimerRef.current);
  }, []);

  useEffect(() => {
    void invokeCore<{ templates?: DraftTemplate[] }>('drafts.templates')
      .then((res) => setTemplates(res.templates ?? []))
      .catch(() => {});
  }, []);

  useEffect(() => {
    setDiffTarget(null);
    setHighlightedBlock(null);
    setRefsOut('');
    setLetterOut('');
    if (project?.id) {
      void loadProjectContext(project.id);
    } else {
      setDrafts([]);
      setDoc(null);
      setEditorText('');
    }
  }, [project?.id]);

  // Handle cross-station deep link
  useEffect(() => {
    if (!target) return;
    if (target.inspectorTab) setInspectorTab(target.inspectorTab);
    if (target.canvasMode) setCanvasMode(target.canvasMode);
    if (target.draftId && project?.id && target.draftId !== selectedDraftId) {
      setSelectedDraftId(target.draftId);
      void loadDocument(project.id, target.draftId, target.sectionKey);
    } else if (target.sectionKey && doc) {
      const found = (doc.sections ?? []).find((s) => (s.sectionKey ?? s.key) === target.sectionKey);
      if (found) {
        setSelectedSectionKey(target.sectionKey);
        setEditorText(found.content ?? '');
      }
    }
    if (typeof target.blockIndex === 'number' && target.blockIndex >= 0) {
      setHighlightedBlock(target.blockIndex);
    }
  }, [target]);

  // Debounced 1.5s autosave
  useEffect(() => {
    if (saveState !== 'dirty' || !project || !selectedDraftId || !selectedSectionKey) return;
    if (autosaveTimerRef.current) window.clearTimeout(autosaveTimerRef.current);
    autosaveTimerRef.current = window.setTimeout(() => {
      void saveSection(true);
    }, 1500);
    return () => {
      if (autosaveTimerRef.current) window.clearTimeout(autosaveTimerRef.current);
    };
  }, [editorText, saveState]);

  async function loadProjectContext(projectId: string, preferDraftId?: string) {
    try {
      const [dRes, eRes, pRes, bRes] = await Promise.all([
        invokeCore<{ drafts?: DraftSummary[] }>('drafts.list', { projectId }),
        invokeCore<{ cards?: EvidenceCard[] }>('evidence.list', { projectId }).catch(() => ({ cards: [] })),
        invokeCore<{ papers?: PaperRow[] }>('papers.list', { projectId, limit: 100 }).catch(() => ({ papers: [] })),
        invokeCore<{ bindings?: DataBindingRow[] }>('data.list', { projectId }).catch(() => ({ bindings: [] })),
      ]);
      const list = dRes.drafts ?? [];
      setDrafts(list);
      setEvidence(eRes.cards ?? []);
      setPapers(pRes.papers ?? []);
      setBindings(bRes.bindings ?? []);

      const nextId =
        preferDraftId && list.some((d) => d.id === preferDraftId)
          ? preferDraftId
          : list[0]?.id ?? '';
      setSelectedDraftId(nextId);
      if (nextId) {
        await loadDocument(projectId, nextId, target?.sectionKey);
        await loadProblems(projectId, nextId);
        await loadSuggestions(projectId, nextId);
        await loadVersions(projectId, nextId);
      } else {
        setDoc(null);
        setEditorText('');
      }
      void loadVcs(projectId);
    } catch (e) {
      setStatus(`读取文稿数据失败：${String(e)}`);
    }
  }

  async function loadDocument(projectId: string, draftId: string, preferSection?: string) {
    try {
      const res = await invokeCore<{ document?: DocumentView } & DocumentView>('document.get', {
        projectId,
        draftId,
      });
      const view = res.document ?? res;
      setDoc(view);
      const secs = view.sections ?? [];
      const chosen =
        (preferSection && secs.find((s) => (s.sectionKey ?? s.key) === preferSection)) || secs[0];
      const nextKey = chosen?.sectionKey ?? chosen?.key ?? '';
      setSelectedSectionKey(nextKey);
      setEditorText(chosen?.content ?? '');
      setSaveState('saved');
    } catch (e) {
      setStatus(`载入文稿失败：${String(e)}`);
    }
  }

  async function loadProblems(projectId: string, draftId: string, sectionKey = selectedSectionKey) {
    const [revRes, diagRes, lintRes] = await Promise.all([
      invokeCore<{ findings?: ReviewFinding[] }>('review.run', { projectId, draftId }).catch(() => ({ findings: [] })),
      sectionKey
        ? invokeCore<{ paragraphs?: Array<{ blockIndex?: number; diagnostics?: DiagnosticItem[] }>; diagnostics?: DiagnosticItem[] }>(
            'editor.diagnostics',
            { projectId, draftId, sectionKey },
          ).catch(() => ({ paragraphs: [] }))
        : Promise.resolve({ paragraphs: [] }),
      invokeCore<{ findings?: Array<{ severity: string; line: number; rule: string; detail?: string; message?: string }> }>(
        'latex.lint',
        { source: activeLatex },
      ).catch(() => ({ findings: [] })),
    ]);
    setReviewFindings(revRes.findings ?? []);
    const dList: DiagnosticItem[] = 'paragraphs' in diagRes && diagRes.paragraphs
      ? diagRes.paragraphs.flatMap((p) => (p.diagnostics ?? []).map((d) => ({ ...d, blockIndex: p.blockIndex })))
      : (diagRes as { diagnostics?: DiagnosticItem[] }).diagnostics ?? [];
    setDiagnostics(dList);
    setLintFindings(lintRes.findings ?? []);
  }

  async function loadSuggestions(projectId: string, draftId: string) {
    try {
      const res = await invokeCore<{ suggestions?: SuggestionRow[] }>('editor.listSuggestions', {
        projectId,
        draftId,
        limit: 40,
      });
      setSuggestions(res.suggestions ?? []);
    } catch {
      setSuggestions([]);
    }
  }

  async function loadVersions(projectId: string, draftId: string) {
    try {
      const res = await invokeCore<{ versions?: DraftVersion[] }>('drafts.versions', { projectId, draftId });
      setVersions(res.versions ?? []);
    } catch {
      setVersions([]);
    }
  }

  async function loadVcs(projectId: string) {
    try {
      const [st, lg] = await Promise.all([
        invokeCore<Record<string, unknown>>('vcs.status', { projectId }).catch(() => null),
        invokeCore<{ commits?: Array<{ hash?: string; shortHash?: string; message?: string; at?: string }> }>('vcs.log', {
          projectId,
          limit: 15,
        }).catch(() => ({ commits: [] })),
      ]);
      setVcsStatus(st);
      setVcsLog(lg.commits ?? []);
    } catch {
      // ignore
    }
  }

  async function saveSection(isAuto = false) {
    if (!project || !selectedDraftId || !selectedSectionKey) return;
    setSaveState('saving');
    try {
      const res = await invokeCore<{ revision?: number; document?: DocumentView }>('document.patchSection', {
        projectId: project.id,
        draftId: selectedDraftId,
        sectionKey: selectedSectionKey,
        content: editorText.replace(/\r\n/g, '\n'),
        baseRevision: doc?.revision ?? 0,
      });
      const nextRev = res.revision ?? res.document?.revision ?? (doc?.revision ?? 0) + 1;
      setDoc((prev) =>
        prev
          ? {
              ...prev,
              revision: nextRev,
              sections: prev.sections?.map((s) =>
                (s.sectionKey ?? s.key) === selectedSectionKey ? { ...s, content: editorText } : s,
              ),
            }
          : prev,
      );
      setSaveState('saved');
      if (!isAuto) setStatus(`已保存章节（修订 ${nextRev}）。`);
      void loadProblems(project.id, selectedDraftId, selectedSectionKey);
    } catch (e) {
      const msg = String(e);
      if (msg.toLowerCase().includes('conflict')) {
        setSaveState('conflict');
        setStatus('检测到文稿修订冲突，已保留你的本地输入，请先点击「重新载入最新」查看差异。');
      } else {
        setSaveState('dirty');
        setStatus(`保存失败：${msg}`);
      }
    }
  }

  function insertAtCursor(snippet: string) {
    const el = editorRef.current;
    if (!el) {
      setEditorText((prev) => `${prev}${prev ? ' ' : ''}${snippet}`);
      setSaveState('dirty');
      return;
    }
    const start = el.selectionStart ?? editorText.length;
    const end = el.selectionEnd ?? editorText.length;
    const next = editorText.slice(0, start) + snippet + editorText.slice(end);
    setEditorText(next);
    setSaveState('dirty');
    window.setTimeout(() => {
      el.focus();
      el.setSelectionRange(start + snippet.length, start + snippet.length);
    }, 0);
  }

  async function openSuggestionDiff(s: SuggestionRow) {
    if (!project) return;
    setDiffTarget(s);
    try {
      const res = await invokeCore<{ hunks?: DiffHunk[] }>('editor.previewDiff', {
        projectId: project.id,
        suggestionId: s.id,
      });
      const hunks = res.hunks ?? [];
      setDiffHunks(hunks);
      setSelectedHunks(hunks.filter((h) => h.kind !== 'equal').map((h) => h.index));
    } catch (e) {
      setStatus(`读取差异失败：${String(e)}`);
    }
  }

  async function decideSuggestion(s: SuggestionRow, decision: 'accept' | 'reject') {
    if (!project) return;
    try {
      await invokeCore('editor.decide', {
        projectId: project.id,
        draftId: selectedDraftId,
        suggestionId: s.id,
        decision,
      });
      setDiffTarget(null);
      await loadDocument(project.id, selectedDraftId, selectedSectionKey);
      await loadSuggestions(project.id, selectedDraftId);
      setStatus(decision === 'accept' ? '已采纳建议并生成新修订。' : '已拒绝该建议。');
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`操作失败：${String(e)}`);
    }
  }

  async function applyPartialSuggestion() {
    if (!project || !diffTarget) return;
    try {
      await invokeCore('editor.applyPartial', {
        projectId: project.id,
        draftId: selectedDraftId,
        suggestionId: diffTarget.id,
        selectedHunks,
      });
      setDiffTarget(null);
      await loadDocument(project.id, selectedDraftId, selectedSectionKey);
      await loadSuggestions(project.id, selectedDraftId);
      setStatus('已按所选片段部分采纳建议。');
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`部分采纳失败：${String(e)}`);
    }
  }

  async function compileLatex() {
    setCompileBusy(true);
    try {
      const res = await invokeCore<{ compiled?: boolean; pdfBase64?: string; log?: string; error?: string }>(
        'latex.compile',
        { source: activeLatex, documentId: selectedDraftId || 'scratch' },
      );
      setCompileLog(res.log || res.error || '');
      if (res.compiled && res.pdfBase64) {
        replacePreviewUrl(base64ToBlobUrl(res.pdfBase64, 'application/pdf'));
        setStatus('已编译并更新 PDF 预览。');
      } else {
        setStatus(`编译未通过：${res.error || '请查看下方日志'}`);
      }
    } catch (e) {
      setStatus(`编译失败：${String(e)}`);
    } finally {
      setCompileBusy(false);
    }
  }

  async function generateTypstPreview() {
    if (!project || !selectedDraftId) return;
    try {
      const res = await invokeCore<{ source?: string; typst?: string }>('drafts.exportTypst', {
        projectId: project.id,
        draftId: selectedDraftId,
      });
      setTypstOut(res.source ?? res.typst ?? '');
      setStatus('已从当前草稿派生 Typst 源码。');
    } catch (e) {
      setStatus(`生成 Typst 失败：${String(e)}`);
    }
  }

  async function loadBilingual() {
    if (!project || !selectedDraftId) return;
    try {
      const res = await invokeCore<{ items?: BilingualRow[]; paragraphs?: BilingualRow[] }>('bilingual.compare', {
        projectId: project.id,
        draftId: selectedDraftId,
        lang: bilingualLang,
      });
      setBilingualItems(res.items ?? res.paragraphs ?? []);
    } catch (e) {
      setStatus(`读取双语对照失败：${String(e)}`);
    }
  }

  async function saveBilingual(row: BilingualRow) {
    if (!project || !selectedDraftId) return;
    const key = `${row.sectionKey}#${row.blockIndex}`;
    const text = translationDrafts[key] ?? row.translatedText ?? '';
    try {
      await invokeCore('bilingual.save', {
        projectId: project.id,
        draftId: selectedDraftId,
        sectionKey: row.sectionKey,
        blockIndex: row.blockIndex,
        lang: bilingualLang,
        text,
      });
      setStatus('已保存该段译文。');
      await loadBilingual();
    } catch (e) {
      setStatus(`保存译文失败：${String(e)}`);
    }
  }

  async function renderRefs() {
    if (!project) return;
    try {
      const res = await invokeCore<{ entries?: string[] }>('csl.render', { projectId: project.id, styleId: style });
      setRefsOut((res.entries ?? []).join('\n'));
    } catch {
      const fallback = await invokeCore<{ output?: string }>('reference.render', {
        projectId: project.id,
        style: style.startsWith('gb-t-7714') ? 'gb-t-7714' : 'author-date-apa',
      }).catch(() => ({ output: '' }));
      setRefsOut(fallback.output ?? '');
    }
  }

  async function exportFormat(format: 'docx' | 'typst' | 'latex' | 'markdown' | 'print-html') {
    if (!project || !selectedDraftId) return;
    try {
      if (format === 'docx') {
        const res = await invokeCore<{ path?: string }>('drafts.exportDocx', {
          projectId: project.id,
          draftId: selectedDraftId,
        });
        setExportRecords((prev) => [{ format: 'DOCX', path: res.path ?? '' }, ...prev.slice(0, 5)]);
        setStatus('已导出 Word (.docx) 文档。');
      } else if (format === 'typst') {
        const res = await invokeCore<{ path?: string; source?: string }>('drafts.exportTypst', {
          projectId: project.id,
          draftId: selectedDraftId,
        });
        setExportRecords((prev) => [{ format: 'Typst', path: res.path ?? '已生成源码' }, ...prev.slice(0, 5)]);
        if (res.source) setTypstOut(res.source);
        setStatus('已派生 Typst 源码。');
      } else if (format === 'print-html') {
        const res = await invokeCore<{ path?: string }>('drafts.exportPrintHtml', {
          projectId: project.id,
          draftId: selectedDraftId,
        });
        setExportRecords((prev) => [{ format: '打印 HTML', path: res.path ?? '' }, ...prev.slice(0, 5)]);
        setStatus('已导出打印就绪 HTML。');
      } else {
        const res = await invokeCore<{ path?: string }>('drafts.export', {
          projectId: project.id,
          draftId: selectedDraftId,
          format,
        });
        setExportRecords((prev) => [{ format: format.toUpperCase(), path: res.path ?? '' }, ...prev.slice(0, 5)]);
        setStatus(`已导出 ${format.toUpperCase()}。`);
      }
    } catch (e) {
      setStatus(`导出失败：${String(e)}`);
    }
  }

  async function createFromTemplate(tpl: DraftTemplate) {
    if (!project) return;
    try {
      const saved = await invokeCore<{ id?: string; draft?: { id?: string } }>('drafts.save', {
        projectId: project.id,
        draft: {
          title: tpl.name ?? tpl.id,
          templateId: tpl.id,
          latexSource: tpl.latexSource ?? derivedLatex,
          sections: (tpl.sectionTitles ?? ['Introduction']).map((t, i) => ({
            key: `sec-${i + 1}`,
            title: t,
            content: '',
          })),
        },
      });
      const createdId = saved?.draft?.id ?? saved?.id;
      setHistoryDrawerOpen(false);
      await loadProjectContext(project.id, createdId);
      setStatus(`已从模板「${tpl.name ?? tpl.id}」创建新草稿。`);
    } catch (e) {
      setStatus(`创建草稿失败：${String(e)}`);
    }
  }

  const staleBindings = bindings.filter((b) => b.status === 'stale');
  const mf = matFilter.trim().toLowerCase();
  const visibleEvidence = mf
    ? evidence.filter((c) => c.quote.toLowerCase().includes(mf) || (c.paperTitle ?? '').toLowerCase().includes(mf))
    : evidence;
  const visiblePapers = mf
    ? papers.filter((p) => p.title.toLowerCase().includes(mf))
    : papers;

  return (
    <div className="workbench-shell">
      {/* Left Pane: Outline & Grounded Evidence Materials */}
      <aside className={`${leftCollapsed ? 'w-10' : 'w-[252px]'} shrink-0 workbench-pane transition-[width] duration-150`}>
        <div className="px-2.5 py-2 border-b border-[#E2E8F0] flex items-center justify-between gap-1 shrink-0 bg-[#F8FAFC]">
          {!leftCollapsed && (
            <div className="grid grid-cols-2 gap-1 flex-1">
              <button
                type="button"
                onClick={() => setLeftTab('outline')}
                className={`icon-rail-tab ${leftTab === 'outline' ? 'icon-rail-tab-active' : ''}`}
              >
                大纲
              </button>
              <button
                type="button"
                onClick={() => setLeftTab('materials')}
                className={`icon-rail-tab ${leftTab === 'materials' ? 'icon-rail-tab-active' : ''}`}
              >
                证据素材
              </button>
            </div>
          )}
          <button type="button" className="btn-ghost py-0.5 px-1.5" onClick={() => setLeftCollapsed((v) => !v)}>
            {leftCollapsed ? '»' : '«'}
          </button>
        </div>

        {!leftCollapsed && leftTab === 'outline' && (
          <div className="flex-1 min-h-0 flex flex-col">
            <div className="p-2.5 border-b border-[#E2E8F0] space-y-2 shrink-0">
              <select
                className="input-field text-xs py-1"
                value={selectedDraftId}
                onChange={(e) => {
                  const nextId = e.target.value;
                  setSelectedDraftId(nextId);
                  if (project && nextId) {
                    void loadDocument(project.id, nextId);
                    void loadProblems(project.id, nextId);
                    void loadSuggestions(project.id, nextId);
                    void loadVersions(project.id, nextId);
                  }
                }}
              >
                {drafts.length === 0 && <option value="">暂无草稿</option>}
                {drafts.map((d) => (
                  <option key={d.id} value={d.id}>{d.title || d.id}</option>
                ))}
              </select>
            </div>
            <div className="flex-1 overflow-y-auto p-2 space-y-0.5">
              {(doc?.sections ?? []).map((sec, i) => {
                const key = sec.sectionKey ?? sec.key ?? '';
                const active = selectedSectionKey === key;
                const wc = (sec.content ?? '').replace(/\s+/g, '').length;
                return (
                  <button
                    key={key}
                    type="button"
                    onClick={() => {
                      setSelectedSectionKey(key);
                      setEditorText(sec.content ?? '');
                      setHighlightedBlock(null);
                      setSaveState('saved');
                      if (project && selectedDraftId) void loadProblems(project.id, selectedDraftId, key);
                    }}
                    className={`w-full text-left px-2.5 py-2 rounded-lg text-xs flex items-center justify-between gap-2 cursor-pointer ${
                      active ? 'bg-[#CCFBF1] text-[#0F766E] font-semibold' : 'text-[#334155] hover:bg-[#F1F5F9]'
                    }`}
                  >
                    <span className="truncate">{i + 1}. {sec.title || key}</span>
                    <span className="font-mono-code text-[10px] opacity-65 shrink-0">{wc}</span>
                  </button>
                );
              })}
              {(doc?.sections ?? []).length === 0 && (
                <div className="py-8 px-2 text-center text-xs text-[#64748B]">
                  点击下方「模板、快照与 Git」快速创建草稿。
                </div>
              )}
            </div>
            <div className="p-2 border-t border-[#E2E8F0] shrink-0">
              <button
                type="button"
                className="btn-secondary text-xs py-1.5 w-full"
                onClick={() => setHistoryDrawerOpen(true)}
              >
                模板、快照与 Git ({versions.length})
              </button>
            </div>
          </div>
        )}

        {!leftCollapsed && leftTab === 'materials' && (
          <div className="flex-1 min-h-0 flex flex-col p-2.5 gap-2 text-xs">
            <input
              className="input-field text-xs py-1"
              value={matFilter}
              onChange={(e) => setMatFilter(e.target.value)}
              placeholder="过滤证据卡 / 文献…"
            />
            <div className="flex-1 overflow-y-auto space-y-2.5">
              <div className="font-semibold text-[#92400E] text-[11px]">证据卡 ({visibleEvidence.length})</div>
              {visibleEvidence.slice(0, 30).map((c, idx) => (
                <div key={c.id} className="evidence-card space-y-1">
                  <div className="text-[11px] text-[#0F172A] line-clamp-3">{c.quote}</div>
                  <div className="flex items-center justify-between gap-1 text-[10px]">
                    <button
                      type="button"
                      className="text-[#0F766E] font-semibold cursor-pointer hover:underline"
                      onClick={() => insertAtCursor(`[P${idx + 1}]`)}
                    >
                      插入 [P{idx + 1}]
                    </button>
                    {c.paperId && (
                      <button
                        type="button"
                        className="text-[#64748B] cursor-pointer hover:underline"
                        onClick={() =>
                          onNavigateTarget({
                            station: 'reading',
                            paperId: c.paperId,
                            passageId: c.passageId,
                            highlightQuote: c.quote,
                          })
                        }
                      >
                        看原文 →
                      </button>
                    )}
                  </div>
                </div>
              ))}

              <div className="font-semibold text-[#334155] text-[11px] pt-2 border-t border-[#E2E8F0]">
                课题文献 ({visiblePapers.length})
              </div>
              {visiblePapers.slice(0, 20).map((p) => (
                <div key={p.id} className="p-2 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1">
                  <div className="font-medium text-[#0F172A] line-clamp-2">{p.title}</div>
                  <button
                    type="button"
                    className="text-[10.5px] text-[#0F766E] cursor-pointer hover:underline"
                    onClick={() => insertAtCursor(`(${(p.authors ?? ['Anon'])[0]}, ${p.year || 'n.d.'})`)}
                  >
                    插入文内引用
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}
      </aside>

      {/* Center Pane: Writing Canvas / Derived Preview / Bilingual */}
      <section className="flex-1 min-w-0 flex flex-col min-h-0 bg-[#F8FAFC]">
        {/* Top bar */}
        <div className="px-4 py-2 border-b border-[#E2E8F0] bg-white flex flex-wrap items-center justify-between gap-2 shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <span className="text-sm font-bold text-[#0F172A] truncate">
              {(doc?.sections ?? []).find((s) => (s.sectionKey ?? s.key) === selectedSectionKey)?.title || doc?.title || '写作画布'}
            </span>
            {doc && (
              <span
                className={`badge ${
                  saveState === 'conflict'
                    ? 'badge-red'
                    : saveState === 'dirty' || saveState === 'saving'
                      ? 'badge-amber'
                      : 'badge-green'
                }`}
              >
                {saveState === 'conflict'
                  ? '修订冲突'
                  : saveState === 'saving'
                    ? '保存中…'
                    : saveState === 'dirty'
                      ? '待自动保存'
                      : `已保存 · 修订 ${doc.revision ?? 0}`}
              </span>
            )}
          </div>

          <div className="flex items-center gap-2">
            <div className="tab-bar">
              {([
                ['write', '专注写作'],
                ['preview', '分屏预览'],
                ['bilingual', '双语对照'],
              ] as Array<[CanvasMode, string]>).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => {
                    setCanvasMode(id);
                    if (id === 'bilingual') void loadBilingual();
                  }}
                  className={`tab-pill ${canvasMode === id ? 'tab-pill-active' : ''}`}
                >
                  {label}
                </button>
              ))}
            </div>
            <button
              type="button"
              className="btn-secondary text-[11px] py-1 px-2.5 text-[#4338CA] border-[#C7D2FE]"
              onClick={() =>
                onLaunchCopilot({
                  mode: 'answer',
                  question: `请审阅我当前章节的表述与证据支撑：${editorText.slice(0, 600)}`,
                })
              }
            >
              ✦ AI 审阅
            </button>
            <button
              type="button"
              className="btn-primary text-[11px] py-1 px-2.5"
              disabled={!project || !selectedDraftId || !selectedSectionKey}
              onClick={() => void saveSection(false)}
            >
              保存
            </button>
          </div>
        </div>

        {status && (
          <div className="mx-4 mt-2 px-3 py-1.5 rounded-lg bg-[#F0FDFA] border border-[#99F6E4] text-[#0F766E] text-xs flex justify-between items-center shrink-0">
            <span>{status}</span>
            <div className="flex items-center gap-2">
              {saveState === 'conflict' && project && selectedDraftId && (
                <button
                  type="button"
                  className="btn-secondary text-[10.5px] py-0.5 px-2"
                  onClick={() => void loadDocument(project.id, selectedDraftId, selectedSectionKey)}
                >
                  重新载入最新
                </button>
              )}
              <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
            </div>
          </div>
        )}

        {staleBindings.length > 0 && (
          <div className="mx-4 mt-2 px-3 py-1.5 rounded-lg bg-[#FFFBEB] border border-[#FDE68A] text-[#92400E] text-xs flex justify-between items-center shrink-0">
            <span>检测到 {staleBindings.length} 处上游活数据文件发生变更，正文引用数字可能需要复核。</span>
            <button
              type="button"
              className="font-semibold underline cursor-pointer"
              onClick={() => onNavigateTarget({ station: 'review', step: 1 })}
            >
              前往核对
            </button>
          </div>
        )}

        {highlightedBlock !== null && (
          <div className="mx-4 mt-2 px-3 py-1 rounded-lg bg-[#FEF3C7] text-[#92400E] text-[11px] flex justify-between items-center shrink-0">
            <span>已定位至本章节第 {highlightedBlock + 1} 段</span>
            <button type="button" className="cursor-pointer font-bold" onClick={() => setHighlightedBlock(null)}>×</button>
          </div>
        )}

        {canvasMode === 'write' && (
          <div className="flex-1 min-h-0 flex flex-col p-5 overflow-y-auto items-center">
            <textarea
              ref={editorRef}
              className="w-full max-w-[78ch] flex-1 min-h-[380px] rounded-xl border border-[#E2E8F0] bg-white p-6 writing-prose outline-none focus:border-[#0D9488] shadow-xs resize-none"
              value={editorText}
              onChange={(e) => {
                setEditorText(e.target.value);
                setSaveState('dirty');
              }}
              placeholder={selectedDraftId ? '在此撰写章节正文；停止输入 1.5 秒自动保存。左侧「证据素材」可一键插入引用键…' : '请先在左侧新建或选择草稿…'}
            />

            {diffTarget && (
              <div className="w-full max-w-[78ch] mt-4 rounded-xl border border-[#A5B4FC] bg-white p-4 space-y-3 text-xs shadow-sm">
                <div className="flex items-center justify-between gap-2">
                  <div>
                    <span className="badge badge-indigo mr-2">AI 建议 Diff</span>
                    <span className="text-[#475569]">{diffTarget.rationale}</span>
                  </div>
                  <button type="button" className="btn-ghost py-0.5 px-1.5" onClick={() => setDiffTarget(null)}>关闭</button>
                </div>
                <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1.5 leading-relaxed">
                  {diffHunks.length > 0 ? (
                    diffHunks.map((h) => (
                      <label key={h.index} className={`flex items-start gap-2 ${h.kind === 'equal' ? 'opacity-70' : 'cursor-pointer'}`}>
                        {h.kind !== 'equal' && (
                          <input
                            type="checkbox"
                            checked={selectedHunks.includes(h.index)}
                            onChange={() =>
                              setSelectedHunks((prev) =>
                                prev.includes(h.index) ? prev.filter((x) => x !== h.index) : [...prev, h.index],
                              )
                            }
                          />
                        )}
                        <span>
                          {h.oldText && <span className="diff-del mr-1">{h.oldText}</span>}
                          {h.newText && <span className="diff-ins">{h.newText}</span>}
                          {!h.oldText && !h.newText && <span>{h.text}</span>}
                        </span>
                      </label>
                    ))
                  ) : (
                    <>
                      <div className="diff-del">{diffTarget.originalText}</div>
                      <div className="diff-ins">{diffTarget.proposedText}</div>
                    </>
                  )}
                </div>
                <div className="flex justify-end gap-2">
                  <button type="button" className="btn-danger text-[11px] py-1" onClick={() => void decideSuggestion(diffTarget, 'reject')}>拒绝</button>
                  {diffHunks.length > 0 && (
                    <button type="button" className="btn-secondary text-[11px] py-1" onClick={() => void applyPartialSuggestion()}>
                      仅采纳勾选片段
                    </button>
                  )}
                  <button type="button" className="btn-primary text-[11px] py-1" onClick={() => void decideSuggestion(diffTarget, 'accept')}>全部采纳</button>
                </div>
              </div>
            )}
          </div>
        )}

        {canvasMode === 'preview' && (
          <div className="flex-1 min-h-0 flex flex-col p-4 gap-3">
            <div className="flex flex-wrap items-center justify-between gap-2 text-xs shrink-0">
              <div className="flex items-center gap-2">
                <select className="input-field text-xs py-1 w-28" value={previewKind} onChange={(e) => setPreviewKind(e.target.value as 'latex' | 'typst')}>
                  <option value="latex">LaTeX (Tectonic)</option>
                  <option value="typst">Typst 源码</option>
                </select>
                {previewKind === 'latex' ? (
                  <>
                    <label className="flex items-center gap-1 text-[#475569] cursor-pointer">
                      <input
                        type="checkbox"
                        checked={customSourceMode}
                        onChange={(e) => {
                          if (e.target.checked && !customLatex) setCustomLatex(derivedLatex);
                          setCustomSourceMode(e.target.checked);
                        }}
                      />
                      手工覆盖源码
                    </label>
                    <button type="button" className="btn-primary text-xs py-1" disabled={compileBusy} onClick={() => void compileLatex()}>
                      {compileBusy ? '编译中…' : '编译 PDF 预览'}
                    </button>
                  </>
                ) : (
                  <button type="button" className="btn-primary text-xs py-1" onClick={() => void generateTypstPreview()}>
                    从草稿派生 Typst
                  </button>
                )}
              </div>
              <span className="text-[11px] text-[#64748B]">单一文稿事实源 · 自动派生</span>
            </div>

            <div className="flex-1 min-h-0 grid grid-cols-1 lg:grid-cols-2 gap-3">
              <textarea
                className="input-field font-mono-code text-xs h-full resize-none"
                value={previewKind === 'latex' ? activeLatex : typstOut}
                readOnly={previewKind === 'latex' && !customSourceMode}
                onChange={(e) => {
                  if (previewKind === 'latex') setCustomLatex(e.target.value);
                  else setTypstOut(e.target.value);
                }}
              />
              <div className="rounded-xl border border-[#E2E8F0] bg-white overflow-hidden flex items-center justify-center">
                {previewUrl ? (
                  <iframe title="编译 PDF 预览" src={previewUrl} className="w-full h-full border-0" />
                ) : (
                  <div className="text-xs text-[#64748B] p-6 text-center">
                    点击「编译 PDF 预览」调用本机 Tectonic 生成实时 PDF（或在设置中检查引擎路径）。
                  </div>
                )}
              </div>
            </div>
            {compileLog && (
              <pre className="p-2.5 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[10.5px] font-mono-code max-h-24 overflow-auto whitespace-pre-wrap shrink-0">
                {compileLog}
              </pre>
            )}
          </div>
        )}

        {canvasMode === 'bilingual' && (
          <div className="flex-1 overflow-y-auto p-5 space-y-3 text-xs">
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <select className="input-field text-xs py-1 w-28" value={bilingualLang} onChange={(e) => setBilingualLang(e.target.value)}>
                  <option value="en">英文 (en)</option>
                  <option value="zh">中文 (zh)</option>
                </select>
                <button type="button" className="btn-secondary text-xs py-1" onClick={() => void loadBilingual()}>刷新对照</button>
              </div>
              <span className="text-[#64748B]">自动核对数字、引用与语气一致性</span>
            </div>
            {bilingualItems.map((row) => {
              const k = `${row.sectionKey}#${row.blockIndex}`;
              return (
                <div key={k} className="card-raised p-4 grid grid-cols-1 md:grid-cols-2 gap-3">
                  <div className="space-y-1">
                    <div className="text-[10.5px] font-mono-code text-[#64748B]">{row.sectionKey} · ¶{row.blockIndex + 1}</div>
                    <div className="text-[#0F172A] leading-relaxed">{row.sourceText}</div>
                  </div>
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <span className={`badge ${row.status === 'aligned' ? 'badge-green' : row.status === 'missing' ? 'badge-slate' : 'badge-amber'}`}>
                        {row.status}
                      </span>
                      <button type="button" className="btn-primary text-[10.5px] py-0.5 px-2" onClick={() => void saveBilingual(row)}>
                        保存译文
                      </button>
                    </div>
                    <textarea
                      className="input-field text-xs min-h-[72px]"
                      value={translationDrafts[k] ?? row.translatedText ?? ''}
                      onChange={(e) => setTranslationDrafts((prev) => ({ ...prev, [k]: e.target.value }))}
                      placeholder="输入译文…"
                    />
                  </div>
                </div>
              );
            })}
            {bilingualItems.length === 0 && (
              <div className="py-12 text-center text-[#64748B]">当前文稿暂无双语对照段落。</div>
            )}
          </div>
        )}
      </section>

      {/* Right Pane: Unified Problems / Suggestions / Refs / Export Inspector */}
      <aside className="w-[324px] shrink-0 workbench-inspector">
        <div className="px-2 py-2 border-b border-[#E2E8F0] grid grid-cols-4 gap-1 bg-[#F8FAFC] shrink-0">
          {([
            ['problems', `问题 (${reviewFindings.length + diagnostics.length})`],
            ['suggestions', `建议 (${suggestions.filter((s) => s.status === 'pending').length})`],
            ['refs', '引文'],
            ['export', '导出'],
          ] as Array<[InspectorTab, string]>).map(([id, label]) => (
            <button
              key={id}
              type="button"
              onClick={() => {
                setInspectorTab(id);
                if (id === 'refs' && !refsOut) void renderRefs();
              }}
              className={`icon-rail-tab ${inspectorTab === id ? 'icon-rail-tab-active' : ''}`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex-1 overflow-y-auto p-3 space-y-2.5 text-xs">
          {inspectorTab === 'problems' && (
            <>
              <div className="flex justify-between items-center">
                <span className="font-semibold text-[#334155]">统一问题面板</span>
                <button
                  type="button"
                  className="btn-secondary text-[10.5px] py-0.5 px-2"
                  disabled={!project || !selectedDraftId}
                  onClick={() => project && selectedDraftId && void loadProblems(project.id, selectedDraftId)}
                >
                  重新检查
                </button>
              </div>
              {reviewFindings.map((f) => (
                <button
                  key={f.fingerprint}
                  type="button"
                  onClick={() => {
                    if (f.anchor?.sectionKey) {
                      const sec = (doc?.sections ?? []).find((s) => (s.sectionKey ?? s.key) === f.anchor!.sectionKey);
                      if (sec) {
                        setSelectedSectionKey(f.anchor.sectionKey);
                        setEditorText(sec.content ?? '');
                      }
                      if (typeof f.anchor.paragraphIndex === 'number' && f.anchor.paragraphIndex >= 0) {
                        setHighlightedBlock(f.anchor.paragraphIndex);
                      }
                    }
                  }}
                  className="w-full text-left p-2.5 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] hover:border-[#0D9488] cursor-pointer space-y-1"
                >
                  <div className="flex items-center justify-between gap-1">
                    <span className="font-semibold text-[#0F172A] truncate">{f.title}</span>
                    <span className={`badge ${f.severity === 'high' ? 'badge-red' : 'badge-amber'}`}>{f.severity}</span>
                  </div>
                  <div className="text-[11px] text-[#475569] line-clamp-2">{f.observation}</div>
                </button>
              ))}
              {diagnostics.map((d, i) => (
                <div key={`diag-${i}`} className="p-2.5 rounded-lg bg-[#FFFBEB] border border-[#FDE68A] space-y-0.5">
                  <div className="text-[10.5px] font-mono-code text-[#92400E]">{d.kind || 'style'}</div>
                  <div className="text-[#0F172A]">{d.message}</div>
                </div>
              ))}
              {lintFindings.slice(0, 8).map((l, i) => (
                <div key={`lint-${i}`} className="p-2 rounded-lg bg-[#F1F5F9] text-[11px] text-[#334155]">
                  <span className="font-mono-code text-[#0F766E] mr-1">L{l.line}</span>
                  {l.detail || l.message || l.rule}
                </div>
              ))}
              {reviewFindings.length === 0 && diagnostics.length === 0 && lintFindings.length === 0 && (
                <div className="py-8 text-center text-[#059669]">当前未检测到复核、诊断或排版问题。</div>
              )}
            </>
          )}

          {inspectorTab === 'suggestions' && (
            <div className="space-y-2">
              {suggestions.map((s) => (
                <div key={s.id} className="p-2.5 rounded-lg border border-[#C7D2FE] bg-[#EEF2FF]/50 space-y-1.5">
                  <div className="flex items-center justify-between">
                    <span className="font-mono-code text-[10.5px] text-[#4338CA]">{s.sectionKey} · ¶{s.blockIndex + 1}</span>
                    <span className={`badge ${s.status === 'pending' ? 'badge-indigo' : 'badge-slate'}`}>{s.status}</span>
                  </div>
                  <div className="text-[#0F172A] line-clamp-2">{s.rationale}</div>
                  <button type="button" className="btn-secondary text-[10.5px] py-0.5 px-2 w-full" onClick={() => void openSuggestionDiff(s)}>
                    展开 Diff 审阅
                  </button>
                </div>
              ))}
              {suggestions.length === 0 && <div className="py-8 text-center text-[#64748B]">暂无待审建议。</div>}
            </div>
          )}

          {inspectorTab === 'refs' && (
            <div className="space-y-2.5">
              <select className="input-field text-xs py-1" value={style} onChange={(e) => setStyle(e.target.value)}>
                <option value="gb-t-7714-2015-numeric">GB/T 7714-2015（顺序编码）</option>
                <option value="gb-t-7714-2015-author-date">GB/T 7714-2015（著者-出版年）</option>
                <option value="apa-7th">APA 7th</option>
                <option value="ieee">IEEE</option>
                <option value="nature">Nature</option>
                <option value="mla-9">MLA 9</option>
              </select>
              <div className="flex gap-2">
                <button type="button" className="btn-primary text-xs py-1 flex-1" onClick={() => void renderRefs()}>渲染</button>
                {refsOut && (
                  <button type="button" className="btn-secondary text-xs py-1" onClick={() => void navigator.clipboard?.writeText(refsOut)}>
                    复制
                  </button>
                )}
              </div>
              <pre className="p-2.5 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-[11px] font-mono-code max-h-96 overflow-auto whitespace-pre-wrap text-[#0F172A]">
                {refsOut || '选择引文样式后点击「渲染」。'}
              </pre>
            </div>
          )}

          {inspectorTab === 'export' && (
            <div className="space-y-3">
              <div className="grid grid-cols-2 gap-1.5">
                <button type="button" className="btn-primary text-xs py-1.5" disabled={!selectedDraftId} onClick={() => void exportFormat('docx')}>Word (.docx)</button>
                <button type="button" className="btn-secondary text-xs py-1.5" disabled={!selectedDraftId} onClick={() => void exportFormat('typst')}>Typst</button>
                <button type="button" className="btn-secondary text-xs py-1.5" disabled={!selectedDraftId} onClick={() => void exportFormat('latex')}>LaTeX</button>
                <button type="button" className="btn-secondary text-xs py-1.5" disabled={!selectedDraftId} onClick={() => void exportFormat('markdown')}>Markdown</button>
                <button type="button" className="btn-secondary text-xs py-1.5 col-span-2" disabled={!selectedDraftId} onClick={() => void exportFormat('print-html')}>打印就绪 HTML</button>
              </div>
              {exportRecords.map((rec, i) => (
                <div key={i} className="p-2 rounded-lg bg-[#ECFDF5] border border-[#A7F3D0] flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="font-semibold text-[#065F46]">{rec.format} 已导出</div>
                    <div className="text-[10.5px] font-mono-code text-[#047857] truncate">{rec.path}</div>
                  </div>
                  {rec.path.includes('\\') || rec.path.includes('/') ? (
                    <button type="button" className="btn-secondary text-[10.5px] py-0.5 px-2 shrink-0" onClick={() => void desktopApi.revealFile(rec.path)}>
                      定位
                    </button>
                  ) : null}
                </div>
              ))}

              <div className="pt-3 border-t border-[#E2E8F0] space-y-2">
                <div className="font-semibold text-[#0F172A]">投稿信 / 回复信骨架</div>
                <div className="flex gap-1.5">
                  <select className="input-field text-xs py-1 w-28" value={letterKind} onChange={(e) => setLetterKind(e.target.value as 'cover' | 'rebuttal')}>
                    <option value="cover">Cover Letter</option>
                    <option value="rebuttal">Rebuttal</option>
                  </select>
                  <input className="input-field text-xs py-1 flex-1" value={letterJournal} onChange={(e) => setLetterJournal(e.target.value)} placeholder="目标期刊" />
                </div>
                <button
                  type="button"
                  className="btn-secondary text-xs py-1 w-full"
                  disabled={!project}
                  onClick={() =>
                    project &&
                    void invokeCore<{ markdown?: string; content?: string }>('letter.draft', {
                      projectId: project.id,
                      kind: letterKind,
                      journal: letterJournal.trim() || undefined,
                    }).then((res) => setLetterOut(res.markdown ?? res.content ?? ''))
                  }
                >
                  生成骨架
                </button>
                {letterOut && (
                  <pre className="p-2 rounded bg-[#F8FAFC] border border-[#E2E8F0] text-[10.5px] max-h-40 overflow-auto whitespace-pre-wrap">
                    {letterOut}
                  </pre>
                )}
              </div>
            </div>
          )}
        </div>
      </aside>

      {/* Templates, Snapshots & Local Git Drawer Modal */}
      {historyDrawerOpen && (
        <div className="fixed inset-0 z-50 bg-[#0F172A]/45 flex items-center justify-center p-4" onClick={() => setHistoryDrawerOpen(false)}>
          <div className="w-full max-w-4xl bg-white rounded-2xl border border-[#CBD5E1] shadow-2xl p-5 space-y-4 max-h-[82vh] overflow-y-auto text-xs" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold text-[#0F172A]">模板新建、版本快照与本地 Git</h3>
              <button type="button" className="btn-secondary text-xs py-1" onClick={() => setHistoryDrawerOpen(false)}>关闭</button>
            </div>
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <section className="space-y-2">
                <div className="font-semibold text-[#0F172A]">从模板新建草稿</div>
                <div className="space-y-1.5">
                  {templates.map((tpl) => (
                    <div key={tpl.id} className="p-2.5 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] flex items-center justify-between gap-2">
                      <span className="font-medium truncate">{tpl.name ?? tpl.id}</span>
                      <button type="button" className="btn-secondary text-[10.5px] py-0.5 px-2 shrink-0" disabled={!project} onClick={() => void createFromTemplate(tpl)}>创建</button>
                    </div>
                  ))}
                </div>
              </section>
              <section className="space-y-2">
                <div className="font-semibold text-[#0F172A]">草稿版本快照</div>
                <div className="flex gap-1.5">
                  <input className="input-field text-xs py-1" value={snapLabel} onChange={(e) => setSnapLabel(e.target.value)} placeholder="快照说明…" />
                  <button
                    type="button"
                    className="btn-primary text-xs py-1 shrink-0"
                    disabled={!project || !selectedDraftId}
                    onClick={() =>
                      project &&
                      selectedDraftId &&
                      void invokeCore('drafts.snapshot', {
                        projectId: project.id,
                        draftId: selectedDraftId,
                        label: snapLabel.trim() || '手动快照',
                      }).then(() => {
                        setSnapLabel('');
                        return loadVersions(project.id, selectedDraftId);
                      })
                    }
                  >
                    保存
                  </button>
                </div>
                <ul className="divide-y divide-[#E2E8F0]">
                  {versions.map((v) => (
                    <li key={v.id} className="py-1.5 flex items-center justify-between gap-2">
                      <span className="truncate">{v.label || '快照'}</span>
                      <button
                        type="button"
                        className="btn-secondary text-[10.5px] py-0.5 px-2 shrink-0"
                        onClick={() =>
                          project &&
                          selectedDraftId &&
                          void invokeCore('drafts.restore', {
                            projectId: project.id,
                            draftId: selectedDraftId,
                            versionId: v.id,
                          }).then(() => loadDocument(project.id, selectedDraftId))
                        }
                      >
                        恢复
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
              <section className="space-y-2">
                <div className="flex items-center justify-between">
                  <span className="font-semibold text-[#0F172A]">本地 Git 快照</span>
                  {!vcsStatus?.initialized && (
                    <button
                      type="button"
                      className="btn-secondary text-[10.5px] py-0.5 px-2"
                      disabled={!project}
                      onClick={() => project && void invokeCore('vcs.init', { projectId: project.id }).then(() => loadVcs(project.id))}
                    >
                      初始化
                    </button>
                  )}
                </div>
                <div className="flex gap-1.5">
                  <input className="input-field text-xs py-1" value={commitMsg} onChange={(e) => setCommitMsg(e.target.value)} placeholder="提交说明…" />
                  <button
                    type="button"
                    className="btn-primary text-xs py-1 shrink-0"
                    disabled={!project || !vcsStatus?.initialized || !commitMsg.trim()}
                    onClick={() =>
                      project &&
                      void invokeCore('vcs.commit', { projectId: project.id, message: commitMsg.trim() }).then(() => {
                        setCommitMsg('');
                        return loadVcs(project.id);
                      })
                    }
                  >
                    提交
                  </button>
                </div>
                <ul className="divide-y divide-[#E2E8F0]">
                  {vcsLog.map((c, i) => (
                    <li key={c.hash ?? i} className="py-1 flex items-center justify-between gap-2">
                      <span className="truncate"><span className="font-mono-code text-[#0F766E] mr-1">{c.shortHash}</span>{c.message}</span>
                    </li>
                  ))}
                </ul>
              </section>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
