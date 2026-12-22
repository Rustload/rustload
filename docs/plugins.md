# Plugins

A plugin is one JavaScript file that Rustload runs when something happens: a package finished, a
package needs a folder, a link needs a hoster. The catalogue installs the most common ones in one click,
and a few lines are enough to write your own.

- [The catalogue](#the-catalogue)
- [Refresh a media library](#refresh-a-media-library)
- [Home Assistant](#home-assistant)
- [Write a plugin in 5 minutes](#write-a-plugin-in-5-minutes)
- [Reference](#reference)
- [Examples](#examples)
- [Safety and limits](#safety-and-limits)
- [Propose a plugin for the catalogue](#propose-a-plugin-for-the-catalogue)

## The catalogue

*Settings › Plugins* offers the plugins written and checked by the Rustload project:

| Plugin | |
|---|---|
| Jellyfin, Emby, Plex | New files appear in your library right away |
| Audiobookshelf | New audiobooks and podcasts appear right away |
| Kavita, Komga | New comics, manga and books appear right away |
| Navidrome | New music appears right away |
| Home Assistant | Starts your automations when a download is finished or failed |
| By month | Sorts downloads into a folder per month |

*Install* puts it in your list and opens its settings, if it has any. When a newer version comes out, a
button offers it there: your settings are kept. *Remove* forgets the plugin and its settings.

The list is read from Rustload's GitHub repository when the page opens, and the file of a plugin when you
install it. Jellyfin, Emby and Plex come with Rustload and need no internet access.

## Refresh a media library

Install the plugin of your server, enter its address and its key, then click *Save and test*.

- Only the folder of the download, or the library it is in, is scanned.
- When Jellyfin, Emby or Plex have it in no library, everything is scanned, but only if the download holds
  video, audio or a book. The others write it in the logs and scan nothing.
- **With Docker**, the server often sees the files under another path: enter it in *Path mapping*, for
  example `/downloads = /media`. Separate several with `;`.
- Audiobookshelf, Kavita, Komga and Navidrome only let an administrator start a scan.
- Downloads of Sonarr and Radarr are left out: these applications move their files and tell the server
  themselves.

## Home Assistant

The plugin fires the event `rustload_finished` or `rustload_failed`, with `name`, `folder`, `dir`, `size`,
`error` and `files`. Use it as the trigger of an automation:

```yaml
triggers:
  - trigger: event
    event_type: rustload_finished
actions:
  - action: notify.notify
    data:
      message: "{{ trigger.event.data.name }} is ready"
```

## Write a plugin in 5 minutes

1. Create `hello.js` in the `plugins` folder of your config folder (`/config/plugins` with Docker;
   create the folder if it does not exist). The file is named after the plugin's `id`.

   ```js
   export default {
     id: 'hello',
     name: 'Hello',
     description: 'Writes a line in the logs when a package is finished.',
     version: '1.0.0',

     onFinished(pkg, ctx) {
       ctx.log(`${pkg.name} is in ${pkg.dir}`)
     },
   }
   ```

2. Open *Settings › Plugins*: the list reads the folder again each time, there is nothing to restart. A
   file that cannot be loaded is shown with the reason and the line.
3. Turn it on. The next finished package writes `plugin hello: … is in …` in the logs.

Edit the file whenever you like: the new version is used once the list is opened again. To share a
plugin, publish the file anywhere (a GitHub repository, a gist): others install it from the address
of the raw file.

## Reference

### Description

| Field | |
|---|---|
| `id` | **Required.** Lowercase letters, digits and dashes, 40 at most; also the file name. |
| `name` | **Required.** Shown in the list. |
| `description`, `version`, `author`, `homepage` | Shown in the list. |
| `hosts` | Domains the plugin contacts: `['example.com']` also allows `api.example.com`. |
| `settings` | What the user fills in, see below. |
| `batch` | Seconds (300 at most) to wait after a package finished, so that others finishing meanwhile are handled by the same `onFinished` call, in `ctx.packages`. |
| `matches` | Links the plugin handles, with `resolve`: regular expressions looked for anywhere in the link, ignoring case (`['^https://example\\.com/f/']` or `[/^https:\/\/example\.com\/f\//]`). [Rust syntax](https://docs.rs/regex/latest/regex/#syntax): no look-around. |

### Settings

```js
settings: [
  { key: 'url', label: 'Server address', type: 'url', placeholder: 'http://nas:8080', required: true },
  { key: 'token', label: 'Token', type: 'secret', help: 'Found in the profile page' },
  { key: 'quality', label: 'Quality', type: 'select', options: ['low', { value: 'high', label: 'Best' }], default: 'high' },
  { key: 'verbose', label: 'Details in the logs', type: 'toggle' },
]
```

`type` is `text`, `url`, `secret`, `toggle` or `select`. `placeholder`, `help`, `required` and
`default` are optional. `name`, `description`, `label` and `help` can be given in several languages: `label: { en: 'Token', fr: 'Jeton' }`. A plugin cannot be turned on until its required settings have a value. In
`ctx.settings` every key is present: an empty text or `false` when nothing was entered.

The server of a `url` setting may be contacted without being in `hosts`, even on the local network.

### Functions

All are optional and may be `async`.

| Function | |
|---|---|
| `onFinished(pkg, ctx)` | The package is downloaded, verified and extracted. |
| `onFailed(pkg, ctx)` | A download, an extraction or the debrid service failed for good: see `pkg.error`. |
| `test(ctx)` | The *Save and test* button: returns a short text, or throws what is wrong. |
| `organize(pkg, ctx)` | Chooses the folder of a package whose folder is automatic, once, when its first file starts. Returns `null` to leave it to the categories, or `{ folder?, path? }`: `folder` is the name of a Rustload folder (category), `path` a sub-folder of it such as `'Show/Season 1'`. The package's own sub-folder, if any, goes inside. The first plugin with an answer wins; after 15 seconds or an error, the download goes on without it. |
| `resolve(url, ctx)` | Turns a link of `matches` into the file: `{ url, filename?, size?, headers? }`. Returns `null` when the file does not exist anymore; an error is tried again later. Also called to check links before they are downloaded. |
| `expand(url, ctx)` | For links to folders: `{ name?, files: [{ url, name?, size?, dir? }] }`, or `null` for a single file. Each file then goes through the usual steps, this plugin's `resolve` included. |

Debrid accounts and built-in hosters come before plugins for the links they support, except the one for
Nextcloud shares, which any domain may have.

### `pkg`

| Field | |
|---|---|
| `id`, `name` | |
| `status` | `completed`, `failed`, or `downloading` in `organize` |
| `dir` | Folder of the package on the disk, `null` in `organize` |
| `folder` | Name of its Rustload folder (category), or `null` |
| `external` | `true` when Sonarr, Radarr... sent the package: they move its files themselves |
| `size` | Bytes |
| `error` | Why it failed, or `null` |
| `files` | `[{ name, path, size }]`: `path` is `null` until the file is downloaded, and archives may have been deleted after their extraction |
| `links` | What was added |

### `ctx`

| Member | |
|---|---|
| `ctx.settings` | Values of the settings, by key |
| `ctx.packages` | In `onFinished` and `onFailed`: the packages of this call, `[pkg]` without `batch` |
| `await ctx.fetch(url, { method, headers, body })` | Sends a request and returns `{ status, ok, url, headers, text(), json() }`, where `text()` and `json()` are awaited like in a browser, `headers` is an object with lowercase names and `url` the address after redirects. A `body` that is not text is sent as JSON. Throws when the server cannot be reached, not for a status such as 404. |
| `ctx.log(…)` | Writes a line in the logs (100 per run) |
| `await ctx.sleep(ms)` | Waits |

The language is modern JavaScript, top-level `await` included, without what
browsers and Node.js add to it: no `URL`, `setTimeout`, `document` or `require`. A plugin is one
file: it cannot `import` others.

## Examples

### Call a webhook

```js
export default {
  id: 'webhook',
  name: 'Webhook',
  description: 'Sends finished and failed packages to a webhook.',
  version: '1.0.0',
  settings: [{ key: 'url', label: 'Address', type: 'url', required: true }],

  onFinished: (pkg, ctx) => send(ctx, `${pkg.name} is ready`),
  onFailed: (pkg, ctx) => send(ctx, `${pkg.name} failed: ${pkg.error}`),
  async test(ctx) {
    await send(ctx, 'Hello from Rustload')
    return 'Message sent'
  },
}

async function send(ctx, text) {
  const response = await ctx.fetch(ctx.settings.url, { method: 'POST', body: { text } })
  if (!response.ok) throw new Error(`the webhook answered HTTP ${response.status}`)
}
```

### Sort your own way

Rustload already sorts [series and movies](configuration.md#series-and-movies). For another order, such
as a folder per year and month (the catalogue has a finished version of this one):

```js
export default {
  id: 'my-months',
  name: 'By month',
  description: 'Puts each download in a folder per year and month.',
  version: '1.0.0',

  organize() {
    const now = new Date()
    return { path: `${now.getFullYear()}/${String(now.getMonth() + 1).padStart(2, '0')}` }
  },
}
```

### A hoster

For an imaginary site whose links look like `https://files.example.com/d/abc123`.

```js
export default {
  id: 'example-files',
  name: 'Example Files',
  description: 'Downloads from files.example.com.',
  version: '1.0.0',
  hosts: ['files.example.com'],
  matches: [/^https:\/\/files\.example\.com\/d\/\w+/],

  async resolve(url, ctx) {
    const id = url.split('/').pop()
    const response = await ctx.fetch(`https://files.example.com/api/files/${id}`)
    if (response.status === 404) return null
    if (!response.ok) throw new Error(`the site answered HTTP ${response.status}`)
    const file = await response.json()
    return { url: file.download_url, filename: file.name, size: file.size, headers: { Referer: url } }
  },
}
```

## Safety and limits

A plugin runs in its own small JavaScript engine (QuickJS), started for each call and gone
afterwards. It has no access to files, programs or environment variables. It sees the packages and
links it is called with and its own settings, and may only contact its `hosts` (on the internet) and
the servers of its `url` settings, redirects included. The files a hoster plugin points to can be
anywhere but on the local network. Still, only install plugins you trust: a hoster plugin decides
what you download, and any plugin may tell its hosts about your links.

| Limit | |
|---|---|
| Time | 60 seconds per call (15 for `organize`), 5 of which computing |
| Memory | 32 MiB |
| Answer to `ctx.fetch` | 4 MiB |
| File | 256 KiB |
| Plugins running at once | 4, the others wait |

Installing, changing and testing plugins needs a logged-in user: the API key can only read the list.
A plugin is turned off when it is installed. Secrets are never shown again once saved, and are
hidden from the logs and error messages. The same goes for backups: **plugins and their settings are
not part of a backup**, because restoring a file must never be a way to run code. Copy the `plugins`
folder yourself and enter the settings again.

If Rustload stops during the `batch` seconds after a package finished, that call is lost.

## Propose a plugin for the catalogue

The catalogue is the folder `plugins/catalog/` of the repository: one file per plugin, with its texts in
English and French, and `index.json`, written by
`UPDATE_CATALOG=1 cargo test the_index_describes_the_plugins`. Send a pull request with the version of the
service you tried it on. Once merged, every Rustload offers it, without waiting for a release.
