import { create } from 'zustand'

export type ToastKind = 'success' | 'error' | 'info'

export interface ToastItem {
  id: string
  kind: ToastKind
  message: string
  createdAt: number
}

interface ToastState {
  toasts: ToastItem[]
  push: (message: string, kind?: ToastKind) => string
  remove: (id: string) => void
}

const timers = new Map<string, ReturnType<typeof setTimeout>>()

export const useToastStore = create<ToastState>((set, get) => ({
  toasts: [],
  push: (message, kind = 'info') => {
    const id = crypto.randomUUID()
    const item: ToastItem = { id, kind, message, createdAt: Date.now() }
    set({ toasts: [...get().toasts.slice(-3), item] })
    const timer = setTimeout(() => {
      get().remove(id)
    }, kind === 'error' ? 7200 : 4200)
    timers.set(id, timer)
    return id
  },
  remove: (id) => {
    const timer = timers.get(id)
    if (timer) clearTimeout(timer)
    timers.delete(id)
    set({ toasts: get().toasts.filter((t) => t.id !== id) })
  }
}))

export const toast = {
  success(message: string): string {
    return useToastStore.getState().push(message, 'success')
  },
  error(message: string): string {
    return useToastStore.getState().push(message, 'error')
  },
  info(message: string): string {
    return useToastStore.getState().push(message, 'info')
  }
}
