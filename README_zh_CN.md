<!--
搜索关键词：
LibreGet 是一款免费开源的下载器和媒体工具箱，支持 Windows、macOS、Linux 和 Android。
在线课程下载, youtube 下载, youtube music 下载, yt-dlp 图形界面, instagram 下载, instagram 快拍下载,
reels 下载, x 视频下载, twitter 视频下载, pinterest 下载, pinterest 画板备份, tiktok 下载, reddit 下载,
twitch 录像下载, bilibili 下载, B站下载, telegram 下载, 种子客户端, 磁力链接, 字幕下载, whisper 转写,
文字转语音, pdf 工具, pdf 修复, pdf 转 markdown, 图片压缩, 视频压缩, 视频转 gif, ctf 工具,
mcp 服务器, nami 归档, tauri, rust, svelte.
-->

<p align="center">
  <img src="assets/readme/hero.webp" alt="LibreGet：粘贴链接，获取文件。带有 Paste 按钮的链接输入框、Windows、macOS、Linux 和 Android 图标，以及橙色下载框旁的企鹅吉祥物。" width="100%" />
</p>

<h1 align="center">LibreGet</h1>

<p align="center">
  <a href="README.md">English</a>
  · <a href="README.ja.md">日本語</a>
  · <a href="README_pt_br.md">Português (BR)</a>
  · <a href="README.ru.md">Русский</a>
  · <b>简体中文</b>
</p>

<p align="center">
  <b>支持 YouTube、Instagram、X、Pinterest、TikTok、Bilibili、在线课程、Telegram、种子及通过 yt-dlp 支持的 1,800+ 网站的开源下载管理器。<br/>在 Windows、macOS、Linux 和 Android 上离线保存、转写、转换和整理媒体。</b>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><img src="https://img.shields.io/github/v/release/OpenSelena/libreget?style=for-the-badge&label=release&color=F28500" alt="最新版本" /></a>
  <a href="https://github.com/OpenSelena/libreget/releases"><img src="https://img.shields.io/github/downloads/OpenSelena/libreget/total?style=for-the-badge&label=downloads&color=1E6FE8" alt="总下载量" /></a>
  <a href="https://github.com/OpenSelena/libreget/stargazers"><img src="https://img.shields.io/github/stars/OpenSelena/libreget?style=for-the-badge&color=FFD426" alt="GitHub Star 数" /></a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2AA845?style=for-the-badge" alt="GPL-3.0 许可证" /></a>
  <a href="https://t.me/OpenSelena"><img src="https://img.shields.io/badge/Telegram-频道-2CA5E0?style=for-the-badge&logo=telegram&logoColor=white" alt="Telegram 频道" /></a>
  <a href="https://hosted.weblate.org/engage/libreget/"><img src="https://img.shields.io/weblate/progress/libreget?server=https%3A%2F%2Fhosted.weblate.org&style=for-the-badge&logo=weblate&logoColor=white" alt="翻译状态" /></a>
</p>

<p align="center">
  <a href="https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm"><img src="assets/readme/badge-edge.svg" alt="Microsoft Edge Add-ons" /></a>
  <a href="https://addons.mozilla.org/firefox/addon/libreget/"><img src="assets/readme/badge-firefox.svg" alt="Firefox Add-ons" /></a>
</p>

<p align="center">
  <a href="#下载与安装"><img src="https://img.shields.io/badge/下载_LibreGet-v1.0.2-F28500?style=for-the-badge" alt="下载 LibreGet" height="40" /></a>
  &nbsp;
  <a href="#tools24-个分类共-156-个工具"><img src="https://img.shields.io/badge/查看_156_个工具-24_个分类-3D5BF0?style=for-the-badge" alt="查看 Tools 工具区" height="40" /></a>
</p>

<p align="center">
  <a href="https://github.com/igect">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme/created-by-dark.svg" />
      <source media="(prefers-color-scheme: light)" srcset="assets/readme/created-by-light.svg" />
      <img src="assets/readme/created-by-light.svg" alt="由 Igect 创建" height="44" />
    </picture>
  </a>
</p>

---

## 目录

- [概述](#概述)
- [下载与安装](#下载与安装)
- [首次下载](#首次下载)
- [支持的来源](#支持的来源)
- [浏览器扩展](#浏览器扩展)
- [Tools：24 个分类共 156 个工具](#tools24-个分类共-156-个工具)
- [面向 AI 代理的 MCP 服务器](#面向-ai-代理的-mcp-服务器)
- [内置插件](#内置插件)
- [其他功能](#其他功能)
- [隐私与限制](#隐私与限制)
- [常见问题](#常见问题)
- [命令行](#命令行)
- [从源码构建](#从源码构建)
- [代码签名策略](#代码签名策略)
- [鸣谢](#鸣谢)
- [参与贡献与翻译](#参与贡献与翻译)

---

## 概述

LibreGet 用一个桌面窗口取代零散的下载脚本、单站网页工具和手动 Cookie 导出。粘贴 URL，查看标题、封面和可用格式，然后开始下载。同一个应用还管理可续传队列、使用 Nami 归档主页、从 Courses 和 Telegram 下载、离线转换媒体，并在 Tools 中运行 156 个本地工具。

yt-dlp、FFmpeg、aria2 和 gallery-dl 都可在应用内安装和更新。桌面端运行 yt-dlp 前会校验 SHA-256 哈希。

<p align="center">
  <img src="assets/readme/home.webp" alt="LibreGet 主界面，包含 URL 输入框、粘贴按钮和侧边栏导航" width="900" />
</p>

<p align="center">
  <img src="assets/readme/workflow.png" alt="LibreGet 工作流：粘贴链接，识别站点并运行原生提取器或 yt-dlp，再将文件保存到文件夹" width="100%" />
</p>

### 对比

| | LibreGet | 单独使用 yt-dlp | 单站网页下载器 | 付费课程下载器 |
|---|---|---|---|---|
| 站点 | 课程、Instagram、X、Pinterest、Bilibili、Telegram 和种子原生支持，另有 1,800+ 网站通过 yt-dlp | 1,800+ | 一个 | 一两个平台 |
| 安装 | 单个安装包或压缩包 | Python、PATH、FFmpeg、参数 | 无 | 安装程序和许可证密钥 |
| 需登录内容 | 通过配套扩展同步浏览器 Cookie 或导入 `cookies.txt` | 手动导出 `--cookies` | 很少 | 有时 |
| 队列 | 续传、退避重试、分流规则、关注频道、可编辑命令 | 一次一条命令 | 无 | 不一 |
| 额外工具 | 24 个分类共 156 个工具、Nami 主页归档、FFmpeg 转换器 | 仅文件 | 仅文件，常会重编码 | 仅文件 |
| 价格与许可证 | 免费，GPL-3.0 | 免费，Unlicense | 免费带广告 | 订阅 |

如果习惯在终端操作且只需要原始文件，单独使用 yt-dlp 或 `libreget-cli` 即可。

---

## 下载与安装

从[最新版本](https://github.com/OpenSelena/libreget/releases/latest)下载对应构建。桌面版会在应用内检查更新。

<table>
  <tr>
    <th align="left">系统</th>
    <th align="left">发布文件</th>
    <th align="left">包管理器</th>
  </tr>
  <tr>
    <td><b>Windows 10 / 11</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64-setup.exe"><code>LibreGet_1.0.2_x64-setup.exe</code></a>（安装版）<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/libreget_1.0.2_x64-portable.exe"><code>libreget_1.0.2_x64-portable.exe</code></a>（免安装）<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64_en-US.msi"><code>LibreGet_1.0.2_x64_en-US.msi</code></a>（MSI 安装包）</td>
    <td><code>winget install -e --id OpenSelena.LibreGet</code></td>
  </tr>
  <tr>
    <td><b>macOS 10.15+</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_aarch64.dmg"><code>LibreGet_1.0.2_aarch64.dmg</code></a>（Apple Silicon）<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64.dmg"><code>LibreGet_1.0.2_x64.dmg</code></a>（Intel）</td>
    <td><code>brew install --cask OpenSelena/tap/libreget</code></td>
  </tr>
  <tr>
    <td><b>Linux</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_amd64.deb"><code>LibreGet_1.0.2_amd64.deb</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_arm64.deb"><code>LibreGet_1.0.2_arm64.deb</code></a>（Debian、Ubuntu）<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet-1.0.2-1.x86_64.rpm"><code>LibreGet-1.0.2-1.x86_64.rpm</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet-1.0.2-1.aarch64.rpm"><code>LibreGet-1.0.2-1.aarch64.rpm</code></a>（Fedora、openSUSE、RHEL 系）<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_amd64.AppImage"><code>LibreGet_1.0.2_amd64.AppImage</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_aarch64.AppImage"><code>LibreGet_1.0.2_aarch64.AppImage</code></a></td>
    <td>AppImage 通过配套的 <code>.zsync</code> 文件更新</td>
  </tr>
  <tr>
    <td><b>Android 8.0+（API 26+）</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-arm64-v8a.apk"><code>LibreGet_1.0.2_android-arm64-v8a.apk</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-x86_64.apk"><code>LibreGet_1.0.2_android-x86_64.apk</code></a></td>
    <td>使用 Jetpack Compose 和 Rust 原生构建（<code>android-native/</code>）</td>
  </tr>
</table>

### 首次启动提示

Windows 发布版在 SignPath Foundation 完成 `release-signing` 策略审核前暂未签名。macOS 构建未签名且未公证。各系统首次启动会显示一次警告。

**Windows。** 在 SmartScreen 中点击**更多信息**，再点**仍要运行**。

**macOS。** 将 LibreGet 移入「应用程序」后，若 Gatekeeper 拦截或提示已损坏，在终端运行以下两条命令：

```bash
xattr -cr /Applications/LibreGet.app
codesign --force --deep --sign - /Applications/LibreGet.app
```

然后正常打开 LibreGet。

**Debian 12+ 或 Ubuntu 24.04+ 上的 AppImage。** 这些发行版默认不带 FUSE 2。运行 `sudo apt install libfuse2`，或使用 `./LibreGet_x.y.z_amd64.AppImage --appimage-extract-and-run`，也可改用 `.deb` 包。

### Linux 媒体插件

桌面界面基于 WebKitGTK，`<video>` 和 `<audio>` 通过 GStreamer 播放。缺少 GStreamer 插件时，打开媒体元素可能导致 WebKitGTK Web 进程崩溃。`.deb` 和 `.rpm` 会自动声明依赖；使用 AppImage 或精简发行版（如 Arch）时，请先安装一次：

```bash
sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav   # Debian, Ubuntu
sudo dnf install gstreamer1-plugins-good gstreamer1-plugins-bad-free gstreamer1-plugin-libav   # Fedora
sudo pacman -S gst-plugins-good gst-plugins-bad gst-libav   # Arch
```

`gstreamer1.0-plugins-good`（`gst-plugins-good`）提供 WebKitGTK 所需的音频输出。另外两个包提供 H.264 和 AAC 解码器。

### 便携模式

在 Windows 上，于可执行文件旁新建名为 `portable.txt`（或 `.portable`）的空文件并重启。设置、数据库、Cookie、插件、缓存、yt-dlp 和 FFmpeg 都会存入可执行文件旁的 `data` 目录，不会写入 `AppData`。

---

## 首次下载

1. 启动 LibreGet。引导流程询问语言和主题，随后安装 yt-dlp 和 FFmpeg。yt-dlp 在执行前会校验 SHA-256。
2. 复制支持的 URL、磁力链接或 `.torrent` 文件路径。
3. 粘贴到主界面的输入框。LibreGet 识别站点并加载标题、封面和可用格式，按回车开始下载。

「下载」页面直接读取当前下载器的速度、阶段和预计剩余时间。中断的下载会从部分文件续传。遇限速时会退避重试，收到 HTTP 429 时会下调单站点并发。如果本机装有 Python 3.10 或更高版本，yt-dlp 可以 zipapp 形式运行，省去每次启动解包独立二进制文件的开销。

<p align="center">
  <img src="assets/readme/downloads.webp" alt="LibreGet 下载页面，显示来自 YouTube、Instagram 和 Bilibili 的已完成下载，包含分辨率、文件大小和状态" width="900" />
</p>

### 全局快捷键

在任意位置复制链接后按 **Ctrl+Shift+D**（macOS 为 **Cmd+Shift+D**）即可从剪贴板下载。按 **Ctrl+Shift+M** 仅抓取音频（默认 `CmdOrCtrl+Shift+M`，需先在设置中开启）。还提供剪辑快捷键（`CmdOrCtrl+Shift+B`）。三者均可于**设置 > 下载 > 剪贴板与快捷键**修改。

---

## 支持的来源

LibreGet 为主流平台提供原生提取器，其余站点交给 [yt-dlp](https://github.com/yt-dlp/yt-dlp)（1,800+ 站点）和 [gallery-dl](https://github.com/mikf/gallery-dl)（250+ 图库站点）。

<table>
  <tr>
    <th align="left" colspan="2">类别</th>
    <th align="left">站点与格式</th>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="18" height="18" align="absmiddle" alt="在线课程" /></td>
    <td valign="middle"><b>在线课程</b></td>
    <td valign="middle">通过内置 Courses 插件支持 Hotmart、Udemy、Kiwify 和 Skool。Hotmart 支持 OIDC 登录（含 <code>check_token</code> 回退）。Udemy 支持章节选择、DRM 数量预览、VTT 转 SRT、课程附件和续传前末尾零字节裁剪。</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="18" height="18" align="absmiddle" alt="视频与音频" /></td>
    <td valign="middle"><b>视频与音频</b></td>
    <td valign="middle">YouTube（视频、播放列表、频道、从头录直播、章节、SponsorBlock）、Instagram、TikTok、X/Twitter、Reddit、Twitch（录像、剪辑、直播）、Vimeo、Bluesky、Threads、Pinterest、抖音、小红书</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="18" height="18" align="absmiddle" alt="Bilibili" /></td>
    <td valign="middle"><b>Bilibili（已登录）</b></td>
    <td valign="middle">按会员等级支持 4K、HDR、杜比视界、Hi-Res 无损和杜比全景声。弹幕支持 XML、ASS、JSON，支持 Kodi/Jellyfin 的 NFO、自定义命名模板，以及 14 种 URL 类型（视频、番剧、课程、空间、收藏夹、合集、系列、每周必看、稍后再看、历史记录、活动页）。</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="18" height="18" align="absmiddle" alt="图片画廊" /></td>
    <td valign="middle"><b>图片画廊</b></td>
    <td valign="middle">通过 gallery-dl 下载 250+ 站点的完整画廊和主页（DeviantArt、Pixiv、ArtStation、Flickr、Tumblr、Imgur、Kemono 等）</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/stack.svg?color=%23FFB340" width="18" height="18" align="absmiddle" alt="批量与 Nami" /></td>
    <td valign="middle"><b>批量与 Nami</b></td>
    <td valign="middle">支持粘贴多条链接或载入 <code>.txt</code>。内置 Nami 归档器支持在 Instagram、TikTok、X、Facebook 等平台执行主页和批量下载，带断点检查、筛选、Cookie 和归档去重。</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="18" height="18" align="absmiddle" alt="文件与传输" /></td>
    <td valign="middle"><b>文件与传输</b></td>
    <td valign="middle">通过 <code>librqbit</code> 下载 <code>.torrent</code> 和磁力链接，支持 HTTP 直链、HLS/DASH 清单，以及两台 LibreGet 间通过口令词点对点传文件</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="18" height="18" align="absmiddle" alt="Telegram" /></td>
    <td valign="middle"><b>Telegram</b></td>
    <td valign="middle">通过内置 Telegram 插件下载你所在频道与群组的照片、视频、文件和音频，保存至 <code>{download_dir}/LibreGram/{channel_name}/</code></td>
  </tr>
</table>

可复用的全局选项包括默认画质、纯音频格式（MP3、M4A、Opus、FLAC、WAV）、字幕语言与格式（SRT、VTT、ASS，内嵌或外挂）、封面与元数据嵌入、文件名模板、按平台分类、跳过已有文件、按章节拆分、限速、并发下载数和代理。规则可将指定频道或域名路由到固定目录和画质。关注频道可在后台检查更新并自动下载。

<p align="center">
  <img src="assets/readme/settings.webp" alt="LibreGet 设置侧栏包含外观、排版、下载、网络、Cookie、频道、AI、插件和高级，当前显示下载子项" width="900" />
</p>

---

## 浏览器扩展

配套扩展维护于 [OpenSelena/libreget-extension](https://github.com/OpenSelena/libreget-extension)。在已识别的网站（YouTube、Instagram、TikTok、X、Reddit、Twitch、Pinterest、Bluesky、Telegram、Vimeo、Udemy、Hotmart、Bilibili、SoundCloud）上，点击图标或按 **Alt+O** 即可将页面发给 LibreGet。在其他网站，它会嗅探网络请求中的 MP4、HLS、DASH、WebM 和音频流并在弹窗列出。

发送链接时，扩展同时转发 Cookie 和 Referer，以便下载需登录内容（例如 Instagram 快拍、付费课程或会员视频）。Cookie 按可注册域名分组（避免 `.com.br` 等双段后缀互相覆盖）。弹窗内提供 YouTube **Force H.264** 开关。

可选的 **Deep search** 会挂钩网页播放器 API 以捕获不经过常规网络请求的播放列表，仅在开启时请求全站权限。嗅探器会估算 HLS 大小、配对分离的视频与音频轨、检查文件头字节防止将 HTML 错误页存成媒体、支持编辑捕获规则，并可在授权 `management` 权限后备份已安装扩展列表。

<p align="center">
  <img src="assets/readme/extension.png" alt="浏览器扩展在本地向 LibreGet 桌面端发送 Cookie 的示意图" width="100%" />
</p>

### 商店安装（Edge 和 Firefox）

- <img src="assets/readme/icon-edge.svg" width="18" height="18" align="absmiddle" alt="Microsoft Edge" /> **Microsoft Edge**：从 [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm) 安装。
- <img src="assets/readme/icon-firefox.svg" width="18" height="18" align="absmiddle" alt="Firefox" /> **Firefox**：从 [Mozilla Add-ons (AMO)](https://addons.mozilla.org/firefox/addon/libreget/) 安装。

打开 LibreGet，进入**设置 > 插件 > 浏览器扩展**，点击**配对扩展**。

### Chrome、Brave 及其他 Chromium 浏览器

暂未上架 Chrome 应用商店，请从发布包安装：

1. 在 LibreGet 打开**设置 > 插件 > 浏览器扩展**，点击 Chrome / Brave 旁的 **Download latest**，或直接打开 [OpenSelena/libreget-extension releases](https://github.com/OpenSelena/libreget-extension/releases/latest)。
2. 下载并解压 `libreget-chrome-extension.zip`（Firefox 临时测试可使用 `libreget-firefox-extension.zip`，在 `about:debugging#/runtime/this-firefox` 点击**临时载入附加组件**）。
3. 在 Chrome、Brave 或其他 Chromium 浏览器打开 `chrome://extensions`。
4. 打开右上角**开发者模式**。
5. 点击**加载已解压的扩展程序**并选择解压目录。
6. 回到 LibreGet 的**设置 > 插件 > 浏览器扩展**，点击**配对扩展**。

捕获的 Cookie 会出现在**设置 > Cookie**，供 Courses 以及 Instagram、X、Pinterest 工具复用。不支持 Safari。

### 手动配对与应用关闭回退

若**配对扩展**超时，右键扩展图标进入选项页。在 LibreGet 展开**手动配对**，显示并复制**配对令牌**，粘贴到扩展选项页。本地桥接监听 `127.0.0.1` 的 `47720` 至 `47729` 端口，使用每次安装独立生成的令牌。

若点击扩展时 LibreGet 未运行，会回退到 `libreget://` 协议，仅将链接加入队列而不携带 Cookie。

---

## Tools：24 个分类共 156 个工具

Tools 中的每个方块都对应一条独立 Rust 命令（JSON 输入输出），定义于 [`src/lib/tools/catalog.ts`](src/lib/tools/catalog.ts)：**127 个可用**、**27 个 beta**、**2 个计划中**。搜索框支持中英之外的英文和葡萄牙语关键词（如输入 `legenda` 可找到字幕工具），并提供平台筛选。仅支持 Windows 的工具会在方块上标注。

<p align="center">
  <img src="assets/readme/illustration-tools.png" alt="企鹅吉祥物打开装满音频、字幕、PDF、图片、文件、自动化、手机、AI 与分析工具图标的工具箱" width="900" />
</p>

<p align="center">
  <img src="assets/readme/tools.webp" alt="LibreGet Tools 页面展示 24 个统一矢量图标的分类：YouTube、语音与字幕、视频编辑、音频、Instagram、X、Reddit、Pinterest、Twitch、Bilibili、Spotify、音乐、LinkedIn、游戏、PDF、文档、图片、系统、文件、下载、自动化、手机、AI、CTF 与分析" width="900" />
</p>

状态说明：无标注表示可用，*beta* 表示可用但未覆盖全部账号或环境，*计划中* 为占位方块，暂不执行操作。

<table>
  <tr>
    <td><img src="assets/readme/tools-instagram.webp" alt="Instagram 工具：下载帖子、批量下载、Reel 音频、快拍、精选、快拍观看者、查看主页、高清头像、下载主页、未回关、粉丝、互关、取关记录、僵尸粉、白名单、数据导出、主页分析、对比主页、话题探索、评论导出、点赞名单、抽奖、发布和定时发布" /></td>
    <td><img src="assets/readme/tools-x.webp" alt="X / Twitter 工具：下载帖子、展开长推、帖子转图片、主页透视、主页媒体、高级搜索、导出书签、未回关、X 存档和 Grok" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-pinterest.webp" alt="Pinterest 工具：下载 Pin、画板备份、主页备份、无 AI 无广告搜索、相似 Pin、查找来源、重复项、配色、离线画廊和关键词灵感" /></td>
    <td><img src="assets/readme/tools-pdf.webp" alt="PDF 工具：合并、拆分、压缩、转换、OCR、修复、密码和权限、水印与编号、裁切边距、目录、检查遮盖、安全 PDF 和 PDF 转 Markdown" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-linkedin.webp" alt="LinkedIn 工具：数据概览、联系人、消息和主页评分，全部从官方导出包离线解析" /></td>
    <td><img src="assets/readme/tools-ctf.webp" alt="CTF 与分析工具：哈希与 HMAC、文件识别、古典密码、XOR、编码转换和频率分析" /></td>
  </tr>
</table>

### <img src="https://cdn.simpleicons.org/youtube/FF0000" width="20" height="20" align="absmiddle" alt="YouTube" /> YouTube（11）

- **下载视频。** 粘贴链接并选择画质、格式和字幕（复用主界面引擎）。
- **元数据。** 仅保存信息、简介和封面。
- **封面。** 浏览并按任意可用分辨率保存封面。
- **字幕。** 下载字幕，或合并两种语言为双语字幕。
- **评论与章节。** 抓取、筛选并导出评论或章节为 JSON/CSV。
- **直播聊天。** 保存聊天回放为 JSON 或 CSV。
- **字幕工坊。** 带波形、两点同步、查找替换、自动修复以及 AI 校对翻译的 SRT/VTT/ASS 编辑器。
- **SponsorBlock。** 查看赞助、片头和片尾片段并复制跳过参数。
- **点踩数。** 从 Return YouTube Dislike 读取点赞、点踩和评分。
- **真实截图。** 查看 CDN 上 25%、50%、75% 处的画面帧。
- **强制 H.264。** 说明如何用浏览器扩展开关保持 YouTube 使用 H.264。

### <img src="https://api.iconify.design/ph/waveform.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="语音与字幕" /> 语音与字幕（8）

- **转写。** 用 whisper.cpp 离线生成字幕，模型按需下载，macOS 支持 Metal 加速。
- **文字转语音。** 使用微软 Edge 语音生成配音和同步字幕。
- **翻译字幕。** 通过 AI 服务商或 LibreTranslate 翻译 SRT 并保留时间轴。
- **按字幕配音。** 按 SRT 时间轴生成语音轨，可选替换视频原声。*beta*
- **声音克隆**、**声音设计** 和 **人声分离。** 对接本机 VoiceStudio 实例。*beta*
- **听写。** 按全局快捷键说话，将 whisper 识别结果输入到光标处。*beta*

### <img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="20" height="20" align="absmiddle" alt="视频编辑" /> 视频编辑（14）

- **剪片段。** 截取本地视频片段并送入下载队列。
- **转换。** 通过 Convert 插件修改容器、编码或分辨率。
- **按体积压缩。** 使用两遍编码逼近目标体积（如 10 MB 或 25 MB）。
- **视频转 GIF。** 导出带优化调色板的 GIF 或动态 WebP。
- **剪切静音。** 检测静音段并同步裁剪音视频。
- **字幕转换。** 互转 SRT/VTT/ASS，或硬压字幕到视频。
- **字幕重同步。** 偏移、按帧率缩放或两点锚定对齐。
- **视频修复。** 应用 FFmpeg 去闪烁、降噪和去色带滤镜。
- **视频防抖。** 两遍 vidstab 稳定处理。
- **照片转贴纸。** 生成符合 WhatsApp 或 Telegram 限制的贴纸。
- **自动字幕** 与 **文字转语音。** 跳转至语音与字幕工具。
- **录屏。** 用 FFmpeg 录制屏幕和系统音频，含回放缓冲。*beta*
- **时间线编辑器。** 占位方块。*计划中*

### <img src="https://api.iconify.design/ph/speaker-high.svg?color=%23F0405A" width="20" height="20" align="absmiddle" alt="音频" /> 音频（2）

- **响度标准化。** 两遍 EBU R128 响度归一化。
- **降噪。** 使用 RNNoise 在本地减少底噪、风扇声和环境噪声。

### <img src="https://cdn.simpleicons.org/instagram/E4405F" width="20" height="20" align="absmiddle" alt="Instagram" /> Instagram（24）

基于浏览器扩展捕获的 Instagram 会话运行。读取会限速控制，写操作遇限流立即停止。

- **下载帖子。** 保存照片、视频、Reel、IGTV 或轮播图。
- **批量下载。** 从粘贴的链接或 `.txt` 文件批量下载。
- **Reel 音频。** 仅保存 M4A 或 MP3 音频。
- **快拍。** 下载快拍及密友快拍，不标记已看。
- **精选。** 下载单个或全部精选。
- **谁看了我的快拍。** 列出并导出当前快拍观看者。
- **查看主页。** 查看简介、计数、高清头像及回关状态。
- **高清头像。** 保存原尺寸头像。
- **下载主页。** 按上限下载帖子、Reel、被标记或已收藏内容。
- **谁没回关。** 对比关注与粉丝，支持白名单和控速取关。
- **粉丝。** 列出关注你但你未回关的账号，可选移除。
- **互关。** 列出互相关注的账号。
- **谁取关了我。** 对比历史快照查看新增与流失粉丝。
- **僵尸粉。** 按点赞和评论频率排序粉丝。
- **白名单。** 排除指定账号不被建议取关。
- **数据导出。** 离线解析 Meta「下载你的信息」压缩包。
- **主页分析。** 统计公开主页互动率、频率、最佳时段、话题与热门帖子。
- **对比主页。** 最多并排对比 6 个主页。
- **话题探索。** 查看帖子数、最新/热门帖子和相关话题并支持下载。
- **导出评论。** 筛选并导出帖子评论为 CSV。
- **点赞名单。** 列出并导出点赞账号。
- **抽奖。** 按提及、关键词和每人一次规则从评论抽选获奖者。
- **发布。** 通过会话或 Graph API 发布照片、轮播、Reel、视频或快拍。*beta*
- **定时发布。** 在 LibreGet 保持打开期间按计划发布。*beta*

### <picture><source media="(prefers-color-scheme: dark)" srcset="https://cdn.simpleicons.org/x/FFFFFF" /><img src="https://cdn.simpleicons.org/x/000000" width="20" height="20" align="absmiddle" alt="X" /></picture> X / Twitter（10）

公开数据通过 FxTwitter API 获取，无需登录。私有数据（书签、关注列表、Grok）使用 Cookie 管理器中的 X 会话。

- **下载帖子。** 保存视频、图片和 GIF。
- **展开长推。** 合并推文串并导出 Markdown、HTML 或纯文本。
- **帖子转图片。** 将帖子渲染为 PNG 图片。
- **主页透视。** 分析互动、发帖时间、热门帖子与话题。
- **主页媒体。** 下载主页原画质照片和视频。
- **高级搜索。** 构造运算符查询、查看趋势并导出结果。
- **导出书签。** 导出书签和文件夹为 JSON、CSV、Markdown 或 HTML。*beta*
- **谁没回关。** 对比关注与粉丝，支持白名单。*beta*
- **你的 X 存档。** 离线解析官方数据压缩包。
- **Grok。** 通过 xAI API 或 X 会话带实时搜索提问或总结推文串。*beta*

### <img src="https://cdn.simpleicons.org/reddit/FF4500" width="20" height="20" align="absmiddle" alt="Reddit" /> Reddit（3）

- **下载帖子。** 保存带音频的 v.redd.it 视频、画廊、单图和外链。
- **归档帖子。** 保存帖子与评论为 Markdown、HTML 和原始 JSON。
- **读取数据导出。** 离线汇总官方 Reddit 数据压缩包。

### <img src="https://cdn.simpleicons.org/pinterest/E60023" width="20" height="20" align="absmiddle" alt="Pinterest" /> Pinterest（10）

公开 Pin 与画板无需登录，私密画板和取消收藏需要 Cookie。

- **下载 Pin。** 保存原图、MP4 视频、GIF、轮播和故事页。
- **画板备份。** 保存画板或分区原图、视频、CSV/JSON 元数据并支持增量同步。
- **主页备份。** 将公开画板按目录备份并包含创建的 Pin。
- **无 AI 无广告搜索。** 过滤 AI 标记图片、推广 Pin 和视频后下载。
- **相似 Pin。** 浏览、筛选并下载「更多灵感」结果。
- **查找来源。** 检查目标链接、创作者、死链、Wayback Machine 和反向搜图。
- **画板内重复项。** 检测相同与近似 Pin，可选取消收藏。
- **配色。** 导出 hex、CSS 或 JSON 调色板。
- **离线画廊、PDF、CSV。** 导出可搜索 HTML 画廊、PDF 情绪板或 CSV。
- **关键词灵感。** 提取搜索建议、细化词和热门词。

### <img src="https://cdn.simpleicons.org/twitch/9146FF" width="20" height="20" align="absmiddle" alt="Twitch" /> Twitch（2）

- **表情包。** 按平台分组下载 Twitch、BTTV、FFZ 和 7TV 频道表情与徽章。
- **VOD 聊天。** 将回放聊天导出为 JSON、CSV 和字幕并标记高峰时刻。

### <img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="20" height="20" align="absmiddle" alt="Bilibili" /> Bilibili（2）

视频下载位于主界面，以下两个工具专门处理弹幕。

- **弹幕导出。** 无需下载视频即可保存 XML、ASS 或 JSON 弹幕。
- **压制弹幕。** 将弹幕渲染到本地视频并导出 MP4。

### <img src="https://cdn.simpleicons.org/spotify/1DB954" width="20" height="20" align="absmiddle" alt="Spotify" /> Spotify（2）

- **主题与配色。** 为 Spotify 桌面端应用 Spicetify 主题。*beta*
- **扩展。** 安装 Spicetify 扩展和 Marketplace 自定义应用。*beta*

### <img src="https://api.iconify.design/ph/music-notes.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="音乐" /> 音乐（3）

- **播放列表转 M3U。** 将导出歌单匹配本地音频并生成 `.m3u8` 和 `.pls`。
- **同步歌词。** 从 LRCLIB 获取歌词并在音轨旁保存 `.lrc`。
- **Spotify 历史。** 离线查看完整 Spotify 数据导出。

### <img src="https://api.iconify.design/simple-icons/linkedin.svg?color=%232E8CE6" width="20" height="20" align="absmiddle" alt="LinkedIn" /> LinkedIn（4）

无需登录，直接在本地解析官方 LinkedIn 数据导出包。

- **数据概览。** 汇总联系人、消息、帖子与广告标签。
- **联系人。** 筛选、分组并导出联系人列表。
- **消息。** 浏览对话并导出到本地文件。
- **主页评分。** 离线检查资料完整度。

### <img src="https://api.iconify.design/ph/game-controller.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="游戏" /> 游戏（3）

- **Switch 相册。** 从 Nintendo Switch SD 卡导入截图与视频并按游戏和日期命名。
- **剪辑整理。** 将 Game Bar、ShadowPlay、OBS 和 Steam 录制按游戏分文件夹。
- **Linux 兼容性。** 查询单个游戏或 Steam 库的 ProtonDB 等级。

### <img src="https://api.iconify.design/ph/file-pdf.svg?color=%23F04850" width="20" height="20" align="absmiddle" alt="PDF" /> PDF（13）

- **合并。** 按自定义顺序合并多个 PDF。
- **拆分。** 提取页面或拆分成多个文件。
- **压缩。** 减小 PDF 体积。
- **转换。** PDF 与图片或 Word 互转。
- **OCR。** 为扫描版 PDF 添加可搜索文本。*beta*
- **修复 PDF。** 重建 xref 表损坏、截断或头部含杂数据的 PDF。
- **密码与权限。** 使用 AES-128 加密或解除已有权限密码。
- **水印与编号。** 添加文字水印或 Bates 编号。
- **裁切边距。** 自动或手动裁掉白边。
- **目录。** 读取已有书签或创建大纲。
- **检查遮盖。** 检测黑框下是否仍残留可读取文字。
- **安全 PDF。** 将页面栅格化以移除脚本和表单。
- **PDF 转 Markdown。** 导出保留标题、列表与表格的 Markdown。

### <img src="https://api.iconify.design/ph/file-text.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="文档" /> 文档（5）

- **SlideShare 转 PDF。** 下载幻灯片并合成单一 PDF。
- **Google 文档导出。** 将公开 Docs、Slides、Sheets 导出为 PDF、DOCX、PPTX 或 XLSX。
- **Calameo 页面。** 将 Calameo 页面保存为 SVG 或 JPG。*beta*
- **图片画廊。** 通过 gallery-dl 下载 250+ 站点的画廊和主页。
- **Scribd。** 占位方块。*计划中*

### <img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="20" height="20" align="absmiddle" alt="图片" /> 图片（9）

- **放大。** 在 Vulkan GPU 上运行 Real-ESRGAN 进行 2x、3x 或 4x 放大。*beta*
- **缩放图片。** 按宽高、适配或百分比批量缩放，可选转换格式。
- **按体积压缩。** 搜索满足目标 KB 上限的最高画质。
- **元数据与 GPS。** 查看并清除 EXIF、相机和位置元数据而不重编码像素。
- **重复照片。** 使用感知哈希找出重压缩、缩放或裁切后的重复图。
- **拼接截图。** 合并重叠的长截图。
- **图标包。** 由单图生成 `favicon.ico`、Web PNG、`apple-touch-icon` 和 macOS `.icns`。
- **精灵图。** 切分图集、打包带图集坐标的帧或批量调整尺寸。
- **OCR。** 从图片和幻灯片提取文字。*beta*

### <img src="https://api.iconify.design/ph/broom.svg?color=%231A9EB5" width="20" height="20" align="absmiddle" alt="系统" /> 系统（10，仅 Windows 工具已标注）

- **清理缓存。** 按系统扫描临时文件、日志和缓存，确认后再删除。
- **磁盘分析。** 通过树图和大文件列表查看空间占用并移至回收站。
- **Hosts 广告拦截。** 在独立区块管理广告和遥测域名，不修改你原有的 hosts 行。
- **启动项管理。** 查看和切换开机启动项。*beta*
- **卸载器。** 移除软件及其残留文件。*beta*
- **隐私护盾。** 调整 Windows 遥测、广告 ID 与跟踪选项。仅 Windows。*beta*
- **加固 Windows。** 切换可逆的 hardentools 安全项（宏、AutoRun、脚本宿主、UAC、Defender）。仅 Windows。*beta*
- **精简 Windows。** 移除预装 Microsoft Store 应用。仅 Windows。*beta*
- **注册表清理。** 扫描孤立项并在删除前生成 `.reg` 备份。仅 Windows。*beta*
- **软件更新器。** 通过 winget、Chocolatey 和 Scoop 批量更新程序。仅 Windows。*beta*

### <img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="20" height="20" align="absmiddle" alt="文件" /> 文件（5）

- **重复文件。** 通过哈希查找完全相同的文件。
- **批量重命名。** 应用前预览正则、编号与大小写规则。
- **安全删除。** 删除前覆写文件数据。
- **查找文件。** Windows 用 Everything，macOS 用 Spotlight，Linux 用 fd。
- **保持唤醒。** 长任务期间阻止系统休眠。

### <img src="https://api.iconify.design/ph/cloud-arrow-down.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="下载" /> 下载（2）

- **加速下载。** 通过 aria2 以最多 16 线程下载大文件并支持续传和校验。
- **HLS / DASH 清单。** 使用 FFmpeg、Referer 和 Cookie 将 `.m3u8` 或 `.mpd` 存为 MP4。

### <img src="https://api.iconify.design/ph/cursor-click.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="自动化" /> 自动化（1）

- **自动点击器。** 支持自定义速度、全局热键、次数上限和随机间隔。*beta*

### <img src="https://api.iconify.design/ph/device-mobile.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="手机" /> 手机（1）

- **发送到手机。** 向已配对的 KDE Connect 设备发送文件、链接和文字。

### <img src="https://api.iconify.design/ph/sparkle.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="AI" /> AI（6）

- **比较价格。** 基于 LiteLLM 与 models.dev 对比不同服务商模型价格。
- **AI 花费。** 按天、模型和任务追踪本地花费。
- **本地模型（Ollama）。** 列出、拉取和删除本地 Ollama 模型。
- **润色文本。** 使用配置的 AI 服务商改写草稿。*beta*
- **API 密钥。** 本地保管密钥并测试连接、查余额（OpenRouter、DeepSeek、SiliconFlow、New API），支持导出到 Claude Code、Codex、Cherry Studio、opencode 或 `.env`。
- **MCP 服务器。** 通过本地桥接和独立 MCP 令牌（与扩展配对令牌分离）以 Model Context Protocol 暴露 37 个 LibreGet 工具。参见[面向 AI 代理的 MCP 服务器](#面向-ai-代理的-mcp-服务器)。*beta*

### <img src="https://api.iconify.design/ph/sword.svg?color=%238B949E" width="20" height="20" align="absmiddle" alt="CTF 与分析" /> CTF 与分析（6）

用于哈希校验、文件检查和古典密码题的离线工具。

- **哈希与 HMAC。** 计算文本或文件的 MD5、SHA 系列、CRC-32 和 HMAC，并识别未知哈希。
- **文件识别。** 检查魔数、可读字符串、熵和文件尾附加数据。
- **古典密码。** 编解码或暴力破解凯撒、ROT13、Atbash、维吉尼亚和栅栏密码。
- **XOR。** 应用或恢复单字节及重复密钥 XOR。
- **编码转换。** 转换和识别 base64、base32、hex、URL、HTML 实体、二进制和摩斯电码。
- **频率分析。** 计算字符直方图、熵和重合指数。

AI 工具使用**设置 > AI** 中配置的服务商（OpenAI、Anthropic 或 Ollama、LM Studio 等 OpenAI 兼容本地端点）。API 密钥留在本地磁盘且不记入日志。

---

## 面向 AI 代理的 MCP 服务器

<p align="center">
  <img src="assets/readme/illustration-agents.png" alt="企鹅吉祥物在终端与小机器人交换文件和链接" width="900" />
</p>

在 **Tools > AI > MCP 服务器**中开启后，LibreGet 会通过本地桥接（`127.0.0.1:47720` 至 `47729`）以 Streamable HTTP JSON-RPC（`POST /mcp`）暴露 **37 个工具**，并由独立于浏览器扩展配对令牌的专用 MCP 令牌保护（该端点会拒绝扩展配对令牌）。可在 **Tools > AI > MCP 服务器**中复制 MCP 令牌或生成的客户端配置。*beta*

暴露的工具覆盖：
- 下载队列：`download_url`、`download_enqueue`、`downloads_queue`、`download_status`、`download_cancel`、`download_pause`、`download_resume`、`aria2_download`、`gallery_download`
- YouTube、X 和 Instagram：`youtube_sponsorblock`、`youtube_dislikes`、`x_post`、`x_thread`、`x_profile`、`x_search`、`x_trends`、`instagram_profile`
- PDF、图片与语音：`pdf_info`、`pdf_merge`、`pdf_split`、`pdf_text`、`pdf_render`、`pdf_sanitize`、`tts_speak`、`transcribe`、`image_resize`、`ocr`
- 文件与系统：`find_duplicates`、`file_search`、`disk_volumes`、`disk_scan`、`clean_scan`、`startup_items`、`installed_apps`
- AI：`ai_prices`、`ai_keys`、`humanize`

页面提供可直接复制的 Claude Code、Claude Desktop、Cursor、VS Code、Goose 和 Codex 配置片段。

---

## 内置插件

三个核心插件位于 `src-tauri/plugins/`，随桌面主二进制文件一并静态编译，避免外部下载或 ABI 不匹配错误。Marketplace 显示各插件版本、作者、简介、启用开关和权限。

<p align="center">
  <img src="assets/readme/marketplace.webp" alt="LibreGet Marketplace 列出 Media Converter v1.0.3、Course Downloader v1.4.1 和 Telegram Downloader v1.2.1，含作者、说明、开关和 Uninstall 按钮" width="900" />
</p>

### <img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="Courses" /> Courses（`v1.4.1`）

支持 **Hotmart**、**Udemy**、**Kiwify** 和 **Skool**。可通过应用内 WebView、扩展 Cookie 或受支持的账号凭据登录。Hotmart 支持 OIDC 登录（保留 `check_token` 回退），并列出免费课程、Club 专享访问和外链。Udemy 在开始前显示章节大纲和 DRM 课时数量，支持 VTT 转 SRT、HLS 更高清晰度探测、续传前末尾零字节裁剪和课程资源下载。DRM 保护课时会被跳过并报告。

### <img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="20" height="20" align="absmiddle" alt="Telegram" /> Telegram（`v1.2.1`）

支持二维码或手机号登录。浏览已加入的频道和群组，按照片、视频、文档或音频筛选，搜索文件并跟踪下载进度。文件保存至 `{download_dir}/LibreGram/{channel_name}/`。

### <img src="https://api.iconify.design/ph/arrows-clockwise.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="Convert" /> Convert（`v1.0.3`）

离线 FFmpeg 音视频转换（容器、编码、分辨率、码率、压缩），在系统支持时启用 GPU 硬件加速。

---

## 其他功能

- 命令面板（**Ctrl+K** 或 **Cmd+K**）可跳转到任意页面、设置或工具。
- 剪贴板检测提示框，一键将复制的链接加入队列。
- 按域名组织的 Cookie 管理器，支持扩展同步和 `cookies.txt` 导入，并支持逐域名测试。
- 在**设置 > AI** 中输入 URL 生成字幕摘要，可选简短、均衡或详细及输出语言。
- 两台 LibreGet 之间通过口令词进行点对点文件传输。
- 系统托盘图标、开机自启、最小化启动及下载时阻止系统休眠。
- 已完成和失败下载均保留可编辑的 yt-dlp 命令记录。
- 14 个主题（`dark`、`light`、4 款 Catppuccin、`one-dark-pro`、`dracula`、3 款 NyxVamp、3 款 E-ink），另支持 `system`。
- 12 种语言：英语、葡萄牙语、西班牙语、法语、意大利语、希腊语、俄语、日语、波斯语、老挝语、简体中文和繁体中文。
- 桌面端覆盖 Windows（x64）、macOS（Apple Silicon 和 Intel）与 Linux（x86_64 和 ARM64），另提供原生 Android APK（`arm64-v8a` 和 `x86_64`）。

---

## 隐私与限制

<p align="center">
  <img src="assets/readme/illustration-privacy.png" alt="企鹅吉祥物抱着带 LibreGet 图标和绿色锁头盾牌的笔记本电脑" width="700" />
</p>

处理均在本地完成。LibreGet 不要求账号、不经由自有服务器中转下载内容，也不上报你下载了什么。Cookie 与 API 密钥保存在本地配置中。出站请求仅发往你请求的站点、用于检查更新与下载托管工具的 GitHub，以及使用 AI 功能时你自行配置的 AI 服务商。

LibreGet 仅下载你自己登录会话本就可访问的内容。它不绕过 DRM、不破解付费墙、不共享凭据；DRM 保护课时会被跳过并报告。请自行遵守版权与各平台条款。完整说明见应用内**关于 > 条款与伦理**。

---

## 常见问题

**LibreGet 免费吗？**
免费。基于 GPL-3.0 发布，无付费版本、无广告、无账号要求。

**LibreGet 只是 yt-dlp 的图形界面吗？**
不是。yt-dlp 负责 1,800+ 站点，LibreGet 负责下载、校验和更新它，并在此之上提供原生提取器、Nami 主页归档、可续传队列、Tools 里的 156 个工具以及内置 Courses、Telegram、Convert 插件。

**可以下载我已购买的 Udemy 或 Hotmart 课程吗？**
可以。内置 Courses 插件支持 Hotmart、Udemy、Kiwify 和 Skool。在应用内登录，选择课程（Udemy 可选章节）即可下载课时和附件。DRM 保护课时会被跳过并报告。

**可以下载 Instagram 快拍、密友或精选吗？**
可以，使用浏览器扩展捕获的会话，下载快拍不会标记为已看。

**可以下载 X 视频、推文串或主页全部媒体吗？**
可以。公开帖子无需登录。书签、关注列表和 X 上的 Grok 需要你的 X 会话。

**可以按原画质备份 Pinterest 画板吗？**
可以，支持视频、分区、需 Cookie 的私密画板以及增量同步。

**中断的下载能续传吗？**
可以。部分文件保留在磁盘上以便续传，遇限流会退避重试。

**支持哪些输出格式？**
视频：MP4、MKV 或 WebM。音频：MP3、M4A、Opus、FLAC 或 WAV。字幕：SRT、VTT 或 ASS（内嵌或外挂）。

**需要 Python、Node 或终端吗？**
不需要。安装并打开即可。唯一需要终端的步骤是 macOS 首次启动时解除 Gatekeeper 隔离。

**有 Android 应用吗？**
有。发布页包含适用于 Android 8.0+（API 26+）的 `LibreGet_x.y.z_android-arm64-v8a.apk` 和 `LibreGet_x.y.z_android-x86_64.apk`。

**AI 代理可以控制 LibreGet 吗？**
可以。开启 **Tools > AI > MCP 服务器**即可通过 `POST /mcp` 向 Claude Code、Claude Desktop、Cursor、VS Code、Goose 和 Codex 暴露 37 个工具。

**可以离线转写视频字幕吗？**
可以。**Tools > 语音与字幕 > 转写**在本地运行 whisper.cpp，模型按需下载。

**可以从 U 盘运行吗？**
可以，在 Windows 上于可执行文件旁创建空的 `portable.txt` 文件。

**Linux 应该选哪个包？**
Debian 和 Ubuntu：`.deb`。Fedora、openSUSE 和 RHEL 系：`.rpm`。其他发行版：`.AppImage`。均发布 `x86_64` 和 `ARM64` 构建。LibreGet 未上架 Flathub。

---

## 命令行

`libreget-cli` 随每次版本发布，覆盖 Windows（`x86_64-pc-windows-msvc`）、macOS（`aarch64-apple-darwin`、`x86_64-apple-darwin`）和 Linux（`x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu`）。从[最新版本](https://github.com/OpenSelena/libreget/releases/latest)下载 `libreget-cli-<版本>-<目标>`。

```bash
libreget-cli info <url>                                # 标题、格式与大小
libreget-cli download <url> -q 1080 -o ~/Videos
libreget-cli download <url> --audio-only --subs en,zh
libreget-cli batch links.txt -m 3                      # 每行一条 URL，并发 3 个
libreget-cli search "rust async" -n 20 --json          # YouTube/SoundCloud 搜索（NDJSON）
libreget-cli archive <url> --dest ~/Archive --max-gb 5 # 可续传的频道/播放列表/种子归档
libreget-cli import-cookies cookies.txt                # Netscape 格式
```

全局参数：`--json` 与 `--proxy <url>`。

下载 Instagram 内容时，请使用帖子链接 `https://www.instagram.com/p/SHORTCODE/` 或单条快拍（Story）链接 `https://www.instagram.com/stories/USERNAME/NUMERIC_ID/`。要下载快拍，请将有权查看该快拍的账号导入为默认账号。如果快拍不存在、已过期或无法唯一确定，命令会报错退出，不会下载该账号的全部快拍。直接从 Instagram 下载时不支持 `--audio-only`。

下载前可运行 `libreget-cli --json info URL` 查看媒体类型。照片返回 `Photo`，轮播帖返回 `Carousel`，并在 `format_count` 中给出项目数量。下载轮播帖时，`--json download` 的最后一条记录会在 `file_paths` 中按发布顺序列出文件路径，`file_path` 则保留最后一个文件的路径。对于单条快拍，两个命令都会以十进制数字字符串的形式返回已核实的 `story_id`。

---

## 从源码构建

本地构建需要 [Rust](https://rustup.rs/)（在 [`rust-toolchain.toml`](rust-toolchain.toml) 固定为 `1.97.0`）、[Node.js](https://nodejs.org/) 18+ 和 [pnpm](https://pnpm.io/)（`package.json` 为 `10.29.3`）。

```bash
git clone https://github.com/OpenSelena/libreget.git
cd libreget
pnpm install
pnpm tauri dev
```

<details>
<summary>Linux 构建依赖</summary>

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf libasound2-dev libpipewire-0.3-dev clang libclang-dev
```

</details>

无维护者更新签名密钥时的生产构建：

```bash
pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

`courses`、`telegram` 和 `convert` 插件位于 `src-tauri/plugins/`，直接编入桌面主二进制。

---

## 代码签名策略

Windows 免费代码签名已向 [SignPath.io](https://about.signpath.io) 申请，证书由 [SignPath Foundation](https://signpath.org) 颁发。在 `release-signing` 策略审核完成前，Windows 发布产物暂未签名。

- **提交者与审核者**：[OpenSelena 所有者](https://github.com/orgs/OpenSelena/people?query=role%3Aowner)（`igect`、`ebnycuhie`）
- **批准者**：[OpenSelena 所有者](https://github.com/orgs/OpenSelena/people?query=role%3Aowner)（`igect`、`ebnycuhie`）
- **隐私政策**：见[隐私与限制](#隐私与限制)。

---

## 鸣谢

LibreGet 基于以下项目构建：
- [yt-dlp](https://github.com/yt-dlp/yt-dlp)、[FFmpeg](https://ffmpeg.org/)、[gallery-dl](https://github.com/mikf/gallery-dl) 和 [aria2](https://aria2.github.io/)
- [librqbit](https://github.com/ikatson/rqbit)（种子）
- [whisper.cpp](https://github.com/ggerganov/whisper.cpp)（本地转写）
- [Tauri 2](https://tauri.app/)、[Rust](https://www.rust-lang.org/) 和 [SvelteKit](https://kit.svelte.dev/)（Svelte 5）
- [cat-catch](https://github.com/xifangczy/cat-catch)、[SponsorBlock](https://sponsor.ajay.app/)、[Return YouTube Dislike](https://returnyoutubedislike.com/)、[FxTwitter](https://github.com/FxEmbed/FxEmbed) 和 [Spicetify](https://spicetify.app/)

LibreGet 是 [OmniGet](https://github.com/tonhowtf/omniget) 的独立分支，与 OmniGet 或 Antonio Leandro 无隶属关系。维护和发布由 [Igect](https://github.com/igect) 负责。

---

## 参与贡献与翻译

Bug 反馈和 Pull Request 请提交至 [Issues](https://github.com/OpenSelena/libreget/issues) 和 [Pull requests](https://github.com/OpenSelena/libreget/pulls)。社区交流在 [Telegram](https://t.me/OpenSelena)。

[贡献指南](CONTRIBUTING.md) · [无障碍说明](ACCESSIBILITY.md) · [行为准则](CODE_OF_CONDUCT.md) · [安全策略](SECURITY.md) ([igect@vk.com](mailto:igect@vk.com))

翻译通过 [Weblate](https://hosted.weblate.org/engage/libreget/) 管理。代码和文档 PR 请以 `dev` 为目标分支。

企鹅吉祥物归 LibreGet 所有。未经许可，不得将项目品牌素材用于商业用途或打包进误导性的第三方分支。

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily-rust.svg" alt="OpenSelena/libreget: Rust 今日榜第 2 名 | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily.svg" alt="OpenSelena/libreget: 今日总榜第 3 名 | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly-rust.svg" alt="OpenSelena/libreget: Rust 本周榜第 3 名 | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly.svg" alt="OpenSelena/libreget: 本周总榜第 16 名 | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://star-history.com/#OpenSelena/libreget&Date"><img src="https://api.star-history.com/svg?repos=OpenSelena/libreget&type=Date" alt="OpenSelena/libreget 的 Star 历史" width="600" /></a>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><b>下载 LibreGet</b></a> · <a href="LICENSE">GPL-3.0</a>
</p>
