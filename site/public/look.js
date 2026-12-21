// The colours, kept from one page to the next. Loaded first, so that a page never flashes.
const root = document.documentElement
root.classList.add('js')

/** What the visitor chose; nothing when the browser keeps nothing for a site. */
const choice = {
  get(key) {
    try {
      return localStorage.getItem(key)
    } catch {
      return null
    }
  },
  set(key, value) {
    try {
      localStorage.setItem(key, value)
    } catch {}
  },
}

const LOOKS = { rust: 'Rust', cobalt: 'Cobalt', verdigris: 'Verdigris', ember: 'Ember', abyss: 'Abyss', violet: 'Violet' }
const RAIL = { rust: '#bf4417', cobalt: '#2348c5', verdigris: '#0b6a58', ember: '#ab3f16', abyss: '#0c6d7c', violet: '#6040c4' }

function look(name) {
  root.dataset.variant = name
  document.querySelector('meta[name="theme-color"]').content = RAIL[name]
  for (const button of document.querySelectorAll('[data-look]')) {
    button.setAttribute('aria-pressed', button.dataset.look === name)
  }
  dispatchEvent(new Event('look'))
}

const kept = choice.get('look')
look(kept in LOOKS ? kept : matchMedia('(prefers-color-scheme: dark)').matches ? 'ember' : 'rust')

addEventListener('DOMContentLoaded', () => {
  for (const [name, label] of Object.entries(LOOKS)) {
    const button = document.createElement('button')
    button.type = 'button'
    button.dataset.look = name
    button.setAttribute('aria-label', label)
    button.onclick = () => {
      choice.set('look', name)
      look(name)
    }
    document.querySelector('.looks').append(button)
  }
  look(root.dataset.variant)
})
