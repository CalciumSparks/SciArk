import { useAppStore } from '@/store/app'
import { formatCoordinates, useGeoLocation } from '@/lib/geo'
import { daysSince } from '@/lib/format'
import { LogoMark } from '@/components/brand/Logo'

export function TitleBar(): React.JSX.Element {
  const project = useAppStore((s) => s.projects.find((p) => p.id === s.activeProjectId) ?? null)
  const hasKey = useAppStore((s) => Boolean(s.settings?.ai.hasApiKey))
  const day = project ? daysSince(project.createdAt) : null
  const geo = useGeoLocation()

  return (
    <header className="titlebar">
      <div className="titlebar__brand">
        <LogoMark size={20} tone="signal" className="titlebar__mark" />
        <span className="titlebar__wordmark">
          <span className="titlebar__name">智研方舟</span>
          <span className="titlebar__en">SciArk</span>
        </span>
      </div>
      <div className="titlebar__center">
        <span className="dot" />
        {project ? (
          <>
            <span className="titlebar__project">{project.title}</span>
            <span>·</span>
            <span>航行第 {day} 天</span>
          </>
        ) : (
          <span>建立你的第一张研究航图</span>
        )}
        <span style={{ marginLeft: 'auto', letterSpacing: '.08em' }}>{formatCoordinates(geo)}</span>
      </div>
      <div className="titlebar__right">
        <span>{hasKey ? 'AI ENGINE READY' : 'AI NOT CONNECTED'}</span>
        <span className="tick" />
        <span>LOCAL-FIRST</span>
      </div>
    </header>
  )
}

