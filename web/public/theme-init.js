// Applies the stored theme and language before first paint to avoid a flash of the wrong theme.
// Kept as an external file so a strict Content-Security-Policy (no inline scripts) works.
try {
  var mode = localStorage.getItem('rustload.theme') || 'system'
  var dark = mode === 'dark' || (mode === 'system' && matchMedia('(prefers-color-scheme: dark)').matches)
  var root = document.documentElement
  root.classList.toggle('dark', dark)
  root.dataset.variant =
    localStorage.getItem(dark ? 'rustload.theme.dark' : 'rustload.theme.light') || (dark ? 'ember' : 'rust')
  var lang = localStorage.getItem('rustload.lang')
  if (lang) root.lang = lang
} catch (e) {}
