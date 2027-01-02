import { useEffect, useRef } from 'react';
import type { StationId } from './workbench';

export interface KeyBinding {
  /** Key value (case-insensitive), e.g. 'k', '/', '?', '1', 'F11', 'Enter', 'Escape'. */
  key: string;
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  /** Whether this shortcut fires while typing in an input/textarea/select. */
  allowInInput?: boolean;
  /** Optional guard; when false the event is NOT prevented and falls through. */
  when?: () => boolean;
  handler: (e: KeyboardEvent) => void;
}

export interface ShortcutEntry {
  keys: string;
  label: string;
}

export interface ShortcutGroup {
  category: string;
  items: ShortcutEntry[];
}

export const STATION_SHORTCUTS: Record<StationId, string> = {
  desk: 'Ctrl+1',
  discover: 'Ctrl+2',
  reading: 'Ctrl+3',
  synthesis: 'Ctrl+4',
  draft: 'Ctrl+5',
  review: 'Ctrl+6',
};

export const SHORTCUT_GROUPS: ShortcutGroup[] = [
  {
    category: '全局研究航线',
    items: [
      { keys: 'Ctrl+1', label: '01 案头 · 课题驾驶舱与计划' },
      { keys: 'Ctrl+2', label: '02 发现 · 检索、校园网与分诊' },
      { keys: 'Ctrl+3', label: '03 研读 · 三栏原文与 PDF 精读' },
      { keys: 'Ctrl+4', label: '04 综合 · 抽取矩阵与冲突论证' },
      { keys: 'Ctrl+5', label: '05 成稿 · 三栏学术写作台' },
      { keys: 'Ctrl+6', label: '06 复核 · 四步出版签发漏斗' },
      { keys: 'Ctrl+,', label: '打开「设置与运行时」中心' },
    ],
  },
  {
    category: '全局检索、AI 与窗口',
    items: [
      { keys: 'Ctrl+K', label: '全局检索（文献 / 证据 / 章节 / 笔记 / 命令）' },
      { keys: 'Ctrl+J / Ctrl+Shift+C', label: '展开 / 收起右侧停靠式 Copilot' },
      { keys: 'Ctrl+/ 或 ?', label: '打开 / 关闭快捷键一览' },
      { keys: 'Ctrl+B', label: '折叠 / 展开左侧航线导轨' },
      { keys: 'Ctrl+Shift+D', label: '创建离线示范课题' },
      { keys: 'Ctrl+Shift+R', label: '刷新当前课题与实时读数' },
      { keys: 'F11', label: '最大化 / 还原主窗口' },
      { keys: 'Esc', label: '关闭当前弹窗 / 取消确认' },
    ],
  },
  {
    category: '01 案头 & 02 发现',
    items: [
      { keys: 'Ctrl+S', label: '保存课题档案与研究问题（案头）' },
      { keys: 'Ctrl+L 或 /', label: '聚焦学术检索框（发现）' },
      { keys: 'I / M / E', label: 'PRISMA 分诊台：纳入 / 待定 / 排除' },
      { keys: '↑ / ↓', label: 'PRISMA 分诊台：切换上一篇 / 下一篇' },
      { keys: 'Ctrl+Shift+O / E', label: '打开隔离校园窗口 / 提取页面文献' },
    ],
  },
  {
    category: '03 研读',
    items: [
      { keys: '划选文字', label: '弹出微工具条：摘证 / 精讲 / 记笔记 / 记术语' },
      { keys: 'Alt+1 ~ Alt+4', label: '右侧栏切换 证据标注 / 全库检索 / 笔记 / 术语分析' },
      { keys: 'Ctrl+L 或 /', label: '聚焦全库段落混合检索框' },
      { keys: 'Ctrl+Shift+V', label: '批量重验证据卡' },
    ],
  },
  {
    category: '04 综合',
    items: [
      { keys: 'Alt+1 ~ Alt+3', label: '切换 证据抽取矩阵 / 论证与冲突 / 研究版图与引文' },
    ],
  },
  {
    category: '05 成稿 & 06 复核',
    items: [
      { keys: 'Ctrl+S', label: '立即保存当前章节（另支持 1.5s 自动保存）' },
      { keys: 'Alt+1 ~ Alt+4', label: '右侧栏切换 问题与复核 / 建议 / 参考文献 / 导出' },
      { keys: 'Ctrl+Shift+B', label: '切换并排预览并编译 LaTeX' },
      { keys: 'Ctrl+Shift+U', label: '运行本地确定性复核规则（复核站）' },
      { keys: 'Ctrl+Shift+P', label: '签发 AI 合规护照（复核站）' },
    ],
  },
];

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT') return true;
  return target.isContentEditable;
}

/**
 * Subscribe to keyboard shortcuts using a live ref so handlers never read stale state.
 */
export function useShortcuts(bindings: KeyBinding[], enabled = true) {
  const ref = useRef<KeyBinding[]>(bindings);
  ref.current = bindings;

  useEffect(() => {
    if (!enabled) return;

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.isComposing) return;
      const inEditable = isEditableTarget(e.target);

      for (const b of ref.current) {
        const wantCtrl = Boolean(b.ctrl);
        const wantShift = Boolean(b.shift);
        const wantAlt = Boolean(b.alt);
        const hasCtrl = e.ctrlKey || e.metaKey;

        if (hasCtrl !== wantCtrl || e.altKey !== wantAlt) continue;

        // '?' is usually typed with Shift+/ on US keyboards; don't fail Shift match for '?'.
        if (b.key !== '?' && e.shiftKey !== wantShift) continue;

        if (e.key.toLowerCase() !== b.key.toLowerCase()) continue;

        const defaultAllowInInput =
          wantCtrl || wantAlt || b.key.toLowerCase() === 'escape' || b.key.toLowerCase() === 'f11';
        if (inEditable && !(b.allowInInput ?? defaultAllowInInput)) continue;
        if (b.when && !b.when()) continue;

        e.preventDefault();
        b.handler(e);
        return;
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [enabled]);
}
