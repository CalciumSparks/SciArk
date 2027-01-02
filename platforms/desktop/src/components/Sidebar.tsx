import { SciArkIcon } from './SciArkIcon';
import { STATION_SHORTCUTS } from '../lib/shortcuts';
import type { StationId, WorkbenchSummary } from '../lib/workbench';

export type { StationId };

interface NavItem {
  id: StationId;
  code: string;
  label: string;
  icon: string;
}

interface NavGroup {
  heading: string;
  items: NavItem[];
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
    ],
  },
];

function badgeFor(id: StationId, s: WorkbenchSummary): { text: string; tone: string } | null {
  switch (id) {
    case 'desk':
      return s.dueCards > 0
        ? { text: String(s.dueCards), tone: 'bg-[#FEF3C7] text-[#92400E]' }
        : s.openPlans > 0
          ? { text: String(s.openPlans), tone: 'bg-[#E2E8F0] text-[#475569]' }
          : null;
    case 'reading':
      return s.papers > 0
        ? { text: String(s.papers), tone: s.staleEvidence > 0 ? 'bg-[#FEE2E2] text-[#B91C1C]' : 'bg-[#E2E8F0] text-[#475569]' }
        : null;
    case 'synthesis':
      return s.pendingClaims + s.conflicts > 0
        ? { text: String(s.pendingClaims + s.conflicts), tone: 'bg-[#FEF3C7] text-[#92400E]' }
        : null;
    case 'draft':
      return s.pendingSuggestions > 0
        ? { text: String(s.pendingSuggestions), tone: 'bg-[#E0E7FF] text-[#4338CA]' }
        : null;
    case 'review':
      return s.openFindings > 0
        ? {
            text: String(s.openFindings),
            tone: s.highFindings > 0 ? 'bg-[#FEE2E2] text-[#B91C1C]' : 'bg-[#FEF3C7] text-[#92400E]',
          }
        : null;
    default:
      return null;
  }
}

export function Sidebar({
  active,
  onSelect,
  summary,
  coreVersion,
  collapsed,
  onOpenSettings,
}: {
  active: StationId;
  onSelect: (id: StationId) => void;
  summary: WorkbenchSummary;
  coreVersion: string;
  collapsed: boolean;
  onOpenSettings: () => void;
}) {
  return (
    <aside
      className={`${
        collapsed ? 'w-[54px]' : 'w-[196px]'
      } shrink-0 bg-[#F1F5F9] border-r border-[#E2E8F0] flex flex-col h-full select-none transition-[width] duration-150`}
    >
      <nav className={`flex-1 overflow-y-auto ${collapsed ? 'px-1.5 py-2.5 space-y-2' : 'px-2.5 py-3 space-y-4'}`}>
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
                const badge = badgeFor(item.id, summary);
                return (
                  <button
                    key={item.id}
                    type="button"
                    title={`${item.code} ${item.label} (${shortcut})`}
                    onClick={() => onSelect(item.id)}
                    className={`relative w-full flex items-center ${
                      collapsed ? 'justify-center px-0 py-2.5' : 'gap-2 px-2.5 py-2'
                    } rounded-lg text-[13px] transition-colors cursor-pointer ${
                      isActive
                        ? 'bg-[#CCFBF1] text-[#0F766E] font-semibold'
                        : 'text-[#334155] hover:bg-[#E2E8F0]/70'
                    }`}
                  >
                    {isActive && (
                      <span className="absolute left-0 top-1.5 bottom-1.5 w-[3px] rounded-r bg-[#0D9488]" />
                    )}
                    <SciArkIcon name={item.icon} className="w-[18px] h-[18px] shrink-0" />
                    {!collapsed && (
                      <>
                        <span className="font-mono-code text-[10.5px] text-[#D97706]">{item.code}</span>
                        <span className="truncate">{item.label}</span>
                        {badge ? (
                          <span
                            className={`ml-auto px-1.5 py-0 rounded-full font-mono-code text-[10px] font-semibold shrink-0 ${badge.tone}`}
                          >
                            {badge.text}
                          </span>
                        ) : (
                          <span className="ml-auto font-mono-code text-[10px] text-[#94A3B8] shrink-0">
                            {shortcut.replace('Ctrl+', '^')}
                          </span>
                        )}
                      </>
                    )}
                    {collapsed && badge && (
                      <span className="absolute top-1 right-1 w-2 h-2 rounded-full bg-[#D97706]" />
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </nav>

      {/* Separated utility entry: Settings & Runtime */}
      <div className={`${collapsed ? 'p-1.5' : 'p-2.5'} border-t border-[#E2E8F0] space-y-1.5`}>
        <button
          type="button"
          title="设置与运行时（模型、密钥、计算、同步、MCP、备份）(Ctrl+,)"
          onClick={onOpenSettings}
          className={`w-full flex items-center ${
            collapsed ? 'justify-center px-0 py-2' : 'gap-2 px-2.5 py-2'
          } rounded-lg text-xs font-medium text-[#334155] hover:bg-white hover:text-[#0F172A] border border-transparent hover:border-[#CBD5E1] transition-colors cursor-pointer`}
        >
          <SciArkIcon name="sliders" className="w-4 h-4 shrink-0 text-[#64748B]" />
          {!collapsed && (
            <>
              <span className="truncate">设置与运行时</span>
              <kbd className="kbd-hint ml-auto">^,</kbd>
            </>
          )}
        </button>

        {!collapsed && (
          <div className="px-2 pt-0.5 flex items-center justify-between text-[10.5px] text-[#64748B]">
            <span className="flex items-center gap-1.5">
              <span className="w-1.5 h-1.5 rounded-full bg-[#059669]" />
              本机私有库
            </span>
            <span className="font-mono-code">v{coreVersion || '—'}</span>
          </div>
        )}
      </div>
    </aside>
  );
}
