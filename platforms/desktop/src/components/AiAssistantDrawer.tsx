import { useEffect, useRef, useState } from 'react';
import {
  desktopApi,
  invokeCore,
  isTauriRuntime,
  type ModelProfileRecord,
  type ProjectSummary,
} from '../lib/core';
import type { StationId } from './Sidebar';

interface ChatSessionRow {
  id: string;
  title: string;
  mode?: string;
  updatedAt?: string;
}

interface ChatMessageRow {
  id?: string;
  role: string;
  content: string;
  createdAt?: string;
}

export function AiAssistantDrawer({
  open,
  onClose,
  project,
  onNavigate,
}: {
  open: boolean;
  onClose: () => void;
  project: ProjectSummary | null;
  onNavigate: (id: StationId) => void;
}) {
  const [profiles, setProfiles] = useState<ModelProfileRecord[]>([]);
  const [profileId, setProfileId] = useState('');
  const [sessions, setSessions] = useState<ChatSessionRow[]>([]);
  const [activeSessionId, setActiveSessionId] = useState('');
  const [messages, setMessages] = useState<ChatMessageRow[]>([]);
  const [prompt, setPrompt] = useState('');
  const [streaming, setStreaming] = useState('');
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState('');
  const endRef = useRef<HTMLDivElement>(null);

  const selectedProfile =
    profiles.find((p) => p.id === profileId) ??
    profiles.find((p) => p.kind === 'chat') ??
    profiles[0] ??
    null;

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
    endRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages.length, streaming]);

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
      const res = await invokeCore<{ sessions?: ChatSessionRow[] }>('chat.session.list', {
        projectId,
      });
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
    } catch (e) {
      setNotice(`读取会话失败：${String(e)}`);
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

  async function createSession() {
    if (!project) return;
    try {
      const res = await invokeCore<ChatSessionRow>('chat.session.create', {
        projectId: project.id,
        title: `研究问答 ${new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })}`,
        mode: 'answer',
      });
      setNotice('');
      await loadSessions(project.id, res.id);
    } catch (e) {
      setNotice(`新建会话失败：${String(e)}`);
    }
  }

  async function deleteSession() {
    if (!project || !activeSessionId) return;
    try {
      await invokeCore('chat.session.delete', {
        projectId: project.id,
        sessionId: activeSessionId,
      });
      setActiveSessionId('');
      setMessages([]);
      await loadSessions(project.id);
    } catch (e) {
      setNotice(`删除会话失败：${String(e)}`);
    }
  }

  async function send() {
    const text = prompt.trim();
    if (!text || !project || !selectedProfile || busy) return;
    setNotice('');
    setBusy(true);
    setPrompt('');

    let sid = activeSessionId;
    try {
      if (!sid) {
        const created = await invokeCore<ChatSessionRow>('chat.session.create', {
          projectId: project.id,
          title: text.slice(0, 24),
          mode: 'answer',
        });
        sid = created.id;
        setActiveSessionId(sid);
      }

      await invokeCore('chat.session.append', {
        projectId: project.id,
        sessionId: sid,
        role: 'user',
        content: text,
      });
      const historyForModel = [
        {
          role: 'system',
          content: `你是 SciArk 科研助手。当前课题：${project.title}。核心问题：${project.question || '未填写'}。回答需严谨、简洁，不捏造引用或数据。`,
        },
        ...messages.slice(-10).map((m) => ({ role: m.role, content: m.content })),
        { role: 'user', content: text },
      ];
      setMessages((prev) => [...prev, { role: 'user', content: text }]);
      setStreaming('');

      const reqId = `drawer-${Date.now()}`;
      const unlisten = await desktopApi.onModelDelta((payload) => {
        if (payload.requestId === reqId) {
          setStreaming((prev) => prev + payload.delta);
        }
      });
      try {
        const res = await desktopApi.modelChatStream(reqId, selectedProfile, historyForModel);
        if (res.success) {
          await invokeCore('chat.session.append', {
            projectId: project.id,
            sessionId: sid,
            role: 'assistant',
            content: res.content,
          });
          setMessages((prev) => [...prev, { role: 'assistant', content: res.content }]);
          setStreaming('');
          await loadSessions(project.id, sid);
        } else {
          setNotice(`模型调用失败：${res.error ?? '未知错误'}`);
        }
      } finally {
        unlisten();
      }
    } catch (e) {
      setNotice(`发送失败：${String(e)}`);
    } finally {
      setBusy(false);
    }
  }

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-40 flex justify-end bg-[#0F172A]/25" onClick={onClose}>
      <aside
        className="w-full max-w-md h-full bg-white border-l border-[#CBD5E1] shadow-2xl flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-4 py-3 border-b border-[#E2E8F0] flex items-center justify-between gap-2 bg-[#F8FAFC]">
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <span className="text-sm font-bold text-[#0F172A]">AI 科研助手</span>
              <span className="badge badge-indigo">Ctrl+J</span>
            </div>
            <div className="text-[11px] text-[#64748B] truncate mt-0.5">
              {project ? `上下文：${project.title}` : '请先创建或选择课题'}
            </div>
          </div>
          <button type="button" className="btn-ghost" onClick={onClose}>
            关闭
          </button>
        </div>

        <div className="px-4 py-2.5 border-b border-[#E2E8F0] space-y-2 bg-white text-xs">
          <div className="flex items-center gap-2">
            <select
              className="input-field text-xs py-1 flex-1"
              value={activeSessionId}
              disabled={!project}
              onChange={(e) => {
                const next = e.target.value;
                setActiveSessionId(next);
                if (project && next) void loadMessages(project.id, next);
              }}
            >
              {sessions.length === 0 && <option value="">新会话（发送后自动保存）</option>}
              {sessions.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.title}
                </option>
              ))}
            </select>
            <button type="button" className="btn-secondary text-xs py-1 px-2" disabled={!project} onClick={() => void createSession()}>
              新建
            </button>
            {activeSessionId && (
              <button type="button" className="btn-danger text-xs py-1 px-2" onClick={() => void deleteSession()}>
                删
              </button>
            )}
          </div>

          <div className="flex items-center gap-2">
            <select
              className="input-field text-xs py-1 flex-1"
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
                className="btn-primary text-xs py-1 px-2.5"
                onClick={() => {
                  onClose();
                  onNavigate('tools');
                }}
              >
                去配置
              </button>
            )}
          </div>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-3 bg-[#F8FAFC]">
          {notice && <div className="status-banner status-banner-error">{notice}</div>}
          {messages.length === 0 && !streaming && (
            <div className="py-10 text-center space-y-2">
              <div className="text-sm font-semibold text-[#334155]">按需对话 · 本地落盘</div>
              <p className="text-xs text-[#64748B] leading-relaxed px-4">
                所有会话仅保存在本机 SQLite（<code className="font-mono-code">chat_sessions</code>），模型密钥通过 OS DPAPI 加密且不离开 Rust 宿主。
              </p>
            </div>
          )}
          {messages.map((m, idx) => (
            <div
              key={m.id ?? idx}
              className={`rounded-xl px-3.5 py-2.5 text-xs leading-relaxed whitespace-pre-wrap ${
                m.role === 'user'
                  ? 'bg-[#0D9488] text-white ml-8'
                  : 'bg-white border border-[#E2E8F0] text-[#0F172A] mr-6 shadow-xs'
              }`}
            >
              {m.content}
            </div>
          ))}
          {streaming && (
            <div className="rounded-xl px-3.5 py-2.5 text-xs leading-relaxed whitespace-pre-wrap bg-white border border-[#99F6E4] text-[#0F172A] mr-6">
              {streaming}
            </div>
          )}
          <div ref={endRef} />
        </div>

        <div className="p-3 border-t border-[#E2E8F0] bg-white space-y-2">
          <textarea
            className="input-field text-xs min-h-[68px] resize-none"
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            placeholder={
              !project
                ? '请先在案头创建或选择课题…'
                : !selectedProfile
                  ? '请先在「工具 → 模型与 DPAPI 密钥」配置模型…'
                  : '输入科研问题…（Ctrl+Enter 发送）'
            }
            disabled={!project || !selectedProfile || busy}
            onKeyDown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
                e.preventDefault();
                void send();
              }
            }}
          />
          <div className="flex items-center justify-between text-[11px] text-[#64748B]">
            <span>显式人工触发 · 不自动上传正文</span>
            <button
              type="button"
              className="btn-primary text-xs py-1.5 px-3"
              disabled={!project || !selectedProfile || !prompt.trim() || busy}
              onClick={() => void send()}
            >
              {busy ? '生成中…' : '发送'}
            </button>
          </div>
        </div>
      </aside>
    </div>
  );
}
