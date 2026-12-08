interface ConfirmOptions {
  title: string
  detail: string
  confirmLabel?: string
  danger?: boolean
}

class ConfirmStore {
  pending = $state<(ConfirmOptions & { resolve: (ok: boolean) => void }) | null>(null)

  ask(opts: ConfirmOptions): Promise<boolean> {
    if (this.pending) this.pending.resolve(false)
    return new Promise((resolve) => {
      this.pending = { ...opts, resolve }
    })
  }

  answer(ok: boolean) {
    const p = this.pending
    this.pending = null
    p?.resolve(ok)
  }
}

export const confirmDialog = new ConfirmStore()
