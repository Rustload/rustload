// Builds the site into dist/: the home page, public/ as it is, and docs/ from the Markdown files of the repository,
// in English (docs/) and in French (docs/fr/).
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, normalize } from 'node:path'
import { Marked } from 'marked'
import { groups, summaries } from './pages.mjs'
import { words } from './words.mjs'

const HERE = import.meta.dirname
const ROOT = join(HERE, '..')
const OUT = join(HERE, 'dist')
const SOURCE = 'https://github.com/rustload/rustload'
const LANGS = ['en', 'fr']

const read = (file) => readFileSync(join(ROOT, file), 'utf8')
const escape = (text) => text.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c])
/** The text of a page of ours, for the search: what is between the tags. */
const plain = (html) =>
  html
    .split('<')
    .map((part, i) => (i ? part.slice(part.indexOf('>') + 1) : part))
    .join('')
    .replace(/&(amp|lt|gt|quot|#39);/g, (_, name) => ({ amp: '&', lt: '<', gt: '>', quot: '"', '#39': "'" })[name])

/** The anchor GitHub gives a heading, so that the same links work in both places. */
const anchor = (text) =>
  text
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, '')
    .replace(/\s/g, '-')

/** Code with one element per line, so that a long one wraps under its own indent. The line break stays in it, to be copied.
 *  An address breaks after a “/” first. */
const byLine = (code) => code.replace(/(?<!<)\/(?=\w)/g, '/<wbr>').replace(/^( *).*(\n|$)/gm, (line, indent) => line && `<span${indent && ` style="--in: ${indent.length}"`}>${line}</span>`)

const inFrench = (file) => (file.endsWith('README.md') ? file.replace('.md', '.fr.md') : file.replace('docs/', 'docs/fr/'))

const marked = new Marked()
const files = new Map()

/** A file cut at its "##" headings: `intro`, then `sections` by title. */
function cut(file) {
  if (files.has(file)) return files.get(file)
  const sections = []
  const intro = []
  for (const token of marked.lexer(read(file))) {
    if (token.type === 'heading' && token.depth === 1) continue
    if (token.type === 'heading' && token.depth === 2) sections.push({ title: token.text, tokens: [] })
    ;(sections.at(-1)?.tokens ?? intro).push(token)
  }
  files.set(file, { intro, sections })
  return files.get(file)
}

// ---- where every heading ends up ----
const places = new Map() // "docs/fr/install.md#docker" -> "fr/install.html#docker", below docs/

function pagesIn(lang) {
  const n = LANGS.indexOf(lang)
  const base = lang === 'fr' ? 'fr/' : ''
  const pages = groups.flatMap((group) => group.pages).map((page) => {
    if (n && page.english) return { ...page, lang, title: page.title[n], about: page.about[n], elsewhere: `../${page.slug}.html` }
    const file = n ? inFrench(page.file) : page.file
    const { intro, sections } = cut(file)
    const english = cut(page.file).sections
    if (page.sections && english.length !== sections.length) {
      throw new Error(`${file} has ${sections.length} sections, ${page.file} has ${english.length}`)
    }
    // Sections are named in English, and at the same place in both files.
    const mine = page.sections
      ? page.sections.map((title) => {
          const index = english.findIndex((s) => s.title === title)
          if (index < 0) throw new Error(`${page.file} has no section “${title}” (site/pages.mjs)`)
          english[index].used = true
          return sections[index]
        })
      : sections
    const done = { ...page, lang, file, title: page.title[n], about: page.about[n], path: `${base}${page.slug}.html` }
    done.tokens = [...(page.sections ? [] : intro), ...mine.flatMap((s) => s.tokens)]
    if (!page.sections) places.set(file, done.path)
    // The only section of a page is the page: its title goes, what is below moves up.
    if (page.sections?.length === 1) {
      done.id = anchor(done.tokens[0].text)
      places.set(`${file}#${done.id}`, done.path)
      done.tokens = done.tokens.slice(1)
      for (const token of done.tokens) if (token.type === 'heading') token.depth -= 1
    }
    for (const token of done.tokens) {
      if (token.type === 'heading') places.set(`${file}#${anchor(token.text)}`, `${done.path}#${anchor(token.text)}`)
    }
    return done
  })
  const split = n ? inFrench('docs/configuration.md') : 'docs/configuration.md'
  places.set(split, `${base}environment.html`)
  cut('docs/configuration.md').sections.forEach((section, index) => {
    const slug = summaries[section.title]
    if (slug) places.set(`${split}#${anchor(cut(split).sections[index].title)}`, `${base}${slug}.html`)
    else if (!section.used) throw new Error(`docs/configuration.md: “${section.title}” is on no page (site/pages.mjs)`)
  })
  return pages
}

const pages = Object.fromEntries(LANGS.map((lang) => [lang, pagesIn(lang)]))

let current

/** From the page being written to `path`, below docs/. */
const here = (path) => (current.lang === 'en' ? path : path.startsWith('fr/') ? path.slice(3) : `../${path}`)

function resolve(href, file) {
  if (/^[a-z]+:/.test(href)) return href
  const [path, hash] = href.split('#')
  const target = path ? normalize(join(dirname(file), path)) : file
  const known = places.get(hash ? `${target}#${hash}` : target)
  if (known) return here(known)
  const isPage = [...places.keys()].some((key) => key.split('#')[0] === target)
  if ((hash && isPage) || !existsSync(join(ROOT, target))) throw new Error(`${file}: broken link ${href}`)
  return `${SOURCE}/blob/main/${target}${hash ? `#${hash}` : ''}`
}

// ---- pages ----
marked.use({
  renderer: {
    heading({ tokens, depth, text }) {
      const id = anchor(text)
      return `<h${depth} id="${id}"><a href="#${id}">${this.parser.parseInline(tokens)}</a></h${depth}>\n`
    },
    link({ href, tokens }) {
      return `<a href="${escape(resolve(href, current.file))}">${this.parser.parseInline(tokens)}</a>`
    },
    code({ text }) {
      const lines = text.split('\n')
      if (/[│┌└─▶▼]/.test(text)) {
        const wide = Math.max(...lines.map((line) => line.length))
        return `<div class="code drawing" style="--wide: ${wide}"><pre>${escape(text)}</pre></div>\n`
      }
      return `<div class="code"><button type="button" class="copy">${words[current.lang].copy}</button><pre>${byLine(escape(text))}</pre></div>\n`
    },
    // A long name may break after a “_”, not anywhere.
    codespan({ text }) {
      return `<code>${escape(text).replace(/_(?=\w)/g, '_<wbr>')}</code>`
    },
    table(token) {
      const inline = (cell) => this.parser.parseInline(cell.tokens)
      const titles = token.header.map(inline)
      const row = (cells) => `<tr>${cells.map((c, i) => `<td data-column="${escape(plain(titles[i]))}">${inline(c)}</td>`).join('')}</tr>`
      return `<div class="table"><table><thead><tr>${titles.map((t) => `<th>${t}</th>`).join('')}</tr></thead><tbody>${token.rows.map(row).join('')}</tbody></table></div>\n`
    },
  },
})

// The site follows the main branch: until the release, it is ahead of the version people download.
const ahead = /^## \[Unreleased\]\s+(?!## )\S/m.test(read('CHANGELOG.md'))
const version = read('Cargo.toml').match(/^version = "(.+)"/m)[1]
const notice = (lang) => (ahead ? `<p class="notice">${words[lang].ahead.replace('{version}', version)}</p>` : '')

const template = readFileSync(join(HERE, 'docs.html'), 'utf8')
const download = readFileSync(join(HERE, 'index.html'), 'utf8')
const logo = readFileSync(join(HERE, 'logo.svg'), 'utf8').trim()

function write(path, page) {
  const lang = page.lang
  const values = {
    ...Object.fromEntries(Object.entries(words[lang]).map(([key, text]) => [`w_${key}`, escape(text)])),
    lang,
    otherLang: lang === 'en' ? 'fr' : 'en',
    up: lang === 'en' ? '../' : '../../',
    logo,
    notice: notice(lang),
    ...page,
  }
  writeFileSync(join(OUT, 'docs', path), template.replace(/{{(\w+)}}/g, (_, name) => values[name] ?? ''))
}

const link = (page) => (page.elsewhere ? page.elsewhere : `${page.slug}.html`)

function menu(lang, slug) {
  let i = 0
  return groups
    .map((group) => {
      const links = group.pages.map(() => {
        const page = pages[lang][i++]
        return `<a href="${link(page)}"${page.slug === slug ? ' aria-current="page"' : ''}>${escape(page.title)}</a>`
      })
      return `<p>${group.title[LANGS.indexOf(lang)]}</p>\n${links.join('\n')}`
    })
    .join('\n')
}

rmSync(OUT, { recursive: true, force: true })
cpSync(join(HERE, 'public'), OUT, { recursive: true })
mkdirSync(join(OUT, 'docs/fr'), { recursive: true })
cpSync(join(ROOT, 'extension/fonts/mona-sans-latin-wdth-normal.woff2'), join(OUT, 'mona-sans.woff2'))
cpSync(join(ROOT, 'extension/fonts/OFL.txt'), join(OUT, 'OFL.txt'))

// The home page holds both languages in its attributes. English is also written in the page, with a
// link behind every button, for whoever has no script.
writeFileSync(
  join(OUT, 'index.html'),
  download
    .replace('{{logo}}', logo)
    .replace(/(<pre[^>]*>)(.*?)(?=<\/pre>)/s, (_, tag, code) => tag + byLine(code))
    .replace('{{notice}}', ahead ? `<p class="notice" data-en="${escape(words.en.pictured)}" data-fr="${escape(words.fr.pictured)}"></p>` : '')
    .replace(/<a ([^>]*)data-file=/g, `<a $1href="${SOURCE}/releases/latest" data-file=`)
    .replace(/(<(\w+)(?:[^>"]|"[^"]*")*?\sdata-en="([^"]*)"(?:[^>"]|"[^"]*")*>)(?=<\/\2>)/g, '$1$3'),
)

for (const lang of LANGS) {
  const w = words[lang]
  const base = lang === 'fr' ? 'fr/' : ''
  /** One entry per heading, for the search: [address, page, heading, text]. */
  const index = []
  const written = pages[lang].filter((page) => !page.elsewhere)

  written.forEach((page, i) => {
    current = page
    let entry = [`${page.slug}.html`, page.title, '', page.about]
    index.push(entry)
    for (const token of page.tokens) {
      if (token.type === 'heading') {
        entry = [`${page.slug}.html#${anchor(token.text)}`, page.title, plain(marked.parseInline(token.text)), '']
        index.push(entry)
      } else {
        const text = plain(marked.parser([token]).replace(/<button.*?<\/button>/g, '').replace(/<\/(td|th|li|p)>/g, ' '))
        entry[3] += ` ${text.replace(/\s+/g, ' ')}`
      }
    }
    const headings = page.tokens.filter((t) => t.type === 'heading' && t.depth === 2)
    const near = (p, name) => (p ? `<a class="${name}" href="${p.slug}.html">${escape(p.title)}</a>` : '<span></span>')
    write(page.path, {
      lang,
      title: escape(page.title),
      about: escape(page.about),
      id: page.id ? ` id="${page.id}"` : '',
      menu: menu(lang, page.slug),
      body: marked.parser(page.tokens),
      toc:
        headings.length > 1
          ? `<nav class="toc" aria-labelledby="on-page"><p id="on-page">${w.onPage}</p>${headings.map((h) => `<a href="#${anchor(h.text)}">${marked.parseInline(h.text)}</a>`).join('\n')}</nav>`
          : '',
      before: near(written[i - 1], 'before'),
      after: near(written[i + 1], 'after'),
      edit: `${SOURCE}/edit/main/${page.file}`,
      otherPage: lang === 'fr' ? `../${page.slug}.html` : `fr/${page.english ? '' : `${page.slug}.html`}`,
    })
  })

  let i = 0
  const lists = groups.map((group) => {
    const items = group.pages.map(() => {
      const page = pages[lang][i++]
      const note = page.elsewhere ? ` ${w.inEnglish}` : ''
      return `<li><a href="${link(page)}">${escape(page.title)}</a> ${escape(page.about)}${note}</li>`
    })
    return `<h2>${group.title[LANGS.indexOf(lang)]}</h2><ul class="pages">${items.join('')}</ul>`
  })
  write(`${base}index.html`, {
    lang,
    title: w.home,
    about: w.homeAbout,
    menu: menu(lang),
    body: lists.join('\n'),
    before: '<span></span>',
    after: `<a class="after" href="${written[0].slug}.html">${written[0].title}</a>`,
    edit: `${SOURCE}/tree/main/docs`,
    otherPage: lang === 'fr' ? '../' : 'fr/',
    home: 'data-home',
  })
  writeFileSync(join(OUT, 'docs', `${base}search.json`), JSON.stringify(index))
  console.log(`${lang}: ${written.length} pages, ${index.length} sections`)
}
