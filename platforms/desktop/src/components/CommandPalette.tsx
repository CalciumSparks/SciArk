import { useEffect, useState } from 'react';
import { STATION_SHORTCUTS } from '../lib/shortcuts';
import { NAV_GROUPS, type StationId } from './Sidebar';

interface CommandAction {
  id: string;
  label: string;
  hint: string;
  shortcut: string;
  run: () => void;
}

export function CommandPalette({
  open,
  onClose,
  onNavigate,
  onSeedDemo,
  onToggleSidebar,
  onOpenShortcuts,
  onRefresh,
  onToggleMaximize,
}: {
  open: boolean;
  onClose: () => void;
  onNavigate: (id: StationId) => void;
  onSeedDemo: () => void;
  onToggleSidebar: () => void;
  onOpenShortcuts: () => void;
  onRefresh: () => void;
  onToggleMaximize: () => void;
}) {
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);

  useEffect(() => {
    if (open) {
      setQuery('');
      setActiveIndex(0);
    }
  }, [open]);

  const actions: CommandAction[] = [
    ...NAV_GROUPS.flatMap((g) =>
      g.items.map((it) => ({
        id: it.id,
        label: `前往 ${it.code} ${it.label}`,
        hint: g.heading,
        shortcut: STATION_SHORTCUTS[it.id],
        run: () => onNavigate(it.id),
      })),
    ),
    {
      id: 'seed-demo',
      label: '创建离线示范课题 (sandbox.seedDemo)',
      hint: '零联网体验六站闭环',
      shortcut: 'Ctrl+Shift+D',
      run: onSeedDemo,
    },
    {
      id: 'toggle-sidebar',
      label: '折叠 / 展开左侧导航栏',
      hint: '界面布局',
      shortcut: 'Ctrl+B',
      run: onToggleSidebar,
    },
    {
      id: 'shortcuts',
      label: '打开快捷键一览表',
      hint: '帮助',
      shortcut: 'Ctrl+/',
      run: onOpenShortcuts,
    },
    {
      id: 'refresh',
      label: '刷新课题与核心数据',
      hint: '全局操作',
      shortcut: 'Ctrl+Shift+R',
      run: onRefresh,
    },
    {
      id: 'toggle-max',
      label: '最大化 / 还原主窗口',
      hint: '窗口',
      shortcut: 'F11',
      run: onToggleMaximize,
    },
  ].filter((a) => {
    const q = query.trim().toLowerCase();
    if (!q) return true;
    return (
      a.label.toLowerCase().includes(q) ||
      a.hint.toLowerCase().includes(q) ||
      a.shortcut.toLowerCase().includes(q)
    );
  });

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  if (!open) return null;

  const clampedIdx = actions.length > 0 ? Math.min(activeIndex, actions.length - 1) : 0;

  function handleInputKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (actions.length > 0) setActiveIndex((i) => (i + 1) % actions.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (actions.length > 0) setActiveIndex((i) => (i - 1 + actions.length) % actions.length);
    } else if (e.key === 'Enter' && actions[clampedIdx]) {
      e.preventDefault();
      actions[clampedIdx].run();
      onClose();
    }
  }

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/50 flex items-start justify-center pt-20"
      onClick={onClose}
    >
      <div
        className="w-full max-w-lg bg-white rounded-2xl border border-[#CBD5E1] shadow-xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="p-3 border-b border-[#E2E8F0]">
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleInputKeyDown}
            placeholder="输入站点、命令或快捷键…（↑↓ 选择，Enter 执行）"
            className="input-field"
          />
        </div>
        <div className="max-h-80 overflow-y-auto p-2 space-y-1">
          {actions.map((action, idx) => (
            <button
              key={action.id}
              type="button"
              onMouseEnter={() => setActiveIndex(idx)}
              className={`w-full flex items-center justify-between gap-3 px-3 py-2 rounded-lg text-sm text-left cursor-pointer ${
                idx === clampedIdx ? 'bg-[#CCFBF1]/70 text-[#0F766E]' : 'hover:bg-[#F1F5F9]'
              }`}
              onClick={() => {
                action.run();
                onClose();
              }}
            >
              <div className="min-w-0">
                <div className="font-medium text-[#0F172A] truncate">{action.label}</div>
                <div className="text-[11px] text-[#64748B]">{action.hint}</div>
              </div>
              <kbd className="kbd-hint shrink-0">{action.shortcut}</kbd>
            </button>
          ))}
          {actions.length === 0 && (
            <div className="px-3 py-6 text-center text-sm text-[#64748B]">无匹配命令</div>
          )}
        </div>
      </div>
    </div>
  );
}
