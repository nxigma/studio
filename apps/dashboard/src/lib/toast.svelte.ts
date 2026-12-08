export type ToastKind = 'info' | 'success' | 'error'

export interface ToastItem {
  id: number
  message: string
  kind: ToastKind
}

let nextId = 1

class ToastStore {
  items = $state<ToastItem[]>([])

  push(message: string, kind: ToastKind = 'info') {
    const id = nextId++
    this.items.push({ id, message, kind })
    if (this.items.length > 4) this.items.shift()
    setTimeout(() => this.dismiss(id), 3200)
  }

  dismiss(id: number) {
    const idx = this.items.findIndex((t) => t.id === id)
    if (idx >= 0) this.items.splice(idx, 1)
  }
}

export const toast = new ToastStore()
