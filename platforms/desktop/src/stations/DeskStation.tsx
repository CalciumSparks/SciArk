import { useEffect, useRef, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';
import type { StationId, WorkbenchSummary, WorkspaceTarget } from '../lib/workbench';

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

const ROUTE_STEPS: Array<{ id: StationId; code: string; label: string; stageKeys: string[] }> = [
  { id: 'desk', code: '01', label: '案头', stageKeys: ['question'] },
  { id: 'discover', code: '02', label: '发现', stageKeys: ['literature'] },
  { id: 'reading', code: '03', label: '研读', stageKeys: ['design', 'data'] },
  { id: 'synthesis', code: '04', label: '综合', stageKeys: [] },
  { id: 'draft', code: '05', label: '成稿', stageKeys: ['draft', 'writing'] },
  { id: 'review', code: '06', label: '复核', stageKeys: ['review'] },
];

export function DeskStation({
  project,
  summary: wbSummary,
  target,
  onProjectUpdated,
  onProjectCreated,
  onSeedDemo,
  onNavigateTarget,
}: {
  project: ProjectSummary | null;
  summary: WorkbenchSummary;
  target: Extract<WorkspaceTarget, { station: 'desk' }> | null;
  onProjectUpdated: () => void;
  onProjectCreated: (id: string) => void | Promise<void>;
  onSeedDemo: () => void;
  onNavigateTarget: (next: WorkspaceTarget) => void;
}) {
  const [title, setTitle] = useState(project?.title ?? '');
  const [field, setField] = useState(project?.field ?? '');
  const [question, setQuestion] = useState(project?.question ?? '');
  const [summaryText, setSummaryText] = useState(project?.summary ?? '');
  const [stage, setStage] = useState(project?.stage ?? 'question');
  const [researchType, setResearchType] = useState(project?.researchType ?? 'empirical');

  const [plans, setPlans] = useState<PlanItem[]>([]);
  const [newPlan, setNewPlan] = useState('');
  const [icsOut, setIcsOut] = useState('');
  const [stats, setStats] = useState<PracticeStats>({ total: 0, due: 0, masteryPercent: 0 });
  const [cards, setCards] = useState<PracticeCard[]>([]);
  const [flipped, setFlipped] = useState(false);

  const [showNewProject, setShowNewProject] = useState(false);
  const [newProjTitle, setNewProjTitle] = useState('');
  const [newProjField, setNewProjField] = useState('');
  const [newProjQuestion, setNewProjQuestion] = useState('');

  const [status, setStatus] = useState('');
  const planInputRef = useRef<HTMLInputElement>(null);

  useShortcuts([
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
      handler: () => planInputRef.current?.focus(),
    },
  ]);

  useEffect(() => {
    if (target?.openNewProject) {
      setShowNewProject(true);
    }
  }, [target]);

  useEffect(() => {
    setTitle(project?.title ?? '');
    setField(project?.field ?? '');
    setQuestion(project?.question ?? '');
    setSummaryText(project?.summary ?? '');
    setStage(project?.stage ?? 'question');
    setResearchType(project?.researchType ?? 'empirical');
    setFlipped(false);
    setIcsOut('');
    if (project?.id) {
      void loadAll(project.id);
    }
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id) void loadAll(project.id);
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id]);

  async function loadAll(projectId: string) {
    try {
      const [planRes, statRes, cardRes] = await Promise.all([
        invokeCore<{ items?: PlanItem[] }>('plan.list', { projectId }),
        invokeCore<PracticeStats>('practice.stats', { projectId }),
        invokeCore<{ cards?: PracticeCard[] }>('practice.due', { projectId, limit: 30 }),
      ]);
      setPlans(planRes.items ?? []);
      setStats({
        total: statRes.total ?? 0,
        due: statRes.due ?? 0,
        mastered: statRes.mastered ?? 0,
        masteryPercent: statRes.masteryPercent ?? 0,
      });
      setCards(cardRes.cards ?? []);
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
      setStatus(`已创建课题：${created.title}`);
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
        summary: summaryText,
        stage,
        researchType,
      });
      setStatus('课题档案已保存。');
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
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`新增计划失败：${String(e)}`);
    }
  }

  async function togglePlan(item: PlanItem) {
    if (!project) return;
    try {
      if (item.status === 'open') {
        await invokeCore('plan.complete', { projectId: project.id, id: item.id });
      } else {
        await invokeCore('plan.update', { projectId: project.id, id: item.id, status: 'open' });
      }
      await loadAll(project.id);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`更新计划失败：${String(e)}`);
    }
  }

  async function deletePlan(item: PlanItem) {
    if (!project) return;
    try {
      await invokeCore('plan.delete', { projectId: project.id, id: item.id });
      await loadAll(project.id);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`删除计划失败：${String(e)}`);
    }
  }

  async function exportIcs() {
    if (!project) return;
    try {
      const res = await invokeCore<{ ics?: string }>('plan.exportIcs', { projectId: project.id });
      setIcsOut(res.ics ?? '');
      setStatus('已生成 .ics 日历文件文本。');
    } catch (e) {
      setStatus(`导出失败：${String(e)}`);
    }
  }

  async function generateCards() {
    if (!project) return;
    try {
      const res = await invokeCore<{ created?: number }>('practice.deck.generate', { projectId: project.id });
      setStatus(`已生成 ${res.created ?? 0} 张新复习卡。`);
      await loadAll(project.id);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`生成失败：${String(e)}`);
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
      setFlipped(false);
      setStatus(`已记录复习，下次间隔 ${res.intervalDays ?? 1} 天。`);
      await loadAll(project.id);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`评分失败：${String(e)}`);
    }
  }

  // Dynamic next-step recommendation driven by real ledger state
  const nextAction = (() => {
    if (wbSummary.papers === 0) {
      return {
        eyebrow: '建议下一步 · 收集文献',
        title: '课题还没有文献，先去聚合检索、接入校园网或导入本地 PDF / Zotero',
        cta: '前往 02 发现',
        target: { station: 'discover', mode: 'search' } as WorkspaceTarget,
      };
    }
    if (wbSummary.evidence === 0) {
      return {
        eyebrow: '建议下一步 · 精读取证',
        title: `已收录 ${wbSummary.papers} 篇文献，进入三栏阅读台划词摘录第一张证据卡`,
        cta: '前往 03 研读',
        target: { station: 'reading', inspectorTab: 'evidence' } as WorkspaceTarget,
      };
    }
    if (wbSummary.staleEvidence > 0) {
      return {
        eyebrow: '需要关注 · 来源变动',
        title: `有 ${wbSummary.staleEvidence} 张证据卡来源发生变更，建议立即重验确保引文可靠`,
        cta: '去重验证据',
        target: { station: 'reading', inspectorTab: 'evidence' } as WorkspaceTarget,
      };
    }
    if (wbSummary.pendingClaims > 0 || wbSummary.conflicts > 0) {
      return {
        eyebrow: '建议下一步 · 论证裁决',
        title: `有 ${wbSummary.pendingClaims} 条待确认断言${wbSummary.conflicts > 0 ? `、${wbSummary.conflicts} 处证据方向冲突` : ''}，等待你的判断`,
        cta: '前往 04 综合',
        target: { station: 'synthesis', view: 'claims' } as WorkspaceTarget,
      };
    }
    if (wbSummary.highFindings > 0 || wbSummary.openFindings > 0) {
      return {
        eyebrow: '投稿前核查',
        title: `确定性复核发现 ${wbSummary.openFindings} 条待处理事项${wbSummary.highFindings > 0 ? `（含 ${wbSummary.highFindings} 条高优先）` : ''}`,
        cta: '前往 06 复核',
        target: { station: 'review', step: 1 } as WorkspaceTarget,
      };
    }
    return {
      eyebrow: '建议下一步 · 推进成稿',
      title: '证据链状态良好，回到三栏写作台继续撰写并实时引用证据卡',
      cta: '前往 05 成稿',
      target: { station: 'draft' } as WorkspaceTarget,
    };
  })();

  const newProjectForm = showNewProject && (
    <section className="card-raised p-5 space-y-3 border border-[#99F6E4] bg-[#F0FDFA]/50">
      <div className="flex items-center justify-between">
        <h2 className="text-sm font-semibold text-[#0F172A]">新建空白课题</h2>
        <button type="button" className="btn-ghost" onClick={() => setShowNewProject(false)}>
          取消
        </button>
      </div>
      <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
        <input className="input-field text-sm" value={newProjTitle} onChange={(e) => setNewProjTitle(e.target.value)} placeholder="课题标题（必填）" />
        <input className="input-field text-sm" value={newProjField} onChange={(e) => setNewProjField(e.target.value)} placeholder="学科领域（可选）" />
      </div>
      <textarea className="input-field min-h-[64px] text-sm" value={newProjQuestion} onChange={(e) => setNewProjQuestion(e.target.value)} placeholder="核心研究问题（可选）" />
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
          <div className="station-eyebrow">SCIARK · 智研方舟</div>
          <h1 className="text-2xl font-bold text-[#0F172A] leading-snug">
            从问题到成稿，让每一个数字、引用与修改都能回到原文的一句证据。
          </h1>
          <p className="text-sm text-[#475569] leading-relaxed">
            所有课题、文献、批注与修订默认保存在本机。你可以先新建课题开始研究，或一键体验内置离线示范课题，无需联网或配置模型。
          </p>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3 text-xs">
            <div className="p-3.5 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0]">
              <div className="font-semibold text-[#0F172A]">一 · 发现与采集</div>
              <div className="text-[#64748B] mt-1">多源学术检索、高校校园网接入、键盘极速筛选</div>
            </div>
            <div className="p-3.5 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0]">
              <div className="font-semibold text-[#0F172A]">二 · 精读与综合</div>
              <div className="text-[#64748B] mt-1">划词摘证、证据抽取矩阵、冲突与断言人工裁决</div>
            </div>
            <div className="p-3.5 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0]">
              <div className="font-semibold text-[#0F172A]">三 · 成稿与交付</div>
              <div className="text-[#64748B] mt-1">边写边检、并排预览、合规护照与投稿打包</div>
            </div>
          </div>
          <div className="flex flex-wrap gap-2.5 pt-1">
            <button type="button" className="btn-primary" onClick={onSeedDemo}>
              一键体验离线示范课题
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

  const currentCard = cards[0] ?? null;

  return (
    <div className="p-6 space-y-5 max-w-6xl mx-auto w-full">
      {status && (
        <div className="status-banner">
          <span>{status}</span>
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>
            ×
          </button>
        </div>
      )}

      {newProjectForm}

      {/* Research question & route header */}
      <section className="card-raised p-5 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="min-w-0 flex-1 space-y-1">
            <div className="station-eyebrow">01 案头 · 研究问题与航线</div>
            <input
              className="w-full text-xl font-bold text-[#0F172A] bg-transparent border-b border-transparent focus:border-[#0D9488] outline-none pb-0.5"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
          </div>
          <div className="flex items-center gap-2 shrink-0">
            <select
              className="input-field text-xs py-1 w-auto"
              value={researchType}
              onChange={(e) => setResearchType(e.target.value)}
            >
              <option value="empirical">实证研究</option>
              <option value="review">系统综述</option>
              <option value="theoretical">理论研究</option>
              <option value="methods">方法研究</option>
            </select>
            <select
              className="input-field text-xs py-1 w-auto"
              value={stage}
              onChange={(e) => setStage(e.target.value)}
            >
              <option value="question">阶段：定题</option>
              <option value="literature">阶段：文献</option>
              <option value="design">阶段：设计</option>
              <option value="data">阶段：数据</option>
              <option value="draft">阶段：写作</option>
              <option value="review">阶段：复核</option>
            </select>
            <button
              type="button"
              className="btn-primary text-xs py-1.5"
              title="保存课题档案 (Ctrl+S)"
              onClick={() => void saveProfile()}
            >
              保存
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <div className="space-y-1">
            <label className="text-[11px] font-semibold text-[#64748B]">核心研究问题</label>
            <textarea
              className="input-field text-sm min-h-[60px]"
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
              placeholder="用一句话明确本课题要回答的核心问题…"
            />
          </div>
          <div className="space-y-1">
            <label className="text-[11px] font-semibold text-[#64748B]">研究摘要与领域</label>
            <input
              className="input-field text-xs mb-1.5"
              value={field}
              onChange={(e) => setField(e.target.value)}
              placeholder="学科领域"
            />
            <input
              className="input-field text-xs"
              value={summaryText}
              onChange={(e) => setSummaryText(e.target.value)}
              placeholder="简短背景或关键约束备注…"
            />
          </div>
        </div>

        {/* Clickable 6-station route stepper */}
        <div className="flex flex-wrap items-center gap-1.5 pt-2 border-t border-[#E2E8F0]">
          {ROUTE_STEPS.map((st, idx) => {
            const isCurrent = st.stageKeys.includes(stage);
            return (
              <div key={st.id} className="flex items-center gap-1.5">
                <button
                  type="button"
                  onClick={() => onNavigateTarget({ station: st.id })}
                  className={`px-2.5 py-1 rounded-full text-xs font-semibold cursor-pointer transition-colors ${
                    isCurrent
                      ? 'bg-[#0D9488] text-white'
                      : 'bg-[#F1F5F9] text-[#475569] hover:bg-[#CCFBF1] hover:text-[#0F766E]'
                  }`}
                >
                  <span className="font-mono-code mr-1 opacity-80">{st.code}</span>
                  {st.label}
                </button>
                {idx < ROUTE_STEPS.length - 1 && <span className="text-[#CBD5E1] text-xs">›</span>}
              </div>
            );
          })}
          <div className="ml-auto flex items-center gap-2 text-[11px]">
            <button
              type="button"
              className="text-[#0F766E] hover:underline cursor-pointer"
              onClick={() => onNavigateTarget({ station: 'reading', inspectorTab: 'notes' })}
            >
              研究笔记 →
            </button>
            <button
              type="button"
              className="text-[#0F766E] hover:underline cursor-pointer"
              onClick={() => onNavigateTarget({ station: 'reading', inspectorTab: 'glossary' })}
            >
              术语表 →
            </button>
          </div>
        </div>
      </section>

      {/* Dynamic Next Step Banner */}
      <section className="rounded-xl border border-[#99F6E4] bg-[#F0FDFA] px-5 py-3.5 flex flex-wrap items-center justify-between gap-3">
        <div className="space-y-0.5 min-w-0">
          <div className="text-[10.5px] font-bold tracking-wider text-[#0F766E]">{nextAction.eyebrow}</div>
          <div className="text-sm font-semibold text-[#0F172A]">{nextAction.title}</div>
        </div>
        <button
          type="button"
          className="btn-primary text-xs shrink-0"
          onClick={() => onNavigateTarget(nextAction.target)}
        >
          {nextAction.cta}
        </button>
      </section>

      {/* 4 Clickable Asset Metric Tiles */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
        <button
          type="button"
          onClick={() => onNavigateTarget({ station: 'reading' })}
          className="card-interactive p-4 text-left cursor-pointer"
        >
          <div className="text-[11px] font-semibold text-[#64748B]">课题文献</div>
          <div className="text-2xl font-bold text-[#0F172A] mt-1">{wbSummary.papers}</div>
          <div className="text-[11px] text-[#0F766E] mt-1">前往 03 研读 →</div>
        </button>
        <button
          type="button"
          onClick={() => onNavigateTarget({ station: 'reading', inspectorTab: 'evidence' })}
          className="card-interactive p-4 text-left cursor-pointer"
        >
          <div className="text-[11px] font-semibold text-[#64748B]">证据卡</div>
          <div className="text-2xl font-bold text-[#0D9488] mt-1">{wbSummary.evidence}</div>
          <div className={`text-[11px] mt-1 ${wbSummary.staleEvidence > 0 ? 'text-[#B91C1C] font-semibold' : 'text-[#64748B]'}`}>
            {wbSummary.staleEvidence > 0 ? `${wbSummary.staleEvidence} 条待重验` : '全部与原文一致'}
          </div>
        </button>
        <button
          type="button"
          onClick={() => onNavigateTarget({ station: 'synthesis', view: 'claims' })}
          className="card-interactive p-4 text-left cursor-pointer"
        >
          <div className="text-[11px] font-semibold text-[#64748B]">待裁决断言 / 冲突</div>
          <div className="text-2xl font-bold text-[#D97706] mt-1">
            {wbSummary.pendingClaims}
            {wbSummary.conflicts > 0 && (
              <span className="text-sm font-semibold text-[#DC2626] ml-1.5">· {wbSummary.conflicts} 冲突</span>
            )}
          </div>
          <div className="text-[11px] text-[#64748B] mt-1">已接受 {wbSummary.acceptedClaims} 条</div>
        </button>
        <button
          type="button"
          onClick={() => onNavigateTarget({ station: 'review', step: 1 })}
          className="card-interactive p-4 text-left cursor-pointer"
        >
          <div className="text-[11px] font-semibold text-[#64748B]">待处置复核项</div>
          <div className="text-2xl font-bold text-[#4F46E5] mt-1">{wbSummary.openFindings}</div>
          <div className={`text-[11px] mt-1 ${wbSummary.highFindings > 0 ? 'text-[#B91C1C] font-semibold' : 'text-[#64748B]'}`}>
            {wbSummary.highFindings > 0 ? `含 ${wbSummary.highFindings} 条高优先` : '前往投稿前核查'}
          </div>
        </button>
      </div>

      {/* Bottom 2-column: Plan checklist + Focused SRS Review */}
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <section className="card-raised p-5 space-y-3">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">研究计划待办</h2>
            <button type="button" className="btn-ghost py-1 px-2" onClick={() => void exportIcs()}>
              导出 .ics
            </button>
          </div>
          <div className="flex gap-2">
            <input
              ref={planInputRef}
              className="input-field text-xs"
              value={newPlan}
              onChange={(e) => setNewPlan(e.target.value)}
              placeholder="新增里程碑或任务… (Ctrl+Shift+N)"
              onKeyDown={(e) => e.key === 'Enter' && void addPlan()}
            />
            <button type="button" className="btn-primary text-xs shrink-0" onClick={() => void addPlan()}>
              添加
            </button>
          </div>
          <ul className="divide-y divide-[#E2E8F0] text-sm max-h-64 overflow-y-auto">
            {plans.map((item) => (
              <li key={item.id} className="py-2 flex items-center justify-between gap-2">
                <label className="flex items-center gap-2.5 min-w-0 flex-1 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={item.status === 'done'}
                    onChange={() => void togglePlan(item)}
                  />
                  <span
                    className={`truncate text-xs ${
                      item.status === 'done' ? 'line-through text-[#94A3B8]' : 'text-[#0F172A]'
                    }`}
                  >
                    {item.title}
                  </span>
                </label>
                <button
                  type="button"
                  className="btn-ghost py-0.5 px-1.5 text-[#DC2626] shrink-0"
                  onClick={() => void deletePlan(item)}
                >
                  删除
                </button>
              </li>
            ))}
            {plans.length === 0 && <li className="py-6 text-center text-xs text-[#64748B]">暂无计划项</li>}
          </ul>
          {icsOut && (
            <pre className="p-2.5 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-[11px] font-mono-code max-h-28 overflow-auto whitespace-pre-wrap text-[#334155]">
              {icsOut}
            </pre>
          )}
        </section>

        <section className="card-raised p-5 space-y-3">
          <div className="flex items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold text-[#0F172A]">
                今日复习（到期 {cards.length} / 总计 {stats.total}）
              </h2>
              <div className="text-[11px] text-[#64748B]">
                掌握度 {Math.round(stats.masteryPercent ?? 0)}%
              </div>
            </div>
            <button type="button" className="btn-secondary text-xs py-1" onClick={() => void generateCards()}>
              从证据/术语生成
            </button>
          </div>

          <div className="h-1.5 w-full rounded-full bg-[#E2E8F0] overflow-hidden">
            <div
              className="h-full bg-[#0D9488] transition-all"
              style={{ width: `${Math.min(100, stats.masteryPercent ?? 0)}%` }}
            />
          </div>

          {currentCard ? (
            <div className="rounded-xl border border-[#E2E8F0] bg-[#F8FAFC] p-4 space-y-3">
              <button
                type="button"
                className="w-full text-left cursor-pointer space-y-1.5 min-h-[110px]"
                onClick={() => setFlipped((v) => !v)}
              >
                <div className="flex items-center justify-between text-[10.5px] font-semibold text-[#4F46E5]">
                  <span>{flipped ? '背面答案（点击翻回）' : '正面提示（点击翻转查看答案）'}</span>
                  {currentCard.sourceStale && <span className="badge badge-red">来源已变</span>}
                </div>
                <div className="text-sm text-[#0F172A] leading-relaxed whitespace-pre-wrap">
                  {flipped ? currentCard.back : currentCard.front}
                </div>
              </button>
              {flipped && (
                <div className="grid grid-cols-4 gap-1.5 pt-2 border-t border-[#E2E8F0]">
                  <button type="button" className="btn-danger text-[11px] py-1" onClick={() => void rateCard(currentCard.id, 'again')}>
                    重来
                  </button>
                  <button type="button" className="btn-secondary text-[11px] py-1 text-[#D97706]" onClick={() => void rateCard(currentCard.id, 'hard')}>
                    困难
                  </button>
                  <button type="button" className="btn-primary text-[11px] py-1" onClick={() => void rateCard(currentCard.id, 'good')}>
                    良好
                  </button>
                  <button type="button" className="btn-secondary text-[11px] py-1 text-[#059669]" onClick={() => void rateCard(currentCard.id, 'easy')}>
                    简单
                  </button>
                </div>
              )}
            </div>
          ) : (
            <div className="py-10 text-center text-xs text-[#64748B] border border-dashed border-[#CBD5E1] rounded-xl">
              今日暂无到期复习卡；添加术语或证据卡后可一键生成。
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
