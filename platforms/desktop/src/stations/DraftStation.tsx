import { useEffect, useRef, useState } from 'react';
import { base64ToBlobUrl, invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

type TabId = 'compose' | 'preview' | 'versions' | 'latex' | 'refs' | 'vcs';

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

export function DraftStation({ project }: { project: ProjectSummary | null }) {
  const [tab, setTab] = useState<TabId>('compose');
  const [drafts, setDrafts] = useState<DraftSummary[]>([]);
  const [selectedDraftId, setSelectedDraftId] = useState('');
  const [doc, setDoc] = useState<DocumentView | null>(null);
  const [selectedSectionKey, setSelectedSectionKey] = useState('');
  const [editorText, setEditorText] = useState('');
  const [latexSource, setLatexSource] = useState(
    '\\documentclass{article}\n\\begin{document}\n\\section{Introduction}\nSciArk keeps every claim grounded.\n\\end{document}\n',
  );
  const [lintFindings, setLintFindings] = useState<
    Array<{ severity: string; line: number; rule: string; message: string }>
  >([]);
  const [style, setStyle] = useState('gb-t-7714');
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
  const [commitMsg, setCommitMsg] = useState('');

  useShortcuts([
    { key: '1', alt: true, handler: () => setTab('compose') },
    { key: '2', alt: true, handler: () => setTab('preview') },
    { key: '3', alt: true, handler: () => setTab('versions') },
    { key: '4', alt: true, handler: () => setTab('latex') },
    { key: '5', alt: true, handler: () => setTab('refs') },
    { key: '6', alt: true, handler: () => setTab('vcs') },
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
    if (project?.id) {
      void loadDrafts(project.id);
      void loadVcs(project.id);
    }
    void loadTemplates();
  }, [project?.id]);

  async function loadDrafts(projectId: string) {
    try {
      const res = await invokeCore<{ drafts?: DraftSummary[] }>('drafts.list', { projectId });
      const list = res.drafts ?? [];
      setDrafts(list);
      const firstId = list[0]?.id ?? '';
      setSelectedDraftId(firstId);
      if (firstId) {
        await loadDocument(projectId, firstId);
        await loadVersions(projectId, firstId);
      } else {
        setDoc(null);
        setEditorText('');
        setVersions([]);
      }
    } catch (e) {
      setStatus(`读取文稿列表失败：${String(e)}`);
    }
  }

  async function loadDocument(projectId: string, draftId: string) {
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
      setStatus(`已载入文稿 · 修订 ${view.revision ?? 0}`);
    } catch (e) {
      setStatus(`载入结构化文稿失败：${String(e)}`);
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
      await invokeCore('drafts.save', {
        projectId: project.id,
        draft: {
          title: tpl.name ?? tpl.id,
          templateId: tpl.id,
          latexSource: tpl.latexSource ?? latexSource,
          sections,
        },
      });
      setStatus(`已从模板「${tpl.name ?? tpl.id}」创建新草稿。`);
      await loadDrafts(project.id);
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
      await loadDocument(project.id, selectedDraftId);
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
        errors?: Array<{ line?: number; message?: string }>;
      }>('latex.compile', {
        source: latexSource,
        documentId: selectedDraftId || 'scratch',
      });
      setCompileLog(res.log ?? '');
      if (res.compiled && res.pdfBase64) {
        replacePreviewUrl(base64ToBlobUrl(res.pdfBase64, 'application/pdf'));
        setStatus('LaTeX 编译成功，已更新右侧真实 PDF 预览。');
      } else {
        setStatus(`LaTeX 编译未通过（保留上一次成功预览），共 ${res.errors?.length ?? 0} 条错误。`);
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
      await invokeCore('vcs.commit', { projectId: project.id, message: commitMsg.trim() });
      setCommitMsg('');
      setStatus('已提交草稿状态快照到本地 Git。');
      await loadVcs(project.id);
    } catch (e) {
      setStatus(`提交失败：${String(e)}`);
    }
  }

  function selectSection(sec: DocSection) {
    const key = sec.sectionKey ?? sec.key ?? '';
    setSelectedSectionKey(key);
    setEditorText(sec.content ?? '');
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
        findings?: Array<{ severity: string; line: number; rule: string; message: string }>;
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
      const res = await invokeCore<{ output?: string }>('reference.render', {
        projectId: project.id,
        style,
      });
      setRefsOut(res.output ?? '');
      setStatus(`已按 ${style} 渲染课题参考文献。`);
    } catch (e) {
      setStatus(`参考文献渲染失败：${String(e)}`);
    }
  }

  return (
    <div className="p-6 space-y-5 max-w-7xl mx-auto">
      <div>
        <div className="text-[11px] font-semibold tracking-wider text-[#D97706]">
          05 成稿 · CAS 章节、LaTeX 编译预览、模板版本与本地 Git
        </div>
        <h1 className="text-2xl font-bold text-[#0F172A] mt-1">写作、排版预览与版本控制</h1>
      </div>

      {status && <div className="px-3 py-2 rounded-lg bg-[#CCFBF1] text-[#0F766E] text-xs">{status}</div>}

      <div className="flex flex-wrap gap-2 border-b border-[#E2E8F0] pb-2">
        {[
          { id: 'compose' as const, label: 'CAS 章节编辑', key: 'Alt+1' },
          { id: 'preview' as const, label: 'LaTeX 编译预览', key: 'Alt+2' },
          { id: 'versions' as const, label: `模板与版本 (${versions.length})`, key: 'Alt+3' },
          { id: 'latex' as const, label: 'LaTeX 10 项检查', key: 'Alt+4' },
          { id: 'refs' as const, label: 'CSL / GB/T 7714', key: 'Alt+5' },
          { id: 'vcs' as const, label: '本地 Git (GV-1)', key: 'Alt+6' },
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

      {tab === 'compose' && (
        <section className="card-raised p-5 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <select
              className="input-field max-w-xs text-xs"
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
              {drafts.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.title || d.id}
                </option>
              ))}
            </select>
            {doc && (
              <span className="text-[11px] font-mono-code px-2 py-1 rounded bg-[#F1F5F9] text-[#475569]">
                修订 {doc.revision ?? 0}
              </span>
            )}
            <button
              type="button"
              className="btn-secondary text-xs py-1"
              disabled={!project || !selectedDraftId}
              onClick={() => project && selectedDraftId && loadDocument(project.id, selectedDraftId)}
            >
              重新载入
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
                  className={`px-2.5 py-1 rounded text-xs cursor-pointer ${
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
            className="input-field min-h-[260px] leading-relaxed"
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
              onClick={saveSection}
            >
              保存当前章节 (CAS)
            </button>
          </div>
        </section>
      )}

      {tab === 'preview' && (
        <section className="card-raised p-5 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <button type="button" className="btn-secondary text-xs" onClick={checkLatexEngine}>
              检测 Tectonic 引擎
            </button>
            <button type="button" className="btn-primary text-xs" disabled={compileBusy} onClick={compileLatex}>
              {compileBusy ? '编译中…' : '开始编译并预览'}
            </button>
            {latexStatus && (
              <span className="text-[11px] font-mono-code text-[#475569]">
                {latexStatus.available ? '引擎就绪' : '引擎未安装 / 需设置 SCIARK_TECTONIC'}
              </span>
            )}
          </div>
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <textarea
              className="input-field font-mono-code text-xs min-h-[380px]"
              value={latexSource}
              onChange={(e) => setLatexSource(e.target.value)}
            />
            <div className="rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] min-h-[380px] overflow-hidden flex items-center justify-center">
              {previewUrl ? (
                <iframe title="LaTeX PDF 预览" src={previewUrl} className="w-full h-[380px] border-0" />
              ) : (
                <div className="text-xs text-[#64748B] p-6 text-center">
                  尚未编译；点击「开始编译并预览」调用本机 Tectonic 生成真实 PDF。
                </div>
              )}
            </div>
          </div>
          {compileLog && (
            <pre className="p-2.5 rounded bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code max-h-40 overflow-y-auto whitespace-pre-wrap">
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
                    <button
                      type="button"
                      className="btn-secondary text-[11px] py-1 px-2 shrink-0"
                      disabled={!project}
                      onClick={() => createFromTemplate(tpl)}
                    >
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
              <input
                className="input-field text-xs"
                value={snapLabel}
                onChange={(e) => setSnapLabel(e.target.value)}
                placeholder="快照说明…"
              />
              <button
                type="button"
                className="btn-primary text-xs shrink-0"
                disabled={!project || !selectedDraftId}
                onClick={createSnapshot}
              >
                保存快照
              </button>
            </div>
            <ul className="divide-y divide-[#E2E8F0] max-h-64 overflow-y-auto">
              {versions.map((v) => (
                <li key={v.id} className="py-2 flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="font-medium text-[#0F172A] truncate">{v.label || '未命名快照'}</div>
                    <div className="font-mono-code text-[11px] text-[#64748B]">
                      {v.wordCount ?? 0} 字 · {v.createdAt ?? ''}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn-secondary text-[11px] py-0.5 px-2 shrink-0"
                    onClick={() => restoreVersion(v.id)}
                  >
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
          <textarea
            className="input-field font-mono-code text-xs min-h-[180px]"
            value={latexSource}
            onChange={(e) => setLatexSource(e.target.value)}
          />
          <button type="button" className="btn-primary text-xs" onClick={runLatexLint}>
            运行 LaTeX 检查
          </button>
          <div className="space-y-1.5">
            {lintFindings.length === 0 ? (
              <div className="text-xs text-[#059669]">未发现语法或引用问题。</div>
            ) : (
              lintFindings.map((f, idx) => (
                <div key={idx} className="p-2.5 rounded-lg bg-[#FEF3C7]/60 border border-[#D97706]/30 text-xs">
                  <span className="font-mono-code text-[#92400E] mr-2">
                    [{f.severity}] L{f.line} ({f.rule})
                  </span>
                  <span className="text-[#0F172A]">{f.message}</span>
                </div>
              ))
            )}
          </div>
        </section>
      )}

      {tab === 'refs' && (
        <section className="card-raised p-5 space-y-3">
          <div className="flex flex-wrap items-center gap-2">
            <select
              className="input-field max-w-[190px] text-xs"
              value={style}
              onChange={(e) => setStyle(e.target.value)}
            >
              <option value="gb-t-7714">GB/T 7714-2015</option>
              <option value="apa">APA 7th</option>
              <option value="ieee">IEEE</option>
              <option value="nature">Nature</option>
            </select>
            <button type="button" className="btn-primary text-xs" disabled={!project} onClick={renderRefs}>
              渲染参考文献
            </button>
          </div>
          <pre className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-xs font-mono-code text-[#0F172A] overflow-x-auto max-h-80 whitespace-pre-wrap">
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
            <button
              type="button"
              className="btn-secondary text-xs"
              disabled={!project || Boolean(vcsStatus?.initialized)}
              onClick={initVcs}
            >
              初始化 Git
            </button>
          </div>
          <div className="flex gap-2">
            <input
              className="input-field text-xs"
              value={commitMsg}
              onChange={(e) => setCommitMsg(e.target.value)}
              placeholder="提交说明，例如：完成方法论初稿"
            />
            <button
              type="button"
              className="btn-primary text-xs shrink-0"
              disabled={!project || !vcsStatus?.initialized || !commitMsg.trim()}
              onClick={commitVcs}
            >
              提交快照
            </button>
          </div>
          <ul className="divide-y divide-[#E2E8F0] max-h-64 overflow-y-auto">
            {vcsLog.map((c, idx) => (
              <li key={c.hash ?? idx} className="py-1.5 flex justify-between gap-2">
                <span className="text-[#0F172A]">
                  <span className="font-mono-code text-[#0F766E] mr-2">{c.shortHash ?? ''}</span>
                  {c.message ?? ''}
                </span>
                <span className="font-mono-code text-[#64748B] shrink-0">{c.at ?? ''}</span>
              </li>
            ))}
            {vcsLog.length === 0 && <li className="py-3 text-[#64748B]">暂无提交记录。</li>}
          </ul>
        </section>
      )}
    </div>
  );
}
