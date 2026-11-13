import { createRequire } from 'node:module'

type ElectronApi = typeof import('electron')

let cached: ElectronApi | null | undefined

/**
 * Returns the Electron API when running inside Electron, and `null` when the
 * same modules are loaded by the plain Node.js headless server. The dynamic
 * require keeps `electron` out of the server's static import graph: in Node the
 * package resolves to a path string, not an API object.
 */
export function electronApi(): ElectronApi | null {
  if (cached !== undefined) return cached
  if (!process.versions.electron) {
    cached = null
    return cached
  }
  try {
    const require = createRequire(process.cwd() + '/')
    const loaded = require('electron') as ElectronApi | string
    cached = typeof loaded === 'string' ? null : loaded
  } catch {
    cached = null
  }
  return cached
}

export function requireElectron(feature: string): ElectronApi {
  const api = electronApi()
  if (!api) throw new Error(`${feature} 仅在桌面应用中可用。请使用桌面版，或改用网页端的上传/下载操作。`)
  return api
}
