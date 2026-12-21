// Tells Jellyfin which folders changed once packages are finished.
// API: https://api.jellyfin.org (Library, LibraryStructure, System)

export default {
  id: 'jellyfin',
  name: 'Jellyfin',
  description: 'Adds finished downloads to your Jellyfin library right away.',
  version: '1.0.0',
  author: 'Rustload',
  homepage: 'https://jellyfin.org',
  settings: [
    { key: 'url', label: 'Server address', type: 'url', placeholder: 'http://192.168.1.10:8096', required: true },
    { key: 'key', label: 'API key', type: 'secret', required: true, help: 'Jellyfin › Dashboard › API Keys' },
    {
      key: 'paths',
      label: 'Path mapping',
      type: 'text',
      placeholder: '/downloads = /media',
      help: 'Only when Jellyfin sees the downloads under another path (containers). Separate several with ;',
    },
  ],
  // Packages finishing within these seconds are announced together.
  batch: 10,

  async onFinished(pkg, ctx) {
    const packages = ctx.packages.filter((pkg) => pkg.dir && !pkg.external)
    if (!packages.length) return
    const libraries = await (await call(ctx, 'GET', '/Library/VirtualFolders')).json()
    const folders = libraries.flatMap((library) => library.Locations ?? [])
    const inside = []
    const outside = []
    for (const pkg of packages) {
      const path = mapPath(pkg.dir, ctx.settings.paths)
      if (folders.some((folder) => isInside(path, folder))) inside.push(path)
      else if (hasMedia(pkg)) outside.push(path)
    }
    if (outside.length) {
      await call(ctx, 'POST', '/Library/Refresh')
      ctx.log(`${outside.join(', ')} is not in a library of Jellyfin, which scans everything: check the path mapping`)
    } else if (inside.length) {
      const Updates = inside.map((Path) => ({ Path, UpdateType: 'Created' }))
      await call(ctx, 'POST', '/Library/Media/Updated', { Updates })
      ctx.log(`announced ${inside.join(', ')}`)
    }
  },

  async test(ctx) {
    const server = await (await call(ctx, 'GET', '/System/Info')).json()
    return `Connected to ${server.ServerName} (Jellyfin ${server.Version})`
  },
}

async function call(ctx, method, path, body) {
  const response = await ctx.fetch(ctx.settings.url.replace(/\/+$/, '') + path, {
    method,
    headers: { Authorization: `MediaBrowser Token="${ctx.settings.key}"` },
    body,
  })
  if (response.status === 401 || response.status === 403) throw new Error('Jellyfin refused the API key')
  if (!response.ok) throw new Error(`Jellyfin answered HTTP ${response.status}`)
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
