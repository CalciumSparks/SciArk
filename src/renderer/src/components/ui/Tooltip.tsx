import * as RadixTooltip from '@radix-ui/react-tooltip'
import type { ReactNode } from 'react'

interface TooltipProps {
  content: ReactNode
  children: ReactNode
  side?: 'top' | 'bottom' | 'left' | 'right'
  delay?: number
}

export function TooltipProvider({ children }: { children: ReactNode }): React.JSX.Element {
  return (
    <RadixTooltip.Provider delayDuration={320} skipDelayDuration={120}>
      {children}
    </RadixTooltip.Provider>
  )
}

export function Tooltip({ content, children, side = 'top', delay = 350 }: TooltipProps): React.JSX.Element {
  return (
    <RadixTooltip.Root delayDuration={delay}>
      <RadixTooltip.Trigger asChild>{children}</RadixTooltip.Trigger>
      <RadixTooltip.Portal>
        <RadixTooltip.Content className="tooltip" side={side} sideOffset={6}>
          {content}
          <RadixTooltip.Arrow style={{ fill: 'var(--ink)' }} />
        </RadixTooltip.Content>
      </RadixTooltip.Portal>
    </RadixTooltip.Root>
  )
}
