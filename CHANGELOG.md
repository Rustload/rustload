# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [2.1.0] - 2026-12-22

### Added

- Files can be renamed, while they download too: click *Rename* in the details of a download. The
  extension stays, and the parts of an archive keep their name until they are extracted.
- *Files*: what is in your folders, extracted files included. Rename, move, delete and create folders
  there, without access to anything else on the server.
- *Move* sends a finished download to another of your folders and sorts it there. To another disk, it
  is copied in the background and only then deleted.
- AI assistants: Claude and others can follow your downloads, add links, pause, rename and move, through a
  built-in MCP server. Off by default, with the API key, and nothing can be deleted from there. See
  [docs/configuration.md](docs/configuration.md#ai-assistants).
- A catalogue of plugins, installed and updated in one click: Audiobookshelf, Kavita, Komga, Navidrome, Home
  Assistant and a folder per month join Jellyfin, Emby and Plex, which wait there until you want them.
  New ones will not need a new version of Rustload. See [docs/plugins.md](docs/plugins.md#the-catalogue).
- Plugins can give their texts in several languages.

### Changed

- Renaming a download renames its folder too, once it is finished if it is still running.
- Adding a folder asks one question, what you want to keep there: series, movies, videos, music, books,
  software, what has certain words in its name, or nothing by itself. The regular expression, the
  extensions and the sub-folders are under *Advanced*, and existing folders keep theirs.
- *For developers* is now *Settings › System › Scripts and metrics*.

### Fixed

- With *Follow the system* on, picking a light look on a dark device, or the reverse, shows it at once
  and stops following the system; before, nothing changed. Only the look in use is outlined.

## [2.0.1] - 2026-12-22

### Changed

- Large screens are put to use: text and controls grow a little with the window, settings and statistics
  stay in its middle, and the columns of the list spread out instead of gathering at the right edge.
- Every dependency is up to date. The Docker image moves to Alpine 3.25 and yt-dlp 2026.12.12.
- HTTPS connections prefer a post-quantum key exchange when the other side offers one.
- *Settings › System* has a link to support the project.

## [2.0.0] - 2026-12-22

### Added

- A new interface. Downloads grow out of a column of colour and fill their own row; one list shows
  what moves, what failed, what comes next and what is done, and a click opens the details beside it.
  One field takes links and searches. Links are checked, dead ones and duplicates left out, pages
  searched and settings saved without a button to press.
- Six looks instead of a light and a dark theme: Rust, Cobalt and Verdigris, Ember, Abyss and Violet.
  *Follow the system* switches between your light and your dark choice.
- Series and movies sort themselves: a folder can receive one or the other, recognised by the release
  name, and gets the sub-folders Jellyfin, Plex and Kodi expect (`Severance/Season 02`,
  `Heat (1995)`). Folders already in the library are reused, even spelled differently.
- Plugins: one JavaScript file that acts on finished downloads, chooses folders or handles the links of
  another site, sandboxed. Jellyfin, Emby and Plex are built in and refresh your library, see
  [docs/plugins.md](docs/plugins.md).
- Sonarr, Radarr, Lidarr and Prowlarr can use Rustload as their download client, see
  [docs/sonarr-radarr.md](docs/sonarr-radarr.md).
- New accounts: Mega-Debrid, Deepbrid, High-Way and put.io.
- Share links of SwissTransfer, kDrive, pCloud, Nextcloud, ownCloud, the Internet Archive and GitHub
  releases, without an account.
- A test field in *Settings › Folders* tells where a name would go.
- A [site](https://rustload.github.io/rustload/) that picks the right file for your computer, and the
  [documentation](https://rustload.github.io/rustload/docs/) as a site, with a search,
  in English and French.
- `RUSTLOAD_ALLOWED_HOSTS` and `RUSTLOAD_TRUSTED_PROXIES`, see
  [docs/configuration.md](docs/configuration.md).

### Changed

- Settings go from twelve sections to eight, with rarely used options folded away.
- A new sign-in page.
- Release files have plain names without a version (`Rustload-Windows.exe`, `Rustload-macOS.dmg`,
  `rustload-server-Linux-x86_64.tar.gz`), so `releases/latest/download/<name>` always works.
- A large package no longer keeps the processor busy: finishing 1,000 small files takes under 3 s of
  processor time instead of 35 s. The list of a long queue uses a third of the memory it did.
- A full disk no longer fails a download for good: it is tried again, and the free space to keep
  applies to every disk, not only the one of the main folder.
- **With `RUSTLOAD_AUTH=false` behind a reverse proxy**, the public host name must now be listed in
  `RUSTLOAD_ALLOWED_HOSTS`.

### Security

- A new installation reached from outside the local network asks for a setup code written in the logs.
- Sign-in attempts are limited behind proxies too, and requests with a foreign `Host` are refused when
  sign-in is off.
- The API key can no longer change where files are written, and restoring a backup never replaces the
  API key, scripts or programs.
- Links cannot redirect Rustload from the internet to the local network.
- Extractions stop before they fill the disk; 7-Zip is updated to 26.06.
- The interface is served with a Content-Security-Policy, secrets stay out of the logs, and the
  database is readable by its owner only.

### Fixed

- A package named after a file ending with a year lost part of it (`Film.2024.mkv` became `Film.2`).
- The list could stay out of date when a change arrived while it was being fetched.
- An account's credentials are no longer sent to the server a link redirects to.
- One slow or silent file host no longer holds back the check of the other links.
- Desktop app: the installed `.deb` no longer restarts in a loop when an update comes out, an update that
  cannot be installed is left to the user instead of tried again, and macOS no longer calls the app
  damaged.
- Moving a package no longer rewrites the whole history.

## [1.1.0] - 2026-10-17

### Added

- Desktop app for Windows, macOS and Linux: Rustload in a window of its own that opens without a
  login, with an icon in the notification area that shows the speed, pauses everything and keeps
  downloading once the window is closed. It can start with the computer, open magnet links and
  turns finished and failed packages into system notifications. On first start it asks whether to
  download on this computer or to drive a Rustload server (gateway mode, with the server's API key).
  It updates itself with signed updates, installed when nothing is downloading. On Windows a
  portable copy (`…_x64-portable.zip`) runs without installing and keeps its data in its own `data`
  folder. The installers are not signed yet.
- On Windows, ffmpeg (yt-dlp's recommended build) and 7-Zip install in one click from *Settings ›
  Video sites* and *Settings › Extraction*, checked against their checksums and used without a
  restart.
- The browser extension connects to the desktop app on the same computer in one click: choose
  *Rustload app on this computer*, allow it in the app, and it receives the address and API key.
  *Rustload server* keeps the address and API key typed in.

### Changed

- Releases carry the browser extension as `rustload-extension.zip`, always at the same address
  (`releases/latest/download/rustload-extension.zip`), and *Get the extension* in the settings
  opens its install guide. For Firefox they also carry `rustload-firefox.xpi`, signed by Mozilla,
  which installs in one click and updates itself.

## [1.0.0] - 2026-10-16

First public version.

### Downloads

- Multi-connection segmented downloads with dynamic splitting, resume after restart, automatic
  retries, per-host connection limit detection, global speed limit, a download time window and
  speed rules by time of day.
- Live segment map of every multi-connection transfer, with the position of each connection.
- Packages, queue with search, filters, bulk actions and reordering, history with search and
  redownload, statistics (volume per day, busiest hours, hosts, sources), live logs.
- Free-space guard: downloads wait instead of filling the disk and resume on their own.

### Adding links

- Link grabber: links are checked before they are added (name, size, availability, account or
  plugin that will download them, duplicates already in the queue or history), grouped into
  packages (archive sets, folders, playlists, similar names) and web pages can be scanned for
  downloadable links.
- Browser extension for Chrome, Edge, Brave and Firefox: context menus, a picker for all the links
  of a page that checks them as it opens, a popup with live speed, a paste box and *Download this
  page* when the page is one your accounts or sites handle.
- Bookmarklet, share target for the installed web app (send links from a phone's share sheet),
  Telegram bot (links, `.torrent` files, `/status`, `/queue`, `/pause`, `/resume`), watch folder,
  Click'n'Load and a REST API with an API key, including a batch endpoint.

### Hosts and accounts

- Debrid providers: AllDebrid, Real-Debrid, Premiumize.me, Debrid-Link, TorBox — links, magnets and
  `.torrent` files, account priority with fallback, "connect with a code" where available.
- Premium hoster accounts through official APIs: 1fichier, Rapidgator, Keep2Share (FileBoom,
  Tezfiles).
- Built-in hosters: MEGA (with on-the-fly decryption), Google Drive, Dropbox, MediaFire,
  Pixeldrain, Gofile, including folder links.
- Video and audio sites through yt-dlp: quality presets, audio only, playlists, subtitles,
  SponsorBlock, managed and self-updating yt-dlp binary; ffmpeg in the Docker image.
- M3U playlists are read to know what they are: HLS streams (`.m3u8`) are downloaded by yt-dlp as
  one video file named after their address, other M3U lists are added as the links they list.

### After downloading

- Checksum verification (SFV, MD5, SHA-1, SHA-256, SHA-512 and hashes reported by hosts), with one
  automatic redownload of corrupted files.
- Automatic extraction of RAR/7z/ZIP/tar and multi-volume archives with a password list.
- Categories with automatic selection by rule (regular expression on the package name, links and
  file names) or file extension, folder per package. A new installation starts with the download
  root only; folders outside it (mounted volumes) must exist, or their files fail with a clear error.
- Notifications (webhook, Discord, Telegram, ntfy, Gotify, browser), hooks on completion or failure.

### Operating

- Prometheus metrics, a public health endpoint, a health check page (folders, disk, permissions,
  tools, accounts, connectivity), backup and restore of settings, categories, accounts and queue.
- Web interface in English and French, dark and light themes, phone layout, installable as an app,
  command palette and keyboard shortcuts, setup checklist on first start.
- Docker image for `linux/amd64` and `linux/arm64` with `PUID`/`PGID`/`UMASK` support.
- Ready-to-run binaries for Linux (static, x86-64 and ARM64), Windows and macOS, published with
  their checksums and a build provenance attestation.

[Unreleased]: https://github.com/rustload/rustload/compare/v2.1.0...HEAD
[2.1.0]: https://github.com/rustload/rustload/compare/v2.0.1...v2.1.0
[2.0.1]: https://github.com/rustload/rustload/compare/v2.0.0...v2.0.1
[2.0.0]: https://github.com/rustload/rustload/compare/v1.1.0...v2.0.0
[1.1.0]: https://github.com/rustload/rustload/compare/v1.0.0...v1.1.0
[1.0.0]: https://github.com/rustload/rustload/releases/tag/v1.0.0
