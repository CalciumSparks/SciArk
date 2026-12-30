import { useEffect, useState } from 'react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import logoUrl from '../sciark-logo.svg';
import { isTauriRuntime } from '../lib/core';
import { NAV_GROUPS, type StationId } from './Sidebar';

function findStationMeta(station: StationId): { code: string; label: string } {
  for (const group of NAV_GROUPS) {
    const found = group.items.find((it) => it.id === station);
    if (found) return { code: found.code, label: found.label };
  }
  return { code: '01', label: '案头' };
}

export function WindowTitleBar({
  station,
  projectTitle,
  coreVersion,
  sidebarCollapsed,
  onToggleSidebar,
  onOpenAiDrawer,
  onOpenShortcuts,
}: {
  station: StationId;
  projectTitle: string;
  coreVersion: string;
  sidebarCollapsed: boolean;
  onToggleSidebar: () => void;
  onOpenAiDrawer: () => void;
  onOpenShortcuts: () => void;
}) {
  const [maximized, setMaximized] = useState(false);
  const meta = findStationMeta(station);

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
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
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
    <header className="h-10 shrink-0 select-none flex items-stretch border-b border-[#E2E8F0]">
      {/* Left brand segment seamlessly aligned with Sidebar */}
      <div
        className={`${
          sidebarCollapsed ? 'w-14 justify-center px-1' : 'w-60 justify-between px-3.5'
        } shrink-0 bg-[#F1F5F9] border-r border-[#E2E8F0] flex items-center gap-2 transition-[width] duration-150`}
      >
        <div
          data-tauri-drag-region
          className={`flex items-center gap-2.5 min-w-0 ${sidebarCollapsed ? '' : 'flex-1 h-full'}`}
        >
          <img src={logoUrl} alt="SciArk" className="w-6 h-6 rounded-md pointer-events-none shrink-0" />
          {!sidebarCollapsed && (
            <>
              <span className="text-[13px] font-bold text-[#0F172A] tracking-tight pointer-events-none">
                智研方舟
              </span>
              <span className="text-[11px] font-mono-code text-[#64748B] pointer-events-none">
                SciArk
              </span>
            </>
          )}
        </div>

        {!sidebarCollapsed && (
          <button
            type="button"
            aria-label="切换侧边栏"
            title="折叠侧边栏 (Ctrl+B)"
            onClick={onToggleSidebar}
            className="w-6 h-6 rounded flex items-center justify-center text-[#64748B] hover:bg-[#E2E8F0] hover:text-[#0F172A] cursor-pointer shrink-0"
          >
            <svg viewBox="0 0 16 16" className="w-3.5 h-3.5" fill="none" stroke="currentColor" strokeWidth={1.5}>
              <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
              <path d="M 6 2.5 V 13.5" />
            </svg>
          </button>
        )}
      </div>

      {/* Right draggable workspace header + custom window controls */}
      <div className="flex-1 min-w-0 bg-[#F8FAFC] flex items-stretch justify-between">
        <div className="flex-1 min-w-0 px-3 flex items-center gap-2">
          {sidebarCollapsed && (
            <button
              type="button"
              aria-label="切换侧边栏"
              title="展开侧边栏 (Ctrl+B)"
              onClick={onToggleSidebar}
              className="w-6 h-6 rounded flex items-center justify-center text-[#64748B] hover:bg-[#E2E8F0] hover:text-[#0F172A] cursor-pointer shrink-0"
            >
              <svg viewBox="0 0 16 16" className="w-3.5 h-3.5" fill="none" stroke="currentColor" strokeWidth={1.5}>
                <rect x="2" y="2.5" width="12" height="11" rx="1.5" />
                <path d="M 6 2.5 V 13.5" />
              </svg>
            </button>
          )}
          <div data-tauri-drag-region className="flex-1 min-w-0 h-full flex items-center gap-2">
            <span className="text-[11px] font-mono-code font-semibold px-1.5 py-0.5 rounded bg-[#CCFBF1] text-[#0F766E] pointer-events-none shrink-0">
              {meta.code} {meta.label}
            </span>
            <span className="text-[#CBD5E1] pointer-events-none">·</span>
            <span className="text-xs text-[#64748B] truncate pointer-events-none">
              {projectTitle || `Meridian Studio 3.0${coreVersion ? ` · v${coreVersion}` : ''}`}
            </span>
          </div>
        </div>

        <div className="flex items-stretch shrink-0">
          <button
            type="button"
            aria-label="AI 科研助手"
            title="AI 科研助手 (Ctrl+J)"
            onClick={onOpenAiDrawer}
            className="px-2.5 my-1.5 mr-1 rounded-md border border-[#C7D2FE] bg-[#EEF2FF] text-[#4338CA] text-[11px] font-semibold flex items-center gap-1 hover:bg-[#E0E7FF] transition-colors cursor-pointer"
          >
            <span>AI 助手</span>
          </button>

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
            className="w-11 flex items-center justify-center text-[#475569] hover:bg-[#E2E8F0]/80 hover:text-[#0F172A] transition-colors cursor-pointer"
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
            className="w-11 flex items-center justify-center text-[#475569] hover:bg-[#E2E8F0]/80 hover:text-[#0F172A] transition-colors cursor-pointer"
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
            className="w-11 flex items-center justify-center text-[#475569] hover:bg-[#DC2626] hover:text-white transition-colors cursor-pointer"
          >
            <svg viewBox="0 0 12 12" className="w-3 h-3" fill="none" stroke="currentColor" strokeWidth={1.3}>
              <path d="M 2.5 2.5 L 9.5 9.5 M 9.5 2.5 L 2.5 9.5" strokeLinecap="round" />
            </svg>
          </button>
        </div>
      </div>
    </header>
  );
}
