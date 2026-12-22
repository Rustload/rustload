// Scans the Audiobookshelf libraries that hold finished packages.
// API: https://api.audiobookshelf.org (Libraries)

export default {
  id: 'audiobookshelf',
  name: 'Audiobookshelf',
  description: {
    en: 'New audiobooks and podcasts appear in Audiobookshelf right away.',
    fr: 'Les nouveaux livres audio et podcasts apparaissent aussitôt dans Audiobookshelf.',
  },
  version: '1.0.0',
  author: 'Rustload',
  homepage: 'https://www.audiobookshelf.org',
  settings: [
    {
      key: 'url',
      label: { en: 'Server address', fr: 'Adresse du serveur' },
      type: 'url',
      placeholder: 'http://192.168.1.10:13378',
      required: true,
    },
    {
      key: 'key',
      label: { en: 'API key', fr: 'Clé d’API' },
      type: 'secret',
      required: true,
      help: {
        en: 'In Audiobookshelf: Settings › API Keys, for an administrator',
        fr: 'Dans Audiobookshelf : Paramètres › Clés API, pour un administrateur',
      },
    },
    {
      key: 'paths',
      label: { en: 'Path mapping', fr: 'Correspondance des chemins' },
      type: 'text',
      placeholder: '/downloads = /media',
      help: {
        en: 'Only when Audiobookshelf sees the downloads under another path (containers). Separate several with ;',
        fr: 'Seulement si Audiobookshelf voit les téléchargements ailleurs, dans un autre conteneur par exemple. Séparez-en plusieurs par ;',
      },
    },
  ],
  // Packages finishing within these seconds are announced together.
  batch: 10,

  async onFinished(pkg, ctx) {
    const packages = ctx.packages.filter((pkg) => pkg.dir && !pkg.external)
    if (!packages.length) return
    const { libraries } = await (await call(ctx, 'GET', '/api/libraries')).json()
    const chosen = new Map()
    for (const pkg of packages) {
      const path = mapPath(pkg.dir, ctx.settings.paths)
      const found = libraries.filter((library) => library.folders.some((folder) => isInside(path, folder.fullPath)))
      for (const library of found) chosen.set(library.id, library.name)
      if (!found.length && hasAudio(pkg)) {
        ctx.log(`${path} is not in a library of Audiobookshelf: check the path mapping`)
      }
    }
    for (const [id, name] of chosen) {
      await call(ctx, 'POST', `/api/libraries/${id}/scan`)
      ctx.log(`scanning ${name}`)
    }
  },

  async test(ctx) {
    const { user } = await (await call(ctx, 'POST', '/api/authorize')).json()
    if (user.type !== 'admin' && user.type !== 'root') throw new Error('Audiobookshelf needs the key of an administrator')
    const { libraries } = await (await call(ctx, 'GET', '/api/libraries')).json()
    return `Connected to Audiobookshelf (${libraries.map((library) => library.name).join(', ') || '-'})`
  },
}

async function call(ctx, method, path) {
  const response = await ctx.fetch(ctx.settings.url.replace(/\/+$/, '') + path, {
    method,
    headers: { Authorization: `Bearer ${ctx.settings.key}` },
  })
  if (response.status === 401 || response.status === 403) throw new Error('Audiobookshelf refused the API key')
  if (!response.ok) throw new Error(`Audiobookshelf answered HTTP ${response.status}`)
  return response
}

function hasAudio(pkg) {
  return pkg.files.some((file) => /\.(mp3|m4a|m4b|flac|ogg|opus|aac|epub)$/i.test(file.name ?? ''))
}

/** Applies `/downloads = /media; …`. */
function mapPath(path, mapping) {
  for (const rule of mapping.split(';')) {
    const [from, to] = rule.split('=').map((part) => part.trim().replace(/[\\/]+$/, ''))
    if (from && to !== undefined && isInside(path, from)) {
      const rest = path.slice(from.length)
      return to + (to.includes('\\') ? rest.replaceAll('/', '\\') : rest.replaceAll('\\', '/'))
    }
  }
  return path
}

function isInside(path, folder) {
  folder = folder.replace(/[\\/]+$/, '')
  return path === folder || path.startsWith(`${folder}/`) || path.startsWith(`${folder}\\`)
}
