import ReactMarkdown from 'react-markdown'
import remarkGfm from 'remark-gfm'
import type { ComponentProps } from 'react'
import { cx } from '@/lib/format'

export function Markdown({
  children,
  className,
  dark = false
}: {
  children: string
  className?: string
  dark?: boolean
}): React.JSX.Element {
  return (
    <div className={cx('markdown', dark && 'markdown--dark', className)}>
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ node: _node, ...props }: ComponentProps<'a'> & { node?: unknown }) => (
            <a {...props} target="_blank" rel="noreferrer" onClick={(event) => {
              event.preventDefault()
              if (props.href) void window.sciark.app.openExternal(props.href)
            }} />
          )
        }}
      >
        {children}
      </ReactMarkdown>
    </div>
  )
}
