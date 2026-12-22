# Architecture

Rustload est un seul programme Rust (Tokio + axum + SQLite) qui contient une interface web en Svelte. Cette
page explique comment les morceaux s’assemblent, pour qui veut contribuer.

```
                    ┌────────────────────────── rustload ───────────────────────────┐
 browser ── HTTP ──►│ api/      REST + SSE (/api/events)        web.rs  embedded UI   │
                    │   │                                                             │
                    │   ▼                                                             │
                    │ engine/   scheduler ─► task ─► resolve ─► transfer ─► file      │
                    │   │          │          │        │                              │
                    │   │          │          │        ├─ debrid/   (accounts)        │
                    │   │          │          │        └─ hosters/  (built-in plugins)│
                    │   │          │          └─ media    (media sites through yt-dlp)│
                    │   │          ├─ remote   (magnets processed by debrid)          │
                    │   │          ├─ checker  (names, sizes, dead links)             │
                    │   │          ├─ verify   (checksums, checksum.rs)               │
                    │   │          └─ postprocess ─► extract/ (7-Zip, ZIP)            │
                    │   ▼                                                             │
                    │ db/  SQLite (sqlx)    settings.rs  live settings (watch channel)│
                    │ integrations/  watch folder · Click'n'Load · notify · hooks     │
                    └─────────────────────────────────────────────────────────────────┘
```

## Organisation du code

| Chemin | Rôle |
|---|---|
| `src/lib.rs` | `Server::start` : abandon des privilèges, journal, base de données, moteur, serveur HTTP ; `Server::stop` ; le `Handle` avec lequel l’app de bureau le pilote |
| `src/main.rs` | Le programme serveur : configuration lue dans l’environnement, arrêt sur Ctrl+C ou SIGTERM |
| `src/config.rs` | Variables d’environnement |
| `src/settings.rs` | Paramètres de l’utilisateur : document JSON en base, validé, diffusé par un canal `watch` |
| `src/db/` | Un module par table ; du SQL simple avec `sqlx` |
| `src/models.rs` | Lignes de la base et énumérations qu’elles contiennent (statuts, étapes) |
| `src/engine/` | Le moteur de téléchargement (plus bas) |
| `src/debrid/` | Les débrideurs, derrière le trait `DebridService`, et `DebridManager` (choix du compte) |
| `src/hosters/` | Les plugins d’hébergeurs intégrés, derrière le trait `Hoster` |
| `src/plugins/` | Les plugins des utilisateurs : bac à sable JavaScript, description et réglages, règles réseau (plus bas) |
| `plugins/` | Les plugins intégrés, inclus dans le programme ; `plugins/catalog/` est lu sur GitHub (`catalog.rs`) |
| `src/media/` | Les sites vidéo avec yt-dlp : reconnaissance du site, options, processus et lecture de sa sortie, programme géré |
| `src/extract/` | Reconnaissance des archives (regroupement des volumes) et extraction |
| `src/engine/release.rs` | Lit les noms de release (séries, saisons, films) et crée les sous-dossiers d’une catégorie |
| `src/engine/files.rs` | Renomme et déplace les fichiers une fois téléchargés, et liste les dossiers de l’utilisateur ; on n’y entre que par `locate`, qui refuse ce qui est en dehors |
| `src/checksum.rs` | Algorithmes, lecture des fichiers de sommes (`.sfv`, `.md5`, `.sha*`), calcul au fil de la lecture |
| `src/integrations/` | Dossier surveillé, Click'n'Load, notifications, scripts, bot Telegram |
| `src/api/` | Réponses HTTP, identification, vues JSON ; `arr.rs` répond à Sonarr, Radarr... comme un serveur qBittorrent (`/api/v2`), `mcp.rs` aux assistants IA (`/mcp`) |
| `src/net.rs` | Règles sur les adresses et les noms : local ou public, réseaux de confiance |
| `src/fetch.rs` | Client HTTP des téléchargements et des vérifications de liens (aucune redirection d’internet vers le réseau local), réponses de taille limitée |
| `src/events.rs` | Bus d’événements qui alimente les Server-Sent Events |
| `src/stats.rs` | Statistiques : notées à la fin de chaque fichier (chaque fichier et package une seule fois, colonnes `counted`), regroupées pour `/api/stats` |
| `src/backup.rs` | Export, validation et restauration des sauvegardes (paramètres, catégories, comptes, file) |
| `src/diagnostics.rs` | Vérifications de l’installation : une fonction par vérification, listées dans `diagnostics::run` |
| `src/logging.rs` | Sortie standard, fichier renouvelé et mémoire tampon envoyée à l’interface |
| `src/privileges.rs` | `PUID`/`PGID`/`UMASK`, fichiers lisibles par leur seul propriétaire |
| `web/` | Interface Svelte 5 + Tailwind (voir `web/DESIGN.md`) |
| `desktop/` | L’app de bureau (Tauri), dans son propre espace de travail Cargo (plus bas) |

## Modèle de données

Un **package** (un téléchargement, dans l’interface) regroupe des fichiers ajoutés ensemble : une liste de
liens, ou le contenu d’un magnet ou d’un torrent. Il porte le dossier de destination et les options de fin de
téléchargement, et passe par des étapes :

```
remote ──► download ──► verify ──► extract ──► done (historique)
(magnet)      │   ▲          │
              │   └──────────┘ un fichier abîmé est téléchargé une seconde fois
              └── un fichier en échec reste dans la file jusqu’à une relance ou un retrait
```

Un package ne passe de `verify` à `extract` que lorsque tous ses fichiers sont terminés : des fichiers refusés
par une vérification interrompue (redémarrage) le renvoient à `download`, et une erreur imprévue le garde dans
`verify` pour un nouvel essai une minute plus tard.

Un **download** est un fichier. Son statut est `queued`, `resolving`, `downloading`, `paused`, `completed`,
`failed` ou `skipped`. Le statut affiché d’un package se déduit de son étape et de ses fichiers
(`PackageRow::status`).

## Le moteur

`Engine::run` est l’ordonnanceur. Il se réveille à chaque changement (et toutes les deux secondes) et :

1. arrête tout si la file est en pause, si l’on est hors de la plage horaire ou si le disque est presque plein
   (`disk_guard.rs`) ;
2. démarre les fichiers en attente jusqu’à `max_parallel` transferts (`task::run` pour chaque fichier) ;
3. démarre un suivi pour chaque package qui attend un débrideur (`remote.rs`) ;
4. démarre une vérification (`verify.rs`) et une extraction (`postprocess.rs`) à la fois ;
5. vérifie la disponibilité des nouveaux liens (`checker.rs`).

Le travail en cours est suivi en mémoire par `LiveRegistry` : compteurs d’octets (atomiques), vitesses mesurées
une fois par seconde, et un jeton d’annulation avec la raison de l’arrêt (pause, retour en file, retrait). Une
horloge publie chaque seconde les événements `stats` et `progress`.

### Un téléchargement, étape par étape (`engine/task.rs`)

Les liens vidéo (et les pages web avec `media.generic_pages`) suivent un autre chemin, voir plus bas.

1. **Résolution** (`resolve.rs`) : le compte attaché au fichier (fichiers d’un transfert de débrideur), puis les
   comptes débrideurs qui prennent en charge l’hébergeur, par priorité, puis un plugin d’hébergeur intégré, puis
   un plugin de l’utilisateur, puis le lien lui-même.
2. **Sondage** : la première requête (`Range: bytes=0-`) dit si le serveur accepte les plages, la taille et le
   nom du fichier, et son contenu est gardé pour commencer aussitôt.
3. **Dossier** : le dossier du package est choisi une fois (catégorie, sinon `organize` d’un plugin de
   l’utilisateur, sinon catégorie automatique ; puis ses sous-dossiers ou le dossier dédié).
4. **Transfert** dans `<nom>.<id>.rlpart`, avec l’état de reprise enregistré toutes les 10 s.
5. **Fin** : le fichier est renommé selon le choix fait pour les fichiers existants, sous le nom que
   l’utilisateur lui a donné entre-temps s’il y en a un, puis `lifecycle.rs` fait avancer le package
   (extraction, historique, notifications, scripts).

Les erreurs sont classées : *transient* est retentée avec une attente qui s’allonge, *fatal* met le fichier en
échec, *stopped* le remet en pause ou en attente.

### Téléchargements de Sonarr, Radarr... (`engine/arr.rs`)

Un magnet ou un torrent envoyé par ces applications est un package ordinaire avec une ligne dans `arr_packages` :
l’info-hash par lequel elles le suivent et le nom qu’elles donnent à sa catégorie. Cette ligne change deux
choses : le dossier du package est toujours nouveau, `<dossier de la catégorie>/<nom du package>` (créé par
`arr_package_dir`, jamais partagé, donc supprimable avec tout son contenu), et le package reste listé pour elles
une fois dans l’historique.

### Transfert en segments (`engine/transfer.rs`)

La place du fichier est réservée d’avance et chaque connexion écrit à sa propre position (`pwrite`). Le travail
se partage en cours de route : une connexion qui se libère prend la seconde moitié du plus grand segment restant.
La fin d’un segment peut donc reculer pendant son téléchargement ; la connexion qui le possède vérifie cette
limite avant chaque écriture, et un partage se fait toujours à `min_split` octets au moins après les données en
cours d’écriture (les écritures sont regroupées par 256 Kio au plus, toujours moins que `min_split`).

Quand un serveur répond 429 ou 503 à une connexion de plus alors que d’autres reçoivent des données, cette
connexion rend son segment et s’arrête : le nombre de connexions s’ajuste à ce que le serveur accepte, et la
limite est retenue une heure pour cet hébergeur. L’état de reprise est la liste des plages restantes, écrite
après un `fsync` des données.

Les hébergeurs chiffrés (MEGA) fournissent un `Decryptor` : le mode CTR permet de déchiffrer à n’importe quelle
position, chaque bloc est donc déchiffré à la sienne avant d’être écrit, ce qui garde les connexions multiples et
la reprise.

`LiveRegistry` garde une référence vers les segments d’un transfert en cours. L’horloge d’une seconde lit leurs
limites (plages restantes, position d’écriture de chaque connexion) et en fait la carte de 100 caractères de
l’événement `progress` ; le transfert lui-même n’a rien de plus à faire.

### Vérification des liens (`engine/grabber/`)

`POST /api/links/check` montre ce que sont les liens avant tout ajout. Chacun suit les mêmes décisions qu’un vrai
téléchargement : `handler.rs` choisit qui le télécharge dans l’ordre de `resolve.rs` (compte débrideur, plugin
d’hébergeur, le lien lui-même) et sert aussi à la vérification de disponibilité, dont le sondage
(`checker::probe_with`) donne le nom, la taille et le statut. Les dossiers sont listés par leur plugin, les
doublons cherchés par adresse (indexée) et par info-hash, et un lien direct qui répond par du HTML peut être
analysé pour y trouver des liens (`grabber/page.rs`, un lecteur tolérant d’attributs et de texte). L’interface
ajoute ensuite ce que l’utilisateur garde par `POST /api/packages/batch`, c’est-à-dire le chemin habituel, qui
ouvre les dossiers comme toujours.

### Vidéos (`engine/media.rs`, `media/`)

Les liens reconnus par `media::sites` (ou déjà confiés à yt-dlp) sautent la résolution : yt-dlp tourne dans un
processus à part, dans un dossier de travail privé à côté de la destination (`.rustload-media-<id>`). Rustload ne
lit jamais sa sortie destinée aux humains : `--print` et `--progress-template` produisent des lignes marquées
(`[rustload:info]`, `[rustload:progress]`, `[rustload:file]`...), et seules les lignes `ERROR:` sont lues pour
expliquer un échec, classé comme définitif ou à retenter selon les règles habituelles. L’image et le son se
téléchargent l’un après l’autre ; `ProgressTracker` les additionne en un seul compteur qui ne recule jamais,
donné à `LiveDownload` : l’interface n’a rien de particulier à prévoir. Le fichier terminé est mis en place avec
les règles habituelles pour les fichiers existants et les noms.

Les versions officielles de yt-dlp sont des paquets PyInstaller dont le lanceur démarre le vrai processus comme
enfant : arrêter un téléchargement arrête tout l’arbre (groupe de processus sous Unix, `taskkill /T` sous
Windows), et abandonner l’attente d’une exécution avant sa fin aussi (le `Drop` de `process::Tree`, pour les
requêtes HTTP abandonnées et les limites de temps). Sous Unix, `TMPDIR` vaut `<config>/tmp`, vidé au démarrage,
car ces paquets s’y déballent.

La vérification des liens interroge les vidéos avec `yt-dlp -J` (titre, durée, taille estimée), quatre à la fois
au plus (un sémaphore dans `MediaTools`, dont l’attente compte dans la limite de temps) ; les playlists sont
listées à l’ajout (`--flat-playlist`) et deviennent un téléchargement par vidéo. `media::tools` trouve yt-dlp et
ffmpeg (détection gardée en mémoire) et installe la version officielle après vérification de sa somme, et
`engine::media::maintain` cherche une mise à jour chaque jour sans bloquer l’ordonnanceur.

## Ajouter un débrideur

1. Créez `src/debrid/<service>.rs` avec un `pub const ID`, un `pub const INFO: ProviderInfo` et un type qui
   implémente `DebridService` (état du compte, hébergeurs pris en charge, déblocage, magnets et torrents, état et
   fichiers d’un transfert, suppression). Traduisez avec soin les erreurs du service en `DebridError` : elles
   décident du passage d’un compte à l’autre (`Quota`/`Temporary` → compte suivant, `LinkDown` → abandon).
2. Déclarez-le dans `src/debrid/mod.rs` (`providers`, `build`, `api_key_credentials`, et les fonctions de
   connexion par code si le service en propose une).
3. Si les fichiers d’un transfert sont des liens directs, marquez-les avec `mark_direct` pour que `unlock` les
   laisse passer.

Les comptes premium d’hébergeurs sont aussi des services (`kind: Hoster`, `magnets: false`) : `supported_hosts`
renvoie leur liste fixe de domaines (`HostMatcher::from_domains`) et les méthodes des magnets gardent leur version
par défaut. Les services à identifiant et mot de passe (`auth: Credentials`) gardent leur jeton de session dans les
identifiants enregistrés, par `debrid/session.rs`, et se reconnectent quand il expire
(`take_updated_credentials` enregistre le nouveau jeton).

## Ajouter un plugin d’hébergeur

Implémentez `Hoster` dans `src/hosters/<nom>.rs` : `matches` (test rapide de l’adresse), `resolve` (adresse
directe, et si besoin en-têtes, nom, taille, déchiffrement) et, pour les liens de dossiers, `expand`. Déclarez-le
dans `Hosters::default`. Un plugin ne touche jamais aux fichiers ; le moteur télécharge ce qu’il renvoie.

- `info` donne aux vérifications le nom et la taille sans passer par `resolve`, pour les services qui comptent ou
  limitent la création de liens de téléchargement (SwissTransfer, pCloud).
- `recent::Recent` garde quelques minutes la description d’un dossier, puisque ses fichiers sont résolus un par un.
- Les requêtes n’atteignent que des adresses publiques, sauf si `reach` renvoie `Reach::Any`, pour les logiciels
  que l’on héberge soi-même (Nextcloud). Ce client ne suit pas les redirections.
- Les plugins qui acceptent n’importe quel domaine viennent en dernier dans la liste, et rendent le lien avec
  `HosterLink::direct` quand le serveur se révèle être autre chose.

Gardez l’adresse de l’API dans un champ du plugin ou du service : les tests la remplacent par un serveur local
(`testing::serve`) qui répond comme le vrai.

## Plugins des utilisateurs

`src/plugins/` exécute les plugins JavaScript ([plugins.md](plugins.md)) dans QuickJS (`rquickjs`) : ceux de
`plugins/`, inclus dans le programme, et les fichiers `.js` de `<config>/plugins`. Chaque appel (`runtime.rs`)
reçoit son propre thread et son propre moteur, détruits à la fin : seuls les sources et les descriptions restent
en mémoire. La mémoire, la pile, le temps de calcul et le temps total sont limités, et une exécution que personne
n’attend plus s’arrête. `runtime.js` construit le `ctx` donné aux plugins à partir de trois fonctions natives
(`fetch`, `log`, `sleep`), leur seule sortie. `network.rs` vérifie chaque requête et chaque redirection : les
domaines déclarés ne mènent qu’à des adresses publiques, tandis que les serveurs saisis par l’utilisateur dans les
réglages `url` peuvent être locaux. `mod.rs` tient la liste et l’état (table `plugins`), donne les hébergeurs
actifs à `Hosters::added`, et est appelé par `lifecycle.rs` (terminé, en échec) et `storage.rs` (`organize`).

## Interface web

`web/` est une application Svelte 5 d’une seule page, avec des routes en `#` et des adresses relatives (elle
fonctionne donc dans n’importe quel sous-dossier d’un reverse proxy). Elle est construite dans `web/dist` et
incluse dans le programme par `rust-embed` (lue sur le disque en version de développement). Une connexion
`EventSource` tient les données à jour ; tout le reste passe par de simples `fetch` dans `src/lib/api`.

## App de bureau

`desktop/` place le même moteur et la même interface dans une app Tauri. C’est un espace de travail Cargo séparé,
avec son propre fichier de verrouillage : le serveur, son image Docker et ses vérifications ne la construisent
jamais ; elle dépend de la bibliothèque `rustload` par son chemin. Au premier démarrage, `desktop/ui/index.html`
(la seule page incluse dans l’app, et la seule qui peut appeler ses commandes) demande comment elle sera
utilisée ; le choix est gardé dans `desktop.json`, dans le dossier de données de l’app :

- **Sur cet ordinateur** (`backend::Backend::Local`) : `Config::desktop` démarre le serveur sur `127.0.0.1` (port
  8800, sauf s’il est pris), avec un compte au nom de l’utilisateur et un mot de passe aléatoire. La fenêtre ouvre
  l’interface par `Handle::login_url`, une adresse `/api/auth/handoff` à usage unique : il n’y a pas d’écran de
  connexion.
- **Avec un serveur** (`Backend::Remote`) : aucun moteur ne tourne ; la fenêtre montre l’interface du serveur
  (son écran de connexion une fois, puis son cookie de session), et l’app suit `/api/events` avec la clé d’API du
  serveur.

Dans les deux cas, `tray.rs` transforme les événements `stats` et `notice` en info-bulle de l’icône, en bouton de
pause et en notifications du système, et les magnets transmis par le système (ligne de commande sous Windows et
Linux, événement sous macOS) ouvrent l’ajout de liens à l’adresse `/?add=…`. Un second lancement passe ses
arguments à l’app déjà ouverte (extension single-instance). `updater.rs` lit le `latest.json` de la version (écrit
par `.github/scripts/release_files.py`), télécharge les mises à jour signées et les installe dans un moment calme.
`portable.rs` active le mode portable quand un dossier `data` se trouve à côté du programme : les données de l’app,
celles de ses vues web et la taille de la fenêtre (en pixels logiques dans `desktop.json`, pour qu’un changement
d’échelle de l’écran ne la rétrécisse pas) y sont alors gardées. La fenêtre de l’interface charge une adresse
`http://` : elle n’a donc pas accès aux commandes de l’app.
