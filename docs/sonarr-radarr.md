# Sonarr, Radarr, Lidarr and Prowlarr

Rustload can be the download client of these applications: they pick a release, send its magnet or
`.torrent` file to Rustload, your debrid service gets the files, Rustload downloads and extracts
them, and the application imports the result into your library, then removes the download.

Rustload answers them like a qBittorrent server would, so you choose **qBittorrent** as the type of
download client. No qBittorrent is needed.

You need a debrid account that takes magnets and torrents (*Settings › Accounts*). Usenet (`.nzb`)
is not supported.

## 1. Give every container the same folders

Rustload tells the application where the files are, for example
`/downloads/tv-sonarr/Show.S01E01.1080p`. The application opens that very path: **the downloads must
have the same path in both containers**, and both must run as the same user.

```yaml
services:
  rustload:
    image: ghcr.io/rustload/rustload:latest
    environment:
      PUID: "1000"
      PGID: "1000"
    ports:
      - "8800:8800"
    volumes:
      - ./rustload:/config
      - /srv/downloads:/downloads       # the same line...

  sonarr:
    image: lscr.io/linuxserver/sonarr:latest
    environment:
      PUID: "1000"                      # same user as Rustload
      PGID: "1000"
    ports:
      - "8989:8989"
    volumes:
      - ./sonarr:/config
      - /srv/downloads:/downloads       # ...as here
      - /srv/series:/tv                 # your library

  radarr:
    image: lscr.io/linuxserver/radarr:latest
    environment:
      PUID: "1000"
      PGID: "1000"
    ports:
      - "7878:7878"
    volumes:
      - ./radarr:/config
      - /srv/downloads:/downloads
      - /srv/films:/movies
```

Services of one Compose file reach each other by name: Sonarr finds Rustload at `rustload`, port
`8800`. With containers in separate files, use the IP address of the server instead.

With two volumes as above, importing copies the file and then deletes the original. To make it
instant, mount one common folder everywhere (`/srv/data:/data`), set
`RUSTLOAD_DOWNLOAD_DIR=/data/downloads` for Rustload and use `/data/series` as the library.

## 2. Turn it on in Rustload

1. Open *Settings › Connections* and turn on *Sonarr and Radarr*. It is off by
   default.
2. Copy the **API key** shown on the same page.

## 3. Add the download client

In Sonarr: *Settings › Download Clients › +*, then **qBittorrent** in the *Torrents* list.

| Field | Value |
|---|---|
| Name | `Rustload` |
| Host | `rustload` (or the IP address of the server) |
| Port | `8800` |
| Use SSL | only if you go through an HTTPS reverse proxy |
| URL Base | empty, or the path given to Rustload by your reverse proxy |
| API Key | empty (see below) |
| Username | anything, for example `sonarr`, but not empty |
| Password | the API key of Rustload |
| Category | `tv-sonarr` in Sonarr, `radarr` in Radarr, `lidarr` in Lidarr |
| Remove Completed | on (shown at the bottom of the window) |

Click **Test**, then **Save**. Do the same in Radarr and Lidarr, with a different category each.

Recent versions have an *API Key* field: you can put Rustload's key there and leave *Username* and
*Password* empty. The other fields can keep their defaults.

That is all: search for an episode, and it appears in Rustload. Downloads you add to Rustload
yourself are not shown to these applications.

### Prowlarr

Prowlarr sends your indexers to Sonarr and Radarr, which then use the download client above. Add
Rustload to Prowlarr as well (*Settings › Download Clients*, same fields, category `prowlarr`) only if
you download from Prowlarr's own search page. Nothing imports those files: they stay in
`/downloads/prowlarr`.

## Where files go

- Each download gets a folder of its own, `<downloads>/<category>/<release name>`, such as
  `/downloads/tv-sonarr/Show.S01E01.1080p`. A number is added if the folder exists.
- If Rustload has a category with the same name (*Settings › Folders*), its folder is used instead of
  `<downloads>/<category>`. If it is an absolute path, mount it in the other container too.
- Rustload neither renames nor sorts these downloads, the application does.
- Archives are always extracted, whatever the settings say, and the download is only reported as
  finished afterwards.
- When the application removes a download with its data, the whole folder is deleted, extracted
  files included.

## When a download fails

A torrent the debrid service refuses right away is refused to the application, which tries the next
release by itself.

One that fails later (dead torrent, corrupted archive...) shows a warning in the application's queue,
"qBittorrent is reporting an error", and the reason is in Rustload. The applications never give up on
a qBittorrent download by themselves, so the last step is yours: in *Activity › Queue*, remove the
download and choose to **blocklist it and search again**.

## Limits

- Nothing is seeded: ratio and seeding time are ignored, and a finished download can be removed at
  once.
- Magnets and `.torrent` files only, with a BitTorrent v1 (or hybrid) hash.
- The progress goes from 0 to 50% while the debrid service downloads, then to 100% while Rustload
  does.
- Pausing a download while the debrid service works on it does not stop the service; Rustload waits
  before downloading the files.
- *Clear the list* in Rustload keeps the downloads these applications have not removed yet. Removing one
  by hand hides it from them.
- Restoring a backup adds unfinished downloads again as ordinary ones: the applications no longer
  follow them.

## Problems

| Message | What to check |
|---|---|
| *Unable to connect* | Host and port; the switch is on in Rustload; both containers share a network (`localhost` is the container itself). |
| *Authentication Failure* | The password is the API key, not the password of your Rustload account. After 20 wrong attempts, wait 15 minutes. |
| *This directory does not appear to exist inside the container* | The downloads have different paths in the two containers, see step 1. |
| *Download client failed to add torrent* | Rustload's log says why: usually no debrid account that takes magnets. |
| Imports fail with *Access denied* | `PUID` and `PGID` differ. |

## Security

The API key gives an application the calls listed in [API.md](API.md#sonarr-radarr-lidarr-and-prowlarr--apiv2),
and it can already add downloads through the rest of the API. The session opened with it here does
not open the interface nor the other endpoints, and ends when the key is regenerated. The key is
asked even with `RUSTLOAD_AUTH=false`.
