import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function invokeCore<T = unknown>(
  method: string,
  params: Record<string, unknown> = {},
): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error('当前处于浏览器预览模式，请通过 Tauri 桌面窗口连接 Rust 核心。');
  }
  return invoke<T>('core_invoke', { method, params });
}

export interface ProjectSummary {
  id: string;
  title: string;
  field: string;
  question: string;
  summary: string;
  researchType: string;
  stage: string;
  workspaceDir?: string | null;
  updatedAt: string;
}

export interface BootstrapResult {
  projects: ProjectSummary[];
  settings: { theme: string; locale: string; onboarded: boolean };
  dataDir: string;
}

export interface CampusSourceItem {
  id: string;
  name?: string;
  label?: string;
  searchUrl?: string;
  entryUrl?: string;
  url?: string;
}

export interface CampusStateEvent {
  open: boolean;
  url: string;
  loading: boolean;
  allowlistSummary: string;
  profileDir?: string | null;
  usedFallbackProfile: boolean;
}

export interface CampusBlockedEvent {
  url: string;
  reason: string;
}

export interface CampusSessionStatus {
  state: 'signedOut' | 'signedIn' | 'expired' | 'blocked';
  label: string;
  origin: string;
  sourceId?: string | null;
  lastCheckedAt?: string | null;
  windowOpen: boolean;
  warning?: string | null;
}

export interface CampusBatchItem {
  sourceId: string;
  label: string;
  url: string;
  embeddedQuery: boolean;
}

export interface CampusBatchOutcome {
  status: 'ok' | 'paused' | 'empty' | 'error' | 'cancelled';
  currentIndex: number;
  total: number;
  activeSourceId?: string | null;
  message: string;
  imported: number;
  duplicates: number;
  extracted: number;
}

export interface CampusExtractResult {
  adapter: string;
  extraction: string;
  extracted: number;
  imported: number;
  duplicates: number;
  warning?: string | null;
  records: Array<{
    title: string;
    authors: string[];
    year: number;
    venue: string;
    doi: string;
    abstract: string;
    url: string;
  }>;
}

export interface CampusLoginGateResult {
  kind: string;
  message: string;
  origin?: string | null;
  isAllowed: boolean;
  isBlocked: boolean;
}

export interface CampusLogoutResult {
  wiped: boolean;
  sessionCleared: boolean;
  message: string;
  remainingPaths: string[];
}

export const campusApi = {
  open: (params: {
    url: string;
    label?: string;
    sourceId?: string;
    sourceUrls: string[];
    extraOrigins?: string[];
  }) => invoke<{ url: string; profileDir: string; usedFallbackProfile: boolean; allowlistSummary: string; resetWarning?: string | null }>('campus_open', { params }),

  navigate: (url: string) => invoke<string>('campus_navigate', { url }),

  action: (action: 'back' | 'forward' | 'reload' | 'close') =>
    invoke<void>('campus_nav_action', { action }),

  openExternal: (url: string) => invoke<void>('campus_open_external', { url }),

  extract: (projectId?: string, limit = 50) =>
    invoke<CampusExtractResult>('campus_extract', { projectId: projectId || null, limit }),

  probe: () => invoke<{ probe: Record<string, unknown>; proposal: Record<string, unknown> | null }>('campus_probe'),

  confirmSignedIn: (sourceId?: string) =>
    invoke<CampusLoginGateResult>('campus_confirm_signed_in', { sourceId: sourceId || null }),

  sessionStatus: () => invoke<CampusSessionStatus>('campus_session_status'),

  logoutAndWipe: () => invoke<CampusLogoutResult>('campus_logout_and_wipe'),

  batchStart: (params: {
    projectId: string;
    query: string;
    items: CampusBatchItem[];
    sourceUrls: string[];
    extraOrigins?: string[];
    limit?: number;
  }) => invoke<CampusBatchOutcome>('campus_batch_start', params),

  batchResume: () => invoke<CampusBatchOutcome>('campus_batch_resume'),

  batchCancel: () => invoke<void>('campus_batch_cancel'),

  onState: (handler: (e: CampusStateEvent) => void): Promise<UnlistenFn> =>
    listen<CampusStateEvent>('campus:state', (event) => handler(event.payload)),

  onBlocked: (handler: (e: CampusBlockedEvent) => void): Promise<UnlistenFn> =>
    listen<CampusBlockedEvent>('campus:blocked', (event) => handler(event.payload)),
};
