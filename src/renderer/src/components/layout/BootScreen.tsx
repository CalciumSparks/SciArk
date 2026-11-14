import { LogoMark } from '@/components/brand/Logo'
import { formatCoordinates, useGeoLocation } from '@/lib/geo'

export function BootScreen(): React.JSX.Element {
  const geo = useGeoLocation()
  return (
    <div className="boot-screen">
      <div className="boot-screen__grid" aria-hidden />
      <div className="boot-screen__inner">
        <div className="boot-logo">
          <LogoMark size={46} tone="signal" />
          <span className="boot-logo__pulse" />
        </div>
        <div className="eyebrow" style={{ color: 'rgba(242,239,230,.4)' }}>SCIARK / RESEARCH VESSEL</div>
        <h1 className="boot-title">智研方舟</h1>
        <div className="boot-route" aria-hidden>
          <span />
          <span />
          <span />
          <span />
          <span />
        </div>
        <div className="boot-desc">
          正在展开研究航图
          <span className="boot-dots"><i /><i /><i /></span>
        </div>
      </div>
      <div className="boot-coords mono">{formatCoordinates(geo)} · LOCAL WORKBENCH</div>
    </div>
  )
}

