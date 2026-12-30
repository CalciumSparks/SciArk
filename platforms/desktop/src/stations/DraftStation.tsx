import { useEffect, useRef, useState } from 'react';
import { base64ToBlobUrl, invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

type TabId = 'compose' | 'preview' | 'versions' | 'latex' | 'refs' | 'vcs' | 'export';

interface DraftSummary {
  id: string;
  title?: string;
  updatedAt?: string;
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

interface DiagnosticItem {
  kind?: string;
  severity?: string;
  blockIndex?: number;
  message?: string;
  hint?: string;
  excerpt?: string;
}

interface ParagraphDiagnosticsDto {
  blockIndex?: number;
  excerpt?: string;
  diagnostics?: DiagnosticItem[];
}

export function DraftStation({ project }: { project: ProjectSummary | null }) {
  const [tab, setTab] = useState<TabId>('compose');
  const [drafts, setDrafts] = useState<DraftSummary[]>([]);
  const [selectedDraftId, setSelectedDraftId] = useState('');
  const [doc, setDoc] = useState<DocumentView | null>(null);
  const [selectedSectionKey, setSelectedSectionKey] = useState('');
  const [editorText, setEditorText] = useState('');
  const [diagnostics, setDiagnostics] = useState<DiagnosticItem[]>([]);
  const [latexSource, setLatexSource] = useState(
    '\\documentclass{article}\n\\begin{document}\n\\section{Introduction}\nSciArk keeps every claim grounded.\n\\end{document}\n',
  );
  const [lintFindings, setLintFindings] = useState<
    Array<{ severity: string; line: number; rule: string; detail?: string; message?: string }>
  >([]);
  const [style, setStyle] = useState('gb-t-7714-2015-numeric');
  const [refsOut, setRefsOut] = useState('');
  const [status, setStatus] = useState('');

  // LaTeX preview
  const [latexStatus, setLatexStatus] = useState<Record<string, unknown> | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [compileLog, setCompileLog] = useState('');
  const [compileBusy, setCompileBusy] = useState(false);
  const previewRef = useRef<string | null>(null);

  // Templates & versions
  const [templates, setTemplates] = useState<DraftTemplate[]>([]);
  const [versions, setVersions] = useState<DraftVersion[]>([]);
  const [snapLabel, setSnapLabel] = useState('');

  // Local VCS (GV-1)
  const [vcsStatus, setVcsStatus] = useState<Record<string, unknown> | null>(null);
  const [vcsLog, setVcsLog] = useState<Array<{ hash?: string; shortHash?: string; message?: string; at?: string }>>([]);
  const [vcsDiffText, setVcsDiffText] = useState('');
  const [commitMsg, setCommitMsg] = useState('');

  // Multi-format export & letters
  const [exportOut, setExportOut] = useState('');
  const [letterKind, setLetterKind] = useState<'cover' | 'rebuttal'>('cover');
  const [letterJournal, setLetterJournal] = useState('Nature');
  const [letterOut, setLetterOut] = useState('');

  useShortcuts([
    { key: '1', alt: true, handler: () => setTab('compose') },
    { key: '2', alt: true, handler: () => setTab('preview') },
    { key: '3', alt: true, handler: () => setTab('versions') },
    { key: '4', alt: true, handler: () => setTab('latex') },
    { key: '5', alt: true, handler: () => setTab('refs') },
    { key: '6', alt: true, handler: () => setTab('vcs') },
    { key: '7', alt: true, handler: () => setTab('export') },
    {
      key: 's',
      ctrl: true,
      handler: () => {
        if (project && selectedDraftId && selectedSectionKey) void saveSection();
      },
    },
    {
      key: 'b',
      ctrl: true,
      shift: true,
      handler: () => {
        setTab('preview');
        if (!compileBusy) void compileLatex();
      },
    },
    {
      key: 'l',
      ctrl: true,
      shift: true,
      handler: () => {
        setTab('latex');
        void runLatexLint();
      },
    },
    {
      key: 's',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project && selectedDraftId) void createSnapshot();
      },
    },
    {
      key: 'g',
      ctrl: true,
      shift: true,
      handler: () => {
        setTab('refs');
        if (project) void renderRefs();
      },
    },
  ]);

  function replacePreviewUrl(next: string | null) {
    if (previewRef.current) URL.revokeObjectURL(previewRef.current);
    previewRef.current = next;
    setPreviewUrl(next);
  }

  useEffect(() => {
    return () => {
      if (previewRef.current) URL.revokeObjectURL(previewRef.current);
    };
  }, []);

  useEffect(() => {
    setDiagnostics([]);
    setVcsDiffText('');
    setExportOut('');
    setLetterOut('');
    if (project?.id) {
      void loadDrafts(project.id);
      void loadVcs(project.id);
    }
    void loadTemplates();
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id) {
        void loadDrafts(project.id);
        void loadVcs(project.id);
      }
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id]);

  async function loadDrafts(projectId: string, preferredDraftId?: string, silent = false) {
    try {
      const res = await invokeCore<{ drafts?: DraftSummary[] }>('drafts.list', { projectId });
      const list = res.drafts ?? [];
      setDrafts(list);
      const nextId =
        preferredDraftId && list.some((d) => d.id === preferredDraftId)
          ? preferredDraftId
          : list[0]?.id ?? '';
      setSelectedDraftId(nextId);
      if (nextId) {
        await loadDocument(projectId, nextId, silent);
        await loadVersions(projectId, nextId);
      } else {
        setDoc(null);
        setEditorText('');
        setVersions([]);
      }
    } catch (e) {
      setStatus(`读取文稿列表失败：${String(e)}`);
    }
  }

  async function loadDocument(projectId: string, draftId: string, silent = false) {
    try {
      const res = await invokeCore<{ document?: DocumentView } & DocumentView>('document.get', {
        projectId,
        draftId,
      });
      const view = res.document ?? res;
      setDoc(view);
      const secs = view.sections ?? [];
      const firstKey = secs[0]?.sectionKey ?? secs[0]?.key ?? '';
      setSelectedSectionKey(firstKey);
      setEditorText(secs[0]?.content ?? '');
      if (!silent) {
        setStatus(`已载入文稿 · 修订 ${view.revision ?? 0}`);
      }
    } catch (e) {
      setStatus(`载入结构化文稿失败：${String(e)}`);
    }
  }

  async function runDiagnostics() {
    if (!project || !selectedDraftId || !selectedSectionKey) return;
    try {
      const res = await invokeCore<{
        paragraphs?: ParagraphDiagnosticsDto[];
        diagnostics?: DiagnosticItem[];
        items?: DiagnosticItem[];
      }>(
        'editor.diagnostics',
        { projectId: project.id, draftId: selectedDraftId, sectionKey: selectedSectionKey },
      );
      const list: DiagnosticItem[] = res.paragraphs
        ? res.paragraphs.flatMap((p) =>
            (p.diagnostics ?? []).map((d) => ({
              ...d,
              blockIndex: p.blockIndex,
              excerpt: p.excerpt,
            })),
          )
        : (res.diagnostics ?? res.items ?? []);
      setDiagnostics(list);
      setStatus(`写作诊断完成：发现 ${list.length} 条可改进提示。`);
    } catch (e) {
      setStatus(`写作诊断失败：${String(e)}`);
    }
  }

  async function loadTemplates() {
    try {
      const res = await invokeCore<{ templates?: DraftTemplate[] }>('drafts.templates');
      setTemplates(res.templates ?? []);
    } catch {
      // ignore on older core
    }
  }

  async function loadVersions(projectId: string, draftId: string) {
    try {
      const res = await invokeCore<{ versions?: DraftVersion[] }>('drafts.versions', {
        projectId,
        draftId,
      });
      setVersions(res.versions ?? []);
    } catch {
      setVersions([]);
    }
  }

  async function createFromTemplate(tpl: DraftTemplate) {
    if (!project) return;
    try {
      const sections = (tpl.sectionTitles ?? ['Introduction']).map((t, i) => ({
        key: `sec-${i + 1}`,
        title: t,
        content: '',
      }));
      const saved = await invokeCore<{ id?: string; draft?: { id?: string } }>('drafts.save', {
        projectId: project.id,
        draft: {
          title: tpl.name ?? tpl.id,
          templateId: tpl.id,
          latexSource: tpl.latexSource ?? latexSource,
          sections,
        },
      });
      const createdId = saved?.draft?.id ?? saved?.id;
      if (tpl.latexSource) setLatexSource(tpl.latexSource);
      setStatus(`已从模板「${tpl.name ?? tpl.id}」创建新草稿。`);
      await loadDrafts(project.id, createdId, true);
    } catch (e) {
      setStatus(`从模板新建失败：${String(e)}`);
    }
  }

  async function createSnapshot() {
    if (!project || !selectedDraftId) return;
    try {
      await invokeCore('drafts.snapshot', {
        projectId: project.id,
        draftId: selectedDraftId,
        label: snapLabel.trim() || '手动快照',
      });
      setSnapLabel('');
      setStatus('已创建草稿版本快照。');
      await loadVersions(project.id, selectedDraftId);
    } catch (e) {
      setStatus(`创建快照失败：${String(e)}`);
    }
  }

  async function restoreVersion(versionId: string) {
    if (!project || !selectedDraftId) return;
    try {
      await invokeCore('drafts.snapshot', {
        projectId: project.id,
        draftId: selectedDraftId,
        label: '恢复前自动快照',
      });
      await invokeCore('drafts.restore', {
        projectId: project.id,
        draftId: selectedDraftId,
        versionId,
      });
      setStatus('已自动备份当前版本并恢复选定快照。');
      await loadDocument(project.id, selectedDraftId, true);
      await loadVersions(project.id, selectedDraftId);
    } catch (e) {
      setStatus(`恢复版本失败：${String(e)}`);
    }
  }

  async function checkLatexEngine() {
    try {
      const res = await invokeCore<Record<string, unknown>>('latex.status');
      setLatexStatus(res);
      setStatus(res.available ? '已检测到本机 Tectonic 排版引擎。' : '未检测到本机 Tectonic 排版引擎。');
    } catch (e) {
      setStatus(`检测 Tectonic 失败：${String(e)}`);
    }
  }

  async function compileLatex() {
    setCompileBusy(true);
    try {
      const res = await invokeCore<{
        compiled?: boolean;
        pdfBase64?: string;
        log?: string;
        error?: string;
        errors?: Array<{ line?: number; message?: string; detail?: string }>;
      }>('latex.compile', {
        source: latexSource,
        documentId: selectedDraftId || 'scratch',
      });
      setCompileLog(
        res.log ||
          res.error ||
          (res.errors ?? []).map((e) => (e.line ? `L${e.line}: ` : '') + (e.message ?? e.detail ?? '')).join('\n'),
      );
      if (res.compiled && res.pdfBase64) {
        replacePreviewUrl(base64ToBlobUrl(res.pdfBase64, 'application/pdf'));
        setStatus('LaTeX 编译成功，已更新右侧真实 PDF 预览。');
      } else {
        setStatus(
          res.error
            ? `LaTeX 编译未通过：${res.error}`
            : `LaTeX 编译未通过（保留上一次成功预览），共 ${res.errors?.length ?? 0} 条错误。`,
        );
      }
    } catch (e) {
      setStatus(`LaTeX 编译失败：${String(e)}`);
    } finally {
      setCompileBusy(false);
    }
  }

  async function loadVcs(projectId: string) {
    try {
      const [st, lg] = await Promise.all([
        invokeCore<Record<string, unknown>>('vcs.status', { projectId }).catch(() => null),
        invokeCore<{ commits?: Array<{ hash?: string; shortHash?: string; message?: string; at?: string }> }>(
          'vcs.log',
          { projectId, limit: 20 },
        ).catch(() => ({ commits: [] })),
      ]);
      setVcsStatus(st);
      setVcsLog(lg.commits ?? []);
    } catch {
      // ignore
    }
  }

  async function initVcs() {
    if (!project) return;
    try {
      await invokeCore('vcs.init', { projectId: project.id });
      setStatus('已初始化课题本地 Git 版本库（仅跟踪 .sciark/state.json）。');
      await loadVcs(project.id);
    } catch (e) {
      setStatus(`初始化本地版本库失败：${String(e)}`);
    }
  }

  async function commitVcs() {
    if (!project || !commitMsg.trim()) return;
    try {
      const res = await invokeCore<{ created?: boolean }>('vcs.commit', {
        projectId: project.id,
        message: commitMsg.trim(),
      });
      setCommitMsg('');
      setStatus(
        res.created === false
          ? '当前草稿状态与最近提交一致，无需重复提交。'
          : '已提交草稿状态快照到本地 Git。',
      );
      await loadVcs(project.id);
    } catch (e) {
      setStatus(`提交失败：${String(e)}`);
    }
  }

  async function viewVcsDiff(hash: string) {
    if (!project || !hash) return;
    try {
      const res = await invokeCore<{ patch?: string }>('vcs.diff', {
        projectId: project.id,
        hash,
      });
      setVcsDiffText(res.patch || '（无差异输出）');
    } catch (e) {
      setStatus(`读取差异失败：${String(e)}`);
    }
  }

  function selectSection(sec: DocSection) {
    const key = sec.sectionKey ?? sec.key ?? '';
    setSelectedSectionKey(key);
    setEditorText(sec.content ?? '');
    setDiagnostics([]);
  }

  async function saveSection() {
    if (!project || !selectedDraftId || !selectedSectionKey) return;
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
      setStatus(`已保存章节（CAS 乐观锁 · 修订 ${nextRev}）。`);
    } catch (e) {
      setStatus(`保存失败（若为版本冲突，请先重新载入以保护最新修订）：${String(e)}`);
    }
  }

  async function runLatexLint() {
    try {
      const res = await invokeCore<{
        findings?: Array<{ severity: string; line: number; rule: string; detail?: string; message?: string }>;
      }>('latex.lint', { source: latexSource });
      const findings = res.findings ?? [];
      setLintFindings(findings);
      setStatus(findings.length === 0 ? 'LaTeX 10 项检查全部通过。' : `发现 ${findings.length} 条格式提示。`);
    } catch (e) {
      setStatus(`LaTeX 检查失败：${String(e)}`);
    }
  }

  async function renderRefs() {
    if (!project) return;
    try {
      const cslRes = await invokeCore<{ entries?: string[] }>('csl.render', {
        projectId: project.id,
        styleId: style,
      });
      const lines = cslRes.entries ?? [];
      setRefsOut(lines.join('\n'));
      setStatus(`已按 ${style} 渲染课题参考文献（${lines.length} 条）。`);
    } catch {
      try {
        const res = await invokeCore<{ output?: string }>('reference.render', {
          projectId: project.id,
          style: style.startsWith('gb-t-7714') ? 'gb-t-7714' : style.startsWith('apa') ? 'author-date-apa' : style,
        });
        setRefsOut(res.output ?? '');
        setStatus(`已按 ${style} 渲染课题参考文献。`);
      } catch (e) {
        setStatus(`参考文献渲染失败：${String(e)}`);
      }
    }
  }

  async function exportDraftFormat(format: 'markdown' | 'html' | 'latex' | 'docx' | 'typst') {
    if (!project || !selectedDraftId) return;
    try {
      if (format === 'docx') {
        const res = await invokeCore<Record<string, unknown>>('drafts.exportDocx', {
          projectId: project.id,
          draftId: selectedDraftId,
        });
        setExportOut(JSON.stringify(res, null, 2));
        setStatus(`已导出 DOCX 文档：${String(res.path ?? '')}`);
      } else if (format === 'typst') {
        const res = await invokeCore<{ source?: string; typst?: string }>('drafts.exportTypst', {
          projectId: project.id,
          draftId: selectedDraftId,
        });
        setExportOut(res.source ?? res.typst ?? JSON.stringify(res, null, 2));
        setStatus('已生成 Typst 源码。');
      } else {
        const res = await invokeCore<Record<string, unknown>>('drafts.export', {
          projectId: project.id,
          draftId: selectedDraftId,
          format,
        });
        setExportOut(JSON.stringify(res, null, 2));
        setStatus(`已导出 ${format.toUpperCase()} 格式至课题导出目录。`);
      }
    } catch (e) {
      setStatus(`导出 ${format} 失败：${String(e)}`);
    }
  }

  async function generateLetter() {
    if (!project) return;
    try {
      const res = await invokeCore<{ content?: string; markdown?: string }>('letter.draft', {
        projectId: project.id,
        kind: letterKind,
        journal: letterJournal.trim() || undefined,
      });
      setLetterOut(res.markdown ?? res.content ?? JSON.stringify(res, null, 2));
      setStatus(`已生成 ${letterKind === 'cover' ? 'Cover Letter 投稿信' : 'Rebuttal 审稿回复信'} 骨架。`);
    } catch (e) {
      setStatus(`生成信函失败：${String(e)}`);
    }
  }

  return (
    <div className="p-6 space-y-5 max-w-7xl mx-auto">
      <div>
        <div className="station-eyebrow">05 成稿 · CAS 章节、诊断、排版预览、多格式导出与本地 Git</div>
        <h1 className="text-2xl font-bold text-[#0F172A] mt-1">写作、排版预览与版本控制</h1>
      </div>

      {status && (
        <div className="status-banner">
          <span>{status}</span>
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
        </div>
      )}

      <div className="tab-bar">
        {[
          { id: 'compose' as const, label: 'CAS 编辑', key: 'Alt+1' },
          { id: 'preview' as const, label: 'LaTeX 预览', key: 'Alt+2' },
          { id: 'versions' as const, label: `模板版本 (${versions.length})`, key: 'Alt+3' },
          { id: 'latex' as const, label: '10 项检查', key: 'Alt+4' },
          { id: 'refs' as const, label: '参考文献', key: 'Alt+5' },
          { id: 'vcs' as const, label: '本地 Git', key: 'Alt+6' },
          { id: 'export' as const, label: '导出与信函', key: 'Alt+7' },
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

      {tab === 'compose' && (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4">
          <section className="card-raised p-5 space-y-3 lg:col-span-2">
            <div className="flex flex-nowrap items-center gap-2">
              <select
                className="input-field flex-1 min-w-[140px] text-xs"
                value={selectedDraftId}
                onChange={(e) => {
                  setSelectedDraftId(e.target.value);
                  if (project && e.target.value) {
                    void loadDocument(project.id, e.target.value);
                    void loadVersions(project.id, e.target.value);
                  }
                }}
              >
                {drafts.length === 0 && <option value="">暂无草稿</option>}
                {drafts.map((d) => <option key={d.id} value={d.id}>{d.title || d.id}</option>)}
              </select>
              {doc && <span className="badge badge-slate font-mono-code whitespace-nowrap shrink-0">修订 {doc.revision ?? 0}</span>}
              <button
                type="button"
                className="btn-secondary text-xs py-1 whitespace-nowrap shrink-0"
                disabled={!project || !selectedDraftId}
                onClick={() => project && selectedDraftId && void loadDocument(project.id, selectedDraftId)}
              >
                重新载入
              </button>
              <button
                type="button"
                className="btn-secondary text-xs py-1 whitespace-nowrap shrink-0"
                disabled={!project || !selectedDraftId || !selectedSectionKey}
                onClick={() => void runDiagnostics()}
              >
                写作诊断
              </button>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {(doc?.sections ?? []).map((sec) => {
                const key = sec.sectionKey ?? sec.key ?? '';
                return (
                  <button
                    key={key}
                    type="button"
                    onClick={() => selectSection(sec)}
                    className={`px-2.5 py-1 rounded-lg text-xs cursor-pointer ${
                      selectedSectionKey === key
                        ? 'bg-[#CCFBF1] text-[#0F766E] font-semibold border border-[#0D9488]'
                        : 'bg-[#F8FAFC] text-[#475569] border border-[#E2E8F0]'
                    }`}
                  >
                    {sec.title || key}
                  </button>
                );
              })}
            </div>

            <textarea
              className="input-field min-h-[280px] leading-relaxed"
              value={editorText}
              onChange={(e) => setEditorText(e.target.value)}
              placeholder="在此编辑章节正文（保存时自动归一化为 LF 并执行 baseRevision 校验）…"
            />

            <div className="flex justify-end">
              <button
                type="button"
                className="btn-primary text-xs"
                title="保存当前章节 (Ctrl+S)"
                disabled={!project || !selectedDraftId || !selectedSectionKey}
                onClick={() => void saveSection()}
              >
                保存当前章节 (CAS)
              </button>
            </div>
          </section>

          <section className="card-raised p-4 space-y-2.5 text-xs">
            <h2 className="text-sm font-semibold text-[#0F172A]">确定性写作诊断（{diagnostics.length}）</h2>
            <p className="text-[#64748B]">检测长句、限定词堆叠、模板腔与重复句（不联网、不擅自改写原文）。</p>
            <div className="space-y-2 max-h-[340px] overflow-y-auto">
              {diagnostics.map((d, i) => (
                <div key={i} className="p-2.5 rounded-lg bg-[#FFFBEB] border border-[#FDE68A] space-y-1">
                  <div className="flex items-center justify-between gap-2 font-mono-code text-[10px] text-[#92400E]">
                    <span>{d.kind ?? d.severity ?? 'hint'}</span>
                    {d.blockIndex !== undefined && <span>P{d.blockIndex + 1}</span>}
                  </div>
                  <div className="text-[#0F172A]">{d.message ?? d.excerpt ?? JSON.stringify(d)}</div>
                  {d.hint && <div className="text-[#64748B] text-[11px]">建议：{d.hint}</div>}
                </div>
              ))}
              {diagnostics.length === 0 && (
                <div className="py-8 text-center text-[#64748B]">点击「写作诊断」检查当前章节。</div>
              )}
            </div>
          </section>
        </div>
      )}

      {tab === 'preview' && (
        <section className="card-raised p-5 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <button type="button" className="btn-secondary text-xs" onClick={() => void checkLatexEngine()}>检测 Tectonic 引擎</button>
            <button type="button" className="btn-primary text-xs" disabled={compileBusy} onClick={() => void compileLatex()}>
              {compileBusy ? '编译中…' : '开始编译并预览'}
            </button>
            {latexStatus && (
              <span className="text-[11px] font-mono-code text-[#475569]">
                {latexStatus.available ? '引擎就绪' : '引擎未安装 / 需设置 SCIARK_TECTONIC'}
              </span>
            )}
          </div>
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <textarea className="input-field font-mono-code text-xs min-h-[380px]" value={latexSource} onChange={(e) => setLatexSource(e.target.value)} />
            <div className="rounded-xl border border-[#E2E8F0] bg-[#F8FAFC] min-h-[380px] overflow-hidden flex items-center justify-center">
              {previewUrl ? (
                <iframe title="LaTeX PDF 预览" src={previewUrl} className="w-full h-[380px] border-0" />
              ) : (
                <div className="text-xs text-[#64748B] p-6 text-center">尚未编译；点击「开始编译并预览」调用本机 Tectonic 生成真实 PDF。</div>
              )}
            </div>
          </div>
          {compileLog && (
            <pre className="p-2.5 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code max-h-40 overflow-y-auto whitespace-pre-wrap">
              {compileLog}
            </pre>
          )}
        </section>
      )}

      {tab === 'versions' && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <section className="card-raised p-4 space-y-2.5 text-xs">
            <h2 className="text-sm font-semibold text-[#0F172A]">从模板新建草稿</h2>
            {templates.length === 0 ? (
              <div className="text-[#64748B]">暂无模板数据。</div>
            ) : (
              <ul className="divide-y divide-[#E2E8F0]">
                {templates.map((tpl) => (
                  <li key={tpl.id} className="py-2 flex items-center justify-between gap-2">
                    <div>
                      <div className="font-medium text-[#0F172A]">
                        {tpl.name ?? tpl.id}{' '}
                        <span className="font-mono-code text-[#64748B]">{tpl.language ?? ''}</span>
                      </div>
                      <div className="text-[#64748B]">{tpl.description ?? ''}</div>
                    </div>
                    <button type="button" className="btn-secondary text-[11px] py-1 px-2 shrink-0" disabled={!project} onClick={() => void createFromTemplate(tpl)}>
                      创建
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </section>

          <section className="card-raised p-4 space-y-2.5 text-xs">
            <h2 className="text-sm font-semibold text-[#0F172A]">草稿版本历史</h2>
            <div className="flex gap-2">
              <input className="input-field text-xs" value={snapLabel} onChange={(e) => setSnapLabel(e.target.value)} placeholder="快照说明…" />
              <button type="button" className="btn-primary text-xs shrink-0" disabled={!project || !selectedDraftId} onClick={() => void createSnapshot()}>
                保存快照
              </button>
            </div>
            <ul className="divide-y divide-[#E2E8F0] max-h-64 overflow-y-auto">
              {versions.map((v) => (
                <li key={v.id} className="py-2 flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="font-medium text-[#0F172A] truncate">{v.label || '未命名快照'}</div>
                    <div className="font-mono-code text-[11px] text-[#64748B]">{v.wordCount ?? 0} 字 · {v.createdAt ?? ''}</div>
                  </div>
                  <button type="button" className="btn-secondary text-[11px] py-0.5 px-2 shrink-0" onClick={() => void restoreVersion(v.id)}>
                    恢复
                  </button>
                </li>
              ))}
              {versions.length === 0 && <li className="py-3 text-[#64748B]">暂无快照。</li>}
            </ul>
          </section>
        </div>
      )}

      {tab === 'latex' && (
        <section className="card-raised p-5 space-y-3">
          <textarea className="input-field font-mono-code text-xs min-h-[180px]" value={latexSource} onChange={(e) => setLatexSource(e.target.value)} />
          <button type="button" className="btn-primary text-xs" onClick={() => void runLatexLint()}>运行 LaTeX 检查</button>
          <div className="space-y-1.5">
            {lintFindings.length === 0 ? (
              <div className="text-xs text-[#059669]">未发现语法或引用问题。</div>
            ) : (
              lintFindings.map((f, idx) => (
                <div key={idx} className="p-2.5 rounded-lg bg-[#FEF3C7]/60 border border-[#D97706]/30 text-xs">
                  <span className="font-mono-code text-[#92400E] mr-2">[{f.severity}] L{f.line} ({f.rule})</span>
                  <span className="text-[#0F172A]">{f.detail ?? f.message ?? ''}</span>
                </div>
              ))
            )}
          </div>
        </section>
      )}

      {tab === 'refs' && (
        <section className="card-raised p-5 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <select className="input-field max-w-[230px] text-xs" value={style} onChange={(e) => setStyle(e.target.value)}>
              <option value="gb-t-7714-2015-numeric">GB/T 7714-2015（顺序编码）</option>
              <option value="gb-t-7714-2015-author-date">GB/T 7714-2015（著者-出版年）</option>
              <option value="apa-7th">APA 7th</option>
              <option value="ieee">IEEE</option>
              <option value="nature">Nature</option>
              <option value="mla-9">MLA 9</option>
            </select>
            <button type="button" className="btn-primary text-xs" disabled={!project} onClick={() => void renderRefs()}>渲染参考文献</button>
            {refsOut && (
              <button type="button" className="btn-secondary text-xs" onClick={() => { void navigator.clipboard?.writeText(refsOut); setStatus('已复制参考文献列表。'); }}>
                复制全部
              </button>
            )}
          </div>
          <pre className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] text-xs font-mono-code text-[#0F172A] overflow-x-auto max-h-80 whitespace-pre-wrap">
            {refsOut || '选择样式并点击「渲染参考文献」。'}
          </pre>
        </section>
      )}

      {tab === 'vcs' && (
        <section className="card-raised p-5 space-y-3 text-xs">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="font-mono-code text-[#334155]">
              {vcsStatus?.initialized
                ? `已初始化 · 提交 ${String(vcsStatus.commits ?? 0)} · ${String(vcsStatus.headShort ?? '')}`
                : '尚未初始化本地 Git 版本库（仅跟踪 .sciark/state.json，绝不含 DB 与密钥）'}
            </div>
            <button type="button" className="btn-secondary text-xs" disabled={!project || Boolean(vcsStatus?.initialized)} onClick={() => void initVcs()}>
              初始化 Git
            </button>
          </div>
          <div className="flex gap-2">
            <input className="input-field text-xs" value={commitMsg} onChange={(e) => setCommitMsg(e.target.value)} placeholder="提交说明，例如：完成方法论初稿" />
            <button type="button" className="btn-primary text-xs shrink-0" disabled={!project || !vcsStatus?.initialized || !commitMsg.trim()} onClick={() => void commitVcs()}>
              提交快照
            </button>
          </div>
          <ul className="divide-y divide-[#E2E8F0] max-h-56 overflow-y-auto">
            {vcsLog.map((c, idx) => (
              <li key={c.hash ?? idx} className="py-1.5 flex items-center justify-between gap-2">
                <span className="text-[#0F172A] min-w-0 truncate">
                  <span className="font-mono-code text-[#0F766E] mr-2">{c.shortHash ?? ''}</span>
                  {c.message ?? ''}
                </span>
                <div className="flex items-center gap-2 shrink-0">
                  <span className="font-mono-code text-[#64748B] whitespace-nowrap">{c.at ?? ''}</span>
                  {c.hash && (
                    <button type="button" className="btn-ghost py-0 px-1.5 text-[#0F766E]" onClick={() => void viewVcsDiff(c.hash!)}>
                      查看 Diff
                    </button>
                  )}
                </div>
              </li>
            ))}
            {vcsLog.length === 0 && <li className="py-3 text-[#64748B]">暂无提交记录。</li>}
          </ul>
          {vcsDiffText && (
            <pre className="p-3 rounded-xl bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code max-h-64 overflow-auto whitespace-pre-wrap">
              {vcsDiffText}
            </pre>
          )}
        </section>
      )}

      {tab === 'export' && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 text-xs">
          <section className="card-raised p-5 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">多格式文稿导出</h2>
            <p className="text-[#64748B]">导出文件写入课题工作目录 <code className="font-mono-code">exports/</code>，不覆盖原稿。</p>
            <div className="flex flex-wrap gap-2">
              {(['markdown', 'html', 'latex', 'docx', 'typst'] as const).map((fmt) => (
                <button
                  key={fmt}
                  type="button"
                  className={fmt === 'docx' ? 'btn-primary text-xs py-1.5' : 'btn-secondary text-xs py-1.5'}
                  disabled={!project || !selectedDraftId}
                  onClick={() => void exportDraftFormat(fmt)}
                >
                  导出 {fmt.toUpperCase()}
                </button>
              ))}
            </div>
            {exportOut && (
              <pre className="p-3 rounded-xl bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code max-h-60 overflow-auto whitespace-pre-wrap">
                {exportOut}
              </pre>
            )}
          </section>

          <section className="card-raised p-5 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">投稿信与审稿回复信骨架</h2>
            <div className="flex gap-2">
              <select className="input-field max-w-[150px] text-xs" value={letterKind} onChange={(e) => setLetterKind(e.target.value as 'cover' | 'rebuttal')}>
                <option value="cover">Cover Letter</option>
                <option value="rebuttal">Rebuttal 回复信</option>
              </select>
              <input className="input-field text-xs flex-1" value={letterJournal} onChange={(e) => setLetterJournal(e.target.value)} placeholder="目标期刊名称" />
              <button type="button" className="btn-primary text-xs shrink-0" disabled={!project} onClick={() => void generateLetter()}>
                生成骨架
              </button>
            </div>
            {letterOut && (
              <pre className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] text-xs font-mono-code text-[#0F172A] max-h-60 overflow-auto whitespace-pre-wrap">
                {letterOut}
              </pre>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
