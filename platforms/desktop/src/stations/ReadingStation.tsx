import { useEffect, useRef, useState } from 'react';
import { base64ToBlobUrl, desktopApi, invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

interface PaperRow {
  id: string;
  title: string;
  authors?: string[];
  year?: number | null;
  venue?: string;
  hasPdf?: boolean;
  pdfSize?: number;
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
  const [papers, setPapers] = useState<PaperRow[]>([]);
  const [evidence, setEvidence] = useState<EvidenceCard[]>([]);
  const [query, setQuery] = useState('');
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [pdfImportPath, setPdfImportPath] = useState('');
  const [risImportPath, setRisImportPath] = useState('');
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
    { key: 'l', ctrl: true, handler: () => searchInputRef.current?.focus() },
    { key: '/', allowInInput: false, handler: () => searchInputRef.current?.focus() },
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
      handler: () => {
        if (activePaper) closePdf();
      },
    },
  ]);

  function replacePdfUrl(next: string | null) {
    if (blobRef.current) {
      URL.revokeObjectURL(blobRef.current);
    }
    blobRef.current = next;
    setPdfBlobUrl(next);
  }

  useEffect(() => {
    return () => {
      if (blobRef.current) {
        URL.revokeObjectURL(blobRef.current);
      }
    };
  }, []);

  useEffect(() => {
    if (project?.id) {
      void refresh(project.id);
      closePdf();
    }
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
      setStatus(`RIS 导入完成：${JSON.stringify(res)}`);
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
    <div className="p-6 space-y-5 max-w-7xl mx-auto">
      <div>
        <div className="text-[11px] font-semibold tracking-wider text-[#D97706]">
          03 研读 · PDF 阅读/标注、RIS 导入与证据溯源
        </div>
        <h1 className="text-2xl font-bold text-[#0F172A] mt-1">文献库、标注导出与证据卡</h1>
      </div>

      {status && <div className="px-3 py-2 rounded-lg bg-[#CCFBF1] text-[#0F766E] text-xs">{status}</div>}

      <section className="card-raised p-4 grid grid-cols-1 md:grid-cols-2 gap-3">
        <div className="flex gap-2">
          <input
            className="input-field text-xs font-mono-code"
            value={pdfImportPath}
            onChange={(e) => setPdfImportPath(e.target.value)}
            placeholder="本机 PDF 绝对路径…"
          />
          <button type="button" className="btn-secondary text-xs shrink-0" disabled={!project} onClick={importPdf}>
            导入 PDF
          </button>
        </div>
        <div className="flex gap-2">
          <input
            className="input-field text-xs font-mono-code"
            value={risImportPath}
            onChange={(e) => setRisImportPath(e.target.value)}
            placeholder="本机 .ris 文件绝对路径…"
          />
          <button type="button" className="btn-secondary text-xs shrink-0" disabled={!project} onClick={importRis}>
            导入 RIS
          </button>
        </div>
      </section>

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
            <div className="lg:col-span-2 h-[480px] rounded-lg overflow-hidden border border-[#E2E8F0] bg-[#F8FAFC]">
              <iframe title="PDF 预览" src={pdfBlobUrl} className="w-full h-full border-0" />
            </div>

            <div className="space-y-3 text-xs">
              <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-2">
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
                <input
                  className="input-field text-xs"
                  value={annQuote}
                  onChange={(e) => setAnnQuote(e.target.value)}
                  placeholder="原文摘录（可选）"
                />
                <input
                  className="input-field text-xs"
                  value={annNote}
                  onChange={(e) => setAnnNote(e.target.value)}
                  placeholder="批注备注（可选）"
                />
                <button type="button" className="btn-primary text-xs w-full" title="保存标注 (Ctrl+S)" onClick={saveAnnotation}>
                  保存标注
                </button>
              </div>

              <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-2">
                <div className="font-semibold text-[#0F172A]">导出标注 PDF（压平副本，不改原件）</div>
                <input
                  className="input-field text-xs font-mono-code"
                  value={exportPages}
                  onChange={(e) => setExportPages(e.target.value)}
                  placeholder="页码范围如 1,3-5（留空为全部）"
                />
                <label className="flex items-center gap-2 text-[#334155]">
                  <input
                    type="checkbox"
                    checked={includeNotes}
                    onChange={(e) => setIncludeNotes(e.target.checked)}
                  />
                  包含备注标记
                </label>
                <div className="flex gap-2">
                  <button type="button" className="btn-secondary text-xs flex-1" title="导出标注 PDF (Ctrl+Shift+E)" onClick={exportAnnotatedPdf}>
                    导出 PDF
                  </button>
                  {lastExportPath && (
                    <button
                      type="button"
                      className="btn-secondary text-xs"
                      onClick={() => desktopApi.revealFile(lastExportPath).catch((e) => setStatus(String(e)))}
                    >
                      定位文件
                    </button>
                  )}
                </div>
              </div>

              <div className="max-h-48 overflow-y-auto space-y-1.5">
                {annotations.map((a) => (
                  <div key={a.id} className="p-2 rounded border border-[#E2E8F0] bg-white flex justify-between gap-2">
                    <div className="min-w-0">
                      <div className="font-mono-code text-[11px] flex items-center gap-1.5">
                        <span className="inline-block w-2.5 h-2.5 rounded-full" style={{ backgroundColor: a.color }} />
                        P{a.page} · {a.kind}
                      </div>
                      {(a.quote || a.note) && (
                        <div className="text-[#334155] truncate">{a.note || a.quote}</div>
                      )}
                    </div>
                    <button
                      type="button"
                      className="text-[#DC2626] text-[11px] cursor-pointer shrink-0"
                      onClick={() => deleteAnnotation(a.id)}
                    >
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

      <section className="card-raised p-5 space-y-3">
        <h2 className="text-sm font-semibold text-[#0F172A]">BM25 + 向量混合段落检索</h2>
        <div className="flex gap-2">
          <input
            ref={searchInputRef}
            className="input-field"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="输入关键词检索本地段落… (Ctrl+L 或 / 聚焦)"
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
              <li key={p.id} className="py-2 flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="text-sm font-medium text-[#0F172A]">{p.title}</div>
                  <div className="text-xs text-[#64748B]">
                    {(p.authors ?? []).slice(0, 3).join(', ')} {p.year ? `· ${p.year}` : ''}
                    {p.hasPdf && (
                      <span className="ml-2 px-1.5 py-0.5 rounded bg-[#D1FAE5] text-[#059669] font-mono-code text-[10px]">
                        PDF {p.pdfSize ? `· ${Math.max(1, Math.round(p.pdfSize / 1024))} KB` : ''}
                      </span>
                    )}
                  </div>
                </div>
                {p.hasPdf && (
                  <button
                    type="button"
                    className="btn-secondary text-[11px] py-1 px-2 shrink-0"
                    onClick={() => openPaperPdf(p)}
                  >
                    打开 PDF / 标注
                  </button>
                )}
              </li>
            ))}
            {papers.length === 0 && <li className="py-4 text-center text-xs text-[#64748B]">暂无文献</li>}
          </ul>
        </section>

        <section className="card-raised p-5 space-y-3">
          <div className="flex justify-between items-center">
            <h2 className="text-sm font-semibold text-[#0F172A]">证据卡（{evidence.length}）</h2>
            <button type="button" className="btn-secondary text-xs py-1" title="批量重验 (Ctrl+Shift+V)" disabled={!project} onClick={revalidateAll}>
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
