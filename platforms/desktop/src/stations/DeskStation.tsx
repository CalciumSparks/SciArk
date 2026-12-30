import { useEffect, useRef, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

type TabId = 'overview' | 'srs' | 'notes' | 'glossary';

interface PlanItem {
  id: string;
  kind: string;
  title: string;
  status: string;
}

interface PracticeStats {
  total: number;
  due: number;
  mastered?: number;
  masteryPercent?: number;
}

interface PracticeCard {
  id: string;
  front: string;
  back: string;
  intervalDays?: number;
  ease?: number;
  sourceStale?: boolean;
}

interface NoteRow {
  id: string;
  title: string;
  body: string;
  folder?: string;
  tags?: string[];
  updatedAt?: string;
}

interface GlossaryRow {
  id: string;
  term: string;
  definition: string;
  aliases?: string[];
}

export function DeskStation({
  project,
  onProjectUpdated,
  onProjectCreated,
  onSeedDemo,
}: {
  project: ProjectSummary | null;
  onProjectUpdated: () => void;
  onProjectCreated: (id: string) => void | Promise<void>;
  onSeedDemo: () => void;
}) {
  const [tab, setTab] = useState<TabId>('overview');
  const [title, setTitle] = useState(project?.title ?? '');
  const [field, setField] = useState(project?.field ?? '');
  const [question, setQuestion] = useState(project?.question ?? '');
  const [summary, setSummary] = useState(project?.summary ?? '');
  const [stage, setStage] = useState(project?.stage ?? 'question');
  const [researchType, setResearchType] = useState(project?.researchType ?? 'empirical');

  const [paperCount, setPaperCount] = useState(0);
  const [evidenceCount, setEvidenceCount] = useState(0);
  const [plans, setPlans] = useState<PlanItem[]>([]);
  const [newPlan, setNewPlan] = useState('');
  const [icsOut, setIcsOut] = useState('');
  const [stats, setStats] = useState<PracticeStats>({ total: 0, due: 0, masteryPercent: 0 });
  const [cards, setCards] = useState<PracticeCard[]>([]);
  const [flippedId, setFlippedId] = useState<string | null>(null);

  // Notes CRUD
  const [notes, setNotes] = useState<NoteRow[]>([]);
  const [noteTitle, setNoteTitle] = useState('');
  const [noteFolder, setNoteFolder] = useState('');
  const [noteBody, setNoteBody] = useState('');

  // Glossary CRUD
  const [glossary, setGlossary] = useState<GlossaryRow[]>([]);
  const [glossTerm, setGlossTerm] = useState('');
  const [glossDef, setGlossDef] = useState('');
  const [glossAliases, setGlossAliases] = useState('');

  // New project form
  const [showNewProject, setShowNewProject] = useState(false);
  const [newProjTitle, setNewProjTitle] = useState('');
  const [newProjField, setNewProjField] = useState('');
  const [newProjQuestion, setNewProjQuestion] = useState('');

  const [status, setStatus] = useState('');
  const planInputRef = useRef<HTMLInputElement>(null);

  useShortcuts([
    { key: '1', alt: true, handler: () => setTab('overview') },
    { key: '2', alt: true, handler: () => setTab('srs') },
    { key: '3', alt: true, handler: () => setTab('notes') },
    { key: '4', alt: true, handler: () => setTab('glossary') },
    {
      key: 's',
      ctrl: true,
      handler: () => {
        if (project) void saveProfile();
      },
    },
    {
      key: 'n',
      ctrl: true,
      shift: true,
      handler: () => {
        setTab('overview');
        window.setTimeout(() => planInputRef.current?.focus(), 0);
      },
    },
    {
      key: 'g',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) void generateCards();
      },
    },
  ]);

  useEffect(() => {
    setTitle(project?.title ?? '');
    setField(project?.field ?? '');
    setQuestion(project?.question ?? '');
    setSummary(project?.summary ?? '');
    setStage(project?.stage ?? 'question');
    setResearchType(project?.researchType ?? 'empirical');
    setFlippedId(null);
    setIcsOut('');
    if (project?.id) {
      void loadAll(project.id);
    }
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id) void loadAll(project.id);
    };
    const onNewProject = () => setShowNewProject(true);
    window.addEventListener('sciark:refresh', onRefresh);
    window.addEventListener('sciark:new-project', onNewProject);
    return () => {
      window.removeEventListener('sciark:refresh', onRefresh);
      window.removeEventListener('sciark:new-project', onNewProject);
    };
  }, [project?.id]);

  async function loadAll(projectId: string) {
    try {
      const [planRes, statRes, cardRes, pRes, eRes, nRes, gRes] = await Promise.all([
        invokeCore<{ items?: PlanItem[] }>('plan.list', { projectId }),
        invokeCore<PracticeStats>('practice.stats', { projectId }),
        invokeCore<{ cards?: PracticeCard[] }>('practice.due', { projectId, limit: 50 }),
        invokeCore<{ total?: number; papers?: unknown[] }>('papers.list', { projectId, limit: 1 }).catch(() => ({ total: 0 })),
        invokeCore<{ cards?: unknown[] }>('evidence.list', { projectId }).catch(() => ({ cards: [] })),
        invokeCore<{ notes?: NoteRow[] }>('notes.list', { projectId }).catch(() => ({ notes: [] })),
        invokeCore<{ terms?: GlossaryRow[] }>('glossary.list', { projectId }).catch(() => ({ terms: [] })),
      ]);
      setPlans(planRes.items ?? []);
      setStats({
        total: statRes.total ?? 0,
        due: statRes.due ?? 0,
        mastered: statRes.mastered ?? 0,
        masteryPercent: statRes.masteryPercent ?? 0,
      });
      setCards(cardRes.cards ?? []);
      setPaperCount(pRes.total ?? (Array.isArray((pRes as { papers?: unknown[] }).papers) ? (pRes as { papers?: unknown[] }).papers!.length : 0));
      setEvidenceCount(eRes.cards?.length ?? 0);
      setNotes(nRes.notes ?? []);
      setGlossary(gRes.terms ?? []);
    } catch (e) {
      setStatus(`加载案头数据失败：${String(e)}`);
    }
  }

  async function createProject() {
    const t = newProjTitle.trim();
    if (!t) {
      setStatus('请填写新课题标题。');
      return;
    }
    try {
      const created = await invokeCore<ProjectSummary>('projects.create', {
        title: t,
        field: newProjField.trim(),
        question: newProjQuestion.trim(),
      });
      setNewProjTitle('');
      setNewProjField('');
      setNewProjQuestion('');
      setShowNewProject(false);
      setStatus(`已创建空白课题：${created.title}`);
      await onProjectCreated(created.id);
    } catch (e) {
      setStatus(`创建课题失败：${String(e)}`);
    }
  }

  async function saveProfile() {
    if (!project) return;
    try {
      await invokeCore('projects.update', {
        id: project.id,
        title,
        field,
        question,
        summary,
        stage,
        researchType,
      });
      setStatus('课题信息已保存至本地 SQLite。');
      onProjectUpdated();
    } catch (e) {
      setStatus(`保存失败：${String(e)}`);
    }
  }

  async function addPlan() {
    if (!project || !newPlan.trim()) return;
    try {
      await invokeCore('plan.create', { projectId: project.id, kind: 'task', title: newPlan.trim() });
      setNewPlan('');
      await loadAll(project.id);
      setStatus('已新增计划项。');
    } catch (e) {
      setStatus(`新增计划失败：${String(e)}`);
    }
  }

  async function togglePlan(item: PlanItem) {
    if (!project) return;
    try {
      if (item.status === 'open') {
        await invokeCore('plan.complete', { projectId: project.id, id: item.id });
        setStatus(`已完成计划项：${item.title}`);
      } else {
        await invokeCore('plan.update', { projectId: project.id, id: item.id, status: 'open' });
        setStatus(`已重新打开计划项：${item.title}`);
      }
      await loadAll(project.id);
    } catch (e) {
      setStatus(`更新计划项失败：${String(e)}`);
    }
  }

  async function deletePlan(item: PlanItem) {
    if (!project) return;
    try {
      await invokeCore('plan.delete', { projectId: project.id, id: item.id });
      setStatus(`已删除计划项：${item.title}`);
      await loadAll(project.id);
    } catch (e) {
      setStatus(`删除计划项失败：${String(e)}`);
    }
  }

  async function exportIcs() {
    if (!project) return;
    try {
      const res = await invokeCore<{ ics?: string }>('plan.exportIcs', { projectId: project.id });
      setIcsOut(res.ics ?? '');
      setStatus('已生成计划日历（.ics 格式）。');
    } catch (e) {
      setStatus(`导出日历失败：${String(e)}`);
    }
  }

  async function generateCards() {
    if (!project) return;
    try {
      const res = await invokeCore<{ created?: number }>('practice.deck.generate', { projectId: project.id });
      setStatus(`已生成 ${res.created ?? 0} 张新复习卡。`);
      await loadAll(project.id);
    } catch (e) {
      setStatus(`生成复习卡失败：${String(e)}`);
    }
  }

  async function rateCard(cardId: string, rating: 'again' | 'hard' | 'good' | 'easy') {
    if (!project) return;
    try {
      const res = await invokeCore<{ intervalDays?: number }>('practice.attempt', {
        projectId: project.id,
        cardId,
        rating,
      });
      setFlippedId(null);
      setStatus(`已记录复习评分（${rating}），下次间隔 ${res.intervalDays ?? 1} 天。`);
      await loadAll(project.id);
    } catch (e) {
      setStatus(`记录复习评分失败：${String(e)}`);
    }
  }

  async function addNote() {
    if (!project || !noteTitle.trim()) return;
    try {
      await invokeCore('notes.create', {
        projectId: project.id,
        title: noteTitle.trim(),
        folder: noteFolder.trim() || undefined,
        body: noteBody.trim(),
        kind: 'note',
      });
      setNoteTitle('');
      setNoteFolder('');
      setNoteBody('');
      setStatus('已保存研究笔记。');
      await loadAll(project.id);
    } catch (e) {
      setStatus(`保存笔记失败：${String(e)}`);
    }
  }

  async function deleteNote(id: string) {
    if (!project) return;
    try {
      await invokeCore('notes.delete', { projectId: project.id, id });
      setStatus('已删除研究笔记。');
      await loadAll(project.id);
    } catch (e) {
      setStatus(`删除笔记失败：${String(e)}`);
    }
  }

  async function addGlossary() {
    if (!project || !glossTerm.trim() || !glossDef.trim()) return;
    try {
      const aliases = glossAliases
        .split(/[,，]/)
        .map((s) => s.trim())
        .filter(Boolean);
      await invokeCore('glossary.add', {
        projectId: project.id,
        term: glossTerm.trim(),
        definition: glossDef.trim(),
        aliases,
      });
      setGlossTerm('');
      setGlossDef('');
      setGlossAliases('');
      setStatus('已新增术语，可前往 SRS 复习卡一键生成背诵卡片。');
      await loadAll(project.id);
    } catch (e) {
      setStatus(`新增术语失败：${String(e)}`);
    }
  }

  async function deleteGlossary(id: string) {
    if (!project) return;
    try {
      await invokeCore('glossary.delete', { projectId: project.id, id });
      setStatus('已删除术语。');
      await loadAll(project.id);
    } catch (e) {
      setStatus(`删除术语失败：${String(e)}`);
    }
  }

  const newProjectForm = showNewProject && (
    <section className="card-raised p-5 space-y-3 border border-[#C7D2FE] bg-[#F5F7FF]/40">
      <div className="flex items-center justify-between">
        <h2 className="text-sm font-semibold text-[#0F172A]">新建空白课题</h2>
        <button type="button" className="btn-ghost" onClick={() => setShowNewProject(false)}>
          取消
        </button>
      </div>
      <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
        <input
          className="input-field text-sm"
          value={newProjTitle}
          onChange={(e) => setNewProjTitle(e.target.value)}
          placeholder="课题标题（必填）"
        />
        <input
          className="input-field text-sm"
          value={newProjField}
          onChange={(e) => setNewProjField(e.target.value)}
          placeholder="学科领域（可选）"
        />
      </div>
      <textarea
        className="input-field min-h-[64px] text-sm"
        value={newProjQuestion}
        onChange={(e) => setNewProjQuestion(e.target.value)}
        placeholder="核心研究问题（可选）"
      />
      <div className="flex justify-end">
        <button type="button" className="btn-primary text-xs" onClick={() => void createProject()}>
          创建并切换
        </button>
      </div>
    </section>
  );

  if (!project) {
    return (
      <div className="p-8 max-w-3xl mx-auto space-y-5">
        <div className="card-raised p-8 space-y-5">
          <div className="station-eyebrow">01 · 案头</div>
          <h1 className="text-2xl font-bold text-[#0F172A]">欢迎使用智研方舟 · SciArk</h1>
          <p className="text-sm text-[#334155] leading-relaxed">
            本地优先科研工作台：Rust + Tauri 2 静态直连 <code className="font-mono-code">sciark-core</code>（唯一 SQLite 写入者），内置 300+ 核心能力、零 IPC 隔离校园浏览器与 OS DPAPI 密钥库。
          </p>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs">
            <div className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0]">
              <div className="font-semibold text-[#0F172A]">1. 开放 + 校园发现</div>
              <div className="text-[#64748B] mt-0.5">多源聚合检索、高校 WebVPN / CARSI 接入、PRISMA 两轮筛选</div>
            </div>
            <div className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0]">
              <div className="font-semibold text-[#0F172A]">2. 证据溯源与综合</div>
              <div className="text-[#64748B] mt-0.5">PDF 标注导出、混合段落检索、冲突矩阵与研究版图</div>
            </div>
            <div className="p-3 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0]">
              <div className="font-semibold text-[#0F172A]">3. 复核与交付</div>
              <div className="text-[#64748B] mt-0.5">CAS 章节、写作诊断、DOCX/Typst/LaTeX 导出与合规护照</div>
            </div>
          </div>
          <div className="flex flex-wrap gap-2">
            <button type="button" className="btn-primary" onClick={onSeedDemo}>
              一键创建离线示范课题
            </button>
            <button type="button" className="btn-secondary" onClick={() => setShowNewProject((v) => !v)}>
              新建空白课题
            </button>
          </div>
        </div>
        {status && <div className="status-banner">{status}</div>}
        {newProjectForm}
      </div>
    );
  }

  return (
    <div className="p-6 space-y-5 max-w-6xl mx-auto">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="min-w-0 flex-1">
          <div className="station-eyebrow">01 案头 · 定题、计划、复习、笔记与术语</div>
          <h1 className="text-2xl font-bold text-[#0F172A] mt-1">{project.title}</h1>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            className="btn-secondary text-xs py-1.5 px-3"
            onClick={() => setShowNewProject((v) => !v)}
          >
            新建空白课题
          </button>
        </div>
      </div>

      <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
        <div className="card-raised px-4 py-3 flex items-center justify-between">
          <div>
            <div className="text-[11px] text-[#64748B]">课题文献</div>
            <div className="text-2xl font-bold text-[#0F172A]">{paperCount}</div>
          </div>
          <span className="badge badge-indigo">Papers</span>
        </div>
        <div className="card-raised px-4 py-3 flex items-center justify-between">
          <div>
            <div className="text-[11px] text-[#64748B]">证据卡</div>
            <div className="text-2xl font-bold text-[#0D9488]">{evidenceCount}</div>
          </div>
          <span className="badge badge-teal">Evidence</span>
        </div>
        <div className="card-raised px-4 py-3 flex items-center justify-between">
          <div>
            <div className="text-[11px] text-[#64748B]">计划项</div>
            <div className="text-2xl font-bold text-[#6366F1]">{plans.length}</div>
          </div>
          <span className="badge badge-slate">Plan</span>
        </div>
        <div className="card-raised px-4 py-3 flex items-center justify-between">
          <div>
            <div className="text-[11px] text-[#64748B]">今日到期复习</div>
            <div className="text-2xl font-bold text-[#D97706]">{stats.due}</div>
          </div>
          <span className="badge badge-amber">/{stats.total}</span>
        </div>
      </div>

      {status && (
        <div className="status-banner">
          <span>{status}</span>
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
        </div>
      )}

      {newProjectForm}

      <div className="tab-bar">
        {[
          { id: 'overview' as const, label: '概览与计划', key: 'Alt+1' },
          { id: 'srs' as const, label: `SRS 复习 (${cards.length})`, key: 'Alt+2' },
          { id: 'notes' as const, label: `研究笔记 (${notes.length})`, key: 'Alt+3' },
          { id: 'glossary' as const, label: `专业术语 (${glossary.length})`, key: 'Alt+4' },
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

      {tab === 'overview' && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
          <section className="card-raised p-5 space-y-3">
            <div className="text-sm font-semibold text-[#0F172A]">课题档案与研究问题</div>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              <input className="input-field text-sm sm:col-span-2" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="课题标题" />
              <input className="input-field text-xs sm:col-span-2" value={field} onChange={(e) => setField(e.target.value)} placeholder="学科领域" />
              <select className="input-field text-xs" value={researchType} onChange={(e) => setResearchType(e.target.value)}>
                <option value="empirical">实证研究</option>
                <option value="review">系统综述</option>
                <option value="theoretical">理论研究</option>
                <option value="methods">方法研究</option>
              </select>
              <select className="input-field text-xs" value={stage} onChange={(e) => setStage(e.target.value)}>
                <option value="question">定题</option>
                <option value="literature">文献</option>
                <option value="design">设计</option>
                <option value="data">数据</option>
                <option value="draft">写作</option>
                <option value="review">复核</option>
              </select>
            </div>
            <textarea
              className="input-field min-h-[72px] text-sm"
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
              placeholder="核心研究问题…"
            />
            <textarea
              className="input-field min-h-[60px] text-xs"
              value={summary}
              onChange={(e) => setSummary(e.target.value)}
              placeholder="研究摘要 / 背景备注…"
            />
            <div className="flex justify-end">
              <button type="button" className="btn-primary text-xs" title="保存课题信息 (Ctrl+S)" onClick={() => void saveProfile()}>
                保存课题信息
              </button>
            </div>
          </section>

          <section className="card-raised p-5 space-y-3">
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-sm font-semibold text-[#0F172A]">研究计划待办</h2>
              <div className="flex gap-1.5">
                <button type="button" className="btn-secondary text-xs py-1 px-2.5" onClick={() => void exportIcs()}>
                  导出 .ics
                </button>
                <button type="button" className="btn-secondary text-xs py-1 px-2.5" onClick={() => void loadAll(project.id)}>
                  刷新
                </button>
              </div>
            </div>
            <div className="flex gap-2">
              <input
                ref={planInputRef}
                className="input-field text-sm"
                value={newPlan}
                onChange={(e) => setNewPlan(e.target.value)}
                placeholder="新增里程碑或任务… (Ctrl+Shift+N 聚焦)"
                onKeyDown={(e) => e.key === 'Enter' && void addPlan()}
              />
              <button type="button" className="btn-primary shrink-0 text-xs" onClick={() => void addPlan()}>添加</button>
            </div>
            <ul className="divide-y divide-[#E2E8F0] text-sm max-h-60 overflow-y-auto">
              {plans.map((item) => (
                <li key={item.id} className="py-2 flex items-center justify-between gap-2">
                  <span className={`min-w-0 truncate ${item.status === 'done' ? 'line-through text-[#94A3B8]' : 'text-[#0F172A]'}`}>
                    {item.title}
                  </span>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <span className="badge badge-slate font-mono-code">{item.status}</span>
                    <button
                      type="button"
                      className="btn-secondary text-[11px] py-0.5 px-2"
                      onClick={() => void togglePlan(item)}
                    >
                      {item.status === 'open' ? '完成' : '重开'}
                    </button>
                    <button
                      type="button"
                      className="btn-danger text-[11px] py-0.5 px-2"
                      onClick={() => void deletePlan(item)}
                    >
                      删
                    </button>
                  </div>
                </li>
              ))}
              {plans.length === 0 && <li className="py-6 text-center text-xs text-[#64748B]">暂无计划项</li>}
            </ul>
            {icsOut && (
              <pre className="p-2.5 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code max-h-36 overflow-auto whitespace-pre-wrap">
                {icsOut}
              </pre>
            )}
          </section>
        </div>
      )}

      {tab === 'srs' && (
        <section className="card-raised p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold text-[#0F172A]">SRS 交互复习卡（到期 {cards.length} / 总计 {stats.total}）</h2>
              <p className="text-xs text-[#64748B]">
                掌握度 {Math.round(stats.masteryPercent ?? 0)}% · 已掌握 {stats.mastered ?? 0} 张（间隔 ≥ 7 天）
              </p>
            </div>
            <button type="button" className="btn-primary text-xs py-1.5" title="生成复习卡 (Ctrl+Shift+G)" onClick={() => void generateCards()}>
              从证据/术语生成
            </button>
          </div>
          <div className="h-2 w-full rounded-full bg-[#E2E8F0] overflow-hidden">
            <div className="h-full bg-[#0D9488] transition-all" style={{ width: `${Math.min(100, stats.masteryPercent ?? 0)}%` }} />
          </div>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            {cards.map((card) => {
              const flipped = flippedId === card.id;
              return (
                <div
                  key={card.id}
                  className="card-interactive p-4 space-y-2.5"
                >
                  <button
                    type="button"
                    onClick={() => setFlippedId(flipped ? null : card.id)}
                    className="w-full text-left cursor-pointer"
                  >
                    <div className="text-[10px] font-semibold tracking-wider text-[#6366F1] mb-1.5 flex items-center justify-between">
                      <span>{flipped ? '背面答案（点击翻回）' : '正面提示（点击翻转）'}</span>
                      {card.sourceStale && <span className="badge badge-red">来源已变</span>}
                    </div>
                    <div className="text-sm text-[#0F172A] whitespace-pre-wrap leading-relaxed">
                      {flipped ? card.back : card.front}
                    </div>
                  </button>
                  {flipped && (
                    <div className="flex flex-wrap gap-1.5 pt-2 border-t border-[#E2E8F0]">
                      <button type="button" className="btn-danger text-[11px] py-0.5 px-2" onClick={() => void rateCard(card.id, 'again')}>重来</button>
                      <button type="button" className="btn-secondary text-[11px] py-0.5 px-2 text-[#D97706]" onClick={() => void rateCard(card.id, 'hard')}>困难</button>
                      <button type="button" className="btn-primary text-[11px] py-0.5 px-2" onClick={() => void rateCard(card.id, 'good')}>良好</button>
                      <button type="button" className="btn-secondary text-[11px] py-0.5 px-2 text-[#059669]" onClick={() => void rateCard(card.id, 'easy')}>简单</button>
                    </div>
                  )}
                </div>
              );
            })}
            {cards.length === 0 && (
              <div className="md:col-span-2 py-8 text-center text-xs text-[#64748B]">
                当前没有到期复习卡，可点击右上角从术语表、证据卡与断言生成。
              </div>
            )}
          </div>
        </section>
      )}

      {tab === 'notes' && (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <section className="card-raised p-5 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">新建研究笔记</h2>
            <input className="input-field text-xs" value={noteTitle} onChange={(e) => setNoteTitle(e.target.value)} placeholder="笔记标题" />
            <input className="input-field text-xs" value={noteFolder} onChange={(e) => setNoteFolder(e.target.value)} placeholder="分类文件夹（可选）" />
            <textarea className="input-field text-xs min-h-[140px]" value={noteBody} onChange={(e) => setNoteBody(e.target.value)} placeholder="记录实验灵感、阅读心得或会议纪要（支持 Markdown）…" />
            <button type="button" className="btn-primary text-xs w-full" disabled={!noteTitle.trim()} onClick={() => void addNote()}>
              保存笔记
            </button>
          </section>
          <section className="card-raised p-5 space-y-3 lg:col-span-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">课题笔记库（{notes.length}）</h2>
            <div className="space-y-2.5 max-h-[420px] overflow-y-auto">
              {notes.map((n) => (
                <article key={n.id} className="p-3.5 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] space-y-1.5">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="text-sm font-semibold text-[#0F172A] truncate">{n.title}</span>
                      {n.folder && <span className="badge badge-slate">{n.folder}</span>}
                    </div>
                    <button type="button" className="btn-danger text-[11px] py-0.5 px-2 shrink-0" onClick={() => void deleteNote(n.id)}>
                      删
                    </button>
                  </div>
                  {n.body && <p className="text-xs text-[#334155] whitespace-pre-wrap leading-relaxed">{n.body}</p>}
                </article>
              ))}
              {notes.length === 0 && (
                <div className="py-10 text-center text-xs text-[#64748B]">暂无研究笔记，可在左侧新增。</div>
              )}
            </div>
          </section>
        </div>
      )}

      {tab === 'glossary' && (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-5">
          <section className="card-raised p-5 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">新增专业术语</h2>
            <input className="input-field text-xs" value={glossTerm} onChange={(e) => setGlossTerm(e.target.value)} placeholder="术语名称，如 湿沉降通量" />
            <input className="input-field text-xs" value={glossAliases} onChange={(e) => setGlossAliases(e.target.value)} placeholder="别名/英文缩写（逗号分隔）" />
            <textarea className="input-field text-xs min-h-[110px]" value={glossDef} onChange={(e) => setGlossDef(e.target.value)} placeholder="准确学术定义与单位说明…" />
            <button type="button" className="btn-primary text-xs w-full" disabled={!glossTerm.trim() || !glossDef.trim()} onClick={() => void addGlossary()}>
              加入术语表
            </button>
          </section>
          <section className="card-raised p-5 space-y-3 lg:col-span-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">课题术语表（{glossary.length}）</h2>
            <ul className="divide-y divide-[#E2E8F0] max-h-[420px] overflow-y-auto">
              {glossary.map((g) => (
                <li key={g.id} className="py-2.5 flex items-start justify-between gap-3">
                  <div className="min-w-0">
                    <div className="text-sm font-semibold text-[#0F172A]">
                      {g.term}
                      {(g.aliases ?? []).length > 0 && (
                        <span className="ml-2 text-xs font-normal text-[#64748B]">（{g.aliases!.join(' / ')}）</span>
                      )}
                    </div>
                    <div className="text-xs text-[#334155] mt-0.5 leading-relaxed">{g.definition}</div>
                  </div>
                  <button type="button" className="btn-danger text-[11px] py-0.5 px-2 shrink-0" onClick={() => void deleteGlossary(g.id)}>
                    删
                  </button>
                </li>
              ))}
              {glossary.length === 0 && (
                <li className="py-10 text-center text-xs text-[#64748B]">暂无术语。添加后可在 SRS 复习中一键生成术语卡片。</li>
              )}
            </ul>
          </section>
        </div>
      )}
    </div>
  );
}
