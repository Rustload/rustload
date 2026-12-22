// Scans the Komga libraries that hold finished packages.
// API: https://komga.org/docs/openapi/komga-api (Libraries)

export default {
  id: 'komga',
  name: 'Komga',
  description: {
    en: 'New comics, manga and books appear in Komga right away.',
    fr: 'Les nouvelles BD, mangas et livres apparaissent aussitôt dans Komga.',
  },
  version: '1.0.0',
  author: 'Rustload',
  homepage: 'https://komga.org',
  settings: [
    {
      key: 'url',
      label: { en: 'Server address', fr: 'Adresse du serveur' },
      type: 'url',
      placeholder: 'http://192.168.1.10:25600',
      required: true,
    },
    {
      key: 'key',
      label: { en: 'API key', fr: 'Clé d’API' },
      type: 'secret',
      required: true,
      help: {
        en: 'In Komga: My account › API keys, for an administrator',
        fr: 'Dans Komga : Mon compte › Clés API, pour un administrateur',
      },
    },
    {
      key: 'paths',
      label: { en: 'Path mapping', fr: 'Correspondance des chemins' },
      type: 'text',
      placeholder: '/downloads = /media',
      help: {
        en: 'Only when Komga sees the downloads under another path (containers). Separate several with ;',
        fr: 'Seulement si Komga voit les téléchargements ailleurs, dans un autre conteneur par exemple. Séparez-en plusieurs par ;',
      },
    },
  ],
  // Packages finishing within these seconds are announced together.
  batch: 10,

  async onFinished(pkg, ctx) {
    const packages = ctx.packages.filter((pkg) => pkg.dir && !pkg.external)
    if (!packages.length) return
    const libraries = await (await call(ctx, 'GET', '/api/v1/libraries')).json()
    const chosen = new Map()
    for (const pkg of packages) {
      const path = mapPath(pkg.dir, ctx.settings.paths)
      const found = libraries.filter((library) => isInside(path, library.root))
      for (const library of found) chosen.set(library.id, library.name)
      if (!found.length && hasBook(pkg)) ctx.log(`${path} is not in a library of Komga: check the path mapping`)
    }
    for (const [id, name] of chosen) {
      await call(ctx, 'POST', `/api/v1/libraries/${id}/scan`)
      ctx.log(`scanning ${name}`)
    }
  },

  async test(ctx) {
    const user = await (await call(ctx, 'GET', '/api/v2/users/me')).json()
    if (!user.roles.includes('ADMIN')) throw new Error('Komga needs the key of an administrator')
    const libraries = await (await call(ctx, 'GET', '/api/v1/libraries')).json()
    return `Connected to Komga (${libraries.map((library) => library.name).join(', ') || '-'})`
  },
}

async function call(ctx, method, path) {
  const response = await ctx.fetch(ctx.settings.url.replace(/\/+$/, '') + path, {
    method,
    headers: { 'X-API-Key': ctx.settings.key },
  })
  if (response.status === 401 || response.status === 403) throw new Error('Komga refused the API key')
  if (!response.ok) throw new Error(`Komga answered HTTP ${response.status}`)
  return response
}

function hasBook(pkg) {
  return pkg.files.some((file) => /\.(cb[7rtz]|epub|pdf)$/i.test(file.name ?? ''))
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
