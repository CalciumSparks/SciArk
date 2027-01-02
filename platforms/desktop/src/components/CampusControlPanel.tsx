import { useEffect, useState } from 'react';
import {
  campusApi,
  invokeCore,
  type CampusBlockedEvent,
  type CampusSessionStatus,
  type CampusSourceItem,
  type CampusStateEvent,
  type SchoolAllowlistInput,
} from '../lib/core';
import { useShortcuts } from '../lib/shortcuts';

interface SchoolSummary {
  name: string;
  roots: string[];
  vpnHost: string;
  vpnProduct: string;
  carsiIdp: string;
  entryCount: number;
  access: string;
}

interface SelectedSchool extends SchoolAllowlistInput {
  name: string;
  vpnType?: string;
  derivedAt?: string;
}

function resolveTemplate(raw: string, query: string): string {
  if (!raw.includes('{q}')) return raw;
  const trimmed = query.trim();
  if (trimmed) return raw.replaceAll('{q}', encodeURIComponent(trimmed));
  const hashIdx = raw.indexOf('#');
  const beforeHash = hashIdx >= 0 ? raw.slice(0, hashIdx) : raw;
  const hash = hashIdx >= 0 ? raw.slice(hashIdx) : '';
  const qIdx = beforeHash.indexOf('?');
  if (qIdx < 0) {
    return `${beforeHash.replace(/\/\{q\}/g, '').replaceAll('{q}', '')}${hash}`;
  }
  const base = beforeHash.slice(0, qIdx).replace(/\/\{q\}/g, '').replaceAll('{q}', '');
  const qs = beforeHash
    .slice(qIdx + 1)
    .split('&')
    .filter((part) => part.length > 0 && !part.includes('{q}') && !part.toLowerCase().includes('%7bq%7d'));
  return `${base}${qs.length > 0 ? `?${qs.join('&')}` : ''}${hash}`;
}

function schoolTemplateKey(srcId: string): string {
  switch (srcId) {
    case 'campus-cnki':
      return 'cnki';
    case 'campus-wanfang':
      return 'wanfang';
    case 'campus-scholar':
      return 'scholar';
    default:
      return srcId;
  }
}

function schoolTemplateFor(school: SelectedSchool | null, srcId: string): string {
  if (!school) return '';
  const key = schoolTemplateKey(srcId);
  if (school.vpnType === 'wrdvpn') {
    const tpl = school.templates?.[key] ?? school.templates?.[srcId];
    if (tpl) return tpl;
  }
  return school.entries?.[key] ?? school.entries?.[srcId] ?? '';
}

function isUsableLoginUrl(raw: string | undefined): boolean {
  if (!raw) return false;
  const trimmed = raw.trim();
  if (!trimmed) return false;
  if (trimmed.toLowerCase().includes('/shibboleth')) return false;
  return true;
}

function normalizeHttpUrl(raw: string): string {
  const trimmed = raw.trim();
  if (!trimmed) return '';
  if (trimmed.includes('://') || trimmed.toLowerCase() === 'about:blank') return trimmed;
  return `https://${trimmed}`;
}

export function CampusControlPanel({
  projectId,
  devMode = false,
  onPapersImported,
  onGoToReading,
}: {
  projectId: string;
  devMode?: boolean;
  onPapersImported?: () => void;
  onGoToReading?: () => void;
}) {
  const [sources, setSources] = useState<CampusSourceItem[]>([]);
  const [selectedSourceId, setSelectedSourceId] = useState('');
  const [selectedUrl, setSelectedUrl] = useState('');
  const [address, setAddress] = useState('');
  const [queryKeyword, setQueryKeyword] = useState('');
  const [pocMode, setPocMode] = useState(false);

  // School selector (built-in university WebVPN/CARSI registry)
  const [schoolQuery, setSchoolQuery] = useState('');
  const [schoolFilter, setSchoolFilter] = useState<'all' | 'webvpn' | 'carsi' | 'portal'>('all');
  const [schoolResults, setSchoolResults] = useState<SchoolSummary[]>([]);
  const [schoolTotal, setSchoolTotal] = useState<number | null>(null);
  const [selectedSchool, setSelectedSchool] = useState<SelectedSchool | null>(null);
  const [showSchoolPicker, setShowSchoolPicker] = useState(true);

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
  const [noticeKind, setNoticeKind] = useState<'info' | 'warn' | 'error'>('info');
  const [probeOut, setProbeOut] = useState('');
  const [batchQuery, setBatchQuery] = useState('');
  const [batchPaused, setBatchPaused] = useState(false);

  function showNotice(msg: string, kind: 'info' | 'warn' | 'error' = 'info') {
    setNotice(msg);
    setNoticeKind(kind);
  }

  function isLoopbackUrl(url: string): boolean {
    try {
      const u = new URL(url.trim());
      return u.hostname === '127.0.0.1' || u.hostname === 'localhost';
    } catch {
      return false;
    }
  }

  function schoolPayload(): SchoolAllowlistInput | undefined {
    if (!selectedSchool) return undefined;
    return {
      roots: selectedSchool.roots ?? [],
      templates: selectedSchool.templates ?? {},
      entries: selectedSchool.entries ?? {},
      vpnHost: selectedSchool.vpnHost ?? '',
      vpnLogin: selectedSchool.vpnLogin ?? '',
      carsiIdp: selectedSchool.carsiIdp ?? '',
    };
  }

  function resolveSourceUrl(src: CampusSourceItem | undefined, q = queryKeyword): string {
    if (!src) return '';
    const schoolRaw = schoolTemplateFor(selectedSchool, src.id);
    const raw = schoolRaw || src.searchUrl || src.entryUrl || src.url || '';
    return resolveTemplate(raw, q);
  }

  useShortcuts([
    { key: 'o', ctrl: true, shift: true, handler: () => void openIsolated() },
    { key: 'e', ctrl: true, shift: true, handler: () => void handleExtract() },
  ]);

  useEffect(() => {
    void refreshSources();
    void refreshSession();
    void loadSelectedSchool();

    const u1 = campusApi.onState((e) => {
      setWinState(e);
      if (e.url) setAddress(e.url);
    });
    const u2 = campusApi.onBlocked((e) => {
      setBlocked(e);
      showNotice(`已拦截非白名单跳转：${e.url}（${e.reason}）。如确认为本校登录页，可点上方「本次会话信任并继续」。`, 'warn');
    });
    return () => {
      void u1.then((fn) => fn());
      void u2.then((fn) => fn());
    };
  }, []);

  async function loadSelectedSchool() {
    try {
      const res = await invokeCore<{ school?: SelectedSchool | null }>('campus.selectedSchool');
      if (res.school?.name) {
        setSelectedSchool(res.school);
        setShowSchoolPicker(false);
      } else {
        setShowSchoolPicker(true);
        void searchSchools('', 'all');
      }
    } catch {
      // Browser preview fallback
    }
  }

  useEffect(() => {
    if (!selectedSchool || sources.length === 0) return;
    if (isLoopbackUrl(address)) return;
    const currentSrc = sources.find((s) => s.id === selectedSourceId) ?? sources[0];
    if (!currentSrc) return;
    const nextUrl = resolveSourceUrl(currentSrc, queryKeyword);
    if (nextUrl) {
      setSelectedSourceId(currentSrc.id);
      setSelectedUrl(nextUrl);
      setAddress(nextUrl);
    }
  }, [selectedSchool, sources]);

  async function searchSchools(q = schoolQuery, f = schoolFilter) {
    try {
      const res = await invokeCore<{ schools?: SchoolSummary[]; total?: number }>('campus.searchSchools', {
        query: q.trim(),
        filter: f,
        limit: 20,
      });
      setSchoolResults(res.schools ?? []);
      setSchoolTotal(typeof res.total === 'number' ? res.total : (res.schools?.length ?? 0));
    } catch (e) {
      showNotice(`检索高校列表失败：${String(e)}`, 'error');
    }
  }

  async function applySchool(name: string) {
    try {
      const res = await invokeCore<{ school?: SelectedSchool }>('campus.applySchool', { name });
      if (res.school) {
        setSelectedSchool(res.school);
        setShowSchoolPicker(false);
        const modeDesc =
          res.school.vpnHost
            ? res.school.vpnType === 'wrdvpn'
              ? `WebVPN: ${res.school.vpnHost}（已注入 33 条入口模板）`
              : `WebVPN: ${res.school.vpnHost}（非网瑞达网关，请先点「一键打开本校 WebVPN 登录」）`
            : res.school.carsiIdp
              ? 'CARSI 联邦认证（可点「CARSI 校外访问（知网）」）'
              : res.school.roots?.[0]
                ? `校园门户：${res.school.roots[0]}`
                : '已加入高校白名单';
        showNotice(`已切换高校：${res.school.name}（${modeDesc}）。`);
        const currentSrc = sources.find((s) => s.id === selectedSourceId) ?? sources[0];
        if (currentSrc) {
          const raw =
            schoolTemplateFor(res.school, currentSrc.id) ||
            currentSrc.searchUrl ||
            currentSrc.entryUrl ||
            currentSrc.url ||
            '';
          if (raw) {
            const nextUrl = resolveTemplate(raw, queryKeyword);
            setSelectedSourceId(currentSrc.id);
            setSelectedUrl(nextUrl);
            setAddress(nextUrl);
          }
        }
      }
    } catch (e) {
      showNotice(`应用高校配置失败：${String(e)}`, 'error');
    }
  }

  async function refreshSources() {
    try {
      const res = await invokeCore<{ sources?: CampusSourceItem[] }>('literature.campusSources');
      const list = res.sources ?? [];
      setSources(list);
      const first = list[0];
      const firstUrl = first ? resolveTemplate(first.searchUrl || first.entryUrl || first.url || '', '') : '';
      if (!selectedUrl && firstUrl) {
        setSelectedSourceId(first?.id ?? '');
        setSelectedUrl(firstUrl);
        setAddress(firstUrl);
      }
    } catch (e) {
      showNotice(`读取校园来源失败：${String(e)}`, 'error');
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
      .map((s) => resolveTemplate(s.searchUrl || s.entryUrl || s.url || '', ''))
      .filter((u) => u.startsWith('http://') || u.startsWith('https://'));
  }

  async function openIsolated(overrideUrl?: string, overrideLabel?: string) {
    setBlocked(null);
    const rawTarget = (overrideUrl ?? address).trim() || selectedUrl;
    const target = resolveTemplate(rawTarget, queryKeyword);
    if (!target) {
      showNotice('请先选择校园来源或输入地址。', 'warn');
      return;
    }
    const extraOrigins: string[] = [];
    const loopback = isLoopbackUrl(target);
    if (pocMode || loopback) {
      if (pocMode && loopback) {
        try {
          extraOrigins.push(new URL(target).origin);
        } catch {
          // Let Rust fail closed
        }
      }
    }
    try {
      const res = await campusApi.open({
        url: target,
        label: overrideLabel ?? (pocMode && loopback ? 'PoC 沙盒夹具' : selectedSchool ? `${selectedSchool.name} 校园窗口` : '校园检索窗口'),
        sourceId: selectedSourceId || undefined,
        sourceUrls: sourceUrls(),
        school: schoolPayload(),
        extraOrigins,
      });
      setAddress(target);
      showNotice(
        res.resetWarning
          ? `已打开（警告：${res.resetWarning}）`
          : `已打开隔离校园窗口（零 Tauri IPC · 自动放行 HTTPS 学术 SSO · 目录：${res.profileDir}）`,
        res.resetWarning ? 'warn' : 'info',
      );
      await refreshSession();
    } catch (e) {
      showNotice(String(e), 'error');
    }
  }

  async function openSchoolLogin() {
    if (!selectedSchool) return;
    if (isUsableLoginUrl(selectedSchool.vpnLogin)) {
      await openIsolated(selectedSchool.vpnLogin, `${selectedSchool.name} WebVPN 登录`);
      return;
    }
    if (selectedSchool.vpnHost?.trim()) {
      const host = selectedSchool.vpnHost.trim();
      const url = host.includes('://') ? host : `https://${host}`;
      await openIsolated(url, `${selectedSchool.name} WebVPN 登录`);
      return;
    }
    if (selectedSchool.carsiIdp?.trim()) {
      await openIsolated('https://fsso.cnki.net/', `${selectedSchool.name} · CARSI 校外访问`);
      return;
    }
    if (selectedSchool.roots?.[0]?.trim()) {
      await openIsolated(`https://lib.${selectedSchool.roots[0].trim()}/`, `${selectedSchool.name} 图书馆`);
      return;
    }
    showNotice('该高校未内置登录入口地址，请直接选择数据库并打开。', 'warn');
  }

  async function openCarsiCnki() {
    if (!selectedSchool) return;
    await openIsolated('https://fsso.cnki.net/', `${selectedSchool.name} · CARSI 校外访问`);
  }

  async function openSchoolLibrary() {
    const root = selectedSchool?.roots?.[0]?.trim();
    if (!selectedSchool || !root) return;
    await openIsolated(`https://lib.${root}/`, `${selectedSchool.name} 图书馆`);
  }

  async function handleGoAddress(rawUrl = address) {
    const target = normalizeHttpUrl(resolveTemplate(rawUrl, queryKeyword));
    if (!target) {
      showNotice('请先选择校园来源或输入地址。', 'warn');
      return;
    }
    if (!winState.open) {
      await openIsolated(target);
      return;
    }
    try {
      await campusApi.navigate(target);
      setAddress(target);
    } catch (e) {
      showNotice(String(e), 'error');
    }
  }

  async function handleTrustBlockedOrigin() {
    if (!blocked) return;
    const targetUrl = blocked.url;
    try {
      const res = await campusApi.trustOrigin(targetUrl);
      setBlocked(null);
      if (res.windowOpen) {
        showNotice(`已在本次会话信任登录域 ${res.origin} 并继续跳转。`);
      } else {
        showNotice(`已在本次会话信任登录域 ${res.origin}，正在打开隔离窗口…`);
        await openIsolated(targetUrl);
      }
    } catch (e) {
      showNotice(`信任登录域失败：${String(e)}`, 'error');
    }
  }

  async function handleExtract() {
    try {
      const res = await campusApi.extract(projectId, 50);
      showNotice(
        `提取完成（适配器 ${res.adapter}）：识别 ${res.extracted} 条，新导入 ${res.imported} 条，重复 ${res.duplicates} 条。${res.warning ? ` 提示：${res.warning}` : ''}`,
      );
      if (res.imported > 0) onPapersImported?.();
    } catch (e) {
      showNotice(`提取失败：${String(e)}`, 'error');
    }
  }

  async function handleProbe() {
    try {
      const res = await campusApi.probe();
      setProbeOut(JSON.stringify(res.probe, null, 2));
      showNotice('已完成页面结构探测（未读取密码或 Cookie）。');
    } catch (e) {
      showNotice(`探测失败：${String(e)}`, 'error');
    }
  }

  async function handleConfirmSignedIn() {
    try {
      const gate = await campusApi.confirmSignedIn(selectedSourceId || undefined);
      showNotice(gate.message, gate.isBlocked ? 'warn' : 'info');
      await refreshSession();
    } catch (e) {
      showNotice(`确认登录失败：${String(e)}`, 'error');
    }
  }

  async function handleLogout() {
    try {
      const res = await campusApi.logoutAndWipe();
      showNotice(res.message);
      setBlocked(null);
      await refreshSession();
    } catch (e) {
      showNotice(`退出清除失败：${String(e)}`, 'error');
    }
  }

  async function handleBatchStart() {
    const q = batchQuery.trim();
    if (!q) {
      showNotice('请输入批量检索关键词。', 'warn');
      return;
    }
    const target = address.trim() || selectedUrl;
    const extraOrigins: string[] = [];
    let items: Array<{ sourceId: string; label: string; url: string; embeddedQuery: boolean }>;

    if (pocMode && target && isLoopbackUrl(target)) {
      const u = new URL(target);
      extraOrigins.push(u.origin);
      items = [
        {
          sourceId: 'poc-fixture',
          label: 'PoC 沙盒夹具',
          url: target,
          embeddedQuery: target.includes('/fixtures/'),
        },
      ];
    } else {
      items = sources
        .slice(0, 3)
        .map((s) => ({
          sourceId: s.id,
          label: s.label || s.name || s.id,
          url: resolveSourceUrl(s, q),
          embeddedQuery: false,
        }))
        .filter((it) => it.url.startsWith('http'));
    }

    try {
      const res = await campusApi.batchStart({
        projectId,
        query: q,
        items,
        sourceUrls: sourceUrls(),
        school: schoolPayload(),
        extraOrigins,
        limit: 10,
      });
      setBatchPaused(res.status === 'paused');
      showNotice(res.message, res.status === 'paused' ? 'warn' : 'info');
      if (res.imported > 0) onPapersImported?.();
    } catch (e) {
      showNotice(`批量检索失败：${String(e)}`, 'error');
    }
  }

  async function handleBatchResume() {
    try {
      const res = await campusApi.batchResume();
      setBatchPaused(res.status === 'paused');
      showNotice(res.message, res.status === 'paused' ? 'warn' : 'info');
      if (res.imported > 0) onPapersImported?.();
    } catch (e) {
      showNotice(`继续检索失败：${String(e)}`, 'error');
    }
  }

  return (
    <div className="space-y-4">
      {/* University WebVPN / CARSI Selector */}
      <section className="card-raised p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-[#0F172A]">高校图书馆 / WebVPN / CARSI 接入</h2>
            <p className="text-xs text-[#64748B]">
              内置高校 WebVPN（AES-128-CFB）与 CARSI 联邦认证注册表 · 自动放行本校及主流学术平台 HTTPS SSO 登录跳转
            </p>
          </div>
          <div className="flex items-center gap-2">
            {selectedSchool ? (
              <span className="badge badge-teal">{selectedSchool.name}</span>
            ) : (
              <span className="badge badge-slate">未绑定高校</span>
            )}
            <button
              type="button"
              className="btn-secondary text-xs py-1 px-2.5"
              onClick={() => {
                const next = !showSchoolPicker;
                setShowSchoolPicker(next);
                if (next && schoolResults.length === 0) void searchSchools('', schoolFilter);
              }}
            >
              {showSchoolPicker ? '收起高校列表' : selectedSchool ? '更换高校' : '选择我的高校'}
            </button>
          </div>
        </div>

        {selectedSchool && (
          <div className="p-3 rounded-lg bg-[#F0FDFA] border border-[#99F6E4] flex flex-wrap items-center justify-between gap-2 text-xs">
            <div className="space-y-0.5 min-w-0">
              <div className="font-semibold text-[#0F766E]">
                {selectedSchool.name}
                {selectedSchool.vpnHost && (
                  <span className="ml-2 font-mono-code font-normal text-[#0F766E]/80">
                    WebVPN: {selectedSchool.vpnHost}
                  </span>
                )}
              </div>
              <div className="text-[#475569] font-mono-code text-[11px] truncate">
                已信任域名：{selectedSchool.roots?.slice(0, 4).join(', ') || '—'}
                {selectedSchool.carsiIdp ? ' · CARSI 已就绪' : ''}
              </div>
            </div>
            <div className="flex flex-wrap items-center gap-2 shrink-0">
              {(isUsableLoginUrl(selectedSchool.vpnLogin) || Boolean(selectedSchool.vpnHost?.trim())) && (
                <button type="button" className="btn-primary text-xs py-1.5" onClick={() => void openSchoolLogin()}>
                  一键打开本校 WebVPN 登录
                </button>
              )}
              {selectedSchool.carsiIdp?.trim() && (
                <button
                  type="button"
                  className={
                    isUsableLoginUrl(selectedSchool.vpnLogin) || Boolean(selectedSchool.vpnHost?.trim())
                      ? 'btn-secondary text-xs py-1.5'
                      : 'btn-primary text-xs py-1.5'
                  }
                  onClick={() => void openCarsiCnki()}
                >
                  CARSI 校外访问（知网）
                </button>
              )}
              {selectedSchool.roots?.[0]?.trim() && (
                <button
                  type="button"
                  className={
                    isUsableLoginUrl(selectedSchool.vpnLogin) ||
                    Boolean(selectedSchool.vpnHost?.trim()) ||
                    Boolean(selectedSchool.carsiIdp?.trim())
                      ? 'btn-secondary text-xs py-1.5'
                      : 'btn-primary text-xs py-1.5'
                  }
                  onClick={() => void openSchoolLibrary()}
                >
                  打开本校图书馆
                </button>
              )}
            </div>
          </div>
        )}

        {showSchoolPicker && (
          <div className="space-y-2.5 pt-2 border-t border-[#E2E8F0]">
            <div className="flex flex-wrap gap-2 items-center">
              <input
                className="input-field text-xs flex-1 min-w-[200px]"
                value={schoolQuery}
                onChange={(e) => {
                  setSchoolQuery(e.target.value);
                  void searchSchools(e.target.value, schoolFilter);
                }}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && schoolResults.length > 0) {
                    e.preventDefault();
                    void applySchool(schoolResults[0].name);
                  }
                }}
                placeholder="输入高校名称、简称或域名，如 清华 / qust / 北京大学…"
              />
              <div className="tab-bar">
                {[
                  { id: 'all' as const, label: '全部' },
                  { id: 'webvpn' as const, label: 'WebVPN' },
                  { id: 'carsi' as const, label: 'CARSI' },
                  { id: 'portal' as const, label: '门户' },
                ].map((f) => (
                  <button
                    key={f.id}
                    type="button"
                    className={`tab-pill ${schoolFilter === f.id ? 'tab-pill-active' : ''}`}
                    onClick={() => {
                      setSchoolFilter(f.id);
                      void searchSchools(schoolQuery, f.id);
                    }}
                  >
                    {f.label}
                  </button>
                ))}
              </div>
              {schoolTotal !== null && (
                <span className="text-[11px] text-[#64748B] whitespace-nowrap">
                  匹配 {schoolTotal} 所高校
                </span>
              )}
            </div>
            <ul className="divide-y divide-[#E2E8F0] max-h-56 overflow-y-auto border border-[#E2E8F0] rounded-lg bg-[#F8FAFC] text-xs">
              {schoolResults.map((sc) => (
                <li key={sc.name} className="px-3 py-2 flex items-center justify-between gap-2 hover:bg-white">
                  <div className="min-w-0">
                    <div className="font-semibold text-[#0F172A] flex items-center gap-2">
                      <span>{sc.name}</span>
                      <span className="badge badge-indigo">{sc.access}</span>
                    </div>
                    <div className="font-mono-code text-[11px] text-[#64748B] truncate">
                      {sc.vpnHost || sc.roots[0] || '—'} {sc.vpnProduct ? `· ${sc.vpnProduct}` : ''}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn-secondary text-[11px] py-1 px-2.5 shrink-0"
                    onClick={() => void applySchool(sc.name)}
                  >
                    选择
                  </button>
                </li>
              ))}
              {schoolResults.length === 0 && (
                <li className="py-5 text-center text-[#64748B]">未找到匹配高校，可尝试输入更短关键词。</li>
              )}
            </ul>
          </div>
        )}
      </section>

      {/* Isolated Campus Browser Control */}
      <div className="card-raised p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-[#0F172A]">隔离校园浏览器（Zero-IPC Pull 桥接）</h2>
            <p className="text-xs text-[#64748B]">
              独立 WebView2 配置目录 · 禁用密码保存 · 零 Tauri IPC · 仅由 Rust 宿主单向拉取 <code className="font-mono-code">campus-page.js</code>
            </p>
          </div>
          <span
            className={`badge ${
              session?.state === 'signedIn'
                ? 'badge-green'
                : session?.state === 'blocked'
                  ? 'badge-red'
                  : 'badge-slate'
            }`}
          >
            {session?.label ?? '未登录'}
          </span>
        </div>

        {blocked && (
          <div className="p-3 rounded-lg bg-[#FEF2F2] border border-[#FECACA] flex flex-wrap items-center justify-between gap-2">
            <div className="text-xs text-[#991B1B] min-w-0 flex-1">
              <strong>已拦截跳转：</strong>
              <span className="font-mono-code break-all">{blocked.url}</span>
              <span className="ml-2">（{blocked.reason}）</span>
            </div>
            <div className="flex items-center gap-2 shrink-0">
              {blocked.url.startsWith('https://') && (
                <button
                  type="button"
                  className="btn-primary text-xs py-1 px-2.5"
                  onClick={() => void handleTrustBlockedOrigin()}
                >
                  本次会话信任并继续
                </button>
              )}
              <button
                type="button"
                className="btn-secondary text-xs py-1 px-2.5"
                onClick={() => void campusApi.openExternal(blocked.url).catch((e) => showNotice(String(e), 'error'))}
              >
                在系统浏览器打开
              </button>
            </div>
          </div>
        )}

        {notice && (
          <div
            className={`status-banner ${
              noticeKind === 'error'
                ? 'status-banner-error'
                : noticeKind === 'warn'
                  ? 'status-banner-warn'
                  : ''
            }`}
          >
            <span>{notice}</span>
            <button type="button" className="btn-ghost py-0 px-1" onClick={() => setNotice('')}>×</button>
          </div>
        )}

        <div className="grid grid-cols-1 md:grid-cols-[220px_1fr_auto] gap-2 items-center">
          <select
            className="input-field text-xs"
            value={selectedUrl}
            onChange={(e) => {
              const val = e.target.value;
              setSelectedUrl(val);
              setAddress(val);
              const matched = sources.find((s) => resolveSourceUrl(s, '') === val || resolveTemplate(s.searchUrl || s.entryUrl || s.url || '', '') === val);
              setSelectedSourceId(matched?.id ?? '');
              if (isLoopbackUrl(val)) setPocMode(true);
            }}
          >
            {sources.map((s) => {
              const url = resolveSourceUrl(s, '');
              return (
                <option key={s.id} value={url}>
                  {s.label || s.name || s.id}
                  {schoolTemplateFor(selectedSchool, s.id) ? ' (WebVPN)' : ''}
                </option>
              );
            })}
            {devMode && (
              <>
                <option value="http://127.0.0.1:18765/ipc-probe.html">PoC 安全渗透测试页</option>
                <option value="http://127.0.0.1:18765/fixtures/cnki.html">PoC 夹具: cnki.html</option>
              </>
            )}
          </select>
          <input
            className="input-field font-mono-code text-xs"
            value={address}
            onChange={(e) => setAddress(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                void handleGoAddress();
              }
            }}
            placeholder="https://kns.cnki.net/..."
          />
          <button type="button" className="btn-primary text-xs" title="打开隔离窗口 (Ctrl+Shift+O)" onClick={() => void openIsolated()}>
            打开隔离窗口
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-2 text-xs">
          <input
            className="input-field max-w-[200px] text-xs py-1"
            value={queryKeyword}
            onChange={(e) => setQueryKeyword(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                const currentSrc = sources.find((s) => s.id === selectedSourceId);
                const nextUrl = currentSrc ? resolveSourceUrl(currentSrc, queryKeyword) : resolveTemplate(address, queryKeyword);
                void handleGoAddress(nextUrl);
              }
            }}
            placeholder="检索关键词（替换 {q}）"
          />
          {winState.open && (
            <div className="flex items-center gap-1 mr-1">
              <button type="button" className="btn-secondary text-xs py-1 px-2" onClick={() => void campusApi.action('back').catch((e) => showNotice(String(e), 'error'))}>后退</button>
              <button type="button" className="btn-secondary text-xs py-1 px-2" onClick={() => void campusApi.action('forward').catch((e) => showNotice(String(e), 'error'))}>前进</button>
              <button type="button" className="btn-secondary text-xs py-1 px-2" onClick={() => void campusApi.action('reload').catch((e) => showNotice(String(e), 'error'))}>刷新</button>
            </div>
          )}
          <button type="button" className="btn-primary text-xs py-1 px-2.5" title="提取文献并导入 (Ctrl+Shift+E)" onClick={() => void handleExtract()}>
            3. 提取文献并导入
          </button>
          {onGoToReading && (
            <button type="button" className="btn-ghost text-[#0F766E] py-1 px-2" onClick={onGoToReading}>
              去 03 研读 →
            </button>
          )}
          {devMode && (
            <>
              <label className="flex items-center gap-1.5 text-[#475569] ml-1 cursor-pointer">
                <input
                  type="checkbox"
                  checked={pocMode}
                  onChange={(e) => setPocMode(e.target.checked)}
                />
                回环 PoC
              </label>
              <button type="button" className="btn-secondary text-xs py-1 px-2.5" onClick={() => void handleProbe()}>
                分析页面结构
              </button>
            </>
          )}
          <button type="button" className="btn-secondary text-xs py-1 px-2.5" onClick={() => void handleConfirmSignedIn()}>我已登录</button>
          <button type="button" className="btn-danger text-xs py-1 px-2.5" onClick={() => void handleLogout()}>退出并清除</button>
        </div>

        <div className="pt-3 border-t border-[#E2E8F0] flex flex-wrap gap-2 items-center">
          <input
            className="input-field max-w-xs text-xs"
            value={batchQuery}
            onChange={(e) => setBatchQuery(e.target.value)}
            placeholder="批量校园检索词…"
          />
          <button type="button" className="btn-secondary text-xs py-1" onClick={() => void handleBatchStart()}>
            开始批量检索
          </button>
          {batchPaused && (
            <button type="button" className="btn-primary text-xs py-1" onClick={() => void handleBatchResume()}>
              继续自动检索
            </button>
          )}
          <button type="button" className="btn-secondary text-xs py-1" onClick={() => void campusApi.batchCancel().catch((e) => showNotice(String(e), 'error'))}>
            取消
          </button>
          {winState.open && (
            <span className="text-[11px] text-[#64748B] ml-auto font-mono-code truncate max-w-md">
              {winState.loading ? '加载中…' : '已就绪'} · {winState.allowlistSummary}
            </span>
          )}
        </div>

        {devMode && probeOut && (
          <pre className="p-3 rounded-lg bg-[#0F172A] text-[#E2E8F0] text-[11px] font-mono-code overflow-x-auto max-h-48">
            {probeOut}
          </pre>
        )}
      </div>
    </div>
  );
}
