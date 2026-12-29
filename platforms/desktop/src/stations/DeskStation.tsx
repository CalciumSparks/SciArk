import { useEffect, useRef, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

interface PlanItem {
  id: string;
  kind: string;
  title: string;
  status: string;
}

interface PracticeStats {
  total: number;
  due: number;
}

interface PracticeCard {
  id: string;
  front: string;
  back: string;
  sourceStale?: boolean;
}

export function DeskStation({
  project,
  onProjectUpdated,
  onSeedDemo,
}: {
  project: ProjectSummary | null;
  onProjectUpdated: () => void;
  onSeedDemo: () => void;
}) {
  const [title, setTitle] = useState(project?.title ?? '');
  const [question, setQuestion] = useState(project?.question ?? '');
  const [plans, setPlans] = useState<PlanItem[]>([]);
  const [newPlan, setNewPlan] = useState('');
  const [stats, setStats] = useState<PracticeStats>({ total: 0, due: 0 });
  const [cards, setCards] = useState<PracticeCard[]>([]);
  const [flippedId, setFlippedId] = useState<string | null>(null);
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
    setQuestion(project?.question ?? '');
    if (project?.id) {
      void loadAll(project.id);
    }
  }, [project?.id]);

  async function loadAll(projectId: string) {
    try {
      const [planRes, statRes, cardRes] = await Promise.all([
        invokeCore<{ items?: PlanItem[] }>('plan.list', { projectId }),
        invokeCore<PracticeStats>('practice.stats', { projectId }),
        invokeCore<{ cards?: PracticeCard[] }>('practice.list', { projectId }).catch(() => ({ cards: [] })),
      ]);
      setPlans(planRes.items ?? []);
      setStats({ total: statRes.total ?? 0, due: statRes.due ?? 0 });
      setCards(cardRes.cards ?? []);
    } catch (e) {
      setStatus(`加载案头数据失败：${String(e)}`);
    }
  }

  async function saveProfile() {
    if (!project) return;
    try {
      await invokeCore('projects.update', { id: project.id, title, question });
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

  if (!project) {
    return (
      <div className="p-8 max-w-2xl mx-auto">
        <div className="card-raised p-8 space-y-4">
          <div className="text-xs font-semibold tracking-wider text-[#D97706]">01 · 案头</div>
          <h1 className="text-2xl font-bold text-[#0F172A]">欢迎使用智研方舟 · SciArk</h1>
          <p className="text-sm text-[#334155] leading-relaxed">
            这是基于 Rust + Tauri 2 重构的新一代桌面研究台，直接静态链接 <code className="font-mono-code">sciark-core</code>（零 P/Invoke），并采用零 IPC 权限隔离的校园浏览器。
          </p>
          <button type="button" className="btn-primary" onClick={onSeedDemo}>
            一键创建离线示范课题
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="p-6 space-y-6 max-w-6xl mx-auto">
      <div className="flex items-start justify-between gap-4">
        <div>
          <div className="text-[11px] font-semibold tracking-wider text-[#D97706]">01 案头 · 定题、计划与复习</div>
          <h1 className="text-2xl font-bold text-[#0F172A] mt-1">{project.title}</h1>
        </div>
        <div className="flex gap-3">
          <div className="card-raised px-4 py-2 text-center min-w-[84px]">
            <div className="text-xl font-bold text-[#0D9488]">{plans.length}</div>
            <div className="text-[11px] text-[#64748B]">计划项</div>
          </div>
          <div className="card-raised px-4 py-2 text-center min-w-[84px]">
            <div className="text-xl font-bold text-[#6366F1]">{stats.total}</div>
            <div className="text-[11px] text-[#64748B]">复习卡</div>
          </div>
          <div className="card-raised px-4 py-2 text-center min-w-[84px]">
            <div className="text-xl font-bold text-[#D97706]">{stats.due}</div>
            <div className="text-[11px] text-[#64748B]">今日到期</div>
          </div>
        </div>
      </div>

      {status && (
        <div className="px-3 py-2 rounded-lg bg-[#CCFBF1] text-[#0F766E] text-xs">{status}</div>
      )}

      <section className="card-raised p-5 space-y-3">
        <div className="text-sm font-semibold text-[#0F172A]">课题档案与研究问题</div>
        <div className="grid grid-cols-1 gap-3">
          <input className="input-field" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="课题标题" />
          <textarea
            className="input-field min-h-[72px]"
            value={question}
            onChange={(e) => setQuestion(e.target.value)}
            placeholder="核心研究问题…"
          />
        </div>
        <div className="flex justify-end">
          <button type="button" className="btn-primary" title="保存课题信息 (Ctrl+S)" onClick={saveProfile}>保存课题信息</button>
        </div>
      </section>

      <div className="grid grid-cols-1 lg:grid-cols-2 gap-5">
        <section className="card-raised p-5 space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold text-[#0F172A]">研究计划待办</h2>
            <button type="button" className="btn-secondary text-xs py-1" onClick={() => loadAll(project.id)}>刷新</button>
          </div>
          <div className="flex gap-2">
            <input
              ref={planInputRef}
              className="input-field"
              value={newPlan}
              onChange={(e) => setNewPlan(e.target.value)}
              placeholder="新增里程碑或任务… (Ctrl+Shift+N 聚焦)"
              onKeyDown={(e) => e.key === 'Enter' && addPlan()}
            />
            <button type="button" className="btn-primary shrink-0" onClick={addPlan}>添加</button>
          </div>
          <ul className="divide-y divide-[#E2E8F0] text-sm">
            {plans.map((item) => (
              <li key={item.id} className="py-2 flex items-center justify-between gap-2">
                <span className="text-[#0F172A]">{item.title}</span>
                <span className="text-[11px] font-mono-code px-1.5 py-0.5 rounded bg-[#F1F5F9] text-[#64748B]">
                  {item.status}
                </span>
              </li>
            ))}
            {plans.length === 0 && <li className="py-4 text-center text-xs text-[#64748B]">暂无计划项</li>}
          </ul>
        </section>

        <section className="card-raised p-5 space-y-3">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold text-[#0F172A]">SRS 交互复习卡</h2>
            <button type="button" className="btn-secondary text-xs py-1" title="生成复习卡 (Ctrl+Shift+G)" onClick={generateCards}>
              从证据/术语生成
            </button>
          </div>
          <div className="space-y-2 max-h-64 overflow-y-auto">
            {cards.map((card) => {
              const flipped = flippedId === card.id;
              return (
                <button
                  key={card.id}
                  type="button"
                  onClick={() => setFlippedId(flipped ? null : card.id)}
                  className="w-full text-left p-3 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] hover:border-[#6366F1] cursor-pointer"
                >
                  <div className="text-[10px] font-semibold tracking-wider text-[#6366F1] mb-1">
                    {flipped ? '背面答案（点击翻回）' : '正面提示（点击翻转）'}
                  </div>
                  <div className="text-sm text-[#0F172A]">{flipped ? card.back : card.front}</div>
                </button>
              );
            })}
            {cards.length === 0 && (
              <div className="py-6 text-center text-xs text-[#64748B]">
                暂无复习卡，点击右上角从术语表、证据卡与断言生成。
              </div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
