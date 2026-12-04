import type { LiteratureSourceId } from './types'

export type FullTextState = 'queued' | 'fetching' | 'parsed' | 'needs_manual' | 'failed' | 'cancelled'

export type FullTextErrorCode =
  | 'no_open_access'
  | 'blocked'
  | 'http_error'
  | 'not_pdf'
  | 'too_large'
  | 'empty_text'
  | 'parse_failed'
  | 'network_error'
  | 'timeout'
  | 'cancelled'
  | 'limit_reached'
  | 'not_found'

export interface FullTextJob {
  id: string
  projectId: string
  paperId: string
  paperTitle: string
  state: FullTextState
  url: string
  attempts: number
  errorCode: FullTextErrorCode | null
  errorMessage: string
  pages: number
  chars: number
  createdAt: string
  updatedAt: string
}

export type FullTextAcquisition = 'direct_pdf' | 'oa_lookup' | 'landing' | 'manual'

export interface FullTextSourceCapability {
  sourceId: LiteratureSourceId
  label: string
  access: 'full' | 'metadata' | 'hybrid'
  acquisition: FullTextAcquisition
  note: string
}

export interface FullTextEnqueueResult {
  job: FullTextJob
  reused: boolean
}

