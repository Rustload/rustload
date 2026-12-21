// The JavaScript side of runtime.rs: builds what plugins receive from a few native functions.
// Data crosses the border as JSON text.
({
  /** The plugin's description as JSON: functions become the list `hooks`. */
  describe(plugin) {
    if (plugin === null || typeof plugin !== 'object') {
      throw new Error('the plugin has no `export default { … }`')
    }
    const names = ['onFinished', 'onFailed', 'resolve', 'expand', 'organize', 'test']
    return JSON.stringify({
      ...plugin,
      hooks: names.filter((name) => typeof plugin[name] === 'function'),
      matches: (plugin.matches ?? []).map((pattern) => (pattern instanceof RegExp ? pattern.source : pattern)),
      settings: (plugin.settings ?? []).map((setting) => ({
        ...setting,
        options: (setting.options ?? []).map((option) =>
          typeof option === 'object' ? option : { value: String(option), label: String(option) },
        ),
      })),
    })
  },

  /** Calls a hook; resolves to its result as JSON. */
  async call(plugin, hook, input, native) {
    const { args, settings, packages } = JSON.parse(input)
    const text = (value) =>
      typeof value === 'object' && !(value instanceof Error) ? JSON.stringify(value) : String(value)

    const fetch = async (url, { method = 'GET', headers = {}, body } = {}) => {
      headers = { ...headers }
      if (body !== undefined && body !== null && typeof body !== 'string') {
        body = JSON.stringify(body)
        if (!Object.keys(headers).some((name) => name.toLowerCase() === 'content-type')) {
          headers['Content-Type'] = 'application/json'
        }
      }
      for (const name of Object.keys(headers)) headers[name] = String(headers[name])
      const request = JSON.stringify({ url: String(url), method, headers, body })
      const [head, content] = await native.fetch(request)
      const { error, ...response } = JSON.parse(head)
      if (error) throw new Error(error)
      return {
        ...response,
        ok: response.status >= 200 && response.status < 300,
        text: async () => content,
        json: async () => JSON.parse(content),
      }
    }

    const ctx = {
      settings,
      packages,
      fetch,
      log: (...values) => native.log(values.map(text).join(' ')),
      sleep: (ms) => native.sleep(Number(ms) || 0),
    }
    return JSON.stringify(await plugin[hook](...args, ctx)) ?? 'null'
  },
})
