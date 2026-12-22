// Tells Navidrome which folders changed once packages are finished.
// API: https://www.navidrome.org/docs/developers/subsonic-api/ (startScan)

export default {
  id: 'navidrome',
  name: 'Navidrome',
  description: {
    en: 'New music appears in Navidrome right away.',
    fr: 'La nouvelle musique apparaît aussitôt dans Navidrome.',
  },
  version: '1.0.0',
  author: 'Rustload',
  homepage: 'https://www.navidrome.org',
  settings: [
    {
      key: 'url',
      label: { en: 'Server address', fr: 'Adresse du serveur' },
      type: 'url',
      placeholder: 'http://192.168.1.10:4533',
      required: true,
    },
    {
      key: 'user',
      label: { en: 'User name', fr: 'Nom d’utilisateur' },
      type: 'text',
      required: true,
      help: { en: 'Of an administrator', fr: 'D’un administrateur' },
    },
    { key: 'password', label: { en: 'Password', fr: 'Mot de passe' }, type: 'secret', required: true },
    {
      key: 'paths',
      label: { en: 'Path mapping', fr: 'Correspondance des chemins' },
      type: 'text',
      placeholder: '/downloads = /media',
      help: {
        en: 'Only when Navidrome sees the downloads under another path (containers). Separate several with ;',
        fr: 'Seulement si Navidrome voit les téléchargements ailleurs, dans un autre conteneur par exemple. Séparez-en plusieurs par ;',
      },
    },
  ],
  // Packages finishing within these seconds are announced together.
  batch: 10,

  async onFinished(pkg, ctx) {
    const packages = ctx.packages.filter((pkg) => pkg.dir && !pkg.external)
    if (!packages.length) return
    const session = await login(ctx)
    const all = await libraries(ctx, session)
    const targets = new Set()
    for (const pkg of packages) {
      const path = mapPath(pkg.dir, ctx.settings.paths)
      const library = all.find((library) => isInside(path, library.path))
      if (library) targets.add(`${library.id}:${path.slice(library.path.replace(/[\\/]+$/, '').length + 1)}`)
      else if (hasMusic(pkg)) ctx.log(`${path} is not in a library of Navidrome: check the path mapping`)
    }
    if (!targets.size) return
    const query = {
      u: session.username,
      t: session.subsonicToken,
      s: session.subsonicSalt,
      v: '1.16.1',
      c: 'rustload',
      f: 'json',
    }
    const parts = Object.entries(query)
    for (const target of targets) parts.push(['target', target])
    const text = parts.map(([name, value]) => `${name}=${encodeURIComponent(value)}`).join('&')
    const answer = (await (await send(ctx, 'GET', `/rest/startScan?${text}`)).json())['subsonic-response']
    if (answer.status !== 'ok') throw new Error(`Navidrome answered: ${answer.error?.message}`)
    ctx.log(`scanning ${[...targets].join(', ')}`)
  },

  async test(ctx) {
    const names = (await libraries(ctx, await login(ctx))).map((library) => library.name)
    return `Connected to Navidrome (${names.join(', ')})`
  },
}

async function login(ctx) {
  const body = { username: ctx.settings.user, password: ctx.settings.password }
  const session = await (await send(ctx, 'POST', '/auth/login', { body })).json()
  if (!session.isAdmin) throw new Error('Navidrome needs the account of an administrator')
  return session
}

async function libraries(ctx, session) {
  const headers = { 'X-ND-Authorization': `Bearer ${session.token}` }
  return (await send(ctx, 'GET', '/api/library', { headers })).json()
}

async function send(ctx, method, path, options) {
  const response = await ctx.fetch(ctx.settings.url.replace(/\/+$/, '') + path, { method, ...options })
  if (response.status === 401 || response.status === 403) throw new Error('Navidrome refused the password')
  if (!response.ok) throw new Error(`Navidrome answered HTTP ${response.status}`)
  return response
}

function hasMusic(pkg) {
  return pkg.files.some((file) => /\.(mp3|flac|m4a|ogg|opus|aac|wav|wma|ape|dsf|alac)$/i.test(file.name ?? ''))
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
