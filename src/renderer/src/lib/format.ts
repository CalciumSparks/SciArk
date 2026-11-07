export function cx(...names: (string | false | null | undefined)[]): string {
  return names.filter(Boolean).join(' ')
}

export function formatDate(iso: string | null | undefined, withTime = false): string {
  if (!iso) return '—'
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return '—'
  return new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    ...(withTime ? { hour: '2-digit', minute: '2-digit', hour12: false } : {})
  })
    .format(date)
    .replace(/\//g, '.')
}

export function formatShortDate(iso: string | null | undefined): string {
  if (!iso) return '—'
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return '—'
  return `${date.getMonth() + 1}月${date.getDate()}日`
}

export function timeAgo(iso: string | null | undefined): string {
  if (!iso) return '—'
  const date = new Date(iso).getTime()
  if (Number.isNaN(date)) return '—'
  const seconds = Math.max(0, Math.round((Date.now() - date) / 1000))
  if (seconds < 45) return '刚刚'
  if (seconds < 3600) return `${Math.round(seconds / 60)} 分钟前`
  if (seconds < 86400) return `${Math.round(seconds / 3600)} 小时前`
  if (seconds < 86400 * 7) return `${Math.round(seconds / 86400)} 天前`
  return formatShortDate(iso)
}

export function greeting(): string {
  const hour = new Date().getHours()
  if (hour < 6) return '夜深了'
  if (hour < 11) return '早上好'
  if (hour < 14) return '午间好'
  if (hour < 18) return '下午好'
  return '晚上好'
}

export function todayLabel(): string {
  const date = new Date()
  return `${date.getFullYear()} · ${String(date.getMonth() + 1).padStart(2, '0')} · ${String(date.getDate()).padStart(2, '0')}`
}

export function daysSince(iso: string): number {
  const start = new Date(iso).getTime()
  if (Number.isNaN(start)) return 1
  return Math.max(1, Math.ceil((Date.now() - start) / 86400000))
}

export function initials(name: string): string {
  const trimmed = (name || '').trim()
  if (!trimmed) return '研'
  if (/^[\u3400-\u9fff]/.test(trimmed)) return trimmed.slice(-1)
  const parts = trimmed.split(/\s+/)
  return parts
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? '')
    .join('')
}

export function splitAuthors(authors: string[]): string {
  if (!authors.length) return '作者未提供'
  if (authors.length <= 3) return authors.join('、')
  return `${authors.slice(0, 3).join('、')} 等`
}

export function safeHost(url: string | null | undefined): string {
  if (!url) return ''
  try {
    return new URL(url).hostname.replace(/^www\./, '')
  } catch {
    return ''
  }
}

export function truncate(text: string, max = 100): string {
  if (text.length <= max) return text
  return `${text.slice(0, max - 1)}…`
}

export function wordCount(text: string): number {
  return text.replace(/\s/g, '').length
}

export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

export function uid(prefix = ''): string {
  return `${prefix}${crypto.randomUUID()}`
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value))
}

export function scrollToTop(): void {
  document.querySelector('.content-scroll')?.scrollTo({ top: 0, behavior: 'smooth' })
}
