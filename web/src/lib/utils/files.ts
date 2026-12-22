/** What stays when a file is renamed, cut like the server does (`src/engine/naming.rs`). */
const SUFFIX =
  /(?:\.part\d+\.rar|\.r\d{2,3}|\.s\d{2}|\.(?:7z|zip)\.\d{3}|\.z\d{2}|\.\d{3}|\.tar\.(?:gz|bz2|xz|zst)|\.[^.]*)$/i

/** `["Heat", ".mkv"]` */
export function splitName(name: string): [string, string] {
  const at = name.search(SUFFIX)
  return at > 0 ? [name.slice(0, at), name.slice(at)] : [name, '']
}

/** The folder a path is in, and its last part, on any system. */
export function splitPath(path: string): [string, string] {
  const at = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
  return [path.slice(0, at) || '/', path.slice(at + 1)]
}

/** Whether `path` is `folder` or inside it. */
export function isInside(path: string, folder: string): boolean {
  const base = folder.replace(/[/\\]+$/, '')
  return path === folder || path.startsWith(`${base}/`) || path.startsWith(`${base}\\`)
}

export function filesPath(path: string | null): string {
  return path ? `/files/${encodeURIComponent(path)}` : '/files'
}
