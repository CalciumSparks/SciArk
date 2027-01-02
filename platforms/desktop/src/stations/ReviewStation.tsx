import { useEffect, useState } from 'react';
import { desktopApi, invokeCore, type ModelProfileRecord, type ProjectSummary } from '../lib/core';
import { redactMessages } from '../lib/redaction';
import { useShortcuts } from '../lib/shortcuts';
import type { SettingsTabId, WorkspaceTarget } from '../lib/workbench';

type StepNum = 1 | 2 | 3 | 4;

interface ReviewFinding {
  fingerprint: string;
  severity: string;
  category: string;
  title: string;
  anchor?: {
    sectionKey?: string;
    sectionTitle?: string;
    paragraphIndex?: number;
    snippet?: string;
  };
  observation: string;
  alternative: string;
  question: string;
  disposition: string;
  note?: string;
}

interface ReviewResult {
  draftId?: string;
  findings?: ReviewFinding[];
  summary?: { total?: number; high?: number; clarify?: number; note?: number; reviewed?: number };
}

interface StatcheckResult {
  items?: Array<{ kind?: string; status?: string; detail?: string; verdict?: string }>;
  summary?: { compatible?: number; incompatible?: number; cannotVerify?: number };
}

interface IntegrityResult {
  status?: string;
  warnings?: Array<{ section?: string; message?: string }>;
  sections?: Array<{ key?: string; title?: string; status?: string; count?: number }>;
}

const DELIVERABLES = [
  { id: 'submission-pack', title: '论文投稿包', desc: '正文 + 参考文献 + 合规声明 + SHA-256 清单' },
  { id: 'research-report', title: '研究报告骨架', desc: '结构化报告与证据附件索引' },
  { id: 'systematic-review', title: '系统综述包', desc: 'PRISMA 筛选明细 + 矩阵 + 参考文献' },
  { id: 'response-letter', title: '审稿回复信骨架', desc: '逐条问题核对与回复结构' },
  { id: 'policy-brief', title: '政策简报骨架', desc: '面向决策者的证据摘要' },
  { id: 'evidence-table', title: '证据对照表', desc: '逐字摘录与溯源锚点汇总' },
];

export function ReviewStation({
  project,
  target,
  onNavigateTarget,
  onOpenSettings,
}: {
  project: ProjectSummary | null;
  target: Extract<WorkspaceTarget, { station: 'review' }> | null;
  onNavigateTarget: (next: WorkspaceTarget) => void;
  onOpenSettings: (tab?: SettingsTabId) => void;
}) {
  const [step, setStep] = useState<StepNum>(1);
  const [review, setReview] = useState<ReviewResult | null>(null);
  const [filter, setFilter] = useState<'all' | 'high' | 'pending' | 'resolved'>('all');
  const [statcheck, setStatcheck] = useState<StatcheckResult | null>(null);
  const [integrity, setIntegrity] = useState<IntegrityResult | null>(null);
  const [figures, setFigures] = useState<Array<{ id?: string; figureKey?: string; title?: string; kind?: string }>>([]);

  // Step 2: Adversarial review (optional AI)
  const [profiles, setProfiles] = useState<ModelProfileRecord[]>([]);
  const [reviewerProfileId, setReviewerProfileId] = useState('');
  const [advResult, setAdvResult] = useState<{ summary?: string; verdict?: string; findings?: Array<{ title?: string; severity?: string; observation?: string; question?: string; sectionKey?: string; paragraphIndex?: number }> } | null>(null);
  const [advBusy, setAdvBusy] = useState(false);

  // Step 3: Compliance passport
  const [template, setTemplate] = useState('nature');
  const [passportMd, setPassportMd] = useState('');

  // Step 4: Deliverable export & local share
  const [deliverableKind, setDeliverableKind] = useState('submission-pack');
  const [simulatedData, setSimulatedData] = useState(false);
  const [exportResult, setExportResult] = useState<{ path?: string; files?: Array<{ name?: string; sha256?: string }> } | null>(null);
  const [shareResult, setShareResult] = useState<{ token?: string; expiresAt?: string; scope?: string } | null>(null);

  const [status, setStatus] = useState('');

  useShortcuts([
    { key: '1', alt: true, handler: () => setStep(1) },
    { key: '2', alt: true, handler: () => setStep(2) },
    { key: '3', alt: true, handler: () => setStep(3) },
    { key: '4', alt: true, handler: () => setStep(4) },
    {
      key: 'u',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) void runAllChecks();
      },
    },
    {
      key: 'p',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) {
          setStep(3);
          void generatePassport();
        }
      },
    },
  ]);

  useEffect(() => {
    if (target?.step) setStep(target.step);
  }, [target]);

  useEffect(() => {
    setReview(null);
    setStatcheck(null);
    setIntegrity(null);
    setAdvResult(null);
    setPassportMd('');
    setExportResult(null);
    setShareResult(null);
    if (project?.id) {
      void runAllChecks(true);
      void invokeCore<{ profiles?: ModelProfileRecord[] }>('models.profiles.get')
        .then((res) => {
          const chatOnly = (res.profiles ?? []).filter((p) => p.kind !== 'embedding' && p.kind !== 'rerank');
          setProfiles(chatOnly);
          if (chatOnly[0]?.id) setReviewerProfileId(chatOnly[0].id);
        })
        .catch(() => {});
    }
  }, [project?.id]);

  async function runAllChecks(silent = false) {
    if (!project) return;
    try {
      const [revRes, statRes, intRes, figRes] = await Promise.all([
        invokeCore<ReviewResult>('review.run', { projectId: project.id }),
        invokeCore<StatcheckResult>('statcheck.run', { projectId: project.id }).catch(() => null),
        invokeCore<IntegrityResult>('integrity.report', { projectId: project.id }).catch(() => null),
        invokeCore<{ figures?: Array<{ id?: string; figureKey?: string; title?: string; kind?: string }> }>('figure.list', { projectId: project.id }).catch(() => ({ figures: [] })),
      ]);
      setReview(revRes);
      setStatcheck(statRes);
      setIntegrity(intRes);
      setFigures(figRes.figures ?? []);
      if (!silent) {
        setStatus(`全景确定性体检完成：共 ${revRes.findings?.length ?? 0} 条提示（纯本地规则）。`);
      }
    } catch (e) {
      if (!silent) setStatus(`体检失败：${String(e)}`);
    }
  }

  async function decideFinding(fingerprint: string, disposition: string) {
    if (!project) return;
    try {
      await invokeCore('review.decide', { projectId: project.id, fingerprint, disposition, note: '' });
      setStatus(`已记录处置状态。`);
      await runAllChecks(true);
      window.dispatchEvent(new CustomEvent('sciark:refresh'));
    } catch (e) {
      setStatus(`保存处置失败：${String(e)}`);
    }
  }

  async function runAdversarialReview() {
    if (!project) return;
    const profile = profiles.find((p) => p.id === reviewerProfileId);
    if (!profile) {
      setStatus('请先在「设置 → 模型与密钥」配置独立审稿模型。');
      return;
    }
    setAdvBusy(true);
    try {
      const dRes = await invokeCore<{ drafts?: Array<{ id: string; title?: string }> }>('drafts.list', { projectId: project.id });
      const draftId = dRes.drafts?.[0]?.id;
      if (!draftId) {
        setStatus('当前课题暂无草稿可审阅。');
        return;
      }
      const docRes = await invokeCore<{ document?: { title?: string; sections?: Array<{ key?: string; sectionKey?: string; title?: string; content?: string }> }; title?: string; sections?: Array<{ key?: string; sectionKey?: string; title?: string; content?: string }> }>(
        'document.get',
        { projectId: project.id, draftId },
      );
      const doc = docRes.document ?? docRes;
      const sections = (doc.sections ?? []).map((s) => ({
        key: s.sectionKey ?? s.key ?? 'sec',
        title: s.title ?? '',
        content: s.content ?? '',
      }));
      const prepared = await invokeCore<{ messages: Array<{ role: string; content: string }>; temperature?: number; maxTokens?: number }>(
        'ai.tasks.prepare',
        {
          taskId: 'paper.adversarialReview',
          inputs: { draftTitle: doc.title ?? project.title, sections },
        },
      );
      const redacted = redactMessages(prepared.messages);
      const res = await desktopApi.modelChat(profile, redacted.messages, prepared.temperature, prepared.maxTokens);
      if (!res.success) {
        setStatus(`对抗审稿失败：${res.error ?? '未知错误'}`);
        return;
      }
      const match = /\{[\s\S]*\}/.exec(res.content);
      if (match) {
        setAdvResult(JSON.parse(match[0]));
        setStatus('已完成独立对抗审稿（已本地脱敏，建议人工逐条核查）。');
      } else {
        setAdvResult({ summary: res.content, findings: [] });
      }
    } catch (e) {
      setStatus(`对抗审稿异常：${String(e)}`);
    } finally {
      setAdvBusy(false);
    }
  }

  async function generatePassport() {
    if (!project) return;
    try {
      const res = await invokeCore<Record<string, unknown>>('compliance.passport', {
        projectId: project.id,
        templateId: template,
      });
      setPassportMd(typeof res.markdown === 'string' ? res.markdown : JSON.stringify(res, null, 2));
      setStatus(`已签发 ${template} AI 合规护照。`);
    } catch (e) {
      setStatus(`签发失败：${String(e)}`);
    }
  }

  async function exportDeliverable() {
    if (!project) return;
    try {
      const res = await invokeCore<{ path?: string; files?: Array<{ name?: string; sha256?: string }> }>(
        'deliverable.export',
        {
          projectId: project.id,
          kind: deliverableKind,
          simulatedData,
        },
      );
      setExportResult(res);
      setStatus('已导出交付包（含 SHA-256 校验清单）。');
    } catch (e) {
      setStatus(`导出交付包失败：${String(e)}`);
    }
  }

  async function createLocalShare() {
    if (!project) return;
    try {
      const res = await invokeCore<{ token?: string; expiresAt?: string; scope?: string }>('share.create', {
        projectId: project.id,
        scope: 'evidence',
        expiresInHours: 24,
      });
      setShareResult(res);
      setStatus('已生成 24 小时有效的本机只读分享令牌。');
    } catch (e) {
      setStatus(`生成令牌失败：${String(e)}`);
    }
  }

  const findings = (review?.findings ?? []).filter((f) => {
    if (filter === 'high') return f.severity === 'high';
    if (filter === 'pending') return f.disposition === 'pending';
    if (filter === 'resolved') return f.disposition !== 'pending';
    return true;
  });
  const summary = review?.summary;

  return (
    <div className="p-6 space-y-5 max-w-6xl mx-auto w-full">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <div className="station-eyebrow">06 复核 · 投稿前总闸门</div>
          <h1 className="text-xl font-bold text-[#0F172A] mt-0.5">四步出版级签发与合规护照</h1>
        </div>
        <button type="button" className="btn-secondary text-xs py-1.5" disabled={!project} onClick={() => void runAllChecks()}>
          重新全景体检
        </button>
      </div>

      {/* 4-step publication gate stepper */}
      <div className="grid grid-cols-2 sm:grid-cols-4 gap-2">
        {([
          [1, '确定性全景体检', `${summary?.high ?? 0} 高优先`],
          [2, '独立对抗审稿', advResult ? '已完成' : '可选 AI'],
          [3, 'AI 合规护照', passportMd ? '已签发' : '6 大模板'],
          [4, '交付物打包', exportResult ? '已导出' : '含校验清单'],
        ] as Array<[StepNum, string, string]>).map(([num, label, hint]) => {
          const active = step === num;
          return (
            <button
              key={num}
              type="button"
              onClick={() => setStep(num)}
              className={`p-3 rounded-xl border text-left cursor-pointer transition-colors ${
                active
                  ? 'bg-[#CCFBF1]/60 border-[#0D9488] text-[#0F766E]'
                  : 'bg-white border-[#E2E8F0] text-[#334155] hover:border-[#CBD5E1]'
              }`}
            >
              <div className="flex items-center justify-between text-[11px]">
                <span className="font-mono-code font-bold">0{num}</span>
                <span className="opacity-75">{hint}</span>
              </div>
              <div className="text-xs font-bold mt-1">{label}</div>
            </button>
          );
        })}
      </div>

      {status && (
        <div className="status-banner">
          <span>{status}</span>
          <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>×</button>
        </div>
      )}

      {step === 1 && (
        <div className="space-y-4">
          <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
            <div className="card-raised p-3.5 text-center">
              <div className="text-2xl font-bold text-[#DC2626]">{summary?.high ?? 0}</div>
              <div className="text-[11px] text-[#64748B]">高优先待核查</div>
            </div>
            <div className="card-raised p-3.5 text-center">
              <div className="text-2xl font-bold text-[#D97706]">{summary?.clarify ?? 0}</div>
              <div className="text-[11px] text-[#64748B]">建议澄清</div>
            </div>
            <div className="card-raised p-3.5 text-center">
              <div className="text-2xl font-bold text-[#475569]">{summary?.note ?? 0}</div>
              <div className="text-[11px] text-[#64748B]">细节备忘</div>
            </div>
            <div className="card-raised p-3.5 text-center">
              <div className="text-2xl font-bold text-[#059669]">{summary?.reviewed ?? 0}/{summary?.total ?? 0}</div>
              <div className="text-[11px] text-[#64748B]">已人工处置</div>
            </div>
          </div>

          <section className="card-raised p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex gap-1.5">
                {([
                  ['all', '全部'],
                  ['high', '高优先'],
                  ['pending', '待处理'],
                  ['resolved', '已处置'],
                ] as const).map(([id, label]) => (
                  <button
                    key={id}
                    type="button"
                    onClick={() => setFilter(id)}
                    className={`px-2.5 py-1 rounded-full text-[11px] font-semibold cursor-pointer ${
                      filter === id ? 'bg-[#0D9488] text-white' : 'bg-[#F1F5F9] text-[#475569]'
                    }`}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <span className="text-[11px] text-[#64748B]">本地确定性规则 · 不上传正文</span>
            </div>

            <div className="space-y-2.5 max-h-[420px] overflow-y-auto">
              {findings.map((f) => (
                <div key={f.fingerprint} className="p-3.5 rounded-xl border border-[#E2E8F0] bg-[#F8FAFC] space-y-1.5 text-xs">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="font-bold text-[#0F172A]">{f.title}</div>
                    <div className="flex items-center gap-1.5">
                      <span className={`badge ${f.severity === 'high' ? 'badge-red' : f.severity === 'clarify' ? 'badge-amber' : 'badge-slate'}`}>
                        {f.severity === 'high' ? '高优先' : f.severity === 'clarify' ? '建议澄清' : '备忘'}
                      </span>
                      <span className="badge badge-indigo">{f.disposition}</span>
                    </div>
                  </div>
                  <div className="text-[#334155]"><strong>观察：</strong>{f.observation}</div>
                  <div className="text-[#475569]"><strong>可能的合理解释：</strong>{f.alternative}</div>
                  <div className="text-[#0F766E]"><strong>建议核查：</strong>{f.question}</div>
                  <div className="flex flex-wrap items-center justify-between gap-2 pt-1.5">
                    <div className="flex flex-wrap gap-1">
                      {([
                        ['resolved', '已处理'],
                        ['needs_material', '需补材料'],
                        ['false_positive', '误报'],
                        ['cannot_verify', '无法核验'],
                      ] as const).map(([d, label]) => (
                        <button
                          key={d}
                          type="button"
                          onClick={() => void decideFinding(f.fingerprint, d)}
                          className={`btn-secondary text-[10.5px] py-0.5 px-2 ${f.disposition === d ? 'border-[#0D9488] text-[#0F766E]' : ''}`}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                    {f.anchor?.sectionKey && (
                      <button
                        type="button"
                        className="text-[#4F46E5] font-semibold hover:underline cursor-pointer"
                        onClick={() =>
                          onNavigateTarget({
                            station: 'draft',
                            sectionKey: f.anchor!.sectionKey,
                            blockIndex: f.anchor!.paragraphIndex,
                            highlightFindingId: f.fingerprint,
                          })
                        }
                      >
                        前往正文修改 →
                      </button>
                    )}
                  </div>
                </div>
              ))}
              {findings.length === 0 && (
                <div className="py-8 text-center text-xs text-[#64748B]">该筛选条件下暂无复核发现。</div>
              )}
            </div>
          </section>

          {/* Structured summary cards (zero raw JSON) */}
          <div className="grid grid-cols-1 md:grid-cols-3 gap-3 text-xs">
            <div className="card-raised p-4 space-y-1.5">
              <div className="font-bold text-[#0F172A]">统计一致性 (GRIM/p 值)</div>
              <div className="text-[#475569]">
                吻合 <strong className="text-[#059669]">{statcheck?.summary?.compatible ?? 0}</strong> ·
                不一致 <strong className="text-[#DC2626]">{statcheck?.summary?.incompatible ?? 0}</strong> ·
                无法核验 <strong>{statcheck?.summary?.cannotVerify ?? 0}</strong>
              </div>
            </div>
            <div className="card-raised p-4 space-y-1.5">
              <div className="font-bold text-[#0F172A]">完整性核验</div>
              <div className={integrity?.status === 'verified' ? 'text-[#059669] font-semibold' : 'text-[#D97706] font-semibold'}>
                {integrity?.status === 'verified' ? '所有检查项已通过' : `存在 ${(integrity?.warnings ?? []).length} 条待核查项`}
              </div>
            </div>
            <div className="card-raised p-4 space-y-1.5">
              <div className="font-bold text-[#0F172A]">图表溯源账本</div>
              <div className="text-[#475569]">已登记图表 / 表格 <strong>{figures.length}</strong> 项</div>
            </div>
          </div>
        </div>
      )}

      {step === 2 && (
        <section className="card-raised p-5 space-y-4 text-xs">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-bold text-[#0F172A]">独立对抗审稿（可选 AI）</h2>
              <p className="text-[#64748B]">建议选择与写作时不同的模型扮演客观审稿人；外发前自动本机脱敏。</p>
            </div>
            <div className="flex items-center gap-2">
              <select
                className="input-field text-xs py-1 w-56"
                value={reviewerProfileId}
                onChange={(e) => setReviewerProfileId(e.target.value)}
              >
                {profiles.length === 0 && <option value="">未配置对话模型</option>}
                {profiles.map((p) => (
                  <option key={p.id} value={p.id}>{p.label || p.id} ({p.model})</option>
                ))}
              </select>
              {profiles.length === 0 ? (
                <button type="button" className="btn-primary text-xs py-1.5" onClick={() => onOpenSettings('models')}>
                  去配置模型
                </button>
              ) : (
                <button type="button" className="btn-primary text-xs py-1.5" disabled={!project || advBusy} onClick={() => void runAdversarialReview()}>
                  {advBusy ? '审阅中…' : '发起独立审稿'}
                </button>
              )}
            </div>
          </div>

          {advResult ? (
            <div className="space-y-3">
              <div className="p-3.5 rounded-xl bg-[#EEF2FF] border border-[#C7D2FE] text-[#1E1B4B] leading-relaxed">
                <strong>总体评价：</strong>{advResult.summary}
                {advResult.verdict && <span className="badge badge-indigo ml-2">{advResult.verdict}</span>}
              </div>
              {(advResult.findings ?? []).map((f, i) => (
                <div key={i} className="p-3 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] space-y-1">
                  <div className="font-semibold text-[#0F172A]">{f.title}</div>
                  <div className="text-[#334155]">{f.observation}</div>
                  {f.question && <div className="text-[#0F766E]">建议：{f.question}</div>}
                </div>
              ))}
            </div>
          ) : (
            <div className="py-10 text-center text-[#64748B]">点击「发起独立审稿」获取中立的同行视角问题清单。</div>
          )}
        </section>
      )}

      {step === 3 && (
        <section className="card-raised p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-bold text-[#0F172A]">出版级 AI 合规护照</h2>
              <p className="text-xs text-[#64748B]">基于本机不可变账本生成符合主流期刊与学位论文规范的披露声明。</p>
            </div>
            <div className="flex items-center gap-2">
              <select className="input-field max-w-[180px] text-xs py-1" value={template} onChange={(e) => setTemplate(e.target.value)}>
                <option value="nature">Springer Nature</option>
                <option value="elsevier">Elsevier</option>
                <option value="ieee">IEEE</option>
                <option value="acm">ACM</option>
                <option value="nsfc">NSFC 基金</option>
                <option value="cn-thesis">中文学位论文</option>
              </select>
              <button type="button" className="btn-primary text-xs py-1.5" disabled={!project} onClick={() => void generatePassport()}>
                签发护照
              </button>
              {passportMd && (
                <button type="button" className="btn-secondary text-xs py-1.5" onClick={() => { void navigator.clipboard?.writeText(passportMd); setStatus('已复制合规声明。'); }}>
                  复制声明
                </button>
              )}
            </div>
          </div>
          <pre className="p-4 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] text-xs leading-relaxed text-[#0F172A] max-h-96 overflow-auto whitespace-pre-wrap">
            {passportMd || '选择目标出版商或学位论文模板后，点击「签发护照」。'}
          </pre>
        </section>
      )}

      {step === 4 && (
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-4 text-xs">
          <section className="card-raised p-5 space-y-4 lg:col-span-2">
            <h2 className="text-sm font-bold text-[#0F172A]">选择交付物打包</h2>
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
              {DELIVERABLES.map((d) => (
                <button
                  key={d.id}
                  type="button"
                  onClick={() => setDeliverableKind(d.id)}
                  className={`p-3 rounded-xl border text-left cursor-pointer transition-colors ${
                    deliverableKind === d.id
                      ? 'bg-[#F0FDFA] border-[#0D9488] text-[#0F766E]'
                      : 'bg-white border-[#E2E8F0] text-[#334155]'
                  }`}
                >
                  <div className="font-bold text-[#0F172A]">{d.title}</div>
                  <div className="text-[11px] text-[#64748B] mt-0.5">{d.desc}</div>
                </button>
              ))}
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2 pt-2 border-t border-[#E2E8F0]">
              <label className="flex items-center gap-2 text-[#475569] cursor-pointer">
                <input type="checkbox" checked={simulatedData} onChange={(e) => setSimulatedData(e.target.checked)} />
                如实声明：本交付包包含模拟/演示数据
              </label>
              <button type="button" className="btn-primary text-xs py-1.5 px-4" disabled={!project} onClick={() => void exportDeliverable()}>
                导出交付包
              </button>
            </div>
            {exportResult && (
              <div className="p-3.5 rounded-xl bg-[#ECFDF5] border border-[#A7F3D0] space-y-2">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-bold text-[#065F46]">导出完成</span>
                  {exportResult.path && (
                    <button type="button" className="btn-secondary text-[11px] py-0.5 px-2" onClick={() => void desktopApi.revealFile(exportResult.path!)}>
                      在文件夹中显示
                    </button>
                  )}
                </div>
                {exportResult.path && <div className="font-mono-code text-[11px] text-[#047857] break-all">{exportResult.path}</div>}
              </div>
            )}
          </section>

          <section className="card-raised p-5 space-y-3">
            <h2 className="text-sm font-bold text-[#0F172A]">本地只读分享令牌</h2>
            <p className="text-[#64748B] leading-relaxed">生成 24 小时有效的只读令牌，供导师或合作者按范围核验本课题证据摘要。</p>
            <button type="button" className="btn-secondary text-xs py-1.5 w-full" disabled={!project} onClick={() => void createLocalShare()}>
              生成只读令牌
            </button>
            {shareResult?.token && (
              <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1.5">
                <div className="font-mono-code text-[11px] break-all text-[#0F172A]">{shareResult.token}</div>
                <div className="flex items-center justify-between text-[10.5px] text-[#64748B]">
                  <span>有效期至 {shareResult.expiresAt || '24h'}</span>
                  <button type="button" className="text-[#0F766E] font-semibold cursor-pointer" onClick={() => void navigator.clipboard?.writeText(shareResult.token!)}>
                    复制
                  </button>
                </div>
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
