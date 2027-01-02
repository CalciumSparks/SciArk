import { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import logoUrl from '../sciark-logo.svg';
import { isTauriRuntime, type ProjectSummary } from '../lib/core';
import type { WorkbenchSummary } from '../lib/workbench';
import { SciArkIcon } from './SciArkIcon';

export function WindowTitleBar({
  projects,
  activeProject,
  onProjectChange,
  onNewProject,
  summary,
  sidebarCollapsed,
  copilotOpen,
  onToggleSidebar,
  onOpenPalette,
  onOpenCampus,
  onToggleActivity,
  onToggleCopilot,
  onOpenShortcuts,
}: {
  projects: ProjectSummary[];
  activeProject: ProjectSummary | null;
  onProjectChange: (id: string) => void;
  onNewProject: () => void;
  summary: WorkbenchSummary;
  sidebarCollapsed: boolean;
  copilotOpen: boolean;
  onToggleSidebar: () => void;
  onOpenPalette: () => void;
  onOpenCampus: () => void;
  onToggleActivity: () => void;
  onToggleCopilot: () => void;
  onOpenShortcuts: () => void;
}) {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void win
      .isMaximized()
      .then((value) => {
        if (!disposed) setMaximized(value);
      })
      .catch(() => {});

    void win
      .onResized(() => {
        void win
          .isMaximized()
          .then((value) => {
            if (!disposed) setMaximized(value);
          })
          .catch(() => {});
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {});

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  function handleMinimize() {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().minimize().catch(() => {});
  }

  function handleToggleMaximize() {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    void win
      .toggleMaximize()
      .then(() => win.isMaximized())
      .then((value) => setMaximized(value))
      .catch(() => {});
  }

  function handleClose() {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().close().catch(() => {});
  }

  return (
    <header className="h-10 shrink-0 select-none flex items-stretch border-b border-[#E2E8F0] bg-[#F8FAFC]">
      {/* Left brand + sidebar toggle */}
      <div className="flex items-center gap-1.5 pl-2.5 pr-2 shrink-0 border-r border-[#E2E8F0] bg-[#F1F5F9]">
        <div data-tauri-drag-region className="flex items-center gap-2 pr-1">
          <img src={logoUrl} alt="SciArk" className="w-5 h-5 rounded pointer-events-none shrink-0" />
          <span className="text-[12.5px] font-bold text-[#0F172A] tracking-tight pointer-events-none hidden sm:inline">
            智研方舟
          </span>
        </div>
        <button
          type="button"
          aria-label="切换侧边栏"
          title="折叠/展开航线导轨 (Ctrl+B)"
          onClick={onToggleSidebar}
          className="w-6 h-6 rounded flex items-center justify-center text-[#64748B] hover:bg-[#E2E8F0] hover:text-[#0F172A] cursor-pointer shrink-0"
        >
          <svg viewBox="0 0 16 16" className="w-3.5 h-3.5" fill="none" stroke="currentColor" strokeWidth={1.5}>
            <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
            <path d={sidebarCollapsed ? 'M 5.5 2.5 V 13.5' : 'M 6.5 2.5 V 13.5'} />
          </svg>
        </button>
      </div>

      {/* Global project switcher */}
      <div className="flex items-center gap-1.5 px-2.5 shrink-0 max-w-[240px]">
        <select
          aria-label="切换当前课题"
          className="h-7 max-w-[210px] rounded-md border border-[#E2E8F0] bg-white px-2 text-xs font-medium text-[#0F172A] outline-none hover:border-[#CBD5E1] focus:border-[#0D9488] cursor-pointer truncate"
          value={activeProject?.id ?? ''}
          onChange={(e) => {
            if (e.target.value === '__new__') {
              onNewProject();
            } else {
              onProjectChange(e.target.value);
            }
          }}
        >
          {projects.length === 0 && <option value="">暂无课题</option>}
          {projects.map((p) => (
            <option key={p.id} value={p.id}>
              {p.title}
            </option>
          ))}
          <option value="__new__">+ 新建空白课题…</option>
        </select>
      </div>

      {/* Center drag region + global search / command bar */}
      <div data-tauri-drag-region className="flex-1 min-w-0 flex items-center justify-center px-2">
        <button
          type="button"
          onClick={onOpenPalette}
          title="全局检索文献、证据卡、章节、笔记或命令 (Ctrl+K)"
          className="h-7 w-full max-w-[400px] rounded-lg border border-[#CBD5E1] bg-white hover:border-[#0D9488] px-2.5 flex items-center gap-2 text-xs text-[#64748B] transition-colors cursor-pointer"
        >
          <SciArkIcon name="search" className="w-3.5 h-3.5 shrink-0 text-[#94A3B8]" />
          <span className="truncate flex-1 text-left">搜文献、证据、章节或命令…</span>
          <kbd className="kbd-hint shrink-0">Ctrl+K</kbd>
        </button>
      </div>

      {/* Right status pills + Copilot toggle + window controls */}
      <div className="flex items-stretch shrink-0">
        <div className="flex items-center gap-1 pr-1.5">
          <button
            type="button"
            onClick={onOpenCampus}
            title={summary.campusSignedIn ? '校园网会话已登录（点击管理）' : '打开高校校园网接入'}
            className={`h-7 px-2 rounded-md border text-[11px] font-medium flex items-center gap-1.5 cursor-pointer transition-colors ${
              summary.campusSignedIn
                ? 'border-[#A7F3D0] bg-[#ECFDF5] text-[#047857]'
                : 'border-[#E2E8F0] bg-white text-[#64748B] hover:border-[#CBD5E1] hover:text-[#0F172A]'
            }`}
          >
            <span
              className={`w-1.5 h-1.5 rounded-full ${
                summary.campusSignedIn ? 'bg-[#059669]' : 'bg-[#94A3B8]'
              }`}
            />
            <span className="hidden md:inline">{summary.campusSignedIn ? '校园已登录' : '校园网'}</span>
          </button>

          <button
            type="button"
            onClick={onToggleActivity}
            title="后台活动、任务与索引同步"
            className="h-7 px-2 rounded-md border border-[#E2E8F0] bg-white text-[#475569] hover:border-[#CBD5E1] hover:text-[#0F172A] text-[11px] font-medium flex items-center gap-1 cursor-pointer"
          >
            <SciArkIcon name="history" className="w-3.5 h-3.5" />
            {summary.runningJobs > 0 ? (
              <span className="px-1 rounded-full bg-[#FEF3C7] text-[#92400E] font-mono-code text-[10px]">
                {summary.runningJobs}
              </span>
            ) : (
              <span className="hidden lg:inline">活动</span>
            )}
          </button>

          <button
            type="button"
            aria-label="证据 Copilot"
            title="展开/收起右侧停靠式 Copilot (Ctrl+J / Ctrl+Shift+C)"
            onClick={onToggleCopilot}
            className={`h-7 px-2.5 rounded-md border text-[11px] font-semibold flex items-center gap-1.5 transition-colors cursor-pointer ${
              copilotOpen
                ? 'border-[#6366F1] bg-[#6366F1] text-white'
                : 'border-[#C7D2FE] bg-[#EEF2FF] text-[#4338CA] hover:bg-[#E0E7FF]'
            }`}
          >
            <SciArkIcon name="sparkle" className="w-3.5 h-3.5" />
            <span>Copilot</span>
          </button>
        </div>

        <button
          type="button"
          aria-label="快捷键一览"
          title="快捷键一览 (Ctrl+/)"
          onClick={onOpenShortcuts}
          className="w-9 flex items-center justify-center text-[#64748B] hover:bg-[#E2E8F0]/80 hover:text-[#0F172A] transition-colors cursor-pointer"
        >
          <svg viewBox="0 0 14 14" className="w-3.5 h-3.5" fill="none" stroke="currentColor" strokeWidth={1.3}>
            <circle cx="7" cy="7" r="5.5" />
            <path d="M 5.4 5.4 C 5.4 4.5 6.1 4 7 4 C 7.9 4 8.6 4.5 8.6 5.3 C 8.6 6.2 7.5 6.5 7.2 7.2 V 7.8" strokeLinecap="round" />
            <circle cx="7" cy="9.9" r="0.4" fill="currentColor" stroke="none" />
          </svg>
        </button>

        <button
          type="button"
          aria-label="最小化"
          title="最小化"
          onClick={handleMinimize}
          className="w-10 flex items-center justify-center text-[#475569] hover:bg-[#E2E8F0]/80 hover:text-[#0F172A] transition-colors cursor-pointer"
        >
          <svg viewBox="0 0 12 12" className="w-3 h-3" fill="none" stroke="currentColor" strokeWidth={1.2}>
            <path d="M 1.5 6 H 10.5" strokeLinecap="round" />
          </svg>
        </button>

        <button
          type="button"
          aria-label={maximized ? '还原' : '最大化'}
          title={maximized ? '还原 (F11)' : '最大化 (F11)'}
          onClick={handleToggleMaximize}
          className="w-10 flex items-center justify-center text-[#475569] hover:bg-[#E2E8F0]/80 hover:text-[#0F172A] transition-colors cursor-pointer"
        >
          {maximized ? (
            <svg viewBox="0 0 12 12" className="w-3 h-3" fill="none" stroke="currentColor" strokeWidth={1.2}>
              <path d="M 3.5 4 V 2.2 C 3.5 1.8 3.8 1.5 4.2 1.5 H 9.8 C 10.2 1.5 10.5 1.8 10.5 2.2 V 7.8 C 10.5 8.2 10.2 8.5 9.8 8.5 H 8" />
              <rect x="1.5" y="3.8" width="6.7" height="6.7" rx="0.8" />
            </svg>
          ) : (
            <svg viewBox="0 0 12 12" className="w-3 h-3" fill="none" stroke="currentColor" strokeWidth={1.2}>
              <rect x="2" y="2" width="8" height="8" rx="1" />
            </svg>
          )}
        </button>

        <button
          type="button"
          aria-label="关闭"
          title="关闭"
          onClick={handleClose}
          className="w-10 flex items-center justify-center text-[#475569] hover:bg-[#DC2626] hover:text-white transition-colors cursor-pointer"
        >
          <svg viewBox="0 0 12 12" className="w-3 h-3" fill="none" stroke="currentColor" strokeWidth={1.3}>
            <path d="M 2.5 2.5 L 9.5 9.5 M 9.5 2.5 L 2.5 9.5" strokeLinecap="round" />
          </svg>
        </button>
      </div>
    </header>
  );
}
