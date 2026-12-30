import { SciArkIcon } from './SciArkIcon';
import { STATION_SHORTCUTS } from '../lib/shortcuts';
import type { ProjectSummary } from '../lib/core';

export type StationId = 'desk' | 'discover' | 'reading' | 'synthesis' | 'draft' | 'review' | 'tools';

interface NavGroup {
  heading: string;
  items: Array<{ id: StationId; code: string; label: string; icon: string }>;
}

export const NAV_GROUPS: NavGroup[] = [
  {
    heading: '一 · 选题与文献',
    items: [
      { id: 'desk', code: '01', label: '案头', icon: 'compass' },
      { id: 'discover', code: '02', label: '发现', icon: 'search' },
      { id: 'reading', code: '03', label: '研读', icon: 'book' },
    ],
  },
  {
    heading: '二 · 综合与成稿',
    items: [
      { id: 'synthesis', code: '04', label: '综合', icon: 'network' },
      { id: 'draft', code: '05', label: '成稿', icon: 'pen' },
    ],
  },
  {
    heading: '三 · 复核与交付',
    items: [
      { id: 'review', code: '06', label: '复核', icon: 'review' },
      { id: 'tools', code: '工具', label: '模型与技能', icon: 'sliders' },
    ],
  },
];

export function Sidebar({
  active,
  onSelect,
  projects,
  activeProject,
  onProjectChange,
  onNewProject,
  onSeedDemo,
  coreVersion,
  onOpenPalette,
  onOpenShortcuts,
  collapsed,
}: {
  active: StationId;
  onSelect: (id: StationId) => void;
  projects: ProjectSummary[];
  activeProject: ProjectSummary | null;
  onProjectChange: (id: string) => void;
  onNewProject: () => void;
  onSeedDemo: () => void;
  coreVersion: string;
  onOpenPalette: () => void;
  onOpenShortcuts: () => void;
  collapsed: boolean;
}) {
  return (
    <aside
      className={`${
        collapsed ? 'w-14' : 'w-60'
      } shrink-0 bg-[#F1F5F9] border-r border-[#E2E8F0] flex flex-col h-full select-none transition-[width] duration-150`}
    >
      {!collapsed && (
        <div className="px-3 pt-3 pb-2.5 space-y-2 border-b border-[#E2E8F0]">
          <div className="flex items-center justify-between px-1">
            <label className="text-[11px] font-semibold tracking-wider text-[#64748B]">
              当前课题 ({projects.length})
            </label>
            <button
              type="button"
              className="text-[11px] font-semibold text-[#0F766E] hover:underline cursor-pointer"
              onClick={onNewProject}
            >
              + 新建
            </button>
          </div>
          <select
            className="input-field text-xs py-1.5"
            value={activeProject?.id ?? ''}
            onChange={(e) => onProjectChange(e.target.value)}
          >
            {projects.length === 0 && <option value="">暂无课题</option>}
            {projects.map((p) => (
              <option key={p.id} value={p.id}>
                {p.title}
              </option>
            ))}
          </select>
          <button
            type="button"
            title="创建离线示范课题 (Ctrl+Shift+D)"
            className="w-full btn-secondary text-xs py-1.5 flex items-center justify-center gap-1.5"
            onClick={onSeedDemo}
          >
            <SciArkIcon name="sparkle" className="w-3.5 h-3.5 text-[#6366F1]" />
            创建离线示范课题
          </button>
        </div>
      )}

      <nav className={`flex-1 overflow-y-auto ${collapsed ? 'px-1.5 py-2 space-y-1.5' : 'px-3 py-3 space-y-4'}`}>
        {NAV_GROUPS.map((group) => (
          <div key={group.heading}>
            {!collapsed && (
              <div className="px-2 pb-1.5 text-[10px] font-semibold tracking-wider text-[#64748B]">
                {group.heading}
              </div>
            )}
            <div className="space-y-0.5">
              {group.items.map((item) => {
                const isActive = active === item.id;
                const shortcut = STATION_SHORTCUTS[item.id];
                return (
                  <button
                    key={item.id}
                    type="button"
                    title={`${item.code} ${item.label} (${shortcut})`}
                    onClick={() => onSelect(item.id)}
                    className={`w-full flex items-center ${
                      collapsed ? 'justify-center px-0 py-2.5' : 'gap-2.5 px-2.5 py-2'
                    } rounded-lg text-sm transition-colors cursor-pointer ${
                      isActive
                        ? 'bg-[#CCFBF1] text-[#0F766E] font-semibold border-l-[3px] border-[#0D9488]'
                        : 'text-[#334155] hover:bg-[#E2E8F0]/60'
                    }`}
                  >
                    <SciArkIcon name={item.icon} className="w-4 h-4 shrink-0" />
                    {!collapsed && (
                      <>
                        <span className="font-mono-code text-[11px] text-[#D97706]">{item.code}</span>
                        <span className="truncate">{item.label}</span>
                        <span className="ml-auto font-mono-code text-[10px] text-[#94A3B8] shrink-0">
                          {shortcut}
                        </span>
                      </>
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </nav>

      <div className={`${collapsed ? 'p-1.5 space-y-1.5' : 'p-3 space-y-1.5'} border-t border-[#E2E8F0]`}>
        <button
          type="button"
          title="命令面板 (Ctrl+K)"
          onClick={onOpenPalette}
          className={`w-full flex items-center ${
            collapsed ? 'justify-center px-0 py-1.5' : 'justify-between px-2.5 py-1.5'
          } rounded-lg bg-white border border-[#CBD5E1] text-xs text-[#64748B] hover:border-[#0D9488] cursor-pointer`}
        >
          <span className="flex items-center gap-1.5">
            <SciArkIcon name="search" className="w-3.5 h-3.5" />
            {!collapsed && '命令面板'}
          </span>
          {!collapsed && <kbd className="kbd-hint">Ctrl+K</kbd>}
        </button>

        {!collapsed && (
          <>
            <button
              type="button"
              title="快捷键一览 (Ctrl+/)"
              onClick={onOpenShortcuts}
              className="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg bg-white border border-[#E2E8F0] text-xs text-[#64748B] hover:border-[#0D9488] cursor-pointer"
            >
              <span>快捷键一览</span>
              <kbd className="kbd-hint">Ctrl+/</kbd>
            </button>
            <div className="text-[11px] text-[#64748B] px-1 pt-0.5 flex justify-between">
              <span>本地 SQLite</span>
              <span className="font-mono-code">v{coreVersion || '—'}</span>
            </div>
          </>
        )}
      </div>
    </aside>
  );
}
