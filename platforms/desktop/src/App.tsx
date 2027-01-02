import { useCallback, useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  campusApi,
  invokeCore,
  isTauriRuntime,
  lanApi,
  type BootstrapResult,
  type ProjectSummary,
} from './lib/core';
import { useShortcuts } from './lib/shortcuts';
import {
  EMPTY_WORKBENCH_SUMMARY,
  readDevMode,
  writeDevMode,
  type CopilotLaunchRequest,
  type SettingsTabId,
  type StationId,
  type WorkbenchSummary,
  type WorkspaceTarget,
} from './lib/workbench';
import { Sidebar } from './components/Sidebar';
import { WindowTitleBar } from './components/WindowTitleBar';
import { CommandPalette } from './components/CommandPalette';
import { ShortcutCheatsheet } from './components/ShortcutCheatsheet';
import { AiAssistantDrawer } from './components/AiAssistantDrawer';
import { ActivityPopover } from './components/ActivityPopover';
import { SettingsModal } from './components/SettingsModal';
import { DeskStation } from './stations/DeskStation';
import { DiscoverStation } from './stations/DiscoverStation';
import { ReadingStation } from './stations/ReadingStation';
import { SynthesisStation } from './stations/SynthesisStation';
import { DraftStation } from './stations/DraftStation';
import { ReviewStation } from './stations/ReviewStation';

export default function App() {
  const [station, setStation] = useState<StationId>('desk');
  const [target, setTarget] = useState<WorkspaceTarget | null>(null);
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [activeId, setActiveId] = useState<string>('');
  const [coreVersion, setCoreVersion] = useState<string>('');
  const [summary, setSummary] = useState<WorkbenchSummary>(EMPTY_WORKBENCH_SUMMARY);

  const [paletteOpen, setPaletteOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [activityOpen, setActivityOpen] = useState(false);
  const [copilotOpen, setCopilotOpen] = useState(false);
  const [copilotRequest, setCopilotRequest] = useState<CopilotLaunchRequest | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsTab, setSettingsTab] = useState<SettingsTabId>('models');
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [devMode, setDevMode] = useState<boolean>(() => readDevMode());
  const [banner, setBanner] = useState('');

  const activeProject = projects.find((p) => p.id === activeId) ?? projects[0] ?? null;

  const handleDevModeChange = useCallback((enabled: boolean) => {
    setDevMode(enabled);
    writeDevMode(enabled);
  }, []);

  const refreshSummary = useCallback(async (projectId?: string) => {
    if (!isTauriRuntime()) return;
    const pid = projectId ?? activeProject?.id;
    const campusSt = await campusApi.sessionStatus().catch(() => null);
    if (!pid) {
      setSummary({
        ...EMPTY_WORKBENCH_SUMMARY,
        campusSignedIn: campusSt?.state === 'signedIn',
      });
      return;
    }
    try {
      const [pRes, eRes, cRes, confRes, dRes, planRes, practiceRes, jobRes, revRes] = await Promise.all([
        invokeCore<{ total?: number; papers?: unknown[] }>('papers.list', { projectId: pid, limit: 1 }).catch(() => ({ total: 0 })),
        invokeCore<{ cards?: Array<{ status?: string }> }>('evidence.list', { projectId: pid }).catch(() => ({ cards: [] })),
        invokeCore<{ claims?: Array<{ status?: string }> }>('claims.list', { projectId: pid }).catch(() => ({ claims: [] })),
        invokeCore<{ conflicts?: unknown[] }>('synthesis.conflicts', { projectId: pid }).catch(() => ({ conflicts: [] })),
        invokeCore<{ drafts?: Array<{ id: string }> }>('drafts.list', { projectId: pid }).catch(() => ({ drafts: [] })),
        invokeCore<{ items?: Array<{ status?: string }> }>('plan.list', { projectId: pid }).catch(() => ({ items: [] })),
        invokeCore<{ due?: number }>('practice.stats', { projectId: pid }).catch(() => ({ due: 0 })),
        invokeCore<{ jobs?: Array<{ status?: string }> }>('jobs.list', { projectId: pid, limit: 20 }).catch(() => ({ jobs: [] })),
        invokeCore<{ summary?: { total?: number; reviewed?: number; high?: number } }>('review.run', { projectId: pid }).catch(() => ({ summary: { total: 0, reviewed: 0, high: 0 } })),
      ]);

      const cards = eRes.cards ?? [];
      const claims = cRes.claims ?? [];
      const draftCount = dRes.drafts?.length ?? 0;
      let pendingSuggestions = 0;
      if (dRes.drafts?.[0]?.id) {
        const sRes = await invokeCore<{ suggestions?: Array<{ status?: string }> }>('editor.listSuggestions', {
          projectId: pid,
          draftId: dRes.drafts[0].id,
          status: 'pending',
          limit: 50,
        }).catch(() => ({ suggestions: [] }));
        pendingSuggestions = (sRes.suggestions ?? []).length;
      }

      const revTotal = revRes.summary?.total ?? 0;
      const revDone = revRes.summary?.reviewed ?? 0;

      setSummary({
        papers: pRes.total ?? (Array.isArray((pRes as { papers?: unknown[] }).papers) ? (pRes as { papers?: unknown[] }).papers!.length : 0),
        evidence: cards.length,
        staleEvidence: cards.filter((c) => c.status === 'stale').length,
        pendingClaims: claims.filter((c) => c.status === 'proposed').length,
        acceptedClaims: claims.filter((c) => c.status === 'accepted').length,
        conflicts: (confRes.conflicts ?? []).length,
        drafts: draftCount,
        pendingSuggestions,
        openFindings: Math.max(0, revTotal - revDone),
        highFindings: revRes.summary?.high ?? 0,
        dueCards: practiceRes.due ?? 0,
        openPlans: (planRes.items ?? []).filter((it) => it.status === 'open').length,
        runningJobs: (jobRes.jobs ?? []).filter((j) => j.status === 'running' || j.status === 'queued').length,
        campusSignedIn: campusSt?.state === 'signedIn',
      });
    } catch {
      // Keep last known counts
    }
  }, [activeProject?.id]);

  async function bootstrap() {
    if (!isTauriRuntime()) {
      setBanner('浏览器预览模式（未检测到桌面宿主）：界面可浏览，数据读写需在 SciArk 桌面窗口中运行。');
      return;
    }
    try {
      const [ver, boot] = await Promise.all([
        invokeCore<{ version: string }>('core.version'),
        invokeCore<BootstrapResult>('app.bootstrap'),
      ]);
      setCoreVersion(ver.version);
      const list = boot.projects ?? [];
      setProjects(list);
      const nextId = activeId && list.some((p) => p.id === activeId) ? activeId : list[0]?.id ?? '';
      if (nextId !== activeId) setActiveId(nextId);
      if (nextId) void refreshSummary(nextId);
    } catch (e) {
      setBanner(`初始化失败：${String(e)}`);
    }
  }

  useEffect(() => {
    void bootstrap();
  }, []);

  useEffect(() => {
    if (isTauriRuntime()) {
      void lanApi.setActiveProject(activeProject?.id ?? null).catch(() => {});
      void refreshSummary(activeProject?.id);
    }
  }, [activeProject?.id]);

  useEffect(() => {
    const onRefresh = () => {
      void refreshSummary();
    };
    window.addEventListener('sciark:refresh', onRefresh);
    return () => window.removeEventListener('sciark:refresh', onRefresh);
  }, [refreshSummary]);

  const navigateTo = useCallback((next: WorkspaceTarget) => {
    setStation(next.station);
    setTarget({ ...next });
  }, []);

  const launchCopilot = useCallback((req: CopilotLaunchRequest) => {
    setCopilotRequest({ ...req, nonce: Date.now() });
    setCopilotOpen(true);
    if (window.innerWidth < 1280) {
      setSidebarCollapsed(true);
    }
  }, []);

  const openSettings = useCallback((tab: SettingsTabId = 'models') => {
    setPaletteOpen(false);
    setShortcutsOpen(false);
    setActivityOpen(false);
    setSettingsTab(tab);
    setSettingsOpen(true);
  }, []);

  async function handleSeedDemo() {
    try {
      const res = await invokeCore<{ projectId?: string; title?: string }>('sandbox.seedDemo');
      setBanner(`已创建离线示范课题：${res.title ?? '示范课题'}`);
      await bootstrap();
      if (res.projectId) {
        setActiveId(res.projectId);
        void refreshSummary(res.projectId);
      }
      navigateTo({ station: 'desk' });
    } catch (e) {
      setBanner(`创建示范课题失败：${String(e)}`);
    }
  }

  function handleToggleMaximize() {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().toggleMaximize().catch(() => {});
  }

  function toggleCopilot() {
    setPaletteOpen(false);
    setShortcutsOpen(false);
    setActivityOpen(false);
    setCopilotOpen((prev) => {
      const next = !prev;
      if (next && window.innerWidth < 1280) setSidebarCollapsed(true);
      return next;
    });
  }

  useShortcuts([
    { key: '1', ctrl: true, handler: () => navigateTo({ station: 'desk' }) },
    { key: '2', ctrl: true, handler: () => navigateTo({ station: 'discover' }) },
    { key: '3', ctrl: true, handler: () => navigateTo({ station: 'reading' }) },
    { key: '4', ctrl: true, handler: () => navigateTo({ station: 'synthesis' }) },
    { key: '5', ctrl: true, handler: () => navigateTo({ station: 'draft' }) },
    { key: '6', ctrl: true, handler: () => navigateTo({ station: 'review' }) },
    { key: ',', ctrl: true, handler: () => openSettings('models') },
    {
      key: 'k',
      ctrl: true,
      handler: () => {
        setShortcutsOpen(false);
        setActivityOpen(false);
        setSettingsOpen(false);
        setPaletteOpen((v) => !v);
      },
    },
    { key: 'j', ctrl: true, handler: toggleCopilot },
    { key: 'c', ctrl: true, shift: true, handler: toggleCopilot },
    {
      key: '/',
      ctrl: true,
      handler: () => {
        setPaletteOpen(false);
        setActivityOpen(false);
        setShortcutsOpen((v) => !v);
      },
    },
    {
      key: '?',
      allowInInput: false,
      handler: () => {
        setPaletteOpen(false);
        setActivityOpen(false);
        setShortcutsOpen((v) => !v);
      },
    },
    { key: 'b', ctrl: true, handler: () => setSidebarCollapsed((v) => !v) },
    { key: 'd', ctrl: true, shift: true, handler: () => void handleSeedDemo() },
    {
      key: 'r',
      ctrl: true,
      shift: true,
      handler: () => {
        void bootstrap();
        window.dispatchEvent(new CustomEvent('sciark:refresh'));
      },
    },
    { key: 'F11', handler: handleToggleMaximize },
    {
      key: 'Escape',
      when: () => paletteOpen || shortcutsOpen || activityOpen || settingsOpen,
      handler: () => {
        if (paletteOpen) setPaletteOpen(false);
        else if (shortcutsOpen) setShortcutsOpen(false);
        else if (activityOpen) setActivityOpen(false);
        else if (settingsOpen) setSettingsOpen(false);
      },
    },
  ]);

  const fullHeightStation = station === 'reading' || station === 'synthesis' || station === 'draft';

  return (
    <div className="flex flex-col h-screen overflow-hidden bg-[#F8FAFC]">
      <WindowTitleBar
        projects={projects}
        activeProject={activeProject}
        onProjectChange={(id) => {
          setActiveId(id);
          setTarget(null);
        }}
        onNewProject={() => navigateTo({ station: 'desk', openNewProject: true })}
        summary={summary}
        sidebarCollapsed={sidebarCollapsed}
        copilotOpen={copilotOpen}
        onToggleSidebar={() => setSidebarCollapsed((v) => !v)}
        onOpenPalette={() => {
          setShortcutsOpen(false);
          setActivityOpen(false);
          setPaletteOpen(true);
        }}
        onOpenCampus={() => navigateTo({ station: 'discover', mode: 'campus' })}
        onToggleActivity={() => setActivityOpen((v) => !v)}
        onToggleCopilot={toggleCopilot}
        onOpenShortcuts={() => {
          setPaletteOpen(false);
          setActivityOpen(false);
          setShortcutsOpen(true);
        }}
      />

      <div className="flex flex-1 min-h-0 overflow-hidden">
        <Sidebar
          active={station}
          onSelect={(id) => navigateTo({ station: id })}
          summary={summary}
          coreVersion={coreVersion}
          collapsed={sidebarCollapsed}
          onOpenSettings={() => openSettings('models')}
        />

        <main
          className={`flex-1 min-w-0 min-h-0 flex flex-col ${
            fullHeightStation ? 'overflow-hidden' : 'overflow-y-auto'
          }`}
        >
          {banner && (
            <div className="mx-5 mt-3 px-3 py-1.5 rounded-lg bg-[#E0E7FF] text-[#4338CA] text-xs flex justify-between items-center shrink-0">
              <span>{banner}</span>
              <button type="button" className="font-semibold cursor-pointer px-1" onClick={() => setBanner('')}>
                ×
              </button>
            </div>
          )}

          {station === 'desk' && (
            <DeskStation
              project={activeProject}
              summary={summary}
              target={target?.station === 'desk' ? target : null}
              onProjectUpdated={bootstrap}
              onProjectCreated={async (id: string) => {
                await bootstrap();
                setActiveId(id);
              }}
              onSeedDemo={handleSeedDemo}
              onNavigateTarget={navigateTo}
            />
          )}
          {station === 'discover' && (
            <DiscoverStation
              project={activeProject}
              devMode={devMode}
              target={target?.station === 'discover' ? target : null}
              onNavigateTarget={navigateTo}
            />
          )}
          {station === 'reading' && (
            <ReadingStation
              project={activeProject}
              target={target?.station === 'reading' ? target : null}
              onNavigateTarget={navigateTo}
              onLaunchCopilot={launchCopilot}
            />
          )}
          {station === 'synthesis' && (
            <SynthesisStation
              project={activeProject}
              devMode={devMode}
              target={target?.station === 'synthesis' ? target : null}
              onNavigateTarget={navigateTo}
            />
          )}
          {station === 'draft' && (
            <DraftStation
              project={activeProject}
              target={target?.station === 'draft' ? target : null}
              onNavigateTarget={navigateTo}
              onLaunchCopilot={launchCopilot}
            />
          )}
          {station === 'review' && (
            <ReviewStation
              project={activeProject}
              target={target?.station === 'review' ? target : null}
              onNavigateTarget={navigateTo}
              onOpenSettings={openSettings}
            />
          )}
        </main>

        {/* Non-blocking docked Grounded Copilot pane */}
        <AiAssistantDrawer
          open={copilotOpen}
          onClose={() => setCopilotOpen(false)}
          project={activeProject}
          launchRequest={copilotRequest}
          onNavigateTarget={navigateTo}
          onOpenSettings={openSettings}
        />
      </div>

      <ActivityPopover
        open={activityOpen}
        onClose={() => setActivityOpen(false)}
        project={activeProject}
        onOpenSettings={openSettings}
      />

      <CommandPalette
        open={paletteOpen}
        project={activeProject}
        onClose={() => setPaletteOpen(false)}
        onNavigateTarget={navigateTo}
        onOpenSettings={openSettings}
        onToggleCopilot={toggleCopilot}
        onSeedDemo={handleSeedDemo}
        onToggleSidebar={() => setSidebarCollapsed((v) => !v)}
        onOpenShortcuts={() => {
          setPaletteOpen(false);
          setShortcutsOpen(true);
        }}
        onRefresh={() => {
          void bootstrap();
          window.dispatchEvent(new CustomEvent('sciark:refresh'));
        }}
        onToggleMaximize={handleToggleMaximize}
      />

      <ShortcutCheatsheet
        open={shortcutsOpen}
        onClose={() => setShortcutsOpen(false)}
      />

      <SettingsModal
        open={settingsOpen}
        initialTab={settingsTab}
        project={activeProject}
        devMode={devMode}
        onDevModeChange={handleDevModeChange}
        onClose={() => setSettingsOpen(false)}
      />
    </div>
  );
}
