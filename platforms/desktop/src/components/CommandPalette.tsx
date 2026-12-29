import { useEffect, useState } from 'react';
import { NAV_GROUPS, type StationId } from './Sidebar';

export function CommandPalette({
  open,
  onClose,
  onNavigate,
  onSeedDemo,
}: {
  open: boolean;
  onClose: () => void;
  onNavigate: (id: StationId) => void;
  onSeedDemo: () => void;
}) {
  const [query, setQuery] = useState('');

  useEffect(() => {
    if (open) setQuery('');
  }, [open]);

  if (!open) return null;

  const actions = [
    ...NAV_GROUPS.flatMap((g) =>
      g.items.map((it) => ({
        id: it.id,
        label: `前往 ${it.code} ${it.label}`,
        hint: g.heading,
        run: () => onNavigate(it.id),
      })),
    ),
    {
      id: 'seed-demo',
      label: '创建离线示范课题 (sandbox.seedDemo)',
      hint: '零联网体验六站闭环',
      run: onSeedDemo,
    },
  ].filter((a) => !query.trim() || a.label.toLowerCase().includes(query.trim().toLowerCase()));

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/50 flex items-start justify-center pt-24"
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
            placeholder="输入站点或操作名称…"
            className="input-field"
          />
        </div>
        <div className="max-h-72 overflow-y-auto p-2 space-y-1">
          {actions.map((action) => (
            <button
              key={action.id}
              type="button"
              className="w-full flex items-center justify-between px-3 py-2 rounded-lg text-sm text-left hover:bg-[#F1F5F9] cursor-pointer"
              onClick={() => {
                action.run();
                onClose();
              }}
            >
              <span className="font-medium text-[#0F172A]">{action.label}</span>
              <span className="text-xs text-[#64748B]">{action.hint}</span>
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
