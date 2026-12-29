import { useEffect, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';

type TabId = 'compose' | 'latex' | 'refs';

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

export function DraftStation({ project }: { project: ProjectSummary | null }) {
  const [tab, setTab] = useState<TabId>('compose');
  const [drafts, setDrafts] = useState<DraftSummary[]>([]);
  const [selectedDraftId, setSelectedDraftId] = useState('');
  const [doc, setDoc] = useState<DocumentView | null>(null);
  const [selectedSectionKey, setSelectedSectionKey] = useState('');
  const [editorText, setEditorText] = useState('');
  const [latexSource, setLatexSource] = useState('\\section{Introduction}\nSciArk keeps every claim grounded \\cite{demo2026}.\n');
  const [lintFindings, setLintFindings] = useState<Array<{ severity: string; line: number; rule: string; message: string }>>([]);
  const [style, setStyle] = useState('gb-t-7714');
  const [refsOut, setRefsOut] = useState('');
  const [status, setStatus] = useState('');

  useEffect(() => {
    if (project?.id) {
      void loadDrafts(project.id);
    }
  }, [project?.id]);

  async function loadDrafts(projectId: string) {
    try {
      const res = await invokeCore<{ drafts?: DraftSummary[] }>('drafts.list', { projectId });
      const list = res.drafts ?? [];
      setDrafts(list);
      const firstId = list[0]?.id ?? '';
      setSelectedDraftId(firstId);
      if (firstId) await loadDocument(projectId, firstId);
      else {
        setDoc(null);
        setEditorText('');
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
      const res = await invokeCore<{ findings?: Array<{ severity: string; line: number; rule: string; message: string }> }>(
        'latex.lint',
        { source: latexSource },
      );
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
    <div className="p-6 space-y-5 max-w-5xl">
      <div>
        <div className="text-[11px] font-semibold tracking-wider text-[#D97706]">05 成稿 · 结构化编辑、LaTeX 检查与参考文献排版</div>
        <h1 className="text-2xl font-bold text-[#0F172A] mt-1">写作、检查与 CSL 引文渲染</h1>
      </div>

      {status && <div className="px-3 py-2 rounded-lg bg-[#CCFBF1] text-[#0F766E] text-xs">{status}</div>}

      <div className="flex gap-2 border-b border-[#E2E8F0] pb-2">
        {[
          { id: 'compose' as const, label: 'CAS 章节编辑' },
          { id: 'latex' as const, label: 'LaTeX 10 项检查' },
          { id: 'refs' as const, label: 'CSL / GB/T 7714' },
        ].map((t) => (
          <button
            key={t.id}
            type="button"
            onClick={() => setTab(t.id)}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
              tab === t.id ? 'bg-[#0D9488] text-white' : 'bg-[#F1F5F9] text-[#334155]'
            }`}
          >
            {t.label}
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
                if (project && e.target.value) void loadDocument(project.id, e.target.value);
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
              disabled={!project || !selectedDraftId || !selectedSectionKey}
              onClick={saveSection}
            >
              保存当前章节 (CAS)
            </button>
          </div>
        </section>
      )}

      {tab === 'latex' && (
        <section className="card-raised p-5 space-y-3">
          <textarea
            className="input-field font-mono-code text-xs min-h-[180px]"
            value={latexSource}
            onChange={(e) => setLatexSource(e.target.value)}
          />
          <button type="button" className="btn-primary text-xs" onClick={runLatexLint}>运行 LaTeX 检查</button>
          <div className="space-y-1.5">
            {lintFindings.length === 0 ? (
              <div className="text-xs text-[#059669]">未发现语法或引用问题。</div>
            ) : (
              lintFindings.map((f, idx) => (
                <div key={idx} className="p-2.5 rounded-lg bg-[#FEF3C7]/60 border border-[#D97706]/30 text-xs">
                  <span className="font-mono-code text-[#92400E] mr-2">[{f.severity}] L{f.line} ({f.rule})</span>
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
            <select className="input-field max-w-[190px] text-xs" value={style} onChange={(e) => setStyle(e.target.value)}>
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
    </div>
  );
}
