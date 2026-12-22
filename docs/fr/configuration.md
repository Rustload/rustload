# Configuration

Rustload se règle à deux endroits :

- les **variables d’environnement**, lues au démarrage : chemins, ports, utilisateur, premier compte ;
- les **paramètres**, modifiés dans l’interface (*Paramètres*) et gardés dans la base de données. Ils
  s’appliquent tout de suite, sans redémarrage.

## Variables d’environnement

| Variable | Par défaut | Description |
|---|---|---|
| `RUSTLOAD_CONFIG_DIR` | `./config` (`/config` avec Docker) | Base de données (`rustload.db`), journaux, fichiers `.torrent` gardés |
| `RUSTLOAD_DOWNLOAD_DIR` | `./downloads` (`/downloads` avec Docker) | Dossier principal des téléchargements ; les chemins relatifs partent de là |
| `RUSTLOAD_HOST` | `0.0.0.0` | Adresse d’écoute de l’interface et de l’API |
| `RUSTLOAD_PORT` | `8800` | Port de l’interface et de l’API |
| `RUSTLOAD_CNL_HOST` | `127.0.0.1` (`0.0.0.0` avec Docker) | Adresse d’écoute de Click'n'Load |
| `RUSTLOAD_CNL_PORT` | `9666` | Port de Click'n'Load (seulement s’il est activé dans les paramètres) |
| `RUSTLOAD_AUTH` | `true` | `false` retire l’écran de connexion, uniquement derrière un reverse proxy qui identifie déjà les visiteurs, voir [Sans l’écran de connexion](#sans-lécran-de-connexion) |
| `RUSTLOAD_ALLOWED_HOSTS` | – | Avec `RUSTLOAD_AUTH=false` : noms de domaine par lesquels Rustload peut être ouvert, séparés par des virgules (`rustload.example.com`, `*.example.com`) |
| `RUSTLOAD_TRUSTED_PROXIES` | – | Adresses ou réseaux de vos reverse proxys, séparés par des virgules (`172.18.0.2`, `172.18.0.0/16`), voir [Reverse proxy](#reverse-proxy) |
| `RUSTLOAD_ADMIN_USER` / `RUSTLOAD_ADMIN_PASSWORD` | – | Crée l’administrateur au premier démarrage, à la place de l’écran d’accueil |
| `RUSTLOAD_SECURE_COOKIES` | `false` | Marque le cookie de session `Secure` (à activer en HTTPS) |
| `RUSTLOAD_PLUGIN_CATALOG` | le dépôt de Rustload | Adresse de l’`index.json` d’un autre [catalogue de plugins](plugins.md#le-catalogue) |
| `RUSTLOAD_LOG` | `info` | Filtre du journal, par exemple `debug` ou `info,rustload::engine=debug` (`RUST_LOG` fonctionne aussi) |
| `PUID` / `PGID` | – | Utilisateur et groupe propriétaires des fichiers créés (si Rustload démarre en root, comme avec Docker) |
| `UMASK` | – | Masque de permissions des fichiers créés : `022` → 644/755, `002` → 664/775. Sans valeur, celui du processus est gardé (`022` dans l’image Docker) |
| `TZ` | `UTC` | Fuseau horaire des horaires de téléchargement |

### Premier démarrage

La première personne qui ouvre l’interface crée l’administrateur. Quand elle ne vient pas clairement du
réseau local (adresse publique, nom de domaine, reverse proxy qui relaie quelqu’un depuis
internet…), la page demande aussi un **code d’installation**, pour que personne d’autre ne prenne la
main sur un serveur qui vient d’être mis en ligne. Rustload l’écrit dans son journal à chaque démarrage
tant que le compte n’existe pas :

```
WARN no account yet: open the interface to create the administrator. Setup code, asked from outside the local network: ABCD-2345
```

Avec Docker, lisez-le avec `docker logs rustload`. `RUSTLOAD_ADMIN_USER` et `RUSTLOAD_ADMIN_PASSWORD`
créent le compte sans cette étape.

Certains réseaux cachent l’origine des visiteurs (Docker sans root, proxy sur la même machine) : tout le
monde paraît alors local et aucun code n’est demandé. Créez le compte avant d’ouvrir le port sur internet.

### Fichiers et permissions

L’image Docker ne démarre en root que pour appliquer `PUID` et `PGID` : elle prend possession de
`/config` et du dossier `/downloads` lui-même, puis abandonne ses privilèges. Chaque fichier et chaque
dossier est ensuite créé au nom de `PUID:PGID` avec les permissions de `UMASK`, fichiers extraits
compris, quelles que soient les permissions notées dans l’archive. Vous pouvez aussi lancer le
conteneur directement avec un utilisateur (`user: "1000:1000"`) ; `PUID` et `PGID` sont alors ignorés.

Les fichiers qui contiennent des secrets font exception : sous Linux et macOS, seul l’utilisateur qui
lance Rustload peut lire la base de données, les journaux et les copies du fichier de cookies, quel que
soit `UMASK`. Un dossier de configuration créé par Rustload est privé lui aussi ; un dossier qui
existe déjà, comme un volume monté, garde ses permissions.

Les téléchargements en cours sont écrits à côté de leur destination sous le nom
`<nom>.<id>.rlpart`, puis renommés une fois complets : un serveur multimédia ne voit donc jamais un
fichier inachevé sous son vrai nom. Les sites vidéo utilisent plutôt un dossier caché
`.rustload-media-<id>/`.

## Dossiers et rangement

Une nouvelle installation n’a qu’un dossier, *Downloads* : le dossier principal, utilisé par défaut.
Vous ajoutez les vôtres dans *Paramètres › Dossiers*. Chacun a :

- un **chemin**, relatif au dossier principal (`musique` → `/downloads/musique`, créé au besoin) ou
  absolu. Un chemin absolu est un volume que vous montez : avec Docker, ajoutez-le d’abord aux
  `volumes` de `docker-compose.yml` (`/srv/series:/series`), puis utilisez `/series`. Dans l’app de
  bureau ou avec le programme seul, c’est n’importe quel dossier existant (`D:\Films` sous Windows, où
  un chemin sans lettre de lecteur est relatif au dossier principal) ;
- **ce que vous voulez y ranger** :
  - *Séries* ou *Films*, reconnus à leur nom et rangés dans des sous-dossiers (voir plus bas) ;
  - *Vidéos*, *Musique*, *Livres* ou *Logiciels*, reconnus aux extensions de leurs fichiers ;
  - *Ce qui contient certains mots* : un seul de vos mots suffit, dans le nom du téléchargement, ses
    fichiers ou ses liens (`formation`, ou `jeu.fr` pour tout ce qui vient de ce site) ;
  - rien d’automatique : le dossier ne sert que si vous le choisissez.

*Avancé* contient ce que ces choix remplissent, pour l’écrire à la main : la **règle**, une expression
régulière sans distinction de casse (`S\d{2}E\d{2}`), les **extensions** (`msi`, `mkv`…) et les
**sous-dossiers**. Un téléchargement fait d’archives a l’extension des archives (`rar`), pas celle de leur
contenu : utilisez plutôt des mots, ou choisissez le dossier.

À l’ajout de liens, vous choisissez un dossier ou *Dossier automatique*, qui prend :

1. le premier dossier, dans l’ordre de la liste, dont la règle correspond ;
2. sinon, le premier dossier prévu pour les séries, ou pour les films, quand le nom est celui d’une
   série ou d’un film ;
3. sinon, le dossier dont les extensions correspondent au plus grand nombre de fichiers ;
4. sinon, le dossier par défaut.

Le champ d’essai, sous la liste, dit où irait un nom.

### Séries et films

Rustload lit les noms de release (`Severance.S02E03.1080p.WEB.mkv`, `Kaamelott Saison 4`,
`Friends 4x12`, `[Group] Frieren - 07 [1080p]`, `Heat.1995.1080p.BluRay.mkv`), d’abord celui du
téléchargement, puis ceux de ses fichiers, et crée les dossiers attendus par Jellyfin, Plex et Kodi :

| Type | Sous-dossiers | Exemple |
|---|---|---|
| Séries | `{title}/Season {season}` | `/series/Severance/Season 02/` |
| Films | `{title} ({year})` | `/films/Heat (1995)/` |

Ils se changent sous *Avancé*, avec `{title}` (titre), `{year}` (année), `{season}` (saison) et
`{name}` (nom du téléchargement). Une partie dont la valeur est inconnue est laissée de côté : un pack
de plusieurs saisons va dans le dossier de la série. **Les dossiers déjà présents sont réutilisés**,
même écrits autrement : si `The Bear (2022)/Saison 3` existe, `the.bear.s03e05.mkv` le rejoint au lieu
de créer `The Bear/Season 03`. Les fichiers eux-mêmes gardent leur nom, sauf si vous le changez.

Dans un dossier rangé ainsi, Rustload ne crée pas le dossier habituel par téléchargement, sauf pour ce
qu’il ne reconnaît pas.

### Renommer, déplacer, supprimer

Dans le détail d’un téléchargement, cliquez sur son nom pour le changer, et sur *Renommer* dans le menu d’un
fichier. Les deux marchent à tout moment : pendant le téléchargement, le fichier et le dossier prennent leur
nouveau nom à la fin. L’extension reste, et les parties d’une archive gardent leur nom jusqu’à leur
extraction. *Déplacer* envoie un téléchargement terminé vers un autre de vos dossiers, où il est rangé comme
un nouveau.

*Fichiers*, dans la colonne de gauche, montre ce que contiennent vos dossiers, fichiers extraits compris. Vous
pouvez y renommer, déplacer, supprimer et créer des dossiers. La suppression est définitive : il n’y a pas de
corbeille.

- Rien n’est jamais remplacé : un nom déjà pris est refusé.
- Ce dont un téléchargement inachevé a encore besoin, et ce que Sonarr ou Radarr doit importer, ne peut être
  ni renommé ni déplacé. Les dossiers de *Paramètres › Dossiers* eux-mêmes non plus.
- Vers un autre disque, les fichiers sont copiés, puis supprimés une fois la copie complète. Si Rustload
  s’arrête au milieu, l’original est toujours là et la copie partielle est retirée au démarrage suivant.
- Rien n’est visible ni modifiable hors de vos dossiers, et la clé d’API n’y a pas accès.

Un dossier ne peut pas désigner le dossier de configuration ni ce qu’il contient, y compris par `..` ou
par un lien symbolique : un téléchargement pourrait y remplacer les fichiers et les outils de Rustload.
Un tel dossier est refusé, et les fichiers envoyés dans un dossier enregistré par une ancienne version
échouent avec une erreur claire.

Rustload ne crée jamais un dossier absolu : s’il n’existe pas (volume non monté, partage réseau
déconnecté), les fichiers qui y sont envoyés échouent avec une erreur claire au lieu de remplir le
conteneur ou le disque local. *Paramètres › Dossiers* et le diagnostic le signalent. Montez le
dossier, puis réessayez.

```yaml
    volumes:
      - ./config:/config
      - /srv/downloads:/downloads
      - /srv/series:/series     # dossier « Séries », chemin /series, pour les séries
      - /srv/jeux:/jeux         # dossier « Jeux », chemin /jeux, extension msi
```

**Créer un dossier pour chaque téléchargement** place les fichiers dans
`<dossier>/<nom du téléchargement>/`. Pour un torrent, sa propre arborescence est gardée en dessous.

## Téléchargements

| Réglage | Par défaut | Remarques |
|---|---|---|
| Téléchargements simultanés | 3 | Fichiers transférés en même temps |
| Connexions par téléchargement | 8 | Un maximum : Rustload en utilise moins si un serveur en refuse, et s’en souvient une heure pour cet hébergeur |
| Taille minimale d’un morceau | 4 Mio | Un morceau n’est plus redécoupé en dessous de deux fois cette taille |
| Vitesse maximale | désactivée | Globale, partagée par toutes les connexions ; voir aussi les règles de vitesse |
| Nouvelles tentatives / délai | 5 / 30 s | Erreurs passagères seulement ; le délai double à chaque essai (1 h au plus) |
| Délai de connexion | 30 s | Connexion et lecture |
| Si le fichier existe déjà | garder les deux | Garder les deux (`fichier (1).ext`), écraser ou ignorer |
| Démarrer les téléchargements dès leur ajout | activé | Désactivé, les nouveaux téléchargements sont ajoutés en pause |

### Règles de vitesse

Les *règles de vitesse* abaissent la limite à certaines heures : « doucement la journée, à fond la
nuit ». Chaque règle a une heure de début et de fin, des jours et une limite (Mio/s), 10 règles au plus.
Elles suivent les mêmes principes que les horaires (fuseau du système, `TZ` avec Docker ; une fin
avant le début passe minuit, deux heures égales couvrent la journée) et s’appliquent même si les
horaires sont désactivés. Quand plusieurs limites se cumulent, la plus basse l’emporte. Un changement
s’applique tout de suite, et la limite change d’elle-même à l’heure dite.

### Espace disque

Les téléchargements se mettent en pause d’eux-mêmes quand le disque se remplit : sous la valeur de
*Garder au moins* (1024 Mio par défaut, `0` désactive la protection), les transferts en cours
retournent dans la file, reprendront où ils en étaient, et rien ne démarre. Une notification
(`disk_low`) est envoyée une fois, et tout reprend quand l’espace libre repasse au-dessus du minimum
plus 10 %. L’espace surveillé est celui du dossier principal (`RUSTLOAD_DOWNLOAD_DIR`), vérifié toutes
les quelques secondes ; un téléchargement vers un autre disque s’arrête aussi quand ce disque passe sous le
même minimum.

### Horaires

Avec *Télécharger uniquement pendant une plage horaire*, les téléchargements tournent entre les heures
de début et de fin, les jours choisis, dans le fuseau horaire du système (`TZ` avec Docker). Une plage
qui finit avant de commencer passe minuit (23:00 → 07:00 appartient au jour où elle commence). En
dehors, les téléchargements en cours sont mis en pause et reprennent seuls, là où ils en étaient.

## Vérification des fichiers

Quand tous les fichiers d’un téléchargement sont là, et avant l’extraction, Rustload les compare aux
sommes de contrôle qu’il connaît (*Paramètres › Téléchargements › Avancé › Vérifier les fichiers
avec leurs sommes de contrôle*, activé par défaut) :

- les fichiers de sommes du téléchargement : `.sfv` (CRC32), `.md5`, `.sha1`, `.sha256` et `.sha512`,
  au format `empreinte  nom` ou `empreinte *nom` de `md5sum` et `sha256sum`, au format BSD
  (`SHA256 (nom) = empreinte`), ou avec une seule empreinte pour le fichier du même nom
  (`film.mkv.md5`) ;
- les empreintes publiées par l’hébergeur ou le compte qui a fourni le fichier (SHA-256 de Pixeldrain
  et de GitHub, SHA-1 d’Internet Archive, MD5 de Rapidgator et de High-Way, SHA-1 ou CRC32 de put.io, MD5
  de vos propres fichiers chez Keep2Share, FileBoom et Tezfiles).

Quand il y en a plusieurs, l’algorithme le plus solide est utilisé. Un fichier qui ne correspond pas est
supprimé et téléchargé une seconde fois ; s’il ne correspond toujours pas, il échoue avec
`checksum mismatch (<algo>)` et le téléchargement est marqué en échec (réessayez-le depuis la liste).
Chaque erreur envoie aussi la notification `checksum_failed`. Un fichier illisible (supprimé ou déplacé
entre-temps, permissions) échoue avec `cannot read the file to verify its checksum: ...` au lieu de
passer sans contrôle ; le réessayer le télécharge à nouveau. L’extraction ne commence qu’une fois tous
les fichiers téléchargés et vérifiés, même si un redémarrage a interrompu la vérification.

## Extraction

Quand tous les fichiers sont téléchargés et vérifiés, et que *Extraire les archives automatiquement* est
activé, les archives sont extraites à côté d’elles : RAR (volumes `part1.rar` et `.r00` compris), 7z
(`.7z.001`), ZIP (`.z01` et `.zip.001` compris), tarballs et fichiers découpés (`.001`). L’extraction
se fait d’abord dans un dossier caché, dont le contenu n’est mis en place qu’une fois complet ; les
liens symboliques contenus dans les archives sont ignorés.

Une archive peut contenir bien plus de données que sa taille. L’extraction est refusée quand le contenu
annoncé ne tient pas dans l’espace libre, et arrêtée dès qu’il reste moins que *Garder au moins* (voir
[Espace disque](#espace-disque)) ; ce qui a été extrait est alors supprimé et les archives sont gardées.
Libérez de la place, puis relancez l’extraction depuis le téléchargement.

Les mots de passe sont essayés dans cet ordre : aucun, celui du téléchargement, puis la liste générale
(*Paramètres › Téléchargements*). Celui qui fonctionne passe en tête de la liste. L’extraction demande
7-Zip pour tout sauf les ZIP simples ; l’image Docker l’inclut. Rustload le cherche dans
`<config>/bin/`, puis dans le `PATH` (`7zz`, `7z` ou `7za`) et, sous Windows, dans
`C:\Program Files\7-Zip`. Sous Windows, **Installer** dans *Paramètres › Téléchargements* met le 7-Zip
officiel en ligne de commande (2 Mo, RAR compris, vérifié par somme de contrôle) dans `<config>/bin/`,
sans redémarrage ; ailleurs, installez `7zz` ou p7zip avec le gestionnaire de paquets du système.

## Comptes

*Paramètres › Comptes › Ajouter un compte* : choisissez un fournisseur, puis collez une clé d’API ou,
pour AllDebrid, Real-Debrid et TorBox, choisissez **Avec un code** et autorisez Rustload sur le site du
fournisseur.

| Fournisseur | Page de la clé d’API | Avec un code |
|---|---|---|
| AllDebrid | <https://alldebrid.com/apikeys/> | oui |
| Real-Debrid | <https://real-debrid.com/apitoken> | oui |
| Premiumize.me | <https://www.premiumize.me/account> | – |
| Debrid-Link | <https://debrid-link.com/webapp/apikey> | – |
| TorBox | <https://torbox.app/settings> | oui |
| Deepbrid | <https://www.deepbrid.com/devices> | – |
| put.io | Jeton OAuth d’une application que vous créez sur <https://app.put.io/oauth> | – |
| Mega-Debrid | identifiant et mot de passe de <https://www.mega-debrid.eu> | – |
| High-Way | identifiant et mot de passe de <https://high-way.me> | – |

AllDebrid, Real-Debrid, Premiumize.me, Debrid-Link, TorBox et put.io acceptent aussi les magnets et les
torrents ; Deepbrid, Mega-Debrid et High-Way ne débloquent que des liens. put.io, un stockage en ligne, fait
l’inverse : il récupère magnets et torrents, mais ne débloque pas les liens d’hébergeurs. Supprimer un tel
téléchargement retire le transfert de put.io, mais ses fichiers restent dans votre stockage. Mega-Debrid
n’accepte qu’une session à la fois : si le compte sert ailleurs par son API, Rustload se reconnecte.

### Comptes premium d’hébergeurs

Les comptes premium de certains hébergeurs s’ajoutent à côté des débrideurs. Ils passent par l’API
officielle de l’hébergeur et ne servent que pour ses propres liens (tous ses domaines).

| Hébergeur | Connexion avec | Domaines |
|---|---|---|
| 1fichier | Clé d’API, depuis <https://1fichier.com/console/params.pl> (comptes premium seulement) | 1fichier.com, alterupload.com, cjoint.net, desfichiers.com, dfichiers.com, megadl.fr, mesfichiers.org, piecejointe.net, pjointe.com, tenvoi.com, dl4free.com |
| Rapidgator | E-mail et mot de passe | rapidgator.net, rapidgator.asia, rg.to |
| Keep2Share | E-mail et mot de passe | k2s.cc, keep2share.cc, k2share.cc, keep2s.cc |
| FileBoom | E-mail et mot de passe | fboom.me, fileboom.me |
| Tezfiles | E-mail et mot de passe | tezfiles.com, publish2.me |

L’état premium, la date d’expiration et le trafic restant sont affichés quand l’hébergeur les donne. Un
compte protégé par une double authentification ne peut pas être utilisé (Rapidgator). Quand un site
demande un captcha à la connexion (Keep2Share, FileBoom, Tezfiles), connectez-vous une fois sur son site
depuis le même réseau, puis vérifiez à nouveau le compte. 1fichier bannit les adresses IP qui envoient
trop de requêtes en échec : Rustload espace ses appels et ne vérifie jamais les liens 1fichier avant de
les télécharger.

Nitroflare et DDownload ne sont pas pris en charge : leur API officielle n’est pas publique ou ne propose
pas de téléchargement premium.

### Liens de partage sans compte

Les liens publics de ces services fonctionnent sans aucun compte, dossiers compris :

| Service | Liens |
|---|---|
| MEGA, Google Drive, Dropbox, MediaFire, Pixeldrain, Gofile | fichiers et dossiers partagés |
| SwissTransfer | `swisstransfer.infomaniak.com/dl/...`, aussi sur `swisstransfer.com` |
| kDrive | `kdrive.infomaniak.com/app/share/...` |
| pCloud | liens publics de `u.pcloud.link`, `e.pcloud.link` et `my.pcloud.com` |
| Nextcloud, ownCloud | liens `/s/<jeton>` de n’importe quel domaine, serveur de votre réseau local compris. Si le jeton est personnalisé, utilisez la forme avec `/index.php/s/`. ownCloud Infinite Scale et OpenCloud ne sont pas pris en charge |
| Internet Archive | éléments (`archive.org/details/...`) et leurs fichiers (`archive.org/download/...`) |
| GitHub | versions publiées (`/releases`, `/releases/latest`, `/releases/tag/...`) et leurs fichiers |

Les partages protégés par un mot de passe ne sont pas pris en charge. Pour un élément d’Internet Archive,
Rustload liste les fichiers envoyés par son auteur et les versions PDF et EPUB des livres numérisés, sans ce
que l’Archive en a tiré (miniatures, qualités inférieures, métadonnées) : ajoutez le lien d’un tel fichier
pour l’obtenir. Sans compte, GitHub répond à 60 requêtes par heure, une par version : au-delà, les fichiers
sont quand même téléchargés, sans leur somme de contrôle.

### Ordre et solutions de repli

Pour chaque lien, Rustload choisit la meilleure façon de le télécharger avec vos comptes :

1. Les **sites vidéo** (YouTube…) passent par yt-dlp, voir plus bas.
2. **Votre compte premium de l’hébergeur lui-même** : un lien 1fichier passe par votre compte 1fichier
   tant qu’il est premium, plutôt que par un débrideur.
3. **Les débrideurs qui acceptent l’hébergeur**, de haut en bas de la liste des comptes (glissez pour
   changer l’ordre). La liste des hébergeurs acceptés vient de leur API et est actualisée toutes les
   6 heures ; un hébergeur compte même si le débrideur l’annonce en panne à ce moment-là : c’est le
   déblocage qui tranche.
4. Le compte de l’hébergeur sans premium (gratuit ou expiré).
5. **Les services pris en charge directement** (voir [Liens de partage sans
   compte](#liens-de-partage-sans-compte)), aussi quand tous les comptes ci-dessus ont échoué pour ce lien.
6. Le lien lui-même, téléchargé directement.

Un compte qui échoue à cause d’un quota ou d’un problème passager est mis de côté un moment et le suivant
est essayé ; un fichier hors ligne s’arrête là. À l’ajout, Rustload affiche quel compte téléchargera
chaque lien.

Les magnets et les fichiers `.torrent` vont au premier compte qui les accepte ; la progression chez le
débrideur s’affiche jusqu’à ce que les fichiers soient prêts, puis ils sont téléchargés comme les autres.

> Certains fournisseurs (notamment AllDebrid et Real-Debrid) refusent les requêtes qui viennent d’un VPN
> ou d’un centre de données. Faites tourner Rustload sur une connexion résidentielle, ou adaptez son
> routage.

## Sites vidéo (yt-dlp)

Les liens des sites vidéo et audio connus sont téléchargés avec
[yt-dlp](https://github.com/yt-dlp/yt-dlp), avant les débrideurs et les hébergeurs : YouTube (vidéos,
Shorts, YouTube Music, playlists, chaînes), Vimeo, Dailymotion, Twitch (vidéos et clips), SoundCloud,
Bandcamp, X/Twitter, TikTok, Instagram, Facebook, Reddit, Bilibili, ARTE, france.tv, Mixcloud, Rumble,
Odysee, Streamable, Kick, Bluesky, Threads, TED, Niconico, VK et OK.ru. Avec **Essayer yt-dlp sur les
autres pages web** (`generic_pages`), un lien vers une page que rien d’autre ne sait télécharger est
aussi essayé avec yt-dlp avant d’échouer.

- **Un lien, un fichier.** Le téléchargement prend le nom de la vidéo, et le fichier s’appelle
  `<titre> [<id>].<ext>` (nettoyé pour Windows et les partages SMB ; `<titre>.<ext>` pour les flux et les
  liens qui n’ont de nom que par leur adresse). Le dossier automatique se fie à l’extension attendue
  (`mp4`, `mkv`, `m4a`…) et au titre de la vidéo.
- **Les playlists, chaînes et albums** deviennent un seul téléchargement au nom de la playlist, avec un
  fichier par vidéo (500 au plus, dans l’ordre). Leurs entrées ne sont pas examinées une à une : les
  tailles apparaissent au démarrage de chaque vidéo.
- **Les directs** sont refusés avec une erreur claire : téléchargez l’enregistrement une fois le direct
  terminé.
- La vérification du lien donne le titre, la durée, une miniature et une taille estimée, et signale les
  vidéos privées, supprimées ou bloquées dans votre pays avant qu’elles démarrent.
- La progression, la vitesse, la pause et les nouveaux essais fonctionnent comme pour les autres
  fichiers. Les flux partiels sont gardés dans un dossier caché `.rustload-media-<id>/` à côté de la
  destination, et la reprise les continue. Les erreurs définitives (vidéo privée ou supprimée, blocage
  géographique, connexion ou âge requis, lien non pris en charge) arrêtent le fichier tout de suite ; les
  erreurs de réseau, de serveur et de limitation sont réessayées.
- **La limite de vitesse** en vigueur (globale, ou d’une règle active) s’applique approximativement :
  chaque téléchargement yt-dlp reçoit au démarrage cette limite divisée par le nombre de téléchargements
  en cours (`--limit-rate`, fixe ensuite), et son trafic n’est pas compté dans la limite des autres.
- **Sans yt-dlp**, les liens de sites vidéo qu’un débrideur ou un hébergeur accepte passent par eux,
  comme n’importe quel lien (le journal le dit) ; les autres échouent avec `yt-dlp is not installed`.
- **4 vérifications** au plus utilisent yt-dlp en même temps ; les autres attendent leur tour.

### Options

Chaque téléchargement a ses options (valeurs par défaut dans *Paramètres › Sites vidéo*) :

| Option | Par défaut | Remarques |
|---|---|---|
| Qualité | la meilleure | De `2160` à `360`, limite la définition (le plus petit côté, pour que les vidéos verticales correspondent à leur étiquette ; la plus proche au-dessus sert si rien n’est plus petit), ou `audio` |
| Format audio | le meilleur | Pour l’audio seul : garder le flux d’origine, ou convertir en `m4a`, `mp3`, `opus` ou `flac` |
| Conteneur | automatique | `mp4` préfère les flux H.264/AAC ; `mkv` accepte tout |
| Sous-titres | aucun | Langues comme `en,fr`, `en.*` ou `all` (ceux de l’auteur, pas les sous-titres automatiques) |
| Métadonnées / pochette | oui / oui | Titre, artiste, chapitres et miniature inscrits dans le fichier |
| SponsorBlock | non | YouTube : `mark` ajoute des chapitres pour les passages sponsorisés, `remove` les coupe |

### yt-dlp, ffmpeg et JavaScript

Rustload cherche yt-dlp dans cet ordre : le chemin indiqué dans *Paramètres › Sites vidéo*, sa propre
copie dans `<config>/bin/`, puis le `PATH`. **Installer** (*Paramètres › Sites vidéo*) télécharge depuis
GitHub la version officielle pour votre système, vérifie sa somme SHA-256 et la met dans
`<config>/bin/` ; avec **Garder yt-dlp à jour automatiquement** (par défaut), Rustload cherche une
nouvelle version quelques minutes après son démarrage, puis chaque jour. Il met à jour sa copie, et
quand le yt-dlp utilisé vient du système ou de l’image Docker et n’est plus le dernier, il installe une
copie qui prend le relais (environ 35 Mo). Les sites changent souvent : quand l’un d’eux ne marche plus,
commencez par mettre yt-dlp à jour. Un yt-dlp installé ailleurs n’est jamais modifié, et rien n’est
installé tout seul quand yt-dlp manque ou que son chemin est indiqué dans les paramètres.

**ffmpeg** assemble les flux vidéo et audio séparés (la plupart des qualités de YouTube), convertit
l’audio et intègre les sous-titres, les métadonnées et les pochettes. Sans lui, Rustload fait au mieux et
le note dans le journal : seuls les formats en un seul fichier sont téléchargés (souvent 360p sur
YouTube, et certaines vidéos n’en ont pas : choisissez l’audio seul), l’audio garde son format d’origine,
les sous-titres sont enregistrés à part, et l’intégration et SponsorBlock sont ignorés. ffmpeg est cherché
comme yt-dlp. Sous Windows, **Installer** télécharge la version recommandée par yt-dlp (environ
200 Mo), la vérifie et met `ffmpeg.exe` et `ffprobe.exe` dans `<config>/bin/` ; ailleurs, installez-le
avec le gestionnaire de paquets du système (apt, dnf, Homebrew…).

YouTube demande aussi un **moteur JavaScript** pour donner tous ses formats : yt-dlp utilise Deno,
Node.js (22 ou plus récent) ou QuickJS s’il en trouve un.

Sous Linux et macOS, yt-dlp utilise `<config>/tmp` comme dossier temporaire (`TMPDIR`) : les versions
officielles s’y décompressent à chaque lancement, ce qui échoue quand `/tmp` est en lecture seule ou
monté `noexec`. Rustload vide `<config>/tmp` au démarrage : n’y gardez rien.

L’image Docker inclut yt-dlp, ffmpeg et QuickJS. La copie installée depuis l’interface dans `/config/bin`
passe avant celle de l’image et reste à jour.

### Sites qui demandent une connexion

Certaines vidéos demandent un compte (limite d’âge, réservées aux membres, contenu Instagram privé…), et
YouTube demande parfois de « confirmer que vous n’êtes pas un robot ». Exportez les cookies d’un
navigateur connecté au format Netscape `cookies.txt` (avec une extension comme *Get cookies.txt
LOCALLY*), placez le fichier dans le dossier de configuration et indiquez-le dans **Fichier de cookies**
(`cookies_file`, chemin relatif au dossier de configuration ou absolu). Chaque lancement de yt-dlp
travaille sur une copie privée : le fichier n’est jamais modifié. Traitez-le comme un mot de passe.

### Flux HLS et listes M3U

Les liens qui finissent par `.m3u8` ou `.m3u`, et ceux servis comme une playlist M3U
(`application/vnd.apple.mpegurl`, `audio/x-mpegurl`…), sont lus pour savoir ce qu’ils sont, avant les
débrideurs et les hébergeurs :

- **Un flux HLS** (une playlist avec des balises `#EXT-X-` : la playlist principale d’une vidéo, ou l’une
  de ses versions) est une vidéo téléchargée par yt-dlp, quel que soit le site. La qualité choisit parmi
  les versions de la playlist principale, et les segments deviennent un seul fichier, nommé d’après
  l’adresse puisqu’un flux n’a pas de titre : `…/big-buck-bunny/hls/master.m3u8` donne
  `big-buck-bunny.mp4` (les noms génériques comme `master`, `index`, `hls` ou `720p` sont ignorés). Les
  sites vidéo doivent être activés. Les directs sont refusés. Les flux chiffrés en AES-128 fonctionnent,
  ceux protégés par DRM non. Sans ffmpeg, les versions dont la vidéo et l’audio sont séparés ne peuvent
  pas être assemblées : choisissez une autre qualité ou installez ffmpeg.
- **Toute autre playlist est une liste de liens** : ses entrées (1000 au plus) sont ajoutées dans un seul
  téléchargement au nom de la liste, et chacune suit ensuite son propre chemin (débrideur, hébergeur, site
  vidéo, lien direct). Leur titre `#EXTINF` est affiché. Les liens relatifs partent de l’adresse de la
  playlist ; les chemins locaux et les autres protocoles sont ignorés.
- Les liens reconnus seulement à leur `Content-Type` (sans extension) sont lus à l’ajout et à la
  vérification. Un flux passé au travers est encore reconnu au démarrage du téléchargement ; une liste
  trouvée à ce moment-là est téléchargée comme le fichier qu’elle est.

Les serveurs de streaming ne répondent souvent qu’au lecteur de leur propre site : un lien copié depuis
les outils de développement du navigateur peut donner `403 Forbidden` sans le `Referer` ou les cookies du
site. Un lien `.m3u8` que Rustload ne peut pas lire est quand même confié à yt-dlp : ajoutez
`--referer https://le-site.example/` (ou `--add-header "Origin:https://le-site.example"`) aux **Options
yt-dlp supplémentaires**, indiquez un **Fichier de cookies** au besoin, ou ajoutez plutôt la page de la
vidéo quand yt-dlp connaît le site.

### Réglages avancés

**Options yt-dlp supplémentaires** (`extra_args`) sont ajoutées à chaque commande, par exemple
`--proxy socks5://127.0.0.1:1080` ou `--sub-format srt`. Elles sont découpées comme dans un terminal (les
guillemets regroupent les mots), mais aucun terminal n’intervient. Sont refusées, en entier, avec une
valeur accolée (`--paths=/x`) ou abrégées (yt-dlp accepte tout début de nom sans ambiguïté, comme `--pat`
pour `--paths` : tous ces débuts sont refusés) :

- les options gérées par Rustload : `--output`, `--paths`, `--print`, `--print-to-file`,
  `--progress-template`, `--newline`, `--no-progress`, `--progress`, `--quiet`, `--simulate`,
  `--skip-download`, `--no-download`, `--dump-json`, `--dump-single-json`, `--batch-file`,
  `--config-locations` (et `--config-location`), `--load-info-json` (et `--load-info`), `--update`,
  `--update-to`, `--yes-playlist`, `--keep-video`, `--split-chapters`, `--list-formats`, `--list-subs`,
  `--list-thumbnails`, `--version`, `--help`, `--ffmpeg-location` (utilisez *Programme ffmpeg*), `--`
  seul, et les options courtes `-o`, `-P`, `-O`, `-q`, `-s`, `-j`, `-J`, `-a`, `-U`, `-k`, `-F`, `-h`
  (aussi avec une valeur accolée, `-ofile`, ou combinées, `-qs`) ;
- celles qui lancent des commandes ou chargent du code (pour lancer des commandes, utilisez les scripts de
  *Paramètres › Connexions*) : toutes celles qui commencent par `--exec`, `--netrc-cmd`,
  `--use-postprocessor` et `--plugin-dirs`.

`--netrc` est accepté. Des options enregistrées par une ancienne version et refusées aujourd’hui sont
ignorées (toutes, avec un avertissement dans le journal au démarrage) jusqu’à ce que vous les changiez.

## Ajouter des téléchargements

Collez des liens n’importe où dans la fenêtre, ou dans le champ du haut ; déposez des liens ou des
fichiers `.torrent` sur la page. Les liens sont vérifiés aussitôt : nom, taille, disponibilité, et quel
compte, hébergeur ou yt-dlp les téléchargera. Les liens morts, ceux déjà dans la liste et ceux déjà
téléchargés sont laissés de côté : une ligne dit combien et permet de les ajouter quand même. Un seul
bouton lance ensuite le tout.

Les archives en plusieurs parties, les dossiers et les playlists deviennent chacun un téléchargement, et
les fichiers aux noms proches sont regroupés (*Tout regrouper en un seul téléchargement* n’en fait qu’un). Un lien vers une
page web est remplacé par les téléchargements trouvés sur la page ; les listes M3U sont remplacées par
leurs liens et les flux HLS (`.m3u8`) téléchargés comme des vidéos (voir [Flux HLS et listes
M3U](#flux-hls-et-listes-m3u)). *Options* contient le dossier, le mot de passe des archives et *Ajouter en
pause*.

Les autres façons d’ajouter :

- **L’extension de navigateur** (Chrome, Edge, Brave, Firefox) : clic droit sur un lien, une sélection ou
  une page, ou choix parmi tous les liens d’une page. Voir [son guide](../../extension/README.fr.md) ;
  elle utilise la clé d’API.
- **Le favori** (serveurs) : glissez *Envoyer à Rustload* de *Paramètres › Connexions* vers la barre de
  favoris. Il ouvre Rustload avec le texte sélectionné, ou la page ouverte, dans le champ
  (`http://<serveur>:8800/?add=<lien>` fonctionne aussi).
- **Le partage du téléphone** (serveurs) : une fois Rustload installé comme une application (*Paramètres ›
  Connexions*, ou *Installer* / *Sur l’écran d’accueil* dans le navigateur), il apparaît dans le menu de
  partage. Les navigateurs ne permettent l’installation qu’en HTTPS (ou sur `localhost`) : placez Rustload
  derrière un reverse proxy avec un certificat.
- Le bot Telegram, le dossier surveillé, Click'n'Load et l’API, décrits plus bas.

Le même champ cherche dans la liste. <kbd>/</kbd>, <kbd>N</kbd> ou <kbd>Ctrl</kbd>+<kbd>K</kbd> y mènent, et
<kbd>?</kbd> affiche les autres raccourcis. Dans un navigateur, *Paramètres › Général* propose aussi des
notifications quand un téléchargement se termine ou échoue pendant que l’onglet est en arrière-plan (HTTPS
seulement, là encore) ; l’app de bureau affiche des notifications du système.

## Dossier surveillé

*Paramètres › Connexions › Dossier surveillé* : les fichiers déposés dans ce dossier (`/watch` par défaut,
à monter comme volume ; *Watch* dans le dossier principal pour l’app de bureau) sont importés
automatiquement, puis déplacés dans `.imported/` (ou `.failed/`).

- Les fichiers `.torrent` sont envoyés au débrideur.
- Les fichiers `.magnet`, `.txt` et `.links` contiennent un lien ou un magnet par ligne. Les lignes qui
  commencent par `;` ou `#` sont des commentaires, et `[Nom]` commence un nouveau téléchargement appelé
  *Nom*.

## Click'n'Load

Les protecteurs de liens et certains sites ont un bouton *Click'n'Load* qui envoie les liens à un
gestionnaire de téléchargement à l’écoute sur `http://127.0.0.1:9666`. Activez-le dans *Paramètres ›
Connexions*.

Le navigateur contacte toujours `127.0.0.1:9666` sur la machine où il tourne. Ce protocole n’a aucune
authentification : par défaut, Rustload n’écoute donc que sur la machine elle-même, n’accepte que les
requêtes dont le `Host` est local, et ajoute les liens reçus **en pause** (modifiable dans les
paramètres). N’importe quelle page web peut envoyer des liens ainsi : ceux d’un téléchargement en pause ne
sont pas contactés avant que vous le repreniez, et leurs noms et tailles restent inconnus d’ici là.

- Même machine, sans Docker (app de bureau comprise) : rien à faire.
- Docker sur la même machine : l’image écoute sur toutes les interfaces *du conteneur* ; ne publiez le port
  que localement, `127.0.0.1:9666:9666`. **Jamais** `9666:9666`.
- Serveur distant : redirigez le port depuis l’ordinateur du navigateur, par exemple
  `ssh -L 9666:localhost:9666 utilisateur@serveur`.

## Bot Telegram

Envoyez des liens, des magnets et des fichiers `.torrent` à un bot Telegram, et consultez ou mettez en
pause la file depuis votre téléphone. C’est Rustload qui interroge Telegram : il n’a pas besoin d’être
joignable depuis internet.

1. Dans Telegram, écrivez à [@BotFather](https://t.me/BotFather), envoyez `/newbot` et suivez les étapes.
   Il vous donne un jeton comme `123456789:AAE...`.
2. Activez *Paramètres › Connexions › Bot Telegram*, collez le jeton et vérifiez-le avec **Tester**.
3. Envoyez un message à votre bot. Il répond que la conversation n’est pas encore autorisée et donne son
   identifiant : ajoutez-le aux conversations autorisées. Les groupes fonctionnent aussi (leur identifiant
   commence par `-`).

Les conversations autorisées peuvent ensuite :

- envoyer un texte avec des liens ou des magnets : ils sont ajoutés comme s’ils étaient collés dans
  l’interface (et démarrent, sauf si *Démarrer les téléchargements dès leur ajout* est désactivé) ;
- envoyer un fichier `.torrent` (10 Mio au plus) ;
- utiliser `/status` (vitesse, fichiers en cours et en attente, reste à télécharger, espace libre),
  `/queue` (les 10 premiers téléchargements), `/pause`, `/resume` et `/help`.

Les messages avec des liens ou des torrents sont traités un par un, dans l’ordre d’envoi (lire une playlist
peut prendre une minute), et les commandes reçoivent leur réponse tout de suite. Les messages d’autres
conversations sont ignorés, à part une réponse toutes les 10 minutes avec leur identifiant. Un jeton ne
peut servir qu’à un programme à la fois : ne reprenez pas celui d’un bot déjà utilisé ailleurs (les
notifications peuvent, elles, passer par le même bot).

## Notifications

*Paramètres › Connexions* envoie un message quand un téléchargement se termine ou échoue, quand une
extraction échoue, quand un fichier ne correspond pas à sa somme de contrôle, quand le disque est presque
plein ou quand toute la file est terminée :

| Service | Champ URL | Champ jeton |
|---|---|---|
| Webhook | N’importe quelle URL ; reçoit un `POST` JSON (`event`, `title`, `message`, `package`, `timestamp`) | – |
| Discord | URL du webhook du salon | – |
| Telegram | – | Jeton du bot, et l’identifiant de la conversation |
| ntfy | URL du sujet, par exemple `https://ntfy.sh/mon-sujet` | Jeton d’accès (facultatif) |
| Gotify | URL du serveur | Jeton d’application |

## Scripts

*Paramètres › Système › Scripts et mesures* peut lancer une commande (`sh -c`, `cmd /C` sous Windows) quand
un téléchargement se termine ou échoue. Les détails sont donnés dans des variables d’environnement :

| Variable | Contenu |
|---|---|
| `RUSTLOAD_EVENT` | `package_finished`, `package_failed` ou `extract_failed` |
| `RUSTLOAD_PACKAGE_ID` | Identifiant du téléchargement |
| `RUSTLOAD_PACKAGE_NAME` | Son nom |
| `RUSTLOAD_PACKAGE_DIR` | Son dossier |
| `RUSTLOAD_PACKAGE_STATUS` | `completed` ou `failed` |
| `RUSTLOAD_PACKAGE_SIZE` | Taille totale en octets |
| `RUSTLOAD_FILES` | Fichiers téléchargés, un chemin par ligne |

Quand une commande échoue, le journal donne son code de sortie et le début de son message d’erreur, jamais
la commande elle-même, qui peut contenir un jeton.

Exemple : `chmod -R g+w "$RUSTLOAD_PACKAGE_DIR"`. Pour actualiser une médiathèque ou
déclencher des automatisations Home Assistant, préférez un [plugin](plugins.md).

## API et outils

L’API REST est décrite dans [API.md](API.md). Les outils s’identifient avec l’en-tête
`X-Api-Key` ; la clé est affichée, et peut être remplacée, dans *Paramètres › Connexions*. Elle permet
d’ajouter et de gérer des téléchargements et de lire la file, les dossiers, l’historique et le journal,
mais pas de changer les paramètres, les dossiers, les comptes ou les notifications, réservés à une personne
connectée.

```sh
curl -H "X-Api-Key: $KEY" -H "Content-Type: application/json" \
     -d '{"links": "https://example.com/file.zip"}' http://localhost:8800/api/packages
```

## Sonarr, Radarr, Lidarr et Prowlarr

Ces applications peuvent envoyer leurs magnets et leurs torrents à Rustload, puis importer les fichiers une
fois téléchargés et extraits. L’accès est désactivé par défaut (`integrations.arr.enabled` dans les
paramètres, *Paramètres › Connexions*). Dans l’application, ajoutez un client de téléchargement
**qBittorrent** avec l’adresse de Rustload, n’importe quel nom d’utilisateur et la clé d’API comme mot de
passe.

Pas à pas, avec les volumes à monter : [sonarr-radarr.md](sonarr-radarr.md).

## Assistants IA

Un assistant qui parle le [Model Context Protocol](https://modelcontextprotocol.io) peut suivre vos
téléchargements et en ajouter quand vous le demandez : « télécharge ces liens dans Films », « qu’est-ce qui
tourne encore ? », « pourquoi celui-ci a échoué ? ». L’accès est désactivé par défaut : activez
*Paramètres › Connexions › Assistants IA*, qui donne l’adresse (`http://<votre serveur>:8800/mcp`) et
l’en-tête à envoyer, `Authorization: Bearer <clé d'API>`.

Dans Claude Code :

```sh
claude mcp add --transport http rustload http://localhost:8800/mcp --header "Authorization: Bearer $KEY"
```

Dans les applications configurées par un fichier JSON, en général :

```json
{
  "mcpServers": {
    "rustload": {
      "type": "http",
      "url": "http://localhost:8800/mcp",
      "headers": { "Authorization": "Bearer <clé d'API>" }
    }
  }
}
```

L’application doit pouvoir joindre Rustload elle-même. Celles qui tournent sur les serveurs de leur éditeur ne
voient pas une adresse de votre réseau local, et demandent en général OAuth, que Rustload n’a pas.

| L’assistant peut | Il ne peut pas |
|---|---|
| Lire la file, l’historique, la vitesse et l’espace libre | Supprimer un téléchargement ou un fichier |
| Ajouter des liens et des magnets, en choisissant le dossier, le nom et le mot de passe des archives | Voir les liens, les mots de passe, les paramètres ou les comptes |
| Mettre en pause, reprendre, réessayer | Changer les dossiers et leurs règles |
| Renommer un téléchargement ou un fichier, déplacer un téléchargement terminé vers un autre de vos dossiers | Atteindre quoi que ce soit en dehors de vos dossiers |

Les noms des téléchargements et des fichiers viennent de sites web, et un assistant les lit. Laissez-le vous
demander avant d’agir, comme la plupart le font par défaut. Une nouvelle clé d’API ferme l’accès aussitôt.

## Surveillance

**Diagnostic** : *Paramètres › Système* passe une série de vérifications en revue (dossiers accessibles en
écriture, espace disque, 7-Zip, yt-dlp et ffmpeg, propriétaire des fichiers sur les serveurs Linux, fuseau
horaire, comptes, connexion, accès à internet, horloge) et explique comment corriger ce qui ne va pas.
Joignez son résultat quand vous signalez un problème.

**État de santé** : `GET /api/health` répond `200 {"status":"ok"}` sans authentification tant que la base de
données répond (`503` sinon). L’image Docker s’en sert comme `HEALTHCHECK`, et un outil de supervision peut
l’interroger aussi.

**Prometheus** : activez *Paramètres › Système › Scripts et mesures* pour servir `/metrics` (vitesse,
file, espace disque, fichiers terminés et en échec, trafic et expiration des comptes, désignés par leur
fournisseur et leur numéro, jamais par leur nom, qui contient souvent une adresse e-mail). Prometheus
s’identifie avec la clé d’API, comme jeton « bearer » :

```yaml
scrape_configs:
  - job_name: rustload
    metrics_path: /metrics
    authorization:
      credentials: "<clé d'API de Paramètres › Connexions>"   # envoyée comme « Bearer <clé> »
    static_configs:
      - targets: ["rustload:8800"]
```

La liste des métriques est dans [API.md](API.md#surveillance--get-metrics).

## Reverse proxy

L’interface utilise des adresses relatives : elle fonctionne à la racine d’un domaine comme dans un
sous-dossier. Les mises à jour en direct passent par des Server-Sent Events (`/api/events`) : désactivez la
mise en tampon des réponses pour ce chemin.

```nginx
location /rustload/ {
    proxy_pass http://127.0.0.1:8800/;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_buffering off;          # mises à jour en direct
    client_max_body_size 32m;     # envoi de fichiers .torrent
}
```

Quand le proxy sert Rustload en HTTPS, activez `RUSTLOAD_SECURE_COOKIES=true`.

Les connexions ratées sont limitées par adresse. Derrière un proxy, toutes les requêtes viennent de
l’adresse du proxy : indiquez-la dans `RUSTLOAD_TRUSTED_PROXIES` (`172.18.0.0/16` pour un réseau Docker)
pour que Rustload compte, et note dans son journal, l’adresse de `X-Forwarded-For`. N’y mettez que des
proxys que vous contrôlez, et faites-leur envoyer cet en-tête (`proxy_set_header X-Forwarded-For
$proxy_add_x_forwarded_for;` avec nginx ; Caddy et Traefik le font par défaut).

### Sans l’écran de connexion

Si le proxy identifie déjà les visiteurs, vous pouvez mettre `RUSTLOAD_AUTH=false`. Rustload ne répond
alors qu’aux adresses qui ne peuvent pas appartenir au site de quelqu’un d’autre : adresses IP, noms sans
point (`localhost`, `nas`) et noms qui finissent par `.local`, `.lan`, `.home.arpa` ou `.internal`. Sans
cela, une page ouverte dans votre navigateur pourrait atteindre Rustload par son propre nom de domaine
(« DNS rebinding »). Si votre proxy transmet le nom de domaine, comme avec `Host $host` ci-dessus,
autorisez-le :

```yaml
    environment:
      RUSTLOAD_AUTH: "false"
      RUSTLOAD_ALLOWED_HOSTS: rustload.example.com
```

Tout autre nom reçoit `403`, sauf sur `/api/health`.

## Liens vers le réseau local

Les liens vers votre propre réseau (`http://192.168.1.10/fichier.zip`) fonctionnent quand vous les ajoutez
vous-même. Un serveur sur internet, lui, ne peut pas y envoyer Rustload : une redirection d’une adresse
publique vers une adresse privée est refusée, à la vérification comme au téléchargement. Les sites vidéo
font exception, car yt-dlp suit les redirections de lui-même. Quand Rustload passe par un `HTTP_PROXY` ou un
`HTTPS_PROXY`, c’est le proxy qui résout les noms, et seules les redirections vers une adresse IP privée ou
un nom local sont reconnues.

## Sauvegardes

*Paramètres › Système* permet de télécharger une sauvegarde JSON des paramètres, des dossiers, des comptes
et des téléchargements inachevés. Elle contient vos clés d’API et vos mots de passe : gardez-la en lieu sûr.
La restaurer remplace les paramètres, fusionne les dossiers (par nom) et les comptes (un compte déjà présent
n’est pas dupliqué, même si ses jetons de session ont changé), et peut ajouter à nouveau la file, en pause.
Les utilisateurs, l’historique et les statistiques n’en font pas partie.

Deux choses ne sont jamais reprises d’une sauvegarde, qui peut venir de quelqu’un d’autre : la clé d’API,
qui reste l’actuelle, et les nouvelles valeurs des réglages qui lancent des programmes ou leur passent des
fichiers et des options (scripts, chemins de yt-dlp et de ffmpeg, fichier de cookies, options
supplémentaires). Ils gardent leur valeur actuelle et sont listés après la restauration, à saisir à nouveau
si vous leur faites confiance.

Pour une copie complète, sauvegardez le dossier de configuration : `rustload.db` (SQLite, à copier pendant
que Rustload est arrêté) contient la file, l’historique, les statistiques, les paramètres et les comptes.

## App de bureau

L’app de bureau n’a besoin d’aucune variable d’environnement. Au premier démarrage, elle demande comment vous
l’utilisez ; *Changer de mode…*, dans le menu de son icône, repose la question (l’app redémarre).

- **Sur cet ordinateur** : l’interface ne répond que sur cet ordinateur, au port 8800 (ou au suivant de libre
  si un autre Rustload l’utilise déjà : indiquez-le à l’extension), et s’ouvre sans mot de passe. Les
  téléchargements vont dans *Téléchargements/Rustload* ; vos dossiers peuvent les envoyer ailleurs. Les
  paramètres, la file et l’historique sont dans le dossier de données de l’app
  (`%LOCALAPPDATA%\io.github.rustload` sous Windows, `~/Library/Application Support/io.github.rustload` sous
  macOS, `~/.local/share/io.github.rustload` sous Linux), à sauvegarder comme le dossier de configuration
  d’un serveur. *Paramètres › Général* définit un mot de passe pour se connecter depuis un navigateur du même
  ordinateur.
- **Avec mon serveur Rustload** : donnez son adresse (`http://nas.local:8800`, ou celle de son reverse proxy)
  et sa clé d’API (*Paramètres › Connexions*). La fenêtre affiche l’interface du serveur et se connecte une
  fois pour toutes ; l’icône suit sa vitesse et ses notifications. La clé est gardée dans `desktop.json`,
  dans le dossier de données ci-dessus.

Le menu de l’icône met tout en pause ou reprend tout, lance l’app avec l’ordinateur (dans la zone de
notification seulement) et, sous Windows et Linux, lui fait ouvrir les liens `magnet:` : désactivé par
défaut, car cela les retire à un client torrent. Fermer la fenêtre laisse l’app tourner ; *Quitter Rustload*
l’arrête, en laissant les transferts s’interrompre proprement.

L’app se met à jour depuis les versions publiées sur GitHub : elle vérifie une minute après son démarrage
puis toutes les six heures, télécharge la nouvelle version en arrière-plan et ne l’accepte que si elle est
signée avec la clé du projet. Elle l’installe quand rien ne se télécharge et que sa fenêtre n’est pas au
premier plan (Windows affiche une petite fenêtre de progression), ou tout de suite depuis la première ligne du
menu de l’icône. Le paquet `.deb` se met à jour en téléchargeant le nouveau ; l’AppImage et les apps Windows et
macOS se mettent à jour seules.

**Mode portable.** Quand un dossier `data` se trouve à côté du programme (`Rustload.exe`, ou le fichier
AppImage), l’app y garde ses paramètres, sa file, son historique, ses tailles de fenêtre et les données du
navigateur, et n’écrit rien dans le profil de l’utilisateur ; les téléchargements vont toujours dans
*Téléchargements/Rustload*. Le fichier `Rustload-Windows-portable.zip` de chaque version contient ce dossier.
Une copie portable ne se met pas à jour seule : le menu de l’icône propose de télécharger la nouvelle version.
