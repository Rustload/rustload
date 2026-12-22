# API HTTP de Rustload

Toutes les adresses sont sous `/api` et parlent JSON. L’interface est servie depuis `/`.

Conventions :

- Les dates sont en **secondes unix** (`i64`), sauf si le nom du champ finit par `_ms`.
- Les tailles sont en **octets**, les vitesses en **octets par seconde**.
- `null` veut dire « inconnu » ou « sans objet ».
- Une erreur a un statut autre que 2xx et le corps `{ "error": "message lisible", "code": "CODE_MACHINE" }`.
  Le message est en anglais.
- Une requête identifiée par le cookie de session doit envoyer l’en-tête `X-Rustload-Request: 1` pour
  toute méthode autre que `GET`/`HEAD` (sinon `403 CSRF`) : il prouve qu’elle vient de l’interface et
  non d’un autre site.
- Un outil peut utiliser l’en-tête `X-Api-Key` au lieu d’une session. La clé d’API ne donne pas accès à
  `/api/settings*`, `/api/accounts*`, `/api/notifications*`, `/api/auth/*`, `/api/backup*`, `/api/files*`,
  `/api/integrations/*`, `/api/system/diagnostics`, `/api/media/install`, `/api/media/ffmpeg/install`
  ni `/api/extraction/*`, et ne peut que lire `/api/categories` et `/api/plugins*`
  (`403 SESSION_REQUIRED`).
- L’identification passe par un cookie de session (`rustload_session`, HttpOnly, SameSite=Strict). Toutes
  les routes `/api/*`, sauf `/api/auth/status`, `/api/auth/login`, `/api/auth/setup`, `/api/auth/handoff`
  et `/api/health`, répondent `401 {code:"UNAUTHORIZED"}` sans session valide (sauf si l’écran de
  connexion est désactivé côté serveur). `/api/v2` a ses propres règles, voir
  [plus bas](#sonarr-radarr-lidarr-et-prowlarr--apiv2).
- Quand l’écran de connexion est désactivé côté serveur (`RUSTLOAD_AUTH=false`), une requête dont le `Host`
  n’est ni local ni listé dans `RUSTLOAD_ALLOWED_HOSTS` reçoit `403 HOST_NOT_ALLOWED` (en texte brut hors
  de `/api`), sauf sur `/api/health`. Voir
  [configuration.md](configuration.md#sans-lécran-de-connexion).

Dans cette page, un **package** est ce que l’interface appelle un téléchargement : un ou plusieurs
fichiers ajoutés ensemble.

---

## Connexion

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/auth/status` | – | `{ auth_enabled: bool, setup_required: bool, setup_code_required: bool, user: { username } \| null, desktop: bool }` |
| POST | `/api/auth/setup` | `{ username, password, code?: string }` | `{ user: { username } }` + cookie. `409 ALREADY_SETUP` si un utilisateur existe, `403 SETUP_CODE` si le code manque ou est faux (voir plus bas), `429 TOO_MANY_ATTEMPTS` |
| POST | `/api/auth/login` | `{ username, password, remember?: bool }` | `{ user: { username } }` + cookie. `401 INVALID_CREDENTIALS`, `429 TOO_MANY_ATTEMPTS` |
| POST | `/api/auth/logout` | – | `204` |
| PUT | `/api/auth/password` | `{ current_password, new_password }` | `204`. `400 INVALID_CREDENTIALS` |
| GET | `/api/auth/handoff?code=…&next=…` | – | App de bureau seulement : `303` vers `next` + cookie. `401` si le code est inconnu ou déjà utilisé, `404` sur un serveur |
| POST | `/api/desktop/pair` | `{ browser?: string }` | App de bureau seulement, pour l’extension de navigateur : `{ api_key, url }` une fois autorisée dans l’app (voir plus bas) |

Un mot de passe a au moins 8 caractères. Le corps est limité à 16 Kio (`413 PAYLOAD_TOO_LARGE`).

`setup_code_required` vaut `true` quand l’administrateur n’est pas encore créé et que la requête ne vient
pas clairement du réseau local : `POST /api/auth/setup` demande alors le `code` écrit dans le journal du
serveur (`ABCD-2345` ; la casse, les espaces et le tiret ne comptent pas). Un code faux compte comme une
connexion ratée, un code absent non. Après 20 échecs, une adresse reçoit `429 TOO_MANY_ATTEMPTS` pendant
15 minutes au plus.

`desktop` vaut `true` quand Rustload tourne dans l’app de bureau, sur cet ordinateur. Son interface ne
répond que sur `127.0.0.1`, son compte a un mot de passe aléatoire, et l’app ouvre la fenêtre par
`/api/auth/handoff` avec un code à usage unique valable une minute ; `next` doit être un chemin de
l’interface (tout le reste renvoie vers `/`). Dans ce cas, `current_password` est facultatif dans
`PUT /api/auth/password` : choisir un mot de passe permet à un navigateur du même ordinateur de se connecter.

`/api/desktop/pair` relie l’extension de navigateur à l’app de bureau sans copier la clé d’API : l’app
demande l’accord de la personne (en nommant `browser`, tel que l’extension l’indique) et la requête attend
la réponse une minute au plus. Seules les requêtes de cet ordinateur avec l’`Origin` d’une extension
(`chrome-extension://`, `moz-extension://`, `safari-web-extension://`) sont acceptées, et seule cette
origine peut lire la réponse (CORS, requête préalable comprise). Erreurs : `403 NOT_AN_EXTENSION`,
`403 PAIRING_REFUSED`, `408 PAIRING_TIMEOUT`, `409 PAIRING_IN_PROGRESS` (l’app pose déjà la question),
`503 PAIRING_UNAVAILABLE` (l’app ne peut pas encore la poser), `404` sur un serveur. La clé est celle de
*Paramètres › Connexions* ; en générer une nouvelle déconnecte l’extension.

## Système et file d’attente

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/system` | – | `System` |
| POST | `/api/queue/pause` | – | `System` (pause générale : ce qui est en cours s’arrête, rien ne démarre) |
| POST | `/api/queue/resume` | – | `System` |
| POST | `/api/extraction/7zip/install` | – | `System` une fois 7-Zip 26.06 (`7z.exe` et `7z.dll`, RAR compris) installé dans `<config>/bin` (session seulement, Windows). L’installeur officiel et le `7zr.exe` qui l’ouvre viennent des versions GitHub de 7-Zip et sont comparés à des sommes SHA-256 écrites dans Rustload. `409 UPDATE_IN_PROGRESS`, `400 UNSUPPORTED_PLATFORM` (autres systèmes : utilisez leur gestionnaire de paquets), `502 INSTALL_FAILED` |
| GET | `/api/health` | – | `{ status: "ok", version }`, **public**, sans identification. `503 { status: "error", version, error, code: "UNHEALTHY" }` quand la base de données ne répond pas |

```ts
type System = {
  version: string
  download_root: string        // par exemple "/downloads"
  uptime_secs: number
  extractor: string | null     // "7zz" | "7z" | null (null = seul le .zip est pris en charge)
  extractor_installable: boolean  // 7-Zip peut être installé par POST /api/extraction/7zip/install (Windows)
  installing_extractor: boolean   // cette installation est en cours
  paused: boolean              // pause générale
  schedule_open: boolean       // false = en dehors de la plage horaire
  disk: { free: number, total: number } | null
  disk_low: boolean            // moins d’espace libre que storage.min_free_mib : les transferts attendent
  media: {                     // dernière détection des outils vidéo ; null avant la première
    ytdlp: string | null       // version de yt-dlp, null = introuvable
    ffmpeg: boolean
  } | null
}
```

### Diagnostic

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/system/diagnostics` | – | `{ checks: DiagnosticCheck[] }` (session seulement, répond en moins de 3 s) |

```ts
type DiagnosticCheck = {
  id: string                       // stable, voir plus bas ; sert à traduire
  status: "ok" | "warn" | "error"
  title: string                    // texte anglais par défaut, par exemple "Disk space"
  detail: string                   // texte anglais par défaut, par exemple "120 GiB free of 2 TiB (6%)."
  hint: string | null              // texte anglais par défaut : quoi faire (possible aussi avec "ok")
}
```

| `id` | Vérifie |
|---|---|
| `download_dir_writable` | Un fichier peut être créé dans le dossier principal (sinon `error`) |
| `config_dir_writable` | La même chose pour le dossier de configuration |
| `disk_space` | L’espace libre : `error` sous 1 Gio, `warn` sous 5 % ou sous ce que la file demande encore |
| `extractor` | 7-Zip est trouvé, avec sa version (`warn` : ZIP seulement, ou le programme ne démarre pas) |
| `media` | yt-dlp et ffmpeg sont trouvés, avec leur version (`warn` : l’un des deux manque) |
| `permissions` | uid/gid/umask sous Linux, et si `PUID`/`PGID` ont été appliqués (`warn` en root) |
| `timezone` | `TZ` et l’heure locale (`warn` : fuseau inconnu, ou `TZ` absent alors que des horaires sont activés ; l’app de bureau suit le fuseau de l’ordinateur) |
| `accounts` | Les comptes débrideurs activés dont la dernière vérification a échoué (`warn`) |
| `auth` | `warn` quand l’écran de connexion est désactivé et que la requête n’est pas passée par un reverse proxy (en-têtes `X-Forwarded-*`/`Forwarded`), ou en HTTPS sans `RUSTLOAD_SECURE_COOKIES` |
| `internet` | Une requête HEAD vers `https://www.cloudflare.com/cdn-cgi/trace` (`warn` si elle échoue) |
| `clock` | L’horloge du système, comparée à l’en-tête `Date` de cette réponse (`warn` au-delà de 60 s, ou si elle n’a pas pu être vérifiée) |

Les vérifications se font dans cet ordre ; d’autres pourront s’ajouter (un `id` inconnu s’affiche avec ses
textes anglais).

## Surveillance — `GET /metrics`

Des métriques Prometheus au format texte (`text/plain; version=0.0.4`). L’adresse est en dehors de `/api` et
répond `404` tant que `settings.integrations.metrics` ne vaut pas `true`. Elle demande la clé d’API, envoyée
en `Authorization: Bearer <clé>` ou `X-Api-Key: <clé>` (sinon `401` ; rien n’est demandé quand l’écran de
connexion est désactivé côté serveur).

| Métrique | Type | Étiquettes | Sens |
|---|---|---|---|
| `rustload_up` | gauge | – | Toujours `1` |
| `rustload_build_info` | gauge | `version` | Toujours `1` |
| `rustload_download_speed_bytes` | gauge | – | Vitesse totale du moment, en octets/s |
| `rustload_downloads` | gauge | `state` = `active` \| `queued` \| `paused` \| `failed` | Fichiers des packages inachevés : en transfert, en attente, en pause, en échec |
| `rustload_queue_remaining_bytes` | gauge | – | Octets restants des fichiers en cours et en attente |
| `rustload_disk_free_bytes`, `rustload_disk_total_bytes` | gauge | – | Disque du dossier principal (absent si inconnu) |
| `rustload_downloaded_bytes_total` | counter | – | Octets des fichiers terminés (statistiques, depuis le début) |
| `rustload_files_completed_total` | counter | – | Fichiers terminés |
| `rustload_files_failed_total` | counter | – | Fichiers en échec définitif |
| `rustload_account_traffic_left_bytes` | gauge | `provider`, `account_id` | Comptes activés qui annoncent une limite de trafic |
| `rustload_account_premium_until_seconds` | gauge | `provider`, `account_id` | Comptes activés dont l’accès premium a une date de fin, en secondes unix |
| `rustload_uptime_seconds` | gauge | – | Secondes depuis le démarrage |

## Packages (la file)

Un **package** regroupe un ou plusieurs fichiers (des liens collés ensemble, ou le contenu d’un magnet ou
d’un torrent). Il porte le dossier de destination et les options de fin de téléchargement. Les packages
inachevés forment la *file*, les packages terminés l’*historique*.

```ts
type PackageStatus =
  | "queued"       // attend une place
  | "downloading"  // au moins un fichier est en transfert
  | "paused"       // mis en pause par l’utilisateur
  | "debrid"       // magnet ou torrent en préparation chez le débrideur
  | "verifying"    // fichiers comparés à leur somme de contrôle (avant l’extraction)
  | "extracting"   // extraction
  | "completed"
  | "failed"       // au moins un fichier en échec définitif, ou erreur du débrideur ou de l’extraction

type Package = {
  id: number
  name: string
  category_id: number | null    // null = automatique (choisi d’après les fichiers)
  dest_dir: string | null       // dossier absolu, fixé au démarrage du premier fichier
  create_subfolder: boolean
  extract: boolean
  delete_archives: boolean
  archive_password: string | null
  source_kind: "links" | "magnet" | "torrent"
  status: PackageStatus
  paused: boolean
  error: string | null
  debrid: DebridProgress | null        // magnets et torrents seulement
  extract_progress: number | null      // 0..1 pendant l’extraction
  verify_progress: number | null       // 0..1 pendant la vérification
  position: number
  created_at: number
  finished_at: number | null
  total_size: number                   // somme des tailles connues
  downloaded: number
  media: MediaOptions | null           // null sans lien vidéo (voir Sites vidéo)
  files: Download[]
}

type DebridProgress = {
  status: string        // texte du service, par exemple "Downloading", "Ready", "Upload fail"
  progress: number      // 0..1
  speed: number         // vitesse chez le débrideur, en octets/s
  seeders: number | null
  size: number | null
}

type DownloadStatus =
  | "queued" | "resolving" | "downloading" | "paused" | "completed" | "failed" | "skipped"

type Download = {
  id: number
  package_id: number
  url: string
  filename: string | null
  size: number | null
  downloaded: number
  status: DownloadStatus
  error: string | null
  via: string | null               // "direct", le Provider.id qui a débloqué le lien, un plugin d’hébergeur, ou "yt-dlp"
  host: string | null              // par exemple "1fichier.com"
  path: string | null              // chemin absolu, une fois terminé
  attempts: number
  retry_at: number | null          // présent en attendant une nouvelle tentative automatique
  position: number
  created_at: number
  started_at: number | null
  finished_at: number | null
  // valeurs du moment (0 / null quand rien ne se passe)
  speed: number
  eta: number | null               // secondes
  connections: number              // toujours 1 avec yt-dlp
  media: MediaMeta | null          // liens vidéo : ce que yt-dlp a indiqué (titre, durée...)
  map: string | null               // carte des segments, voir plus bas ; null sauf pendant un transfert
                                   // qui accepte plusieurs connexions (plages acceptées, taille connue)
  heads: number[]                  // position d’écriture de chaque connexion, 0..1 de la taille
  checksum: Checksum | null        // null = non vérifié (aucune somme connue, ou pas encore terminé)
}

type Checksum = {
  algo: "crc32" | "md5" | "sha1" | "sha256" | "sha512"
  status: "ok" | "mismatch"        // "mismatch" : le fichier a été supprimé et est téléchargé une seconde fois,
                                   // puis échoue avec l’erreur "checksum mismatch (<algo>)"
}
```

**Carte des segments.** `map` compte exactement 100 caractères : le caractère *i* décrit la *i*-ième tranche
de 1 % du fichier par le chiffre `floor(part terminée × 9)`. `"9"` : la tranche est complète ; `"0"` à `"8"` :
elle l’est en partie. `heads` (trié, 4 décimales) indique où écrit chaque connexion ; posez ces points sur la
carte pour voir les connexions avancer et se partager le travail.

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/packages` | – | `{ packages: Package[] }` (la file, dans l’ordre) |
| POST | `/api/packages` | `AddRequest` | `{ packages: Package[] }`. `400 NO_LINKS`, `400 UNKNOWN_CATEGORY`, `400 NO_MAGNET_ACCOUNT` (magnets sans compte capable de les traiter) |
| POST | `/api/packages/batch` | `{ packages: AddRequest[] }` (1..=100) | `{ packages: Package[] }` : tous les packages créés, dans l’ordre de la requête. Tout est d’abord validé (mêmes erreurs que ci-dessus, message précédé de `package N: ` ; `400 INVALID_BATCH` pour 0 ou plus de 100), puis ajouté dans l’ordre. Une erreur du débrideur à l’envoi d’un magnet arrête le lot ; les packages déjà ajoutés restent |
| POST | `/api/packages/torrent` | multipart : une ou plusieurs parties `file` (.torrent) + une partie `options` (JSON `AddOptions`) | `{ packages: Package[] }` |
| PATCH | `/api/packages/:id` | `PackagePatch` | `Package` |
| DELETE | `/api/packages/:id?files=true` | – | `204`. Les fichiers partiels sont toujours supprimés, les fichiers terminés seulement avec `files=true` |
| POST | `/api/packages/:id/pause` | – | `Package` |
| POST | `/api/packages/:id/resume` | – | `Package` |
| POST | `/api/packages/:id/retry` | – | `Package` (remet les fichiers en échec dans la file) |
| POST | `/api/packages/:id/extract` | – | `Package` (relance l’extraction). `409 EXTRACT_NOT_READY` tant que des fichiers se téléchargent |
| POST | `/api/packages/:id/folder` | `{ category_id: number }` | `Package` : déplace un package terminé vers une autre catégorie, où il est rangé comme si elle avait été choisie dès le début. Erreurs plus bas |
| POST | `/api/packages/:id/move` | `{ to: "top" \| "bottom" \| "up" \| "down" }` | `204` |
| POST | `/api/packages/reorder` | `{ ids: number[] }` | `204` |
| POST | `/api/downloads/:id/pause` | – | `204` |
| POST | `/api/downloads/:id/resume` | – | `204` |
| POST | `/api/downloads/:id/retry` | – | `204` |
| PATCH | `/api/downloads/:id` | `{ name: string }` | `204` : renomme un fichier, quel que soit son état, tout de suite ou à son arrivée sur le disque. Son extension reste. Erreurs plus bas |
| DELETE | `/api/downloads/:id` | – | `204` |

```ts
type AddOptions = {
  name?: string                   // nom du package ; par défaut, d’après le premier fichier ou le magnet
  category_id?: number | null     // null ou absent = automatique
  create_subfolder?: boolean      // par défaut : settings.storage.create_subfolder
  extract?: boolean               // par défaut : settings.postprocess.extract
  delete_archives?: boolean       // par défaut : settings.postprocess.delete_archives
  archive_password?: string
  paused?: boolean                // ajouter sans démarrer
  media?: Partial<MediaOptions>   // liens vidéo seulement ; les champs absents viennent de settings.media.defaults
}
type AddRequest = AddOptions & {
  links: string                   // texte brut, liens séparés par des espaces ou des lignes. Les liens http(s)
                                  // forment un seul package, chaque magnet a le sien, et chaque playlist,
                                  // chaîne ou album aussi (un fichier par vidéo)
}
type PackagePatch = {
  name?: string
  category_id?: number | null     // 409 DEST_LOCKED dès qu’un fichier a démarré
  create_subfolder?: boolean      // 409 DEST_LOCKED dès qu’un fichier a démarré
  extract?: boolean
  delete_archives?: boolean
  archive_password?: string | null
  media?: Partial<MediaOptions>   // les champs absents ne changent pas ; vaut pour les fichiers pas encore démarrés
}
```

`POST /api/packages` (avec des liens vidéo) et `PATCH /api/packages/:id` répondent
`400 INVALID_MEDIA_OPTIONS` quand `media.subtitle_langs` n’est pas une liste de codes de langue.

## Vérification des liens

Les liens sont vérifiés avant d’être ajoutés : qui les téléchargera, s’ils sont en ligne, leur nom et leur
taille, les doublons, le contenu des dossiers. La vérification n’ajoute rien ; ajoutez les liens retenus avec
`POST /api/packages/batch` (les liens de dossiers et les listes M3U s’ajoutent tels quels et s’ouvrent à
l’ajout).

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| POST | `/api/links/check` | `{ urls: string[], scan_pages?: boolean, probe?: boolean }` | `{ results: LinkInfo[] }` |

`urls` : de 1 à 50 adresses http(s) ou magnets (`400 NO_LINKS`, `400 TOO_MANY_LINKS`, `400 INVALID_LINK` pour
tout le reste). Les résultats arrivent dans le même ordre. Les liens sont vérifiés 8 par 8, chacun en 20 s au
plus et l’ensemble en 30 s au plus : un lien qui n’a pas eu le temps revient `unknown`, avec
`error: "the check took too long"`. Avec `scan_pages: true`, les pages web sont lues (5 Mio au plus) et leurs
liens à télécharger renvoyés dans `found`. Avec `probe: false`, rien n’est contacté : chaque résultat dit
seulement qui téléchargerait le lien (`handler`, d’après les sites vidéo, les hébergeurs annoncés par les
comptes et les plugins) et s’il est en double (`duplicate`), avec `status: "unknown"` ; l’extension de
navigateur le demande pour la page affichée.

```ts
type LinkInfo = {
  url: string                      // tel qu’envoyé, sans les espaces autour
  kind: "http" | "magnet"
  handler: {
    type: "debrid" | "hoster" | "direct" | "page" | "magnet" | "media" | "playlist"   // d’autres pourront s’ajouter
    id: string | null              // Provider.id ("alldebrid"), id du plugin d’hébergeur ("mega"), id du site vidéo
                                   // ("youtube", "hls" pour un flux HLS), "m3u" pour une liste ; null pour direct et page
    name: string                   // "AllDebrid", "MEGA", "Direct", "Web page", "Magnet" (sans compte), "HLS", "M3U"
    account_id: number | null      // compte débrideur essayé en premier (les autres suivent en cas d’échec)
  }
  host: string | null              // "1fichier.com" ; null pour un magnet
  status: "online" | "offline" | "unknown" | "unsupported"
  filename: string | null          // nom du fichier, du dossier, ou dn du magnet
  size: number | null              // octets ; total du dossier quand toutes les tailles sont connues ; xl du magnet
  error: string | null             // pourquoi offline, unsupported ou unknown, si on le sait
  duplicate: { location: "queue" | "history", package_id: number, package_name: string } | null
  folder: {
    name: string | null
    files: number                  // nombre total de fichiers
    size: number | null            // null tant qu’une taille est inconnue
    entries: { name: string, size: number | null, rel_dir: string }[]   // les 200 premiers fichiers
  } | null
  found: string[] | null           // scan_pages seulement, si handler.type == "page" : liens absolus, 1000 au plus ;
                                   // null si la page n’a pas été lue
  magnet: { name: string | null, info_hash: string } | null   // info_hash : hexadécimal en minuscules (v1)
  media: MediaInfo | null          // liens vidéo : réponse de yt-dlp, `entries` laissé vide (voir Sites vidéo)
}
```

- Les **sites vidéo** (YouTube, Vimeo...) passent par yt-dlp quand ils sont activés dans *Paramètres › Sites
  vidéo* : `type: "media"`, `id` et `name` du site, interrogé avec yt-dlp (titre dans `filename`, `size`
  estimée, `media`) ; une vidéo indisponible est `offline`, un direct `unsupported`. Sans yt-dlp, un lien
  qu’un compte débrideur ou un plugin d’hébergeur prend en charge leur revient (comme au téléchargement), les
  autres sont `type: "media"`, `unsupported` (yt-dlp manque).
- **`handler`** suit l’ordre du téléchargement : un magnet va au premier compte activé capable de le traiter
  (`unsupported` sans un tel compte ; un magnet n’est pas interrogé, il est donc `unknown` sinon). Un lien
  http(s) va au premier compte débrideur activé qui prend en charge l’hébergeur (si *Utiliser les comptes
  débrideurs pour les hébergeurs compatibles* est activé dans *Paramètres › Comptes*), puis à un plugin
  d’hébergeur intégré, sinon il est téléchargé directement. Un lien direct qui répond par une page HTML est
  `type: "page"`, `status: "unsupported"` : analysez la page au lieu de l’ajouter.
- Les **dossiers** (MEGA, Google Drive, MediaFire, listes Pixeldrain, Gofile, SwissTransfer, kDrive, pCloud,
  partages Nextcloud et ownCloud, éléments d’Internet Archive, versions GitHub) sont listés par leur plugin,
  quel que soit celui qui téléchargera les fichiers : `status: "online"` avec `folder`, ou `offline` si le
  dossier n’existe plus ou est vide.
- Les **listes M3U** (liens finissant par `.m3u8` ou `.m3u`, ou servis en `application/vnd.apple.mpegurl`,
  `audio/x-mpegurl`...) sont lues avant les comptes débrideurs et les plugins. Un flux HLS est `type: "media"`,
  `id: "hls"`, `name: "HLS"`, vérifié comme un lien vidéo (titre tiré de l’adresse dans `filename`, `media`) ;
  `unsupported` quand les sites vidéo sont désactivés. Un lien `.m3u8` illisible (`403`...) est traité comme un
  flux : yt-dlp l’obtiendra peut-être avec les bons en-têtes. Toute autre liste est `type: "playlist"`,
  `id: "m3u"`, `name: "M3U"` : `status: "online"`, `filename` et `size` à null, `folder` avec le nom de la
  liste et ses liens (titre `#EXTINF` ou nom du fichier, `size` à null, 200 affichés au plus sur 1000 gardés),
  ou `offline` si elle ne contient aucun lien. Une liste s’ajoute sous forme de liens, comme un dossier.
- **Doublons** : même adresse qu’un fichier déjà présent dans un package (exactement, fragment compris), ou même
  info-hash qu’un package de magnet. Les packages inachevés (`queue`) passent avant l’`history`.
- L’**analyse d’une page** garde les magnets, les liens des hébergeurs pris en charge par un plugin ou un compte
  débrideur activé, et les liens dont le nom finit par une extension d’archive (`.partN.rar`, `.001`, `.r00`
  compris), d’image disque, d’installeur, de vidéo, de musique, d’ebook ou PDF, `.torrent`, `.m3u8` ou `.m3u` ;
  les liens relatifs partent de l’adresse finale de la page et de `<base href>`, les doublons sont retirés et
  l’ordre du document est gardé.

## Historique

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/history?q=&category_id=&limit=50&offset=0` | – | `{ items: Package[], total: number }` (les plus récents d’abord, 500 au plus à la fois) |
| DELETE | `/api/history` | – | `204` (oublie toutes les entrées, les fichiers restent sur le disque). Quand `integrations.arr.enabled` est activé, les packages que Sonarr, Radarr... n’ont pas encore retirés restent |
| DELETE | `/api/history/:id?files=true` | – | `204` |
| POST | `/api/history/:id/redownload` | – | `{ packages: Package[] }` |

## Statistiques

Un fichier est compté quand il se termine, dans la journée locale (fuseau horaire du système, `TZ` avec Docker).
Les statistiques ne dépendent pas de l’historique : le vider ne les efface pas.

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/stats?days=30` | – | `Stats` sur les `days` derniers jours, aujourd’hui compris (ramené entre 1 et 365) |

```ts
type Stats = {
  days: number
  totals: {                     // sur la période
    bytes: number
    files: number               // fichiers terminés (une seule fois chacun, même téléchargés à nouveau)
    packages: number            // packages terminés sans erreur (une seule fois chacun, même extraits à nouveau)
    failed: number              // fichiers en échec définitif
    avg_speed: number | null    // octets ÷ secondes de transfert, null sans transfert
    peak_speed: number | null   // plus haute vitesse totale de la période (mesurée chaque seconde)
  }
  all_time: { bytes: number, files: number, since: number | null }  // since = premier fichier compté
  daily: {                      // tous les jours de la période, à zéro s’il le faut, du plus ancien au plus récent
    day: string                 // "AAAA-MM-JJ"
    bytes: number
    files: number
    failed: number
    peak_speed: number | null
  }[]
  hosts: { host: string, bytes: number, files: number }[]   // les 8 premiers en octets, puis "other" (le reste) ;
                                                            // "" = hébergeur inconnu
  providers: { via: string, bytes: number, files: number }[] // tous, par octets ; via = "direct",
                                                             // Provider.id ou nom du plugin d’hébergeur
  hours: number[]               // 24 valeurs : octets terminés par heure locale de la journée
}
```

## Categories (les dossiers de destination)

```ts
type Category = {
  id: number
  name: string                // "Downloads" sur une nouvelle installation, puis ceux de l’utilisateur
  path: string                // relatif à download_root, ou absolu
  resolved_path: string       // chemin absolu réellement utilisé
  extensions: string[]        // en minuscules, sans le point. Servent au mode automatique
  pattern: string             // règle : expression régulière sans distinction de casse ("" = aucune), voir plus bas
  kind: "" | "series" | "movies" // contenu reconnu à son nom et envoyé ici
  layout: string              // sous-dossiers créés pour lui, par exemple "{title}/Season {season}"
  is_default: boolean         // choisi quand aucune règle ni extension ne correspond
  position: number            // les règles sont essayées dans cet ordre
  missing: boolean            // dossier absolu qui n’existe pas (volume non monté)
}
```

Le mode automatique prend la première catégorie dont le `pattern` correspond au nom du package, à l’un de ses
liens ou de ses noms de fichiers, puis la première dont le `kind` est celui que les noms annoncent, puis celle
dont les `extensions` correspondent au plus grand nombre de fichiers, puis la catégorie par défaut. Un fichier
envoyé vers un dossier `missing` échoue tant que celui-ci n’existe pas. Sur une nouvelle installation, la
catégorie par défaut est le dossier principal. Tout sauf `GET` demande une session.

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/categories` | – | `{ categories: Category[], download_root: string }` |
| POST | `/api/categories` | `{ name, path, extensions: string[], pattern?: string, kind?: "" \| "series" \| "movies", layout?: string, is_default?: bool }` | `Category`. `400 INVALID_PATTERN` pour une règle invalide (500 caractères au plus), `400 INVALID_LAYOUT` pour des sous-dossiers qui sortent du dossier ou utilisent un champ inconnu, `400 CONFIG_FOLDER` quand le dossier est celui de la configuration de Rustload, ou à l’intérieur |
| PUT | `/api/categories/:id` | comme POST | `Category` |
| DELETE | `/api/categories/:id` | – | `204`. `409 DEFAULT_CATEGORY` pour celle par défaut |
| GET | `/api/categories/preview?name=` | – | `{ category_id: number \| null, path: string }` : où irait un téléchargement de ce nom |
| POST | `/api/categories/reorder` | `{ ids: number[] }` | `204` |

## Fichiers

Ce que contiennent les dossiers de l’utilisateur : le dossier principal et les catégories. Session
uniquement, `GET` compris. Les chemins sont absolus, tels que `GET /api/files` les donne ; rien n’est
accessible hors de ces dossiers, liens sur le disque compris. Les fichiers en cours de téléchargement ne
sont pas listés.

```ts
type FileListing = {
  roots: { name: string | null, path: string, missing: boolean }[]
  path: string | null           // le dossier listé
  entries: { kind: "folder" | "file", name: string, path: string, size: number | null, modified: number | null }[]
  moves: FileMove[]
}
type FileMove = { id: number, name: string, to: string, done: number, total: number }  // octets copiés vers un autre disque
```

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/files?path=` | – | `FileListing`, sans entrées quand `path` est absent |
| POST | `/api/files/folder` | `{ path, name }` | `{ path }` : crée un dossier dans `path` |
| POST | `/api/files/rename` | `{ path, name }` | `{ path }` |
| POST | `/api/files/move` | `{ paths: string[], to: string }` | `{ moves: FileMove[] }` : immédiat sur le même disque, sinon copié en arrière-plan (événement `files`) |
| DELETE | `/api/files/moves/:id` | – | `204` : arrête une copie ; les originaux restent |
| POST | `/api/files/delete` | `{ paths: string[] }` | `204` : pour de bon |

Erreurs de ces adresses, de `PATCH /api/downloads/:id`, du renommage et du déplacement des packages :
`404 NOT_FOUND`, `400 OUTSIDE_FOLDERS`, `400 INVALID_NAME`, `400 INTO_ITSELF`, `409 NAME_TAKEN` (rien n’est
jamais remplacé), `409 FILE_BUSY` (un package non terminé ou un déplacement en a besoin),
`409 FILE_FOLLOWED` (envoyé par Sonarr ou Radarr), `409 ARCHIVE_PART` (un volume pas encore extrait),
`409 ROOT_FOLDER` (un des dossiers de l’utilisateur), `409 DISK_ERROR`.

## Comptes (débrideurs et hébergeurs premium)

Plusieurs débrideurs sont pris en charge, ainsi que les comptes premium de certains hébergeurs (par leur API
officielle). Pour un lien, les comptes qui prennent en charge son hébergeur sont essayés dans cet ordre : le
compte premium de l’hébergeur, les débrideurs dans l’ordre de `position` (le plus petit d’abord), le compte
sans premium de l’hébergeur ; les comptes mis de côté après un quota ou une erreur passagère viennent en
dernier. Si aucun ne débloque le lien, les plugins intégrés puis le téléchargement direct prennent le relais.
Le compte d’un hébergeur ne sert que pour les liens de son site.

```ts
type Provider = {
  id: string                  // débrideurs : "alldebrid" | "realdebrid" | "premiumize" | "debridlink" | "torbox"
                              //             | "megadebrid" | "deepbrid" | "highway" | "putio"
                              // hébergeurs : "1fichier" | "rapidgator" | "keep2share" | "fileboom" | "tezfiles"
  name: string                // "AllDebrid"
  website: string             // "https://alldebrid.com"
  api_key_url: string         // page où trouver sa clé d’API (services "credentials" : le site)
  device_auth: boolean        // connexion par code possible (sans copier de clé)
  magnets: boolean            // traite les magnets et les .torrent (toujours false pour un hébergeur)
  kind: "debrid" | "hoster"   // hoster = compte premium d’un hébergeur, pour ses propres liens seulement
  auth: "api_key" | "credentials" // ce que l’on saisit : une clé d’API, ou un identifiant (e-mail) et un mot de
                              // passe (hébergeurs, mais aussi les débrideurs "megadebrid" et "highway")
}

type Account = {
  id: number
  provider: string            // Provider.id
  label: string
  enabled: boolean
  position: number
  api_key_masked: string      // "abcd••••wxyz" ; toujours "••••" pour les services "credentials" (mot de passe)
  username: string | null     // nom indiqué par le service, sinon l’identifiant de connexion
  premium: boolean
  premium_until: number | null
  traffic_left: number | null // octets, null = illimité ou inconnu
  last_check: number | null
  last_error: string | null
}
```

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/accounts` | – | `{ accounts: Account[], providers: Provider[] }` |
| POST | `/api/accounts` | `{ provider, label?, api_key?, username?, password? }` | `Account` (voir plus bas) |
| PUT | `/api/accounts/:id` | `{ label?, enabled?, api_key?, username?, password? }` | `Account` (de nouveaux secrets sont vérifiés comme à la création) |
| DELETE | `/api/accounts/:id` | – | `204` |
| POST | `/api/accounts/:id/check` | – | `Account` (actualise l’état premium) |
| POST | `/api/accounts/reorder` | `{ ids: number[] }` | `204` |
| POST | `/api/accounts/device/:provider/start` | – | `{ user_code, verification_url, expires_in, poll_token }` |
| POST | `/api/accounts/device/:provider/poll` | `{ poll_token }` | `{ status: "pending" \| "activated" \| "expired", account: Account \| null }` |

Pour créer un compte, `api_key` est obligatoire avec les services `auth: "api_key"`, `username` et `password`
avec les services `auth: "credentials"` (une chaîne vide compte comme absente). Les identifiants sont vérifiés
auprès du service avant d’enregistrer le compte :

- `400 INVALID_API_KEY` : clé d’API absente ou refusée, ou identifiant et mot de passe envoyés à un service qui
  demande une clé ;
- `400 INVALID_CREDENTIALS` : identifiant ou mot de passe absent ou refusé (le message dit pourquoi, par exemple
  un captcha ou une double authentification exigés par le site), ou clé d’API envoyée à un tel service ;
- `400 UNKNOWN_PROVIDER`, `400 DEBRID_ERROR` (service injoignable...).

`PUT` peut changer l’identifiant seul ou le mot de passe seul ; un secret absent de la requête est gardé. Les
mots de passe et les jetons de session ne sont jamais renvoyés.

Connexion par code : affichez `user_code` et un lien vers `verification_url`, puis appelez `poll` toutes les 5 s
environ jusqu’à `activated` (un compte est créé) ou `expired`.

## Notifications

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| POST | `/api/notifications/test` | `NotificationTarget` | `204`, ou `400 {error}` avec l’erreur d’envoi |

## Intégrations

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| POST | `/api/settings/api-key` | – | `{ api_key }` : génère une nouvelle clé d’API (l’ancienne ne fonctionne plus) |
| POST | `/api/integrations/telegram/test` | `{ token?: string }` | `{ username }` du bot (`getMe`) ; `token` vide ou absent = celui enregistré. `400 INVALID_TOKEN` (mal formé), `400 TELEGRAM_ERROR` avec le message de Telegram (par exemple `Unauthorized`) |

Un outil tiers peut s’identifier avec l’en-tête `X-Api-Key: <clé>` au lieu du cookie de session.

## Assistants IA — `POST /mcp`

Un serveur [Model Context Protocol](https://modelcontextprotocol.io) en HTTP (mise en place :
[configuration.md](configuration.md#assistants-ia)). Il est en dehors de `/api` et répond `404` tant que
`settings.integrations.mcp` ne vaut pas `true`. Il demande la clé d’API, envoyée dans
`Authorization: Bearer <clé>` ou `X-Api-Key: <clé>` (`401` sinon ; aucune identification quand elle est
désactivée sur le serveur). Une requête dont l’`Origin` est un autre site reçoit `403`.

La version `2026-07-28` est servie, avec ses en-têtes et `server/discover` ; les clients de `2025-11-25` et
`2025-06-18` commencent par `initialize`. Une requête par `POST`, avec une réponse en JSON : ni session ni
flux (`GET` et `DELETE` répondent `405`).

| Outil | Arguments | Réponse |
|---|---|---|
| `get_status` | – | Vitesse, fichiers en cours et en attente, temps restant, pause, espace disque libre |
| `list_downloads` | `limit?` (20, 100 au plus) | Téléchargements non terminés |
| `search_history` | `query?`, `limit?` | Téléchargements terminés, les plus récents d’abord |
| `get_download` | `id` | Un téléchargement avec ses fichiers |
| `list_folders` | – | Noms et chemins des dossiers |
| `add_download` | `links[]`, `name?`, `folder?` (un nom), `archive_password?`, `paused?` | Ce qui a été ajouté |
| `pause`, `resume` | `id?` | Un téléchargement, ou toute la file sans `id` |
| `retry` | `id` | |
| `rename_download` | `id`, `name` | |
| `rename_file` | `file_id`, `name` | |
| `move_download` | `id`, `folder` | |

Aucun outil ne supprime quoi que ce soit. Les réponses ne contiennent jamais les liens des fichiers. Un refus
est une réponse avec `isError: true` et sa raison.

## Sonarr, Radarr, Lidarr et Prowlarr — `/api/v2`

La partie de l’[API WebUI de qBittorrent](https://github.com/qbittorrent/qBittorrent/wiki/WebUI-API-(qBittorrent-4.1))
v2 que ces applications utilisent, pour que Rustload soit leur client de téléchargement (mise en place :
[sonarr-radarr.md](sonarr-radarr.md)). Tout répond `404` tant que `settings.integrations.arr.enabled` ne vaut
pas `true`. Seuls les packages ajoutés ici sont listés, en file ou terminés, jusqu’à leur suppression.

L’**identification** est distincte du reste de l’API, et demandée même avec `RUSTLOAD_AUTH=false` :
`POST auth/login`, avec n’importe quel `username` et la clé d’API comme `password`, répond `Ok.` et un cookie de
session (`SID`, 24 heures, fermé par un redémarrage ou une nouvelle clé d’API) qui ne vaut que sous `/api/v2`.
Une clé fausse donne `Fails.` et compte comme une connexion ratée ; une adresse qui en a trop reçoit `403`.
`Authorization: Bearer <clé d’API>` fonctionne aussi. Sans l’un ni l’autre, `403`.

Le corps d’un `POST` est un formulaire, encodé comme une URL ou en multipart. `hashes` contient des info-hash
séparés par `|`.

| Méthode | Chemin | Paramètres | Remarques |
|---|---|---|---|
| POST | `auth/login`, `auth/logout` | `username`, `password` | |
| GET | `app/version`, `app/webapiVersion` | – | `v4.6.7`, `2.9.3` |
| GET | `app/preferences` | – | `save_path` (dossier principal), `dht`, `queueing_enabled`, limites de partage (désactivées) |
| GET | `torrents/info` | `category`, `hashes` | Champs plus bas |
| GET | `torrents/properties`, `torrents/files` | `hash` | `404` pour un hash inconnu |
| GET | `torrents/categories` | – | `{ [name]: { name, savePath } }` : les catégories de Rustload et celles créées ici |
| POST | `torrents/createCategory` | `category` | Crée `<dossier principal>/<category>`, sauf si Rustload a une catégorie de ce nom. `409` pour un nom invalide |
| POST | `torrents/setCategory` | `hashes`, `category` | Les fichiers ne bougent pas |
| POST | `torrents/add` | `urls` (magnets, un par ligne) ou fichiers `.torrent`, `category`, `paused` ou `stopped` | `Ok.`, `Fails.` (pas un magnet, aucun compte débrideur, refusé par le débrideur), `409` tant que le même torrent se télécharge, `415` pour un fichier invalide. Les autres paramètres sont ignorés, `savepath` compris |
| POST | `torrents/delete` | `hashes`, `deleteFiles` | Retire le package de la file ou de l’historique ; `deleteFiles=true` supprime son dossier |
| POST | `torrents/pause`, `stop`, `resume`, `start` | `hashes` | |
| POST | `torrents/topPrio` | `hashes` | Place en haut de la file |
| POST | `torrents/setShareLimits`, `setForceStart`, `addTags` | – | Accepté, sans effet |

`state` dans `torrents/info` :

| État | Package |
|---|---|
| `metaDL`, `stalledDL`, `downloading` | chez le débrideur : en attente, sans sources, en téléchargement |
| `queuedDL`, `downloading` | prêt chez lui : en attente, en téléchargement |
| `pausedDL` | en pause |
| `checkingUP` | téléchargé, en vérification ou en extraction |
| `pausedUP` | terminé : peut être importé et retiré (`ratio` et `ratio_limit` valent 0) |
| `error` | en échec : débrideur, téléchargement ou extraction |

`content_path` est le dossier du package, toujours à l’intérieur de `save_path`, le dossier de sa catégorie.
Ajouter un torrent dont le package est terminé ou en échec le remplace ici (un package en échec est supprimé, un
package terminé reste dans l’historique).

## Plugins

Des fichiers JavaScript qui réagissent aux packages, choisissent un dossier ou prennent en charge des liens :
voir [plugins.md](plugins.md). Tout sauf `GET` demande une session.

```ts
type Plugin = {
  id: string                  // "jellyfin" ; le nom du fichier pour un plugin de l’utilisateur illisible
  name: PluginText
  description: PluginText
  version: string
  author: string | null
  homepage: string | null
  builtin: boolean            // fourni avec Rustload : ne peut pas être remplacé
  enabled: boolean
  hosts: string[]             // domaines qu’il peut contacter, en plus des serveurs de ses réglages `url`
  settings: PluginSetting[]
  capabilities: ("finished" | "failed" | "hoster" | "organize" | "test")[]
  error: string | null        // pourquoi le fichier est inutilisable
  last_error: string | null   // de la dernière exécution, depuis le démarrage de Rustload
}

type PluginSetting = {
  key: string
  label: PluginText
  type: "text" | "url" | "secret" | "toggle" | "select"
  placeholder: string | null
  help: PluginText | null
  required: boolean
  options: { value: string, label: PluginText }[]   // "select" seulement
  default: string | boolean | null
  value?: string | boolean    // valeur actuelle ou par défaut ; absente pour un secret
  set: boolean                // a une valeur (secrets compris)
}

// Un texte, ou un par langue : { en: "API key", fr: "Clé d’API" }
type PluginText = string | Record<string, string>
```

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/plugins` | – | `{ plugins: Plugin[] }` : les plugins intégrés d’abord. Relit le dossier des plugins |
| GET | `/api/plugin-catalog` | – | `{ plugins: { id, name, description, version, homepage, installed, update }[] }` : ce que `catalog` installe ; `update` quand il est plus récent que celui installé. Lu sur GitHub, une fois par heure au plus. `502 CATALOG_UNAVAILABLE` |
| POST | `/api/plugins` | `{ url: string }`, `{ source: string }` ou `{ catalog: string }` (un id) | `Plugin`, installé et désactivé ; un plugin du même `id` est mis à jour et garde son état. `400 INVALID_PLUGIN` (illisible, plus de 256 Kio), `400 DOWNLOAD_FAILED`, `409 BUILTIN_PLUGIN` |
| PUT | `/api/plugins/:id` | `{ enabled?: bool, settings?: Record<string, string \| boolean \| null> }` | `Plugin`. Un réglage absent garde sa valeur, `null` revient à la valeur par défaut. `400 INVALID_SETTING` (inconnu ou invalide, ou obligatoire et absent alors que le plugin est activé), `400 INVALID_PLUGIN` pour l’activation d’un plugin illisible |
| DELETE | `/api/plugins/:id` | – | `204` : supprime le fichier et ses réglages. Un plugin intégré est désactivé et oublie ses réglages |
| POST | `/api/plugins/:id/test` | – | `{ message: string }`, avec les réglages enregistrés, plugin activé ou non. `400 PLUGIN_TEST_FAILED`, `400 INVALID_SETTING` quand un réglage obligatoire manque |

## Sauvegarde

Une sauvegarde est un document JSON avec les paramètres, les catégories, les comptes **et leurs
identifiants**, et les packages inachevés (sous forme de liens à ajouter à nouveau). Les utilisateurs, les
sessions, l’historique, les statistiques et les [plugins](#plugins) avec leurs réglages n’y sont pas. Session
seulement.

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/backup` | – | `Backup` en pièce jointe, `rustload-backup-AAAA-MM-JJ.json` |
| POST | `/api/backup/restore?queue=false` | `Backup` (32 Mio au plus) | `RestoreSummary`. `400 INVALID_BACKUP` (pas une sauvegarde de Rustload, `format` inconnu, paramètres invalides) |

```ts
type Backup = {
  format: 1
  app: "rustload"
  version: string                 // version de Rustload qui l’a écrite
  created_at: number
  settings: Settings              // complets, secrets compris
  categories: { id: number, name: string, path: string, extensions: string[], is_default: boolean }[]
  accounts: { provider: string, label: string, enabled: boolean, credentials: object }[]
                                  // identifiants tels qu’enregistrés, sans le `token` de session des
                                  // comptes à mot de passe (renouvelé à la connexion)
  queue: {
    name: string
    category: string | null       // nom de la catégorie, null = automatique
    options: {
      create_subfolder: boolean, extract: boolean, delete_archives: boolean, archive_password: string | null
      media?: MediaOptions        // packages avec des liens vidéo (yt-dlp) seulement
    }
    links: string[]               // packages "links" : fichiers pas encore téléchargés
    source_kind: "links" | "magnet" | "torrent"
    source: string | null         // magnet ou nom du fichier .torrent
    torrent: string | null        // contenu du .torrent, en base64
  }[]
}

type RestoreSummary = {
  settings: true                  // paramètres remplacés
  categories: number              // catégories mises à jour ou créées
  accounts: number                // comptes ajoutés
  packages: number                // packages ajoutés à nouveau (queue=true)
  skipped: { key: string, value: string }[]   // paramètres de la sauvegarde non appliqués (voir plus bas)
  errors: string[]                // éléments ignorés, par exemple "account `x`: unknown provider `y`", "<package>: <error>"
}
```

Règles de restauration, appliquées en une seule transaction (sauf la file) :

- Les **paramètres** sont remplacés. `watch.category_id` suit la catégorie restaurée. La clé d’API actuelle est
  toujours gardée. Les paramètres qui lancent des programmes, ou leur passent des fichiers et des options, le
  sont aussi quand la sauvegarde contient une autre valeur non vide : `hooks.package_finished`,
  `hooks.package_failed`, `media.ytdlp_path`, `media.ffmpeg_path`, `media.cookies_file` et `media.extra_args`.
  Ces valeurs sont renvoyées dans `skipped`, pour que l’utilisateur les relise et les saisisse à nouveau.
- Les **catégories** sont reconnues à leur nom (sans distinction de casse) : celles qui existent gardent leur id
  et sont mises à jour, les autres sont créées ; celles que la sauvegarde ne connaît pas restent, après les
  autres. La catégorie par défaut de la sauvegarde le devient (sans elle, l’actuelle reste). Celles dont le
  dossier est dans le dossier de configuration sont écartées et signalées dans `errors`.
- Un **compte** est ajouté, sauf si un compte du même service existe déjà avec la même `api_key`, sinon le même
  `username` (sans distinction de casse), sinon le même `client_id` OAuth (Real-Debrid), sinon les mêmes autres
  identifiants une fois les jetons (`token`, `access_token`, `refresh_token`, `expires_at`) mis à part : un
  jeton renouvelé ne crée pas de doublon.
- **File** (`queue=true`) : chaque package est ajouté à nouveau par le chemin habituel, **en pause**. Les magnets
  et les torrents demandent un compte débrideur. Restaurer deux fois ajoute les packages deux fois.

## Sites vidéo (yt-dlp)

Les liens des sites vidéo et audio connus (YouTube, Vimeo, Twitch, SoundCloud, X, TikTok, Instagram...) sont
téléchargés avec yt-dlp, et non par les comptes débrideurs et les plugins d’hébergeurs. Le comportement est
décrit dans [configuration.md](configuration.md#sites-vidéo-yt-dlp).

```ts
type MediaOptions = {
  quality: "best" | "2160" | "1440" | "1080" | "720" | "480" | "360" | "audio"
  audio_format: "best" | "m4a" | "mp3" | "opus" | "flac"   // utilisé quand quality == "audio"
  container: "auto" | "mp4" | "mkv"
  subtitles: boolean
  subtitle_langs: string        // "en,fr", expressions régulières comme "en.*", ou "all"
  embed_metadata: boolean
  embed_thumbnail: boolean
  sponsorblock: "off" | "mark" | "remove"
}

type MediaMeta = {              // Download.media
  id: string | null             // id sur le site, par exemple celui de la vidéo YouTube
  title: string | null
  duration_secs: number | null
  thumbnail: string | null      // adresse de l’image sur le site
  uploader: string | null
  extractor: string | null      // extracteur de yt-dlp, par exemple "youtube"
}

type MediaInfo = {
  title: string | null
  uploader: string | null
  duration_secs: number | null
  thumbnail: string | null
  webpage_url: string | null
  extractor: string | null      // par exemple "youtube", "youtube:tab"
  is_live: boolean
  // count : total annoncé par le site (pour une chaîne : les vidéos trouvées dans ses onglets)
  playlist: { title: string | null, count: number } | null
  // 500 au plus ; pour une chaîne, les vidéos de ses onglets (vidéos, shorts, directs) à la suite
  entries: { url: string, title: string | null, duration_secs: number | null }[]
  filesize_approx: number | null   // une seule vidéo : taille estimée des formats choisis par défaut
}

type MediaStatus = {
  enabled: boolean                                                  // settings.media.enabled
  ytdlp: { path: string, version: string | null, managed: boolean } | null   // null = introuvable
  ffmpeg: { path: string, version: string | null } | null
  updating: boolean                     // yt-dlp est en cours d’installation ou de mise à jour
  ffmpeg_installable: boolean           // ffmpeg peut être installé par POST /api/media/ffmpeg/install (Windows)
  installing_ffmpeg: boolean            // cette installation est en cours
  last_update_check: number | null      // secondes unix
  latest_version: string | null         // dernière version officielle vue (null avant la première recherche)
}
```

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/media/status` | – | `MediaStatus` |
| POST | `/api/media/install` | – | `MediaStatus` une fois le dernier yt-dlp officiel installé dans `<config>/bin` (session seulement). `409 UPDATE_IN_PROGRESS`, `400 UNSUPPORTED_PLATFORM`, `502 INSTALL_FAILED` (réseau, somme de contrôle différente, programme qui ne démarre pas) |
| POST | `/api/media/ffmpeg/install` | – | `MediaStatus` une fois `ffmpeg.exe` et `ffprobe.exe` installés dans `<config>/bin` (session seulement, Windows ; environ 200 Mo à télécharger). Mêmes erreurs que `/api/media/install` |
| POST | `/api/media/probe` | `{ url }` | `MediaInfo` (2 à 10 s environ). `400 MEDIA_UNAVAILABLE` avec le message de yt-dlp (privée, supprimée, non prise en charge...) ou après 30 s (attente comprise quand 4 demandes sont déjà en cours), `409 MEDIA_DISABLED`, `503 YTDLP_MISSING` |

`install` télécharge depuis GitHub le fichier de cette plateforme (`yt-dlp_musllinux[_aarch64]` sur un Linux
musl comme l’image Docker, `yt-dlp_linux[_aarch64]` avec glibc, `yt-dlp.exe` sous Windows, `yt-dlp_macos` sous
macOS), le compare au `SHA2-256SUMS` de la version, vérifie qu’il démarre, puis remplace d’un coup la copie gérée
par Rustload. `ffmpeg/install` télécharge la version de FFmpeg recommandée par yt-dlp
(`ffmpeg-master-latest-win64-gpl.zip` ou `-winarm64-gpl.zip`, de
[yt-dlp/FFmpeg-Builds](https://github.com/yt-dlp/FFmpeg-Builds)), la compare au `checksums.sha256` de la version
et prend `ffmpeg.exe` et `ffprobe.exe` dans son dossier `bin`.

## Journal

```ts
type LogEntry = { id: number, ts_ms: number, level: "ERROR" | "WARN" | "INFO" | "DEBUG", target: string, message: string }
```

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/logs?limit=500&level=INFO` | – | `{ entries: LogEntry[] }` (les plus anciennes d’abord, `level` = niveau minimum) |
| DELETE | `/api/logs` | – | `204` (vide le journal gardé en mémoire) |
| GET | `/api/logs/file` | – | Pièce jointe `text/plain`, le fichier de journal actuel |

## Paramètres

| Méthode | Chemin | Corps | Réponse |
|---|---|---|---|
| GET | `/api/settings` | – | `Settings` |
| PUT | `/api/settings` | `Settings` | `Settings` (`400 INVALID_SETTINGS` avec un message) |

```ts
type Settings = {
  general: {
    language: string                // "en", "fr"... ; "" = suit la langue du navigateur
    theme: "dark" | "light" | "system"
    light_variant: "rust" | "cobalt" | "verdigris"
    dark_variant: "ember" | "abyss" | "violet"
  }
  downloads: {
    max_parallel: number            // 1..20, 3 par défaut
    connections: number             // par téléchargement, 1..32, 8 par défaut
    min_split_size_mib: number      // ne pas découper en dessous, 1..64, 4 par défaut
    speed_limit_enabled: boolean
    speed_limit_kib: number         // Kio/s, globale
    max_retries: number             // 0..50, 5 par défaut
    retry_delay_secs: number        // 30 par défaut
    timeout_secs: number            // délai de connexion et de lecture, 30 par défaut
    user_agent: string
    file_exists: "rename" | "overwrite" | "skip"
    auto_start: boolean             // démarrer aussitôt les nouveaux packages
  }
  schedule: {
    enabled: boolean                // true : les téléchargements n’avancent que pendant la plage
    start: string                   // "HH:MM", heure locale (fuseau du système, TZ avec Docker)
    end: string                     // "HH:MM" ; end < start : la plage passe minuit
    days: boolean[]                 // 7 valeurs, à partir du lundi
    speed_rules: SpeedRule[]        // 10 au plus, [] par défaut ; valent que `enabled` soit activé ou non
  }
  storage: {
    create_subfolder: boolean       // valeur par défaut des nouveaux packages
    min_free_mib: number            // Mio, 0..1048576, 1024 par défaut ; 0 désactive la protection du disque
  }
  postprocess: {
    extract: boolean
    delete_archives: boolean
    passwords: string[]             // essayés dans l’ordre quand une archive est chiffrée
    verify_checksums: boolean       // comparer les fichiers aux .sfv/.md5/.sha* du package et aux sommes
                                    // données par le service, avant l’extraction ; true par défaut
  }
  debrid: {
    enabled: boolean                // utiliser les comptes pour les hébergeurs pris en charge
    delete_magnets: boolean         // retirer les magnets du service une fois téléchargés
  }
  watch: {                          // dossier surveillé : les fichiers déposés là sont importés
    enabled: boolean
    dir: string                     // relatif au dossier de configuration, ou absolu, "/watch" par défaut
    category_id: number | null      // null = automatique
  }
  clicknload: {
    enabled: boolean                // écoute de Click'n'Load v2 (RUSTLOAD_CNL_HOST / RUSTLOAD_CNL_PORT)
    paused: boolean                 // ajouter en pause ce qui est reçu (true par défaut) ; ces liens ne sont pas
                                    // contactés avant la reprise du package (ni nom ni taille)
  }
  notifications: {
    targets: NotificationTarget[]
  }
  hooks: {                          // commandes lancées avec des variables d’environnement RUSTLOAD_*
    package_finished: string        // "" = désactivé
    package_failed: string
  }
  integrations: {
    api_key: string                 // en lecture seule ici ; à renouveler par POST /api/settings/api-key
    metrics: boolean                // métriques Prometheus sur /metrics (false par défaut)
    mcp: boolean                    // répondre aux assistants IA sur /mcp (false par défaut)
    arr: {                          // client de téléchargement de Sonarr, Radarr, Lidarr et Prowlarr
      enabled: boolean              // false par défaut : /api/v2 répond 404
    }
  }
  telegram_bot: {                   // bot qui reçoit liens et commandes (sans adresse publique)
    enabled: boolean                // false par défaut
    token: string                   // de @BotFather, "123456789:AAE..." ; obligatoire si activé
    allowed_chats: string[]         // ids de discussions (entiers sous forme de texte, "123456789", "-1001234567890")
  }
  media: {                          // sites vidéo avec yt-dlp
    enabled: boolean                // true par défaut
    ytdlp_path: string              // programme ou son dossier ; "" (par défaut) = copie gérée, puis PATH
    ffmpeg_path: string             // programme ou son dossier ; "" (par défaut) = <config>/bin, puis PATH
    auto_update: boolean            // true par défaut : mise à jour quotidienne du yt-dlp géré
    generic_pages: boolean          // false par défaut : essayer yt-dlp sur les pages web inconnues
    cookies_file: string            // cookies.txt au format Netscape, relatif au dossier de configuration ou absolu ; "" = aucun
    extra_args: string              // avancé, ajouté à chaque appel de yt-dlp (les guillemets groupent, pas de shell) ;
                                    // les options gérées par Rustload (-o, -P, --print, --exec...) sont refusées
    defaults: MediaOptions          // best / best / auto / pas de sous-titres ("en") / métadonnées et pochette intégrées / SponsorBlock off
  }
}

// Quand des règles sont actives, la limite de vitesse est la plus basse entre la limite globale (si activée)
// et celles des règles actives. Mêmes plages que les horaires : début et fin égaux = toute la journée,
// end < start = passe minuit (ce qui suit minuit appartient au jour où la plage a commencé).
type SpeedRule = {
  enabled: boolean                  // true par défaut
  start: string                     // "HH:MM", heure locale, "08:00" par défaut
  end: string                       // "HH:MM", "23:00" par défaut
  days: boolean[]                   // 7 valeurs, à partir du lundi
  limit_kib: number                 // Kio/s, >= 1, 1024 par défaut
}

type NotificationEvent =
  | "package_finished" | "package_failed" | "queue_finished" | "extract_failed"
  | "checksum_failed"               // un fichier ne correspond pas à sa somme (envoyé à chaque fois)
  | "disk_low"                      // espace libre sous storage.min_free_mib (une fois par épisode)

type NotificationTarget = {
  id: string                        // choisi par le client, stable
  name: string
  kind: "webhook" | "discord" | "telegram" | "ntfy" | "gotify"
  enabled: boolean
  url: string                       // adresse du webhook, du webhook Discord, du sujet ntfy ou du serveur Gotify
  token: string                     // jeton du bot Telegram, de l’application Gotify ou d’accès ntfy ("" si aucun)
  chat_id: string                   // Telegram seulement
  events: NotificationEvent[]
}
```

Formats du dossier surveillé : `.torrent`, `.magnet` / `.txt` / `.links` (un lien ou un magnet par ligne). Les
fichiers importés sont déplacés dans `<dossier>/.imported/` (ou `.failed/`).

## Événements en direct — `GET /api/events` (Server-Sent Events)

| Événement | Données |
|---|---|
| `stats` (chaque seconde) | `{ speed, active, queued, paused, schedule_open, speed_limit, speed_rule_active, queue_remaining, eta, disk_free, disk_total, disk_low }`. `speed_limit` est la limite **appliquée** en octets/s (limite globale et règles actives) ou `0`, `speed_rule_active` dit si une règle de vitesse s’applique, `eta` est en secondes ou `null`, `disk_low` est celui de `System` |
| `progress` (chaque seconde, seulement s’il se passe quelque chose) | `{ downloads: [{ id, package_id, status, downloaded, size, speed, eta, connections, map, heads }], packages: [{ id, status, debrid, extract_progress, verify_progress }] }`. `map` et `heads` : voir *Carte des segments* ; `packages[].status` vaut `"debrid"`, `"verifying"` ou `"extracting"` |
| `queue` | `{}` : la file a changé, relisez `/api/packages` |
| `history` | `{}` : l’historique a changé |
| `files` | `{ moves: FileMove[] }` : les dossiers de l’utilisateur ont changé, ou une copie avance (chaque seconde) |
| `plugins` | `{}` : un plugin a été installé, modifié ou retiré, ou son `last_error` a changé, relisez `/api/plugins` |
| `log` | `LogEntry` |
| `notice` | `{ level: "success" \| "info" \| "warning" \| "error", key: string, params: Record<string, string>, message: string }` : un événement à montrer ; traduisez-le avec `key` et `params`, `message` est le texte anglais par défaut. Clés : `package_finished` {name}, `package_failed` {name, error}, `extract_failed` {name, error}, `queue_finished`, `download_failed` {name, error}, `account_error` {label, error}, `watch_imported` {file, count}, `clicknload_added` {name, count}, `debrid_ready` {name}, `checksum_failed` {name, file, algo} (`name` = package ; niveau `warning` quand le fichier est téléchargé à nouveau, `error` quand il échoue), `disk_low` {free} (octets, en texte ; une fois à chaque déclenchement), `telegram_added` {name, count} (name : noms des packages séparés par `", "`, count : liens ou fichiers reçus), `media_updated` {version} (le yt-dlp géré a été mis à jour) |
| `resync` | `{}` : le client a manqué des événements, relisez tout |
