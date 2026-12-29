import { useEffect, useState } from 'react';
import { SHORTCUT_GROUPS } from '../lib/shortcuts';

export function ShortcutCheatsheet({
  open,
  onClose,
}: {
  open: boolean;
  onClose: () => void;
}) {
  const [filter, setFilter] = useState('');

  useEffect(() => {
    if (open) setFilter('');
  }, [open]);

  if (!open) return null;

  const q = filter.trim().toLowerCase();
  const groups = SHORTCUT_GROUPS.map((g) => ({
    ...g,
    items: q
      ? g.items.filter(
          (it) =>
            it.label.toLowerCase().includes(q) ||
            it.keys.toLowerCase().includes(q) ||
            g.category.toLowerCase().includes(q),
        )
      : g.items,
  })).filter((g) => g.items.length > 0);

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/50 flex items-start justify-center pt-16 px-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-4xl bg-white rounded-2xl border border-[#CBD5E1] shadow-xl overflow-hidden flex flex-col max-h-[82vh]"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="px-5 py-3.5 border-b border-[#E2E8F0] flex items-center justify-between gap-3">
          <div>
            <h2 className="text-sm font-bold text-[#0F172A]">键盘快捷键一览</h2>
            <p className="text-[11px] text-[#64748B]">
              按 <kbd className="kbd-hint">Ctrl+/</kbd> 或 <kbd className="kbd-hint">?</kbd> 随时唤起 · <kbd className="kbd-hint">Esc</kbd> 关闭
            </p>
          </div>
          <div className="flex items-center gap-2">
            <input
              autoFocus
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="筛选快捷键或功能…"
              className="input-field max-w-[220px] text-xs py-1.5"
            />
            <button
              type="button"
              onClick={onClose}
              className="btn-secondary text-xs py-1.5 px-3 shrink-0 whitespace-nowrap"
            >
              关闭
            </button>
          </div>
        </div>

        <div className="p-5 overflow-y-auto grid grid-cols-1 md:grid-cols-2 gap-4">
          {groups.map((group) => (
            <section
              key={group.category}
              className="p-3.5 rounded-xl bg-[#F8FAFC] border border-[#E2E8F0] space-y-2"
            >
              <div className="text-[11px] font-semibold tracking-wider text-[#0F766E]">
                {group.category}
              </div>
              <ul className="divide-y divide-[#E2E8F0]">
                {group.items.map((item) => (
                  <li
                    key={`${group.category}-${item.keys}-${item.label}`}
                    className="py-1.5 flex items-center justify-between gap-3 text-xs"
                  >
                    <span className="text-[#334155]">{item.label}</span>
                    <kbd className="kbd-hint shrink-0">{item.keys}</kbd>
                  </li>
                ))}
              </ul>
            </section>
          ))}
          {groups.length === 0 && (
            <div className="md:col-span-2 py-8 text-center text-sm text-[#64748B]">
              没有匹配的快捷键
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
