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

export interface SchoolAllowlistInput {
  roots: string[];
  templates: Record<string, string>;
  entries: Record<string, string>;
  vpnHost: string;
  vpnLogin: string;
  carsiIdp: string;
}

export const campusApi = {
  open: (params: {
    url: string;
    label?: string;
    sourceId?: string;
    sourceUrls: string[];
    school?: SchoolAllowlistInput;
    extraOrigins?: string[];
  }) => invoke<{ url: string; profileDir: string; usedFallbackProfile: boolean; allowlistSummary: string; resetWarning?: string | null }>('campus_open', { params }),

  navigate: (url: string) => invoke<string>('campus_navigate', { url }),

  trustOrigin: (url: string) =>
    invoke<{ origin: string; allowlistSummary: string; windowOpen: boolean }>('campus_trust_origin', { url }),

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
    school?: SchoolAllowlistInput;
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

export interface DataDirStatus {
  dataDir: string;
  dbPath: string;
  savedPreference?: string | null;
  hasSavedPreference: boolean;
  preferenceFile: string;
}

export interface ModelProfileRecord {
  id: string;
  label: string;
  kind: string;
  transport: string;
  baseUrl: string;
  model: string;
  enabled?: boolean;
  dimensions?: number | null;
  cliAgent?: string | null;
  role?: string | null;
}

export interface ModelChatMessage {
  role: string;
  content: string;
}

export interface ModelChatResult {
  success: boolean;
  content: string;
  model: string;
  usage?: { promptTokens: number; completionTokens: number; totalTokens: number } | null;
  finishReason?: string | null;
  statusCode?: number | null;
  elapsedMilliseconds: number;
  error?: string | null;
}

export interface ModelListResult {
  success: boolean;
  models: string[];
  statusCode?: number | null;
  elapsedMilliseconds: number;
  error?: string | null;
}

export interface LocalCliStatus {
  agent: string;
  displayName: string;
  installed: boolean;
  loggedIn: boolean;
  ready: boolean;
  version: string;
  executablePath: string;
  detail: string;
}

export interface JobRuntimeInfo {
  kind: string;
  displayName: string;
  available: boolean;
  executablePath: string;
  prefixArguments: string[];
  version: string;
  hint: string;
  isManual: boolean;
}

export interface JobRuntimesResponse {
  settings: { pythonPath?: string | null; rPath?: string | null };
  runtimes: JobRuntimeInfo[];
}

export interface UpdateDownloadResult {
  path: string;
  sha256: string;
  bytes: number;
  version: string;
  fileName: string;
}

export const desktopApi = {
  dataDirStatus: () => invoke<DataDirStatus>('desktop_data_dir_status'),

  dataDirSet: (directory: string) =>
    invoke<DataDirStatus>('desktop_data_dir_set', { directory }),

  dataDirReset: () => invoke<DataDirStatus>('desktop_data_dir_reset'),

  modelKeySave: (profileId: string, baseUrl: string, apiKey: string) =>
    invoke<void>('model_key_save', { profileId, baseUrl, apiKey }),

  modelKeyHas: (profileId: string, baseUrl: string) =>
    invoke<boolean>('model_key_has', { profileId, baseUrl }),

  modelKeyClear: (profileId: string, baseUrl: string) =>
    invoke<void>('model_key_clear', { profileId, baseUrl }),

  modelListRemote: (profile: ModelProfileRecord) =>
    invoke<ModelListResult>('model_list_remote', { profile }),

  modelChat: (
    profile: ModelProfileRecord,
    messages: ModelChatMessage[],
    temperature?: number,
    maxTokens?: number,
  ) => invoke<ModelChatResult>('model_chat', { profile, messages, temperature, maxTokens }),

  modelChatStream: (
    requestId: string,
    profile: ModelProfileRecord,
    messages: ModelChatMessage[],
    temperature?: number,
    maxTokens?: number,
  ) =>
    invoke<ModelChatResult>('model_chat_stream', {
      requestId,
      profile,
      messages,
      temperature,
      maxTokens,
    }),

  onModelDelta: (
    handler: (payload: { requestId: string; delta: string }) => void,
  ): Promise<UnlistenFn> =>
    listen<{ requestId: string; delta: string }>('model:delta', (event) => handler(event.payload)),

  localCliDetectAll: () => invoke<LocalCliStatus[]>('local_cli_detect_all'),

  jobsDetectRuntimes: () => invoke<JobRuntimesResponse>('jobs_detect_runtimes'),

  jobsSaveRuntimes: (pythonPath: string | null, rPath: string | null) =>
    invoke<JobRuntimesResponse>('jobs_save_runtimes', { pythonPath, rPath }),

  jobsStart: (params: {
    projectId: string;
    kind: string;
    title: string;
    scriptPath: string;
    args?: string[];
    timeoutSeconds?: number;
    artifactsDir?: string | null;
  }) => invoke<Record<string, unknown>>('jobs_start', { params }),

  jobsCancel: (jobId: string) => invoke<boolean>('jobs_cancel', { jobId }),

  onJobUpdated: (handler: (payload: Record<string, unknown>) => void): Promise<UnlistenFn> =>
    listen<Record<string, unknown>>('jobs:updated', (event) => handler(event.payload)),

  updateDownload: (params: {
    url: string;
    fileName: string;
    expectedSha256: string;
    expectedBytes?: number;
    version: string;
  }) => invoke<UpdateDownloadResult>('desktop_update_download', params),

  readPaperPdf: (projectId: string, paperId: string) =>
    invoke<{ base64: string; fileName: string; bytes: number; path: string }>(
      'desktop_read_paper_pdf',
      { projectId, paperId },
    ),

  importRisFile: (projectId: string, filePath: string) =>
    invoke<Record<string, unknown>>('desktop_import_ris_file', { projectId, filePath }),

  importUploadedFile: (
    projectId: string,
    fileName: string,
    base64: string,
    target: 'paper_pdf' | 'material',
  ) =>
    invoke<Record<string, unknown>>('desktop_import_uploaded_file', {
      projectId,
      fileName,
      base64,
      target,
    }),

  revealFile: (path: string) => invoke<void>('desktop_reveal_file', { path }),
};

export interface LanPeerSnapshot {
  deviceId: string;
  name: string;
  account?: string | null;
  address: string;
  host: string;
  pairPort: number;
  projectCount: number;
  version: string;
  lastSeenUnix: number;
}

export interface LanHostStatus {
  running: boolean;
  port?: number | null;
  discoveryRunning: boolean;
  peers: LanPeerSnapshot[];
  lastError?: string | null;
}

export interface LanSummaryResponse {
  project: { id: string; title: string; updatedAt: string };
  counts: { papers: number; drafts: number; annotations: number; jobs: number };
  recentDrafts: Array<{ title: string; updatedAt: string }>;
}

export const lanApi = {
  setActiveProject: (projectId: string | null) =>
    invoke<void>('lan_set_active_project', { projectId }),

  hostStart: (port?: number) => invoke<LanHostStatus>('lan_host_start', { port }),

  hostStop: () => invoke<LanHostStatus>('lan_host_stop'),

  hostStatus: () => invoke<LanHostStatus>('lan_host_status'),

  createInvite: (projectId: string, role = 'participant', ttlMinutes = 10) =>
    invoke<{
      invite?: { inviteId: string; code: string; expiresAt: string; role: string };
      formattedCode?: string;
    }>('lan_create_invite', { projectId, role, ttlMinutes }),

  guestPair: (host: string, port: number, code: string) =>
    invoke<Record<string, unknown>>('lan_guest_pair', { host, port, code }),

  guestSummary: (host: string, port: number, grantId: string, projectId: string) =>
    invoke<LanSummaryResponse>('lan_guest_summary', { host, port, grantId, projectId }),

  revokeGrant: (projectId: string, grantId: string) =>
    invoke<Record<string, unknown>>('lan_revoke_grant', { projectId, grantId }),
};

export function base64ToBlobUrl(base64: string, mimeType = 'application/pdf'): string {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i);
  }
  const blob = new Blob([bytes], { type: mimeType });
  return URL.createObjectURL(blob);
}

export async function fileToBase64(file: File): Promise<string> {
  const buffer = await file.arrayBuffer();
  const bytes = new Uint8Array(buffer);
  const chunkSize = 0x8000;
  let binary = '';
  for (let i = 0; i < bytes.length; i += chunkSize) {
    const chunk = bytes.subarray(i, i + chunkSize);
    binary += String.fromCharCode(...chunk);
  }
  return btoa(binary);
}
