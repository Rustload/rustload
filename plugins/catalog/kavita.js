// Tells Kavita which folders changed once packages are finished.
// API: https://www.kavitareader.com (openapi.json of its repository, Library)

export default {
  id: 'kavita',
  name: 'Kavita',
  description: {
    en: 'New comics, manga and books appear in Kavita right away.',
    fr: 'Les nouvelles BD, mangas et livres apparaissent aussitôt dans Kavita.',
  },
  version: '1.0.0',
  author: 'Rustload',
  homepage: 'https://www.kavitareader.com',
  settings: [
    {
      key: 'url',
      label: { en: 'Server address', fr: 'Adresse du serveur' },
      type: 'url',
      placeholder: 'http://192.168.1.10:5000',
      required: true,
    },
    {
      key: 'key',
      label: { en: 'Auth key', fr: 'Clé d’authentification' },
      type: 'secret',
      required: true,
      help: {
        en: 'In Kavita: your profile › Settings › Auth Keys, for an administrator',
        fr: 'Dans Kavita : votre profil › Paramètres › Clés d’authentification, pour un administrateur',
      },
    },
    {
      key: 'paths',
      label: { en: 'Path mapping', fr: 'Correspondance des chemins' },
      type: 'text',
      placeholder: '/downloads = /media',
      help: {
        en: 'Only when Kavita sees the downloads under another path (containers). Separate several with ;',
        fr: 'Seulement si Kavita voit les téléchargements ailleurs, dans un autre conteneur par exemple. Séparez-en plusieurs par ;',
      },
    },
  ],
  // Packages finishing within these seconds are announced together.
  batch: 10,

  async onFinished(pkg, ctx) {
    const packages = ctx.packages.filter((pkg) => pkg.dir && !pkg.external)
    if (!packages.length) return
    const libraries = await (await call(ctx, 'GET', '/api/Library/libraries')).json()
    const chosen = new Map()
    for (const pkg of packages) {
      const path = mapPath(pkg.dir, ctx.settings.paths)
      const found = libraries.filter((library) => library.folders.some((folder) => isInside(path, folder)))
      for (const library of found) chosen.set(library.id, library.name)
      if (!found.length && hasBook(pkg)) ctx.log(`${path} is not in a library of Kavita: check the path mapping`)
    }
    for (const [id, name] of chosen) {
      await call(ctx, 'POST', `/api/Library/scan?libraryId=${id}`)
      ctx.log(`scanning ${name}`)
    }
  },

  async test(ctx) {
    const libraries = await (await call(ctx, 'GET', '/api/Library/libraries')).json()
    return `Connected to Kavita (${libraries.map((library) => library.name).join(', ') || '-'})`
  },
}

async function call(ctx, method, path) {
  const response = await ctx.fetch(ctx.settings.url.replace(/\/+$/, '') + path, {
    method,
    headers: { 'x-api-key': ctx.settings.key },
  })
  if (response.status === 401 || response.status === 403) throw new Error('Kavita refused the key')
  if (!response.ok) throw new Error(`Kavita answered HTTP ${response.status}`)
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
