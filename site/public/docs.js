const $ = (selector) => document.querySelector(selector)

// The language chosen here or on the home page, else the one of the browser.
const lang = document.documentElement.lang
$('#lang').onclick = () => choice.set('lang', $('#lang').lang)
const wanted = choice.get('lang') ?? (navigator.language.startsWith('fr') ? 'fr' : 'en')
if ('home' in document.documentElement.dataset && wanted !== lang && lang === 'en') location.replace($('#lang').href)

for (const button of document.querySelectorAll('.copy')) {
  button.onclick = async () => {
    await navigator.clipboard.writeText(button.nextElementSibling.textContent)
    const label = button.textContent
    button.textContent = document.body.dataset.copied
    setTimeout(() => (button.textContent = label), 2000)
  }
}

const menu = $('.menu')
const open = $('.open')
open.onclick = () => open.setAttribute('aria-expanded', menu.classList.toggle('on'))

// On a low window, the menu starts where the reader is.
const page = $('.menu [aria-current]')
if (page) menu.scrollTop = page.offsetTop + page.offsetHeight + 40 - menu.clientHeight

// ---- on this page ----
const links = new Map([...document.querySelectorAll('.toc a')].map((a) => [decodeURIComponent(a.hash.slice(1)), a]))
const headings = [...links.keys()].map((id) => document.getElementById(id))
function follow() {
  const reached = headings.findLast((h) => h.getBoundingClientRect().top < 140) ?? headings[0]
  for (const [id, link] of links) link.toggleAttribute('data-here', id === reached.id)
}
if (headings.length) {
  addEventListener('scroll', follow, { passive: true })
  follow()
}

// ---- search ----
const search = $('#search')
const results = $('#results')
let sections

const fold = (text) => text.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase()

function find(words, phrase) {
  return sections
    .map((s) => {
      const [title, text] = [fold(`${s[1]} ${s[2]}`), fold(s[3])]
      if (!words.every((w) => title.includes(w) || text.includes(w))) return null
      return { s, score: words.reduce((sum, w) => sum + (title.includes(w) ? 10 : 0) + Math.min(text.split(w).length - 1, 5), text.includes(phrase) ? 20 : 0) }
    })
    .filter(Boolean)
    .sort((a, b) => b.score - a.score)
    .slice(0, 12)
}

/** A line of text around what was typed, or its first word, with the words marked. Folding keeps the length of a text. */
function excerpt(text, words, phrase) {
  const whole = fold(text).indexOf(phrase)
  const first = whole >= 0 ? whole : Math.min(...words.map((w) => fold(text).indexOf(w)).filter((i) => i >= 0), text.length)
  const from = first > 60 && first < text.length ? text.indexOf(' ', first - 60) + 1 : 0
  const end = text.indexOf(' ', from + 170)
  const shown = text.slice(from, end < 0 ? undefined : end)
  const line = document.createElement('span')
  const pattern = new RegExp(words.map((w) => w.replace(/[^\p{L}\p{N}]/gu, '\\$&')).join('|'), 'g')
  let at = 0
  for (const match of fold(shown).matchAll(pattern)) {
    const mark = document.createElement('mark')
    mark.textContent = shown.slice(match.index, match.index + match[0].length)
    line.append(shown.slice(at, match.index), mark)
    at = match.index + match[0].length
  }
  line.append(shown.slice(at), end < 0 ? '' : '…')
  return line
}

async function run() {
  const typed = fold(search.value).split(/\s+/).filter(Boolean)
  // “de” or “to” is everywhere: only the longer words count, when there are some.
  const long = typed.filter((w) => w.length > 2)
  const words = long.length ? long : typed
  const phrase = typed.join(' ')
  results.hidden = !words.length
  $('#page').hidden = !!words.length
  if (!words.length) return
  sections ??= await fetch('search.json').then((r) => r.json())
  const found = find(words, phrase)
  results.replaceChildren(
    ...found.map(({ s: [href, page, heading, text] }) => {
      const link = document.createElement('a')
      link.href = href
      const title = document.createElement('b')
      title.textContent = heading ? `${page} › ${heading}` : page
      link.append(title, excerpt(text, words, phrase))
      return link
    }),
  )
  if (!found.length) results.textContent = results.dataset.nothing
  scrollTo(0, 0)
}
search.oninput = run
search.onkeydown = (event) => {
  if (event.key === 'Enter') results.querySelector('a')?.click()
  if (event.key === 'Escape') close()
}
function close() {
  search.value = ''
  run()
}
// A result on the page already open only moves to it.
results.onclick = (event) => event.target.closest('a') && setTimeout(close)
addEventListener('keydown', (event) => {
  if (event.key !== '/' || event.target === search) return
  event.preventDefault()
  search.focus()
})
