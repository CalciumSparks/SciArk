import type { SciArkAPI } from '@shared/ipc'

declare global {
  interface Window {
    sciark: SciArkAPI
  }
}

export {}
