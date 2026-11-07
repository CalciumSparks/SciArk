import { AGENT_BY_ID } from '@shared/agents'
import type { AgentId } from '@shared/types'
import { cx } from '@/lib/format'

export function AgentBadge({
  agentId,
  active = false,
  compact = false
}: {
  agentId: AgentId
  active?: boolean
  compact?: boolean
}): React.JSX.Element {
  const agent = AGENT_BY_ID[agentId]
  return (
    <span className={cx('agent-badge', active && 'is-active', compact && 'agent-badge--compact')}>
      <span className="agent-badge__dot" style={{ background: agent.accent }} />
      <span>{agent.name}</span>
      {!compact ? <span className="agent-badge__en mono">{agent.englishName}</span> : null}
    </span>
  )
}

export function Seal({
  label = '校',
  done = false,
  small = false
}: {
  label?: string
  done?: boolean
  small?: boolean
}): React.JSX.Element {
  return (
    <span className={cx('seal', done && 'is-done', small && 'seal--sm')} aria-hidden>
      <span className="seal__inner">{label}</span>
    </span>
  )
}
