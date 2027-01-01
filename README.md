<!--
Search keywords:
LibreGet is a free, open-source media downloader and utility toolbox for Windows, macOS, Linux, and Android.
online course downloader, youtube downloader, youtube music downloader, yt-dlp gui, instagram downloader,
instagram story downloader, reels downloader, x video downloader, twitter downloader, pinterest downloader,
pinterest board backup, tiktok downloader, reddit downloader, twitch vod downloader, bilibili downloader,
telegram downloader, torrent client, magnet downloader, subtitle downloader, whisper transcription,
text to speech, pdf tools, pdf repair, pdf to markdown, image compressor, video compressor, video to gif,
ctf tools, mcp server, nami archiver, tauri, rust, svelte.
-->

<p align="center">
  <img src="assets/readme/hero.webp" alt="LibreGet: grab a link, get the file. URL bar with Paste button, Windows, macOS, Linux, and Android icons, and the penguin mascot beside an orange download box." width="100%" />
</p>

<h1 align="center">LibreGet</h1>

<p align="center">
  <b>English</b>
  · <a href="README.ja.md">日本語</a>
  · <a href="README_pt_br.md">Português (BR)</a>
  · <a href="README.ru.md">Русский</a>
  · <a href="README_zh_CN.md">简体中文</a>
</p>

<p align="center">
  <b>Open-source download manager for YouTube, Instagram, X, Pinterest, TikTok, Bilibili, online courses, Telegram, torrents, and 1,800+ sites via yt-dlp.<br/>Save, transcribe, convert, and organize media offline on Windows, macOS, Linux, and Android.</b>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><img src="https://img.shields.io/github/v/release/OpenSelena/libreget?style=for-the-badge&label=release&color=F28500" alt="Latest release" /></a>
  <a href="https://github.com/OpenSelena/libreget/releases"><img src="https://img.shields.io/github/downloads/OpenSelena/libreget/total?style=for-the-badge&label=downloads&color=1E6FE8" alt="Total downloads" /></a>
  <a href="https://github.com/OpenSelena/libreget/stargazers"><img src="https://img.shields.io/github/stars/OpenSelena/libreget?style=for-the-badge&color=FFD426" alt="GitHub stars" /></a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2AA845?style=for-the-badge" alt="License GPL-3.0" /></a>
  <a href="https://t.me/OpenSelena"><img src="https://img.shields.io/badge/Telegram-channel-2CA5E0?style=for-the-badge&logo=telegram&logoColor=white" alt="Telegram channel" /></a>
  <a href="https://hosted.weblate.org/engage/libreget/"><img src="https://img.shields.io/weblate/progress/libreget?server=https%3A%2F%2Fhosted.weblate.org&style=for-the-badge&logo=weblate&logoColor=white" alt="Translation status" /></a>
</p>

<p align="center">
  <a href="https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm"><img src="assets/readme/badge-edge.svg" alt="Microsoft Edge Add-ons" /></a>
  <a href="https://addons.mozilla.org/firefox/addon/libreget/"><img src="assets/readme/badge-firefox.svg" alt="Firefox Add-ons" /></a>
</p>

<p align="center">
  <a href="#download-and-install"><img src="https://img.shields.io/badge/Download_LibreGet-v1.0.2-F28500?style=for-the-badge" alt="Download LibreGet" height="40" /></a>
  &nbsp;
  <a href="#tools-156-utilities-in-24-categories"><img src="https://img.shields.io/badge/See_the_156_tools-24_categories-3D5BF0?style=for-the-badge" alt="See the Tools section" height="40" /></a>
</p>

<p align="center">
  <a href="https://github.com/igect">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme/created-by-dark.svg" />
      <source media="(prefers-color-scheme: light)" srcset="assets/readme/created-by-light.svg" />
      <img src="assets/readme/created-by-light.svg" alt="Created by Igect" height="44" />
    </picture>
  </a>
</p>

---

## Contents

- [Overview](#overview)
- [Download and install](#download-and-install)
- [First download](#first-download)
- [Supported sources](#supported-sources)
- [Browser extension](#browser-extension)
- [Tools: 156 utilities in 24 categories](#tools-156-utilities-in-24-categories)
- [MCP server for AI agents](#mcp-server-for-ai-agents)
- [Embedded plugins](#embedded-plugins)
- [Other features](#other-features)
- [Privacy and limits](#privacy-and-limits)
- [Frequently asked questions](#frequently-asked-questions)
- [Command line](#command-line)
- [Build from source](#build-from-source)
- [Code signing policy](#code-signing-policy)
- [Credits](#credits)
- [Contributing and translations](#contributing-and-translations)

---

## Overview

LibreGet replaces separate download scripts, single-site web tools, and manual cookie exports with one desktop window. Paste a URL, inspect the title, thumbnail, and available formats, then start the download. The same app manages a resumable queue, archives profiles with Nami, downloads from Courses and Telegram, converts media offline, and runs 156 local utilities under Tools.

yt-dlp, FFmpeg, aria2, and gallery-dl are installed and updated from inside the app. On desktop, yt-dlp is checked against its SHA-256 hash before it runs.

<p align="center">
  <img src="assets/readme/home.webp" alt="LibreGet home screen with URL input box, Paste button, and sidebar navigation" width="900" />
</p>

<p align="center">
  <img src="assets/readme/workflow.png" alt="LibreGet workflow diagram: paste a link, detect the site and run a native extractor or yt-dlp, then save the file to your folder" width="100%" />
</p>

### Comparison

| | LibreGet | yt-dlp alone | Single-site web downloaders | Paid course downloaders |
|---|---|---|---|---|
| Sites | Native extractors for courses, Instagram, X, Pinterest, Bilibili, Telegram, and torrents, plus 1,800+ sites via yt-dlp | 1,800+ | One | One or two platforms |
| Setup | One installer or archive | Python, PATH, FFmpeg, flags | None | Installer and license key |
| Logged-in content | Browser cookies synced via the companion extension or `cookies.txt` | Manual `--cookies` export | Rarely | Sometimes |
| Queue | Resume, backoff retries, routing rules, followed channels, editable command | One command at a time | No | Varies |
| Extra utilities | 156 tools in 24 categories, Nami profile archiver, FFmpeg converter | Files only | Files, often re-encoded | Files only |
| Price and license | Free, GPL-3.0 | Free, Unlicense | Free with ads | Subscription |

If you prefer working in a terminal and want only raw files, yt-dlp alone or `libreget-cli` covers that workflow directly.

---

## Download and install

Download builds from the [latest release](https://github.com/OpenSelena/libreget/releases/latest). Desktop builds check for updates inside the app.

<table>
  <tr>
    <th align="left">System</th>
    <th align="left">Release files</th>
    <th align="left">Package manager</th>
  </tr>
  <tr>
    <td><b>Windows 10 / 11</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64-setup.exe"><code>LibreGet_1.0.2_x64-setup.exe</code></a> (installer)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/libreget_1.0.2_x64-portable.exe"><code>libreget_1.0.2_x64-portable.exe</code></a> (no install)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64_en-US.msi"><code>LibreGet_1.0.2_x64_en-US.msi</code></a> (MSI installer)</td>
    <td><code>winget install -e --id OpenSelena.LibreGet</code></td>
  </tr>
  <tr>
    <td><b>macOS 10.15+</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_aarch64.dmg"><code>LibreGet_1.0.2_aarch64.dmg</code></a> (Apple Silicon)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64.dmg"><code>LibreGet_1.0.2_x64.dmg</code></a> (Intel)</td>
    <td><code>brew install --cask OpenSelena/tap/libreget</code></td>
  </tr>
  <tr>
    <td><b>Linux</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_amd64.deb"><code>LibreGet_1.0.2_amd64.deb</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_arm64.deb"><code>LibreGet_1.0.2_arm64.deb</code></a> (Debian, Ubuntu)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet-1.0.2-1.x86_64.rpm"><code>LibreGet-1.0.2-1.x86_64.rpm</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet-1.0.2-1.aarch64.rpm"><code>LibreGet-1.0.2-1.aarch64.rpm</code></a> (Fedora, openSUSE, RHEL family)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_amd64.AppImage"><code>LibreGet_1.0.2_amd64.AppImage</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_aarch64.AppImage"><code>LibreGet_1.0.2_aarch64.AppImage</code></a></td>
    <td>AppImage updates via matching <code>.zsync</code> files</td>
  </tr>
  <tr>
    <td><b>Android 8.0+ (API 26+)</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-arm64-v8a.apk"><code>LibreGet_1.0.2_android-arm64-v8a.apk</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-x86_64.apk"><code>LibreGet_1.0.2_android-x86_64.apk</code></a></td>
    <td>Built natively with Jetpack Compose and Rust (<code>android-native/</code>)</td>
  </tr>
</table>

### First-launch warnings

Windows releases are currently unsigned while SignPath Foundation completes review of the `release-signing` policy. macOS builds are unsigned and unnotarized. Each OS shows a one-time warning on first launch.

**Windows.** In SmartScreen, click **More info**, then **Run anyway**.

**macOS.** If Gatekeeper blocks the app or reports it as damaged after moving it to Applications, run these two commands in Terminal:

```bash
xattr -cr /Applications/LibreGet.app
codesign --force --deep --sign - /Applications/LibreGet.app
```

Then open LibreGet normally.

**Linux AppImage on Debian 12+ or Ubuntu 24.04+.** These releases omit FUSE 2, which AppImage requires. Install it with `sudo apt install libfuse2`, run `./LibreGet_x.y.z_amd64.AppImage --appimage-extract-and-run`, or use the `.deb` package instead.

### Linux media plugins

LibreGet renders its desktop UI with WebKitGTK, which plays `<video>` and `<audio>` elements through GStreamer. Missing GStreamer plugins can abort the WebKitGTK web process when a media element opens. The `.deb` and `.rpm` packages pull dependencies automatically; for AppImage or minimal systems (such as Arch), install these packages once:

```bash
sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav   # Debian, Ubuntu
sudo dnf install gstreamer1-plugins-good gstreamer1-plugins-bad-free gstreamer1-plugin-libav   # Fedora
sudo pacman -S gst-plugins-good gst-plugins-bad gst-libav   # Arch
```

`gstreamer1.0-plugins-good` (`gst-plugins-good`) provides the audio sink WebKitGTK expects. The other two provide H.264 and AAC decoders.

### Portable mode

On Windows, create an empty file named `portable.txt` (or `.portable`) beside the executable and relaunch. Settings, the database, cookies, plugins, caches, yt-dlp, and FFmpeg move into a `data` folder next to the executable instead of `AppData`.

---

## First download

1. Launch LibreGet. Onboarding asks for your language and theme, then installs yt-dlp and FFmpeg. yt-dlp is verified by SHA-256 before execution.
2. Copy a supported URL, magnet link, or `.torrent` path.
3. Paste it into the Home input box. LibreGet detects the site, loads the title, thumbnail, and available formats, and starts the download when you press Enter.

The Downloads page reads speed, phase, and ETA directly from the active downloader. Interrupted downloads resume from partial files. Rate-limited hosts retry with backoff, and per-host concurrency adjusts when a site returns HTTP 429. When Python 3.10 or newer is installed on the machine, yt-dlp can run as a zipapp on it instead of unpacking the standalone binary each launch.

<p align="center">
  <img src="assets/readme/downloads.webp" alt="LibreGet Downloads page showing completed downloads across YouTube, Instagram, and Bilibili with resolution, file size, and status" width="900" />
</p>

### Global hotkeys

Copy a link anywhere and press **Ctrl+Shift+D** (**Cmd+Shift+D** on macOS) to start downloading from the clipboard. Press **Ctrl+Shift+M** to grab audio only (default binding `CmdOrCtrl+Shift+M`, disabled until you turn it on). A clip hotkey (`CmdOrCtrl+Shift+B`) is also available. All three shortcuts can be changed in **Settings > Downloads > Clipboard & hotkeys**.

---

## Supported sources

LibreGet uses native extractors for major platforms and delegates the rest to [yt-dlp](https://github.com/yt-dlp/yt-dlp) (1,800+ sites) and [gallery-dl](https://github.com/mikf/gallery-dl) (250+ image gallery sites).

<table>
  <tr>
    <th align="left" colspan="2">Category</th>
    <th align="left">Sites and formats</th>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="18" height="18" align="absmiddle" alt="Online courses" /></td>
    <td valign="middle"><b>Online courses</b></td>
    <td valign="middle">Hotmart, Udemy, Kiwify, and Skool through the embedded Courses plugin. Hotmart uses OIDC login (with <code>check_token</code> fallback). Udemy supports section selection, DRM count preview, VTT-to-SRT conversion, course resources, and resume trimming.</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="18" height="18" align="absmiddle" alt="Video and audio" /></td>
    <td valign="middle"><b>Video and audio</b></td>
    <td valign="middle">YouTube (videos, playlists, channels, live from start, chapters, SponsorBlock), Instagram, TikTok, X/Twitter, Reddit, Twitch (VODs, clips, live), Vimeo, Bluesky, Threads, Pinterest, Douyin, Xiaohongshu</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="18" height="18" align="absmiddle" alt="Bilibili" /></td>
    <td valign="middle"><b>Bilibili (signed in)</b></td>
    <td valign="middle">4K, HDR, Dolby Vision, Hi-Res lossless, and Dolby Atmos depending on your subscription. Danmaku in XML, ASS, or JSON, NFO files for Kodi and Jellyfin, custom naming templates, and 14 URL kinds (video, bangumi, cheese courses, space, favorites, collection, series, popular week, watch later, history, festival).</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="18" height="18" align="absmiddle" alt="Image galleries" /></td>
    <td valign="middle"><b>Image galleries</b></td>
    <td valign="middle">Galleries and profiles from 250+ sites via gallery-dl (DeviantArt, Pixiv, ArtStation, Flickr, Tumblr, Imgur, Kemono, and more)</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/stack.svg?color=%23FFB340" width="18" height="18" align="absmiddle" alt="Bulk and Nami" /></td>
    <td valign="middle"><b>Bulk and Nami</b></td>
    <td valign="middle">Paste multiple URLs or load a <code>.txt</code> file. The built-in Nami archiver handles profile and bulk downloads across supported platforms (including Instagram, TikTok, X, and Facebook) with checkpoints, filters, cookies, and archive deduplication.</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="18" height="18" align="absmiddle" alt="Files and transfer" /></td>
    <td valign="middle"><b>Files and transfer</b></td>
    <td valign="middle"><code>.torrent</code> files and magnet links via <code>librqbit</code>, direct HTTP files, HLS and DASH manifests, and peer-to-peer file transfer between two LibreGet installs using a word code</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="18" height="18" align="absmiddle" alt="Telegram" /></td>
    <td valign="middle"><b>Telegram</b></td>
    <td valign="middle">Photos, videos, files, and audio from channels and groups you belong to, saved into <code>{download_dir}/LibreGram/{channel_name}/</code> through the embedded Telegram plugin</td>
  </tr>
</table>

Reusable settings include default quality, audio-only format (MP3, M4A, Opus, FLAC, or WAV), subtitle languages and format (SRT, VTT, ASS, embedded or sidecar), thumbnail and metadata embedding, filename template, organize by platform, skip existing files, split by chapters, speed limit, concurrent downloads, and proxy. Rules route matching channels or hosts to a chosen folder and quality. Followed channels check for new uploads in the background and can download them automatically.

<p align="center">
  <img src="assets/readme/settings.webp" alt="LibreGet settings sidebar with Appearance, Typography, Downloads, Network, Cookies, Channels, AI, Plugins, and Advanced, showing Downloads subsections" width="900" />
</p>

---

## Browser extension

The companion extension is maintained at [OpenSelena/libreget-extension](https://github.com/OpenSelena/libreget-extension). It recognizes supported pages (YouTube, Instagram, TikTok, X, Reddit, Twitch, Pinterest, Bluesky, Telegram, Vimeo, Udemy, Hotmart, Bilibili, SoundCloud) and sends them to LibreGet on click or with **Alt+O**. On other sites, it detects MP4, HLS, DASH, WebM, and audio streams in network traffic and lists them in its popup.

When sending a link, the extension forwards your cookies and referer so LibreGet can fetch logged-in content such as Instagram stories, paid courses, or members-only videos. Cookies are grouped by registrable domain (so `.com.br` sites do not collide). The popup includes a **Force H.264** switch for YouTube.

Optional **Deep search** hooks the page video player APIs to catch playlists that do not appear as standard network requests; it requests host permissions only when enabled. The sniffer estimates HLS stream sizes, pairs separate video and audio tracks, inspects leading bytes to avoid saving HTML error pages as media, lets you edit capture rules, and offers an optional installed-extensions backup behind the `management` permission.

<p align="center">
  <img src="assets/readme/extension.png" alt="Illustration of the browser extension sending cookies locally from a browser window to the LibreGet desktop app" width="100%" />
</p>

### Store installs (Edge and Firefox)

- <img src="assets/readme/icon-edge.svg" width="18" height="18" align="absmiddle" alt="Microsoft Edge" /> **Microsoft Edge**: install from [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm).
- <img src="assets/readme/icon-firefox.svg" width="18" height="18" align="absmiddle" alt="Firefox" /> **Firefox**: install from [Mozilla Add-ons (AMO)](https://addons.mozilla.org/firefox/addon/libreget/).

Launch LibreGet, open **Settings > Plugins > Browser extension**, and click **Pair extension**.

### Chrome, Brave, and other Chromium browsers

There is no Chrome Web Store listing yet. Install from the standalone release archive:

1. In LibreGet, open **Settings > Plugins > Browser extension** and click **Download latest** next to Chrome / Brave, or open [OpenSelena/libreget-extension releases](https://github.com/OpenSelena/libreget-extension/releases/latest) directly.
2. Download and unzip `libreget-chrome-extension.zip` (Firefox temporary testing can use `libreget-firefox-extension.zip` via `about:debugging#/runtime/this-firefox` > **Load Temporary Add-on**).
3. Open `chrome://extensions` in Chrome, Brave, or another Chromium browser.
4. Enable **Developer mode** in the top-right corner.
5. Click **Load unpacked** and select the unzipped folder.
6. Back in LibreGet, go to **Settings > Plugins > Browser extension** and click **Pair extension**.

Cookies captured by the extension appear under **Settings > Cookies**, where Courses and the Instagram, X, and Pinterest tools reuse them. Safari is not supported.

### Manual pairing and closed-app fallback

If **Pair extension** expires, open the extension options page (right-click the icon > Options). In LibreGet, open **Manual pairing**, reveal and copy the **Pairing token**, and paste it into the options page. The local bridge listens on `127.0.0.1` ports `47720` to `47729` with a per-install token.

If LibreGet is closed when you click the extension, it falls back to the `libreget://` URL scheme. That queues the link without cookies.

---

## Tools: 156 utilities in 24 categories

Every tile in Tools maps to an isolated Rust command (JSON in, JSON out), defined in [`src/lib/tools/catalog.ts`](src/lib/tools/catalog.ts): **127 ready**, **27 beta**, and **2 planned**. The hub search matches English and Portuguese keywords (searching `legenda` finds subtitle tools) and includes a platform filter. Windows-only tools are labeled on the tile and restricted on other operating systems.

<p align="center">
  <img src="assets/readme/illustration-tools.png" alt="Penguin mascot opening a toolbox filled with icons for audio, subtitles, PDF, images, files, automation, phone, AI, and analysis tools" width="900" />
</p>

<p align="center">
  <img src="assets/readme/tools.webp" alt="LibreGet Tools hub showing 24 categories with uniform vector icons: YouTube, Speech and subtitles, Video editing, Audio, Instagram, X, Reddit, Pinterest, Twitch, Bilibili, Spotify, Music, LinkedIn, Games, PDF, Documents, Images, System, Files, Downloads, Automation, Phone, AI, and CTF and analysis" width="900" />
</p>

Status labels: no label means ready, *beta* means working but not tested across all account types or environments, *planned* means the tile is visible as a placeholder and does nothing yet.

<table>
  <tr>
    <td><img src="assets/readme/tools-instagram.webp" alt="Instagram tools: download post, bulk download, reel audio, stories, highlights, story viewers, profile viewer, HD avatar, profile download, unfollowers, fans, mutuals, who unfollowed, ghost followers, whitelist, data export, analytics, compare profiles, hashtag explorer, comments, likers, giveaway picker, publish, and schedule" /></td>
    <td><img src="assets/readme/tools-x.webp" alt="X / Twitter tools: download post, unroll thread, post to image, profile X-ray, profile media, advanced search, export bookmarks, who does not follow back, X archive, and Grok" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-pinterest.webp" alt="Pinterest tools: download pin, board backup, profile backup, search without AI or ads, similar pins, find the source, duplicates, color palette, offline gallery, and keyword ideas" /></td>
    <td><img src="assets/readme/tools-pdf.webp" alt="PDF tools: merge, split, compress, convert, OCR, repair, password and permissions, watermark and numbering, crop margins, table of contents, check redaction, safe PDF, and PDF to Markdown" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-linkedin.webp" alt="LinkedIn tools: data overview, connections, messages, and profile score, all parsed offline from the official export" /></td>
    <td><img src="assets/readme/tools-ctf.webp" alt="CTF and analysis tools: hash and HMAC, what is this file, classic ciphers, XOR, encodings, and frequency analysis" /></td>
  </tr>
</table>

### <img src="https://cdn.simpleicons.org/youtube/FF0000" width="20" height="20" align="absmiddle" alt="YouTube" /> YouTube (11)

- **Download video.** Paste a link and pick quality, format, and subtitles using the Home engine.
- **Metadata.** Save info, description, and thumbnail without the video.
- **Thumbnails.** Browse cover images and save at any available resolution.
- **Subtitles.** Download subtitles or merge two languages into one bilingual file.
- **Comments and chapters.** Fetch comments or chapter markers, filter them, and export JSON or CSV.
- **Live chat.** Save stream chat replay as JSON or CSV.
- **Subtitle workshop.** Edit, translate, and re-time SRT, VTT, and ASS files with a waveform, two-point sync, find and replace, auto-fix, and AI grammar/translation.
- **SponsorBlock.** Inspect sponsor, intro, and outro segments and copy the yt-dlp flags to skip them.
- **Dislikes.** Fetch likes, dislikes, and ratings from Return YouTube Dislike.
- **Real thumbnail.** Inspect CDN frames at 25%, 50%, and 75% instead of the uploaded cover.
- **Force H.264.** Guide for the browser extension switch that keeps YouTube on H.264 instead of VP9 or AV1.

### <img src="https://api.iconify.design/ph/waveform.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="Speech and subtitles" /> Speech and subtitles (8)

- **Transcribe.** Convert audio or video to subtitles offline with whisper.cpp. Models download on demand, with Metal acceleration on macOS.
- **Text to speech.** Generate speech using Microsoft Edge voices with a synced subtitle file.
- **Translate subtitles.** Translate an SRT file with your AI provider or a LibreTranslate server while keeping timings.
- **Dub from subtitles.** Create a timed voice track from an SRT and optionally replace the video audio. *beta*
- **Clone a voice**, **Design a voice**, and **Isolate vocals.** Connect to a local VoiceStudio instance. *beta*
- **Dictation.** Press a global hotkey, speak, and type whisper output at the cursor. *beta*

### <img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="20" height="20" align="absmiddle" alt="Video editing" /> Video editing (14)

- **Cut a clip.** Trim a section from a local video file and send the output to the Downloads queue.
- **Convert.** Change container, codec, or resolution, or compress through the Convert plugin.
- **Compress to a size.** Target a file size (such as 10 MB or 25 MB) with two-pass encoding.
- **Video to GIF.** Export a clip as a palette-optimized GIF or animated WebP.
- **Cut silence.** Detect silent sections and trim picture and audio together.
- **Convert subtitles.** Convert between SRT, VTT, and ASS, or burn subtitles into video.
- **Resync subtitles.** Shift, stretch for another frame rate, or align with two anchor points.
- **Restore video.** Apply FFmpeg deflicker, denoise, and deband filters.
- **Stabilize video.** Run two-pass vidstab stabilization.
- **Photo to sticker.** Format a photo or clip for WhatsApp or Telegram sticker limits.
- **Auto captions** and **Text to speech.** Shortcuts to the Speech and subtitles tools.
- **Record screen.** Capture screen and system audio with FFmpeg and a replay buffer. *beta*
- **Timeline editor.** Placeholder tile. *planned*

### <img src="https://api.iconify.design/ph/speaker-high.svg?color=%23F0405A" width="20" height="20" align="absmiddle" alt="Audio" /> Audio (2)

- **Normalize loudness.** Two-pass EBU R128 loudness normalization.
- **Remove noise.** Reduce hiss, fan, and room noise locally with RNNoise.

### <img src="https://cdn.simpleicons.org/instagram/E4405F" width="20" height="20" align="absmiddle" alt="Instagram" /> Instagram (24)

Runs with your Instagram session captured by the browser extension. Reads are paced, and write actions stop when a rate limit appears.

- **Download post.** Save a photo, video, reel, IGTV video, or carousel.
- **Download many links.** Batch download from pasted URLs or a `.txt` file.
- **Reel audio.** Save audio only as M4A or MP3.
- **Stories.** Download stories, including close friends, without marking them as seen.
- **Highlights.** Download one highlight or all highlights from a profile.
- **Who viewed my story.** List and export viewers for active stories.
- **Profile viewer.** View bio, counts, HD avatar, and follow-back status.
- **Profile picture in HD.** Save a full-resolution profile picture.
- **Download a profile.** Save posts, reels, tagged, or saved media with a configurable limit.
- **Who doesn't follow back.** Compare followers and following, protect accounts with a whitelist, and unfollow at a paced rate.
- **Fans.** List followers you do not follow back, with an option to remove them.
- **Mutuals.** List accounts that follow each other.
- **Who unfollowed me.** Compare saved snapshots to see gained and lost followers.
- **Ghost followers.** Rank followers by likes and comments.
- **Whitelist.** Keep accounts excluded from unfollow suggestions.
- **Data export.** Read Meta's "Download your information" zip offline (pending requests, close friends, blocked accounts).
- **Profile analytics.** View engagement rate, posting cadence, best times, hashtags, and top posts for public profiles.
- **Compare profiles.** Compare up to six profiles side by side.
- **Hashtag explorer.** Inspect post counts, recent/top posts, and related hashtags, with download support.
- **Export comments.** Export a post's comments to CSV with filtering.
- **Who liked.** List and export accounts that liked a post.
- **Giveaway picker.** Pick winners from comments with rules for mentions, keywords, and one entry per user.
- **Publish.** Upload a photo, carousel, reel, video, or story via session or Graph API. *beta*
- **Schedule posts.** Queue posts for scheduled times while LibreGet stays open. *beta*

### <picture><source media="(prefers-color-scheme: dark)" srcset="https://cdn.simpleicons.org/x/FFFFFF" /><img src="https://cdn.simpleicons.org/x/000000" width="20" height="20" align="absmiddle" alt="X" /></picture> X / Twitter (10)

Public data uses the FxTwitter API without login. Private data (bookmarks, follow lists, and Grok on X) uses your X session from the cookie manager.

- **Download post.** Save videos, images, and GIFs from a post.
- **Unroll thread.** Combine a thread onto one page and export Markdown, HTML, or text.
- **Post to image.** Render a post as a PNG image.
- **Profile X-ray.** Analyze engagement, posting times, top posts, and hashtags.
- **Profile media.** Download photos and videos from a profile in original quality.
- **Advanced search.** Build operator queries, check trends, and export results.
- **Export bookmarks.** Export bookmarks and folders to JSON, CSV, Markdown, or HTML. *beta*
- **Who doesn't follow back.** Compare following against followers with whitelist support. *beta*
- **Your X archive.** Parse the official data zip offline (stats, top posts, likes, follow lists).
- **Grok.** Query Grok with live X search or summarize threads through the xAI API or your X session. *beta*

### <img src="https://cdn.simpleicons.org/reddit/FF4500" width="20" height="20" align="absmiddle" alt="Reddit" /> Reddit (3)

- **Download post.** Save v.redd.it video with audio, galleries, single images, and external links.
- **Archive thread.** Save a post and comments as Markdown, HTML, and raw JSON.
- **Read my data export.** Summarize the official Reddit data zip offline.

### <img src="https://cdn.simpleicons.org/pinterest/E60023" width="20" height="20" align="absmiddle" alt="Pinterest" /> Pinterest (10)

Public pins and boards work without login. Cookies are required only for secret boards and unsaving pins.

- **Download pin.** Save original images, MP4 videos, GIFs, carousels, or story pages.
- **Board backup.** Save a board or section with originals, videos, CSV/JSON metadata, and incremental sync.
- **Profile backup.** Back up public boards into separate folders plus created pins.
- **Search without AI or ads.** Filter out AI-labeled images, promoted pins, and videos before downloading.
- **Similar pins.** Browse, filter, and download "More like this" results.
- **Find the source.** Inspect destination links, creator info, dead-link checks, Wayback Machine lookups, and reverse image search links.
- **Duplicates in a board.** Detect identical and near-identical pins with optional unsaving.
- **Color palette.** Extract palettes as hex, CSS, or JSON.
- **Offline gallery, PDF, CSV.** Export a board as searchable HTML, a PDF moodboard, or CSV.
- **Keyword ideas.** Pull search suggestions, refinements, and common terms from top pins.

### <img src="https://cdn.simpleicons.org/twitch/9146FF" width="20" height="20" align="absmiddle" alt="Twitch" /> Twitch (2)

- **Emote pack.** Download channel emotes and badges from Twitch, BTTV, FFZ, and 7TV grouped by provider.
- **VOD chat.** Export VOD or clip chat replay as JSON, CSV, and subtitles with activity peaks marked.

### <img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="20" height="20" align="absmiddle" alt="Bilibili" /> Bilibili (2)

Video downloads live on the Home screen. These two tools handle danmaku comments.

- **Danmaku export.** Save danmaku as XML, ASS, or JSON without downloading the video.
- **Burn danmaku.** Render comments onto a local clip and export an MP4.

### <img src="https://cdn.simpleicons.org/spotify/1DB954" width="20" height="20" align="absmiddle" alt="Spotify" /> Spotify (2)

- **Themes and colors.** Apply Spicetify themes to the Spotify desktop client. *beta*
- **Extensions.** Install Spicetify extensions and Marketplace custom apps. *beta*

### <img src="https://api.iconify.design/ph/music-notes.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="Music" /> Music (3)

- **Playlist to M3U.** Match an exported playlist against local audio files and write `.m3u8` and `.pls`.
- **Synced lyrics.** Fetch lyrics from LRCLIB and save `.lrc` files beside each track.
- **Spotify history.** Inspect your full Spotify data export offline.

### <img src="https://api.iconify.design/simple-icons/linkedin.svg?color=%232E8CE6" width="20" height="20" align="absmiddle" alt="LinkedIn" /> LinkedIn (4)

Parses the official LinkedIn data export archive locally without logging in.

- **Data overview.** Summarize connections, messages, posts, and ad targeting entries.
- **Connections.** Filter, group, and export your connections list.
- **Messages.** Browse conversations and export them to local files.
- **Profile score.** Check profile completeness offline.

### <img src="https://api.iconify.design/ph/game-controller.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="Games" /> Games (3)

- **Switch album.** Import screenshots and clips from a Nintendo Switch SD card, named by game and date.
- **Clip organizer.** Sort Game Bar, ShadowPlay, OBS, and Steam captures into folders by game.
- **Runs on Linux?** Check ProtonDB compatibility tiers for one game or your Steam library.

### <img src="https://api.iconify.design/ph/file-pdf.svg?color=%23F04850" width="20" height="20" align="absmiddle" alt="PDF" /> PDF (13)

- **Merge.** Combine multiple PDFs in custom order.
- **Split.** Extract pages or split a PDF into separate files.
- **Compress.** Reduce PDF file size.
- **Convert.** Convert PDFs to images or Word and back.
- **OCR.** Add searchable text to scanned PDFs. *beta*
- **Repair PDF.** Rebuild PDFs with broken xref tables, truncated downloads, or leading garbage bytes.
- **Password and permissions.** Encrypt with AES-128 or decrypt a PDF you can open.
- **Watermark and numbering.** Add text watermarks or Bates numbering.
- **Crop margins.** Trim white margins automatically or manually.
- **Table of contents.** Read existing bookmarks or add an outline.
- **Check redaction.** Detect text left behind beneath redaction rectangles.
- **Safe PDF.** Rasterize pages to strip scripts and forms.
- **PDF to Markdown.** Export structured Markdown with headings, lists, and tables.

### <img src="https://api.iconify.design/ph/file-text.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="Documents" /> Documents (5)

- **SlideShare to PDF.** Download SlideShare slides and combine them into one PDF.
- **Google Docs export.** Export public Docs, Slides, and Sheets as PDF, DOCX, PPTX, or XLSX.
- **Calameo pages.** Save Calameo pages as SVG or JPG. *beta*
- **Image galleries.** Download galleries and profiles from 250+ sites via gallery-dl.
- **Scribd.** Placeholder tile. *planned*

### <img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="20" height="20" align="absmiddle" alt="Images" /> Images (9)

- **Upscale.** Run Real-ESRGAN on a Vulkan GPU at 2x, 3x, or 4x. *beta*
- **Resize images.** Batch resize by width, height, fit, or percent with optional format conversion.
- **Compress to a size.** Search for the highest quality fitting a target KB limit.
- **Metadata and GPS.** Inspect and strip EXIF, camera, and location metadata without re-encoding pixels.
- **Duplicate photos.** Detect recompressed, resized, or cropped duplicates using perceptual hashing.
- **Stitch screenshots.** Merge overlapping scrolled screenshots into one image.
- **Icon pack.** Generate `favicon.ico`, web PNGs, `apple-touch-icon`, and macOS `.icns` from one image.
- **Spritesheet.** Slice sheets into frames, pack frames with an atlas, or batch resize.
- **OCR.** Extract text from images and slides. *beta*

### <img src="https://api.iconify.design/ph/broom.svg?color=%231A9EB5" width="20" height="20" align="absmiddle" alt="System" /> System (10, Windows-only tools noted)

- **Clean caches.** Scan temp files, logs, and app caches per OS and review before deleting.
- **Disk analyzer.** Inspect storage with a treemap and largest-files list, with send-to-trash support.
- **Block ads by hosts.** Manage a dedicated hosts block for ad and telemetry domains without modifying your own lines.
- **Startup manager.** List and toggle startup items. *beta*
- **Uninstaller.** Remove apps and leftover files. *beta*
- **Privacy shield.** Adjust Windows telemetry, ad ID, and tracking settings. Windows only. *beta*
- **Harden Windows.** Toggle reversible hardentools security settings (macros, AutoRun, script host, UAC, Defender). Windows only. *beta*
- **Debloat Windows.** Remove preinstalled Windows Store apps. Windows only. *beta*
- **Registry cleaner.** Scan orphaned entries and write a `.reg` backup before removal. Windows only. *beta*
- **Software updater.** Update programs in bulk through winget, Chocolatey, and Scoop. Windows only. *beta*

### <img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="20" height="20" align="absmiddle" alt="Files" /> Files (5)

- **Duplicates.** Find byte-identical files by hash.
- **Bulk rename.** Preview regex, counter, and case renames before applying.
- **Secure delete.** Overwrite file data before unlinking.
- **Find files.** Search via Everything on Windows, Spotlight on macOS, or fd on Linux.
- **Keep awake.** Prevent system sleep during long tasks.

### <img src="https://api.iconify.design/ph/cloud-arrow-down.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="Downloads" /> Downloads (2)

- **Accelerated download.** Download large files with up to 16 connections, resume, and checksums via aria2.
- **HLS / DASH manifest.** Save `.m3u8` or `.mpd` streams to MP4 with FFmpeg, custom Referer, and cookies.

### <img src="https://api.iconify.design/ph/cursor-click.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="Automation" /> Automation (1)

- **Auto clicker.** Automated clicking with configurable speed, global hotkey, limits, and random intervals. *beta*

### <img src="https://api.iconify.design/ph/device-mobile.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="Phone" /> Phone (1)

- **Send to phone.** Send files, links, and text to a paired KDE Connect device.

### <img src="https://api.iconify.design/ph/sparkle.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="AI" /> AI (6)

- **Compare prices.** Compare LLM pricing across providers using LiteLLM and models.dev data.
- **AI spending.** Track local AI spending by day, model, and task.
- **Local models (Ollama).** List, pull, and delete local Ollama models.
- **Humanize text.** Rewrite drafts using your configured AI provider. *beta*
- **API keys.** Store keys and accounts locally, test connections, check balances (OpenRouter, DeepSeek, SiliconFlow, New API), and export configs to Claude Code, Codex, Cherry Studio, opencode, or `.env`.
- **MCP server.** Expose 37 LibreGet tools over the Model Context Protocol on the local bridge behind a dedicated MCP token (separate from the extension pairing token). See [MCP server for AI agents](#mcp-server-for-ai-agents). *beta*

### <img src="https://api.iconify.design/ph/sword.svg?color=%238B949E" width="20" height="20" align="absmiddle" alt="CTF and analysis" /> CTF and analysis (6)

Offline utilities for hash checks, file inspection, and classic cipher puzzles.

- **Hash and HMAC.** Compute MD5, SHA digests, CRC-32, and HMAC for text or files, and identify unknown hash formats.
- **What is this file.** Inspect magic bytes, readable strings, entropy, and trailing embedded data.
- **Classic ciphers.** Encode, decode, or brute-force Caesar, ROT13, Atbash, Vigenere, and Rail Fence ciphers.
- **XOR.** Apply or recover single-byte and repeating XOR keys.
- **Encodings.** Convert and detect base64, base32, hex, URL, HTML entities, binary, and morse.
- **Frequency analysis.** Compute character histograms, entropy, and index of coincidence.

AI tools use the provider configured in **Settings > AI** (OpenAI, Anthropic, or any OpenAI-compatible local endpoint such as Ollama or LM Studio). API keys stay on disk and are not logged.

---

## MCP server for AI agents

<p align="center">
  <img src="assets/readme/illustration-agents.png" alt="Penguin mascot at a terminal exchanging files and links with a small robot" width="900" />
</p>

Enable the MCP server under **Tools > AI > MCP server**. LibreGet exposes **37 tools** over Streamable HTTP JSON-RPC (`POST /mcp`) on the local bridge (`127.0.0.1:47720` to `47729`), protected by a dedicated MCP token separate from the browser extension pairing token (the endpoint rejects the pairing token). Copy the MCP token or generated client configuration from **Tools > AI > MCP server**. *beta*

Exposed tools cover:
- Download queue: `download_url`, `download_enqueue`, `downloads_queue`, `download_status`, `download_cancel`, `download_pause`, `download_resume`, `aria2_download`, `gallery_download`
- YouTube, X, and Instagram: `youtube_sponsorblock`, `youtube_dislikes`, `x_post`, `x_thread`, `x_profile`, `x_search`, `x_trends`, `instagram_profile`
- PDF, images, and speech: `pdf_info`, `pdf_merge`, `pdf_split`, `pdf_text`, `pdf_render`, `pdf_sanitize`, `tts_speak`, `transcribe`, `image_resize`, `ocr`
- Files and system: `find_duplicates`, `file_search`, `disk_volumes`, `disk_scan`, `clean_scan`, `startup_items`, `installed_apps`
- AI: `ai_prices`, `ai_keys`, `humanize`

The settings page outputs ready-to-paste config snippets for Claude Code, Claude Desktop, Cursor, VS Code, Goose, and Codex.

---

## Embedded plugins

The three core plugins live in `src-tauri/plugins/` and compile directly into the desktop binary, avoiding external download and ABI mismatch errors. Marketplace lists each plugin's version, author, description, enable toggle, and permissions.

<p align="center">
  <img src="assets/readme/marketplace.webp" alt="LibreGet Marketplace listing Media Converter v1.0.3, Course Downloader v1.4.1, and Telegram Downloader v1.2.1 with author, description, enable switches, and Uninstall buttons" width="900" />
</p>

### <img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="Courses" /> Courses (`v1.4.1`)

Supports **Hotmart**, **Udemy**, **Kiwify**, and **Skool**. Sign in through the in-app webview, extension cookies, or credentials where supported. Hotmart supports OIDC login (with `check_token` fallback) and lists free products, club-only access, and external links. Udemy displays the outline for section selection and DRM lecture counts before starting, converts VTT captions to SRT, checks HLS for higher resolutions, trims trailing zero bytes before resuming partial files, and downloads course resources. DRM-protected lectures are skipped and reported.

### <img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="20" height="20" align="absmiddle" alt="Telegram" /> Telegram (`v1.2.1`)

Sign in with a QR code or phone number. Browse joined channels and groups, filter by photo, video, document, or audio, search files, and download individual items or batches with progress tracking. Files save to `{download_dir}/LibreGram/{channel_name}/`.

### <img src="https://api.iconify.design/ph/arrows-clockwise.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="Convert" /> Convert (`v1.0.3`)

Offline FFmpeg conversion for video and audio (container, codec, resolution, bitrate, and compression) with GPU hardware acceleration when supported by the system.

---

## Other features

- Command palette (**Ctrl+K** or **Cmd+K**) to jump to any page, setting, or tool.
- Clipboard detection toast that offers to queue copied links.
- Cookie manager organized by domain, populated by the extension or `cookies.txt` import, with per-domain testing.
- URL transcript summaries under **Settings > AI** using short, balanced, or detailed output in a chosen language.
- Peer-to-peer file transfer via a word code between two LibreGet installs.
- System tray icon, launch at login, start minimized, and prevent sleep during active downloads.
- Editable yt-dlp command history on completed and failed downloads.
- 14 themes (`dark`, `light`, 4 Catppuccin flavors, `one-dark-pro`, `dracula`, 3 NyxVamp variants, and 3 E-ink variants), plus `system`.
- 12 languages: English, Portuguese, Spanish, French, Italian, Greek, Russian, Japanese, Persian, Lao, Simplified Chinese, and Traditional Chinese.
- Desktop builds for Windows (x64), macOS (Apple Silicon and Intel), and Linux (x86_64 and ARM64), plus native Android APKs (`arm64-v8a` and `x86_64`).

---

## Privacy and limits

<p align="center">
  <img src="assets/readme/illustration-privacy.png" alt="Penguin mascot holding a laptop with the LibreGet icon and a green padlock inside a shield" width="700" />
</p>

Processing happens on your machine. LibreGet requires no account, runs no relay server for your downloads, and sends no telemetry on what you download. Cookies and API keys stay in your local profile. Outbound requests go only to sites you request, GitHub for update checks and managed tool downloads, and the AI provider you configure when running an AI feature.

LibreGet downloads content your own logged-in session can already access. It does not bypass DRM, break paywalls, or share credentials; DRM-protected lectures are skipped and reported. You are responsible for respecting copyright and each platform's terms of service. See **About > Terms & ethics** in the app.

---

## Frequently asked questions

**Is LibreGet free?**
Yes. It is licensed under GPL-3.0 with no paid tier, ads, or required account.

**Is LibreGet only a yt-dlp GUI?**
No. yt-dlp handles the long tail of 1,800+ sites, and LibreGet downloads, verifies, and updates it. LibreGet adds native extractors, Nami profile archiving, a resumable queue, 156 utilities under Tools, and embedded Courses, Telegram, and Convert plugins.

**Can it download Udemy or Hotmart courses I bought?**
Yes. The embedded Courses plugin supports Hotmart, Udemy, Kiwify, and Skool. Sign in through the app, choose the course (and sections on Udemy), and download lectures and attachments. DRM-protected lectures are skipped and reported.

**Can it download Instagram stories, close friends, or highlights?**
Yes, using your session captured by the browser extension. Stories are downloaded without marking them as seen.

**Can it download X videos, threads, or profile media?**
Yes. Public posts need no login. Bookmarks, follow lists, and Grok on X require your X session.

**Can it back up a Pinterest board in original quality?**
Yes, including videos, sections, secret boards with cookies, and incremental sync.

**Does it resume interrupted downloads?**
Yes. Partial files stay on disk and resume, and rate-limited requests retry with backoff.

**Which output formats are supported?**
Video: MP4, MKV, or WebM. Audio: MP3, M4A, Opus, FLAC, or WAV. Subtitles: SRT, VTT, or ASS (embedded or sidecar).

**Does it need Python, Node, or a terminal?**
No. Install and launch the app. The only terminal step is clearing macOS Gatekeeper quarantine on first launch.

**Is there an Android app?**
Yes. Releases include `LibreGet_x.y.z_android-arm64-v8a.apk` and `LibreGet_x.y.z_android-x86_64.apk` for Android 8.0+ (API 26+).

**Can an AI agent control LibreGet?**
Yes. Enable the MCP server under **Tools > AI > MCP server** to expose 37 tools over `POST /mcp` to Claude Code, Claude Desktop, Cursor, VS Code, Goose, and Codex.

**Can it transcribe video offline?**
Yes. **Tools > Speech and subtitles > Transcribe** runs whisper.cpp locally. Models download on demand.

**Can it run from a USB drive?**
Yes, on Windows, by placing an empty `portable.txt` file beside the executable.

**Which Linux package should I pick?**
Debian and Ubuntu: `.deb`. Fedora, openSUSE, and RHEL family: `.rpm`. Other distributions: `.AppImage`. Both `x86_64` and `ARM64` builds are published. LibreGet is not on Flathub.

---

## Command line

`libreget-cli` ships in every release for Windows (`x86_64-pc-windows-msvc`), macOS (`aarch64-apple-darwin`, `x86_64-apple-darwin`), and Linux (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`). Grab `libreget-cli-<version>-<target>` from the [latest release](https://github.com/OpenSelena/libreget/releases/latest).

```bash
libreget-cli info <url>                                # title, formats, and size
libreget-cli download <url> -q 1080 -o ~/Videos
libreget-cli download <url> --audio-only --subs en,pt
libreget-cli batch links.txt -m 3                      # one URL per line, 3 concurrent
libreget-cli search "rust async" -n 20 --json          # YouTube/SoundCloud search (NDJSON)
libreget-cli archive <url> --dest ~/Archive --max-gb 5 # resumable channel/playlist/seed archive
libreget-cli import-cookies cookies.txt                # Netscape format
```

Global flags: `--json` and `--proxy <url>`.

For Instagram, use a post link such as `https://www.instagram.com/p/SHORTCODE/` or an individual Story link such as `https://www.instagram.com/stories/USERNAME/NUMERIC_ID/`. Stories require an account with access, imported as the default account. Missing, expired or ambiguous Stories fail without downloading the account feed. Direct Instagram downloads do not support `--audio-only`.

Run `libreget-cli --json info URL` to check the media type before downloading. Photos report `Photo`. Carousels report `Carousel` and the number of items in `format_count`. The final `--json download` record lists the ordered `file_paths` for a carousel and keeps `file_path` for the last item. Both commands return the verified `story_id` as a decimal string for an individual Story.

---

## Build from source

To build LibreGet locally, install [Rust](https://rustup.rs/) (pinned to `1.97.0` in [`rust-toolchain.toml`](rust-toolchain.toml)), [Node.js](https://nodejs.org/) 18+, and [pnpm](https://pnpm.io/) (`10.29.3` in `package.json`).

```bash
git clone https://github.com/OpenSelena/libreget.git
cd libreget
pnpm install
pnpm tauri dev
```

<details>
<summary>Linux build dependencies</summary>

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf libasound2-dev libpipewire-0.3-dev clang libclang-dev
```

</details>

Production build without the maintainer's updater signing key:

```bash
pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

The `courses`, `telegram`, and `convert` plugins live in `src-tauri/plugins/` and compile into the desktop binary.

---

## Code signing policy

Free code signing on Windows is requested from [SignPath.io](https://about.signpath.io), with certificates issued by [SignPath Foundation](https://signpath.org). Windows release artifacts are currently unsigned while review of the `release-signing` policy is pending.

- **Committers and reviewers**: [OpenSelena Owners](https://github.com/orgs/OpenSelena/people?query=role%3Aowner) (`igect`, `ebnycuhie`)
- **Approvers**: [OpenSelena Owners](https://github.com/orgs/OpenSelena/people?query=role%3Aowner) (`igect`, `ebnycuhie`)
- **Privacy policy**: See [Privacy and limits](#privacy-and-limits).

---

## Credits

LibreGet builds on:
- [yt-dlp](https://github.com/yt-dlp/yt-dlp), [FFmpeg](https://ffmpeg.org/), [gallery-dl](https://github.com/mikf/gallery-dl), and [aria2](https://aria2.github.io/)
- [librqbit](https://github.com/ikatson/rqbit) for torrents
- [whisper.cpp](https://github.com/ggerganov/whisper.cpp) for local transcription
- [Tauri 2](https://tauri.app/), [Rust](https://www.rust-lang.org/), and [SvelteKit](https://kit.svelte.dev/) with Svelte 5
- [cat-catch](https://github.com/xifangczy/cat-catch), [SponsorBlock](https://sponsor.ajay.app/), [Return YouTube Dislike](https://returnyoutubedislike.com/), [FxTwitter](https://github.com/FxEmbed/FxEmbed), and [Spicetify](https://spicetify.app/)

LibreGet is an independent fork of [OmniGet](https://github.com/tonhowtf/omniget) and is not affiliated with OmniGet or Antonio Leandro. Maintenance and releases are handled by [Igect](https://github.com/igect).

---

## Contributing and translations

Submit bug reports and pull requests in [Issues](https://github.com/OpenSelena/libreget/issues) and [Pull requests](https://github.com/OpenSelena/libreget/pulls). Community support lives on [Telegram](https://t.me/OpenSelena).

[Contributing guide](CONTRIBUTING.md) · [Accessibility](ACCESSIBILITY.md) · [Code of conduct](CODE_OF_CONDUCT.md) · [Security policy](SECURITY.md) ([igect@vk.com](mailto:igect@vk.com))

Translations run on [Weblate](https://hosted.weblate.org/engage/libreget/). Target `dev` for code and docs pull requests.

The penguin mascot belongs to LibreGet. Do not use project brand assets commercially or bundle them into misleading third-party forks without permission.

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily-rust.svg" alt="OpenSelena/libreget: #2 Rust Repository Of The Day | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily.svg" alt="OpenSelena/libreget: #3 Repository Of The Day | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly-rust.svg" alt="OpenSelena/libreget: #3 Rust Repository Of The Week | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly.svg" alt="OpenSelena/libreget: #16 Repository Of The Week | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://star-history.com/#OpenSelena/libreget&Date"><img src="https://api.star-history.com/svg?repos=OpenSelena/libreget&type=Date" alt="Star history of OpenSelena/libreget" width="600" /></a>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><b>Download LibreGet</b></a> · <a href="LICENSE">GPL-3.0</a>
</p>
