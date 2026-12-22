import { apiUrl, request } from './client'
import type {
  Account,
  AddOptions,
  AddRequest,
  AuthStatus,
  CatalogPlugin,
  Category,
  CategoryInput,
  DevicePoll,
  DeviceStart,
  DiagnosticCheck,
  FileMove,
  FileListing,
  LinkInfo,
  LogEntry,
  MediaStatus,
  NotificationTarget,
  Package,
  Plugin,
  PackagePatch,
  Provider,
  RestoreResult,
  Settings,
  Stats,
  System,
  User,
} from './types'

/** Body of `POST /api/accounts`: an API key, or a username and password for `credentials` providers. */
export type AccountInput = { provider: string; label?: string; api_key?: string; username?: string; password?: string }

export { ApiError, apiUrl, onUnauthorized, setTransport } from './client'
export type * from './types'

type Packages = { packages: Package[] }

const get = <T>(path: string, query?: Parameters<typeof apiUrl>[1]) => request<T>('GET', apiUrl(path, query))
const post = <T = void>(path: string, body?: unknown) => request<T>('POST', apiUrl(path), body)
const put = <T = void>(path: string, body?: unknown) => request<T>('PUT', apiUrl(path), body)
const patch = <T = void>(path: string, body?: unknown) => request<T>('PATCH', apiUrl(path), body)
const del = (path: string, query?: Parameters<typeof apiUrl>[1]) => request<void>('DELETE', apiUrl(path, query))

export const api = {
  auth: {
    status: () => get<AuthStatus>('auth/status'),
    setup: (username: string, password: string, code?: string) =>
      post<{ user: User }>('auth/setup', { username, password, code }),
    login: (username: string, password: string, remember: boolean) =>
      post<{ user: User }>('auth/login', { username, password, remember }),
    logout: () => post('auth/logout'),
    changePassword: (current_password: string, new_password: string) =>
      put('auth/password', { current_password, new_password }),
  },

  system: {
    get: () => get<System>('system'),
    installExtractor: () => post<System>('extraction/7zip/install'),
    pause: () => post<System>('queue/pause'),
    resume: () => post<System>('queue/resume'),
  },

  packages: {
    list: () => get<Packages>('packages'),
    addBatch: (packages: AddRequest[]) => post<Packages>('packages/batch', { packages }),
    addTorrents: (files: File[], options: AddOptions) => {
      const form = new FormData()
      for (const file of files) form.append('file', file, file.name)
      form.append('options', JSON.stringify(options))
      return post<Packages>('packages/torrent', form)
    },
    update: (id: number, changes: PackagePatch) => patch<Package>(`packages/${id}`, changes),
    remove: (id: number, files: boolean) => del(`packages/${id}`, { files: files || undefined }),
    pause: (id: number) => post<Package>(`packages/${id}/pause`),
    resume: (id: number) => post<Package>(`packages/${id}/resume`),
    retry: (id: number) => post<Package>(`packages/${id}/retry`),
    extract: (id: number) => post<Package>(`packages/${id}/extract`),
    moveToTop: (id: number) => post(`packages/${id}/move`, { to: 'top' }),
    reorder: (ids: number[]) => post('packages/reorder', { ids }),
    /** Moves a finished download to another folder. */
    changeFolder: (id: number, category_id: number) => post<Package>(`packages/${id}/folder`, { category_id }),
  },

  downloads: {
    pause: (id: number) => post(`downloads/${id}/pause`),
    resume: (id: number) => post(`downloads/${id}/resume`),
    retry: (id: number) => post(`downloads/${id}/retry`),
    rename: (id: number, name: string) => patch(`downloads/${id}`, { name }),
    remove: (id: number) => del(`downloads/${id}`),
  },

  history: {
    list: (q: string, limit: number, offset: number, category: number | null) =>
      get<{ items: Package[]; total: number }>('history', {
        q,
        limit,
        offset,
        category_id: category ?? undefined,
      }),
    clear: () => del('history'),
    remove: (id: number, files: boolean) => del(`history/${id}`, { files: files || undefined }),
    redownload: (id: number) => post<Packages>(`history/${id}/redownload`),
  },

  files: {
    browse: (path: string | null) => get<FileListing>('files', { path: path ?? undefined }),
    createFolder: (path: string, name: string) => post('files/folder', { path, name }),
    rename: (path: string, name: string) => post('files/rename', { path, name }),
    move: (paths: string[], to: string) => post<{ moves: FileMove[] }>('files/move', { paths, to }),
    cancelMove: (id: number) => del(`files/moves/${id}`),
    remove: (paths: string[]) => post('files/delete', { paths }),
  },

  categories: {
    list: () => get<{ categories: Category[]; download_root: string }>('categories'),
    create: (input: CategoryInput) => post<Category>('categories', input),
    update: (id: number, input: CategoryInput) => put<Category>(`categories/${id}`, input),
    remove: (id: number) => del(`categories/${id}`),
    reorder: (ids: number[]) => post('categories/reorder', { ids }),
    /** Where a download with this name would go. */
    preview: (name: string) =>
      get<{ category_id: number | null; path: string }>(`categories/preview?name=${encodeURIComponent(name)}`),
  },

  plugins: {
    list: () => get<{ plugins: Plugin[] }>('plugins'),
    update: (id: string, changes: { enabled?: boolean; settings?: Record<string, string | boolean> }) =>
      put(`plugins/${id}`, changes),
    test: (id: string) => post<{ message: string }>(`plugins/${id}/test`),
    install: (from: { url: string } | { catalog: string }) => post<Plugin>('plugins', from),
    catalog: () => get<{ plugins: CatalogPlugin[] }>('plugin-catalog'),
    remove: (id: string) => del(`plugins/${id}`),
  },

  accounts: {
    list: () => get<{ accounts: Account[]; providers: Provider[] }>('accounts'),
    create: (input: AccountInput) => post<Account>('accounts', { ...input, label: input.label || undefined }),
    update: (
      id: number,
      changes: { label?: string; enabled?: boolean; api_key?: string; username?: string; password?: string },
    ) => put<Account>(`accounts/${id}`, changes),
    remove: (id: number) => del(`accounts/${id}`),
    check: (id: number) => post<Account>(`accounts/${id}/check`),
    reorder: (ids: number[]) => post('accounts/reorder', { ids }),
    deviceStart: (provider: string) => post<DeviceStart>(`accounts/device/${provider}/start`),
    devicePoll: (provider: string, poll_token: string) =>
      post<DevicePoll>(`accounts/device/${provider}/poll`, { poll_token }),
  },

  logs: {
    list: (limit: number) => get<{ entries: LogEntry[] }>('logs', { limit }),
    fileUrl: () => apiUrl('logs/file'),
  },

  settings: {
    get: () => get<Settings>('settings'),
    save: (settings: Settings) => put<Settings>('settings', settings),
    regenerateApiKey: () => post<{ api_key: string }>('settings/api-key'),
  },

  notifications: {
    test: (target: NotificationTarget) => post('notifications/test', target),
  },

  links: {
    check: (urls: string[], scan_pages = false) =>
      post<{ results: LinkInfo[] }>('links/check', { urls, scan_pages: scan_pages || undefined }),
  },

  media: {
    status: () => get<MediaStatus>('media/status'),
    install: () => post<MediaStatus>('media/install'),
    installFfmpeg: () => post<MediaStatus>('media/ffmpeg/install'),
  },

  stats: {
    get: (days: number) => get<Stats>('stats', { days }),
  },

  tools: {
    diagnostics: () => get<{ checks: DiagnosticCheck[] }>('system/diagnostics'),
    backupUrl: () => apiUrl('backup'),
    restore: (backup: unknown, queue: boolean) =>
      request<RestoreResult>('POST', apiUrl('backup/restore', { queue }), backup),
    testTelegram: (token: string) => post<{ username: string }>('integrations/telegram/test', { token }),
  },

  eventsUrl: () => apiUrl('events'),
}
