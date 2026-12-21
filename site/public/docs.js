const $ = (selector) => document.querySelector(selector)

// The language chosen here or on the download page, else the one of the browser.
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
menu.onclick = () => menu.setAttribute('aria-expanded', $('nav').classList.toggle('open'))

// On a low window, the menu starts where the reader is.
$('nav [aria-current]')?.scrollIntoView({ block: 'nearest' })

// ---- on this page ----
const links = new Map([...document.querySelectorAll('.toc a')].map((a) => [decodeURIComponent(a.hash.slice(1)), a]))
const headings = [...links.keys()].map((id) => document.getElementById(id))
function follow() {
  const reached = headings.findLast((h) => h.getBoundingClientRect().top < 120) ?? headings[0]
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

function find(words) {
  return sections
    .map((s) => {
      const [title, text] = [fold(`${s[1]} ${s[2]}`), fold(s[3])]
      if (!words.every((w) => title.includes(w) || text.includes(w))) return null
      return { s, score: words.reduce((sum, w) => sum + (title.includes(w) ? 10 : 0) + Math.min(text.split(w).length - 1, 5), 0) }
    })
    .filter(Boolean)
    .sort((a, b) => b.score - a.score)
    .slice(0, 12)
}

/** A line of text around the first word, with the words marked. Folding keeps the length of a text. */
function excerpt(text, words) {
  const first = Math.min(...words.map((w) => fold(text).indexOf(w)).filter((i) => i >= 0), text.length)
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
  const words = fold(search.value).split(/\s+/).filter(Boolean)
  results.hidden = !words.length
  $('#page').hidden = !!words.length
  if (!words.length) return
  sections ??= await fetch('search.json').then((r) => r.json())
  const found = find(words)
  results.replaceChildren(
    ...found.map(({ s: [href, page, heading, text] }) => {
      const link = document.createElement('a')
      link.href = href
      const title = document.createElement('b')
      title.textContent = heading ? `${page} › ${heading}` : page
      link.append(title, excerpt(text, words))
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
