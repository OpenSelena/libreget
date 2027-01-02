# LibreGet in a browser

This is a local, single-user deployment for Linux x86-64 containers. Start Docker with Compose v2 and use a recent Docker Engine (25 or later). Windows users can run the commands inside WSL with Docker available there.

From the repository root, run `docker compose up -d --build --wait` and open [http://127.0.0.1:17681/](http://127.0.0.1:17681/). Use the numeric address shown here. The server checks the host and origin against the configured port. The first build downloads the dependencies and compiles the UI and Rust app. Subsequent builds can reuse the local cache.

Once a public release image is available, set `LIBREGET_IMAGE=ghcr.io/openselena/libreget:latest` in the Compose `.env` file. To install or update, run `docker compose pull && docker compose up -d --no-build --wait` in the same project directory. This keeps the same volumes. Replace `latest` with a release tag to pin a version. Remove this variable before building from source again.

To run without Compose, replace `RELEASE_TAG` with the published tag. The example uses its own volumes.

```sh
docker run -d --name libreget-web --init --restart unless-stopped \
  --read-only --cap-drop ALL --security-opt no-new-privileges \
  --tmpfs /tmp:rw,nosuid,nodev,size=1g,mode=1777 --shm-size 512m \
  -p 127.0.0.1:17681:6080 \
  -v libreget-profile:/home/desktop \
  -v libreget-files:/home/desktop/Downloads \
  ghcr.io/openselena/libreget:RELEASE_TAG
```

## Files and settings

Compose creates two volumes. The `profile` volume stores settings, plugins, and history. The `downloads` volume holds the files shown under `/home/desktop/Downloads`. To put files directly in an existing host directory instead, set `LIBREGET_DOWNLOADS` to an absolute path **before the first start**. Changing the mount later does not move previously downloaded files.

On Linux with rootful Docker and no UID remapping, use a new dedicated directory. Run these commands as the host user with `setfacl` installed on an ACL-capable filesystem. The access ACL allows container UID 10001 to write. The default ACL gives both users access to newly created files and subfolders, including conversion outputs. Existing files are unaffected. If you already have an ignored `.env` file, edit its `LIBREGET_DOWNLOADS` value instead of appending one.

```sh
mkdir -m 700 -p "$HOME/Downloads/LibreGet"
setfacl -m "u:10001:rwx,d:u:10001:rwx,d:u:$(id -u):rwx,d:g::---,d:o::---" "$HOME/Downloads/LibreGet"
printf 'LIBREGET_DOWNLOADS=%s\n' "$HOME/Downloads/LibreGet" >> .env
```

Example `.env` for Docker running in WSL with the Windows downloads folder mounted under `/mnt/c`. Replace `YourName` and create the directory first. Use a Linux path instead on Linux. Leave out `LIBREGET_PORT` for the default port.

```dotenv
LIBREGET_DOWNLOADS=/mnt/c/Users/YourName/Downloads/LibreGet
LIBREGET_PORT=17681
```

The browser file picker can select files already in this folder, create subfolders, and import individual supported files up to 256 MiB into temporary storage. Temporary files share the 1 GiB RAM-backed scratch space and disappear when the container stops. For large inputs, use the mounted folder. Do not mount your entire home directory.

To retrieve files from the default Docker volume, open a completed download or browse its folder in the app. The browser previews supported media and saves supported documents and archives, including PDFs and ZIPs, as attachments. A bind mount makes the same files available directly on your host.

For tools such as Resize that accept an output directory, leaving “same folder” selected with temporary uploads creates a fresh `LibreGet-…` subfolder in Downloads for the batch. When input names share a stem, Resize separates the results into individual folders. For other batch tools, use distinct input names or process them separately. Choosing a specific output directory keeps that choice.

## Operation

- `docker compose ps` shows health. If startup fails, check `docker compose logs --tail 60 libreget` and the folder permissions.
- `docker compose stop` stops the app. `docker compose start` starts it again. The restart policy applies while Docker is running. On Windows, Docker or your WSL distribution must start before the container can start.
- After updating the checkout, run `docker compose up -d --build --wait` again. Wait for active transfers to finish first. `docker compose down` retains named volumes. Adding `--volumes` deletes the named volumes, including any files stored in them.

## Scope

The Svelte app runs in the browser. The original Rust application still uses a small internal Tauri webview on Xvfb. A private Unix socket carries commands and events between that webview and the HTTP service. There is no VNC or desktop streaming. Desktop builds leave this transport disabled.

Keep the port bound to loopback. Anyone with local access can use the same profile and downloads. There is no account boundary between tabs or local users. Do not publish this endpoint on a LAN, a public interface or a reverse proxy.

The browser supports the download queue, history, file selection, media previews, and the bundled plugins. Some desktop controls remain visible but require native windows, operating-system integration, browser accounts, or tools absent from the image. Custom downloader commands and application updates are unavailable over HTTP. The marketplace lists installed plugins even when the external registry is unavailable. LibreGet currently disables remote plugin installation and updates. The bridge keeps those operations disabled.

## Building and testing

- `VITE_LIBREGET_WEB=1 pnpm build` includes the browser transport. The Dockerfile builds the Tauri app with the Linux-only `web-bridge` feature and embeds only `src-tauri/relay/` in its webview.
- `python3 -m unittest discover -s docker` runs offline HTTP and file tests on Linux. `pnpm exec vitest run src/lib/web` tests the browser adapter.
- `docker build -t libreget-web:test .` followed by `bash docker/smoke.sh libreget-web:test 17689` checks a disposable instance with a fresh profile, including a real Tauri settings request.

On pull requests, the Docker workflow builds and tests the image without publishing it. When a maintainer publishes a GitHub Release, the workflow repeats the checks and pushes the image to `ghcr.io/<owner>/<repository>` with the release tag. Stable releases also update `latest`. The repository must allow GitHub Actions to write packages. Package visibility is managed separately on GitHub.
