import { useEffect, useState } from 'react';
import {
  campusApi,
  invokeCore,
  type CampusBlockedEvent,
  type CampusSessionStatus,
  type CampusSourceItem,
  type CampusStateEvent,
} from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

export function CampusControlPanel({ projectId }: { projectId: string }) {
  const [sources, setSources] = useState<CampusSourceItem[]>([]);
  const [selectedUrl, setSelectedUrl] = useState('');
  const [address, setAddress] = useState('');
  const [pocMode, setPocMode] = useState(false);
  const [winState, setWinState] = useState<CampusStateEvent>({
    open: false,
    url: '',
    loading: false,
    allowlistSummary: '',
    usedFallbackProfile: false,
  });
  const [session, setSession] = useState<CampusSessionStatus | null>(null);
  const [blocked, setBlocked] = useState<CampusBlockedEvent | null>(null);
  const [notice, setNotice] = useState('');
  const [probeOut, setProbeOut] = useState('');
  const [batchQuery, setBatchQuery] = useState('');
  const [batchPaused, setBatchPaused] = useState(false);

  useShortcuts([
    { key: 'o', ctrl: true, shift: true, handler: () => void openIsolated() },
    { key: 'e', ctrl: true, shift: true, handler: () => void handleExtract() },
  ]);

  useEffect(() => {
    void refreshSources();
    void refreshSession();

    const u1 = campusApi.onState((e) => {
      setWinState(e);
      if (e.url) setAddress(e.url);
    });
    const u2 = campusApi.onBlocked((e) => {
      setBlocked(e);
      setNotice(`已拦截非白名单跳转：${e.url}（${e.reason}）`);
    });
    return () => {
      void u1.then((fn) => fn());
      void u2.then((fn) => fn());
    };
  }, []);

  async function refreshSources() {
    try {
      const res = await invokeCore<{ sources?: CampusSourceItem[] }>('literature.campusSources');
      const list = res.sources ?? [];
      setSources(list);
      const firstUrl = list[0]?.searchUrl || list[0]?.entryUrl || list[0]?.url || '';
      if (!selectedUrl && firstUrl) {
        setSelectedUrl(firstUrl);
        setAddress(firstUrl);
      }
    } catch (e) {
      setNotice(`读取校园来源失败：${String(e)}`);
    }
  }

  async function refreshSession() {
    try {
      setSession(await campusApi.sessionStatus());
    } catch {
      // Browser preview fallback
    }
  }

  function sourceUrls(): string[] {
    return sources
      .map((s) => s.searchUrl || s.entryUrl || s.url || '')
      .filter((u) => u.startsWith('http://') || u.startsWith('https://'));
  }

  async function openIsolated() {
    setBlocked(null);
    const target = address.trim() || selectedUrl;
    if (!target) {
      setNotice('请先选择校园来源或输入地址。');
      return;
    }
    const extraOrigins: string[] = [];
    if (pocMode) {
      try {
        const u = new URL(target);
        if (u.hostname === '127.0.0.1' || u.hostname === 'localhost') {
          extraOrigins.push(u.origin);
        }
      } catch {
        // Let Rust fail closed
      }
    }
    try {
      const res = await campusApi.open({
        url: target,
        label: pocMode ? 'PoC 沙盒夹具' : '校园检索窗口',
        sourceUrls: sourceUrls(),
        extraOrigins,
      });
      setNotice(
        res.resetWarning
          ? `已打开（警告：${res.resetWarning}）`
          : `已打开隔离校园窗口（零 Tauri IPC · 配置目录：${res.profileDir}）`,
      );
      await refreshSession();
    } catch (e) {
      setNotice(String(e));
    }
  }

  async function handleExtract() {
    try {
      const res = await campusApi.extract(projectId, 50);
      setNotice(
        `提取完成（适配器 ${res.adapter}）：识别 ${res.extracted} 条，新导入 ${res.imported} 条，重复 ${res.duplicates} 条。${res.warning ? ` 提示：${res.warning}` : ''}`,
      );
    } catch (e) {
      setNotice(`提取失败：${String(e)}`);
    }
  }

  async function handleProbe() {
    try {
      const res = await campusApi.probe();
      setProbeOut(JSON.stringify(res.probe, null, 2));
      setNotice('已完成页面结构探测（未读取密码或 Cookie）。');
    } catch (e) {
      setNotice(`探测失败：${String(e)}`);
    }
  }

  async function handleConfirmSignedIn() {
    try {
      const gate = await campusApi.confirmSignedIn();
      setNotice(gate.message);
      await refreshSession();
    } catch (e) {
      setNotice(`确认登录失败：${String(e)}`);
    }
  }

  async function handleLogout() {
    try {
      const res = await campusApi.logoutAndWipe();
      setNotice(res.message);
      setBlocked(null);
      await refreshSession();
    } catch (e) {
      setNotice(`退出清除失败：${String(e)}`);
    }
  }

  async function handleBatchStart() {
    const q = batchQuery.trim();
    if (!q) {
      setNotice('请输入批量检索关键词。');
      return;
    }
    const items = sources.slice(0, 3).map((s) => ({
      sourceId: s.id,
      label: s.label || s.name || s.id,
      url: s.searchUrl || s.entryUrl || s.url || '',
      embeddedQuery: false,
    })).filter((it) => it.url.startsWith('http'));
    try {
      const res = await campusApi.batchStart({
        projectId,
        query: q,
        items,
        sourceUrls: sourceUrls(),
        limit: 10,
      });
      setBatchPaused(res.status === 'paused');
      setNotice(res.message);
    } catch (e) {
      setNotice(`批量检索失败：${String(e)}`);
    }
  }

  async function handleBatchResume() {
    try {
      const res = await campusApi.batchResume();
      setBatchPaused(res.status === 'paused');
      setNotice(res.message);
    } catch (e) {
      setNotice(`继续检索失败：${String(e)}`);
    }
  }

  return (
    <div className="card-raised p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-semibold text-[#0F172A]">隔离校园浏览器（Zero-IPC Pull 桥接）</h2>
          <p className="text-xs text-[#64748B]">
            独立 WebView2 配置目录 · 禁用密码保存 · 零 Tauri IPC · 仅由 Rust 宿主按需单向拉取 <code className="font-mono-code">campus-page.js</code>
          </p>
        </div>
        <span
          className={`text-xs font-semibold px-2.5 py-1 rounded-full ${
            session?.state === 'signedIn'
              ? 'bg-[#D1FAE5] text-[#059669]'
              : session?.state === 'blocked'
                ? 'bg-[#FEE2E2] text-[#DC2626]'
                : 'bg-[#F1F5F9] text-[#475569]'
          }`}
        >
          {session?.label ?? '未登录'}
        </span>
      </div>

      {blocked && (
        <div className="p-3 rounded-lg bg-[#FEE2E2] border border-[#DC2626]/30 flex flex-wrap items-center justify-between gap-2">
          <div className="text-xs text-[#991B1B]">
            <strong>已拦截跳转：</strong>
            <span className="font-mono-code break-all">{blocked.url}</span>
            <span className="ml-2">（{blocked.reason}）</span>
          </div>
          <button
            type="button"
            className="btn-secondary text-xs py-1"
            onClick={() => campusApi.openExternal(blocked.url)}
          >
            在系统浏览器打开
          </button>
        </div>
      )}

      {notice && (
        <div className="px-3 py-2 rounded-lg bg-[#FEF3C7] text-[#92400E] text-xs">{notice}</div>
      )}

      <div className="grid grid-cols-1 md:grid-cols-[220px_1fr_auto] gap-2 items-center">
        <select
          className="input-field text-xs"
          value={selectedUrl}
          onChange={(e) => {
            setSelectedUrl(e.target.value);
            setAddress(e.target.value);
          }}
        >
          {sources.map((s) => {
            const url = s.searchUrl || s.entryUrl || s.url || '';
            return (
              <option key={s.id} value={url}>
                {s.label || s.name || s.id}
              </option>
            );
          })}
          <option value="http://127.0.0.1:18765/ipc-probe.html">PoC 安全渗透测试页</option>
          <option value="http://127.0.0.1:18765/fixtures/cnki.html">PoC 夹具: cnki.html</option>
        </select>
        <input
          className="input-field font-mono-code text-xs"
          value={address}
          onChange={(e) => setAddress(e.target.value)}
          placeholder="https://kns.cnki.net/..."
        />
        <button type="button" className="btn-primary text-xs" title="打开隔离窗口 (Ctrl+Shift+O)" onClick={openIsolated}>
          打开隔离窗口
        </button>
      </div>

      <div className="flex flex-wrap items-center gap-2 text-xs">
        <label className="flex items-center gap-1.5 text-[#475569] mr-2 cursor-pointer">
          <input
            type="checkbox"
            checked={pocMode}
            onChange={(e) => setPocMode(e.target.checked)}
          />
          允许本地回环 PoC 夹具白名单
        </label>
        <button type="button" className="btn-secondary text-xs py-1" onClick={() => campusApi.action('back')}>后退</button>
        <button type="button" className="btn-secondary text-xs py-1" onClick={() => campusApi.action('forward')}>前进</button>
        <button type="button" className="btn-secondary text-xs py-1" onClick={() => campusApi.action('reload')}>刷新</button>
        <button type="button" className="btn-secondary text-xs py-1" onClick={() => campusApi.navigate(address)}>跳转</button>
        <span className="h-4 w-px bg-[#CBD5E1] mx-1" />
        <button type="button" className="btn-primary text-xs py-1" title="提取文献并导入 (Ctrl+Shift+E)" onClick={handleExtract}>提取文献并导入</button>
        <button type="button" className="btn-secondary text-xs py-1" onClick={handleProbe}>分析页面结构</button>
        <button type="button" className="btn-secondary text-xs py-1" onClick={handleConfirmSignedIn}>我已登录</button>
        <button type="button" className="btn-secondary text-xs py-1 text-[#DC2626]" onClick={handleLogout}>退出并清除</button>
      </div>

      <div className="pt-2 border-t border-[#E2E8F0] flex flex-wrap gap-2 items-center">
        <input
          className="input-field max-w-xs text-xs"
          value={batchQuery}
          onChange={(e) => setBatchQuery(e.target.value)}
          placeholder="批量校园检索词…"
        />
        <button type="button" className="btn-secondary text-xs py-1" onClick={handleBatchStart}>
          开始批量检索
        </button>
        {batchPaused && (
          <button type="button" className="btn-primary text-xs py-1" onClick={handleBatchResume}>
            继续自动检索
          </button>
        )}
        <button type="button" className="btn-secondary text-xs py-1" onClick={() => campusApi.batchCancel()}>
          取消
        </button>
        {winState.open && (
          <span className="text-[11px] text-[#64748B] ml-auto font-mono-code">
            {winState.loading ? '加载中…' : '已就绪'} · {winState.allowlistSummary}
          </span>
        )}
      </div>

      {probeOut && (
        <pre className="p-3 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code overflow-x-auto max-h-48">
          {probeOut}
        </pre>
      )}
    </div>
  );
}
