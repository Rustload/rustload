# syntax=docker/dockerfile:1.7@sha256:a57df69d0ea827fb7266491f2813635de6f17269be881f696fbfdf2d83dda33e
#
# Multi-architecture image (linux/amd64, linux/arm64). The stages that compile run on the build
# machine's native platform and cross-compile, so arm64 images build fast; only the small runtime
# stage (apk add) runs under emulation, which needs QEMU (docker/setup-qemu-action in CI).
#
# Base images are pinned to the digest of their multi-arch index (Dependabot keeps them current),
# downloaded tools to a version and a checksum.

# --- Web interface -----------------------------------------------------------------------------
FROM --platform=$BUILDPLATFORM node:26-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 AS web
WORKDIR /web
RUN npm install --global pnpm@12.30.1
COPY web/package.json web/pnpm-lock.yaml ./
RUN --mount=type=cache,target=/root/.local/share/pnpm/store pnpm install --frozen-lockfile
COPY web/ ./
RUN pnpm build

# --- Static binary (musl) ----------------------------------------------------------------------
FROM --platform=$BUILDPLATFORM rust:1-bookworm@sha256:ee8a3230f0354f37138a93947f3e75893448215e160623e125340aa2da114b1d AS build
RUN apt-get update \
 && apt-get install -y --no-install-recommends python3-pip \
 && rm -rf /var/lib/apt/lists/* \
 && pip3 install --break-system-packages --no-cache-dir ziglang==0.17.1 cargo-zigbuild==0.25.1 \
 && rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY migrations ./migrations
COPY plugins ./plugins
COPY --from=web /web/dist ./web/dist
ARG TARGETARCH
# The amd64 and arm64 builds run at the same time on the build machine: each gets its own caches,
# or both unpack the same crates into a shared registry and fail.
RUN --mount=type=cache,target=/usr/local/cargo/registry,id=rustload-cargo-registry-${TARGETARCH} \
    --mount=type=cache,target=/src/target,id=rustload-target-${TARGETARCH} \
    case "$TARGETARCH" in \
      amd64) triple=x86_64-unknown-linux-musl ;; \
      arm64) triple=aarch64-unknown-linux-musl ;; \
      *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && cargo zigbuild --release --locked --target "$triple" \
 && cp "target/$triple/release/rustload" /rustload

# --- 7-Zip ------------------------------------------------------------------------------------
# Official static build, from the GitHub releases 7-zip.org links to: distribution packages are
# compiled without the RAR codec.
FROM --platform=$BUILDPLATFORM alpine:3.25@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e AS sevenzip
ARG TARGETARCH
ARG SEVENZIP_VERSION=26.06
ARG SEVENZIP_SHA256_AMD64=2b539cf067b2ad48e1baa5093dbaa8818b73542d1222a0ffde9dc5f2922ea62e
ARG SEVENZIP_SHA256_ARM64=edcc408aacce77da5223728f2eceb5e9f6dc713b8a9df934ad21e2a7f7560627
# The archives use xz's x86/ARM64 filters, which BusyBox's built-in unxz cannot decode: xz-utils does.
RUN apk add --no-cache curl xz \
 && case "$TARGETARCH" in \
      amd64) arch=x64; sum="$SEVENZIP_SHA256_AMD64" ;; \
      arm64) arch=arm64; sum="$SEVENZIP_SHA256_ARM64" ;; \
      *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && curl -fsSL -o /tmp/7z.tar.xz "https://github.com/ip7z/7zip/releases/download/${SEVENZIP_VERSION}/7z$(echo "$SEVENZIP_VERSION" | tr -d .)-linux-${arch}.tar.xz" \
 && echo "$sum  /tmp/7z.tar.xz" | sha256sum -c - \
 && xz -dc /tmp/7z.tar.xz | tar -x -C /tmp 7zzs \
 && install -m 755 /tmp/7zzs /7zz

# --- yt-dlp -----------------------------------------------------------------------------------
# Official standalone musl build (needs only musl and zlib). Media sites change often: the copy
# installed from Settings > Video sites into /config/bin takes precedence and is kept up to date.
FROM --platform=$BUILDPLATFORM alpine:3.25@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e AS ytdlp
ARG TARGETARCH
ARG YTDLP_VERSION=2026.12.12
ARG YTDLP_SHA256_AMD64=ef3fa2279d4376927febe79aecae088d51b5ee45497c026f7cde650d3f0afbdc
ARG YTDLP_SHA256_ARM64=d9378bb91b2c318c166a5779cddc18a2e388652d8153d651726153e2635cbc7e
RUN apk add --no-cache curl \
 && case "$TARGETARCH" in \
      amd64) asset=yt-dlp_musllinux; sum="$YTDLP_SHA256_AMD64" ;; \
      arm64) asset=yt-dlp_musllinux_aarch64; sum="$YTDLP_SHA256_ARM64" ;; \
      *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac \
 && curl -fsSL -o /tmp/yt-dlp "https://github.com/yt-dlp/yt-dlp/releases/download/${YTDLP_VERSION}/${asset}" \
 && echo "$sum  /tmp/yt-dlp" | sha256sum -c - \
 && install -m 755 /tmp/yt-dlp /yt-dlp

# --- Runtime -----------------------------------------------------------------------------------
FROM alpine:3.25@sha256:deacde40308b959536d03736c06b3d40e090189155a25fe244ec5c606cf9dc2e
LABEL org.opencontainers.image.title="Rustload" \
      org.opencontainers.image.description="Fast, lightweight, self-hosted download manager with debrid support" \
      org.opencontainers.image.url="https://github.com/rustload/rustload" \
      org.opencontainers.image.source="https://github.com/rustload/rustload" \
      org.opencontainers.image.documentation="https://github.com/rustload/rustload#readme" \
      org.opencontainers.image.licenses="MIT"
# tini reaps 7-Zip, yt-dlp and hook processes and forwards signals. ffmpeg merges and converts
# media streams; QuickJS lets yt-dlp solve YouTube's JavaScript challenges.
RUN apk add --no-cache ca-certificates tzdata tini ffmpeg quickjs zlib
COPY --from=sevenzip /7zz /usr/local/bin/7zz
COPY --from=ytdlp /yt-dlp /usr/local/bin/yt-dlp
COPY --from=build /rustload /usr/local/bin/rustload
# The licenses of Rustload, of what is compiled into it and of the tools above.
COPY LICENSE THIRD-PARTY-NOTICES.md THIRD-PARTY-LICENSES.md /usr/share/doc/rustload/

ENV RUSTLOAD_CONFIG_DIR=/config \
    RUSTLOAD_DOWNLOAD_DIR=/downloads \
    RUSTLOAD_PORT=8800 \
    RUSTLOAD_CNL_HOST=0.0.0.0 \
    RUSTLOAD_CNL_PORT=9666
VOLUME ["/config", "/downloads"]
EXPOSE 8800 9666

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s \
  CMD wget -q -O /dev/null "http://127.0.0.1:${RUSTLOAD_PORT}/api/health" || exit 1

# Starts as root to apply PUID/PGID/UMASK, then drops privileges.
ENTRYPOINT ["/sbin/tini", "--", "/usr/local/bin/rustload"]
