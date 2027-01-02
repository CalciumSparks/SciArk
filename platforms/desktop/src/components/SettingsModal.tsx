import { useEffect, useState } from 'react';
import {
  desktopApi,
  invokeCore,
  isTauriRuntime,
  lanApi,
  type DataDirStatus,
  type JobRuntimesResponse,
  type LanHostStatus,
  type LanSummaryResponse,
  type LocalCliStatus,
  type ModelProfileRecord,
  type ProjectSummary,
} from '../lib/core';
import type { SettingsTabId } from '../lib/workbench';

interface ComputeJobRow {
  id: string;
  title: string;
  kind: string;
  status: string;
  scriptPath: string;
  exitCode?: number | null;
  message?: string;
  logTail?: string;
  artifacts?: Array<{ name: string; bytes: number }>;
}

interface SyncConflictRow {
  id: string;
  entityType: string;
  entityId: string;
  localHash: string;
  remoteHash: string;
  peerId: string;
  status: string;
  createdAt: string;
}

const CATEGORIES: Array<{ id: SettingsTabId; label: string; desc: string }> = [
  { id: 'models', label: '模型与密钥', desc: 'BYOK / CLI / 预算' },
  { id: 'compute', label: '计算与引擎', desc: 'Python / R / Tectonic' },
  { id: 'collab', label: '协作与同步', desc: '局域网 / E2EE 冲突' },
  { id: 'ecosystem', label: '记忆、技能与 MCP', desc: 'L1–L3 / 只读技能' },
  { id: 'storage', label: '存储与维护', desc: '备份 / 隐私 / 调试' },
];

const MODEL_PRESETS = [
  { label: 'DeepSeek', transport: 'byok' as const, baseUrl: 'https://api.deepseek.com/v1', model: 'deepseek-chat' },
  { label: 'OpenAI', transport: 'byok' as const, baseUrl: 'https://api.openai.com/v1', model: 'gpt-4o-mini' },
  { label: '本机 Ollama', transport: 'openai' as const, baseUrl: 'http://127.0.0.1:11434/v1', model: 'qwen2.5:7b' },
];

export function SettingsModal({
  open,
  initialTab = 'models',
  project,
  devMode,
  onDevModeChange,
  onClose,
}: {
  open: boolean;
  initialTab?: SettingsTabId;
  project: ProjectSummary | null;
  devMode: boolean;
  onDevModeChange: (enabled: boolean) => void;
  onClose: () => void;
}) {
  const [tab, setTab] = useState<SettingsTabId>(initialTab);
  const [status, setStatus] = useState('');
  const [statusKind, setStatusKind] = useState<'info' | 'warn' | 'error'>('info');

  // Models & DPAPI key vault
  const [profiles, setProfiles] = useState<ModelProfileRecord[]>([]);
  const [keyMap, setKeyMap] = useState<Record<string, boolean>>({});
  const [selectedProfileId, setSelectedProfileId] = useState('');
  const [apiKeyInput, setApiKeyInput] = useState('');
  const [remoteModels, setRemoteModels] = useState<string[]>([]);
  const [cliStatuses, setCliStatuses] = useState<LocalCliStatus[]>([]);

  const [newLabel, setNewLabel] = useState('');
  const [newTransport, setNewTransport] = useState<'byok' | 'openai' | 'local-cli'>('byok');
  const [newKind, setNewKind] = useState<'chat' | 'embedding'>('chat');
  const [newBaseUrl, setNewBaseUrl] = useState('https://api.deepseek.com/v1');
  const [newModel, setNewModel] = useState('deepseek-chat');
  const [newCliAgent, setNewCliAgent] = useState('claude');
  const [budgetLimit, setBudgetLimit] = useState('0');
  const [aiUsage, setAiUsage] = useState<Record<string, unknown> | null>(null);

  // Dev-only SSE tester
  const [chatPrompt, setChatPrompt] = useState('用一句话说明证据溯源的意义。');
  const [chatOutput, setChatOutput] = useState('');
  const [chatBusy, setChatBusy] = useState(false);

  // Compute jobs & Tectonic
  const [runtimesResp, setRuntimesResp] = useState<JobRuntimesResponse | null>(null);
  const [latexStatus, setLatexStatus] = useState<Record<string, unknown> | null>(null);
  const [manualPy, setManualPy] = useState('');
  const [manualR, setManualR] = useState('');
  const [jobs, setJobs] = useState<ComputeJobRow[]>([]);
  const [selectedJob, setSelectedJob] = useState<ComputeJobRow | null>(null);
  const [jobKind, setJobKind] = useState<'python' | 'r' | 'shell'>('python');
  const [jobTitle, setJobTitle] = useState('');
  const [jobScript, setJobScript] = useState('scripts/analysis.py');
  const [jobArgs, setJobArgs] = useState('');
  const [jobTimeout, setJobTimeout] = useState('300');

  // LAN & Sync conflicts
  const [lanStatus, setLanStatus] = useState<LanHostStatus | null>(null);
  const [lanDeviceName, setLanDeviceName] = useState('');
  const [lanEmail, setLanEmail] = useState('');
  const [inviteTtl, setInviteTtl] = useState('10');
  const [inviteCodeOut, setInviteCodeOut] = useState('');
  const [pairHost, setPairHost] = useState('127.0.0.1');
  const [pairPort, setPairPort] = useState('47900');
  const [pairCode, setPairCode] = useState('');
  const [lanGrants, setLanGrants] = useState<Array<Record<string, unknown>>>([]);
  const [lanSummary, setLanSummary] = useState<LanSummaryResponse | null>(null);
  const [syncConflicts, setSyncConflicts] = useState<SyncConflictRow[]>([]);

  // Ecosystem
  const [memories, setMemories] = useState<Array<Record<string, unknown>>>([]);
  const [memTitle, setMemTitle] = useState('');
  const [memContent, setMemContent] = useState('');
  const [skills, setSkills] = useState<Array<Record<string, unknown>>>([]);
  const [workflows, setWorkflows] = useState<Array<Record<string, unknown>>>([]);
  const [mcpClients, setMcpClients] = useState<Array<Record<string, unknown>>>([]);
  const [mcpName, setMcpName] = useState('');
  const [mcpEndpoint, setMcpEndpoint] = useState('http://127.0.0.1:8787/mcp');

  // Storage & Maintenance
  const [dataDirInfo, setDataDirInfo] = useState<DataDirStatus | null>(null);
  const [customDataDir, setCustomDataDir] = useState('');
  const [healthResult, setHealthResult] = useState<Record<string, unknown> | null>(null);
  const [privacyResult, setPrivacyResult] = useState<Record<string, unknown> | null>(null);
  const [updateResult, setUpdateResult] = useState<Record<string, unknown> | null>(null);
  const [backupPath, setBackupPath] = useState('');

  const selectedProfile = profiles.find((p) => p.id === selectedProfileId) ?? profiles[0] ?? null;

  function notify(msg: string, kind: 'info' | 'warn' | 'error' = 'info') {
    setStatus(msg);
    setStatusKind(kind);
  }

  useEffect(() => {
    setTab(initialTab);
  }, [initialTab, open]);

  useEffect(() => {
    if (open) void loadAll();
  }, [open, project?.id]);

  useEffect(() => {
    if (!open || !isTauriRuntime()) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    void desktopApi.onJobUpdated(() => {
      if (!disposed && project?.id) void loadJobs(project.id);
    }).then((fn) => {
      unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [open, project?.id]);

  async function loadAll() {
    if (!isTauriRuntime()) {
      notify('浏览器预览模式：桌面运行时能力（密钥库 / 计算任务 / 协作）需在 Tauri 宿主中运行。', 'warn');
      return;
    }
    try {
      const [pRes, ddRes, rtRes, texRes, mRes, sRes, wRes, mcpRes, budgetRes, usageRes, scRes] = await Promise.all([
        invokeCore<{ profiles?: ModelProfileRecord[] }>('models.profiles.get').catch(() => ({ profiles: [] })),
        desktopApi.dataDirStatus().catch(() => null),
        desktopApi.jobsDetectRuntimes().catch(() => null),
        invokeCore<Record<string, unknown>>('latex.status').catch(() => null),
        project
          ? invokeCore<{ entries?: Array<Record<string, unknown>> }>('memory.list', { projectId: project.id }).catch(() => ({ entries: [] }))
          : Promise.resolve({ entries: [] }),
        invokeCore<{ skills?: Array<Record<string, unknown>> }>('skills.list').catch(() => ({ skills: [] })),
        invokeCore<{ templates?: Array<Record<string, unknown>> }>('workflow.templates').catch(() => ({ templates: [] })),
        invokeCore<{ clients?: Array<Record<string, unknown>> }>('mcp.client.list').catch(() => ({ clients: [] })),
        invokeCore<{ dailyTokenLimit?: number }>('ai.budget.get').catch(() => ({ dailyTokenLimit: 0 })),
        invokeCore<Record<string, unknown>>('ai.usage.summary', project ? { projectId: project.id } : {}).catch(() => null),
        project
          ? invokeCore<{ conflicts?: SyncConflictRow[] }>('sync.conflicts', { projectId: project.id }).catch(() => ({ conflicts: [] }))
          : Promise.resolve({ conflicts: [] }),
      ]);

      const list = pRes.profiles ?? [];
      setProfiles(list);
      if (!selectedProfileId && list[0]?.id) setSelectedProfileId(list[0].id);
      const nextKeys: Record<string, boolean> = {};
      await Promise.all(
        list.map(async (p) => {
          if (p.transport !== 'local-cli' && p.baseUrl) {
            nextKeys[p.id] = await desktopApi.modelKeyHas(p.id, p.baseUrl).catch(() => false);
          }
        }),
      );
      setKeyMap(nextKeys);
      setDataDirInfo(ddRes);
      setCustomDataDir(ddRes?.savedPreference ?? ddRes?.dataDir ?? '');
      setRuntimesResp(rtRes);
      setLatexStatus(texRes);
      setManualPy(rtRes?.settings.pythonPath ?? '');
      setManualR(rtRes?.settings.rPath ?? '');
      setMemories(mRes.entries ?? []);
      setSkills(sRes.skills ?? []);
      setWorkflows(wRes.templates ?? []);
      setMcpClients(mcpRes.clients ?? []);
      setBudgetLimit(String(budgetRes.dailyTokenLimit ?? 0));
      setAiUsage(usageRes);
      setSyncConflicts(scRes.conflicts ?? []);

      if (project?.id) await loadJobs(project.id);
      await loadLan();
    } catch (e) {
      notify(`加载设置失败：${String(e)}`, 'error');
    }
  }

  async function loadJobs(projectId: string) {
    try {
      const res = await invokeCore<{ jobs?: ComputeJobRow[] }>('jobs.list', { projectId, limit: 30 });
      const rows = res.jobs ?? [];
      setJobs(rows);
      if (selectedJob) {
        const refreshed = rows.find((r) => r.id === selectedJob.id);
        if (refreshed) setSelectedJob(refreshed);
      }
    } catch {
      // keep existing
    }
  }

  async function loadLan() {
    try {
      const [idRes, hostSt, gRes] = await Promise.all([
        invokeCore<{ device?: { name?: string }; account?: { email?: string } | null }>('lan.identity').catch(() => ({})),
        lanApi.hostStatus().catch(() => null),
        invokeCore<{ grants?: Array<Record<string, unknown>> }>('lan.grants').catch(() => ({ grants: [] })),
      ]);
      const idData = idRes as { device?: { name?: string }; account?: { email?: string } | null };
      setLanDeviceName(idData.device?.name ?? '');
      setLanEmail(idData.account?.email ?? '');
      setLanStatus(hostSt);
      setLanGrants(gRes.grants ?? []);
    } catch {
      // ignore
    }
  }

  async function saveProfile() {
    if (!newLabel.trim()) {
      notify('请填写配置名称。', 'warn');
      return;
    }
    try {
      await invokeCore('models.profiles.save', {
        label: newLabel.trim(),
        kind: newKind,
        transport: newTransport,
        baseUrl: newTransport === 'local-cli' ? '' : newBaseUrl.trim(),
        model: newTransport === 'local-cli' ? newCliAgent : newModel.trim(),
        cliAgent: newTransport === 'local-cli' ? newCliAgent : undefined,
        enabled: true,
      });
      setNewLabel('');
      notify('已保存模型配置（密钥与配置分离存储）。');
      await loadAll();
    } catch (e) {
      notify(`保存失败：${String(e)}`, 'error');
    }
  }

  async function saveKey() {
    if (!selectedProfile || !apiKeyInput.trim()) return;
    try {
      await desktopApi.modelKeySave(selectedProfile.id, selectedProfile.baseUrl, apiKeyInput.trim());
      setApiKeyInput('');
      notify('API 密钥已由系统密钥库加密保存，不进入数据库或日志。');
      await loadAll();
    } catch (e) {
      notify(`保存密钥失败：${String(e)}`, 'error');
    }
  }

  async function resolveConflict(conflictId: string, choice: 'keep_local' | 'accept_remote' | 'keep_both') {
    if (!project) return;
    try {
      await invokeCore('sync.resolveConflict', {
        projectId: project.id,
        conflictId,
        choice,
      });
      notify('已记录同步冲突处理结果。');
      await loadAll();
    } catch (e) {
      notify(`处理冲突失败：${String(e)}`, 'error');
    }
  }

  async function runStreamTest() {
    if (!selectedProfile || !chatPrompt.trim()) return;
    const reqId = `sse-${Date.now()}`;
    setChatBusy(true);
    setChatOutput('');
    const unlisten = await desktopApi.onModelDelta((payload) => {
      if (payload.requestId === reqId) setChatOutput((prev) => prev + payload.delta);
    });
    try {
      const res = await desktopApi.modelChatStream(reqId, selectedProfile, [
        { role: 'user', content: chatPrompt.trim() },
      ]);
      if (res.success) {
        setChatOutput(res.content);
        notify(`连接测试成功（${res.elapsedMilliseconds} ms）。`);
      } else {
        notify(`测试失败：${res.error ?? '未知错误'}`, 'error');
      }
    } finally {
      unlisten();
      setChatBusy(false);
    }
  }

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/45 flex items-center justify-center p-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-5xl h-[84vh] bg-white rounded-2xl border border-[#CBD5E1] shadow-2xl overflow-hidden flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="px-5 py-3 border-b border-[#E2E8F0] bg-[#F8FAFC] flex items-center justify-between gap-3 shrink-0">
          <div>
            <h2 className="text-sm font-bold text-[#0F172A]">设置与运行时中心</h2>
            <p className="text-[11px] text-[#64748B]">
              模型与密钥、本地计算引擎、协作同步、技能与 MCP、备份与隐私维护
            </p>
          </div>
          <div className="flex items-center gap-2">
            <button type="button" className="btn-secondary text-xs py-1 px-2.5" onClick={() => void loadAll()}>
              刷新状态
            </button>
            <button type="button" className="btn-primary text-xs py-1 px-3" onClick={onClose}>
              完成
            </button>
          </div>
        </div>

        <div className="flex flex-1 min-h-0 overflow-hidden">
          {/* Left category nav */}
          <nav className="w-52 shrink-0 bg-[#F1F5F9] border-r border-[#E2E8F0] p-2.5 space-y-1 overflow-y-auto">
            {CATEGORIES.map((c) => {
              const active = tab === c.id;
              return (
                <button
                  key={c.id}
                  type="button"
                  onClick={() => setTab(c.id)}
                  className={`w-full text-left px-3 py-2 rounded-lg transition-colors cursor-pointer ${
                    active ? 'bg-white text-[#0F766E] shadow-xs border border-[#99F6E4]' : 'text-[#334155] hover:bg-white/60'
                  }`}
                >
                  <div className="text-xs font-semibold">{c.label}</div>
                  <div className="text-[10.5px] text-[#64748B] mt-0.5">{c.desc}</div>
                </button>
              );
            })}
          </nav>

          {/* Right content */}
          <div className="flex-1 overflow-y-auto p-5 space-y-4 bg-[#F8FAFC]">
            {status && (
              <div
                className={`status-banner ${
                  statusKind === 'error'
                    ? 'status-banner-error'
                    : statusKind === 'warn'
                      ? 'status-banner-warn'
                      : ''
                }`}
              >
                <span>{status}</span>
                <button type="button" className="btn-ghost py-0 px-1" onClick={() => setStatus('')}>
                  ×
                </button>
              </div>
            )}

            {tab === 'models' && (
              <div className="space-y-4">
                <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
                  <section className="card-raised p-4 space-y-3">
                    <h3 className="text-sm font-semibold text-[#0F172A]">已保存模型配置</h3>
                    {profiles.length === 0 ? (
                      <div className="text-xs text-[#64748B] py-3">尚未配置模型；在右侧一键添加预设。</div>
                    ) : (
                      <ul className="divide-y divide-[#E2E8F0] text-xs">
                        {profiles.map((p) => {
                          const active = selectedProfile?.id === p.id;
                          const hasKey = keyMap[p.id];
                          return (
                            <li
                              key={p.id}
                              onClick={() => setSelectedProfileId(p.id)}
                              className={`py-2 px-2 rounded flex items-center justify-between gap-2 cursor-pointer ${
                                active ? 'bg-[#F0FDFA] border border-[#99F6E4]' : 'hover:bg-[#F8FAFC]'
                              }`}
                            >
                              <div className="min-w-0">
                                <div className="font-semibold text-[#0F172A] truncate">{p.label || p.id}</div>
                                <div className="font-mono-code text-[11px] text-[#64748B] truncate">
                                  {p.transport} · {p.model}
                                  {p.transport !== 'local-cli' && (
                                    <span className={hasKey ? ' text-[#059669]' : ' text-[#D97706]'}>
                                      {' · '}{hasKey ? '已存密钥' : '未存密钥'}
                                    </span>
                                  )}
                                </div>
                              </div>
                              <button
                                type="button"
                                className="btn-danger text-[10.5px] py-0.5 px-2 shrink-0"
                                onClick={(e) => {
                                  e.stopPropagation();
                                  void invokeCore('models.profiles.delete', { id: p.id }).then(() => loadAll());
                                }}
                              >
                                删除
                              </button>
                            </li>
                          );
                        })}
                      </ul>
                    )}
                  </section>

                  <section className="card-raised p-4 space-y-2.5">
                    <div className="flex items-center justify-between gap-2">
                      <h3 className="text-sm font-semibold text-[#0F172A]">新增模型连接</h3>
                      <div className="flex gap-1">
                        {MODEL_PRESETS.map((preset) => (
                          <button
                            key={preset.label}
                            type="button"
                            className="btn-ghost text-[10.5px] py-0.5 px-2 bg-[#F1F5F9]"
                            onClick={() => {
                              setNewLabel(preset.label);
                              setNewTransport(preset.transport);
                              setNewKind('chat');
                              setNewBaseUrl(preset.baseUrl);
                              setNewModel(preset.model);
                            }}
                          >
                            {preset.label}
                          </button>
                        ))}
                      </div>
                    </div>
                    <input className="input-field text-xs" value={newLabel} onChange={(e) => setNewLabel(e.target.value)} placeholder="配置名称，例如 DeepSeek Chat" />
                    <div className="grid grid-cols-2 gap-2">
                      <select
                        className="input-field text-xs"
                        value={newTransport}
                        onChange={(e) => {
                          const v = e.target.value as 'byok' | 'openai' | 'local-cli';
                          setNewTransport(v);
                          if (v === 'local-cli') setNewKind('chat');
                        }}
                      >
                        <option value="byok">自带密钥 (BYOK)</option>
                        <option value="openai">OpenAI 兼容端点</option>
                        <option value="local-cli">本机 Agent CLI (免密钥)</option>
                      </select>
                      <select
                        className="input-field text-xs"
                        value={newKind}
                        disabled={newTransport === 'local-cli'}
                        onChange={(e) => setNewKind(e.target.value as 'chat' | 'embedding')}
                      >
                        <option value="chat">对话与分析</option>
                        <option value="embedding">向量检索</option>
                      </select>
                    </div>
                    {newTransport === 'local-cli' ? (
                      <select className="input-field text-xs" value={newCliAgent} onChange={(e) => setNewCliAgent(e.target.value)}>
                        <option value="claude">Claude Code</option>
                        <option value="codex">Codex CLI</option>
                      </select>
                    ) : (
                      <div className="grid grid-cols-1 gap-2">
                        <input className="input-field text-xs font-mono-code" value={newBaseUrl} onChange={(e) => setNewBaseUrl(e.target.value)} placeholder="https://api.deepseek.com/v1" />
                        <input className="input-field text-xs font-mono-code" value={newModel} onChange={(e) => setNewModel(e.target.value)} placeholder="模型 ID" />
                      </div>
                    )}
                    <div className="flex justify-end">
                      <button type="button" className="btn-primary text-xs py-1.5" onClick={() => void saveProfile()}>
                        保存配置
                      </button>
                    </div>
                  </section>
                </div>

                {selectedProfile && selectedProfile.transport !== 'local-cli' && (
                  <section className="card-raised p-4 space-y-2.5">
                    <div className="text-sm font-semibold text-[#0F172A]">
                      系统加密密钥库 · {selectedProfile.label || selectedProfile.id}
                    </div>
                    <div className="flex flex-wrap gap-2">
                      <input
                        type="password"
                        className="input-field text-xs max-w-sm"
                        value={apiKeyInput}
                        onChange={(e) => setApiKeyInput(e.target.value)}
                        placeholder="输入 API Key（只写不显）"
                      />
                      <button type="button" className="btn-primary text-xs py-1.5" onClick={() => void saveKey()}>
                        加密保存
                      </button>
                      <button
                        type="button"
                        className="btn-danger text-xs py-1.5"
                        onClick={() =>
                          void desktopApi.modelKeyClear(selectedProfile.id, selectedProfile.baseUrl).then(() => {
                            notify('已清除密钥。');
                            return loadAll();
                          })
                        }
                      >
                        清除密钥
                      </button>
                      <button
                        type="button"
                        className="btn-secondary text-xs py-1.5"
                        onClick={() =>
                          void desktopApi.modelListRemote(selectedProfile).then((res) => {
                            if (res.success) {
                              setRemoteModels(res.models);
                              notify(`已拉取 ${res.models.length} 个可用模型。`);
                            } else {
                              notify(`拉取失败：${res.error ?? '未知错误'}`, 'error');
                            }
                          })
                        }
                      >
                        拉取模型列表
                      </button>
                    </div>
                    {remoteModels.length > 0 && (
                      <div className="flex flex-wrap gap-1.5 max-h-24 overflow-y-auto pt-1">
                        {remoteModels.slice(0, 30).map((m) => (
                          <button
                            key={m}
                            type="button"
                            className="badge badge-slate font-mono-code cursor-pointer hover:bg-[#CCFBF1]"
                            onClick={() => setNewModel(m)}
                          >
                            {m}
                          </button>
                        ))}
                      </div>
                    )}
                  </section>
                )}

                <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
                  <section className="card-raised p-4 space-y-2.5 text-xs">
                    <div className="flex items-center justify-between">
                      <h3 className="text-sm font-semibold text-[#0F172A]">每日 Token 预算与用量</h3>
                      <span className="font-mono-code text-[#64748B]">
                        累计 {String(aiUsage?.totalTokens ?? 0)} tok
                      </span>
                    </div>
                    <div className="flex gap-2 items-center">
                      <input className="input-field max-w-[160px] text-xs font-mono-code" value={budgetLimit} onChange={(e) => setBudgetLimit(e.target.value)} placeholder="0 为不限" />
                      <button
                        type="button"
                        className="btn-secondary text-xs py-1.5"
                        onClick={() =>
                          void invokeCore('ai.budget.set', {
                            dailyTokenLimit: Math.max(0, Math.floor(Number(budgetLimit) || 0)),
                          }).then(() => notify('已保存每日预算上限。'))
                        }
                      >
                        保存上限
                      </button>
                    </div>
                  </section>

                  <section className="card-raised p-4 space-y-2.5 text-xs">
                    <div className="flex items-center justify-between">
                      <h3 className="text-sm font-semibold text-[#0F172A]">本机 Agent CLI</h3>
                      <button
                        type="button"
                        className="btn-secondary text-xs py-1"
                        onClick={() =>
                          void desktopApi.localCliDetectAll().then((res) => {
                            setCliStatuses(res);
                            notify('已完成本机 CLI 探测。');
                          })
                        }
                      >
                        探测
                      </button>
                    </div>
                    {cliStatuses.length === 0 ? (
                      <div className="text-[#64748B]">点击「探测」检测本机 Claude Code / Codex 登录状态。</div>
                    ) : (
                      <ul className="space-y-1.5">
                        {cliStatuses.map((c) => (
                          <li key={c.agent} className="flex items-center justify-between p-2 rounded bg-[#F8FAFC] border border-[#E2E8F0]">
                            <span className="font-medium text-[#0F172A]">{c.displayName}</span>
                            <span className={c.ready ? 'badge badge-green' : 'badge badge-amber'}>
                              {c.ready ? '就绪' : c.installed ? '未登录' : '未安装'}
                            </span>
                          </li>
                        ))}
                      </ul>
                    )}
                  </section>
                </div>

                {devMode && (
                  <section className="card-raised p-4 space-y-2.5 border border-[#C7D2FE]">
                    <div className="flex items-center gap-2">
                      <h3 className="text-sm font-semibold text-[#0F172A]">开发者调试 · 流式网关测试台</h3>
                      <span className="badge badge-indigo">Dev</span>
                    </div>
                    <textarea className="input-field text-xs min-h-[54px]" value={chatPrompt} onChange={(e) => setChatPrompt(e.target.value)} />
                    <button type="button" className="btn-primary text-xs py-1.5" disabled={!selectedProfile || chatBusy} onClick={() => void runStreamTest()}>
                      {chatBusy ? '响应中…' : '发送测试请求'}
                    </button>
                    {chatOutput && (
                      <pre className="p-2.5 rounded bg-[#0F172A] text-[#E2E8F0] text-xs whitespace-pre-wrap max-h-36 overflow-y-auto">
                        {chatOutput}
                      </pre>
                    )}
                  </section>
                )}
              </div>
            )}

            {tab === 'compute' && (
              <div className="space-y-4 text-xs">
                <section className="card-raised p-4 space-y-3">
                  <div className="flex items-center justify-between">
                    <h3 className="text-sm font-semibold text-[#0F172A]">排版与计算运行时</h3>
                    <span className={`badge ${latexStatus?.available ? 'badge-green' : 'badge-slate'}`}>
                      Tectonic: {latexStatus?.available ? '已就绪' : '未检测到'}
                    </span>
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
                    {(runtimesResp?.runtimes ?? []).map((rt) => (
                      <div key={rt.kind} className="p-2.5 rounded-lg border border-[#E2E8F0] bg-[#F8FAFC]">
                        <div className="flex justify-between font-medium text-[#0F172A]">
                          <span>{rt.displayName}</span>
                          <span className={rt.available ? 'text-[#059669]' : 'text-[#DC2626]'}>
                            {rt.available ? rt.version : '不可用'}
                          </span>
                        </div>
                        <div className="text-[#64748B] font-mono-code truncate mt-0.5">
                          {rt.available ? rt.executablePath : rt.hint}
                        </div>
                      </div>
                    ))}
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
                    <input className="input-field text-xs font-mono-code" value={manualPy} onChange={(e) => setManualPy(e.target.value)} placeholder="手动指定 python 路径（可选）" />
                    <input className="input-field text-xs font-mono-code" value={manualR} onChange={(e) => setManualR(e.target.value)} placeholder="手动指定 Rscript 路径（可选）" />
                  </div>
                  <div className="flex justify-end">
                    <button
                      type="button"
                      className="btn-secondary text-xs py-1.5"
                      onClick={() =>
                        void desktopApi.jobsSaveRuntimes(manualPy.trim() || null, manualR.trim() || null).then((res) => {
                          setRuntimesResp(res);
                          notify('已保存解释器路径并重新探测。');
                        })
                      }
                    >
                      保存并重测
                    </button>
                  </div>
                </section>

                <section className="card-raised p-4 space-y-3">
                  <h3 className="text-sm font-semibold text-[#0F172A]">启动课题计算任务</h3>
                  <div className="grid grid-cols-1 md:grid-cols-4 gap-2">
                    <select className="input-field text-xs" value={jobKind} onChange={(e) => setJobKind(e.target.value as 'python' | 'r' | 'shell')}>
                      <option value="python">Python</option>
                      <option value="r">R</option>
                      <option value="shell">Shell</option>
                    </select>
                    <input className="input-field text-xs md:col-span-2" value={jobTitle} onChange={(e) => setJobTitle(e.target.value)} placeholder="任务名称" />
                    <input className="input-field text-xs" value={jobTimeout} onChange={(e) => setJobTimeout(e.target.value)} placeholder="超时秒数" />
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
                    <input className="input-field text-xs font-mono-code" value={jobScript} onChange={(e) => setJobScript(e.target.value)} placeholder="课题内相对脚本路径，如 scripts/analysis.py" />
                    <input className="input-field text-xs font-mono-code" value={jobArgs} onChange={(e) => setJobArgs(e.target.value)} placeholder="参数（空格分隔）" />
                  </div>
                  <div className="flex justify-end">
                    <button
                      type="button"
                      className="btn-primary text-xs py-1.5"
                      disabled={!project || !jobTitle.trim()}
                      onClick={() => {
                        if (!project) return;
                        void desktopApi
                          .jobsStart({
                            projectId: project.id,
                            kind: jobKind,
                            title: jobTitle.trim(),
                            scriptPath: jobScript.trim(),
                            args: jobArgs.trim() ? jobArgs.trim().split(/\s+/) : [],
                            timeoutSeconds: Math.max(1, Math.min(86400, Number(jobTimeout) || 300)),
                          })
                          .then(() => {
                            setJobTitle('');
                            notify('已启动计算任务。');
                            return loadJobs(project.id);
                          })
                          .catch((e) => notify(`启动失败：${String(e)}`, 'error'));
                      }}
                    >
                      运行任务
                    </button>
                  </div>

                  <ul className="divide-y divide-[#E2E8F0] pt-2 border-t border-[#E2E8F0]">
                    {jobs.map((j) => (
                      <li key={j.id} className="py-2 flex items-center justify-between gap-2">
                        <button type="button" className="text-left min-w-0 flex-1 cursor-pointer" onClick={() => setSelectedJob(j)}>
                          <div className="font-medium text-[#0F172A] truncate">
                            {j.title} <span className="font-mono-code text-[#64748B]">({j.kind})</span>
                          </div>
                          <div className="text-[#64748B] font-mono-code truncate">
                            {j.status} · {j.scriptPath}
                          </div>
                        </button>
                        {(j.status === 'running' || j.status === 'queued') && (
                          <button type="button" className="btn-danger text-[10.5px] py-0.5 px-2" onClick={() => void desktopApi.jobsCancel(j.id).then(() => project && loadJobs(project.id))}>
                            取消
                          </button>
                        )}
                      </li>
                    ))}
                    {jobs.length === 0 && <li className="py-3 text-center text-[#64748B]">暂无计算任务记录</li>}
                  </ul>
                  {selectedJob && (
                    <pre className="p-3 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code max-h-40 overflow-auto whitespace-pre-wrap">
                      {selectedJob.logTail || `${selectedJob.title} (${selectedJob.status}) — 暂无日志`}
                    </pre>
                  )}
                </section>
              </div>
            )}

            {tab === 'collab' && (
              <div className="space-y-4 text-xs">
                <section className="card-raised p-4 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div>
                      <h3 className="text-sm font-semibold text-[#0F172A]">局域网点对点协作</h3>
                      <div className="text-[#64748B] font-mono-code mt-0.5">
                        {lanStatus?.running ? `运行中 · TCP ${lanStatus.port}` : '已停止'}
                      </div>
                    </div>
                    <button
                      type="button"
                      className="btn-primary text-xs py-1.5"
                      onClick={() =>
                        void (lanStatus?.running ? lanApi.hostStop() : lanApi.hostStart())
                          .then((next) => {
                            setLanStatus(next);
                            if (next.port) setPairPort(String(next.port));
                            notify(next.running ? '协作主机已启动。' : '协作主机已停止。');
                          })
                          .catch((e) => notify(`切换失败：${String(e)}`, 'error'))
                      }
                    >
                      {lanStatus?.running ? '停止主机' : '启动主机'}
                    </button>
                  </div>
                  <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
                    <input className="input-field text-xs" value={lanDeviceName} onChange={(e) => setLanDeviceName(e.target.value)} placeholder="设备名称" />
                    <input className="input-field text-xs" value={lanEmail} onChange={(e) => setLanEmail(e.target.value)} placeholder="可选邮箱" />
                    <button
                      type="button"
                      className="btn-secondary text-xs py-1.5"
                      onClick={() =>
                        void invokeCore('lan.saveIdentity', { name: lanDeviceName.trim() || 'SciArk' })
                          .then(() => lanEmail.trim() && invokeCore('lan.saveAccount', { email: lanEmail.trim(), displayName: lanDeviceName.trim() }))
                          .then(() => notify('已保存设备身份。'))
                      }
                    >
                      保存身份
                    </button>
                  </div>
                  <div className="grid grid-cols-1 lg:grid-cols-2 gap-3 pt-2 border-t border-[#E2E8F0]">
                    <div className="space-y-2">
                      <div className="font-semibold text-[#0F172A]">主机：生成一次性配对码</div>
                      <div className="flex gap-2">
                        <select className="input-field text-xs max-w-[110px]" value={inviteTtl} onChange={(e) => setInviteTtl(e.target.value)}>
                          <option value="5">5 分钟</option>
                          <option value="10">10 分钟</option>
                          <option value="30">30 分钟</option>
                        </select>
                        <button
                          type="button"
                          className="btn-primary text-xs py-1"
                          disabled={!project}
                          onClick={() =>
                            project &&
                            void lanApi
                              .createInvite(project.id, 'participant', Number(inviteTtl) || 10)
                              .then((res) => setInviteCodeOut(res.formattedCode ?? res.invite?.code ?? ''))
                          }
                        >
                          生成配对码
                        </button>
                      </div>
                      {inviteCodeOut && (
                        <div className="p-2 rounded bg-[#F0FDFA] border border-[#0D9488] text-center font-mono-code text-base font-bold text-[#0F766E]">
                          {inviteCodeOut}
                        </div>
                      )}
                    </div>
                    <div className="space-y-2">
                      <div className="font-semibold text-[#0F172A]">访客：配对主机</div>
                      <div className="grid grid-cols-3 gap-2">
                        <input className="input-field text-xs col-span-2 font-mono-code" value={pairHost} onChange={(e) => setPairHost(e.target.value)} placeholder="主机 IP" />
                        <input className="input-field text-xs font-mono-code" value={pairPort} onChange={(e) => setPairPort(e.target.value)} placeholder="端口" />
                      </div>
                      <div className="flex gap-2">
                        <input className="input-field text-xs font-mono-code" value={pairCode} onChange={(e) => setPairCode(e.target.value)} placeholder="8 位配对码" />
                        <button
                          type="button"
                          className="btn-primary text-xs py-1 shrink-0"
                          onClick={() =>
                            void lanApi
                              .guestPair(pairHost.trim(), Number(pairPort) || 47900, pairCode.trim())
                              .then(() => {
                                setPairCode('');
                                notify('配对成功。');
                                return loadLan();
                              })
                              .catch((e) => notify(`配对失败：${String(e)}`, 'error'))
                          }
                        >
                          配对
                        </button>
                      </div>
                    </div>
                  </div>
                  {lanGrants.length > 0 && (
                    <ul className="divide-y divide-[#E2E8F0] pt-2 border-t border-[#E2E8F0]">
                      {lanGrants.map((g) => {
                        const gid = String(g.grantId ?? '');
                        const pid = String(g.projectId ?? '');
                        const revoked = Boolean(g.revokedAt);
                        return (
                          <li key={gid} className="py-1.5 flex items-center justify-between gap-2">
                            <span className="truncate font-mono-code">
                              {String(g.projectTitle || pid)} · {String(g.deviceName || g.deviceId)}
                              {revoked && <span className="ml-1.5 text-[#DC2626]">已撤销</span>}
                            </span>
                            {!revoked && (
                              <div className="flex gap-1.5">
                                <button
                                  type="button"
                                  className="btn-secondary text-[10.5px] py-0.5 px-2"
                                  onClick={() =>
                                    void lanApi
                                      .guestSummary(pairHost.trim(), Number(pairPort) || 47900, gid, pid)
                                      .then((s) => setLanSummary(s))
                                      .catch((e) => notify(String(e), 'error'))
                                  }
                                >
                                  读摘要
                                </button>
                                <button
                                  type="button"
                                  className="btn-danger text-[10.5px] py-0.5 px-2"
                                  onClick={() => void lanApi.revokeGrant(pid, gid).then(() => loadLan())}
                                >
                                  撤销
                                </button>
                              </div>
                            )}
                          </li>
                        );
                      })}
                    </ul>
                  )}
                  {lanSummary && (
                    <div className="p-2.5 rounded bg-[#F8FAFC] border border-[#E2E8F0] font-mono-code">
                      {lanSummary.project.title} · 文献 {lanSummary.counts.papers} · 稿件 {lanSummary.counts.drafts} · 批注 {lanSummary.counts.annotations}
                    </div>
                  )}
                </section>

                <section className="card-raised p-4 space-y-2.5">
                  <h3 className="text-sm font-semibold text-[#0F172A]">跨端同步冲突（{syncConflicts.length}）</h3>
                  {syncConflicts.length === 0 ? (
                    <div className="text-[#64748B] py-2">当前无未解决的端到端同步冲突。</div>
                  ) : (
                    <ul className="divide-y divide-[#E2E8F0]">
                      {syncConflicts.map((c) => (
                        <li key={c.id} className="py-2 flex flex-wrap items-center justify-between gap-2">
                          <div>
                            <div className="font-medium text-[#0F172A]">{c.entityType} · {c.entityId}</div>
                            <div className="font-mono-code text-[11px] text-[#64748B]">状态：{c.status}</div>
                          </div>
                          {!c.status.startsWith('resolved:') && (
                            <div className="flex gap-1.5">
                              <button type="button" className="btn-secondary text-[10.5px] py-0.5 px-2" onClick={() => void resolveConflict(c.id, 'keep_local')}>保留本地</button>
                              <button type="button" className="btn-secondary text-[10.5px] py-0.5 px-2" onClick={() => void resolveConflict(c.id, 'accept_remote')}>采用远端</button>
                              <button type="button" className="btn-primary text-[10.5px] py-0.5 px-2" onClick={() => void resolveConflict(c.id, 'keep_both')}>保留两份</button>
                            </div>
                          )}
                        </li>
                      ))}
                    </ul>
                  )}
                </section>
              </div>
            )}

            {tab === 'ecosystem' && (
              <div className="grid grid-cols-1 lg:grid-cols-2 gap-4 text-xs">
                <section className="card-raised p-4 space-y-2.5">
                  <h3 className="text-sm font-semibold text-[#0F172A]">受审批 MCP 客户端</h3>
                  <div className="flex flex-wrap gap-2">
                    <input className="input-field text-xs max-w-[120px]" value={mcpName} onChange={(e) => setMcpName(e.target.value)} placeholder="名称" />
                    <input className="input-field text-xs font-mono-code flex-1 min-w-[160px]" value={mcpEndpoint} onChange={(e) => setMcpEndpoint(e.target.value)} placeholder="http://127.0.0.1:8787/mcp" />
                    <button
                      type="button"
                      className="btn-primary text-xs py-1"
                      disabled={!mcpName.trim() || !mcpEndpoint.trim()}
                      onClick={() =>
                        void invokeCore('mcp.client.approve', { name: mcpName.trim(), endpoint: mcpEndpoint.trim() })
                          .then(() => {
                            setMcpName('');
                            return loadAll();
                          })
                          .catch((e) => notify(String(e), 'error'))
                      }
                    >
                      审批添加
                    </button>
                  </div>
                  <ul className="divide-y divide-[#E2E8F0]">
                    {mcpClients.map((c, idx) => {
                      const revoked = String(c.status ?? '') === 'revoked' || Boolean(c.revokedAt);
                      return (
                        <li key={String(c.id ?? idx)} className="py-2 flex items-center justify-between gap-2">
                          <div className="min-w-0">
                            <div className="font-medium text-[#0F172A] truncate">{String(c.name ?? c.id)}</div>
                            <div className="font-mono-code text-[11px] text-[#64748B] truncate">{String(c.endpoint ?? '')}</div>
                          </div>
                          {!revoked && typeof c.id === 'string' && (
                            <button type="button" className="btn-danger text-[10.5px] py-0.5 px-2" onClick={() => void invokeCore('mcp.client.revoke', { id: c.id }).then(() => loadAll())}>
                              撤销
                            </button>
                          )}
                        </li>
                      );
                    })}
                    {mcpClients.length === 0 && <li className="py-3 text-[#64748B]">暂无外部 MCP 客户端</li>}
                  </ul>
                </section>

                <section className="card-raised p-4 space-y-2">
                  <h3 className="text-sm font-semibold text-[#0F172A]">内置 Markdown 技能（只读不执行脚本）</h3>
                  <ul className="divide-y divide-[#E2E8F0] max-h-56 overflow-y-auto">
                    {skills.map((s, i) => (
                      <li key={String(s.name ?? i)} className="py-1.5">
                        <div className="font-medium text-[#0F172A]">{String(s.name ?? 'skill')}</div>
                        <div className="text-[#64748B]">{String(s.description ?? '')}</div>
                      </li>
                    ))}
                  </ul>
                </section>

                <section className="card-raised p-4 space-y-2.5 lg:col-span-2">
                  <div className="flex items-center justify-between">
                    <h3 className="text-sm font-semibold text-[#0F172A]">课题记忆（{memories.length}）</h3>
                    <button
                      type="button"
                      className="btn-secondary text-xs py-1"
                      disabled={!project}
                      onClick={() => project && void invokeCore('memory.refresh', { projectId: project.id }).then(() => loadAll())}
                    >
                      刷新 L1 镜像
                    </button>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <input className="input-field text-xs max-w-xs" value={memTitle} onChange={(e) => setMemTitle(e.target.value)} placeholder="记忆标题" />
                    <input className="input-field text-xs flex-1 min-w-[200px]" value={memContent} onChange={(e) => setMemContent(e.target.value)} placeholder="记录本课题的关键约定…" />
                    <button
                      type="button"
                      className="btn-primary text-xs py-1"
                      disabled={!project || !memTitle.trim() || !memContent.trim()}
                      onClick={() =>
                        project &&
                        void invokeCore('memory.update', {
                          projectId: project.id,
                          layer: 'L2',
                          surface: 'notes',
                          title: memTitle.trim(),
                          content: memContent.trim(),
                        }).then(() => {
                          setMemTitle('');
                          setMemContent('');
                          return loadAll();
                        })
                      }
                    >
                      新增 L2 记忆
                    </button>
                  </div>
                  <ul className="divide-y divide-[#E2E8F0] max-h-48 overflow-y-auto">
                    {memories.map((m, i) => (
                      <li key={String(m.id ?? i)} className="py-2 flex items-start justify-between gap-2">
                        <div className="min-w-0">
                          <div className="font-medium text-[#0F172A] flex items-center gap-1.5">
                            <span className="badge badge-indigo">{String(m.layer ?? 'L1')}</span>
                            <span>{String(m.title ?? m.surface ?? '')}</span>
                          </div>
                          <div className="text-[#475569] mt-0.5">{String(m.content ?? '')}</div>
                        </div>
                        {typeof m.id === 'string' && (
                          <button type="button" className="text-[#DC2626] text-[11px] cursor-pointer" onClick={() => project && void invokeCore('memory.delete', { projectId: project.id, id: m.id }).then(() => loadAll())}>
                            删
                          </button>
                        )}
                      </li>
                    ))}
                  </ul>
                </section>

                <section className="card-raised p-4 space-y-2 lg:col-span-2">
                  <h3 className="text-sm font-semibold text-[#0F172A]">工作流检查点模板（{workflows.length}）</h3>
                  <ul className="divide-y divide-[#E2E8F0] max-h-44 overflow-y-auto">
                    {workflows.map((w, i) => (
                      <li key={String(w.id ?? i)} className="py-1.5 flex items-center justify-between gap-2">
                        <span className="font-medium text-[#0F172A]">{String(w.title ?? w.name ?? w.id)}</span>
                        <span className="font-mono-code text-[#64748B]">{Array.isArray(w.steps) ? w.steps.length : 0} 步</span>
                      </li>
                    ))}
                  </ul>
                </section>
              </div>
            )}

            {tab === 'storage' && (
              <div className="space-y-4 text-xs">
                <section className="card-raised p-4 space-y-3">
                  <h3 className="text-sm font-semibold text-[#0F172A]">本地数据目录</h3>
                  <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1 font-mono-code text-[11px] text-[#334155]">
                    <div>当前目录：{dataDirInfo?.dataDir ?? '—'}</div>
                    <div>数据库：{dataDirInfo?.dbPath ?? '—'}</div>
                  </div>
                  <div className="flex flex-wrap gap-2">
                    <input className="input-field text-xs font-mono-code flex-1 min-w-[220px]" value={customDataDir} onChange={(e) => setCustomDataDir(e.target.value)} />
                    <button
                      type="button"
                      className="btn-primary text-xs py-1.5"
                      onClick={() =>
                        void desktopApi.dataDirSet(customDataDir.trim()).then((next) => {
                          setDataDirInfo(next);
                          notify('已保存新数据目录偏好（重启生效）。');
                        }).catch((e) => notify(String(e), 'error'))
                      }
                    >
                      保存目录
                    </button>
                    <button
                      type="button"
                      className="btn-secondary text-xs py-1.5"
                      onClick={() =>
                        void desktopApi.dataDirReset().then((next) => {
                          setDataDirInfo(next);
                          setCustomDataDir(next.dataDir);
                          notify('已恢复默认数据目录。');
                        })
                      }
                    >
                      恢复默认
                    </button>
                  </div>
                </section>

                <section className="card-raised p-4 space-y-3">
                  <h3 className="text-sm font-semibold text-[#0F172A]">备份、健康与隐私体检</h3>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      className="btn-primary text-xs py-1.5"
                      onClick={() =>
                        void invokeCore<Record<string, unknown>>('db.backup', { label: 'settings-backup' })
                          .then((res) => {
                            setBackupPath(String(res.path ?? ''));
                            notify('已完成一致性数据库备份。');
                          })
                          .catch((e) => notify(String(e), 'error'))
                      }
                    >
                      一键备份数据库
                    </button>
                    <button
                      type="button"
                      className="btn-secondary text-xs py-1.5"
                      disabled={!project}
                      onClick={() =>
                        project &&
                        void invokeCore<Record<string, unknown>>('project.export', { projectId: project.id })
                          .then((res) => {
                            setBackupPath(String(res.path ?? ''));
                            notify('已导出课题备份包。');
                          })
                          .catch((e) => notify(String(e), 'error'))
                      }
                    >
                      导出课题包
                    </button>
                    <button
                      type="button"
                      className="btn-secondary text-xs py-1.5"
                      onClick={() =>
                        void invokeCore<Record<string, unknown>>('db.health', {})
                          .then((res) => {
                            setHealthResult(res);
                            notify('数据库健康检查完成。');
                          })
                          .catch((e) => notify(String(e), 'error'))
                      }
                    >
                      健康检查
                    </button>
                    <button
                      type="button"
                      className="btn-secondary text-xs py-1.5"
                      disabled={!project}
                      onClick={() =>
                        project &&
                        void invokeCore<Record<string, unknown>>('privacy.audit', { projectId: project.id })
                          .then((res) => {
                            setPrivacyResult(res);
                            notify('隐私审计完成。');
                          })
                          .catch((e) => notify(String(e), 'error'))
                      }
                    >
                      隐私审计
                    </button>
                    <button
                      type="button"
                      className="btn-secondary text-xs py-1.5"
                      onClick={() =>
                        void invokeCore<Record<string, unknown>>('app.checkUpdate', {})
                          .then((res) => {
                            setUpdateResult(res);
                            notify('已检查更新清单。');
                          })
                          .catch((e) => notify(String(e), 'error'))
                      }
                    >
                      检查更新
                    </button>
                  </div>

                  {backupPath && (
                    <div className="p-2.5 rounded-lg bg-[#ECFDF5] border border-[#A7F3D0] flex items-center justify-between gap-2">
                      <span className="font-mono-code text-[11px] text-[#065F46] truncate">{backupPath}</span>
                      <button
                        type="button"
                        className="btn-secondary text-[11px] py-0.5 px-2 shrink-0"
                        onClick={() => void desktopApi.revealFile(backupPath).catch((e) => notify(String(e), 'error'))}
                      >
                        定位文件
                      </button>
                    </div>
                  )}

                  <div className="grid grid-cols-1 md:grid-cols-3 gap-2.5">
                    {healthResult && (
                      <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1">
                        <div className="font-semibold text-[#0F172A]">数据库状态</div>
                        <div className="text-[#059669] font-medium">
                          {healthResult.ok === false ? '发现异常' : '正常 · 完整性校验通过'}
                        </div>
                        {healthResult.integrity !== undefined && (
                          <div className="text-[11px] text-[#64748B]">完整性：{String(healthResult.integrity)}</div>
                        )}
                      </div>
                    )}
                    {privacyResult && (
                      <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1">
                        <div className="font-semibold text-[#0F172A]">隐私审计</div>
                        <div className="text-[#0F766E] font-medium">
                          {String(privacyResult.status ?? '已核查')}
                        </div>
                        <div className="text-[11px] text-[#64748B]">
                          发现敏感项：{String((Array.isArray(privacyResult.findings) ? privacyResult.findings.length : privacyResult.count) ?? 0)}
                        </div>
                      </div>
                    )}
                    {updateResult && (
                      <div className="p-3 rounded-lg bg-[#F8FAFC] border border-[#E2E8F0] space-y-1">
                        <div className="font-semibold text-[#0F172A]">版本更新</div>
                        <div className="text-[#0F172A]">
                          {updateResult.hasUpdate ? `有新版本：${String(updateResult.latestVersion ?? '')}` : '当前已是最新版本'}
                        </div>
                      </div>
                    )}
                  </div>
                </section>

                <section className="card-raised p-4 flex items-center justify-between gap-4">
                  <div>
                    <div className="text-sm font-semibold text-[#0F172A]">开发者调试模式</div>
                    <div className="text-[11.5px] text-[#64748B] mt-0.5">
                      开启后将在校园网显示回环 PoC 夹具开关，在综合站显示原始 JSON 检查器，在模型页显示 SSE 测试台。
                    </div>
                  </div>
                  <label className="inline-flex items-center gap-2 cursor-pointer shrink-0">
                    <input
                      type="checkbox"
                      checked={devMode}
                      onChange={(e) => onDevModeChange(e.target.checked)}
                    />
                    <span className="font-semibold text-[#334155]">{devMode ? '已开启' : '关闭'}</span>
                  </label>
                </section>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
