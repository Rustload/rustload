// Checks that the server still says what src/lib/i18n/server.fr.ts translates.
import { readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { phrases } from '../src/lib/i18n/server.fr.ts'

const root = join(import.meta.dirname, '../..')
const files = (dir) =>
    readdirSync(join(root, dir), { recursive: true })
        .filter((name) => /\.(rs|js)$/.test(name))
        .map((name) => readFileSync(join(root, dir, name), 'utf8'))
const said = [...files('src'), ...files('plugins')]
    .join('\n')
    // Lines of Rust continued with a backslash, and escapes.
    .replace(/\\\n\s*/g, '')
    .replace(/\\(["'])/g, '$1')
    .replaceAll('{{', '{')
    .replaceAll('}}', '}')

const gone = Object.keys(phrases).filter((phrase) =>
    phrase
        .split('{}')
        // Punctuation often comes from the sentence around.
        .map((part) => part.replace(/^[\s:.;(),]+|[\s:.;(),]+$/g, ''))
        .some((part) => part.length > 4 && !said.includes(part)),
)
const holes = (text) => text.split('{}').length
const uneven = Object.keys(phrases).filter((phrase) => holes(phrase) !== holes(phrases[phrase]))
for (const phrase of gone) console.error(`the server no longer says: ${phrase}`)
for (const phrase of uneven) console.error(`not the same number of {}: ${phrase}`)
if (gone.length || uneven.length) process.exit(1)
