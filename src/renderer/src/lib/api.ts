import type { SciArkAPI } from '@shared/ipc'

export function getAPI(): SciArkAPI {
  if (!window.sciark) {
    throw new Error('SciArk 桌面桥接不可用。请通过 Electron 应用启动。')
  }
  return window.sciark
}

export function readableError(error: unknown): string {
  if (!error) return '操作失败。'
  if (typeof error === 'string') return error
  if (error instanceof Error) {
    const message = error.message || '操作失败。'
    return message.replace(/^Error invoking remote method '[^']+': (Error: )?/, '')
  }
  return String(error)
}

export function userFacingError(error: unknown): string {
  const message = readableError(error)
  if (/net::ERR|Failed to fetch|fetch failed/i.test(message)) {
    return '网络连接失败。请检查网络后重试；本地数据与已输入内容不会丢失。'
  }
  if (/429|RATE_LIMIT|频繁/i.test(message) && /文献|检索/.test(message)) {
    return '该免费文献源暂时限流。可减少来源、稍后重试，或在设置中配置 Semantic Scholar Key。'
  }
  return message
}
