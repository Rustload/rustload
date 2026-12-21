export type ConfirmOptions = {
  title: string
  body?: string
  confirmLabel: string
  danger?: boolean
  /** Optional checkbox shown under the message (e.g. "also delete files"). */
  checkbox?: string
}

export type ConfirmResult = { confirmed: boolean; checked: boolean }

type PendingConfirm = ConfirmOptions & { resolve: (result: ConfirmResult) => void }

class Ui {
  shortcutsOpen = $state(false)
  confirmRequest = $state<PendingConfirm | null>(null)

  /** Opens the shared confirmation dialog and resolves when the user answers. */
  confirm(options: ConfirmOptions): Promise<ConfirmResult> {
    this.confirmRequest?.resolve({ confirmed: false, checked: false })
    return new Promise((resolve) => {
      this.confirmRequest = { ...options, resolve }
    })
  }

  answerConfirm(result: ConfirmResult): void {
    const request = this.confirmRequest
    this.confirmRequest = null
    request?.resolve(result)
  }
}

export const ui = new Ui()

class Clock {
  now = $state(Date.now())

  constructor() {
    setInterval(() => (this.now = Date.now()), 1000)
  }
}

/** Shared 1 Hz clock for countdowns and finish times. */
export const clock = new Clock()
