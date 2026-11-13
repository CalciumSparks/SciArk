import '@/styles/base.css'
import '@/styles/components.css'
import '@/styles/layout.css'
import '@/styles/pages.css'
import '@/styles/literature.css'
import '@/styles/design.css'
import '@/styles/data.css'
import '@/styles/collab.css'
import '@/styles/charts.css'
import '@/styles/writing.css'
import '@/styles/onboarding.css'
import '@/styles/knowledge.css'
import '@/styles/agents.css'
import '@/styles/settings.css'
import '@/styles/refinement.css'
import '@/styles/themes.css'
import { installWebBridge } from '@/lib/webBridge'
import { StrictMode, Component, type ErrorInfo, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App'

const isWebClient = !('sciark' in window) && location.protocol.startsWith('http')
installWebBridge()
if (isWebClient && 'serviceWorker' in navigator) {
  window.addEventListener('load', () => {
    navigator.serviceWorker.register('/sw.js').catch((error) => {
      console.warn('[SciArk] service worker registration failed', error)
    })
  })
}
import { Button } from '@/components/ui/Button'

class Boundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null }

  static getDerivedStateFromError(error: Error): { error: Error } {
    return { error }
  }

  componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error('[SciArk] render error', error, info)
  }

  render(): ReactNode {
    if (this.state.error) {
      return (
        <div className="boot-screen">
          <div className="boot-screen__inner">
            <div className="eyebrow" style={{ color: 'rgba(242,239,230,.45)' }}>UI / INTERRUPTED</div>
            <h1 className="boot-title" style={{ fontSize: 40 }}>这一页没有画完</h1>
            <p className="boot-desc" style={{ maxWidth: 460, textAlign: 'center' }}>
              {this.state.error.message}
              <br />本地数据不受影响，可以重新载入界面。
            </p>
            <Button variant="signal" onClick={() => window.location.reload()}>重新载入</Button>
          </div>
        </div>
      )
    }
    return this.props.children
  }
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <Boundary>
      <App />
    </Boundary>
  </StrictMode>
)







