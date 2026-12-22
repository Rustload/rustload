// Puts each download in a folder per month, except series and movies.

export default {
  id: 'by-month',
  name: { en: 'By month', fr: 'Par mois' },
  description: {
    en: 'Sorts downloads into a folder per month. Series and movies keep their own folders.',
    fr: 'Range les téléchargements dans un dossier par mois. Les séries et les films gardent leurs dossiers.',
  },
  version: '1.0.0',
  author: 'Rustload',
  homepage: 'https://github.com/Rustload/rustload',
  settings: [
    {
      key: 'format',
      label: { en: 'Folders', fr: 'Dossiers' },
      type: 'select',
      options: ['2026/12', '2026-12'],
      default: '2026/12',
    },
  ],

  organize(pkg, ctx) {
    if ([pkg.name, ...pkg.files.map((file) => file.name ?? '')].some(isVideoRelease)) return null
    const now = new Date()
    const month = String(now.getMonth() + 1).padStart(2, '0')
    return { path: `${now.getFullYear()}${ctx.settings.format === '2026-12' ? '-' : '/'}${month}` }
  },
}

/** `Severance.S02E01`, `Show 2x05`, `Heat.1995.1080p`. */
function isVideoRelease(name) {
  return /\bS\d{1,2}[ ._-]?E\d{1,3}\b|\b\d{1,2}x\d{2,3}\b|\b(19|20)\d\d\b.*\b(480|720|1080|2160)p\b/i.test(name.replaceAll('_', ' '))
}
