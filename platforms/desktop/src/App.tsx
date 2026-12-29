import { useEffect, useState } from 'react';
import { invokeCore, isTauriRuntime, type BootstrapResult, type ProjectSummary } from './lib/core';
import { Sidebar, type StationId } from './components/Sidebar';
import { WindowTitleBar } from './components/WindowTitleBar';
import { CommandPalette } from './components/CommandPalette';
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
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setPaletteOpen((v) => !v);
      }
      if (e.key === 'Escape') {
        setPaletteOpen(false);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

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

  return (
    <div className="flex flex-col h-screen overflow-hidden bg-[#F8FAFC]">
      <WindowTitleBar
        station={station}
        projectTitle={activeProject?.title ?? ''}
        coreVersion={coreVersion}
      />

      <div className="flex flex-1 min-h-0 overflow-hidden">
        <Sidebar
          active={station}
          onSelect={setStation}
          projects={projects}
          activeProject={activeProject}
          onProjectChange={setActiveId}
          onSeedDemo={handleSeedDemo}
          coreVersion={coreVersion}
          onOpenPalette={() => setPaletteOpen(true)}
        />

        <main className="flex-1 overflow-y-auto">
          {banner && (
            <div className="mx-6 mt-4 px-3 py-2 rounded-lg bg-[#E0E7FF] text-[#4338CA] text-xs flex justify-between items-center">
              <span>{banner}</span>
              <button type="button" className="font-semibold cursor-pointer" onClick={() => setBanner('')}>×</button>
            </div>
          )}

          {station === 'desk' && (
            <DeskStation project={activeProject} onProjectUpdated={bootstrap} onSeedDemo={handleSeedDemo} />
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
      />
    </div>
  );
}
