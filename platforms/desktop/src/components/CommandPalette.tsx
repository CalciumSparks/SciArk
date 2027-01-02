import { useEffect, useMemo, useState } from 'react';
import { invokeCore, isTauriRuntime, type ProjectSummary } from '../lib/core';
import { STATION_SHORTCUTS } from '../lib/shortcuts';
import type { SettingsTabId, WorkspaceTarget } from '../lib/workbench';
import { NAV_GROUPS } from './Sidebar';

interface PaletteItem {
  id: string;
  group: '快捷命令' | '课题文献' | '证据卡' | '文稿章节' | '笔记与术语';
  label: string;
  hint: string;
  shortcut?: string;
  run: () => void;
}

export function CommandPalette({
  open,
  project,
  onClose,
  onNavigateTarget,
  onOpenSettings,
  onToggleCopilot,
  onSeedDemo,
  onToggleSidebar,
  onOpenShortcuts,
  onRefresh,
  onToggleMaximize,
}: {
  open: boolean;
  project: ProjectSummary | null;
  onClose: () => void;
  onNavigateTarget: (target: WorkspaceTarget) => void;
  onOpenSettings: (tab?: SettingsTabId) => void;
  onToggleCopilot: () => void;
  onSeedDemo: () => void;
  onToggleSidebar: () => void;
  onOpenShortcuts: () => void;
  onRefresh: () => void;
  onToggleMaximize: () => void;
}) {
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);
  const [objectItems, setObjectItems] = useState<PaletteItem[]>([]);

  useEffect(() => {
    if (!open) return;
    setQuery('');
    setActiveIndex(0);
    if (!project?.id || !isTauriRuntime()) {
      setObjectItems([]);
      return;
    }

    let cancelled = false;
    void (async () => {
      try {
        const [pRes, eRes, dRes, nRes, gRes] = await Promise.all([
          invokeCore<{ papers?: Array<{ id: string; title: string; year?: number; authors?: string[] }> }>(
            'papers.list',
            { projectId: project.id, limit: 60 },
          ).catch(() => ({ papers: [] })),
          invokeCore<{ cards?: Array<{ id: string; paperId?: string; passageId?: string; quote: string; paperTitle?: string }> }>(
            'evidence.list',
            { projectId: project.id },
          ).catch(() => ({ cards: [] })),
          invokeCore<{ drafts?: Array<{ id: string; title?: string }> }>(
            'drafts.list',
            { projectId: project.id },
          ).catch(() => ({ drafts: [] })),
          invokeCore<{ notes?: Array<{ id: string; title: string; folder?: string }> }>(
            'notes.list',
            { projectId: project.id },
          ).catch(() => ({ notes: [] })),
          invokeCore<{ terms?: Array<{ id: string; term: string; definition: string }> }>(
            'glossary.list',
            { projectId: project.id },
          ).catch(() => ({ terms: [] })),
        ]);

        const items: PaletteItem[] = [];

        for (const p of pRes.papers ?? []) {
          items.push({
            id: `paper-${p.id}`,
            group: '课题文献',
            label: p.title,
            hint: `${(p.authors ?? []).slice(0, 2).join(', ') || '文献'}${p.year ? ` · ${p.year}` : ''}`,
            run: () => onNavigateTarget({ station: 'reading', paperId: p.id }),
          });
        }

        for (const c of (eRes.cards ?? []).slice(0, 60)) {
          items.push({
            id: `ev-${c.id}`,
            group: '证据卡',
            label: c.quote.slice(0, 72),
            hint: c.paperTitle || '回到原文定位',
            run: () =>
              onNavigateTarget({
                station: 'reading',
                paperId: c.paperId,
                passageId: c.passageId,
                evidenceId: c.id,
                inspectorTab: 'evidence',
                highlightQuote: c.quote,
              }),
          });
        }

        const firstDraftId = dRes.drafts?.[0]?.id;
        if (firstDraftId) {
          const docRes = await invokeCore<{
            document?: { sections?: Array<{ key?: string; sectionKey?: string; title?: string }> };
            sections?: Array<{ key?: string; sectionKey?: string; title?: string }>;
          }>('document.get', { projectId: project.id, draftId: firstDraftId }).catch(() => null);
          const sections = docRes?.document?.sections ?? docRes?.sections ?? [];
          for (const sec of sections) {
            const key = sec.sectionKey ?? sec.key ?? '';
            if (!key) continue;
            items.push({
              id: `sec-${firstDraftId}-${key}`,
              group: '文稿章节',
              label: sec.title || key,
              hint: dRes.drafts?.[0]?.title || '当前草稿',
              run: () =>
                onNavigateTarget({
                  station: 'draft',
                  draftId: firstDraftId,
                  sectionKey: key,
                }),
            });
          }
        }

        for (const n of (nRes.notes ?? []).slice(0, 40)) {
          items.push({
            id: `note-${n.id}`,
            group: '笔记与术语',
            label: n.title,
            hint: n.folder ? `笔记 · ${n.folder}` : '研究笔记',
            run: () => onNavigateTarget({ station: 'reading', inspectorTab: 'notes' }),
          });
        }

        for (const g of (gRes.terms ?? []).slice(0, 40)) {
          items.push({
            id: `term-${g.id}`,
            group: '笔记与术语',
            label: g.term,
            hint: g.definition.slice(0, 48),
            run: () => onNavigateTarget({ station: 'reading', inspectorTab: 'glossary' }),
          });
        }

        if (!cancelled) setObjectItems(items);
      } catch {
        if (!cancelled) setObjectItems([]);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [open, project?.id]);

  const commandItems = useMemo<PaletteItem[]>(() => {
    const nav = NAV_GROUPS.flatMap((g) =>
      g.items.map((it) => ({
        id: `nav-${it.id}`,
        group: '快捷命令' as const,
        label: `前往 ${it.code} ${it.label}`,
        hint: g.heading,
        shortcut: STATION_SHORTCUTS[it.id],
        run: () => onNavigateTarget({ station: it.id }),
      })),
    );
    return [
      ...nav,
      {
        id: 'open-copilot',
        group: '快捷命令',
        label: '展开 / 收起右侧 Grounded Copilot',
        hint: '证据问答 · 逐句精讲',
        shortcut: 'Ctrl+J',
        run: onToggleCopilot,
      },
      {
        id: 'open-campus',
        group: '快捷命令',
        label: '打开高校校园网接入',
        hint: '02 发现 · WebVPN / CARSI',
        run: () => onNavigateTarget({ station: 'discover', mode: 'campus' }),
      },
      {
        id: 'open-settings',
        group: '快捷命令',
        label: '打开设置与运行时中心',
        hint: '模型、密钥、计算、协作、同步、备份',
        shortcut: 'Ctrl+,',
        run: () => onOpenSettings('models'),
      },
      {
        id: 'seed-demo',
        group: '快捷命令',
        label: '创建离线示范课题',
        hint: '零联网体验六站完整闭环',
        shortcut: 'Ctrl+Shift+D',
        run: onSeedDemo,
      },
      {
        id: 'toggle-sidebar',
        group: '快捷命令',
        label: '折叠 / 展开左侧航线导轨',
        hint: '界面布局',
        shortcut: 'Ctrl+B',
        run: onToggleSidebar,
      },
      {
        id: 'shortcuts',
        group: '快捷命令',
        label: '打开快捷键一览表',
        hint: '帮助',
        shortcut: 'Ctrl+/',
        run: onOpenShortcuts,
      },
      {
        id: 'refresh',
        group: '快捷命令',
        label: '刷新当前课题与实时计数',
        hint: '全局操作',
        shortcut: 'Ctrl+Shift+R',
        run: onRefresh,
      },
      {
        id: 'toggle-max',
        group: '快捷命令',
        label: '最大化 / 还原主窗口',
        hint: '窗口',
        shortcut: 'F11',
        run: onToggleMaximize,
      },
    ];
  }, [onNavigateTarget, onToggleCopilot, onOpenSettings, onSeedDemo, onToggleSidebar, onOpenShortcuts, onRefresh, onToggleMaximize]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    const all = q ? [...objectItems, ...commandItems] : [...commandItems, ...objectItems.slice(0, 18)];
    if (!q) return all;
    return all.filter(
      (a) =>
        a.label.toLowerCase().includes(q) ||
        a.hint.toLowerCase().includes(q) ||
        a.group.toLowerCase().includes(q) ||
        (a.shortcut ?? '').toLowerCase().includes(q),
    );
  }, [query, commandItems, objectItems]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query]);

  if (!open) return null;

  const clampedIdx = filtered.length > 0 ? Math.min(activeIndex, filtered.length - 1) : 0;

  function handleInputKeyDown(e: React.KeyboardEvent<HTMLInputElement>) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (filtered.length > 0) setActiveIndex((i) => (i + 1) % filtered.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (filtered.length > 0) setActiveIndex((i) => (i - 1 + filtered.length) % filtered.length);
    } else if (e.key === 'Enter' && filtered[clampedIdx]) {
      e.preventDefault();
      filtered[clampedIdx].run();
      onClose();
    }
  }

  return (
    <div
      className="fixed inset-0 z-50 bg-[#0F172A]/45 flex items-start justify-center pt-16 px-4"
      onClick={onClose}
    >
      <div
        className="w-full max-w-2xl bg-white rounded-2xl border border-[#CBD5E1] shadow-2xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="p-3 border-b border-[#E2E8F0] flex items-center gap-2">
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={handleInputKeyDown}
            placeholder="搜索文献标题、证据卡摘录、文稿章节、笔记术语或执行命令…（↑↓ 选择，Enter 直达）"
            className="input-field"
          />
        </div>
        <div className="max-h-[420px] overflow-y-auto p-2 space-y-1">
          {filtered.map((action, idx) => {
            const prevGroup = idx > 0 ? filtered[idx - 1].group : null;
            const showHeader = action.group !== prevGroup;
            return (
              <div key={action.id}>
                {showHeader && (
                  <div className="px-2.5 pt-2 pb-1 text-[10px] font-bold tracking-wider text-[#64748B]">
                    {action.group}
                  </div>
                )}
                <button
                  type="button"
                  onMouseEnter={() => setActiveIndex(idx)}
                  className={`w-full flex items-center justify-between gap-3 px-3 py-2 rounded-lg text-sm text-left cursor-pointer ${
                    idx === clampedIdx ? 'bg-[#CCFBF1]/80 text-[#0F766E]' : 'hover:bg-[#F1F5F9]'
                  }`}
                  onClick={() => {
                    action.run();
                    onClose();
                  }}
                >
                  <div className="min-w-0">
                    <div className="font-medium text-[#0F172A] truncate text-[13px]">{action.label}</div>
                    <div className="text-[11px] text-[#64748B] truncate">{action.hint}</div>
                  </div>
                  {action.shortcut ? (
                    <kbd className="kbd-hint shrink-0">{action.shortcut}</kbd>
                  ) : (
                    <span className="text-[10.5px] text-[#94A3B8] shrink-0">直达 ↵</span>
                  )}
                </button>
              </div>
            );
          })}
          {filtered.length === 0 && (
            <div className="px-3 py-10 text-center text-sm text-[#64748B]">无匹配对象或命令</div>
          )}
        </div>
      </div>
    </div>
  );
}
