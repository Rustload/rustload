function currentPath(): string {
  const hash = window.location.hash.replace(/^#/, '')
  return hash.startsWith('/') ? hash : `/${hash}`
}

class Router {
  path = $state(currentPath())
  segments = $derived(this.path.split('/').filter(Boolean))

  constructor() {
    window.addEventListener('hashchange', () => {
      this.path = currentPath()
    })
  }

  go(path: string): void {
    if (path !== this.path) window.location.hash = path
  }

  /** Goes to `path` without leaving the current address in the browser history. */
  replace(path: string): void {
    window.history.replaceState(null, '', this.href(path))
    this.path = path
  }

  href(path: string): string {
    return `#${path}`
  }
}

export const router = new Router()
