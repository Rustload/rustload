import { i18n } from './index.svelte'
import { phrases } from './server.fr'

/** `{}` in the phrases; `{title}` and the like are part of the text. */
const HOLE = '{}'

type Pattern = { match: RegExp; to: string }
let patterns: Pattern[] | undefined

function compile(): Pattern[] {
  const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  return (
    Object.entries(phrases)
      .filter(([from]) => from.includes(HOLE))
      // The most precise first: "link unavailable: {}" before "{}: {}".
      .sort(([a], [b]) => b.replaceAll(HOLE, '').length - a.replaceAll(HOLE, '').length)
      .map(([from, to]) => ({ match: new RegExp(`^${from.split(HOLE).map(literal).join('(.*?)')}$`, 's'), to }))
  )
}

/** A message of the server in the language of the interface; unknown ones stay in English. */
export function say(text: string): string {
  if (i18n.locale !== 'fr') return text
  if (Object.hasOwn(phrases, text)) return phrases[text]
  patterns ??= compile()
  for (const { match, to } of patterns) {
    const values = match.exec(text)?.slice(1)
    if (values) return to.replaceAll(HOLE, () => say(values.shift() ?? ''))
  }
  return text
}
