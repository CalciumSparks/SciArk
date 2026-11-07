import type { ReactNode } from 'react'
import { cx } from '@/lib/format'

export function Field({
  label,
  hint,
  error,
  htmlFor,
  children,
  className
}: {
  label?: ReactNode
  hint?: ReactNode
  error?: ReactNode
  htmlFor?: string
  children: ReactNode
  className?: string
}): React.JSX.Element {
  return (
    <div className={cx('field', className)}>
      {label ? (
        <label className="label" htmlFor={htmlFor}>
          {label}
        </label>
      ) : null}
      {children}
      {error ? <div className="error-text">{error}</div> : hint ? <div className="hint">{hint}</div> : null}
    </div>
  )
}

export function Switch({
  checked,
  onChange,
  label,
  disabled
}: {
  checked: boolean
  onChange: (checked: boolean) => void
  label: string
  disabled?: boolean
}): React.JSX.Element {
  return (
    <label className="switch" title={label}>
      <input
        type="checkbox"
        checked={checked}
        disabled={disabled}
        aria-label={label}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      <span className="switch__track" />
    </label>
  )
}

export function EmptyState({
  index,
  title,
  description,
  action,
  compact = false
}: {
  index?: string
  title: ReactNode
  description?: ReactNode
  action?: ReactNode
  compact?: boolean
}): React.JSX.Element {
  return (
    <div className={cx('empty-state', compact && 'empty-state--compact')}>
      {index ? <span className="empty-state__index mono">{index}</span> : null}
      <h3 className="empty-state__title serif">{title}</h3>
      {description ? <p className="empty-state__desc">{description}</p> : null}
      {action ? <div className="empty-state__action">{action}</div> : null}
    </div>
  )
}

export function Spinner({ light = false, size = 18 }: { light?: boolean; size?: number }): React.JSX.Element {
  return (
    <span
      className={cx('spinner', light && 'spinner--light')}
      style={{ width: size, height: size }}
      role="status"
      aria-label="加载中"
    />
  )
}

export function LoadingRows({ count = 3 }: { count?: number }): React.JSX.Element {
  return (
    <div className="loading-rows" aria-hidden>
      {Array.from({ length: count }).map((_, i) => (
        <div key={i} className="loading-row">
          <div className="skeleton" style={{ width: '42%', height: 12, marginBottom: 9 }} />
          <div className="skeleton" style={{ width: '88%', height: 10, marginBottom: 6 }} />
          <div className="skeleton" style={{ width: '64%', height: 10 }} />
        </div>
      ))}
    </div>
  )
}
