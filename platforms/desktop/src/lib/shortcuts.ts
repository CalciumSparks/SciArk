import { useEffect, useRef } from 'react';
import type { StationId } from '../components/Sidebar';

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
  tools: 'Ctrl+7',
};

export const SHORTCUT_GROUPS: ShortcutGroup[] = [
  {
    category: '全局导航',
    items: [
      { keys: 'Ctrl+1', label: '前往 01 案头' },
      { keys: 'Ctrl+2', label: '前往 02 发现' },
      { keys: 'Ctrl+3', label: '前往 03 研读' },
      { keys: 'Ctrl+4', label: '前往 04 综合' },
      { keys: 'Ctrl+5', label: '前往 05 成稿' },
      { keys: 'Ctrl+6', label: '前往 06 复核' },
      { keys: 'Ctrl+7 / Ctrl+,', label: '前往 工具（模型与技能）' },
    ],
  },
  {
    category: '全局工作流与窗口',
    items: [
      { keys: 'Ctrl+K', label: '打开 / 关闭命令面板（支持 ↑↓/Enter）' },
      { keys: 'Ctrl+J', label: '打开 / 关闭 AI 科研助手抽屉' },
      { keys: 'Ctrl+/ 或 ?', label: '打开 / 关闭快捷键一览' },
      { keys: 'Ctrl+B', label: '折叠 / 展开左侧导航栏' },
      { keys: 'Ctrl+Shift+D', label: '创建离线示范课题' },
      { keys: 'Ctrl+Shift+R', label: '刷新当前课题与核心数据' },
      { keys: 'F11', label: '最大化 / 还原主窗口' },
      { keys: 'Esc', label: '关闭弹窗 / 阅读器' },
    ],
  },
  {
    category: '01 案头',
    items: [
      { keys: 'Ctrl+S', label: '保存课题档案与研究问题' },
      { keys: 'Ctrl+Shift+N', label: '聚焦新增计划输入框' },
      { keys: 'Ctrl+Shift+G', label: '从证据/术语生成复习卡' },
    ],
  },
  {
    category: '02 发现 & 校园浏览器',
    items: [
      { keys: 'Ctrl+L 或 /', label: '聚焦免费学术源检索框' },
      { keys: 'Ctrl+Shift+P', label: '刷新 PRISMA 筛选漏斗' },
      { keys: 'Ctrl+Shift+O', label: '打开隔离校园窗口' },
      { keys: 'Ctrl+Shift+E', label: '从校园窗口提取并导入文献' },
    ],
  },
  {
    category: '03 研读 & PDF 标注',
    items: [
      { keys: 'Ctrl+L 或 /', label: '聚焦段落混合检索框' },
      { keys: 'Ctrl+Shift+V', label: '批量重验证据卡' },
      { keys: 'Ctrl+S', label: '保存 PDF 标注（阅读器打开时）' },
      { keys: 'Ctrl+Shift+E', label: '导出标注 PDF（阅读器打开时）' },
      { keys: 'Esc', label: '关闭 PDF 阅读器' },
    ],
  },
  {
    category: '04 综合',
    items: [
      { keys: 'Alt+1 ~ Alt+4', label: '切换 证据矩阵 / 多源冲突 / 确定性重算 / 抽取表与共识' },
      { keys: 'Ctrl+Shift+R', label: '刷新综合视图数据' },
    ],
  },
  {
    category: '05 成稿',
    items: [
      { keys: 'Alt+1 ~ Alt+6', label: '切换 CAS 编辑 / 编译预览 / 模板版本 / LaTeX 检查 / 参考文献 / 本地 Git' },
      { keys: 'Ctrl+S', label: '保存当前章节（CAS 乐观锁）' },
      { keys: 'Ctrl+Shift+B', label: '切换至预览并编译 LaTeX' },
      { keys: 'Ctrl+Shift+L', label: '运行 LaTeX 10 项检查' },
      { keys: 'Ctrl+Shift+S', label: '保存草稿版本快照' },
      { keys: 'Ctrl+Shift+G', label: '按当前样式渲染参考文献' },
    ],
  },
  {
    category: '06 复核 & 运维',
    items: [
      { keys: 'Ctrl+Shift+U', label: '运行本地确定性复核规则' },
      { keys: 'Ctrl+Shift+P', label: '签发 AI 合规护照' },
      { keys: 'Ctrl+Shift+H', label: '运行数据库健康检查' },
      { keys: 'Ctrl+Shift+B', label: '执行 VACUUM INTO 一键备份' },
    ],
  },
  {
    category: '工具（模型 / 任务 / 协作）',
    items: [
      { keys: 'Alt+1 ~ Alt+5', label: '切换 模型密钥 / 计算任务 / 局域网协作 / 存储更新 / 技能与 MCP' },
      { keys: 'Ctrl+Enter', label: '发送流式网关测试（模型页签下）' },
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
