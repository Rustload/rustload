export type ParsedLinks = { links: string[]; magnets: string[] }

const HTTP_RE = /^https?:\/\/\S+$/i
const MAGNET_RE = /^magnet:\?\S+$/i

/** Splits pasted text into http(s) links and magnets, ignoring anything else and duplicates. */
export function parseLinks(text: string): ParsedLinks {
  const links = new Set<string>()
  const magnets = new Set<string>()
  for (const token of text.split(/\s+/)) {
    const value = token.trim().replace(/^[<("']+|[>)"',;]+$/g, '')
    if (MAGNET_RE.test(value)) magnets.add(value)
    else if (HTTP_RE.test(value) && URL.canParse(value)) links.add(value)
  }
  return { links: [...links], magnets: [...magnets] }
}

export function containsLinks(text: string): boolean {
  const { links, magnets } = parseLinks(text)
  return links.length + magnets.length > 0
}

export function isTorrentFile(file: File): boolean {
  return file.name.toLowerCase().endsWith('.torrent')
}

/** Addresses of the user's own network: private IPs and names only a local resolver knows. */
export function isPrivateAddress(url: string): boolean {
  if (!HTTP_RE.test(url)) return false
  const host = new URL(url).hostname.toLowerCase().replace(/^\[|\]$/g, '')
  if (host.includes(':')) return /^(::1?$|f[cd]|fe[89ab]|::ffff:)/.test(host)
  if (/^\d+\.\d+\.\d+\.\d+$/.test(host)) {
    const [a, b] = host.split('.').map(Number)
    return (
      a === 0 ||
      a === 10 ||
      a === 127 ||
      (a === 100 && b >= 64 && b < 128) ||
      (a === 169 && b === 254) ||
      (a === 172 && b >= 16 && b < 32) ||
      (a === 192 && b === 168)
    )
  }
  return !host.includes('.') || /\.(local|lan|home|internal|intranet|localdomain|home\.arpa)$/.test(host)
}
