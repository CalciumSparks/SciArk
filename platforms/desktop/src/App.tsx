import { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  invokeCore,
  isTauriRuntime,
  lanApi,
  type BootstrapResult,
  type ProjectSummary,
} from './lib/core';
import { useShortcuts } from './lib/shortcuts';
import { Sidebar, type StationId } from './components/Sidebar';
import { WindowTitleBar } from './components/WindowTitleBar';
import { CommandPalette } from './components/CommandPalette';
import { ShortcutCheatsheet } from './components/ShortcutCheatsheet';
import { AiAssistantDrawer } from './components/AiAssistantDrawer';
import { DeskStation } from './stations/DeskStation';
import { DiscoverStation } from './stations/DiscoverStation';
import { ReadingStation } from './stations/ReadingStation';
import { SynthesisStation } from './stations/SynthesisStation';
import { DraftStation } from './stations/DraftStation';
import { ReviewStation } from './stations/ReviewStation';
import { ToolsStation } from './stations/ToolsStation';

export default function App() {
  const [station, setStation] = useState<StationId>('desk');
  const [projects, setProjects] = useState<ProjectSummary[]>([]);
  const [activeId, setActiveId] = useState<string>('');
  const [coreVersion, setCoreVersion] = useState<string>('');
  const [paletteOpen, setPaletteOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [aiDrawerOpen, setAiDrawerOpen] = useState(false);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [banner, setBanner] = useState('');

  const activeProject = projects.find((p) => p.id === activeId) ?? projects[0] ?? null;

  async function bootstrap() {
    if (!isTauriRuntime()) {
      setBanner('浏览器预览模式（未检测到 Tauri 宿主）：UI 可浏览，核心 RPC 需在 Tauri 桌面窗口中运行。');
      return;
    }
    try {
      const [ver, boot] = await Promise.all([
        invokeCore<{ version: string }>('core.version'),
        invokeCore<BootstrapResult>('app.bootstrap'),
      ]);
      setCoreVersion(ver.version);
      setProjects(boot.projects ?? []);
      if (!activeId && boot.projects?.[0]?.id) {
        setActiveId(boot.projects[0].id);
      }
    } catch (e) {
      setBanner(`初始化 Rust 核心失败：${String(e)}`);
    }
  }

  useEffect(() => {
    void bootstrap();
  }, []);

  useEffect(() => {
    if (isTauriRuntime()) {
      void lanApi.setActiveProject(activeProject?.id ?? null).catch(() => {});
    }
  }, [activeProject?.id]);

  async function handleSeedDemo() {
    try {
      const res = await invokeCore<{ projectId?: string; title?: string }>('sandbox.seedDemo');
      setBanner(`已创建离线示范课题：${res.title ?? '示范课题'}`);
      await bootstrap();
      if (res.projectId) setActiveId(res.projectId);
      setStation('desk');
    } catch (e) {
      setBanner(`创建示范课题失败：${String(e)}`);
    }
  }

  function handleToggleMaximize() {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().toggleMaximize().catch(() => {});
  }

  useShortcuts([
    { key: '1', ctrl: true, handler: () => setStation('desk') },
    { key: '2', ctrl: true, handler: () => setStation('discover') },
    { key: '3', ctrl: true, handler: () => setStation('reading') },
    { key: '4', ctrl: true, handler: () => setStation('synthesis') },
    { key: '5', ctrl: true, handler: () => setStation('draft') },
    { key: '6', ctrl: true, handler: () => setStation('review') },
    { key: '7', ctrl: true, handler: () => setStation('tools') },
    { key: ',', ctrl: true, handler: () => setStation('tools') },
    {
      key: 'k',
      ctrl: true,
      handler: () => {
        setShortcutsOpen(false);
        setAiDrawerOpen(false);
        setPaletteOpen((v) => !v);
      },
    },
    {
      key: 'j',
      ctrl: true,
      handler: () => {
        setPaletteOpen(false);
        setShortcutsOpen(false);
        setAiDrawerOpen((v) => !v);
      },
    },
    {
      key: '/',
      ctrl: true,
      handler: () => {
        setPaletteOpen(false);
        setAiDrawerOpen(false);
        setShortcutsOpen((v) => !v);
      },
    },
    {
      key: '?',
      allowInInput: false,
      handler: () => {
        setPaletteOpen(false);
        setAiDrawerOpen(false);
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
      when: () => paletteOpen || shortcutsOpen || aiDrawerOpen,
      handler: () => {
        if (paletteOpen) setPaletteOpen(false);
        else if (shortcutsOpen) setShortcutsOpen(false);
        else if (aiDrawerOpen) setAiDrawerOpen(false);
      },
    },
  ]);

  return (
    <div className="flex flex-col h-screen overflow-hidden bg-[#F8FAFC]">
      <WindowTitleBar
        station={station}
        projectTitle={activeProject?.title ?? ''}
        coreVersion={coreVersion}
        sidebarCollapsed={sidebarCollapsed}
        onToggleSidebar={() => setSidebarCollapsed((v) => !v)}
        onOpenAiDrawer={() => {
          setPaletteOpen(false);
          setShortcutsOpen(false);
          setAiDrawerOpen((v) => !v);
        }}
        onOpenShortcuts={() => {
          setPaletteOpen(false);
          setAiDrawerOpen(false);
          setShortcutsOpen(true);
        }}
      />

      <div className="flex flex-1 min-h-0 overflow-hidden">
        <Sidebar
          active={station}
          onSelect={setStation}
          projects={projects}
          activeProject={activeProject}
          onProjectChange={setActiveId}
          onNewProject={() => {
            setStation('desk');
            window.setTimeout(() => {
              window.dispatchEvent(new CustomEvent('sciark:new-project'));
            }, 0);
          }}
          onSeedDemo={handleSeedDemo}
          coreVersion={coreVersion}
          collapsed={sidebarCollapsed}
          onOpenPalette={() => {
            setShortcutsOpen(false);
            setPaletteOpen(true);
          }}
          onOpenShortcuts={() => {
            setPaletteOpen(false);
            setShortcutsOpen(true);
          }}
        />

        <main className="flex-1 overflow-y-auto">
          {banner && (
            <div className="mx-6 mt-4 px-3 py-2 rounded-lg bg-[#E0E7FF] text-[#4338CA] text-xs flex justify-between items-center">
              <span>{banner}</span>
              <button type="button" className="font-semibold cursor-pointer" onClick={() => setBanner('')}>×</button>
            </div>
          )}

          {station === 'desk' && (
            <DeskStation
              project={activeProject}
              onProjectUpdated={bootstrap}
              onProjectCreated={async (id: string) => {
                await bootstrap();
                setActiveId(id);
              }}
              onSeedDemo={handleSeedDemo}
            />
          )}
          {station === 'discover' && <DiscoverStation project={activeProject} />}
          {station === 'reading' && <ReadingStation project={activeProject} />}
          {station === 'synthesis' && <SynthesisStation project={activeProject} />}
          {station === 'draft' && <DraftStation project={activeProject} />}
          {station === 'review' && <ReviewStation project={activeProject} />}
          {station === 'tools' && <ToolsStation project={activeProject} />}
        </main>
      </div>

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onNavigate={setStation}
        onSeedDemo={handleSeedDemo}
        onToggleSidebar={() => setSidebarCollapsed((v) => !v)}
        onOpenShortcuts={() => {
          setPaletteOpen(false);
          setShortcutsOpen(true);
        }}
        onRefresh={() => void bootstrap()}
        onToggleMaximize={handleToggleMaximize}
      />

      <ShortcutCheatsheet
        open={shortcutsOpen}
        onClose={() => setShortcutsOpen(false)}
      />

      <AiAssistantDrawer
        open={aiDrawerOpen}
        onClose={() => setAiDrawerOpen(false)}
        project={activeProject}
        onNavigate={setStation}
      />
    </div>
  );
}
