export type StationId = 'desk' | 'discover' | 'reading' | 'synthesis' | 'draft' | 'review';

export type SettingsTabId = 'models' | 'compute' | 'collab' | 'ecosystem' | 'storage';

export interface NormalizedRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type WorkspaceTarget =
  | {
      station: 'desk';
      openSrs?: boolean;
      openNewProject?: boolean;
    }
  | {
      station: 'discover';
      mode?: 'search' | 'campus' | 'prisma';
      query?: string;
    }
  | {
      station: 'reading';
      paperId?: string;
      page?: number;
      bbox?: NormalizedRect;
      passageId?: string;
      evidenceId?: string;
      inspectorTab?: 'evidence' | 'search' | 'notes' | 'glossary';
      readerMode?: 'text' | 'pdf';
      highlightQuote?: string;
      filterHasEvidence?: boolean;
    }
  | {
      station: 'synthesis';
      view?: 'matrix' | 'claims' | 'map';
      claimId?: string;
      tableId?: string;
      conflictId?: string;
    }
  | {
      station: 'draft';
      draftId?: string;
      sectionKey?: string;
      blockIndex?: number;
      highlightFindingId?: string;
      inspectorTab?: 'problems' | 'suggestions' | 'refs' | 'export';
      canvasMode?: 'write' | 'preview' | 'bilingual';
    }
  | {
      station: 'review';
      step?: 1 | 2 | 3 | 4;
      focusFingerprint?: string;
    };

export interface CopilotLaunchRequest {
  mode: 'answer' | 'explain' | 'chat';
  sentence?: string;
  context?: string;
  kind?: 'sentence' | 'term' | 'formula' | 'figure' | 'table';
  paperId?: string;
  passageId?: string;
  question?: string;
  autoPrepare?: boolean;
  nonce?: number;
}

export interface WorkbenchSummary {
  papers: number;
  evidence: number;
  staleEvidence: number;
  pendingClaims: number;
  acceptedClaims: number;
  conflicts: number;
  drafts: number;
  pendingSuggestions: number;
  openFindings: number;
  highFindings: number;
  dueCards: number;
  openPlans: number;
  runningJobs: number;
  campusSignedIn: boolean;
}

export const EMPTY_WORKBENCH_SUMMARY: WorkbenchSummary = {
  papers: 0,
  evidence: 0,
  staleEvidence: 0,
  pendingClaims: 0,
  acceptedClaims: 0,
  conflicts: 0,
  drafts: 0,
  pendingSuggestions: 0,
  openFindings: 0,
  highFindings: 0,
  dueCards: 0,
  openPlans: 0,
  runningJobs: 0,
  campusSignedIn: false,
};

export const DEV_MODE_STORAGE_KEY = 'sciark:devMode';

export function readDevMode(): boolean {
  try {
    return window.localStorage.getItem(DEV_MODE_STORAGE_KEY) === '1';
  } catch {
    return false;
  }
}

export function writeDevMode(enabled: boolean): void {
  try {
    window.localStorage.setItem(DEV_MODE_STORAGE_KEY, enabled ? '1' : '0');
  } catch {
    // Ignore storage errors in restricted contexts.
  }
}

export function formatTokenEstimate(text: string, overhead = 500, outputBudget = 1024): {
  total: number;
  percent: number;
  level: 'ok' | 'warn' | 'over';
} {
  let input = 0;
  for (let i = 0; i < text.length; i += 1) {
    const code = text.charCodeAt(i);
    if (code >= 0x4e00 && code <= 0x9fff) {
      input += 1.1;
    } else if (/\s/.test(text[i])) {
      input += 0.15;
    } else {
      input += 0.25;
    }
  }
  const total = Math.ceil(input) + overhead + outputBudget;
  const percent = (total * 100) / 8192;
  const level = percent >= 100 ? 'over' : percent >= 80 ? 'warn' : 'ok';
  return { total, percent, level };
}

export function extractBaseUrlOrigin(baseUrl: string, transport: string, cliAgent?: string | null): string {
  if (transport === 'local-cli') {
    return `本机 CLI (${cliAgent || 'claude'})`;
  }
  try {
    const u = new URL(baseUrl);
    return u.origin;
  } catch {
    return baseUrl || '未配置地址';
  }
}
