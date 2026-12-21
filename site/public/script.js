// Picks the system of the visitor, and points every link at the files of the latest release.
const REPO = 'rustload/rustload'

/** Names of the release files, before and after they lost their version number. */
const FILES = {
  windows: /^Rustload.*(Windows|x64-setup)\.exe$/,
  portable: /portable\.zip$/,
  macos: /\.dmg$/,
  appimage: /\.AppImage$/,
  deb: /\.deb$/,
  linux64: /(server-Linux-x86_64|x86_64-unknown-linux-musl)\.tar\.gz$/,
  linuxarm: /(server-Linux-ARM64|aarch64-unknown-linux-musl)\.tar\.gz$/,
  firefox: /firefox\.xpi$/,
  chrome: /extension\.zip$/,
}

const all = (selector) => [...document.querySelectorAll(selector)]

// ---- language ----
let lang = choice.get('lang') || (navigator.language.startsWith('fr') ? 'fr' : 'en')
let release = null

function translate() {
  root.lang = lang
  for (const el of all(`[data-${lang}]`)) el.innerHTML = el.dataset[lang]
  for (const link of all('a[href^="docs/"]')) link.href = link.getAttribute('href').replace(/^docs\/(fr\/)?/, lang === 'fr' ? 'docs/fr/' : 'docs/')
  document.querySelector('.looks').ariaLabel = lang === 'fr' ? 'Apparence' : 'Look'
  const other = lang === 'fr' ? 'en' : 'fr'
  const button = document.getElementById('lang')
  button.textContent = other === 'fr' ? 'Français' : 'English'
  button.lang = other
  button.onclick = () => {
    lang = other
    choice.set('lang', lang)
    translate()
    show()
    files()
    shot()
  }
}

// ---- system ----
function detect() {
  const ua = navigator.userAgent
  if (/Windows/.test(ua)) return 'windows'
  // Phones cannot run Rustload: they use the one of a server.
  if (/Android|iPhone|iPad/.test(ua) || (/Mac/.test(ua) && navigator.maxTouchPoints > 1)) return 'server'
  if (/Mac/.test(ua)) return 'macos'
  return 'linux'
}

function show() {
  const page = all('section').find((s) => s.id === location.hash.slice(1)) ?? document.getElementById(detect())
  for (const section of all('section')) section.classList.toggle('on', section === page)
  for (const link of all('nav a')) {
    if (link.hash === `#${page.id}`) link.setAttribute('aria-current', 'page')
    else link.removeAttribute('aria-current')
  }
  document.title = page.querySelector('h1').textContent
  return page
}
addEventListener('hashchange', () => {
  show().querySelector('h1').focus({ preventScroll: true })
  scrollTo(0, 0)
})

// ---- look (look.js) ----
function shot() {
  document.getElementById('shot').src = `${lang}-${root.dataset.variant}.webp`
}
addEventListener('look', shot)

// ---- files ----
function files() {
  for (const link of all('[data-file]')) {
    const file = release?.assets.find((a) => FILES[link.dataset.file].test(a.name))
    if (file) link.href = file.browser_download_url
    const note = link.querySelector('small')
    if (!note) continue
    const megabytes = Math.round((file?.size ?? 0) / 1e6)
    const size = megabytes ? `, ${megabytes} ${lang === 'fr' ? 'Mo' : 'MB'}` : ''
    note.textContent = file ? release.tag_name.slice(1) + size : ''
  }
}

const copy = document.getElementById('copy')
copy.onclick = async () => {
  await navigator.clipboard.writeText(document.getElementById('compose').textContent)
  copy.textContent = lang === 'fr' ? 'Copié' : 'Copied'
  setTimeout(() => (copy.textContent = copy.dataset[lang]), 2000)
}

translate()
show()
shot()
files()
fetch(`https://api.github.com/repos/${REPO}/releases/latest`)
  .then((response) => (response.ok ? response.json() : null))
  .then((latest) => {
    release = latest
    files()
  })
  .catch(() => {})
