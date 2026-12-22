# Plugins

Un plugin est un fichier JavaScript que Rustload lance quand il se passe quelque chose : un téléchargement
est fini, un téléchargement a besoin d’un dossier, un lien a besoin de quelqu’un pour l’ouvrir. Le catalogue
installe les plus courants en un clic, et quelques lignes suffisent pour écrire le vôtre.

- [Le catalogue](#le-catalogue)
- [Actualiser sa médiathèque](#actualiser-sa-médiathèque)
- [Home Assistant](#home-assistant)
- [Écrire un plugin en 5 minutes](#écrire-un-plugin-en-5-minutes)
- [Référence](#référence)
- [Exemples](#exemples)
- [Sécurité et limites](#sécurité-et-limites)
- [Proposer un plugin pour le catalogue](#proposer-un-plugin-pour-le-catalogue)

## Le catalogue

*Paramètres › Plugins* propose les plugins écrits et vérifiés par le projet Rustload :

| Plugin | |
|---|---|
| Jellyfin, Emby, Plex | Les nouveaux fichiers apparaissent aussitôt dans votre médiathèque |
| Audiobookshelf | Les nouveaux livres audio et podcasts apparaissent aussitôt |
| Kavita, Komga | Les nouvelles BD, mangas et livres apparaissent aussitôt |
| Navidrome | La nouvelle musique apparaît aussitôt |
| Home Assistant | Déclenche vos automatisations quand un téléchargement est fini ou a échoué |
| Par mois | Range les téléchargements dans un dossier par mois |

*Installer* le met dans votre liste et ouvre ses réglages, s’il en a. Quand une nouvelle version sort, un
bouton la propose au même endroit : vos réglages sont gardés. *Retirer* oublie le plugin et ses réglages.

La liste est lue dans le dépôt GitHub de Rustload quand la page s’ouvre, et le fichier d’un plugin quand vous
l’installez. Jellyfin, Emby et Plex sont fournis avec Rustload et ne demandent pas d’accès à internet.

## Actualiser sa médiathèque

Installez le plugin de votre serveur, saisissez son adresse et sa clé, puis cliquez sur *Enregistrer et
tester*.

- Seul le dossier du téléchargement, ou la bibliothèque où il se trouve, est analysé.
- Quand Jellyfin, Emby ou Plex ne l’ont dans aucune bibliothèque, tout est analysé, mais seulement si le
  téléchargement contient de la vidéo, de l’audio ou un livre. Les autres l’écrivent dans le journal et
  n’analysent rien.
- **Avec Docker**, le serveur voit souvent les fichiers sous un autre chemin : indiquez-le dans
  *Correspondance des chemins*, par exemple `/downloads = /media`. Séparez-en plusieurs par `;`.
- Audiobookshelf, Kavita, Komga et Navidrome ne laissent qu’un administrateur lancer une analyse.
- Les téléchargements de Sonarr et Radarr sont laissés de côté : ces applications déplacent leurs fichiers et
  préviennent elles-mêmes le serveur.

## Home Assistant

Le plugin déclenche l’événement `rustload_finished` ou `rustload_failed`, avec `name`, `folder`, `dir`,
`size`, `error` et `files`. Servez-vous-en comme déclencheur d’une automatisation :

```yaml
triggers:
  - trigger: event
    event_type: rustload_finished
actions:
  - action: notify.notify
    data:
      message: "{{ trigger.event.data.name }} est prêt"
```

## Écrire un plugin en 5 minutes

1. Créez `bonjour.js` dans le dossier `plugins` de votre dossier de configuration (`/config/plugins` avec
   Docker ; créez-le s’il n’existe pas). Le fichier porte le nom donné à `id`.

   ```js
   export default {
     id: 'bonjour',
     name: 'Bonjour',
     description: 'Écrit une ligne dans le journal quand un téléchargement est fini.',
     version: '1.0.0',

     onFinished(pkg, ctx) {
       ctx.log(`${pkg.name} est dans ${pkg.dir}`)
     },
   }
   ```

2. Ouvrez *Paramètres › Plugins* : la liste relit le dossier à chaque fois, il n’y a rien à redémarrer. Un
   fichier qui ne peut pas être chargé est affiché avec la raison et la ligne.
3. Activez-le. Le prochain téléchargement fini écrit `plugin bonjour: … est dans …` dans le journal.

Modifiez le fichier quand vous voulez : la nouvelle version sert dès que la liste est ouverte à nouveau. Pour
partager un plugin, publiez le fichier où vous voulez (un dépôt GitHub, un gist) : les autres l’installent avec
l’adresse du fichier brut (*Raw*).

## Référence

### Description

| Champ | |
|---|---|
| `id` | **Obligatoire.** Minuscules, chiffres et tirets, 40 caractères au plus ; aussi le nom du fichier. |
| `name` | **Obligatoire.** Affiché dans la liste. |
| `description`, `version`, `author`, `homepage` | Affichés dans la liste. |
| `hosts` | Domaines que le plugin contacte : `['example.com']` autorise aussi `api.example.com`. |
| `settings` | Ce que l’utilisateur remplit, voir plus bas. |
| `batch` | Secondes (300 au plus) à attendre après un téléchargement fini, pour traiter ceux qui finissent entre-temps dans le même appel à `onFinished`, avec `ctx.packages`. |
| `matches` | Liens pris en charge par le plugin, avec `resolve` : des expressions régulières cherchées n’importe où dans le lien, sans distinction de casse (`['^https://example\\.com/f/']` ou `[/^https:\/\/example\.com\/f\//]`). [Syntaxe de Rust](https://docs.rs/regex/latest/regex/#syntax) : pas de *look-around*. |

### Réglages

```js
settings: [
  { key: 'url', label: 'Adresse du serveur', type: 'url', placeholder: 'http://nas:8080', required: true },
  { key: 'token', label: 'Jeton', type: 'secret', help: 'Sur la page de votre profil' },
  { key: 'quality', label: 'Qualité', type: 'select', options: ['basse', { value: 'haute', label: 'La meilleure' }], default: 'haute' },
  { key: 'verbose', label: 'Détails dans le journal', type: 'toggle' },
]
```

`type` vaut `text`, `url`, `secret`, `toggle` ou `select`. `placeholder`, `help`, `required` et `default` sont
facultatifs. `name`, `description`, `label` et `help` peuvent être donnés en plusieurs langues :
`label: { en: 'Token', fr: 'Jeton' }`. Un plugin ne peut pas être activé tant que ses réglages obligatoires sont vides. Dans
`ctx.settings`, chaque clé est présente : un texte vide ou `false` si rien n’a été saisi.

Le serveur d’un réglage `url` peut être contacté sans figurer dans `hosts`, même sur le réseau local.

### Fonctions

Toutes sont facultatives et peuvent être `async`.

| Fonction | |
|---|---|
| `onFinished(pkg, ctx)` | Le téléchargement est fini, vérifié et extrait. |
| `onFailed(pkg, ctx)` | Un téléchargement, une extraction ou le débrideur a échoué pour de bon : voir `pkg.error`. |
| `test(ctx)` | Le bouton *Enregistrer et tester* : renvoie un court texte, ou lève l’erreur à afficher. |
| `organize(pkg, ctx)` | Choisit le dossier d’un téléchargement laissé en automatique, une seule fois, au démarrage de son premier fichier. Renvoie `null` pour laisser faire Rustload, ou `{ folder?, path? }` : `folder` est le nom d’un de vos dossiers, `path` un sous-dossier comme `'Série/Saison 1'`. Le sous-dossier du téléchargement, s’il y en a un, va dedans. Le premier plugin qui répond l’emporte ; après 15 secondes ou une erreur, le téléchargement continue sans lui. |
| `resolve(url, ctx)` | Transforme un lien de `matches` en fichier : `{ url, filename?, size?, headers? }`. Renvoie `null` quand le fichier n’existe plus ; une erreur est réessayée plus tard. Sert aussi à vérifier les liens avant de les télécharger. |
| `expand(url, ctx)` | Pour les liens vers un dossier : `{ name?, files: [{ url, name?, size?, dir? }] }`, ou `null` pour un seul fichier. Chaque fichier suit ensuite le chemin habituel, `resolve` de ce plugin compris. |

Les débrideurs et les hébergeurs pris en charge directement passent avant les plugins pour les liens qu’ils
acceptent, sauf celui des partages Nextcloud, que n’importe quel domaine peut avoir.

### `pkg`

| Champ | |
|---|---|
| `id`, `name` | |
| `status` | `completed`, `failed`, ou `downloading` dans `organize` |
| `dir` | Dossier du téléchargement sur le disque, `null` dans `organize` |
| `folder` | Nom de votre dossier Rustload, ou `null` |
| `external` | `true` si Sonarr, Radarr… l’a envoyé : ces applications déplacent elles-mêmes leurs fichiers |
| `size` | En octets |
| `error` | Pourquoi il a échoué, ou `null` |
| `files` | `[{ name, path, size }]` : `path` vaut `null` tant que le fichier n’est pas téléchargé, et les archives ont pu être supprimées après leur extraction |
| `links` | Ce qui a été ajouté |

### `ctx`

| Membre | |
|---|---|
| `ctx.settings` | Valeurs des réglages, par clé |
| `ctx.packages` | Dans `onFinished` et `onFailed` : les téléchargements de cet appel, `[pkg]` sans `batch` |
| `await ctx.fetch(url, { method, headers, body })` | Envoie une requête et renvoie `{ status, ok, url, headers, text(), json() }`. `text()` et `json()` s’attendent comme dans un navigateur, `headers` est un objet aux noms en minuscules et `url` l’adresse après redirections. Un `body` qui n’est pas du texte part en JSON. Lève une erreur quand le serveur est injoignable, pas pour un code comme 404. |
| `ctx.log(…)` | Écrit une ligne dans le journal (100 par appel) |
| `await ctx.sleep(ms)` | Attend |

Le langage est du JavaScript moderne, `await` au premier niveau compris, sans ce que les navigateurs et
Node.js y ajoutent : ni `URL`, ni `setTimeout`, ni `document`, ni `require`. Un plugin tient dans un seul
fichier : il ne peut pas en importer d’autres.

## Exemples

### Appeler un webhook

```js
export default {
  id: 'webhook',
  name: 'Webhook',
  description: 'Envoie les téléchargements finis et en échec à un webhook.',
  version: '1.0.0',
  settings: [{ key: 'url', label: 'Adresse', type: 'url', required: true }],

  onFinished: (pkg, ctx) => send(ctx, `${pkg.name} est prêt`),
  onFailed: (pkg, ctx) => send(ctx, `${pkg.name} a échoué : ${pkg.error}`),
  async test(ctx) {
    await send(ctx, 'Bonjour de Rustload')
    return 'Message envoyé'
  },
}

async function send(ctx, text) {
  const response = await ctx.fetch(ctx.settings.url, { method: 'POST', body: { text } })
  if (!response.ok) throw new Error(`le webhook a répondu HTTP ${response.status}`)
}
```

### Ranger à sa façon

Rustload range déjà les [séries et les films](configuration.md#séries-et-films). Pour un autre classement,
par exemple un dossier par année et par mois :

```js
export default {
  id: 'mes-mois',
  name: 'Par mois',
  description: 'Range chaque téléchargement dans un dossier par année et par mois.',
  version: '1.0.0',

  organize() {
    const now = new Date()
    return { path: `${now.getFullYear()}/${String(now.getMonth() + 1).padStart(2, '0')}` }
  },
}
```

### Prendre en charge un site

Pour un site imaginaire dont les liens ressemblent à `https://files.example.com/d/abc123`.

```js
export default {
  id: 'example-files',
  name: 'Example Files',
  description: 'Télécharge depuis files.example.com.',
  version: '1.0.0',
  hosts: ['files.example.com'],
  matches: [/^https:\/\/files\.example\.com\/d\/\w+/],

  async resolve(url, ctx) {
    const id = url.split('/').pop()
    const response = await ctx.fetch(`https://files.example.com/api/files/${id}`)
    if (response.status === 404) return null
    if (!response.ok) throw new Error(`le site a répondu HTTP ${response.status}`)
    const file = await response.json()
    return { url: file.download_url, filename: file.name, size: file.size, headers: { Referer: url } }
  },
}
```

## Sécurité et limites

Un plugin tourne dans son propre petit moteur JavaScript (QuickJS), lancé pour chaque appel et fermé ensuite.
Il n’a accès ni aux fichiers, ni aux programmes, ni aux variables d’environnement. Il voit les téléchargements et
les liens qu’on lui donne et ses propres réglages, et ne peut contacter que ses `hosts` (sur internet) et les
serveurs de ses réglages `url`, redirections comprises. Les fichiers indiqués par un plugin peuvent être
n’importe où, sauf sur le réseau local. N’installez quand même que des plugins en qui vous avez confiance : un
plugin qui prend en charge un site décide de ce que vous téléchargez, et n’importe lequel peut parler de vos
liens à ses `hosts`.

| Limite | |
|---|---|
| Temps | 60 secondes par appel (15 pour `organize`), dont 5 de calcul |
| Mémoire | 32 Mio |
| Réponse à `ctx.fetch` | 4 Mio |
| Fichier | 256 Kio |
| Plugins en même temps | 4, les autres attendent |

Installer, modifier et tester des plugins demande d’être connecté : la clé d’API ne peut que lire la liste. Un
plugin est désactivé à son installation. Un secret enregistré n’est plus jamais affiché, et il est masqué dans le
journal et les messages d’erreur. De même, **les plugins et leurs réglages ne font pas partie des sauvegardes**,
car restaurer un fichier ne doit jamais permettre de lancer du code. Copiez vous-même le dossier `plugins` et
saisissez à nouveau les réglages.

Si Rustload s’arrête pendant les secondes d’attente de `batch`, cet appel est perdu.

## Proposer un plugin pour le catalogue

Le catalogue est le dossier `plugins/catalog/` du dépôt : un fichier par plugin, avec ses textes en anglais et
en français, et `index.json`, écrit par `UPDATE_CATALOG=1 cargo test the_index_describes_the_plugins`.
Envoyez une *pull request* avec la version du service sur laquelle vous l’avez essayé. Une fois acceptée,
chaque Rustload le propose, sans attendre une nouvelle version.
