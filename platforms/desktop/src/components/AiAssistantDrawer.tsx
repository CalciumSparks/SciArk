import { useEffect, useRef, useState } from 'react';
import {
  desktopApi,
  invokeCore,
  isTauriRuntime,
  type ModelChatMessage,
  type ModelProfileRecord,
  type ProjectSummary,
} from '../lib/core';
import { redactMessages, type RedactionSummary } from '../lib/redaction';
import {
  extractBaseUrlOrigin,
  formatTokenEstimate,
  type CopilotLaunchRequest,
  type SettingsTabId,
  type WorkspaceTarget,
} from '../lib/workbench';

type CopilotMode = 'answer' | 'explain' | 'chat';
type ExplainKind = 'sentence' | 'term' | 'formula' | 'figure' | 'table';

interface SearchHit {
  passageId: string;
  paperId?: string;
  sourceType?: string;
  sourceId?: string;
  text: string;
}

interface PrepareResponse {
  taskId: string;
  version?: string;
  temperature?: number;
  maxTokens?: number;
  messages: ModelChatMessage[];
  egress?: {
    totalChars?: number;
    evidenceCount?: number;
    passageIds?: string[];
    sentenceChars?: number;
    contextChars?: number;
    backgroundChars?: number;
  };
}

interface VerifyResponse {
  ok: boolean;
  citations?: number[];
  invalidCitations?: string[];
  violations?: Array<{ code: string; detail: string }>;
}

interface PendingConfirm {
  taskId: string;
  version: string;
  temperature?: number;
  maxTokens?: number;
  messages: ModelChatMessage[];
  redaction: RedactionSummary;
  totalChars: number;
  evidenceHits: SearchHit[];
  passageIds: string[];
  budgetLimit: number;
  todayTokens: number;
  budgetExceeded: boolean;
  explainMeta?: {
    sentence: string;
    context: string;
    background: string;
    kind: ExplainKind;
    paperId?: string;
    passageId?: string;
  };
}

interface ChatSessionRow {
  id: string;
  title: string;
}

interface ChatMessageRow {
  id?: string;
  role: string;
  content: string;
}

const KIND_LABELS: Record<ExplainKind, string> = {
  sentence: '原句',
  term: '术语',
  formula: '公式',
  figure: '图表',
  table: '表格',
};

function renderWithCitations(
  content: string,
  evidenceHits: SearchHit[],
  onJumpHit: (hit: SearchHit) => void,
) {
  const parts = content.split(/(\[P\d+\])/g);
  return parts.map((part, idx) => {
    const match = /^\[P(\d+)\]$/.exec(part);
    if (match) {
      const pIdx = Number(match[1]) - 1;
      const hit = evidenceHits[pIdx];
      if (hit) {
        return (
          <button
            key={idx}
            type="button"
            title={`回到原文定位：${hit.text.slice(0, 80)}…`}
            className="cite-chip"
            onClick={() => onJumpHit(hit)}
          >
            {part}
          </button>
        );
      }
      return (
        <span
          key={idx}
          className="inline-flex items-center px-1 rounded bg-[#FEE2E2] text-[#B91C1C] font-mono-code text-[11px] mx-0.5"
        >
          {part}
        </span>
      );
    }
    return <span key={idx}>{part}</span>;
  });
}

export function AiAssistantDrawer({
  open,
  onClose,
  project,
  launchRequest,
  onNavigateTarget,
  onOpenSettings,
}: {
  open: boolean;
  onClose: () => void;
  project: ProjectSummary | null;
  launchRequest: CopilotLaunchRequest | null;
  onNavigateTarget: (target: WorkspaceTarget) => void;
  onOpenSettings: (tab?: SettingsTabId) => void;
}) {
  const [mode, setMode] = useState<CopilotMode>('answer');
  const [profiles, setProfiles] = useState<ModelProfileRecord[]>([]);
  const [profileId, setProfileId] = useState('');
  const [question, setQuestion] = useState('');
  const [sentence, setSentence] = useState('');
  const [context, setContext] = useState('');
  const [background, setBackground] = useState('');
  const [explainKind, setExplainKind] = useState<ExplainKind>('sentence');
  const [sourcePaperId, setSourcePaperId] = useState<string | undefined>(undefined);
  const [sourcePassageId, setSourcePassageId] = useState<string | undefined>(undefined);

  // Free chat mode
  const [sessions, setSessions] = useState<ChatSessionRow[]>([]);
  const [activeSessionId, setActiveSessionId] = useState('');
  const [messages, setMessages] = useState<ChatMessageRow[]>([]);

  // Grounded answer/explain output
  const [pendingConfirm, setPendingConfirm] = useState<PendingConfirm | null>(null);
  const [showRedactedPreview, setShowRedactedPreview] = useState(false);
  const [evidenceHits, setEvidenceHits] = useState<SearchHit[]>([]);
  const [answerText, setAnswerText] = useState('');
  const [verify, setVerify] = useState<VerifyResponse | null>(null);
  const [stoppedPartial, setStoppedPartial] = useState(false);
  const [streaming, setStreaming] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const [noticeKind, setNoticeKind] = useState<'info' | 'warn' | 'error'>('info');

  const cancelledRef = useRef(false);
  const endRef = useRef<HTMLDivElement>(null);

  const selectedProfile =
    profiles.find((p) => p.id === profileId) ??
    profiles.find((p) => p.kind === 'chat') ??
    profiles[0] ??
    null;

  function notify(msg: string, kind: 'info' | 'warn' | 'error' = 'info') {
    setNotice(msg);
    setNoticeKind(kind);
  }

  useEffect(() => {
    if (!open || !isTauriRuntime()) return;
    void loadProfiles();
    if (project?.id) void loadSessions(project.id);
    else {
      setSessions([]);
      setActiveSessionId('');
      setMessages([]);
    }
  }, [open, project?.id]);

  useEffect(() => {
    if (!launchRequest) return;
    setMode(launchRequest.mode);
    setPendingConfirm(null);
    setNotice('');
    if (launchRequest.mode === 'explain') {
      if (launchRequest.sentence !== undefined) setSentence(launchRequest.sentence);
      if (launchRequest.context !== undefined) setContext(launchRequest.context);
      if (launchRequest.kind) setExplainKind(launchRequest.kind);
      setSourcePaperId(launchRequest.paperId);
      setSourcePassageId(launchRequest.passageId);
    } else if (launchRequest.mode === 'answer') {
      if (launchRequest.question !== undefined) setQuestion(launchRequest.question);
    }
  }, [launchRequest?.nonce]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages.length, streaming, answerText, pendingConfirm]);

  async function loadProfiles() {
    try {
      const res = await invokeCore<{ profiles?: ModelProfileRecord[] }>('models.profiles.get');
      const chatOnly = (res.profiles ?? []).filter((p) => p.kind !== 'embedding' && p.kind !== 'rerank');
      setProfiles(chatOnly);
      if (!profileId && chatOnly[0]?.id) setProfileId(chatOnly[0].id);
    } catch {
      setProfiles([]);
    }
  }

  async function loadSessions(projectId: string, preferId?: string) {
    try {
      const res = await invokeCore<{ sessions?: ChatSessionRow[] }>('chat.session.list', { projectId });
      const list = res.sessions ?? [];
      setSessions(list);
      const next =
        preferId && list.some((s) => s.id === preferId)
          ? preferId
          : activeSessionId && list.some((s) => s.id === activeSessionId)
            ? activeSessionId
            : list[0]?.id ?? '';
      setActiveSessionId(next);
      if (next) await loadMessages(projectId, next);
      else setMessages([]);
    } catch {
      setSessions([]);
    }
  }

  async function loadMessages(projectId: string, sessionId: string) {
    try {
      const res = await invokeCore<{ messages?: ChatMessageRow[] }>('chat.session.get', {
        projectId,
        sessionId,
      });
      setMessages(res.messages ?? []);
    } catch {
      setMessages([]);
    }
  }

  async function checkTodayBudget(): Promise<{ limit: number; used: number; exceeded: boolean }> {
    const startOfDay = new Date();
    startOfDay.setHours(0, 0, 0, 0);
    const [bRes, uRes] = await Promise.all([
      invokeCore<{ dailyTokenLimit?: number }>('ai.budget.get').catch(() => ({ dailyTokenLimit: 0 })),
      invokeCore<{ totalTokens?: number }>('ai.usage.summary', {
        since: startOfDay.toISOString(),
        projectId: project?.id,
      }).catch(() => ({ totalTokens: 0 })),
    ]);
    const limit = Number(bRes.dailyTokenLimit ?? 0);
    const used = Number(uRes.totalTokens ?? 0);
    return { limit, used, exceeded: limit > 0 && used >= limit };
  }

  async function prepareGroundedSend() {
    if (!project || !selectedProfile || busy) return;
    setNotice('');
    setVerify(null);
    setStoppedPartial(false);
    setShowRedactedPreview(false);

    if (mode === 'chat') {
      const q = question.trim();
      if (!q) return;
      const rawMessages: ModelChatMessage[] = [
        {
          role: 'system',
          content: `你是 SciArk 科研助手。当前课题：${project.title}。核心问题：${project.question || '未填写'}。回答需严谨、简洁，不捏造引用或数据。`,
        },
        ...messages.slice(-8).map((m) => ({ role: m.role, content: m.content })),
        { role: 'user', content: q },
      ];
      const redacted = redactMessages(rawMessages);
      const budget = await checkTodayBudget();
      setPendingConfirm({
        taskId: 'chat.free',
        version: '1',
        messages: redacted.messages,
        redaction: redacted.summary,
        totalChars: redacted.messages.reduce((acc, m) => acc + m.content.length, 0),
        evidenceHits: [],
        passageIds: [],
        budgetLimit: budget.limit,
        todayTokens: budget.used,
        budgetExceeded: budget.exceeded,
      });
      return;
    }

    setBusy(true);
    try {
      if (mode === 'answer') {
        const q = question.trim();
        if (!q) {
          notify('请先输入想基于课题原文核查的问题。', 'warn');
          return;
        }
        const searchRes = await invokeCore<{ hits?: SearchHit[] }>('search.query', {
          projectId: project.id,
          query: q,
          limit: 6,
        });
        const hits = searchRes.hits ?? [];
        if (hits.length === 0) {
          notify('课题中暂无可引用的检索段落。请先导入文献并在「03 研读」中同步索引。', 'warn');
          return;
        }
        const prepared = await invokeCore<PrepareResponse>('ai.tasks.prepare', {
          taskId: 'copilot.answer',
          inputs: {
            question: q,
            researchQuestion: project.question || '',
            evidence: hits.map((h) => ({
              passageId: h.passageId,
              paperId: h.paperId || '',
              source: h.sourceType || 'abstract',
              text: h.text,
            })),
          },
        });
        const redacted = redactMessages(prepared.messages);
        const budget = await checkTodayBudget();
        setPendingConfirm({
          taskId: prepared.taskId,
          version: prepared.version ?? '1',
          temperature: prepared.temperature,
          maxTokens: prepared.maxTokens,
          messages: redacted.messages,
          redaction: redacted.summary,
          totalChars: prepared.egress?.totalChars ?? redacted.messages.reduce((acc, m) => acc + m.content.length, 0),
          evidenceHits: hits,
          passageIds: prepared.egress?.passageIds ?? hits.map((h) => h.passageId),
          budgetLimit: budget.limit,
          todayTokens: budget.used,
          budgetExceeded: budget.exceeded,
        });
      } else {
        const sent = sentence.trim();
        if (sent.length < 4) {
          notify('请先输入或从「03 研读」划选至少 4 个字符的原句。', 'warn');
          return;
        }
        const prepared = await invokeCore<PrepareResponse>('ai.tasks.prepare', {
          taskId: 'copilot.explain',
          inputs: {
            sentence: sent.slice(0, 1200),
            context: context.trim().slice(0, 1600),
            background: background.trim().slice(0, 300),
            researchQuestion: project.question || '',
            kind: explainKind,
          },
        });
        const redacted = redactMessages(prepared.messages);
        const budget = await checkTodayBudget();
        setPendingConfirm({
          taskId: prepared.taskId,
          version: prepared.version ?? '1',
          temperature: prepared.temperature,
          maxTokens: prepared.maxTokens,
          messages: redacted.messages,
          redaction: redacted.summary,
          totalChars: prepared.egress?.totalChars ?? redacted.messages.reduce((acc, m) => acc + m.content.length, 0),
          evidenceHits: [],
          passageIds: [],
          budgetLimit: budget.limit,
          todayTokens: budget.used,
          budgetExceeded: budget.exceeded,
          explainMeta: {
            sentence: sent.slice(0, 1200),
            context: context.trim().slice(0, 1600),
            background: background.trim().slice(0, 300),
            kind: explainKind,
            paperId: sourcePaperId,
            passageId: sourcePassageId,
          },
        });
      }
    } catch (e) {
      notify(`准备请求失败：${String(e)}`, 'error');
    } finally {
      setBusy(false);
    }
  }

  async function confirmAndSend() {
    if (!project || !selectedProfile || !pendingConfirm || pendingConfirm.budgetExceeded) return;
    const plan = pendingConfirm;
    setPendingConfirm(null);
    setNotice('');
    setBusy(true);
    setStreaming('');
    cancelledRef.current = false;
    const startedAt = Date.now();
    let partial = '';

    if (plan.taskId !== 'chat.free') {
      setEvidenceHits(plan.evidenceHits);
      setAnswerText('');
      setVerify(null);
      setStoppedPartial(false);
    }

    const reqId = `copilot-${startedAt}`;
    const unlisten = await desktopApi.onModelDelta((payload) => {
      if (payload.requestId === reqId && !cancelledRef.current) {
        partial += payload.delta;
        setStreaming(partial);
      }
    });

    try {
      if (plan.taskId === 'chat.free') {
        const userText = question.trim();
        let sid = activeSessionId;
        if (!sid) {
          const created = await invokeCore<ChatSessionRow>('chat.session.create', {
            projectId: project.id,
            title: userText.slice(0, 24),
            mode: 'answer',
          });
          sid = created.id;
          setActiveSessionId(sid);
        }
        await invokeCore('chat.session.append', {
          projectId: project.id,
          sessionId: sid,
          role: 'user',
          content: userText,
        });
        setMessages((prev) => [...prev, { role: 'user', content: userText }]);
        setQuestion('');

        const res = await desktopApi.modelChatStream(
          reqId,
          selectedProfile,
          plan.messages,
          plan.temperature,
          plan.maxTokens,
        );
        const finalText = res.content || partial;
        if (!cancelledRef.current && res.success) {
          await invokeCore('chat.session.append', {
            projectId: project.id,
            sessionId: sid,
            role: 'assistant',
            content: finalText,
          });
          setMessages((prev) => [...prev, { role: 'assistant', content: finalText }]);
          setStreaming('');
          await loadSessions(project.id, sid);
        } else if (!res.success && !cancelledRef.current) {
          notify(`调用失败：${res.error ?? '未知错误'}`, 'error');
        }
        void invokeCore('ai.usage.record', {
          projectId: project.id,
          taskId: 'chat.free',
          version: '1',
          modelId: selectedProfile.model,
          promptTokens: res.usage?.promptTokens ?? 0,
          completionTokens: res.usage?.completionTokens ?? 0,
          totalTokens: res.usage?.totalTokens ?? 0,
          elapsedMs: Date.now() - startedAt,
          outcome: cancelledRef.current ? 'cancelled' : res.success ? 'ok' : 'failed',
        }).catch(() => {});
        return;
      }

      const res = await desktopApi.modelChatStream(
        reqId,
        selectedProfile,
        plan.messages,
        plan.temperature,
        plan.maxTokens,
      );
      const finalText = cancelledRef.current ? partial : res.content || partial;
      setStreaming('');
      setAnswerText(finalText);

      const outcome = cancelledRef.current ? 'cancelled' : res.success ? 'ok' : 'failed';
      void invokeCore('ai.usage.record', {
        projectId: project.id,
        taskId: plan.taskId,
        version: plan.version,
        modelId: selectedProfile.model,
        promptTokens: res.usage?.promptTokens ?? 0,
        completionTokens: res.usage?.completionTokens ?? 0,
        totalTokens: res.usage?.totalTokens ?? 0,
        elapsedMs: Date.now() - startedAt,
        outcome,
      }).catch(() => {});

      if (cancelledRef.current) {
        setStoppedPartial(true);
        notify('已停止生成；保留已接收片段（未完成保真校验）。', 'warn');
        return;
      }
      if (!res.success) {
        notify(`模型调用失败：${res.error ?? '未知错误'}`, 'error');
        return;
      }

      try {
        const verifyRes = await invokeCore<VerifyResponse>('ai.verify', {
          taskId: plan.taskId,
          payload: {
            answer: finalText,
            evidenceIds: plan.passageIds,
          },
        });
        setVerify(verifyRes);
      } catch (e) {
        notify(`输出校验未能完成：${String(e)}`, 'warn');
      }

      if (plan.taskId === 'copilot.explain' && plan.explainMeta && finalText.trim()) {
        void invokeCore('explain.record', {
          projectId: project.id,
          kind: plan.explainMeta.kind,
          sentence: plan.explainMeta.sentence,
          context: plan.explainMeta.context,
          background: plan.explainMeta.background,
          paperId: plan.explainMeta.paperId,
          passageId: plan.explainMeta.passageId,
          answer: finalText,
          modelId: selectedProfile.model,
        }).catch(() => {});
      }
    } catch (e) {
      notify(`发送失败：${String(e)}`, 'error');
    } finally {
      unlisten();
      setBusy(false);
    }
  }

  async function saveAnswerAsNote() {
    if (!project || !answerText.trim()) return;
    try {
      await invokeCore('notes.create', {
        projectId: project.id,
        title: mode === 'explain' ? `精讲：${sentence.slice(0, 20)}` : `问答：${question.slice(0, 20) || '证据核查'}`,
        folder: 'AI 精讲与核查',
        body: answerText,
        kind: 'note',
      });
      notify('已存为研究笔记（可在「03 研读 → 笔记」查看与关联）。');
    } catch (e) {
      notify(`保存笔记失败：${String(e)}`, 'error');
    }
  }

  if (!open) return null;

  const estText =
    mode === 'explain' ? `${sentence}\n${context}\n${background}` : question;
  const est = formatTokenEstimate(estText);

  return (
    <aside className="w-[376px] shrink-0 h-full bg-white border-l border-[#E2E8F0] flex flex-col min-h-0">
      {/* Header */}
      <div className="px-3.5 py-2.5 border-b border-[#E2E8F0] bg-[#F8FAFC] flex items-center justify-between gap-2 shrink-0">
        <div className="min-w-0">
          <div className="flex items-center gap-1.5">
            <span className="text-[13px] font-bold text-[#312E81]">✦ Grounded Copilot</span>
            <span className="badge badge-indigo">可核验</span>
          </div>
          <div className="text-[10.5px] text-[#64748B] truncate mt-0.5">
            发送前本机脱敏 · 显式确认 · 输出强制校验
          </div>
        </div>
        <button type="button" className="btn-ghost py-1 px-2" onClick={onClose}>
          收起
        </button>
      </div>

      {/* Mode tabs + model selector */}
      <div className="px-3 py-2 border-b border-[#E2E8F0] space-y-2 shrink-0">
        <div className="grid grid-cols-3 gap-1 p-0.5 rounded-lg bg-[#F1F5F9] border border-[#E2E8F0]">
          {([
            ['answer', '证据问答'],
            ['explain', '逐句精讲'],
            ['chat', '自由对话'],
          ] as Array<[CopilotMode, string]>).map(([id, label]) => (
            <button
              key={id}
              type="button"
              disabled={busy}
              onClick={() => {
                setMode(id);
                setPendingConfirm(null);
              }}
              className={`py-1 rounded-md text-[11.5px] font-semibold cursor-pointer transition-colors ${
                mode === id
                  ? 'bg-white text-[#4338CA] shadow-xs'
                  : 'text-[#64748B] hover:text-[#0F172A]'
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex items-center gap-1.5">
          <select
            className="input-field text-[11.5px] py-1 flex-1"
            value={selectedProfile?.id ?? ''}
            onChange={(e) => setProfileId(e.target.value)}
          >
            {profiles.length === 0 && <option value="">尚未配置对话模型</option>}
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.label || p.id} ({p.model})
              </option>
            ))}
          </select>
          {profiles.length === 0 && (
            <button
              type="button"
              className="btn-primary text-[11px] py-1 px-2.5"
              onClick={() => onOpenSettings('models')}
            >
              去配置
            </button>
          )}
        </div>

        {mode === 'chat' && project && (
          <div className="flex items-center gap-1.5">
            <select
              className="input-field text-[11px] py-1 flex-1"
              value={activeSessionId}
              onChange={(e) => {
                const next = e.target.value;
                setActiveSessionId(next);
                if (next) void loadMessages(project.id, next);
              }}
            >
              {sessions.length === 0 && <option value="">新会话（发送后保存）</option>}
              {sessions.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.title}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="btn-secondary text-[11px] py-1 px-2"
              onClick={() => {
                setActiveSessionId('');
                setMessages([]);
              }}
            >
              新会话
            </button>
          </div>
        )}
      </div>

      {/* Main scroll body */}
      <div className="flex-1 overflow-y-auto p-3.5 space-y-3 bg-[#F8FAFC] min-h-0">
        {notice && (
          <div
            className={`status-banner text-[11.5px] ${
              noticeKind === 'error'
                ? 'status-banner-error'
                : noticeKind === 'warn'
                  ? 'status-banner-warn'
                  : ''
            }`}
          >
            <span>{notice}</span>
            <button type="button" className="btn-ghost py-0 px-1" onClick={() => setNotice('')}>
              ×
            </button>
          </div>
        )}

        {/* Inline Iris egress confirmation card */}
        {pendingConfirm && (
          <div className="rounded-xl border border-[#A5B4FC] bg-[#EEF2FF] p-3 space-y-2 text-[11.5px]">
            <div className="flex items-center justify-between gap-2">
              <span className="font-bold text-[#3730A3]">出站隐私确认</span>
              <span className="badge badge-indigo font-mono-code">
                {pendingConfirm.totalChars} 字符
              </span>
            </div>
            <div className="text-[#334155] space-y-1">
              <div>
                <strong>目标：</strong>
                <span className="font-mono-code text-[10.5px]">
                  {selectedProfile
                    ? `${extractBaseUrlOrigin(selectedProfile.baseUrl, selectedProfile.transport, selectedProfile.cliAgent)} · ${selectedProfile.model}`
                    : '—'}
                </span>
              </div>
              {pendingConfirm.evidenceHits.length > 0 && (
                <div>
                  <strong>附带证据：</strong>Top-{pendingConfirm.evidenceHits.length} 检索段落（不上传整篇论文）
                </div>
              )}
              <div>
                <strong>脱敏：</strong>{pendingConfirm.redaction.describe()}
              </div>
              <div className="text-[11px] text-[#475569]">
                <strong>今日预算：</strong>
                {pendingConfirm.budgetLimit > 0
                  ? `${pendingConfirm.todayTokens} / ${pendingConfirm.budgetLimit} tokens`
                  : `已用 ${pendingConfirm.todayTokens} tokens（未设上限）`}
              </div>
              {pendingConfirm.budgetExceeded && (
                <div className="text-[#B91C1C] font-semibold">
                  已超出今日 Token 预算上限，请前往「设置 → 模型与密钥」调整后再发送。
                </div>
              )}
            </div>

            {pendingConfirm.redaction.hasAny && (
              <div>
                <button
                  type="button"
                  className="text-[11px] text-[#4338CA] hover:underline cursor-pointer"
                  onClick={() => setShowRedactedPreview((v) => !v)}
                >
                  {showRedactedPreview ? '收起脱敏预览' : '预览脱敏后发送文本'}
                </button>
                {showRedactedPreview && (
                  <pre className="mt-1.5 p-2 rounded bg-white border border-[#C7D2FE] text-[10.5px] font-mono-code max-h-28 overflow-auto whitespace-pre-wrap text-[#1E293B]">
                    {pendingConfirm.messages[pendingConfirm.messages.length - 1]?.content}
                  </pre>
                )}
              </div>
            )}

            <div className="flex items-center justify-end gap-2 pt-1">
              <button
                type="button"
                className="btn-secondary text-[11px] py-1 px-2.5"
                onClick={() => setPendingConfirm(null)}
              >
                取消
              </button>
              <button
                type="button"
                className="btn-primary text-[11px] py-1 px-3"
                style={{ background: '#4F46E5' }}
                disabled={pendingConfirm.budgetExceeded}
                onClick={() => void confirmAndSend()}
              >
                确认发送
              </button>
            </div>
          </div>
        )}

        {mode === 'chat' ? (
          <>
            {messages.length === 0 && !streaming && (
              <div className="py-8 text-center space-y-1.5">
                <div className="text-xs font-semibold text-[#334155]">自由研究对话 · 本地落盘</div>
                <p className="text-[11.5px] text-[#64748B] px-3">
                  适合讨论思路与结构；需要逐字证据溯源请切换至「证据问答」模式。
                </p>
              </div>
            )}
            {messages.map((m, idx) => (
              <div
                key={m.id ?? idx}
                className={`rounded-xl px-3 py-2 text-xs leading-relaxed whitespace-pre-wrap ${
                  m.role === 'user'
                    ? 'bg-[#4F46E5] text-white ml-7'
                    : 'bg-white border border-[#E2E8F0] text-[#0F172A] mr-4'
                }`}
              >
                {m.content}
              </div>
            ))}
            {streaming && (
              <div className="rounded-xl px-3 py-2 text-xs leading-relaxed whitespace-pre-wrap bg-white border border-[#A5B4FC] text-[#0F172A] mr-4">
                {streaming}
              </div>
            )}
          </>
        ) : (
          <>
            {!streaming && !answerText && !pendingConfirm && (
              <div className="py-6 text-center space-y-1.5">
                <div className="text-xs font-semibold text-[#334155]">
                  {mode === 'explain' ? '三档逐句精讲（通俗 / 专业 / 深入）' : '基于原文段落的证据问答'}
                </div>
                <p className="text-[11.5px] text-[#64748B] leading-relaxed px-2">
                  {mode === 'explain'
                    ? '在「03 研读」划选任意卡住的原句点「✦ 逐句精讲」，或在下方粘贴；不会上传整篇论文。'
                    : '自动检索本课题最相关的段落作为依据，回答中的 [P#] 编号可点击跳回原文。'}
                </p>
              </div>
            )}

            {(streaming || answerText) && (
              <div className="rounded-xl border border-[#C7D2FE] bg-white p-3 space-y-2">
                <div className="flex items-center justify-between gap-2 text-[11px]">
                  <span className="font-semibold text-[#4338CA]">
                    {mode === 'explain' ? '精讲结果' : '证据回答'}
                  </span>
                  {streaming ? (
                    <span className="badge badge-indigo">生成中…</span>
                  ) : stoppedPartial ? (
                    <span className="badge badge-amber">已停止 · 未完成校验</span>
                  ) : verify ? (
                    <span className={`badge ${verify.ok ? 'badge-green' : 'badge-amber'}`}>
                      {verify.ok ? '校验通过' : `需核对 (${verify.violations?.length ?? 0})`}
                    </span>
                  ) : null}
                </div>

                <div className="text-xs leading-[1.75] text-[#0F172A] whitespace-pre-wrap">
                  {renderWithCitations(streaming || answerText, evidenceHits, (hit) => {
                    onNavigateTarget({
                      station: 'reading',
                      paperId: hit.paperId,
                      passageId: hit.passageId,
                      highlightQuote: hit.text.slice(0, 120),
                    });
                  })}
                </div>

                {verify && !verify.ok && (verify.violations ?? []).length > 0 && (
                  <div className="p-2 rounded-lg bg-[#FFFBEB] border border-[#FDE68A] text-[11px] text-[#92400E] space-y-0.5">
                    {(verify.violations ?? []).map((v, i) => (
                      <div key={i}>
                        • {v.code}: {v.detail}
                      </div>
                    ))}
                  </div>
                )}

                {!streaming && answerText && (
                  <div className="flex items-center justify-between gap-2 pt-1.5 border-t border-[#E2E8F0]">
                    <button
                      type="button"
                      className="btn-ghost text-[11px] py-0.5 px-1.5 text-[#0F766E]"
                      onClick={() => {
                        void navigator.clipboard?.writeText(answerText);
                        notify('已复制回答内容。');
                      }}
                    >
                      复制
                    </button>
                    <button
                      type="button"
                      className="btn-secondary text-[11px] py-0.5 px-2"
                      onClick={() => void saveAnswerAsNote()}
                    >
                      存为研究笔记
                    </button>
                  </div>
                )}
              </div>
            )}

            {evidenceHits.length > 0 && (
              <div className="space-y-1.5">
                <div className="text-[11px] font-semibold text-[#475569]">本次参考段落（{evidenceHits.length}）</div>
                {evidenceHits.map((h, i) => (
                  <button
                    key={h.passageId}
                    type="button"
                    className="w-full text-left p-2 rounded-lg border border-[#FDE68A] bg-[#FFFBEB] hover:bg-[#FEF3C7]/70 text-[11px] cursor-pointer"
                    onClick={() =>
                      onNavigateTarget({
                        station: 'reading',
                        paperId: h.paperId,
                        passageId: h.passageId,
                        highlightQuote: h.text.slice(0, 120),
                      })
                    }
                  >
                    <span className="font-mono-code font-bold text-[#92400E] mr-1.5">[P{i + 1}]</span>
                    <span className="text-[#334155] line-clamp-2">{h.text}</span>
                  </button>
                ))}
              </div>
            )}
          </>
        )}
        <div ref={endRef} />
      </div>

      {/* Composer */}
      <div className="p-3 border-t border-[#E2E8F0] bg-white space-y-2 shrink-0">
        {mode === 'explain' ? (
          <div className="space-y-1.5">
            <div className="flex items-center gap-1 flex-wrap">
              {(Object.keys(KIND_LABELS) as ExplainKind[]).map((k) => (
                <button
                  key={k}
                  type="button"
                  onClick={() => setExplainKind(k)}
                  className={`px-2 py-0.5 rounded-full text-[10.5px] font-semibold cursor-pointer border ${
                    explainKind === k
                      ? 'bg-[#E0E7FF] border-[#6366F1] text-[#3730A3]'
                      : 'bg-[#F8FAFC] border-[#E2E8F0] text-[#64748B]'
                  }`}
                >
                  {KIND_LABELS[k]}
                </button>
              ))}
            </div>
            <textarea
              className="input-field text-xs min-h-[58px] resize-none"
              value={sentence}
              onChange={(e) => setSentence(e.target.value)}
              placeholder="粘贴或从「03 研读」划选要精讲的原句…"
              disabled={busy}
            />
            <input
              className="input-field text-[11px] py-1"
              value={context}
              onChange={(e) => setContext(e.target.value)}
              placeholder="可选前后文（帮助不脱离语境）"
              disabled={busy}
            />
            <input
              className="input-field text-[11px] py-1"
              value={background}
              onChange={(e) => setBackground(e.target.value)}
              placeholder="读者背景（可选，如：材料学研一）"
              disabled={busy}
            />
          </div>
        ) : (
          <textarea
            className="input-field text-xs min-h-[68px] resize-none"
            value={question}
            onChange={(e) => setQuestion(e.target.value)}
            placeholder={
              !project
                ? '请先选择或创建课题…'
                : !selectedProfile
                  ? '请先在「设置 → 模型与密钥」配置模型…'
                  : mode === 'answer'
                    ? '输入想用本课题文献核查的问题…（Ctrl+Enter 准备发送）'
                    : '输入研究问题…（Ctrl+Enter 准备发送）'
            }
            disabled={!project || !selectedProfile || busy}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
                e.preventDefault();
                void prepareGroundedSend();
              }
            }}
          />
        )}

        <div className="flex items-center justify-between gap-2 text-[10.5px]">
          <span
            className={`px-1.5 py-0.5 rounded font-mono-code ${
              est.level === 'over'
                ? 'bg-[#FEE2E2] text-[#B91C1C]'
                : est.level === 'warn'
                  ? 'bg-[#FEF3C7] text-[#92400E]'
                  : 'bg-[#F1F5F9] text-[#64748B]'
            }`}
          >
            ≈{est.total} tok ({est.percent.toFixed(1)}%)
          </span>

          <div className="flex items-center gap-1.5">
            {busy && streaming && (
              <button
                type="button"
                className="btn-danger text-[11px] py-1 px-2.5"
                onClick={() => {
                  cancelledRef.current = true;
                }}
              >
                停止
              </button>
            )}
            <button
              type="button"
              className="btn-primary text-[11.5px] py-1.5 px-3"
              style={{ background: '#4F46E5' }}
              disabled={
                !project ||
                !selectedProfile ||
                busy ||
                (mode === 'explain' ? sentence.trim().length < 4 : !question.trim())
              }
              onClick={() => void prepareGroundedSend()}
            >
              {busy ? '处理中…' : '准备发送'}
            </button>
          </div>
        </div>
      </div>
    </aside>
  );
}
