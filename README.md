<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/rustload-lockup-dark.svg">
    <img src="docs/brand/rustload-lockup.svg" alt="Rustload" width="340">
  </picture>
</h1>

<p align="center">Paste a link, it downloads. For your computer, your server or your NAS.</p>

<p align="center">
  <a href="https://github.com/rustload/rustload/releases/latest"><img src="https://img.shields.io/github/v/release/rustload/rustload?color=bf4417&label=version" alt="Latest version"></a>
  <a href="https://github.com/rustload/rustload/actions/workflows/ci.yml"><img src="https://github.com/rustload/rustload/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-18212a" alt="MIT"></a>
</p>

<p align="center"><a href="README.fr.md">Français</a></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="site/public/en-ember.webp">
  <img src="site/public/en-rust.webp" alt="Rustload: the list of downloads, each one filling its own row, and the details of the selected one">
</picture>

<a id="desktop-app"></a>

## Install it

**On my computer** (Windows, macOS, Linux): **[download the app](https://rustload.github.io/rustload/)**. The page picks the right file for you.

<a id="quick-start-docker"></a>

### On a server or a NAS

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
      PUID: "1000"   # your user, see the command `id`
      PGID: "1000"
      TZ: "Europe/Paris"
    volumes:
      - ./config:/config
      - /srv/downloads:/downloads   # where the files go
```

```sh
docker compose up -d
```

Then open `http://your-server:8800` from any device.

<a id="without-docker"></a>

**Not sure?** Take the app: it is the same Rustload, and it can drive the one of a server later.
Other ways to run it are in the [installation guide](docs/install.md).

## What it does

- **Takes anything**: links, magnets, `.torrent` files, folders, playlists, whole web pages. Everything is checked for you before it starts.
- **Goes as fast as your connection**, over several connections per file, and resumes where it stopped.
- **Uses your accounts**: AllDebrid, Real-Debrid, Premiumize, Debrid-Link, TorBox, Mega-Debrid, 1fichier, Rapidgator, Keep2Share and [more](docs/configuration.md#accounts).
- **Takes share links without an account**: MEGA, Google Drive, SwissTransfer, Nextcloud, pCloud, Internet Archive, GitHub and others, whole folders included.
- **Downloads videos** from YouTube and hundreds of sites, with yt-dlp.
- **Finishes the job**: unpacks archives, verifies checksums, then sorts series and movies into folders Jellyfin, Plex and Kodi understand.
- **Lets you tidy up**: rename a download while it runs, then rename, move and delete files from the browser.
- **Fits your setup**: Sonarr and Radarr, Telegram, notifications, schedule and speed rules, scripts, one-click [plugins](docs/plugins.md) and an [API](docs/API.md). [Claude and other assistants](docs/configuration.md#ai-assistants) can add downloads when you ask.

It is written in Rust: one small file, about 20 MB of memory. Free hosts that ask for a captcha are not supported; use a debrid or premium account for those.

## A look around

<table>
<tr>
<td width="50%" valign="top">

[![Links just pasted, checked and grouped, one of them dead and left out](docs/images/en-add.webp)](docs/images/en-add.webp)

**Paste, it sorts it out.** Names, sizes and dead links are checked at once.

</td>
<td width="50%" valign="top">

[![The folders, and a file name tried out: it goes to the season folder of its series](docs/images/en-folders.webp)](docs/images/en-folders.webp)

**Every file in its place.** Try a name and see where it would go.

</td>
</tr>
<tr>
<td width="50%" valign="top">

[![The accounts that can be added](docs/images/en-accounts.webp)](docs/images/en-accounts.webp)

**Your accounts first.** Nine debrid services, and the main file hosts.

</td>
<td width="50%" valign="top">

[![The plugins, Jellyfin turned on and the catalogue below](docs/images/en-plugins.webp)](docs/images/en-plugins.webp)

**It tells your media server.** Jellyfin, Plex, Audiobookshelf, Komga, Navidrome… in one click.

</td>
</tr>
<tr>
<td width="50%" valign="top">

[![The statistics of the last 30 days](docs/images/en-stats.webp)](docs/images/en-stats.webp)

**What came in, and from where.**

</td>
<td width="50%" valign="top">

[![The choice between the six looks](docs/images/en-looks.webp)](docs/images/en-looks.webp)

**Six looks**, light and dark. These pictures show them all.

</td>
</tr>
<tr>
<td width="50%" valign="top">

[![The content of a folder, two files selected](docs/images/en-files.webp)](docs/images/en-files.webp)

**Your files, from the browser.** Rename, move, delete.

</td>
<td width="50%" valign="top">

[![The AI assistants connection, turned on, with its address](docs/images/en-assistants.webp)](docs/images/en-assistants.webp)

**Ask an assistant.** It follows and adds downloads. It deletes nothing.

</td>
</tr>
</table>

## Learn more

**[Documentation](https://rustload.github.io/rustload/docs/)**, with a search, or here: [Settings](docs/configuration.md) · [Browser extension](extension/README.md) · [Plugins](docs/plugins.md) · [Sonarr and Radarr](docs/sonarr-radarr.md) · [API](docs/API.md) · [How it is built](docs/architecture.md) · [Contributing](CONTRIBUTING.md) · [Changelog](CHANGELOG.md)

Rustload is free, without ads or a paid version. If it helps you, you can [support the project](https://ko-fi.com/xfrg73).

<sub>Rustload downloads what you ask it to, from services you have access to: respect copyright and their terms of use. It hosts no content and is not affiliated with the services it works with, the Rust Project or the Rust Foundation. [MIT license](LICENSE) for the code; the name and logo follow the [brand guidelines](docs/brand/README.md), and bundled work is listed in the [third-party notices](THIRD-PARTY-NOTICES.md).</sub>
