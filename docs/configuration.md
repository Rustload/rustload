# Configuration

Rustload has two kinds of configuration:

- **Environment variables**, read at startup: paths, ports, user/group, bootstrap account.
- **Settings**, edited live in the web interface (*Settings*) and stored in the database. They
  apply immediately, without restart.

## Environment variables

| Variable | Default | Description |
|---|---|---|
| `RUSTLOAD_CONFIG_DIR` | `./config` (`/config` in Docker) | Database (`rustload.db`), logs, kept `.torrent` files |
| `RUSTLOAD_DOWNLOAD_DIR` | `./downloads` (`/downloads` in Docker) | Download root; relative category paths live here |
| `RUSTLOAD_HOST` | `0.0.0.0` | Listening address of the web UI and API |
| `RUSTLOAD_PORT` | `8800` | Web UI and API port |
| `RUSTLOAD_CNL_HOST` | `127.0.0.1` (`0.0.0.0` in Docker) | Listening address of Click'n'Load |
| `RUSTLOAD_CNL_PORT` | `9666` | Click'n'Load port (only used when enabled in the settings) |
| `RUSTLOAD_AUTH` | `true` | `false` disables the login screen — only behind an authenticating reverse proxy, see [Without the login screen](#without-the-login-screen) |
| `RUSTLOAD_ALLOWED_HOSTS` | – | With `RUSTLOAD_AUTH=false`: domain names Rustload may be opened with, separated by commas (`rustload.example.com`, `*.example.com`) |
| `RUSTLOAD_TRUSTED_PROXIES` | – | Addresses or networks of your reverse proxies, separated by commas (`172.18.0.2`, `172.18.0.0/16`), see [Reverse proxy](#reverse-proxy) |
| `RUSTLOAD_ADMIN_USER` / `RUSTLOAD_ADMIN_PASSWORD` | – | Creates the administrator on first start instead of the setup screen |
| `RUSTLOAD_SECURE_COOKIES` | `false` | Mark the session cookie `Secure` (set it when served over HTTPS) |
| `RUSTLOAD_PLUGIN_CATALOG` | Rustload's repository | Address of the `index.json` of another [plugin catalogue](plugins.md#the-catalogue) |
| `RUSTLOAD_LOG` | `info` | Log filter, e.g. `debug` or `info,rustload::engine=debug` (`RUST_LOG` also works) |
| `PUID` / `PGID` | – | User and group owning every created file (when started as root, as in Docker) |
| `UMASK` | – | Permission mask of created files: `022` → 644/755, `002` → 664/775. Unset, the process keeps its own (`022` in the Docker image) |
| `TZ` | `UTC` | Time zone used by the download schedule |

### First start

The first person to open the interface creates the administrator. When the request does not plainly
come from the local network (public address, domain name, reverse proxy relaying someone from the
internet...), the page also asks for a **setup code**, so that nobody else can take over a server
that was just put online. Rustload prints it in its log at each start until the account exists:

```
WARN no account yet: open the interface to create the administrator. Setup code, asked from outside the local network: ABCD-2345
```

With Docker, read it with `docker logs rustload`. `RUSTLOAD_ADMIN_USER` and
`RUSTLOAD_ADMIN_PASSWORD` create the account without this step.

Some networks hide where a visitor comes from (rootless Docker, a proxy on the same machine): everyone
then looks local and no code is asked. Create the account before opening the port to the internet.

### Files and permissions

The Docker image starts as root only to apply `PUID`/`PGID`: it takes ownership of `/config` and
of the `/downloads` folder itself, then drops privileges. Every file and folder is then created as
`PUID:PGID` with the `UMASK` permissions — including extracted files, whatever permissions were
stored in the archive. You can also run the container directly as a user (`user: "1000:1000"`);
`PUID`/`PGID` are then ignored.

Files holding secrets are the exception: on Linux and macOS, only the user running Rustload can read
the database, the logs and the copies of the cookies file, whatever `UMASK` says. A config folder
that Rustload creates is private too; one that already exists, such as a mounted volume, keeps its
permissions.

Partial downloads are written next to their final location as `<name>.<id>.rlpart` and renamed
when complete, so media servers never see incomplete files under their real name. Media-site
downloads use a hidden `.rustload-media-<id>/` folder instead (see below).

## Folders and categories

A new installation has one category, *Downloads*: the download root, used by default. You add your
own in *Settings › Folders*. Each category has:

- a **folder**, relative to the download root (`music` → `/downloads/music`, created when needed)
  or absolute. An absolute folder is a volume you mount: with Docker, add it to the `volumes` of
  `docker-compose.yml` first (`/srv/series:/series`), then use `/series`. In the desktop app or
  with the binary, it is any existing folder (`D:\Films` on Windows, where a path that does not
  start with a drive letter is relative to the download root);
- **what you want to keep there**:
  - *Series* or *Movies*, recognised by their name and sorted into sub-folders (see below);
  - *Videos*, *Music*, *Books* or *Software*, recognised by the extensions of their files;
  - *What has certain words in its name*: one of your words in the name of the download, its files or
    its links is enough (`course`, or `game.com` for everything coming from that site);
  - nothing by itself: the category is only used when you pick it.

*Advanced* holds what these choices fill in, to write it by hand: the **rule**, a case-insensitive
regular expression (`S\d{2}E\d{2}`), the **extensions** (`msi`, `mkv`...) and the **sub-folders**. A
download made of archives shows the extension of the archives (`rar`), not of what they contain: use
words for those, or pick the category.

When adding links you pick a category, or **Automatic**, which takes:

1. the first category, in the order of the list, whose rule matches;
2. otherwise the first category meant for series, or for movies, when the name is one of a series or
   of a movie;
3. otherwise the category whose extensions match the most file names of the package;
4. otherwise the default category.

The test field under the list tells where a name would go.

### Series and movies

Rustload reads release names (`Severance.S02E03.1080p.WEB.mkv`, `Kaamelott Saison 4`,
`Friends 4x12`, `[Group] Frieren - 07 [1080p]`, `Heat.1995.1080p.BluRay.mkv`), of the package first,
then of its files, and makes the folders Jellyfin, Plex and Kodi expect:

| Kind | Layout | Example |
|---|---|---|
| Series | `{title}/Season {season}` | `/series/Severance/Season 02/` |
| Movies | `{title} ({year})` | `/movies/Heat (1995)/` |

The layout can be changed under *Advanced*, with `{title}`, `{year}`, `{season}` and `{name}` (the
package name). A part whose value is unknown is left out: a pack of several seasons goes to the
folder of the show. **Folders already there are reused**, even spelled differently: with
`The Bear (2022)/Saison 3` on the disk, `the.bear.s03e05.mkv` joins it instead of creating
`The Bear/Season 03`. Files themselves keep their name unless you give them another.

A category with a layout does not create the usual folder per package, except for what it does not
recognise.

### Renaming, moving and deleting

In the details of a download, click its name to change it, and *Rename* in the menu of a file. Both work
at any time: while it runs, the file and the folder take their new name at the end. The extension stays,
and the parts of an archive keep their name until they are extracted. *Move* sends a finished download to
another of your folders, sorted there like a new one.

*Files*, in the column on the left, shows what your folders contain, extracted files included. You can
rename, move, delete and create folders there. Deleting is final: there is no recycle bin.

- Nothing is ever replaced: a name already taken is refused.
- What an unfinished download still needs, and what Sonarr or Radarr has to import, cannot be renamed or
  moved. The folders of *Settings › Folders* themselves cannot either.
- To another disk, files are copied, then deleted once the copy is complete. If Rustload stops in the
  middle, the original is still there and the partial copy is removed at the next start.
- Nothing outside your folders can be seen or changed, and the API key has no access to it.

A category cannot point to the config folder or below it, `..` and symbolic links included:
downloads could replace Rustload's own files and tools there. Such a category is refused, and the
files of one saved by an older version fail with a clear error.

Rustload never creates an absolute folder: if it does not exist (volume not mounted, network share
disconnected), the files sent there fail with a clear error instead of filling the container or
the local disk, *Settings › Folders* flags the category and the health check reports it. Mount the
folder, then retry the files.

```yaml
    volumes:
      - ./config:/config
      - /srv/downloads:/downloads
      - /srv/series:/series     # category "TV shows", folder /series, for Series
      - /srv/games:/games       # category "Games", folder /games, extension msi
```

**Create a folder for each download** puts the files of a package in `<category>/<package name>/`.
For torrents, the torrent's own folder structure is kept below it.

## Downloads

| Setting | Default | Notes |
|---|---|---|
| Parallel downloads | 3 | Files transferring at the same time |
| Connections per download | 8 | Upper bound; Rustload uses fewer if a server refuses more, and remembers it per host for an hour |
| Minimum split size | 4 MiB | A part is not split again below twice this size |
| Speed limit | off | Global, shared by every connection; see also the speed rules below |
| Retries / retry delay | 5 / 30 s | Transient errors only; the delay doubles at each attempt (max 1 h) |
| Timeout | 30 s | Connection and read timeout |
| If the file exists | rename | `rename` → `file (1).ext`, `overwrite`, or `skip` |
| Start downloads as soon as they are added | on | When off, they are added paused |

### Speed rules

*Speed rules* lower the speed limit during time windows — "slow during the day, full speed at
night": each rule has a start and end time, days of the week and a limit (MiB/s). Up to 10 rules;
they use the same windows as the schedule (the system time zone, `TZ` in Docker; end before start crosses
midnight, equal times cover the whole day) and apply even when the schedule itself is off. When
rules overlap, or a global speed limit is set, the lowest limit wins. Changes apply immediately,
and the limit switches by itself when the clock enters or leaves a window.

### Disk space

Downloads pause by themselves when the download folder runs out of space: below *Keep at
least* (1024 MiB by default, `0` disables the guard) running transfers go back to the queue —
they resume from where they stopped — and nothing new starts. A notification (`disk_low`) is sent
once, and downloads resume automatically when the free space is back above the minimum plus 10 %.
The free space watched is the one of the download root (`RUSTLOAD_DOWNLOAD_DIR`), checked every few
seconds; a download to another disk also stops when that disk goes below the same minimum.

### Schedule

With *Only download during a time window*, downloads run between the start and end times on the
selected days, using the system time zone (`TZ` in Docker). A window ending before it starts crosses
midnight (e.g. 23:00 → 07:00 belongs to the day it starts). Outside the window running downloads
are paused and resume automatically, from where they stopped.

## Checksum verification

When every file of a package is downloaded, and before extraction, Rustload checks the files
against the checksums it knows (*Settings › Downloads › Advanced › Verify files with their checksums*, on by default):

- checksum files of the package: `.sfv` (CRC32), `.md5`, `.sha1`, `.sha256` and `.sha512`, in the
  `hash  name` / `hash *name` format of `md5sum`/`sha256sum`, the BSD format
  (`SHA256 (name) = hash`), or holding a single hash for the file of the same name (`movie.mkv.md5`);
- hashes published by the hoster or account that provided the file (Pixeldrain and GitHub SHA-256,
  Internet Archive SHA-1, Rapidgator and High-Way MD5, put.io SHA-1 or CRC32, Keep2Share/FileBoom/Tezfiles
  MD5 of your own files).

When several are known for a file, the strongest algorithm is used. Verified files get a
"verified" mark. A file that does not match is deleted and downloaded again once; if it still does
not match, it fails with `checksum mismatch (<algo>)` and the package is reported as failed (retry
it from the queue). Every mismatch also sends the `checksum_failed` notification. A file that
cannot be read (deleted or moved meanwhile, permissions) fails with `cannot read the file to verify
its checksum: ...` instead of passing unchecked; retrying it downloads it again. The package only
moves on to extraction once every file is downloaded and verified, also after a verification was
interrupted by a restart.

## Extraction

When every file of a package is downloaded (and verified) and *Extract archives* is on, archives are extracted
next to them: RAR (including `part1.rar` and `.r00` volumes), 7z (`.7z.001`), ZIP (including
`.z01` and `.zip.001`), tarballs and split files (`.001`). Archives are extracted in a hidden
staging folder first and only moved into place once complete; symlinks inside archives are
dropped.

An archive can hold far more data than its own size. Extraction is refused when the announced
content does not fit in the free space, and stopped as soon as less than *Keep at least* (see [Disk
space](#disk-space)) remains free; what was extracted is then removed and the archives are kept. Free
some space, then extract again from the package.

Passwords are tried in this order: none, the package password, then the global list
(*Settings › Downloads*). A password that works moves to the top of the list. Extraction needs
7-Zip for everything but plain ZIP files; the Docker image includes it. Rustload looks for it in
`<config>/bin/`, then in `PATH` (`7zz`, `7z` or `7za`) and, on Windows, in `C:\Program Files\7-Zip`.
On Windows, **Install** in *Settings › Downloads* puts the official 7-Zip command line (2 MB, RAR
support included, verified against pinned checksums) in `<config>/bin/` without a restart; elsewhere,
install `7zz` or p7zip with the system's package manager.

## Accounts

*Settings › Accounts › Add account*: choose a provider, then paste an API key or — for AllDebrid,
Real-Debrid and TorBox — use **With a code** and approve Rustload on the provider's
website.

| Provider | API key page | With a code |
|---|---|---|
| AllDebrid | <https://alldebrid.com/apikeys/> | yes |
| Real-Debrid | <https://real-debrid.com/apitoken> | yes |
| Premiumize.me | <https://www.premiumize.me/account> | – |
| Debrid-Link | <https://debrid-link.com/webapp/apikey> | – |
| TorBox | <https://torbox.app/settings> | yes |
| Deepbrid | <https://www.deepbrid.com/devices> | – |
| put.io | OAuth token of an application you create on <https://app.put.io/oauth> | – |
| Mega-Debrid | user name and password of <https://www.mega-debrid.eu> | – |
| High-Way | user name and password of <https://high-way.me> | – |

AllDebrid, Real-Debrid, Premiumize.me, Debrid-Link, TorBox and put.io also take magnets and torrents;
Deepbrid, Mega-Debrid and High-Way only unlock links. put.io is a cloud storage and does the
opposite: it fetches magnets and torrents but does not unlock links of file hosts. Deleting such a
package removes the transfer from put.io, its files stay in your storage. Mega-Debrid accepts one
session at a time: using the account elsewhere through its API makes Rustload log in again.

### Premium hoster accounts

Premium accounts of some file hosters can be added next to debrid accounts. They use the hosters'
official APIs and only handle links of their own site (all its domains).

| Hoster | Sign in with | Domains |
|---|---|---|
| 1fichier | API key, from <https://1fichier.com/console/params.pl> (premium accounts only) | 1fichier.com, alterupload.com, cjoint.net, desfichiers.com, dfichiers.com, megadl.fr, mesfichiers.org, piecejointe.net, pjointe.com, tenvoi.com, dl4free.com |
| Rapidgator | E-mail and password | rapidgator.net, rapidgator.asia, rg.to |
| Keep2Share | E-mail and password | k2s.cc, keep2share.cc, k2share.cc, keep2s.cc |
| FileBoom | E-mail and password | fboom.me, fileboom.me |
| Tezfiles | E-mail and password | tezfiles.com, publish2.me |

The premium status, expiry date and remaining traffic are shown when the hoster reports them.
Accounts with two-factor authentication cannot be used (Rapidgator), and when a site asks for a
captcha at login (Keep2Share, FileBoom, Tezfiles), log in once on its website from the same
network, then check the account again. 1fichier bans IP addresses that send too many failing
requests: Rustload spaces its calls and never checks 1fichier links before downloading them.

Nitroflare and DDownload are not supported: their official APIs either are not public or offer no
premium download.

### Share links without an account

Public links of these services work without any account, folders included:

| Service | Links |
|---|---|
| MEGA, Google Drive, Dropbox, MediaFire, Pixeldrain, Gofile | files and shared folders |
| SwissTransfer | `swisstransfer.infomaniak.com/dl/...`, also on `swisstransfer.com` |
| kDrive | `kdrive.infomaniak.com/app/share/...` |
| pCloud | `u.pcloud.link`, `e.pcloud.link` and `my.pcloud.com` public links |
| Nextcloud, ownCloud | `/s/<token>` links on any domain, including a server of your local network. With a custom token, use the form with `/index.php/s/`. ownCloud Infinite Scale and OpenCloud are not supported |
| Internet Archive | items (`archive.org/details/...`) and their files (`archive.org/download/...`) |
| GitHub | releases (`/releases`, `/releases/latest`, `/releases/tag/...`) and their files |

Password-protected shares are not supported. Of an Internet Archive item, Rustload lists the files
its author uploaded, plus the PDF and EPUB versions of scanned books, and leaves out what the
Archive derived from them (thumbnails, lower qualities, metadata): add the link of such a file to
get it. GitHub answers 60 requests per hour without an account, one per release: beyond, files are
still downloaded from their own links, without their checksum.

### Order and fallback

Rustload picks the best way to download each link with the accounts you have:

1. **Media sites** (YouTube...) go to yt-dlp, see below.
2. **Your premium account of the host itself**: a 1fichier link goes to your 1fichier account while
   it is premium, rather than to a debrid service.
3. **Debrid services listing the host**, from top to bottom of the account list (drag to reorder).
   Each service's list of supported hosts comes from its API and is refreshed every 6 hours; a host
   counts even when the service reports it as down at that moment, the unlock tells.
4. The host's own account without premium (free or expired).
5. **Built-in hoster plugins** (see [Share links without an account](#share-links-without-an-account)),
   also when every account above failed for that link.
6. The link itself, downloaded directly.

An account that fails because of a quota or a temporary problem is put aside for a while and the
next one is tried; an offline file stops there. The link check (and the add dialog) shows which
account or plugin will download each link.

Magnets and `.torrent` files are sent to the first account able to handle them; the package shows
the remote progress until the files are ready, then downloads them like any other file.

> Some providers (notably AllDebrid and Real-Debrid) refuse requests coming from VPNs or data
> centres. Run Rustload on a residential connection, or route it accordingly.

## Media sites (yt-dlp)

Links of popular media sites are downloaded with [yt-dlp](https://github.com/yt-dlp/yt-dlp), before
debrid accounts and hoster plugins: YouTube (videos, Shorts, YouTube Music, playlists, channels),
Vimeo, Dailymotion, Twitch (videos and clips), SoundCloud, Bandcamp, X/Twitter, TikTok, Instagram,
Facebook, Reddit, Bilibili, ARTE, france.tv, Mixcloud, Rumble, Odysee, Streamable, Kick, Bluesky,
Threads, TED, Niconico, VK and OK.ru. With **Try yt-dlp on other web pages** (`generic_pages`), a
link to a web page that nothing else handles is also tried with yt-dlp before failing.

- **One link, one file.** The package is named after the video once it is probed, and the file is
  named `<title> [<id>].<ext>` (made safe for Windows/SMB shares; `<title>.<ext>` for streams and
  links that only have a name from their address). The automatic category sees the expected
  extension (`mp4`, `mkv`, `m4a`...) and the video title.
- **Playlists, channels and albums** become their own package, named after the playlist, with one
  file per video (at most 500, in order). Their entries are not probed one by one: sizes appear
  when each video starts.
- **Live streams** are refused with a clear error: download the recording once the stream ended.
- The link check fills title, duration, thumbnail and an estimated size, and flags private, removed
  or geo-blocked videos before they start.
- Progress, speed, pause/resume and retries work as for other files. Partial streams are kept in a
  hidden `.rustload-media-<id>/` folder next to the destination; resuming continues them.
  Permanent errors (private or removed video, geo-blocking, sign-in or age gate, unsupported link)
  fail the file at once; network errors, server errors and throttling are retried.
- The **speed limit** in effect (the global limit, or a speed rule whose window is open) applies
  approximately: each yt-dlp download gets it divided by the number of running downloads when it
  starts (`--limit-rate`, not updated while it runs), and yt-dlp traffic is not counted by the
  limiter of regular downloads.
- **Without yt-dlp**, links of media sites that a debrid account or a hoster plugin supports are
  downloaded through them, as any other link (the log says so); the others fail with
  `yt-dlp is not installed`.
- At most **4 link checks** run yt-dlp at the same time (queue checks, the link grabber,
  `/api/media/probe`); the others wait for their turn within their time limit.

### Options

Each package has its own options (defaults in *Settings › Video sites*):

| Option | Default | Notes |
|---|---|---|
| Quality | best | `2160`…`360` caps the resolution (the smallest side, so vertical videos match their label; the closest larger one is used when nothing smaller exists), or `audio` |
| Audio format | best | With `audio`: `best` keeps the original stream, `m4a`/`mp3`/`opus`/`flac` convert |
| Container | auto | `mp4` prefers H.264/AAC streams; `mkv` accepts anything |
| Subtitles | off | Languages such as `en,fr`, `en.*` or `all` (subtitles written by the uploader, not automatic captions) |
| Embed metadata / cover | on / on | Title, artist, chapters and thumbnail written into the file |
| SponsorBlock | off | YouTube: `mark` adds chapters for sponsored segments, `remove` cuts them out |

### yt-dlp, ffmpeg and JavaScript

yt-dlp is looked up in this order: the path in *Settings › Video sites*, the copy managed by Rustload in
`<config>/bin/`, then `PATH`. **Install** (in *Settings › Video sites*) downloads the official build for
your system from GitHub, verifies its SHA-256 checksum and installs it in `<config>/bin/`; with
**Keep yt-dlp up to date automatically** (default) Rustload checks for a new release a few minutes after startup
and then daily. It updates the managed copy, and when the yt-dlp in use comes from the system or
the Docker image and is older than the latest release, it installs a managed copy that takes over
(about 35 MB in `<config>/bin/`). Sites change often: when a site stops working, update yt-dlp
first. A yt-dlp installed elsewhere is never modified, and nothing is installed automatically when
yt-dlp is missing or when its path is set in the settings.

**ffmpeg** combines separate video and audio streams (most YouTube qualities), converts audio and
embeds subtitles, metadata and covers. Without it, Rustload degrades gracefully and notes it in
the log: only single-file formats are downloaded (often 360p on YouTube, and some videos have none:
choose audio only), audio is kept in its original format, subtitles are saved as separate files,
and embedding and SponsorBlock are skipped. ffmpeg is looked up like yt-dlp (settings, `<config>/bin/`,
`PATH`). On Windows, **Install** next to it in *Settings › Video sites* downloads the build yt-dlp
recommends (about 200 MB), verifies its checksum and puts `ffmpeg.exe` and `ffprobe.exe` in
`<config>/bin/`; elsewhere, install ffmpeg with the system's package manager (apt, dnf, Homebrew...).

YouTube also needs a **JavaScript runtime** for full format support: yt-dlp uses Deno, Node.js
(22 or newer) or QuickJS when one is installed.

On Linux and macOS, yt-dlp runs with `<config>/tmp` as its temporary folder (`TMPDIR`): the
official builds unpack themselves there at every start, which fails when `/tmp` is read-only or
mounted `noexec`. Rustload empties `<config>/tmp` when it starts (runs that were stopped leave
their unpacked copy behind): do not keep files there.

The Docker image includes yt-dlp, ffmpeg and QuickJS. The copy installed from the interface into
`/config/bin` takes precedence over the one in the image and is kept up to date.

### Sites that need a login

Some videos need an account (age-restricted, members-only, private Instagram content...) and
YouTube sometimes asks to "confirm you're not a bot". Export the cookies of a logged-in browser
session in the Netscape `cookies.txt` format (with a browser extension such as *Get cookies.txt
LOCALLY*), put the file in the config folder and set **Cookies file** (`cookies_file`, relative to
the config folder or absolute). Each yt-dlp run works on a private copy, so the file is never
modified. Treat it like a password.

### HLS streams and M3U lists

Links ending in `.m3u8` or `.m3u`, and links served as an M3U playlist
(`application/vnd.apple.mpegurl`, `audio/x-mpegurl`...), are read to know what they are, before
debrid accounts and hoster plugins see them:

- An **HLS stream** (a playlist with `#EXT-X-` tags: the master playlist of a streamed video, or
  one of its renditions) is one video downloaded by yt-dlp, whatever site serves it. The quality
  option picks among the renditions of a master playlist and the segments become a single file,
  named after the address since a stream has no title: `…/big-buck-bunny/hls/master.m3u8` gives
  `big-buck-bunny.mp4` (generic names such as `master`, `index`, `hls` or `720p` are skipped).
  Video sites must be enabled. Live streams are refused as on media sites. AES-128 encrypted
  streams work, DRM-protected ones do not. Without ffmpeg, renditions whose video and audio are
  separate cannot be combined: choose another quality or install ffmpeg.
- Any other playlist is a **list of links**: it is added as its entries (at most 1000) in one
  package named after the list, and each entry then follows its own route (debrid account, hoster
  plugin, media site, direct link). The link grabber shows the entries with their `#EXTINF`
  titles. Relative links are resolved against the playlist address; local paths and other
  protocols are skipped.
- Links recognised by their `Content-Type` only (no extension) are read by the link grabber and by
  the availability check of the queue. A stream that slipped through is still recognised when its
  download starts; a list found then is downloaded as the file it is.

Streaming servers often only answer the player of their own site: a link copied from the
browser's developer tools may get `403 Forbidden` without the site's `Referer` or cookies. A
`.m3u8` link Rustload cannot read is handed to yt-dlp as a stream anyway: add
`--referer https://the-site.example/` (or `--add-header "Origin:https://the-site.example"`) to
**Extra yt-dlp options**, set a **Cookies file** if needed, or add the page of the video instead when
yt-dlp supports the site.

### Advanced

**Extra yt-dlp options** (`extra_args`) are appended to every yt-dlp command, e.g.
`--proxy socks5://127.0.0.1:1080` or `--sub-format srt`. They are split like a shell would (quotes
group words) but no shell is involved. These options are refused, in full, with a value attached
(`--paths=/x`) or abbreviated (yt-dlp accepts any unambiguous beginning of an option name, such as
`--pat` for `--paths`, so every beginning of these names is refused):

- managed by Rustload: `--output`, `--paths`, `--print`, `--print-to-file`, `--progress-template`,
  `--newline`, `--no-progress`, `--progress`, `--quiet`, `--simulate`, `--skip-download`,
  `--no-download`, `--dump-json`, `--dump-single-json`, `--batch-file`, `--config-locations`
  (and its alias `--config-location`), `--load-info-json` (and `--load-info`), `--update`,
  `--update-to`, `--yes-playlist`, `--keep-video`, `--split-chapters`, `--list-formats`,
  `--list-subs`, `--list-thumbnails`, `--version`, `--help`, `--ffmpeg-location` (use *ffmpeg
  path*), `--` alone, and the short options `-o`, `-P`, `-O`, `-q`, `-s`, `-j`, `-J`, `-a`, `-U`,
  `-k`, `-F`, `-h` (also with a value attached, `-ofile`, or combined, `-qs`);
- running commands or loading code (use the hooks in *Settings › Connections* to run commands):
  every option starting with `--exec` (`--exec`, `--exec-before-download`...), `--netrc-cmd`,
  `--use-postprocessor` and `--plugin-dirs`.

`--netrc` itself is accepted. Arguments saved by an older version that are refused now are
ignored (all of them, with a warning in the log at startup) until they are changed.

## Adding downloads

Paste links anywhere in the window, or in the field at the top; drop links or `.torrent` files on the
page. Links are checked at once: name, size, availability, and which account, plugin or yt-dlp will
download them. Dead links, and those already in the list or downloaded before, are left out: a line
says how many, and lets you add them anyway. Then one button starts everything.

Multi-part archives, folders and playlists become their own packages, files with similar names are
grouped together (*Everything in one download* makes a single one). A link that leads to a web page is
replaced with the downloads found on it; M3U lists are expanded into their links and HLS streams
(`.m3u8`) downloaded as videos (see [HLS streams and M3U lists](#hls-streams-and-m3u-lists)).
*Options* holds the folder, the archive password and *Add paused*.

Other ways in:

- **Browser extension** (Chrome, Edge, Brave, Firefox): right-click a link, a selection or a page,
  or pick links from the whole page. See [extension/README.md](../extension/README.md); it uses the
  API key.
- **Bookmarklet** (servers): drag *Send to Rustload* from *Settings › Connections* to the bookmarks bar.
  It opens Rustload with the selected text, or the current page, in the field
  (`http://<server>:8800/?add=<link>` works too).
- **Phone share sheet** (servers): once Rustload is installed as an app (*Settings › Connections*, or the
  browser's *Install* / *Add to Home Screen* menu), it appears as a share target. Browsers only
  allow installing over HTTPS (or `localhost`), so put Rustload behind a reverse proxy with a
  certificate to use it.
- The Telegram bot, the watch folder, Click'n'Load and the API, described below.

The same field searches the list. <kbd>/</kbd>, <kbd>N</kbd> or <kbd>Ctrl</kbd>+<kbd>K</kbd> go to it
and <kbd>?</kbd> lists the other shortcuts. In a browser, *Settings › General* also offers browser
notifications for finished and failed packages while the tab is in the background (HTTPS only, like
installing); the desktop app shows system notifications instead.

## Watch folder

*Settings › Connections › Watch folder*: files dropped in the folder (`/watch` by default — mount
it as a volume; *Watch* in the download root in the desktop app) are imported automatically and then
moved to `.imported/` (or `.failed/`).

- `.torrent` files are sent to the debrid service.
- `.magnet`, `.txt` and `.links` files contain one link or magnet per line. Lines starting with
  `;` or `#` are comments, and `[Name]` starts a new package named *Name*.

## Click'n'Load

Link protectors and some download sites offer a *Click'n'Load* button that sends links to a
download manager listening on `http://127.0.0.1:9666`. Enable it in *Settings › Connections*.

The browser always contacts `127.0.0.1:9666` on the machine it runs on. The protocol has no
authentication, so Rustload only listens on the loopback interface by default, only accepts
requests whose `Host` is a loopback address, and adds received links **paused** (this can be
changed in the settings). Any web page can send links this way: those of a paused package are not
contacted before you resume it, so their names and sizes are unknown until then.

- Same machine, without Docker (the desktop app included): nothing to do.
- Docker on the same machine: the image listens on all interfaces *of the container*; publish the
  port on the loopback interface only, `127.0.0.1:9666:9666`. **Never** publish it as `9666:9666`.
- Remote server: forward the port from the computer running the browser, for example
  `ssh -L 9666:localhost:9666 user@server`.

## Telegram bot

Send links, magnets and `.torrent` files to a Telegram bot, and check or pause the queue from your
phone. The bot polls Telegram, so Rustload does not need to be reachable from the internet.

1. In Telegram, talk to [@BotFather](https://t.me/BotFather), send `/newbot` and follow the steps.
   It gives you a token such as `123456789:AAE...`.
2. Turn on *Settings › Connections › Telegram bot*, paste the token and use **Test** to check it.
3. Send any message to your bot. It answers that the chat is not allowed yet and gives its id:
   add that id to the allowed chats. Group chats work too (their ids start with `-`).

Allowed chats can then:

- send text containing links or magnets: they are added like links pasted in the interface
  (and start, unless *Start downloads as soon as they are added* is off);
- send a `.torrent` file (up to 10 MiB);
- use `/status` (speed, active and queued files, remaining size and time, free disk space),
  `/queue` (the first 10 packages), `/pause`, `/resume` and `/help`.

Messages with links or torrents are added one at a time, in the order they were sent (listing a
playlist can take up to a minute), while commands are answered right away. Messages from other
chats are ignored, except for one answer every 10 minutes giving the chat id.
One bot token can only be used by one program at a time: do not reuse the token of a bot that
another application already polls (the notification target can use the same bot, though).

## Notifications

*Settings › Connections* sends a message when a package finishes, fails, when extraction fails,
when a file does not match its checksum, when the disk is almost full or when the whole queue is
done:

| Kind | URL field | Token field |
|---|---|---|
| Webhook | Any URL; receives a JSON `POST` (`event`, `title`, `message`, `package`, `timestamp`) | – |
| Discord | Channel webhook URL | – |
| Telegram | – | Bot token, plus the chat id |
| ntfy | Topic URL, e.g. `https://ntfy.sh/my-topic` | Access token (optional) |
| Gotify | Server URL | Application token |

## Hooks

*Settings › System › Scripts and metrics* runs a shell command (`sh -c`, `cmd /C` on Windows) when a
package finishes or fails. Details are passed as environment variables:

| Variable | Content |
|---|---|
| `RUSTLOAD_EVENT` | `package_finished`, `package_failed` or `extract_failed` |
| `RUSTLOAD_PACKAGE_ID` | Package id |
| `RUSTLOAD_PACKAGE_NAME` | Package name |
| `RUSTLOAD_PACKAGE_DIR` | Destination folder |
| `RUSTLOAD_PACKAGE_STATUS` | `completed` or `failed` |
| `RUSTLOAD_PACKAGE_SIZE` | Total size in bytes |
| `RUSTLOAD_FILES` | Downloaded files, one path per line |

When a command fails, the log tells its exit status and the beginning of its error output, never
the command itself, which may hold a token.

Example: `chmod -R g+w "$RUSTLOAD_PACKAGE_DIR"`. To refresh a media library or start
Home Assistant automations, prefer a [plugin](plugins.md).

## API and integrations

The REST API is documented in [API.md](API.md). Tools authenticate with the `X-Api-Key` header; the
key is shown (and can be regenerated) in *Settings › Connections*. It can add and manage downloads
and read the queue, categories, history and logs, but not change settings, categories, accounts or
notifications, which require a logged-in user.

```sh
curl -H "X-Api-Key: $KEY" -H "Content-Type: application/json" \
     -d '{"links": "https://example.com/file.zip"}' http://localhost:8800/api/packages
```

## Sonarr, Radarr, Lidarr and Prowlarr

These applications can send their magnets and torrents to Rustload and import the files once they
are downloaded and extracted. The access is off by default (`integrations.arr.enabled` in the
settings, *Settings › Connections*). In the application, add a **qBittorrent** download client with
Rustload's address, any username and the API key as password.

Step by step, with the volumes to mount: [sonarr-radarr.md](sonarr-radarr.md).

## AI assistants

An assistant that speaks the [Model Context Protocol](https://modelcontextprotocol.io) can follow your
downloads and add some when you ask: “download these links to Movies”, “what is still running?”, “why did
this one fail?”. The access is off by default: turn on *Settings › Connections › AI assistants*, which gives
the address (`http://<your server>:8800/mcp`) and the header to send, `Authorization: Bearer <API key>`.

In Claude Code:

```sh
claude mcp add --transport http rustload http://localhost:8800/mcp --header "Authorization: Bearer $KEY"
```

In applications configured with a JSON file, usually:

```json
{
  "mcpServers": {
    "rustload": {
      "type": "http",
      "url": "http://localhost:8800/mcp",
      "headers": { "Authorization": "Bearer <API key>" }
    }
  }
}
```

The application must reach Rustload itself. Those that run on their maker's servers cannot see an address
of your local network, and usually ask for OAuth, which Rustload does not have.

| The assistant can | It cannot |
|---|---|
| Read the queue, the history, the speed and the free space | Delete a download or a file |
| Add links and magnets, choosing the folder, the name and the archive password | See links, passwords, settings or accounts |
| Pause, resume, try again | Change folders and their rules |
| Rename a download or a file, move a finished download to another of your folders | Reach anything outside your folders |

The names of downloads and files come from web sites, and an assistant reads them. Let it ask you before it
acts, as most do by default. A new API key closes the access at once.

## Monitoring

**Diagnostics**: *Settings › System* runs a series of checks — folders writable, disk space, 7-Zip, video
site tools (yt-dlp and ffmpeg), file ownership (`PUID`/`PGID`, Linux servers), time zone, debrid accounts,
authentication, internet access and system clock — and explains how to fix what is wrong. Include
its result when reporting a problem.

**Health check**: `GET /api/health` answers `200 {"status":"ok"}` without authentication while the
database answers (`503` otherwise). The Docker image uses it as its `HEALTHCHECK`; uptime monitors
can poll it too.

**Prometheus**: enable *Settings › System › Scripts and metrics* to serve `/metrics` (speed,
queue, disk space, completed and failed files, debrid account traffic and expiry; accounts are
labelled with their provider and id, never their name, which often holds an e-mail address).
Scrapers authenticate with the API key as a bearer token:

```yaml
scrape_configs:
  - job_name: rustload
    metrics_path: /metrics
    authorization:
      credentials: "<API key from Settings › Connections>"   # sent as "Bearer <key>"
    static_configs:
      - targets: ["rustload:8800"]
```

The metric list is in [API.md](API.md#monitoring--get-metrics).

## Reverse proxy

The interface uses relative URLs and hash-based routes, so it works at the root of a domain or
under a sub-path. Live updates use Server-Sent Events (`/api/events`): disable response buffering
for that path.

```nginx
location /rustload/ {
    proxy_pass http://127.0.0.1:8800/;
    proxy_http_version 1.1;
    proxy_set_header Host $host;
    proxy_buffering off;          # live updates
    client_max_body_size 32m;     # .torrent uploads
}
```

When the proxy serves HTTPS, set `RUSTLOAD_SECURE_COOKIES=true`.

Failed logins are limited per address. Behind a proxy, every request comes from the proxy's address:
set `RUSTLOAD_TRUSTED_PROXIES` to it (`172.18.0.0/16` for a Docker network) so that Rustload counts,
and shows in its log, the address of `X-Forwarded-For` instead. Only list proxies you control, and
make them send the header (`proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;` with
nginx; Caddy and Traefik do by default).

### Without the login screen

If the proxy already authenticates users, you can set `RUSTLOAD_AUTH=false`. Rustload then only
answers to addresses that cannot belong to someone else's web site: IP addresses, names without a
dot (`localhost`, `nas`) and names ending in `.local`, `.lan`, `.home.arpa` or `.internal`.
Otherwise, a page open in your browser could reach Rustload through its own domain name (DNS
rebinding). If your proxy passes on the domain name, as with `Host $host` above, allow it:

```yaml
    environment:
      RUSTLOAD_AUTH: "false"
      RUSTLOAD_ALLOWED_HOSTS: rustload.example.com
```

Any other name gets `403`, except on `/api/health`.

## Links to the local network

Links to your own network (`http://192.168.1.10/file.zip`) work when you add them yourself. A server
on the internet cannot send Rustload there, though: a redirect from a public address to a private
one (local network, loopback, link-local) is refused, for the link check and for downloads. Media
sites are the exception, as yt-dlp follows redirects by itself. When Rustload goes through an
`HTTP_PROXY`/`HTTPS_PROXY`, the proxy looks names up, and only redirects to a private IP address or a
local name are recognised.

## Backups

*Settings* can download a JSON backup of the settings, categories, debrid accounts and the
unfinished queue. It contains your API keys and passwords: store it safely. Restoring it replaces
the settings, merges categories (by name) and accounts (an account already present — same provider
and same API key, login or Real-Debrid authorisation — is not duplicated, even if its session
tokens changed since), and can add the saved queue again, paused. Users, the history and the
statistics are not part of it.

Two things are never taken from a backup, which may come from someone else: the API key, which stays
the current one, and new values for the settings that run programs or pass them files and options
(hooks, yt-dlp and ffmpeg paths, cookies file, extra arguments). These keep their current value and
are listed after the restore, to be typed again if you trust them.

For a complete copy, back up the config folder: `rustload.db` (SQLite, safe to copy while
Rustload is stopped) holds the queue, history, statistics, settings and accounts.

## Desktop app

The desktop app needs no environment variable. On first start it asks how it is used; *Change
mode…* in the menu of its icon in the notification area asks again (the app restarts).

- **On this computer**: the interface answers on this computer only, on port 8800 (or the next free
  one when another Rustload already uses it: point the browser extension there), and opens without
  a login. Downloads go to *Downloads/Rustload*; categories can send them anywhere else. The
  settings, queue and history live in the app's data folder (`%LOCALAPPDATA%\io.github.rustload`
  on Windows, `~/Library/Application Support/io.github.rustload` on macOS,
  `~/.local/share/io.github.rustload` on Linux), backed up like a server's config folder. *Settings
  › General* sets a password to sign in from a browser on the same computer.
- **With my Rustload server**: give the server's address (`http://nas.local:8800`, or the address
  of its reverse proxy) and its API key (*Settings › Connections*). The window shows the server's
  interface and signs in once; the icon follows the server's speed and notifications with the key.
  The key is kept in `desktop.json` in the data folder above.

The icon's menu pauses or resumes everything, starts the app with the computer (in the
notification area only) and, on Windows and Linux, makes it open `magnet:` links: off by default,
as it takes them from a torrent client. Closing the window keeps the app running; *Quit Rustload*
stops it, letting transfers stop cleanly.

The app updates itself from the GitHub releases: it checks a minute after starting and every six
hours, downloads a new version in the background and only accepts it if it is signed with the
project's key. It installs it once nothing is downloading and its window is not in front (Windows
shows a small progress window), or right away from the first line of the icon's menu. The `.deb`
package is updated by downloading the new one; the AppImage, the Windows and the macOS apps update
themselves.

**Portable mode.** When a folder named `data` sits next to the program (`Rustload.exe`, or the
AppImage file), the app keeps its settings, queue, history, window sizes and browser data there and
writes nothing to the user profile; downloads still go to *Downloads/Rustload*. The Windows
`Rustload-Windows-portable.zip` of each release comes with that folder. A portable copy does not update
itself: the icon's menu offers to download the new version.
