# Installation guide

| You want… | Take |
|---|---|
| Rustload on this computer, with a window and an icon | [the desktop app](#desktop-app) |
| Rustload always on, on a server or a NAS | [Docker](#docker) |
| The same without Docker | [the server program](#without-docker) |
| To change the code | [the sources](#building-from-source) |

The interface is the same everywhere, and the desktop app can also drive the Rustload of a server.

## Docker

[docker-compose.yml](../docker-compose.yml) is a commented example: edit the volumes, run
`docker compose up -d`, open `http://<server>:8800` and create your account. Images are published
for `linux/amd64` and `linux/arm64`. To update: `docker compose pull && docker compose up -d`.

Files are created as the user `PUID` and group `PGID` (see the command `id` on the host).
[configuration.md](configuration.md) covers every option: environment variables, folders, schedule
and speed rules, accounts, video sites, watch folder, Click'n'Load, Telegram bot, Prometheus, hooks
and reverse proxies.

## Desktop app

Rustload comes as an app for Windows, macOS and Linux (AppImage, .deb), from the
[download page](https://rustload.github.io/rustload/): a window of its own and an
icon in the notification area that shows the speed, pauses everything and keeps going once the
window is closed. On first start it asks how you want to use it:

- **On this computer**: Rustload downloads into *Downloads › Rustload*, opens without a login and
  can start with the computer. 7-Zip and ffmpeg install in one click from the settings on Windows.
- **With my Rustload server**: the app drives the Rustload of your NAS or Docker server with its
  address and API key (*Settings › Connections*), without opening a browser.

The browser extension connects to the app on the same computer in one click: choose *Rustload app
on this computer* in its settings and allow it in the app.

Either way it opens magnet links, turns finished or failed packages into system notifications and
updates itself (signed updates, installed when you are not using it). On Windows, the portable
version (`…portable.zip`) runs without installing: unzip it anywhere, a USB drive included; its
`data` folder keeps everything the app writes. The installers are not signed
yet, so both systems ask once:

- **Windows** SmartScreen: *More info › Run anyway*.
- **macOS**: open the app once, then *System Settings › Privacy & Security › Open Anyway*. If it says
  that the app is damaged, run `xattr -dr com.apple.quarantine /Applications/Rustload.app` in the
  Terminal instead.

## Without Docker

Every [release](https://github.com/rustload/rustload/releases/latest) has the server as one ready-to-run program for Linux (x86-64 and ARM64, static: any distribution), Windows (x86-64) and
macOS (Apple silicon and Intel): the archives named after a system, `.tar.gz` or `.zip`. Extract the one
of yours and start the program inside:

```sh
tar -xzf rustload-*.tar.gz && cd rustload-*/
./rustload        # rustload.exe on Windows
```

Rustload listens on port 8800 and keeps its settings in `./config` and its downloads in
`./downloads`, next to where it starts; `RUSTLOAD_PORT`, `RUSTLOAD_CONFIG_DIR` and
`RUSTLOAD_DOWNLOAD_DIR` change that. Rustload installs yt-dlp itself from *Settings › Video sites*;
on Windows it installs 7-Zip (RAR/7z archives) and ffmpeg (video sites) the same way, elsewhere they
come from your package manager. The macOS binary is not notarized:
allow it once with `xattr -d com.apple.quarantine rustload`.

## Building from source

Requirements: Rust 1.94+, Node.js 22.12+ with pnpm. Optional at runtime: 7-Zip (`7zz`, `7z` or `7za`)
for RAR/7z, yt-dlp and ffmpeg for video sites (Rustload can install yt-dlp itself).

```sh
cd web && pnpm install && pnpm build && cd ..   # the interface is embedded in the binary
cargo build --release
RUSTLOAD_CONFIG_DIR=./config RUSTLOAD_DOWNLOAD_DIR=./downloads ./target/release/rustload
```

To build the Docker image: `docker buildx build --platform linux/amd64,linux/arm64 -t rustload .`
See [CONTRIBUTING.md](../CONTRIBUTING.md) for the development workflow.
