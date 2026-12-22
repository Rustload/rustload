// Scans the Plex libraries that hold finished packages.
// API: https://developer.plex.tv/pms/ (Library)

export default {
  id: 'plex',
  name: 'Plex',
  description: {
    en: 'New files appear in your Plex library right away.',
    fr: 'Les nouveaux fichiers apparaissent aussitôt dans votre médiathèque Plex.',
  },
  version: '1.1.0',
  author: 'Rustload',
  homepage: 'https://www.plex.tv',
  settings: [
    {
      key: 'url',
      label: { en: 'Server address', fr: 'Adresse du serveur' },
      type: 'url',
      placeholder: 'http://192.168.1.10:32400',
      required: true,
    },
    {
      key: 'token',
      label: { en: 'Plex token', fr: 'Jeton Plex' },
      type: 'secret',
      required: true,
      help: {
        en: 'Plex explains where to find it: support.plex.tv, “Finding an authentication token”',
        fr: 'Plex explique où le trouver : support.plex.tv, « Finding an authentication token »',
      },
    },
    {
      key: 'paths',
      label: { en: 'Path mapping', fr: 'Correspondance des chemins' },
      type: 'text',
      placeholder: '/downloads = /media',
      help: {
        en: 'Only when Plex sees the downloads under another path (containers). Separate several with ;',
        fr: 'Seulement si Plex voit les téléchargements ailleurs, dans un autre conteneur par exemple. Séparez-en plusieurs par ;',
      },
    },
  ],
  // Packages finishing within these seconds are announced together.
  batch: 10,

  async onFinished(pkg, ctx) {
    const packages = ctx.packages.filter((pkg) => pkg.dir && !pkg.external)
    if (!packages.length) return
    const libraries = await sections(ctx)
    const holds = (library, path) => (library.Location ?? []).some((location) => isInside(path, location.path))
    const outside = new Set()
    const paths = new Map(packages.map((pkg) => [mapPath(pkg.dir, ctx.settings.paths), pkg]))
    for (const [path, pkg] of paths) {
      const found = libraries.filter((library) => holds(library, path))
      if (!found.length && hasMedia(pkg)) outside.add(path)
      for (const library of found) {
        await refresh(ctx, `/library/sections/${library.key}/refresh?path=${encodeURIComponent(path)}`)
        ctx.log(`scanning ${path} in ${library.title}`)
      }
    }
    if (outside.size) {
      for (const library of libraries) await refresh(ctx, `/library/sections/${library.key}/refresh`)
      ctx.log(`${[...outside].join(', ')} is not in a library of Plex, which scans everything: check the path mapping`)
    }
  },

  async test(ctx) {
    const libraries = await sections(ctx)
    return `Connected to Plex (${libraries.length} libraries)`
  },
}

async function sections(ctx) {
  const response = check(await call(ctx, 'GET', '/library/sections/all'))
  return (await response.json()).MediaContainer.Directory ?? []
}

async function refresh(ctx, path) {
  const response = await call(ctx, 'POST', path)
  // Older servers only know the GET form.
  check(response.status === 404 || response.status === 405 ? await call(ctx, 'GET', path) : response)
}

function call(ctx, method, path) {
  return ctx.fetch(ctx.settings.url.replace(/\/+$/, '') + path, {
    method,
    headers: { 'X-Plex-Token': ctx.settings.token, Accept: 'application/json' },
  })
}

function check(response) {
  if (response.status === 401 || response.status === 403) throw new Error('Plex refused the token')
  if (!response.ok) throw new Error(`Plex answered HTTP ${response.status}`)
  return response
}

/** Other downloads outside the libraries are not worth a scan of everything. */
function hasMedia(pkg) {
  return pkg.files.some((file) => /\.(mkv|mp4|m4v|avi|mov|webm|ts|m2ts|mpg|wmv|mp3|flac|m4a|ogg|opus|epub)$/i.test(file.name ?? ''))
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
