import { useEffect, useState } from 'react';
import { invokeCore, type ProjectSummary } from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

interface ReviewFinding {
  fingerprint: string;
  severity: string;
  category: string;
  title: string;
  observation: string;
  alternative: string;
  question: string;
  disposition: string;
}

interface ReviewResult {
  findings?: ReviewFinding[];
  summary?: { total?: number; high?: number; clarify?: number; note?: number; reviewed?: number };
}

export function ReviewStation({ project }: { project: ProjectSummary | null }) {
  const [template, setTemplate] = useState('nature');
  const [deliverableKind, setDeliverableKind] = useState('research-report');
  const [review, setReview] = useState<ReviewResult | null>(null);
  const [passportMd, setPassportMd] = useState('');
  const [opsOutput, setOpsOutput] = useState('');
  const [status, setStatus] = useState('');

  useEffect(() => {
    setReview(null);
    setPassportMd('');
    setOpsOutput('');
    setStatus('');
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      if (project?.id && review) void runReview();
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id, Boolean(review)]);

  useShortcuts([
    {
      key: 'u',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) void runReview();
      },
    },
    {
      key: 'p',
      ctrl: true,
      shift: true,
      handler: () => {
        if (project) void generatePassport();
      },
    },
    {
      key: 'h',
      ctrl: true,
      shift: true,
      handler: () => void runOps('DB 健康检查', 'db.health', {}),
    },
    {
      key: 'b',
      ctrl: true,
      shift: true,
      handler: () => void runOps('VACUUM INTO 备份', 'db.backup', { label: 'desktop-ui' }),
    },
  ]);

  async function runReview(silent = false) {
    if (!project) return;
    try {
      const res = await invokeCore<ReviewResult>('review.run', { projectId: project.id });
      setReview(res);
      if (!silent) {
        setStatus(`复核完成：共 ${res.findings?.length ?? 0} 条提示（纯本地确定性规则）。`);
      }
    } catch (e) {
      setStatus(`复核失败：${String(e)}`);
    }
  }

  async function decide(fingerprint: string, disposition: string) {
    if (!project) return;
    try {
      await invokeCore('review.decide', { projectId: project.id, fingerprint, disposition, note: '' });
      setStatus(`已记录处置状态：${disposition}`);
      await runReview(true);
    } catch (e) {
      setStatus(`保存处置失败：${String(e)}`);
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
      setStatus(`已生成 ${template} 合规护照（零密钥声明）。`);
    } catch (e) {
      setStatus(`合规护照生成失败：${String(e)}`);
    }
  }

  async function runOps(label: string, method: string, params: Record<string, unknown>) {
    try {
      const res = await invokeCore(method, params);
      setOpsOutput(JSON.stringify(res, null, 2));
      setStatus(`${label}完成。`);
    } catch (e) {
      setStatus(`${label}失败：${String(e)}`);
    }
  }

  const findings = review?.findings ?? [];
  const summary = review?.summary;

  return (
    <div className="p-6 space-y-5 max-w-6xl mx-auto">
      <div>
        <div className="text-[11px] font-semibold tracking-wider text-[#D97706]">06 复核 · 合规护照、隐私审计与运维</div>
        <h1 className="text-2xl font-bold text-[#0F172A] mt-1">出版级复核与本地运维</h1>
      </div>

      {status && <div className="px-3 py-2 rounded-lg bg-[#CCFBF1] text-[#0F766E] text-xs">{status}</div>}

      <div className="grid grid-cols-2 sm:grid-cols-4 gap-3">
        <div className="card-raised p-3 text-center">
          <div className="text-xl font-bold text-[#DC2626]">{summary?.high ?? 0}</div>
          <div className="text-[11px] text-[#64748B]">高优先</div>
        </div>
        <div className="card-raised p-3 text-center">
          <div className="text-xl font-bold text-[#D97706]">{summary?.clarify ?? 0}</div>
          <div className="text-[11px] text-[#64748B]">建议澄清</div>
        </div>
        <div className="card-raised p-3 text-center">
          <div className="text-xl font-bold text-[#475569]">{summary?.note ?? 0}</div>
          <div className="text-[11px] text-[#64748B]">细节备忘</div>
        </div>
        <div className="card-raised p-3 text-center">
          <div className="text-xl font-bold text-[#059669]">{summary?.reviewed ?? 0}/{summary?.total ?? 0}</div>
          <div className="text-[11px] text-[#64748B]">已复核</div>
        </div>
      </div>

      <section className="card-raised p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <h2 className="text-sm font-semibold text-[#0F172A]">本地确定性复核发现</h2>
          <div className="flex gap-2">
            <button type="button" className="btn-primary text-xs" title="运行复核规则 (Ctrl+Shift+U)" disabled={!project} onClick={() => void runReview()}>
              运行复核规则
            </button>
            <button
              type="button"
              className="btn-secondary text-xs"
              disabled={!project}
              onClick={() => project && runOps('统计一致性', 'statcheck.run', { projectId: project.id })}
            >
              统计一致性检查
            </button>
          </div>
        </div>
        {findings.length === 0 ? (
          <div className="text-xs text-[#64748B] py-4 text-center">点击「运行复核规则」检查数字溯源、断言状态与表述规范。</div>
        ) : (
          <div className="space-y-2.5 max-h-96 overflow-y-auto">
            {findings.map((f) => (
              <div key={f.fingerprint} className="p-3 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC] space-y-1.5">
                <div className="flex flex-wrap justify-between gap-2">
                  <div className="text-sm font-semibold text-[#0F172A]">{f.title}</div>
                  <div className="flex gap-1 text-[10px] font-mono-code">
                    <span className="px-1.5 py-0.5 rounded bg-[#FEE2E2] text-[#991B1B]">{f.severity}</span>
                    <span className="px-1.5 py-0.5 rounded bg-[#E0E7FF] text-[#4338CA]">{f.disposition}</span>
                  </div>
                </div>
                <div className="text-xs text-[#334155]"><strong>观察：</strong>{f.observation}</div>
                <div className="text-xs text-[#475569]"><strong>可能的合理解释：</strong>{f.alternative}</div>
                <div className="text-xs text-[#0F766E]"><strong>建议核查：</strong>{f.question}</div>
                <div className="flex flex-wrap gap-1.5 pt-1">
                  {(['resolved', 'needs_material', 'false_positive', 'cannot_verify'] as const).map((d) => (
                    <button
                      key={d}
                      type="button"
                      className="btn-secondary text-[11px] py-0.5 px-2"
                      onClick={() => decide(f.fingerprint, d)}
                    >
                      {d === 'resolved' ? '已处理' : d === 'needs_material' ? '需补材料' : d === 'false_positive' ? '误报' : '无法核验'}
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="card-raised p-5 space-y-3">
        <div className="flex flex-wrap gap-2 items-center">
          <select className="input-field max-w-[180px] text-xs" value={template} onChange={(e) => setTemplate(e.target.value)}>
            <option value="nature">Springer Nature</option>
            <option value="elsevier">Elsevier</option>
            <option value="ieee">IEEE</option>
            <option value="acm">ACM</option>
            <option value="nsfc">NSFC 基金</option>
            <option value="cn-thesis">中文学位论文</option>
          </select>
          <button type="button" className="btn-primary text-xs" title="签发 AI 合规护照 (Ctrl+Shift+P)" disabled={!project} onClick={generatePassport}>
            签发 AI 合规护照
          </button>
          {passportMd && (
            <button
              type="button"
              className="btn-secondary text-xs"
              onClick={() => {
                void navigator.clipboard?.writeText(passportMd);
                setStatus('已复制合规声明文本。');
              }}
            >
              复制声明
            </button>
          )}
        </div>
        {passportMd && (
          <pre className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] text-xs font-mono-code text-[#0F172A] overflow-x-auto max-h-64 whitespace-pre-wrap">
            {passportMd}
          </pre>
        )}
      </section>

      <section className="card-raised p-5 space-y-3">
        <div className="text-sm font-semibold text-[#0F172A]">交付物打包导出（含 SHA-256 清单与真实性声明）</div>
        <div className="flex flex-wrap gap-2 items-center">
          <select className="input-field max-w-[200px] text-xs" value={deliverableKind} onChange={(e) => setDeliverableKind(e.target.value)}>
            <option value="research-report">研究报告骨架</option>
            <option value="policy-brief">政策简报骨架</option>
            <option value="systematic-review">系统综述包</option>
            <option value="response-letter">审稿回复信骨架</option>
            <option value="evidence-table">证据表</option>
            <option value="submission-pack">论文投稿包</option>
          </select>
          <button
            type="button"
            className="btn-primary text-xs"
            disabled={!project}
            onClick={() => project && void runOps('交付物导出', 'deliverable.export', { projectId: project.id, kind: deliverableKind })}
          >
            导出交付包
          </button>
          <button
            type="button"
            className="btn-secondary text-xs"
            disabled={!project}
            onClick={() => project && void runOps('完整性核验', 'integrity.report', { projectId: project.id })}
          >
            完整性核验
          </button>
        </div>
      </section>

      <section className="card-raised p-5 space-y-3">
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            className="btn-secondary text-xs"
            disabled={!project}
            onClick={() => project && runOps('隐私审计', 'privacy.audit', { projectId: project.id })}
          >
            隐私审计
          </button>
          <button type="button" className="btn-secondary text-xs" title="DB 健康检查 (Ctrl+Shift+H)" onClick={() => runOps('DB 健康检查', 'db.health', {})}>
            DB 健康
          </button>
          <button type="button" className="btn-secondary text-xs" title="一键备份 (Ctrl+Shift+B)" onClick={() => runOps('VACUUM INTO 备份', 'db.backup', { label: 'desktop-ui' })}>
            一键备份
          </button>
          <button
            type="button"
            className="btn-secondary text-xs"
            disabled={!project}
            onClick={() => project && runOps('生成只读分享令牌', 'share.create', { projectId: project.id, scope: 'evidence', expiresInHours: 24 })}
          >
            本地只读分享
          </button>
          <button type="button" className="btn-secondary text-xs" onClick={() => runOps('性能自检', 'perf.benchmark', {})}>
            性能自检
          </button>
        </div>
        {opsOutput && (
          <pre className="p-3 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code overflow-x-auto max-h-56 whitespace-pre-wrap">
            {opsOutput}
          </pre>
        )}
      </section>
    </div>
  );
}
