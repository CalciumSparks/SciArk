import * as Dialog from '@radix-ui/react-dialog'
import type { ReactNode } from 'react'
import { X } from '@phosphor-icons/react'
import { cx } from '@/lib/format'

interface ModalProps {
  open: boolean
  onOpenChange: (open: boolean) => void
  title: ReactNode
  description?: ReactNode
  children: ReactNode
  footer?: ReactNode
  size?: 'default' | 'wide' | 'full'
  closeLabel?: string
  contentClassName?: string
}

export function Modal({
  open,
  onOpenChange,
  title,
  description,
  children,
  footer,
  size = 'default',
  closeLabel = '关闭',
  contentClassName
}: ModalProps): React.JSX.Element {
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className="overlay" />
        <Dialog.Content
          className={cx('modal', size === 'wide' && 'modal--wide', size === 'full' && 'modal--full', contentClassName)}
          aria-describedby={description ? undefined : undefined}
        >
          <div className="modal__head">
            <div>
              <Dialog.Title className="modal__title">{title}</Dialog.Title>
              {description ? <Dialog.Description className="modal__desc">{description}</Dialog.Description> : null}
            </div>
            <Dialog.Close className="modal__close" aria-label={closeLabel}>
              <X size={17} weight="regular" />
            </Dialog.Close>
          </div>
          <div className="modal__body">{children}</div>
          {footer ? <div className="modal__foot">{footer}</div> : null}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  )
}
