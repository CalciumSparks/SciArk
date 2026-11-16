import { contextBridge, ipcRenderer } from 'electron'
import type { CampusArticleImportResult } from '../shared/campusArticle'

// Channel names are inlined because sandboxed preload scripts cannot require local chunks.
const CAMPUS_CHANNELS = {
  navigate: 'campus:navigate',
  openExternal: 'campus:open-external',
  getState: 'campus:get-state',
  state: 'campus:state',
  importCurrent: 'campus:import-current',
  exportRis: 'campus:export-ris',
  backToImport: 'campus:back-to-import'
} as const
type CampusAction = 'back' | 'forward' | 'reload' | 'home' | 'cnki' | 'wanfang'

contextBridge.exposeInMainWorld('campusBridge', {
  back: () => ipcRenderer.invoke(CAMPUS_CHANNELS.navigate, 'back' satisfies CampusAction),
  forward: () => ipcRenderer.invoke(CAMPUS_CHANNELS.navigate, 'forward' satisfies CampusAction),
  reload: () => ipcRenderer.invoke(CAMPUS_CHANNELS.navigate, 'reload' satisfies CampusAction),
  home: () => ipcRenderer.invoke(CAMPUS_CHANNELS.navigate, 'home' satisfies CampusAction),
  cnki: () => ipcRenderer.invoke(CAMPUS_CHANNELS.navigate, 'cnki' satisfies CampusAction),
  openExternal: () => ipcRenderer.invoke(CAMPUS_CHANNELS.openExternal),
  importCurrent: () =>
    ipcRenderer.invoke(CAMPUS_CHANNELS.importCurrent) as Promise<CampusArticleImportResult>,
  exportRis: () => ipcRenderer.invoke(CAMPUS_CHANNELS.exportRis) as Promise<{ ok: boolean; message: string }>,
  backToImport: () => ipcRenderer.invoke(CAMPUS_CHANNELS.backToImport) as Promise<boolean>,
  getState: () => ipcRenderer.invoke(CAMPUS_CHANNELS.getState),
  onState: (callback: (state: unknown) => void) => {
    const listener = (_: unknown, state: unknown): void => callback(state)
    ipcRenderer.on(CAMPUS_CHANNELS.state, listener)
    return () => ipcRenderer.removeListener(CAMPUS_CHANNELS.state, listener)
  }
})

