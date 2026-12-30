import { useEffect, useState } from 'react';
import { useShortcuts } from '../lib/shortcuts';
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

type TabId = 'models' | 'jobs' | 'lan' | 'storage' | 'ecosystem';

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
  createdAt?: string;
}

export function ToolsStation({ project }: { project: ProjectSummary | null }) {
  const [tab, setTab] = useState<TabId>('models');
  const [status, setStatus] = useState('');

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

  const [chatPrompt, setChatPrompt] = useState('用一句话说明 SciArk 为什么把 Rust 核心作为唯一 SQLite 写入者。');
  const [chatOutput, setChatOutput] = useState('');
  const [chatBusy, setChatBusy] = useState(false);
  const [aiUsage, setAiUsage] = useState<Record<string, unknown> | null>(null);
  const [budgetLimit, setBudgetLimit] = useState('0');

  // Compute jobs
  const [runtimesResp, setRuntimesResp] = useState<JobRuntimesResponse | null>(null);
  const [manualPy, setManualPy] = useState('');
  const [manualR, setManualR] = useState('');
  const [jobs, setJobs] = useState<ComputeJobRow[]>([]);
  const [selectedJob, setSelectedJob] = useState<ComputeJobRow | null>(null);
  const [jobKind, setJobKind] = useState<'python' | 'r' | 'shell'>('python');
  const [jobTitle, setJobTitle] = useState('');
  const [jobScript, setJobScript] = useState('scripts/analysis.py');
  const [jobArgs, setJobArgs] = useState('');
  const [jobTimeout, setJobTimeout] = useState('300');

  // LAN collaboration
  const [lanStatus, setLanStatus] = useState<LanHostStatus | null>(null);
  const [lanDeviceName, setLanDeviceName] = useState('');
  const [lanEmail, setLanEmail] = useState('');
  const [inviteTtl, setInviteTtl] = useState('10');
  const [inviteCodeOut, setInviteCodeOut] = useState('');
  const [pairHost, setPairHost] = useState('127.0.0.1');
  const [pairPort, setPairPort] = useState('47900');
  const [pairCode, setPairCode] = useState('');
  const [lanGrants, setLanGrants] = useState<Array<Record<string, unknown>>>([]);
  const [lanAudit, setLanAudit] = useState<Array<Record<string, unknown>>>([]);
  const [lanSummary, setLanSummary] = useState<LanSummaryResponse | null>(null);

  // Storage & Updates
  const [dataDirInfo, setDataDirInfo] = useState<DataDirStatus | null>(null);
  const [customDataDir, setCustomDataDir] = useState('');
  const [updateSettings, setUpdateSettings] = useState<Record<string, unknown> | null>(null);
  const [updateResult, setUpdateResult] = useState<Record<string, unknown> | null>(null);

  // Ecosystem
  const [memories, setMemories] = useState<Array<Record<string, unknown>>>([]);
  const [memTitle, setMemTitle] = useState('');
  const [memContent, setMemContent] = useState('');
  const [skills, setSkills] = useState<Array<Record<string, unknown>>>([]);
  const [workflows, setWorkflows] = useState<Array<Record<string, unknown>>>([]);
  const [mcpClients, setMcpClients] = useState<Array<Record<string, unknown>>>([]);
  const [mcpName, setMcpName] = useState('');
  const [mcpEndpoint, setMcpEndpoint] = useState('http://127.0.0.1:8787/mcp');

  const selectedProfile = profiles.find((p) => p.id === selectedProfileId) ?? profiles[0] ?? null;

  useShortcuts([
    { key: '1', alt: true, handler: () => setTab('models') },
    { key: '2', alt: true, handler: () => setTab('jobs') },
    { key: '3', alt: true, handler: () => setTab('lan') },
    { key: '4', alt: true, handler: () => setTab('storage') },
    { key: '5', alt: true, handler: () => setTab('ecosystem') },
    {
      key: 'Enter',
      ctrl: true,
      handler: () => {
        if (tab === 'models' && selectedProfile && !chatBusy) void runStreamTest();
      },
    },
  ]);

  useEffect(() => {
    void loadAll();
  }, [project?.id]);

  useEffect(() => {
    const onRefresh = () => {
      void loadAll();
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [project?.id]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    let disposed = false;
    let unlistenJob: (() => void) | undefined;

    void desktopApi.onJobUpdated(() => {
      if (!disposed && project?.id) {
        void loadJobs(project.id);
      }
    }).then((fn) => {
      unlistenJob = fn;
    });

    return () => {
      disposed = true;
      unlistenJob?.();
    };
  }, [project?.id]);

  async function loadAll() {
    if (!isTauriRuntime()) {
      setStatus('浏览器预览模式：桌面运行时能力（DPAPI / 流式模型 / 计算任务 / 更新下载）需在 Tauri 宿主中运行。');
      return;
    }
    try {
      const [pRes, ddRes, rtRes, mRes, sRes, wRes, mcpRes, updRes, budgetRes, usageRes] = await Promise.all([
        invokeCore<{ profiles?: ModelProfileRecord[] }>('models.profiles.get').catch(() => ({ profiles: [] })),
        desktopApi.dataDirStatus().catch(() => null),
        desktopApi.jobsDetectRuntimes().catch(() => null),
        project
          ? invokeCore<{ entries?: Array<Record<string, unknown>> }>('memory.list', { projectId: project.id }).catch(() => ({ entries: [] }))
          : Promise.resolve({ entries: [] }),
        invokeCore<{ skills?: Array<Record<string, unknown>> }>('skills.list').catch(() => ({ skills: [] })),
        invokeCore<{ templates?: Array<Record<string, unknown>> }>('workflow.templates').catch(() => ({ templates: [] })),
        invokeCore<{ clients?: Array<Record<string, unknown>> }>('mcp.client.list').catch(() => ({ clients: [] })),
        invokeCore<{ settings?: Record<string, unknown> }>('app.updateSettings').catch(() => ({ settings: undefined })),
        invokeCore<{ dailyTokenLimit?: number }>('ai.budget.get').catch(() => ({ dailyTokenLimit: 0 })),
        invokeCore<Record<string, unknown>>('ai.usage.summary', project ? { projectId: project.id } : {}).catch(() => null),
      ]);
      setBudgetLimit(String(budgetRes.dailyTokenLimit ?? 0));
      setAiUsage(usageRes);

      const list = pRes.profiles ?? [];
      setProfiles(list);
      if (!selectedProfileId && list[0]?.id) {
        setSelectedProfileId(list[0].id);
      }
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
      setManualPy(rtRes?.settings.pythonPath ?? '');
      setManualR(rtRes?.settings.rPath ?? '');
      setMemories(mRes.entries ?? []);
      setSkills(sRes.skills ?? []);
      setWorkflows(wRes.templates ?? []);
      setMcpClients(mcpRes.clients ?? []);
      setUpdateSettings(updRes.settings ?? null);

      if (project?.id) {
        await loadJobs(project.id);
      }
      await loadLan();
      setStatus('已同步 Rust 桌面运行时状态（DPAPI 密钥库、模型网关、计算任务与存储偏好）。');
    } catch (e) {
      setStatus(`加载工具配置失败：${String(e)}`);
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
      // keep existing rows
    }
  }

  async function saveProfile() {
    if (!newLabel.trim()) {
      setStatus('请填写配置名称（label）。');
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
      setStatus('已保存非密钥模型配置到 Rust 核心 settings.json。');
      await loadAll();
    } catch (e) {
      setStatus(`保存模型配置失败：${String(e)}`);
    }
  }

  async function deleteProfile(id: string) {
    try {
      await invokeCore('models.profiles.delete', { id });
      if (selectedProfileId === id) setSelectedProfileId('');
      setStatus('已删除模型配置。');
      await loadAll();
    } catch (e) {
      setStatus(`删除失败：${String(e)}`);
    }
  }

  async function saveKey() {
    if (!selectedProfile || !apiKeyInput.trim()) return;
    try {
      await desktopApi.modelKeySave(selectedProfile.id, selectedProfile.baseUrl, apiKeyInput.trim());
      setApiKeyInput('');
      setStatus('API 密钥已通过 OS DPAPI（CurrentUser · profileId + origin）加密写入本机，不会进入 SQLite 或日志。');
      await loadAll();
    } catch (e) {
      setStatus(`保存密钥失败：${String(e)}`);
    }
  }

  async function clearKey() {
    if (!selectedProfile) return;
    try {
      await desktopApi.modelKeyClear(selectedProfile.id, selectedProfile.baseUrl);
      setStatus('已清除该配置的 DPAPI 密钥。');
      await loadAll();
    } catch (e) {
      setStatus(`清除密钥失败：${String(e)}`);
    }
  }

  async function fetchRemoteModels() {
    if (!selectedProfile) return;
    try {
      const res = await desktopApi.modelListRemote(selectedProfile);
      if (res.success) {
        setRemoteModels(res.models);
        setStatus(`远端模型列表探测成功（${res.models.length} 个模型，${res.elapsedMilliseconds} ms）。`);
      } else {
        setStatus(`远端模型列表失败：${res.error ?? '未知错误'}`);
      }
    } catch (e) {
      setStatus(`探测失败：${String(e)}`);
    }
  }

  async function detectCli() {
    try {
      const res = await desktopApi.localCliDetectAll();
      setCliStatuses(res);
      setStatus('已完成本机 Claude Code / Codex CLI 探测。');
    } catch (e) {
      setStatus(`CLI 探测失败：${String(e)}`);
    }
  }

  async function runStreamTest() {
    if (!selectedProfile || !chatPrompt.trim()) return;
    const reqId = `stream-${Date.now()}`;
    setChatBusy(true);
    setChatOutput('');
    const unlisten = await desktopApi.onModelDelta((payload) => {
      if (payload.requestId === reqId) {
        setChatOutput((prev) => prev + payload.delta);
      }
    });
    try {
      const res = await desktopApi.modelChatStream(reqId, selectedProfile, [
        { role: 'user', content: chatPrompt.trim() },
      ]);
      if (res.success) {
        setChatOutput(res.content);
        setStatus(`流式调用完成（${res.model} · ${res.elapsedMilliseconds} ms${res.usage ? ` · ${res.usage.totalTokens} tokens` : ''}）。`);
      } else {
        setStatus(`流式调用失败：${res.error ?? '未知错误'}`);
      }
    } catch (e) {
      setStatus(`流式调用异常：${String(e)}`);
    } finally {
      unlisten();
      setChatBusy(false);
    }
  }

  async function saveRuntimes() {
    try {
      const res = await desktopApi.jobsSaveRuntimes(manualPy.trim() || null, manualR.trim() || null);
      setRuntimesResp(res);
      setStatus('已保存手动解释器路径并重新探测。');
    } catch (e) {
      setStatus(`保存运行时失败：${String(e)}`);
    }
  }

  async function startJob() {
    if (!project || !jobTitle.trim() || !jobScript.trim()) return;
    try {
      const args = jobArgs.trim() ? jobArgs.trim().split(/\s+/) : [];
      const timeoutSeconds = Math.max(1, Math.min(86400, Number(jobTimeout) || 300));
      await desktopApi.jobsStart({
        projectId: project.id,
        kind: jobKind,
        title: jobTitle.trim(),
        scriptPath: jobScript.trim(),
        args,
        timeoutSeconds,
      });
      setJobTitle('');
      setStatus('已登记并启动计算任务（按项目串行执行，4 Hz 流式回传日志）。');
      await loadJobs(project.id);
    } catch (e) {
      setStatus(`启动任务失败：${String(e)}`);
    }
  }

  async function cancelJob(id: string) {
    try {
      const ok = await desktopApi.jobsCancel(id);
      setStatus(ok ? '已发送取消信号。' : '任务已结束或不在当前运行队列中。');
      if (project?.id) await loadJobs(project.id);
    } catch (e) {
      setStatus(`取消失败：${String(e)}`);
    }
  }

  async function saveDataDir() {
    if (!customDataDir.trim()) return;
    try {
      const next = await desktopApi.dataDirSet(customDataDir.trim());
      setDataDirInfo(next);
      setStatus('已验证可写并保存 dataDir 偏好（重启应用后切换 SQLite 库路径）。');
    } catch (e) {
      setStatus(`设置数据目录失败：${String(e)}`);
    }
  }

  async function resetDataDir() {
    try {
      const next = await desktopApi.dataDirReset();
      setDataDirInfo(next);
      setCustomDataDir(next.dataDir);
      setStatus('已清除自定义数据目录偏好，恢复默认路径。');
    } catch (e) {
      setStatus(`恢复默认目录失败：${String(e)}`);
    }
  }

  async function loadLan() {
    if (!isTauriRuntime()) return;
    try {
      const [idRes, hostSt, gRes, aRes] = await Promise.all([
        invokeCore<{ device?: { name?: string }; account?: { email?: string } | null }>('lan.identity').catch(() => ({})),
        lanApi.hostStatus().catch(() => null),
        invokeCore<{ grants?: Array<Record<string, unknown>> }>('lan.grants').catch(() => ({ grants: [] })),
        invokeCore<{ events?: Array<Record<string, unknown>> }>('lan.audit', { limit: 30 }).catch(() => ({ events: [] })),
      ]);
      const idData = idRes as { device?: { name?: string }; account?: { email?: string } | null };
      setLanDeviceName(idData.device?.name ?? '');
      setLanEmail(idData.account?.email ?? '');
      setLanStatus(hostSt);
      setLanGrants(gRes.grants ?? []);
      setLanAudit(aRes.events ?? []);
    } catch {
      // keep existing state
    }
  }

  async function saveLanIdentity() {
    try {
      await invokeCore('lan.saveIdentity', { name: lanDeviceName.trim() || 'SciArk' });
      if (lanEmail.trim()) {
        await invokeCore('lan.saveAccount', { email: lanEmail.trim(), displayName: lanDeviceName.trim() });
      }
      setStatus('已保存本机局域网设备身份。');
      await loadLan();
    } catch (e) {
      setStatus(`保存身份失败：${String(e)}`);
    }
  }

  async function toggleLanHost() {
    try {
      const next = lanStatus?.running ? await lanApi.hostStop() : await lanApi.hostStart();
      setLanStatus(next);
      if (next.running && next.port) {
        setPairPort(String(next.port));
      }
      setStatus(next.running ? `局域网协作主机已启动（端口 ${next.port ?? ''}）。` : '局域网协作主机已停止。');
    } catch (e) {
      setStatus(`切换局域网主机失败：${String(e)}`);
    }
  }

  async function createLanInvite() {
    if (!project) return;
    try {
      const res = await lanApi.createInvite(project.id, 'participant', Number(inviteTtl) || 10);
      setInviteCodeOut(res.formattedCode ?? res.invite?.code ?? '');
      setStatus('已生成一次性 8 位配对码（核心仅存 SHA-256 哈希）。');
      await loadLan();
    } catch (e) {
      setStatus(`生成配对码失败：${String(e)}`);
    }
  }

  async function pairLanGuest() {
    try {
      await lanApi.guestPair(pairHost.trim(), Number(pairPort) || 47900, pairCode.trim());
      setPairCode('');
      setStatus('配对成功，密钥已通过 OS DPAPI 加密保存并导入授权。');
      await loadLan();
    } catch (e) {
      setStatus(`配对失败：${String(e)}`);
    }
  }

  async function readLanSummary(grantId: string, projectId: string) {
    try {
      const res = await lanApi.guestSummary(pairHost.trim(), Number(pairPort) || 47900, grantId, projectId);
      setLanSummary(res);
      setStatus(`已通过 HMAC-SHA256 签名读取项目「${res.project.title}」的只读摘要。`);
    } catch (e) {
      setStatus(`读取摘要失败：${String(e)}`);
    }
  }

  async function revokeLanGrant(projectId: string, grantId: string) {
    try {
      await lanApi.revokeGrant(projectId, grantId);
      setStatus('已撤销授权并清除本机 DPAPI 配对密钥。');
      await loadLan();
    } catch (e) {
      setStatus(`撤销失败：${String(e)}`);
    }
  }

  async function saveAiBudget() {
    try {
      const limit = Math.max(0, Math.floor(Number(budgetLimit) || 0));
      await invokeCore('ai.budget.set', { dailyTokenLimit: limit });
      setStatus(limit === 0 ? '已清除每日 Token 上限（不限）。' : `已设置每日 Token 预算上限为 ${limit}。`);
    } catch (e) {
      setStatus(`保存预算失败：${String(e)}`);
    }
  }

  async function exportProjectBundle() {
    if (!project) return;
    try {
      const res = await invokeCore<Record<string, unknown>>('project.export', { projectId: project.id });
      setUpdateResult(res);
      setStatus(`已导出课题备份包：${String(res.path ?? '')}`);
    } catch (e) {
      setStatus(`导出课题备份包失败：${String(e)}`);
    }
  }

  async function checkUpdates() {
    try {
      const res = await invokeCore<Record<string, unknown>>('app.checkUpdate', {});
      setUpdateResult(res);
      setStatus('已完成发布清单检查（纯 Rust 核心校验）。');
    } catch (e) {
      setStatus(`检查更新失败：${String(e)}`);
    }
  }

  async function refreshMemories() {
    if (!project) return;
    try {
      const res = await invokeCore<{ changed?: number; entries?: Array<Record<string, unknown>> }>(
        'memory.refresh',
        { projectId: project.id },
      );
      setMemories(res.entries ?? []);
      setStatus(`已刷新 L1 课题镜像（更新 ${res.changed ?? 0} 条，共 ${res.entries?.length ?? 0} 条）。`);
    } catch (e) {
      setStatus(`刷新 L1 镜像失败：${String(e)}`);
    }
  }

  async function addMemory() {
    if (!project || !memTitle.trim() || !memContent.trim()) return;
    try {
      await invokeCore('memory.update', {
        projectId: project.id,
        layer: 'L2',
        surface: 'notes',
        title: memTitle.trim(),
        content: memContent.trim(),
      });
      setMemTitle('');
      setMemContent('');
      const res = await invokeCore<{ entries?: Array<Record<string, unknown>> }>('memory.list', {
        projectId: project.id,
      });
      setMemories(res.entries ?? []);
      setStatus('已新增 L2 课题记忆。');
    } catch (e) {
      setStatus(`新增记忆失败：${String(e)}`);
    }
  }

  async function deleteMemory(id: string) {
    if (!project) return;
    try {
      await invokeCore('memory.delete', { projectId: project.id, id });
      const res = await invokeCore<{ entries?: Array<Record<string, unknown>> }>('memory.list', {
        projectId: project.id,
      });
      setMemories(res.entries ?? []);
      setStatus('已删除课题记忆。');
    } catch (e) {
      setStatus(`删除记忆失败：${String(e)}`);
    }
  }

  async function approveMcpClient() {
    if (!mcpName.trim() || !mcpEndpoint.trim()) return;
    try {
      await invokeCore('mcp.client.approve', {
        name: mcpName.trim(),
        endpoint: mcpEndpoint.trim(),
      });
      setMcpName('');
      const res = await invokeCore<{ clients?: Array<Record<string, unknown>> }>('mcp.client.list');
      setMcpClients(res.clients ?? []);
      setStatus('已审批本地 MCP 客户端。');
    } catch (e) {
      setStatus(`审批 MCP 客户端失败：${String(e)}`);
    }
  }

  async function revokeMcpClient(id: string) {
    try {
      await invokeCore('mcp.client.revoke', { id });
      const res = await invokeCore<{ clients?: Array<Record<string, unknown>> }>('mcp.client.list');
      setMcpClients(res.clients ?? []);
      setStatus('已撤销 MCP 客户端授权。');
    } catch (e) {
      setStatus(`撤销 MCP 客户端失败：${String(e)}`);
    }
  }

  return (
    <div className="p-6 space-y-5 max-w-6xl mx-auto">
      <div className="flex items-start justify-between gap-4">
        <div>
          <div className="text-[11px] font-semibold tracking-wider text-[#6366F1]">
            工具 · Rust 桌面运行时（DPAPI · 模型网关 · 计算任务 · 存储更新）
          </div>
          <h1 className="text-2xl font-bold text-[#0F172A] mt-1">系统能力与隐私边界</h1>
        </div>
        <button type="button" className="btn-secondary text-xs" onClick={loadAll}>
          刷新
        </button>
      </div>

      {status && <div className="px-3 py-2 rounded-lg bg-[#E0E7FF] text-[#4338CA] text-xs">{status}</div>}

      <div className="flex flex-wrap gap-2 border-b border-[#E2E8F0] pb-2">
        {[
          { id: 'models' as const, label: '模型与 DPAPI 密钥', key: 'Alt+1' },
          { id: 'jobs' as const, label: `计算任务 (${jobs.length})`, key: 'Alt+2' },
          { id: 'lan' as const, label: `局域网协作 (${lanGrants.length})`, key: 'Alt+3' },
          { id: 'storage' as const, label: '存储与更新', key: 'Alt+4' },
          { id: 'ecosystem' as const, label: '技能、记忆与 MCP', key: 'Alt+5' },
        ].map((t) => (
          <button
            key={t.id}
            type="button"
            title={`${t.label} (${t.key})`}
            onClick={() => setTab(t.id)}
            className={`px-3 py-1.5 rounded-lg text-xs font-semibold cursor-pointer ${
              tab === t.id ? 'bg-[#0D9488] text-white' : 'bg-[#F1F5F9] text-[#334155]'
            }`}
          >
            {t.label} <span className="font-mono-code text-[10px] opacity-75 ml-1">{t.key}</span>
          </button>
        ))}
      </div>

      {tab === 'models' && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <section className="card-raised p-4 space-y-3">
              <h2 className="text-sm font-semibold text-[#0F172A]">已保存模型配置（零密钥 · SQLite/settings.json）</h2>
              {profiles.length === 0 ? (
                <div className="text-xs text-[#64748B]">尚未保存模型配置；请在右侧新增。</div>
              ) : (
                <ul className="divide-y divide-[#E2E8F0] text-xs">
                  {profiles.map((p) => {
                    const active = selectedProfile?.id === p.id;
                    const hasKey = keyMap[p.id];
                    return (
                      <li
                        key={p.id}
                        className={`py-2 px-2 rounded flex items-center justify-between gap-2 cursor-pointer ${
                          active ? 'bg-[#F0FDFA] border border-[#0D9488]/40' : ''
                        }`}
                        onClick={() => setSelectedProfileId(p.id)}
                      >
                        <div className="min-w-0">
                          <div className="font-medium text-[#0F172A] truncate">{p.label || p.id}</div>
                          <div className="font-mono-code text-[11px] text-[#64748B] truncate">
                            {p.transport} · {p.model}
                            {p.transport !== 'local-cli' && (
                              <span className={hasKey ? ' text-[#059669]' : ' text-[#D97706]'}>
                                {' · '}
                                {hasKey ? '已存密钥' : '未存密钥'}
                              </span>
                            )}
                          </div>
                        </div>
                        <button
                          type="button"
                          className="btn-secondary text-[11px] py-0.5 px-2 text-[#DC2626] shrink-0"
                          onClick={(e) => {
                            e.stopPropagation();
                            void deleteProfile(p.id);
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
              <h2 className="text-sm font-semibold text-[#0F172A]">新增模型配置</h2>
              <input
                className="input-field text-xs"
                value={newLabel}
                onChange={(e) => setNewLabel(e.target.value)}
                placeholder="名称，例如 DeepSeek Chat"
              />
              <div className="grid grid-cols-2 gap-2">
                <select
                  className="input-field text-xs"
                  value={newTransport}
                  onChange={(e) => {
                    const next = e.target.value as 'byok' | 'openai' | 'local-cli';
                    setNewTransport(next);
                    if (next === 'local-cli') setNewKind('chat');
                  }}
                >
                  <option value="byok">BYOK (HTTPS/回环)</option>
                  <option value="openai">OpenAI 兼容</option>
                  <option value="local-cli">Local CLI (免密钥)</option>
                </select>
                <select
                  className="input-field text-xs"
                  value={newKind}
                  disabled={newTransport === 'local-cli'}
                  onChange={(e) => setNewKind(e.target.value as 'chat' | 'embedding')}
                >
                  <option value="chat">chat</option>
                  <option value="embedding">embedding</option>
                </select>
              </div>
              {newTransport === 'local-cli' ? (
                <select
                  className="input-field text-xs"
                  value={newCliAgent}
                  onChange={(e) => setNewCliAgent(e.target.value)}
                >
                  <option value="claude">Claude Code (claude)</option>
                  <option value="codex">Codex CLI (codex)</option>
                </select>
              ) : (
                <>
                  <input
                    className="input-field text-xs font-mono-code"
                    value={newBaseUrl}
                    onChange={(e) => setNewBaseUrl(e.target.value)}
                    placeholder="https://api.deepseek.com/v1"
                  />
                  <input
                    className="input-field text-xs font-mono-code"
                    value={newModel}
                    onChange={(e) => setNewModel(e.target.value)}
                    placeholder="deepseek-chat"
                  />
                </>
              )}
              <div className="flex justify-end">
                <button type="button" className="btn-primary text-xs" onClick={saveProfile}>
                  保存配置
                </button>
              </div>
            </section>
          </div>

          {selectedProfile && selectedProfile.transport !== 'local-cli' && (
            <section className="card-raised p-4 space-y-2.5">
              <div className="text-sm font-semibold text-[#0F172A]">
                OS DPAPI 密钥库 · {selectedProfile.label || selectedProfile.id}
              </div>
              <div className="text-[11px] text-[#64748B] font-mono-code">
                绑定来源：{selectedProfile.baseUrl}（与 WinUI 3 DPAPI 文件格式 100% 字节兼容）
              </div>
              <div className="flex flex-wrap gap-2">
                <input
                  type="password"
                  className="input-field text-xs max-w-sm"
                  value={apiKeyInput}
                  onChange={(e) => setApiKeyInput(e.target.value)}
                  placeholder="输入 API Key（只写不显）"
                />
                <button type="button" className="btn-primary text-xs" onClick={saveKey}>
                  加密保存
                </button>
                <button type="button" className="btn-secondary text-xs text-[#DC2626]" onClick={clearKey}>
                  清除密钥
                </button>
                <button type="button" className="btn-secondary text-xs" onClick={fetchRemoteModels}>
                  拉取 /models
                </button>
              </div>
              {remoteModels.length > 0 && (
                <div className="text-[11px] font-mono-code text-[#334155] bg-[#F8FAFC] p-2 rounded border border-[#E2E8F0] max-h-24 overflow-y-auto">
                  {remoteModels.slice(0, 30).join(', ')}
                </div>
              )}
            </section>
          )}

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <section className="card-raised p-4 space-y-2.5">
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-semibold text-[#0F172A]">本地 Agent CLI 探测</h2>
                <button type="button" className="btn-secondary text-xs py-1" onClick={detectCli}>
                  重新探测
                </button>
              </div>
              {cliStatuses.length === 0 ? (
                <div className="text-xs text-[#64748B]">点击「重新探测」检查本机已安装的 claude / codex。</div>
              ) : (
                <ul className="space-y-2 text-xs">
                  {cliStatuses.map((c) => (
                    <li key={c.agent} className="p-2.5 rounded border border-[#E2E8F0] bg-[#F8FAFC]">
                      <div className="flex justify-between font-medium text-[#0F172A]">
                        <span>{c.displayName} {c.version ? `(${c.version})` : ''}</span>
                        <span className={c.ready ? 'text-[#059669]' : 'text-[#D97706]'}>
                          {c.ready ? '就绪' : c.installed ? '未登录' : '未安装'}
                        </span>
                      </div>
                      <div className="text-[#64748B] mt-0.5">{c.detail}</div>
                    </li>
                  ))}
                </ul>
              )}
            </section>

            <section className="card-raised p-4 space-y-2.5">
              <h2 className="text-sm font-semibold text-[#0F172A]">流式网关测试台（SSE）</h2>
              <textarea
                className="input-field text-xs min-h-[60px]"
                value={chatPrompt}
                onChange={(e) => setChatPrompt(e.target.value)}
              />
              <button
                type="button"
                className="btn-primary text-xs"
                title="发送流式测试 (Ctrl+Enter)"
                disabled={!selectedProfile || chatBusy}
                onClick={runStreamTest}
              >
                {chatBusy ? '流式响应中…' : '发送流式测试'}
              </button>
              {chatOutput && (
                <pre className="p-2.5 rounded bg-[#0F172A] text-[#E2E8F0] text-xs whitespace-pre-wrap max-h-40 overflow-y-auto">
                  {chatOutput}
                </pre>
              )}
            </section>
          </div>

          <section className="card-raised p-4 space-y-2.5 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-semibold text-[#0F172A]">AI 每日 Token 预算与用量审计</h2>
              <span className="font-mono-code text-[#64748B]">
                今日调用 {String(aiUsage?.todayCalls ?? aiUsage?.calls ?? 0)} 次 · 累计 Tokens {String(aiUsage?.totalTokens ?? 0)}
              </span>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <input
                className="input-field max-w-[180px] text-xs font-mono-code"
                value={budgetLimit}
                onChange={(e) => setBudgetLimit(e.target.value)}
                placeholder="0 表示不限制"
              />
              <button type="button" className="btn-secondary text-xs" onClick={() => void saveAiBudget()}>
                保存预算上限
              </button>
              <span className="text-[#64748B]">（0 = 不限；仅统计本机经确认的模型调用）</span>
            </div>
          </section>
        </div>
      )}

      {tab === 'jobs' && (
        <div className="space-y-4">
          <section className="card-raised p-4 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">Python / R 运行时探测与手动覆盖</h2>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-xs">
              {(runtimesResp?.runtimes ?? []).map((rt) => (
                <div key={rt.kind} className="p-2.5 rounded border border-[#E2E8F0] bg-[#F8FAFC]">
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
              <input
                className="input-field text-xs font-mono-code"
                value={manualPy}
                onChange={(e) => setManualPy(e.target.value)}
                placeholder="手动指定 python.exe 路径（可选）"
              />
              <input
                className="input-field text-xs font-mono-code"
                value={manualR}
                onChange={(e) => setManualR(e.target.value)}
                placeholder="手动指定 Rscript.exe 路径（可选）"
              />
            </div>
            <div className="flex justify-end">
              <button type="button" className="btn-secondary text-xs" onClick={saveRuntimes}>
                保存并重测
              </button>
            </div>
          </section>

          <section className="card-raised p-4 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">启动课题计算任务（路径受限于课题目录内）</h2>
            {project?.workspaceDir && (
              <div className="text-[11px] font-mono-code text-[#64748B] bg-[#F8FAFC] border border-[#E2E8F0] rounded px-2.5 py-1.5 break-all">
                工作目录：{project.workspaceDir}
              </div>
            )}
            <div className="grid grid-cols-1 md:grid-cols-4 gap-2">
              <select
                className="input-field text-xs"
                value={jobKind}
                onChange={(e) => setJobKind(e.target.value as 'python' | 'r' | 'shell')}
              >
                <option value="python">python</option>
                <option value="r">r</option>
                <option value="shell">shell</option>
              </select>
              <input
                className="input-field text-xs md:col-span-2"
                value={jobTitle}
                onChange={(e) => setJobTitle(e.target.value)}
                placeholder="任务标题"
              />
              <input
                className="input-field text-xs"
                value={jobTimeout}
                onChange={(e) => setJobTimeout(e.target.value)}
                placeholder="超时秒数"
              />
            </div>
            <div className="grid grid-cols-1 md:grid-cols-2 gap-2">
              <input
                className="input-field text-xs font-mono-code"
                value={jobScript}
                onChange={(e) => setJobScript(e.target.value)}
                placeholder="项目内相对脚本路径，如 scripts/analysis.py"
              />
              <input
                className="input-field text-xs font-mono-code"
                value={jobArgs}
                onChange={(e) => setJobArgs(e.target.value)}
                placeholder="参数（空格分隔）"
              />
            </div>
            <div className="flex justify-end">
              <button
                type="button"
                className="btn-primary text-xs"
                disabled={!project || !jobTitle.trim()}
                onClick={startJob}
              >
                运行任务
              </button>
            </div>
          </section>

          <section className="card-raised p-4 space-y-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">任务账本</h2>
            {jobs.length === 0 ? (
              <div className="text-xs text-[#64748B]">暂无计算任务记录。</div>
            ) : (
              <ul className="divide-y divide-[#E2E8F0] text-xs">
                {jobs.map((j) => (
                  <li key={j.id} className="py-2 flex items-center justify-between gap-2">
                    <button
                      type="button"
                      className="text-left min-w-0 flex-1 cursor-pointer"
                      onClick={() => setSelectedJob(j)}
                    >
                      <div className="font-medium text-[#0F172A] truncate">
                        {j.title} <span className="font-mono-code text-[#64748B]">({j.kind})</span>
                      </div>
                      <div className="text-[#64748B] font-mono-code truncate">
                        {j.status} · {j.scriptPath} {j.message ? `· ${j.message}` : ''}
                      </div>
                    </button>
                    {(j.status === 'running' || j.status === 'queued') && (
                      <button
                        type="button"
                        className="btn-secondary text-[11px] py-0.5 px-2 text-[#DC2626]"
                        onClick={() => cancelJob(j.id)}
                      >
                        取消
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            )}
            {selectedJob && (
              <div className="mt-3 p-3 rounded bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code space-y-2">
                <div>{selectedJob.title} · {selectedJob.status} · exit={String(selectedJob.exitCode ?? '-')}</div>
                <pre className="whitespace-pre-wrap max-h-48 overflow-y-auto">{selectedJob.logTail || '（无日志输出）'}</pre>
                {(selectedJob.artifacts ?? []).length > 0 && (
                  <div className="text-[#94A3B8]">
                    产物：{(selectedJob.artifacts ?? []).map((a) => `${a.name} (${a.bytes} B)`).join(', ')}
                  </div>
                )}
              </div>
            )}
          </section>
        </div>
      )}

      {tab === 'lan' && (
        <div className="space-y-4 text-xs">
          <section className="card-raised p-4 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h2 className="text-sm font-semibold text-[#0F172A]">本机身份与局域网发现</h2>
                <div className="text-[#64748B] font-mono-code mt-0.5">
                  {lanStatus?.running
                    ? `Host 运行中 · TCP ${lanStatus.port} · UDP 发现${lanStatus.discoveryRunning ? '开启' : '未开启'}`
                    : 'Host 已停止'}
                </div>
              </div>
              <button type="button" className="btn-primary text-xs" onClick={toggleLanHost}>
                {lanStatus?.running ? '停止协作服务' : '启动协作服务'}
              </button>
            </div>
            <div className="grid grid-cols-1 md:grid-cols-3 gap-2">
              <input
                className="input-field text-xs"
                value={lanDeviceName}
                onChange={(e) => setLanDeviceName(e.target.value)}
                placeholder="设备名称"
              />
              <input
                className="input-field text-xs"
                value={lanEmail}
                onChange={(e) => setLanEmail(e.target.value)}
                placeholder="可选账号邮箱"
              />
              <button type="button" className="btn-secondary text-xs" onClick={saveLanIdentity}>
                保存设备身份
              </button>
            </div>
            {(lanStatus?.peers ?? []).length > 0 && (
              <div className="pt-2 border-t border-[#E2E8F0] space-y-1">
                <div className="font-semibold text-[#0F172A]">附近设备</div>
                {(lanStatus?.peers ?? []).map((peer) => (
                  <div key={peer.deviceId} className="flex justify-between font-mono-code text-[#334155]">
                    <span>{peer.name} ({peer.host}:{peer.pairPort})</span>
                    <button
                      type="button"
                      className="text-[#0F766E] cursor-pointer"
                      onClick={() => {
                        setPairHost(peer.host);
                        setPairPort(String(peer.pairPort));
                      }}
                    >
                      填入地址
                    </button>
                  </div>
                ))}
              </div>
            )}
          </section>

          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            <section className="card-raised p-4 space-y-2.5">
              <h2 className="text-sm font-semibold text-[#0F172A]">主机：生成一次性配对码</h2>
              <div className="flex gap-2">
                <select className="input-field text-xs max-w-[140px]" value={inviteTtl} onChange={(e) => setInviteTtl(e.target.value)}>
                  <option value="5">5 分钟</option>
                  <option value="10">10 分钟</option>
                  <option value="30">30 分钟</option>
                  <option value="60">60 分钟</option>
                </select>
                <button type="button" className="btn-primary text-xs" disabled={!project} onClick={createLanInvite}>
                  生成配对码
                </button>
              </div>
              {inviteCodeOut && (
                <div className="p-3 rounded bg-[#F0FDFA] border border-[#0D9488] text-center font-mono-code text-lg font-bold tracking-widest text-[#0F766E]">
                  {inviteCodeOut}
                </div>
              )}
            </section>

            <section className="card-raised p-4 space-y-2.5">
              <h2 className="text-sm font-semibold text-[#0F172A]">访客：配对主机（DPAPI 加密存钥）</h2>
              <div className="grid grid-cols-3 gap-2">
                <input className="input-field text-xs col-span-2 font-mono-code" value={pairHost} onChange={(e) => setPairHost(e.target.value)} placeholder="主机 IP" />
                <input className="input-field text-xs font-mono-code" value={pairPort} onChange={(e) => setPairPort(e.target.value)} placeholder="端口" />
              </div>
              <div className="flex gap-2">
                <input className="input-field text-xs font-mono-code" value={pairCode} onChange={(e) => setPairCode(e.target.value)} placeholder="8 位配对码（如 ABCD-2345）" />
                <button type="button" className="btn-primary text-xs shrink-0" onClick={pairLanGuest}>
                  配对
                </button>
              </div>
            </section>
          </div>

          <section className="card-raised p-4 space-y-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">已配对授权与只读摘要（HMAC-SHA256）</h2>
            <ul className="divide-y divide-[#E2E8F0]">
              {lanGrants.map((g) => {
                const gid = String(g.grantId ?? '');
                const pid = String(g.projectId ?? '');
                const revoked = Boolean(g.revokedAt);
                return (
                  <li key={gid} className="py-2 flex flex-wrap items-center justify-between gap-2">
                    <div className="font-mono-code">
                      <span className="font-semibold text-[#0F172A]">{String(g.projectTitle || pid)}</span> · {String(g.deviceName || g.deviceId)} · {String(g.role)}
                      {revoked && <span className="ml-2 text-[#DC2626]">已撤销</span>}
                    </div>
                    <div className="flex gap-1.5">
                      {!revoked && (
                        <>
                          <button type="button" className="btn-secondary text-[11px] py-0.5 px-2" onClick={() => readLanSummary(gid, pid)}>
                            签名读取摘要
                          </button>
                          <button type="button" className="btn-secondary text-[11px] py-0.5 px-2 text-[#DC2626]" onClick={() => revokeLanGrant(pid, gid)}>
                            撤销
                          </button>
                        </>
                      )}
                    </div>
                  </li>
                );
              })}
              {lanGrants.length === 0 && <li className="py-3 text-[#64748B]">暂无授权记录。</li>}
            </ul>
            {lanSummary && (
              <div className="p-3 rounded bg-[#F8FAFC] border border-[#E2E8F0] font-mono-code">
                {lanSummary.project.title} · 文献 {lanSummary.counts.papers} · 稿件 {lanSummary.counts.drafts} · 批注 {lanSummary.counts.annotations} · 任务 {lanSummary.counts.jobs}
              </div>
            )}
          </section>

          <section className="card-raised p-4 space-y-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">审计日志（{lanAudit.length}）</h2>
            <ul className="divide-y divide-[#E2E8F0] max-h-40 overflow-y-auto font-mono-code text-[11px]">
              {lanAudit.map((ev, i) => (
                <li key={String(ev.eventId ?? i)} className="py-1 flex justify-between gap-2">
                  <span className="min-w-0 truncate">{String(ev.event ?? '')} · {String(ev.detail ?? '')}</span>
                  <span className="text-[#64748B] whitespace-nowrap shrink-0">{String(ev.at ?? '')}</span>
                </li>
              ))}
              {lanAudit.length === 0 && <li className="py-2 text-[#64748B]">暂无审计事件。</li>}
            </ul>
          </section>
        </div>
      )}

      {tab === 'storage' && (
        <div className="space-y-4">
          <section className="card-raised p-4 space-y-3 text-xs">
            <h2 className="text-sm font-semibold text-[#0F172A]">数据目录偏好（native-data-dir.txt）</h2>
            <div className="space-y-1 font-mono-code text-[#334155] bg-[#F8FAFC] p-3 rounded border border-[#E2E8F0]">
              <div>dataDir: {dataDirInfo?.dataDir ?? '—'}</div>
              <div>dbPath: {dataDirInfo?.dbPath ?? '—'}</div>
              <div>savedPreference: {dataDirInfo?.savedPreference ?? '（默认）'}</div>
              <div>preferenceFile: {dataDirInfo?.preferenceFile ?? '—'}</div>
            </div>
            <div className="flex flex-wrap gap-2">
              <input
                className="input-field text-xs font-mono-code flex-1 min-w-[240px]"
                value={customDataDir}
                onChange={(e) => setCustomDataDir(e.target.value)}
                placeholder="输入可写的数据目录路径"
              />
              <button type="button" className="btn-primary text-xs" onClick={saveDataDir}>
                校验并保存
              </button>
              <button type="button" className="btn-secondary text-xs" onClick={resetDataDir}>
                恢复默认目录
              </button>
            </div>
          </section>

          <section className="card-raised p-4 space-y-3 text-xs">
            <div className="flex items-center justify-between">
              <h2 className="text-sm font-semibold text-[#0F172A]">更新校验与课题备份包（HTTPS + SHA-256）</h2>
              <div className="flex gap-2">
                <button type="button" className="btn-secondary text-xs" disabled={!project} onClick={() => void exportProjectBundle()}>
                  导出课题包
                </button>
                <button type="button" className="btn-secondary text-xs" onClick={checkUpdates}>
                  检查更新
                </button>
              </div>
            </div>
            <pre className="p-2.5 rounded bg-[#F8FAFC] border border-[#E2E8F0] font-mono-code text-[11px] overflow-x-auto max-h-48 whitespace-pre-wrap">
              {JSON.stringify({ settings: updateSettings, lastCheck: updateResult }, null, 2)}
            </pre>
          </section>
        </div>
      )}

      {tab === 'ecosystem' && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          <section className="card-raised p-4 space-y-3">
            <h2 className="text-sm font-semibold text-[#0F172A]">受控 MCP 客户端注册表（仅回环 / stdio）</h2>
            <div className="flex flex-wrap gap-2">
              <input
                className="input-field text-xs max-w-[140px]"
                value={mcpName}
                onChange={(e) => setMcpName(e.target.value)}
                placeholder="名称"
              />
              <input
                className="input-field text-xs font-mono-code flex-1 min-w-[180px]"
                value={mcpEndpoint}
                onChange={(e) => setMcpEndpoint(e.target.value)}
                placeholder="http://127.0.0.1:8787/mcp"
              />
              <button
                type="button"
                className="btn-primary text-xs py-1 shrink-0"
                disabled={!mcpName.trim() || !mcpEndpoint.trim()}
                onClick={() => void approveMcpClient()}
              >
                审批添加
              </button>
            </div>
            {mcpClients.length === 0 ? (
              <div className="text-xs text-[#64748B]">暂无已审批外部 MCP 客户端。</div>
            ) : (
              <ul className="divide-y divide-[#E2E8F0] text-xs">
                {mcpClients.map((c, idx) => {
                  const cid = String(c.id ?? idx);
                  const revoked = String(c.status ?? '') === 'revoked' || Boolean(c.revokedAt);
                  return (
                    <li key={cid} className="py-2 flex items-center justify-between gap-2">
                      <div className="min-w-0">
                        <div className="font-medium text-[#0F172A] truncate">
                          {String(c.name ?? c.id)}{' '}
                          <span className={`font-mono-code text-[10px] px-1.5 py-0.5 rounded ${revoked ? 'bg-[#FEE2E2] text-[#DC2626]' : 'bg-[#D1FAE5] text-[#059669]'}`}>
                            {revoked ? 'revoked' : 'approved'}
                          </span>
                        </div>
                        <div className="font-mono-code text-[#64748B] truncate">{String(c.endpoint ?? '')}</div>
                      </div>
                      {!revoked && typeof c.id === 'string' && (
                        <button
                          type="button"
                          className="btn-secondary text-[11px] py-0.5 px-2 text-[#DC2626] shrink-0"
                          onClick={() => void revokeMcpClient(c.id as string)}
                        >
                          撤销
                        </button>
                      )}
                    </li>
                  );
                })}
              </ul>
            )}
          </section>

          <section className="card-raised p-4 space-y-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">内置与用户 Markdown 技能（只读不执行脚本）</h2>
            <ul className="divide-y divide-[#E2E8F0] text-xs max-h-64 overflow-y-auto">
              {skills.map((s, idx) => (
                <li key={String(s.name ?? idx)} className="py-1.5">
                  <div className="font-medium text-[#0F172A]">{String(s.name ?? 'skill')}</div>
                  <div className="text-[#64748B]">{String(s.description ?? '')}</div>
                </li>
              ))}
              {skills.length === 0 && <li className="py-3 text-[#64748B]">暂无技能数据。</li>}
            </ul>
          </section>

          <section className="card-raised p-4 space-y-3 lg:col-span-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-semibold text-[#0F172A]">课题记忆（{memories.length}）</h2>
              <button
                type="button"
                className="btn-secondary text-xs py-1 whitespace-nowrap shrink-0"
                disabled={!project}
                onClick={() => void refreshMemories()}
              >
                刷新 L1 镜像
              </button>
            </div>
            <div className="flex flex-wrap gap-2">
              <input
                className="input-field text-xs max-w-xs"
                value={memTitle}
                onChange={(e) => setMemTitle(e.target.value)}
                placeholder="L2 记忆标题"
              />
              <input
                className="input-field text-xs flex-1 min-w-[220px]"
                value={memContent}
                onChange={(e) => setMemContent(e.target.value)}
                placeholder="记录本课题的关键约定或结论…"
              />
              <button
                type="button"
                className="btn-primary text-xs py-1 shrink-0"
                disabled={!project || !memTitle.trim() || !memContent.trim()}
                onClick={() => void addMemory()}
              >
                新增 L2 记忆
              </button>
            </div>
            <ul className="divide-y divide-[#E2E8F0] text-xs max-h-60 overflow-y-auto">
              {memories.map((m, idx) => {
                const mid = String(m.id ?? idx);
                return (
                  <li key={mid} className="py-2 flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="font-medium text-[#0F172A] flex items-center gap-2">
                        <span className="font-mono-code text-[10px] px-1.5 py-0.5 rounded bg-[#E0E7FF] text-[#4338CA]">
                          {String(m.layer ?? 'L1')}
                        </span>
                        <span>{String(m.title ?? m.surface ?? mid)}</span>
                      </div>
                      <div className="text-[#475569] mt-0.5">{String(m.content ?? '')}</div>
                    </div>
                    {typeof m.id === 'string' && (
                      <button
                        type="button"
                        className="text-[#DC2626] text-[11px] cursor-pointer shrink-0"
                        onClick={() => void deleteMemory(m.id as string)}
                      >
                        删
                      </button>
                    )}
                  </li>
                );
              })}
              {memories.length === 0 && (
                <li className="py-3 text-[#64748B]">暂无课题记忆，点击「刷新 L1 镜像」或新增 L2 记忆。</li>
              )}
            </ul>
          </section>

          <section className="card-raised p-4 space-y-2 lg:col-span-2">
            <h2 className="text-sm font-semibold text-[#0F172A]">工作流检查点模板（{workflows.length}）</h2>
            <ul className="divide-y divide-[#E2E8F0] text-xs max-h-56 overflow-y-auto">
              {workflows.map((w, idx) => {
                const stepCount = Array.isArray(w.steps) ? w.steps.length : 0;
                return (
                  <li key={String(w.id ?? idx)} className="py-2 flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <div className="font-medium text-[#0F172A]">{String(w.title ?? w.name ?? w.id)}</div>
                      {w.description ? (
                        <div className="text-[#64748B] mt-0.5">{String(w.description)}</div>
                      ) : null}
                    </div>
                    <span className="font-mono-code text-[#64748B] shrink-0">{stepCount} 步</span>
                  </li>
                );
              })}
              {workflows.length === 0 && <li className="py-3 text-[#64748B]">暂无工作流模板。</li>}
            </ul>
          </section>
        </div>
      )}
    </div>
  );
}
