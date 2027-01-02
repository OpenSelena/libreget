# Build the original UI and native app separately. Only the small relay page runs
# inside WebKit. The browser receives the Svelte assets from the HTTP server.
FROM node:22-bookworm-slim AS ui-deps
RUN npm install -g --ignore-scripts --no-audit --no-fund pnpm@10.29.3
WORKDIR /src
RUN chown node:node /src
USER node
COPY --chown=node:node package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN --mount=type=cache,target=/tmp/pnpm,uid=1000,gid=1000 \
    pnpm install --store-dir=/tmp/pnpm --frozen-lockfile --ignore-scripts

FROM ui-deps AS ui
COPY --chown=node:node svelte.config.js vite.config.js tsconfig.json ./
COPY --chown=node:node scripts/ scripts/
COPY --chown=node:node src/ src/
COPY --chown=node:node static/ static/
RUN --network=none VITE_LIBREGET_WEB=1 pnpm build

FROM rust:1.97.0-trixie AS rust-deps
RUN apt-get -o Acquire::Retries=4 update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev \
    libssl-dev libasound2-dev cmake pkg-config protobuf-compiler && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10001 builder && install -d -o builder -g builder /src
ENV CARGO_HOME=/home/builder/.cargo CARGO_NET_RETRY=5 CARGO_NET_GIT_FETCH_WITH_CLI=true \
    GIT_TERMINAL_PROMPT=0 RUSTUP_TOOLCHAIN=1.97.0
USER builder
WORKDIR /src
COPY --chown=builder:builder crates/ crates/
COPY --chown=builder:builder android-native/crates/grammers-mtsender/ android-native/crates/grammers-mtsender/
COPY --chown=builder:builder src-tauri/ src-tauri/
WORKDIR /src/src-tauri
RUN cargo fetch --locked --target x86_64-unknown-linux-gnu

FROM rust-deps AS native
# Bound peak memory on small runners while keeping the release build optimized.
ARG CARGO_BUILD_JOBS=3
ENV CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=32 \
    CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_INCREMENTAL=0
RUN --network=none --mount=type=cache,target=/src/src-tauri/target,uid=10001,gid=10001 \
    TAURI_CONFIG='{"build":{"frontendDist":"relay"}}' \
    cargo build --frozen --release --features tauri/custom-protocol,web-bridge --bin libreget && \
    cp target/release/libreget /tmp/libreget

FROM debian:trixie-slim AS runtime
RUN echo 'deb http://deb.debian.org/debian trixie-backports main' > /etc/apt/sources.list.d/backports.list && \
    apt-get -o Acquire::Retries=4 update && DEBIAN_FRONTEND=noninteractive apt-get -o Acquire::Retries=4 install -y --no-install-recommends \
    ca-certificates dbus-x11 libwebkit2gtk-4.1-0 libayatana-appindicator3-1 librsvg2-common libxdo3 libasound2t64 \
    xvfb x11-utils desktop-file-utils xdg-utils ffmpeg yt-dlp/trixie-backports gallery-dl/trixie-backports \
    fonts-dejavu-core fonts-liberation fonts-noto-color-emoji gstreamer1.0-libav gstreamer1.0-plugins-good && \
    rm -rf /var/lib/apt/lists/* && useradd --create-home --uid 10001 --shell /usr/sbin/nologin desktop && \
    install -d -o desktop -g desktop /home/desktop/Downloads /home/desktop/.local/share /home/desktop/.config && \
    chown desktop:desktop /home/desktop/.local && mkdir -p /app/bin && \
    ln -s /usr/bin/yt-dlp /usr/bin/ffmpeg /usr/bin/ffprobe /usr/bin/gallery-dl /app/bin/
COPY --from=ui-deps /usr/local/bin/node /usr/local/bin/node
ADD --checksum=sha256:26645e3c6ef8cf9fe1ecd99fbbc56c4e2571ee00d0e405bf042b8ceeed55659b https://files.pythonhosted.org/packages/96/5b/283da7401a1450e3da44781dc95c6877ffb66769094e4cccf2a3f5443a66/yt_dlp_ejs-0.9.0-py3-none-any.whl /tmp/ejs.whl
RUN --network=none python3 -m zipfile -e /tmp/ejs.whl /usr/local/lib/python3.13/dist-packages && rm /tmp/ejs.whl
FROM runtime AS web
ENV HOME=/home/desktop LANG=C.UTF-8 FLATPAK_ID=com.openselena.libreget \
    DISPLAY=:1 XDG_RUNTIME_DIR=/tmp/xdg GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
    LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1 PYTHONDONTWRITEBYTECODE=1 PYTHONUNBUFFERED=1
WORKDIR /opt/libreget
USER 10001:10001
COPY LICENSE ./
COPY docker/server.py docker/files.py ./
COPY --chmod=755 docker/start.sh /usr/local/bin/libreget-start
COPY --from=native /tmp/libreget /usr/local/bin/libreget
COPY --from=ui /src/build/ static/
EXPOSE 6080
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --start-interval=2s --retries=3 \
    CMD ["python3", "-I", "-c", "import http.client, os, sys; c = http.client.HTTPConnection('127.0.0.1', 6080, timeout=3); c.request('GET', '/api/health', headers={'Host':'127.0.0.1:' + os.getenv('LIBREGET_PORT', '17681')}); sys.exit(0 if c.getresponse().status == 200 and os.access('/home/desktop/Downloads', os.W_OK) else 1)"]
ENTRYPOINT ["/usr/local/bin/libreget-start"]
