import { homedir } from 'node:os'
import { join } from 'node:path'

/**
 * Paths shared by the Electron main process and the headless server. Keeping
 * this module free of `electron` imports is what lets the web console run on a
 * plain Node.js installation (WSL/Linux, no display server).
 */
export function resolveUserDataDir(): string {
  const override = process.env.SCIARK_USER_DATA?.trim()
  if (override) return override
  if (process.platform === 'win32') {
    const appData = process.env.APPDATA?.trim()
    return join(appData || join(homedir(), 'AppData', 'Roaming'), 'SciArk')
  }
  if (process.platform === 'darwin') {
    return join(homedir(), 'Library', 'Application Support', 'SciArk')
  }
  const config = process.env.XDG_CONFIG_HOME?.trim()
  return join(config || join(homedir(), '.config'), 'SciArk')
}

export function resolveDocumentsDir(): string {
  const override = process.env.SCIARK_DOCUMENTS_DIR?.trim()
  if (override) return override
  return join(homedir(), 'Documents')
}

export function resolveProjectsDir(): string {
  const override = process.env.SCIARK_PROJECTS_DIR?.trim()
  if (override) return override
  return join(resolveDocumentsDir(), 'SciArk Projects')
}
