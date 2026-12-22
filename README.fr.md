<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/rustload-lockup-dark.svg">
    <img src="docs/brand/rustload-lockup.svg" alt="Rustload" width="340">
  </picture>
</h1>

<p align="center">Collez un lien, ça télécharge. Pour votre ordinateur, votre serveur ou votre NAS.</p>

<p align="center">
  <a href="https://github.com/rustload/rustload/releases/latest"><img src="https://img.shields.io/github/v/release/rustload/rustload?color=bf4417&label=version" alt="Dernière version"></a>
  <a href="https://github.com/rustload/rustload/actions/workflows/ci.yml"><img src="https://github.com/rustload/rustload/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-18212a" alt="MIT"></a>
</p>

<p align="center"><a href="README.md">English</a></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/public/fr-ember.webp">
  <img src="site/public/fr-rust.webp" alt="Rustload : la liste des téléchargements, chacun remplit sa propre ligne, et le détail de celui qui est sélectionné">
</picture>

## L’installer

**Sur mon ordinateur** (Windows, macOS, Linux) : **[télécharger l’app](https://rustload.github.io/rustload/)**. La page choisit le bon fichier pour vous.

### Sur un serveur ou un NAS

```yaml
# docker-compose.yml
services:
  rustload:
    image: ghcr.io/rustload/rustload:latest
    container_name: rustload
    restart: unless-stopped
    ports:
      - "8800:8800"
    environment:
      PUID: "1000"   # votre utilisateur, voir la commande `id`
      PGID: "1000"
      TZ: "Europe/Paris"
    volumes:
      - ./config:/config
      - /srv/downloads:/downloads   # où vont les fichiers
```

```sh
docker compose up -d
```

Ouvrez ensuite `http://votre-serveur:8800` depuis n’importe quel appareil.

**Vous hésitez ?** Prenez l’app : c’est le même Rustload, et elle pourra piloter celui d’un serveur plus tard.
Les autres façons de l’installer sont dans le [guide d’installation](docs/fr/install.md).

## Ce qu’il fait

- **Il prend tout** : liens, magnets, fichiers `.torrent`, dossiers, playlists, pages web entières. Tout est vérifié pour vous avant de démarrer.
- **Il va aussi vite que votre connexion**, avec plusieurs connexions par fichier, et reprend là où il s’était arrêté.
- **Il utilise vos comptes** : AllDebrid, Real-Debrid, Premiumize, Debrid-Link, TorBox, Mega-Debrid, 1fichier, Rapidgator, Keep2Share et [d’autres](docs/fr/configuration.md#comptes).
- **Il prend les liens de partage sans compte** : MEGA, Google Drive, SwissTransfer, Nextcloud, pCloud, Internet Archive, GitHub et d’autres, dossiers entiers compris.
- **Il télécharge les vidéos** de YouTube et de centaines de sites, avec yt-dlp.
- **Il finit le travail** : il extrait les archives, vérifie les sommes de contrôle, puis range séries et films dans des dossiers que Jellyfin, Plex et Kodi comprennent.
- **Il vous laisse faire le ménage** : renommez un téléchargement pendant qu’il tourne, puis renommez, déplacez et supprimez des fichiers depuis le navigateur.
- **Il s’adapte à votre installation** : Sonarr et Radarr, Telegram, notifications, horaires et règles de vitesse, scripts, [plugins](docs/fr/plugins.md) en un clic et une [API](docs/fr/API.md). [Claude et d’autres assistants](docs/fr/configuration.md#assistants-ia) peuvent ajouter des téléchargements quand vous le demandez.

Il est écrit en Rust : un seul petit fichier, environ 20 Mo de mémoire. Les hébergeurs gratuits qui demandent un captcha ne sont pas pris en charge : utilisez un débrideur ou un compte premium.

## En images

<table>
<tr>
<td width="50%" valign="top">

[![Des liens qu’on vient de coller, vérifiés et regroupés, dont un mort laissé de côté](docs/images/fr-add.webp)](docs/images/fr-add.webp)

**Collez, il fait le tri.** Noms, tailles et liens morts sont vérifiés aussitôt.

</td>
<td width="50%" valign="top">

[![Les dossiers, et un nom de fichier essayé : il va dans le dossier de saison de sa série](docs/images/fr-folders.webp)](docs/images/fr-folders.webp)

**Chaque fichier à sa place.** Essayez un nom, il vous dit où il irait.

</td>
</tr>
<tr>
<td width="50%" valign="top">

[![Les comptes que l’on peut ajouter](docs/images/fr-accounts.webp)](docs/images/fr-accounts.webp)

**Vos comptes d’abord.** Neuf débrideurs, et les principaux hébergeurs.

</td>
<td width="50%" valign="top">

[![Les plugins, Jellyfin activé et le catalogue dessous](docs/images/fr-plugins.webp)](docs/images/fr-plugins.webp)

**Il prévient votre médiathèque.** Jellyfin, Plex, Audiobookshelf, Komga, Navidrome… en un clic.

</td>
</tr>
<tr>
<td width="50%" valign="top">

[![Les statistiques des 30 derniers jours](docs/images/fr-stats.webp)](docs/images/fr-stats.webp)

**Ce qui est arrivé, et d’où.**

</td>
<td width="50%" valign="top">

[![Le choix entre les six apparences](docs/images/fr-looks.webp)](docs/images/fr-looks.webp)

**Six apparences**, claires et sombres. Ces images les montrent toutes.

</td>
</tr>
<tr>
<td width="50%" valign="top">

[![Le contenu d’un dossier, deux fichiers sélectionnés](docs/images/fr-files.webp)](docs/images/fr-files.webp)

**Vos fichiers, depuis le navigateur.** Renommer, déplacer, supprimer.

</td>
<td width="50%" valign="top">

[![La connexion des assistants IA, activée, avec son adresse](docs/images/fr-assistants.webp)](docs/images/fr-assistants.webp)

**Demandez à un assistant.** Il suit et ajoute des téléchargements. Il ne supprime rien.

</td>
</tr>
</table>

## En savoir plus

**[Documentation](https://rustload.github.io/rustload/docs/fr/)**, avec une recherche, ou ici : [Réglages](docs/fr/configuration.md) · [Extension de navigateur](extension/README.fr.md) · [Plugins](docs/fr/plugins.md) · [Sonarr et Radarr](docs/fr/sonarr-radarr.md) · [API](docs/fr/API.md) · [Architecture](docs/fr/architecture.md) · [Contribuer](CONTRIBUTING.fr.md) · [Journal des changements](CHANGELOG.md)

Rustload est gratuit, sans pub ni version payante. S’il vous rend service, vous pouvez [soutenir le projet](https://ko-fi.com/xfrg73).

<sub>Rustload télécharge ce que vous lui demandez, depuis des services auxquels vous avez accès : respectez le droit d’auteur et leurs conditions d’utilisation. Il n’héberge aucun contenu et n’est affilié ni aux services avec lesquels il fonctionne, ni au Rust Project, ni à la Rust Foundation. Code sous [licence MIT](LICENSE) ; le nom et le logo suivent la [charte](docs/brand/README.md), et les travaux tiers inclus sont listés dans [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).</sub>
