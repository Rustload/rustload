import type { Category, CategoryKind } from '$lib/api'

/** Contents recognised by their file extensions. */
export const FILE_TYPES = {
  videos: ['mkv', 'mp4', 'avi', 'mov', 'm4v', 'webm', 'ts', 'm2ts', 'wmv', 'mpg'],
  music: ['mp3', 'flac', 'm4a', 'aac', 'ogg', 'opus', 'wav', 'wma', 'alac', 'aiff'],
  books: ['epub', 'pdf', 'mobi', 'azw3', 'cbz', 'cbr', 'm4b'],
  software: ['exe', 'msi', 'iso', 'dmg', 'pkg', 'deb', 'rpm', 'appimage', 'apk'],
}

export type FileType = keyof typeof FILE_TYPES

/** What a folder receives; `custom` is a mix written by hand, `none` a folder only picked by hand. */
export type Content = Exclude<CategoryKind, ''> | FileType | 'words' | 'custom' | 'none'

/** What Jellyfin, Plex and Kodi expect to find. */
export const LAYOUTS: Record<CategoryKind, string> = {
  '': '',
  series: '{title}/Season {season}',
  movies: '{title} ({year})',
}

/** What names put between two words: `game of thrones` is also `Game.of.Thrones`. */
const GAP = '[ ._-]+'

/** The rule matching any of `words`. */
export function wordsToRule(words: string[]): string {
  return words
    .map((word) =>
      word
        .split(/\s+/)
        .map((part) => part.replace(/[\\^$.|?*+()[\]{}]/g, '\\$&'))
        .join(GAP),
    )
    .join('|')
}

/** The words a rule looks for, or null when it is more than a list of words. */
export function ruleToWords(rule: string): string[] | null {
  if (!rule) return null
  const words = rule.split(/(?<!\\)\|/).map((part) => part.replaceAll(GAP, ' ').replace(/\\([^\w\s])/g, '$1'))
  return words.every((word) => word.trim()) && wordsToRule(words) === rule ? words : null
}

export function contentOf(folder: Pick<Category, 'kind' | 'pattern' | 'extensions'>): Content {
  if (folder.kind) return folder.kind
  if (folder.pattern) return !folder.extensions.length && ruleToWords(folder.pattern) ? 'words' : 'custom'
  if (!folder.extensions.length) return 'none'
  const types = Object.keys(FILE_TYPES) as FileType[]
  return types.find((type) => FILE_TYPES[type].every((ext) => folder.extensions.includes(ext))) ?? 'custom'
}
