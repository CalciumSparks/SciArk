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
}: {
  station: StationId;
  projectTitle: string;
  coreVersion: string;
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
        data-tauri-drag-region
        className="w-60 shrink-0 bg-[#F1F5F9] border-r border-[#E2E8F0] px-3.5 flex items-center gap-2.5"
      >
        <img src={logoUrl} alt="SciArk" className="w-6 h-6 rounded-md pointer-events-none" />
        <span className="text-[13px] font-bold text-[#0F172A] tracking-tight pointer-events-none">
          智研方舟
        </span>
        <span className="text-[11px] font-mono-code text-[#64748B] pointer-events-none">
          SciArk
        </span>
      </div>

      {/* Right draggable workspace header + custom window controls */}
      <div className="flex-1 min-w-0 bg-[#F8FAFC] flex items-stretch justify-between">
        <div
          data-tauri-drag-region
          className="flex-1 min-w-0 px-4 flex items-center gap-2"
        >
          <span className="text-[11px] font-mono-code font-semibold px-1.5 py-0.5 rounded bg-[#CCFBF1] text-[#0F766E] pointer-events-none shrink-0">
            {meta.code} {meta.label}
          </span>
          <span className="text-[#CBD5E1] pointer-events-none">·</span>
          <span className="text-xs text-[#64748B] truncate pointer-events-none">
            {projectTitle || `Meridian Studio 3.0${coreVersion ? ` · v${coreVersion}` : ''}`}
          </span>
        </div>

        <div className="flex items-stretch shrink-0">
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
            title={maximized ? '还原' : '最大化'}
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
