interface MarkProps {
  size?: number
  className?: string
  tone?: 'ink' | 'paper' | 'signal'
}

export function LogoMark({ size = 26, className, tone = 'ink' }: MarkProps): React.JSX.Element {
  const color = tone === 'paper' ? '#F2EFE6' : tone === 'signal' ? '#D9ED72' : '#17201C'
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 40 40"
      fill="none"
      className={className}
      aria-hidden="true"
    >
      <circle cx="20" cy="20" r="18.25" stroke={color} strokeOpacity=".38" strokeWidth="1.1" />
      <path d="M20 1.75v4.4M20 33.85v4.4M1.75 20h4.4M33.85 20h4.4" stroke={color} strokeOpacity=".38" strokeWidth="1.1" />
      <path d="M11.9 27.7L20 10.3l8.1 17.4" stroke={color} strokeWidth="1.55" strokeLinejoin="round" />
      <path d="M16.1 22.7h7.8" stroke={color} strokeWidth="1.55" strokeLinecap="round" />
      <circle cx="20" cy="20" r="2.1" fill="#C84B31" />
      <path d="M27.4 12.6l4.1-4.1" stroke={color} strokeOpacity=".55" strokeWidth="1" strokeDasharray="1.5 2.2" />
    </svg>
  )
}

export function Wordmark({ light = false, compact = false }: { light?: boolean; compact?: boolean }): React.JSX.Element {
  return (
    <span className={`wordmark ${light ? 'wordmark--light' : ''}`}>
      <LogoMark size={compact ? 21 : 27} tone={light ? 'paper' : 'ink'} />
      <span className="wordmark__text">
        <span className="wordmark__zh">智研方舟</span>
        {!compact ? <span className="wordmark__en">SCIARK</span> : null}
      </span>
    </span>
  )
}

export function Compass({ size = 58, darker = false }: { size?: number; darker?: boolean }): React.JSX.Element {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" fill="none" aria-hidden="true" className="compass">
      <circle cx="32" cy="32" r="28" stroke={darker ? '#46584d' : 'var(--line-strong)'} strokeWidth=".8" />
      <circle cx="32" cy="32" r="23.5" stroke={darker ? '#3d4e44' : 'var(--line)'} strokeWidth=".6" strokeDasharray="1 3" />
      <path d="M32 4v6M32 54v6M4 32h6M54 32h6" stroke={darker ? '#5f7164' : 'var(--muted)'} strokeWidth=".8" />
      <path d="M32 17l4.8 12.2L49 34l-12.2 4.8L32 51l-4.8-12.2L15 34l12.2-4.8L32 17z" stroke={darker ? '#7d8e80' : 'var(--ink-faint)'} strokeWidth=".8" />
      <path d="M32 26.2l2.6 3.2L32 37.8l-2.6-8.4 2.6-3.2z" fill={darker ? '#D9ED72' : '#C84B31'} />
      <text x="32" y="11.5" textAnchor="middle" fill={darker ? '#7d8e80' : 'var(--muted)'} fontSize="4" fontFamily="monospace">N</text>
    </svg>
  )
}

export function RouteGlyph({ width = 120 }: { width?: number }): React.JSX.Element {
  return (
    <svg width={width} height={30} viewBox="0 0 120 30" fill="none" aria-hidden="true">
      <path d="M2 23C20 23 20 7 38 7s18 16 36 16 20-15 44-15" stroke="currentColor" strokeWidth="1" strokeDasharray="2 3" />
      <circle cx="2" cy="23" r="2.5" fill="currentColor" />
      <circle cx="74" cy="23" r="2.5" fill="currentColor" />
      <path d="M102 6l2.5 2.5L102 11l-2.5-2.5L102 6z" fill="currentColor" />
    </svg>
  )
}

export function StageGlyph({ stage, active = false }: { stage: number; active?: boolean }): React.JSX.Element {
  return (
    <span className={`stage-glyph ${active ? 'is-active' : ''}`} aria-hidden>
      <span className="stage-glyph__outer" />
      <span className="stage-glyph__inner" />
      <span className="stage-glyph__index mono">{String(stage).padStart(2, '0')}</span>
    </span>
  )
}
