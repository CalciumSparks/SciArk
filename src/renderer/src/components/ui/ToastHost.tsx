import { CheckCircle, Info, WarningCircle, X } from '@phosphor-icons/react'
import { useToastStore } from '@/store/toast'

export function ToastHost(): React.JSX.Element {
  const toasts = useToastStore((state) => state.toasts)
  const remove = useToastStore((state) => state.remove)
  return (
    <div className="toast-stack" aria-live="polite" aria-atomic="false">
      {toasts.map((toast) => (
        <div key={toast.id} className={`toast toast--${toast.kind}`}>
          {toast.kind === 'success' ? (
            <CheckCircle size={16} weight="regular" style={{ flex: '0 0 auto', marginTop: 1 }} />
          ) : toast.kind === 'error' ? (
            <WarningCircle size={16} weight="regular" style={{ flex: '0 0 auto', marginTop: 1 }} />
          ) : (
            <Info size={16} weight="regular" style={{ flex: '0 0 auto', marginTop: 1 }} />
          )}
          <span>{toast.message}</span>
          <button type="button" className="toast__close" onClick={() => remove(toast.id)} aria-label="关闭提示">
            <X size={13} />
          </button>
        </div>
      ))}
    </div>
  )
}
