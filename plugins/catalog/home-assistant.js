// Fires an event in Home Assistant when a package is finished or failed: automations do the rest.
// API: https://developers.home-assistant.io/docs/api/rest/ (events)

export default {
  id: 'home-assistant',
  name: 'Home Assistant',
  description: {
    en: 'Starts your automations when a download is finished or failed.',
    fr: 'Déclenche vos automatisations quand un téléchargement est fini ou a échoué.',
  },
  version: '1.0.0',
  author: 'Rustload',
  homepage: 'https://www.home-assistant.io',
  settings: [
    {
      key: 'url',
      label: { en: 'Server address', fr: 'Adresse du serveur' },
      type: 'url',
      placeholder: 'http://homeassistant.local:8123',
      required: true,
    },
    {
      key: 'token',
      label: { en: 'Access token', fr: 'Jeton d’accès' },
      type: 'secret',
      required: true,
      help: {
        en: 'In Home Assistant: your profile › Security › Long-lived access tokens',
        fr: 'Dans Home Assistant : votre profil › Sécurité › Jetons d’accès longue durée',
      },
    },
  ],

  onFinished: (pkg, ctx) => fire(ctx, 'rustload_finished', pkg),
  onFailed: (pkg, ctx) => fire(ctx, 'rustload_failed', pkg),

  async test(ctx) {
    const home = await (await call(ctx, 'GET', '/api/config')).json()
    return `Connected to ${home.location_name} (Home Assistant ${home.version})`
  },
}

function fire(ctx, event, pkg) {
  const { name, folder, dir, size, error } = pkg
  const files = pkg.files.map((file) => file.name)
  return call(ctx, 'POST', `/api/events/${event}`, { name, folder, dir, size, error, files })
}

async function call(ctx, method, path, body) {
  const response = await ctx.fetch(ctx.settings.url.replace(/\/+$/, '') + path, {
    method,
    headers: { Authorization: `Bearer ${ctx.settings.token}` },
    body,
  })
  if (response.status === 401 || response.status === 403) throw new Error('Home Assistant refused the token')
  if (!response.ok) throw new Error(`Home Assistant answered HTTP ${response.status}`)
  return response
}
