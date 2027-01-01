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
  <img src="assets/readme/hero.webp" alt="LibreGet: リンクを貼ってファイルを取得。URLバーとPasteボタン、Windows・macOS・Linux・Androidのアイコン、オレンジ色のダウンロードボックスの横にいるペンギンのマスコット。" width="100%" />
</p>

<h1 align="center">LibreGet</h1>

<p align="center">
  <a href="README.md">English</a>
  · <b>日本語</b>
  · <a href="README_pt_br.md">Português (BR)</a>
  · <a href="README.ru.md">Русский</a>
  · <a href="README_zh_CN.md">简体中文</a>
</p>

<p align="center">
  <b>YouTube、Instagram、X、Pinterest、TikTok、Bilibili、オンライン講座、Telegram、トレント、yt-dlp 経由の 1,800+ サイトに対応するオープンソースのダウンロードマネージャー。<br/>Windows、macOS、Linux、Android でメディアをオフライン保存、文字起こし、変換、整理できます。</b>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><img src="https://img.shields.io/github/v/release/OpenSelena/libreget?style=for-the-badge&label=release&color=F28500" alt="最新リリース" /></a>
  <a href="https://github.com/OpenSelena/libreget/releases"><img src="https://img.shields.io/github/downloads/OpenSelena/libreget/total?style=for-the-badge&label=downloads&color=1E6FE8" alt="総ダウンロード数" /></a>
  <a href="https://github.com/OpenSelena/libreget/stargazers"><img src="https://img.shields.io/github/stars/OpenSelena/libreget?style=for-the-badge&color=FFD426" alt="GitHub スター数" /></a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2AA845?style=for-the-badge" alt="ライセンス GPL-3.0" /></a>
  <a href="https://t.me/OpenSelena"><img src="https://img.shields.io/badge/Telegram-channel-2CA5E0?style=for-the-badge&logo=telegram&logoColor=white" alt="Telegram チャンネル" /></a>
  <a href="https://hosted.weblate.org/engage/libreget/"><img src="https://img.shields.io/weblate/progress/libreget?server=https%3A%2F%2Fhosted.weblate.org&style=for-the-badge&logo=weblate&logoColor=white" alt="翻訳状況" /></a>
</p>

<p align="center">
  <a href="https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm"><img src="assets/readme/badge-edge.svg" alt="Microsoft Edge Add-ons" /></a>
  <a href="https://addons.mozilla.org/firefox/addon/libreget/"><img src="assets/readme/badge-firefox.svg" alt="Firefox Add-ons" /></a>
</p>

<p align="center">
  <a href="#ダウンロードとインストール"><img src="https://img.shields.io/badge/Download_LibreGet-v1.0.2-F28500?style=for-the-badge" alt="LibreGet をダウンロード" height="40" /></a>
  &nbsp;
  <a href="#ツール-24-カテゴリの-156-機能"><img src="https://img.shields.io/badge/See_the_156_tools-24_categories-3D5BF0?style=for-the-badge" alt="ツール一覧を見る" height="40" /></a>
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

## 目次

- [概要](#概要)
- [ダウンロードとインストール](#ダウンロードとインストール)
- [最初のダウンロード](#最初のダウンロード)
- [対応ソース](#対応ソース)
- [ブラウザ拡張機能](#ブラウザ拡張機能)
- [ツール: 24 カテゴリの 156 機能](#ツール-24-カテゴリの-156-機能)
- [AI エージェント向け MCP サーバー](#ai-エージェント向け-mcp-サーバー)
- [組み込みプラグイン](#組み込みプラグイン)
- [その他の機能](#その他の機能)
- [プライバシーと制限](#プライバシーと制限)
- [よくある質問](#よくある質問)
- [コマンドライン](#コマンドライン)
- [ソースからのビルド](#ソースからのビルド)
- [コード署名ポリシー](#コード署名ポリシー)
- [クレジット](#クレジット)
- [コントリビュートと翻訳](#コントリビュートと翻訳)

---

## 概要

LibreGet は、個別のダウンロードスクリプト、単一サイト向けの Web ツール、手動の Cookie エクスポートを 1 つのデスクトップアプリにまとめます。URL を貼り付けてタイトル、サムネイル、利用可能な形式を確認してからダウンロードを開始できます。同じアプリ内で、再開可能なキュー管理、Nami によるプロフィールアーカイブ、Courses と Telegram のダウンロード、オフライン変換、156 のローカルユーティリティを利用できます。

yt-dlp、FFmpeg、aria2、gallery-dl はアプリ内からインストール・更新できます。デスクトップ版では、yt-dlp は実行前に SHA-256 ハッシュを検証します。

<p align="center">
  <img src="assets/readme/home.webp" alt="URL 入力ボックス、Paste ボタン、サイドバーを備えた LibreGet ホーム画面" width="900" />
</p>

<p align="center">
  <img src="assets/readme/workflow.png" alt="LibreGet のワークフロー：リンクを貼り付け、サイトを判別し、ネイティブエクストラクターまたは yt-dlp でフォルダーに保存" width="100%" />
</p>

### 比較

| | LibreGet | yt-dlp 単体 | 単一サイト向け Web ツール | 有料講座ダウンローダー |
|---|---|---|---|---|
| 対応サイト | 講座、Instagram、X、Pinterest、Bilibili、Telegram、トレントにネイティブ対応、さらに yt-dlp で 1,800+ | 1,800+ | 1 つ | 1〜2 プラットフォーム |
| セットアップ | インストーラーまたはアーカイブ 1 つ | Python、PATH、FFmpeg、フラグ | 不要 | インストーラーとライセンスキー |
| ログインが必要な内容 | 拡張機能経由の Cookie 同期または `cookies.txt` | 手動 `--cookies` エクスポート | ほぼ非対応 | 場合による |
| キュー | 再開、バックオフ再試行、振り分けルール、フォローチャンネル、コマンド編集 | 一度に 1 コマンド | なし | 製品による |
| 追加ツール | 24 カテゴリ 156 ツール、Nami アーカイバー、FFmpeg 変換 | ファイルのみ | ファイルのみ（再エンコードされやすい） | ファイルのみ |
| 価格とライセンス | 無料、GPL-3.0 | 無料、Unlicense | 無料（広告あり） | サブスクリプション |

ターミナルのみでファイル取得だけを行う場合は、yt-dlp 単体または `libreget-cli` が適しています。

---

## ダウンロードとインストール

ビルドは[最新リリース](https://github.com/OpenSelena/libreget/releases/latest)から取得できます。デスクトップ版はアプリ内で更新を確認します。

<table>
  <tr>
    <th align="left">システム</th>
    <th align="left">リリースファイル</th>
    <th align="left">パッケージマネージャー</th>
  </tr>
  <tr>
    <td><b>Windows 10 / 11</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64-setup.exe"><code>LibreGet_1.0.2_x64-setup.exe</code></a>（インストーラー）<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/libreget_1.0.2_x64-portable.exe"><code>libreget_1.0.2_x64-portable.exe</code></a>（インストール不要）<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64_en-US.msi"><code>LibreGet_1.0.2_x64_en-US.msi</code></a>（MSI インストーラー）</td>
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
    <td>AppImage は対応する <code>.zsync</code> ファイルで更新</td>
  </tr>
  <tr>
    <td><b>Android 8.0+（API 26+）</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-arm64-v8a.apk"><code>LibreGet_1.0.2_android-arm64-v8a.apk</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-x86_64.apk"><code>LibreGet_1.0.2_android-x86_64.apk</code></a></td>
    <td>Jetpack Compose と Rust によるネイティブアプリ（<code>android-native/</code>）</td>
  </tr>
</table>

### 初回起動時の警告

Windows リリースは SignPath Foundation による `release-signing` ポリシー審査完了まで未署名です。macOS ビルドは未署名かつ未公証です。初回起動時に OS の警告が表示されます。

**Windows.** SmartScreen で **詳細情報** をクリックし、**実行** を選択してください。

**macOS.** アプリケーションフォルダーへ移動後に Gatekeeper で起動がブロックされる場合、ターミナルで次の 2 行を実行してください。

```bash
xattr -cr /Applications/LibreGet.app
codesign --force --deep --sign - /Applications/LibreGet.app
```

その後、通常どおり LibreGet を開きます。

**Debian 12+ / Ubuntu 24.04+ の AppImage.** 既定で FUSE 2 が含まれていません。`sudo apt install libfuse2` を実行するか、`./LibreGet_x.y.z_amd64.AppImage --appimage-extract-and-run` で起動するか、`.deb` パッケージを使用してください。

### Linux のメディアプラグイン

デスクトップ UI は WebKitGTK を使用し、`<video>` と `<audio>` は GStreamer で再生します。GStreamer プラグインが不足していると、メディア要素を開いた際に WebKitGTK の Web プロセスが異常終了することがあります。`.deb` と `.rpm` は依存関係を自動解決します。AppImage や Arch などの最小環境では以下を一度インストールしてください。

```bash
sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav   # Debian, Ubuntu
sudo dnf install gstreamer1-plugins-good gstreamer1-plugins-bad-free gstreamer1-plugin-libav   # Fedora
sudo pacman -S gst-plugins-good gst-plugins-bad gst-libav   # Arch
```

`gstreamer1.0-plugins-good`（`gst-plugins-good`）が WebKitGTK の期待するオーディオシンクを提供し、他の 2 つが H.264 / AAC デコーダーを提供します。

### ポータブルモード

Windows で実行ファイルと同じ場所に空ファイル `portable.txt`（または `.portable`）を作成して再起動すると、設定、DB、Cookie、プラグイン、キャッシュ、yt-dlp、FFmpeg が `AppData` ではなく実行ファイル横の `data` フォルダーへ保存されます。

---

## 最初のダウンロード

1. LibreGet を起動します。初期設定で言語とテーマを選び、yt-dlp と FFmpeg をインストールします。yt-dlp は実行前に SHA-256 で検証されます。
2. 対応 URL、マグネットリンク、または `.torrent` パスをコピーします。
3. ホーム画面の入力ボックスに貼り付けます。サイト判別後にタイトル、サムネイル、形式一覧が表示され、Enter でダウンロードが始まります。

Downloads ページはダウンローダーから速度、フェーズ、残り時間を直接取得して表示します。中断したダウンロードは途中ファイルから再開できます。レート制限時はバックオフ付きで再試行し、HTTP 429 を返すホストでは並列数を自動で下げます。Python 3.10 以降がある場合、yt-dlp を zipapp として起動できます。

<p align="center">
  <img src="assets/readme/downloads.webp" alt="YouTube、Instagram、Bilibili の完了済みダウンロードを解像度、ファイルサイズ、ステータスとともに表示する LibreGet ダウンロード画面" width="900" />
</p>

### グローバルホットキー

どこでリンクをコピーしても **Ctrl+Shift+D**（macOS では **Cmd+Shift+D**）でクリップボードからダウンロードを開始できます。音声のみは **Ctrl+Shift+M**（既定値 `CmdOrCtrl+Shift+M`、有効化まではオフ）です。クリップ用ホットキー（`CmdOrCtrl+Shift+B`）もあります。すべて **Settings > Downloads > Clipboard & hotkeys** で変更できます。

---

## 対応ソース

主要プラットフォームにはネイティブエクストラクターを使い、その他は [yt-dlp](https://github.com/yt-dlp/yt-dlp)（1,800+ サイト）と [gallery-dl](https://github.com/mikf/gallery-dl)（250+ ギャラリーサイト）へ委譲します。

<table>
  <tr>
    <th align="left" colspan="2">カテゴリ</th>
    <th align="left">サイトと形式</th>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="18" height="18" align="absmiddle" alt="オンライン講座" /></td>
    <td valign="middle"><b>オンライン講座</b></td>
    <td valign="middle">組み込み Courses プラグイン経由で Hotmart、Udemy、Kiwify、Skool に対応。Hotmart は OIDC ログイン（<code>check_token</code> フォールバック付き）。Udemy はセクション選択、DRM 件数プレビュー、VTT から SRT 変換、教材ファイル取得、再開時の末尾ゼロトリムに対応。</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="18" height="18" align="absmiddle" alt="動画と音声" /></td>
    <td valign="middle"><b>動画と音声</b></td>
    <td valign="middle">YouTube（動画、プレイリスト、チャンネル、ライブ冒頭から、チャプター、SponsorBlock）、Instagram、TikTok、X/Twitter、Reddit、Twitch（VOD、クリップ、ライブ）、Vimeo、Bluesky、Threads、Pinterest、Douyin、Xiaohongshu</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="18" height="18" align="absmiddle" alt="Bilibili" /></td>
    <td valign="middle"><b>Bilibili（ログイン時）</b></td>
    <td valign="middle">契約プランに応じて 4K、HDR、Dolby Vision、Hi-Res ロスレス、Dolby Atmos に対応。XML/ASS/JSON 弾幕、Kodi/Jellyfin 向け NFO、命名テンプレート、14 種類の URL 種別（動画、番組、cheese 講座、スペース、お気に入り、コレクション、シリーズ、週間人気、後で見る、履歴、フェスティバル）。</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="18" height="18" align="absmiddle" alt="画像ギャラリー" /></td>
    <td valign="middle"><b>画像ギャラリー</b></td>
    <td valign="middle">gallery-dl 経由で 250+ サイトのギャラリーやプロフィールを取得（DeviantArt、Pixiv、ArtStation、Flickr、Tumblr、Imgur、Kemono など）</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/stack.svg?color=%23FFB340" width="18" height="18" align="absmiddle" alt="一括と Nami" /></td>
    <td valign="middle"><b>一括と Nami</b></td>
    <td valign="middle">複数 URL の貼り付けや <code>.txt</code> 読み込みに対応。内蔵の Nami アーカイバーは Instagram、TikTok、X、Facebook などのプロフィール・一括ダウンロードをチェックポイント、フィルター、Cookie、重複排除付きで処理します。</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="18" height="18" align="absmiddle" alt="ファイルと転送" /></td>
    <td valign="middle"><b>ファイルと転送</b></td>
    <td valign="middle"><code>librqbit</code> による <code>.torrent</code> / マグネットリンク、直接 HTTP ファイル、HLS/DASH マニフェスト、単語コードを使った 2 台の LibreGet 間 P2P 転送</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="18" height="18" align="absmiddle" alt="Telegram" /></td>
    <td valign="middle"><b>Telegram</b></td>
    <td valign="middle">組み込み Telegram プラグインで参加チャンネル・グループの写真、動画、ファイル、音声を <code>{download_dir}/LibreGram/{channel_name}/</code> に保存</td>
  </tr>
</table>

既定画質、音声形式（MP3、M4A、Opus、FLAC、WAV）、字幕言語・形式（SRT、VTT、ASS、埋め込み/別ファイル）、サムネイルとメタデータ埋め込み、ファイル名テンプレート、プラットフォーム別整理、既存スキップ、チャプター分割、速度制限、同時実行数、プロキシを設定できます。ルールでチャンネルやホストごとに保存先と画質を振り分けられ、フォローチャンネルはバックグラウンドで新着を確認して自動ダウンロードできます。

<p align="center">
  <img src="assets/readme/settings.webp" alt="Appearance、Typography、Downloads、Network、Cookies、Channels、AI、Plugins、Advanced を備えた LibreGet 設定画面" width="900" />
</p>

---

## ブラウザ拡張機能

コンパニオン拡張機能は [OpenSelena/libreget-extension](https://github.com/OpenSelena/libreget-extension) で管理されています。対応サイト（YouTube、Instagram、TikTok、X、Reddit、Twitch、Pinterest、Bluesky、Telegram、Vimeo、Udemy、Hotmart、Bilibili、SoundCloud）ではクリックまたは **Alt+O** で LibreGet へ送信します。その他のサイトではネットワーク通信から MP4、HLS、DASH、WebM、音声ストリームを検出してポップアップに列挙します。

送信時に Cookie と Referer も転送するため、Instagram ストーリーズ、有料講座、メンバー限定動画などログイン必須の内容も取得できます。Cookie は登録可能ドメイン単位で分離されます（`.com.br` 同士の衝突を防止）。ポップアップには YouTube 向け **Force H.264** スイッチがあります。

オプションの **Deep search** はページの動画プレイヤー API にフックし、通常の通信に出ないプレイリストを捕捉します（有効化時のみ全サイト権限を要求）。スニッファーは HLS サイズ見積もり、映像/音声トラック結合、先頭バイト検査（HTML エラーページの誤保存防止）、取得ルール編集、任意 `management` 権限による拡張機能一覧バックアップに対応しています。

<p align="center">
  <img src="assets/readme/extension.png" alt="ブラウザ拡張機能がローカルで Cookie を LibreGet デスクトップアプリへ送るイメージ" width="100%" />
</p>

### ストアからインストール（Edge / Firefox）

- <img src="assets/readme/icon-edge.svg" width="18" height="18" align="absmiddle" alt="Microsoft Edge" /> **Microsoft Edge**: [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm) からインストール。
- <img src="assets/readme/icon-firefox.svg" width="18" height="18" align="absmiddle" alt="Firefox" /> **Firefox**: [Mozilla Add-ons (AMO)](https://addons.mozilla.org/firefox/addon/libreget/) からインストール。

LibreGet を起動し、**Settings > Plugins > Browser extension** で **Pair extension** をクリックします。

### Chrome、Brave、その他 Chromium 系ブラウザ

Chrome ウェブストア掲載前のため、リリースアーカイブから導入します。

1. LibreGet で **Settings > Plugins > Browser extension** を開き、Chrome / Brave 横の **Download latest** を押すか、[OpenSelena/libreget-extension releases](https://github.com/OpenSelena/libreget-extension/releases/latest) を直接開きます。
2. `libreget-chrome-extension.zip` をダウンロードして展開します（Firefox の一時テストでは `libreget-firefox-extension.zip` を `about:debugging#/runtime/this-firefox` の **一時的なアドオンを読み込む** で読めます）。
3. Chrome / Brave などで `chrome://extensions` を開きます。
4. 右上の **デベロッパー モード** をオンにします。
5. **パッケージ化されていない拡張機能を読み込む** をクリックして展開フォルダーを選択します。
6. LibreGet に戻り、**Settings > Plugins > Browser extension** で **Pair extension** をクリックします。

取得した Cookie は **Settings > Cookies** に表示され、Courses および Instagram / X / Pinterest ツールで再利用されます。Safari は非対応です。

### 手動ペアリングと終了時フォールバック

**Pair extension** がタイムアウトした場合は、拡張機能のオプション画面を開き（アイコン右クリック > オプション）、LibreGet の **Manual pairing** から **Pairing token** を表示・コピーして貼り付けます。ローカルブリッジは `127.0.0.1` のポート `47720`〜`47729` でインストール固有のトークンを使用します。

LibreGet が閉じている間は `libreget://` スキームへフォールバックし、Cookie なしでリンクをキューに追加します。

---

## ツール: 24 カテゴリの 156 機能

Tools の各タイルは [`src/lib/tools/catalog.ts`](src/lib/tools/catalog.ts) に定義された独立 Rust コマンド（JSON 入出力）に対応しています（**127 ready**、**27 beta**、**2 planned**）。検索は英語とポルトガル語のキーワードに対応し（`legenda` で字幕ツールを検索可能）、OS フィルターも備えます。Windows 専用ツールはタイル上に明記されます。

<p align="center">
  <img src="assets/readme/illustration-tools.png" alt="音声、字幕、PDF、画像、ファイル、自動化、スマートフォン、AI、解析ツールのアイコンが入った道具箱を開くペンギンのマスコット" width="900" />
</p>

<p align="center">
  <img src="assets/readme/tools.webp" alt="統一ベクターアイコンの 24 カテゴリを表示する LibreGet ツールハブ：YouTube、音声と字幕、動画編集、オーディオ、Instagram、X、Reddit、Pinterest、Twitch、Bilibili、Spotify、音楽、LinkedIn、ゲーム、PDF、ドキュメント、画像、システム、ファイル、ダウンロード、自動化、スマートフォン、AI、CTF と解析" width="900" />
</p>

ステータス表示: 表記なしは利用可能、*beta* は動作するものの全アカウント種別や環境では未検証、*planned* は未実装のプレースホルダーです。

<table>
  <tr>
    <td><img src="assets/readme/tools-instagram.webp" alt="Instagram ツール：投稿取得、一括取得、リール音声、ストーリーズ、ハイライト、閲覧者、プロフィール表示、HD アイコン、プロフィール取得、片思い、ファン、相互、リムーブ履歴、ゴーストフォロワー、ホワイトリスト、データ書き出し、分析、比較、ハッシュタグ、コメント、いいね、抽選、投稿、予約投稿" /></td>
    <td><img src="assets/readme/tools-x.webp" alt="X / Twitter ツール：投稿取得、スレッド展開、画像化、プロフィール X 線、メディア一括、高度検索、ブックマーク書き出し、片思い、X アーカイブ、Grok" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-pinterest.webp" alt="Pinterest ツール：ピン取得、ボードバックアップ、プロフィールバックアップ、AI・広告除外検索、類似ピン、出典確認、重複検出、カラーパレット、オフラインギャラリー、キーワード候補" /></td>
    <td><img src="assets/readme/tools-pdf.webp" alt="PDF ツール：結合、分割、圧縮、変換、OCR、修復、パスワードと権限、透かしと番号付け、余白切り取り、目次、黒塗り検査、安全化 PDF、PDF から Markdown" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-linkedin.webp" alt="LinkedIn ツール：公式エクスポートからオフラインで読むデータ概要、つながり、メッセージ、プロフィールスコア" /></td>
    <td><img src="assets/readme/tools-ctf.webp" alt="CTF と解析ツール：ハッシュと HMAC、ファイル識別、古典暗号、XOR、エンコーディング、頻度分析" /></td>
  </tr>
</table>

### <img src="https://cdn.simpleicons.org/youtube/FF0000" width="20" height="20" align="absmiddle" alt="YouTube" /> YouTube (11)

- **動画のダウンロード。** ホームと同じエンジンで画質、形式、字幕を選択して保存します。
- **メタデータ。** 動画なしで情報、説明文、サムネイルを保存します。
- **サムネイル。** カバー画像を任意の解像度で保存します。
- **字幕。** 字幕の保存や 2 言語のバイリンガル統合に対応します。
- **コメントとチャプター。** 取得・絞り込み後に JSON / CSV で出力します。
- **ライブチャット。** 配信チャットリプレイを JSON / CSV で保存します。
- **字幕ワークショップ。** 波形、2 点同期、検索置換、自動修正、AI 校正/翻訳を備えた SRT/VTT/ASS エディターです。
- **SponsorBlock。** スポンサー、イントロ、アウトロ区間を確認しスキップ用フラグをコピーします。
- **低評価。** Return YouTube Dislike から高評価・低評価・スコアを取得します。
- **本当のサムネイル。** CDN 上の 25%、50%、75% 地点フレームを表示します。
- **Force H.264。** YouTube を VP9 / AV1 ではなく H.264 に固定する拡張機能スイッチの案内です。

### <img src="https://api.iconify.design/ph/waveform.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="音声と字幕" /> 音声と字幕 (8)

- **文字起こし。** whisper.cpp によるオフライン字幕生成（モデルはオンデマンド取得、macOS で Metal 加速）。
- **テキスト読み上げ。** Microsoft Edge 音声と同期字幕の生成。
- **字幕の翻訳。** AI プロバイダーまたは LibreTranslate でタイミングを保持して SRT を翻訳。
- **字幕からの吹き替え。** SRT から時間合わせの音声トラックを生成し、任意で動画音声を差し替え。*beta*
- **声のクローン**、**声のデザイン**、**ボーカルの分離。** ローカルの VoiceStudio と連携。*beta*
- **音声入力。** グローバルホットキーで話し、whisper の文字起こしをカーソル位置へ入力。*beta*

### <img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="20" height="20" align="absmiddle" alt="動画編集" /> 動画編集 (14)

- **クリップ切り出し。** ローカル動画の一部を切り出してダウンロードキューへ送ります。
- **変換。** Convert プラグインでコンテナ、コーデック、解像度を変更します。
- **サイズ指定圧縮。** 2 パスエンコードで目標サイズ（10 MB、25 MB など）に合わせます。
- **動画から GIF。** パレット最適化 GIF またはアニメ WebP に書き出します。
- **無音カット。** 無音区間を検出して映像と音声を同時に削ります。
- **字幕変換。** SRT/VTT/ASS の相互変換や動画への焼き込み。
- **字幕再同期。** 時間ずれ、フレームレート変換、2 点アンカー同期。
- **動画修復。** FFmpeg によるフリッカー、ノイズ、バンディング軽減。
- **手ぶれ補正。** 2 パス vidstab 補正。
- **写真からステッカー。** WhatsApp / Telegram の制限に収まるステッカーを作成。
- **自動キャプション** と **テキスト読み上げ。** 音声と字幕ツールへのショートカット。
- **画面録画。** FFmpeg による画面・システム音声録画とリプレイバッファー。*beta*
- **タイムラインエディター。** プレースホルダー。*planned*

### <img src="https://api.iconify.design/ph/speaker-high.svg?color=%23F0405A" width="20" height="20" align="absmiddle" alt="オーディオ" /> オーディオ (2)

- **ラウドネス正規化。** 2 パス EBU R128 正規化。
- **ノイズ除去。** RNNoise によるローカルでのヒス・ファン・環境音低減。

### <img src="https://cdn.simpleicons.org/instagram/E4405F" width="20" height="20" align="absmiddle" alt="Instagram" /> Instagram (24)

ブラウザ拡張機能で取得したセッションで動作します。読み取り間隔を調整し、書き込みはレート制限検知で停止します。

- **投稿のダウンロード。** 写真、動画、リール、IGTV、カルーセル。
- **複数リンクダウンロード。** 貼り付けリストや `.txt` からの一括取得。
- **リール音声。** M4A / MP3 のみ保存。
- **ストーリーズ。** 親しい友達を含め既読にせず保存。
- **ハイライト。** 個別または全ハイライトを保存。
- **ストーリーの閲覧者。** 公開中ストーリーの閲覧者を一覧・出力。
- **プロフィールビューアー。** 自己紹介、件数、HD アバター、フォローバック状態。
- **HD プロフィール写真。** フル解像度で保存。
- **プロフィールダウンロード。** 投稿、リール、タグ付け、保存済みを上限付きで取得。
- **フォローを返さない人。** 比較、ホワイトリスト保護、ペース制御フォロー解除。
- **ファン。** 相手のみフォローしている一覧と削除機能。
- **相互フォロー。** 相互にフォローしているアカウント一覧。
- **フォローを外した人。** スナップショット差分で増減を確認。
- **幽霊フォロワー。** いいね・コメント頻度による並べ替え。
- **ホワイトリスト。** フォロー解除候補から除外。
- **データエクスポート。** Meta 公式アーカイブ zip をオフライン解析。
- **プロフィール分析。** エンゲージメント率、頻度、最適時間、ハッシュタグ、人気投稿。
- **プロフィール比較。** 最大 6 アカウントを並列比較。
- **ハッシュタグエクスプローラー。** 投稿数、新着/人気投稿、関連タグとダウンロード。
- **コメント出力。** 絞り込み付き CSV 出力。
- **いいねした人。** 一覧表示と出力。
- **プレゼント抽選。** メンション、キーワード、1 人 1 回条件で抽選。
- **投稿。** セッションまたは Graph API で写真、カルーセル、リール、動画、ストーリー投稿。*beta*
- **予約投稿。** LibreGet 起動中に日時指定で投稿。*beta*

### <picture><source media="(prefers-color-scheme: dark)" srcset="https://cdn.simpleicons.org/x/FFFFFF" /><img src="https://cdn.simpleicons.org/x/000000" width="20" height="20" align="absmiddle" alt="X" /></picture> X / Twitter (10)

公開データはログイン不要で FxTwitter API を使用します。非公開データ（ブックマーク、フォロー、X 上の Grok）は Cookie マネージャーの X セッションを使います。

- **投稿のダウンロード。** 動画、画像、GIF。
- **スレッド展開。** 1 ページへ結合し Markdown、HTML、テキスト出力。
- **投稿の画像化。** PNG として保存。
- **プロフィール X 線。** エンゲージメント、投稿時間、人気投稿、ハッシュタグ分析。
- **プロフィールメディア。** 写真・動画を元画質で取得。
- **高度検索。** 演算子クエリ、トレンド確認、結果出力。
- **ブックマーク出力。** フォルダー付きで JSON、CSV、Markdown、HTML 出力。*beta*
- **フォローを返さない人。** ホワイトリスト対応の比較。*beta*
- **X アーカイブ。** 公式 zip をオフライン解析。
- **Grok。** xAI API または X セッションでライブ検索やスレッド要約。*beta*

### <img src="https://cdn.simpleicons.org/reddit/FF4500" width="20" height="20" align="absmiddle" alt="Reddit" /> Reddit (3)

- **投稿のダウンロード。** 音声付き v.redd.it 動画、ギャラリー、単画像、外部リンク。
- **スレッドアーカイブ。** 投稿とコメントを Markdown、HTML、JSON で保存。
- **データエクスポート閲覧。** Reddit 公式 zip をオフライン要約。

### <img src="https://cdn.simpleicons.org/pinterest/E60023" width="20" height="20" align="absmiddle" alt="Pinterest" /> Pinterest (10)

公開ピンとボードはログイン不要です。Cookie はシークレットボードと保存解除のみ必要です。

- **ピンのダウンロード。** 元画像、MP4 動画、GIF、カルーセル、ストーリー。
- **ボードバックアップ。** 元画像、動画、CSV/JSON メタデータ、差分同期。
- **プロフィールバックアップ。** 公開ボード別フォルダーと作成ピンを保存。
- **AI・広告なし検索。** AI ラベル画像、プロモーションピン、動画を除外して取得。
- **類似ピン。** 「その他のおすすめ」の閲覧、絞り込み、取得。
- **出典検索。** リンク先、作成者、リンク切れ検査、Wayback Machine、逆画像検索。
- **ボード内重複。** 同一/類似ピン検出と任意の保存解除。
- **カラーパレット。** hex、CSS、JSON で抽出。
- **オフラインギャラリー、PDF、CSV。** 検索可能 HTML、PDF ムードボード、CSV 出力。
- **キーワード候補。** 検索候補、絞り込み語、頻出語を取得。

### <img src="https://cdn.simpleicons.org/twitch/9146FF" width="20" height="20" align="absmiddle" alt="Twitch" /> Twitch (2)

- **エモートパック。** Twitch、BTTV、FFZ、7TV のエモートとバッジを提供元別に保存。
- **VOD チャット。** リプレイチャットをピーク付き JSON、CSV、字幕で出力。

### <img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="20" height="20" align="absmiddle" alt="Bilibili" /> Bilibili (2)

動画ダウンロードはホーム画面から行います。ここは弾幕専用ツールです。

- **弾幕エクスポート。** 動画を保存せず XML、ASS、JSON で出力。
- **弾幕焼き込み。** ローカル動画へ弾幕を描画し MP4 出力。

### <img src="https://cdn.simpleicons.org/spotify/1DB954" width="20" height="20" align="absmiddle" alt="Spotify" /> Spotify (2)

- **テーマとカラー。** Spotify デスクトップへ Spicetify テーマ適用。*beta*
- **拡張機能。** Spicetify 拡張機能と Marketplace カスタムアプリ導入。*beta*

### <img src="https://api.iconify.design/ph/music-notes.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="音楽" /> 音楽 (3)

- **プレイリストから M3U。** 出力プレイリストとローカル音声を照合し `.m3u8` / `.pls` を作成。
- **同期歌詞。** LRCLIB から歌詞を取得し `.lrc` を保存。
- **Spotify 履歴。** Spotify データエクスポートをオフライン解析。

### <img src="https://api.iconify.design/simple-icons/linkedin.svg?color=%232E8CE6" width="20" height="20" align="absmiddle" alt="LinkedIn" /> LinkedIn (4)

ログインせず公式 LinkedIn データエクスポートをローカルで解析します。

- **データ概要。** つながり、メッセージ、投稿、広告ターゲティング要約。
- **つながり。** 絞り込み、グループ化、出力。
- **メッセージ。** 会話閲覧とローカル出力。
- **プロフィールスコア。** オフライン充実度チェック。

### <img src="https://api.iconify.design/ph/game-controller.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="ゲーム" /> ゲーム (3)

- **Switch アルバム。** Nintendo Switch SD カードからゲーム名と日付付きで取り込み。
- **クリップ整理。** Game Bar、ShadowPlay、OBS、Steam の録画をゲーム別整理。
- **Linux で動く？** 単一ゲームまたは Steam ライブラリ全体の ProtonDB 評価取得。

### <img src="https://api.iconify.design/ph/file-pdf.svg?color=%23F04850" width="20" height="20" align="absmiddle" alt="PDF" /> PDF (13)

- **結合。** 任意順序で複数 PDF を結合。
- **分割。** ページ抽出または複数ファイルへ分割。
- **圧縮。** ファイルサイズを削減。
- **変換。** PDF と画像 / Word の相互変換。
- **OCR。** スキャン PDF に検索可能テキストを付与。*beta*
- **PDF 修復。** 破損 xref、途中切れ、先頭ゴミバイトを修復再構築。
- **パスワードと権限。** AES-128 暗号化または既知パスワード解除。
- **透かしと番号付け。** テキスト透かしとベイツ番号付与。
- **余白切り取り。** 白い余白を自動または手動でトリミング。
- **目次。** 既存しおりの閲覧やしおり追加。
- **黒塗り検査。** 黒塗りの下に残ったテキストを検出。
- **安全 PDF。** ラスタライズによりスクリプトとフォームを除去。
- **PDF から Markdown。** 見出し・リスト・表付き Markdown 出力。

### <img src="https://api.iconify.design/ph/file-text.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="ドキュメント" /> ドキュメント (5)

- **SlideShare から PDF。** スライドを保存して 1 つの PDF に結合。
- **Google ドキュメント出力。** 公開 Docs / Slides / Sheets を PDF、DOCX、PPTX、XLSX 出力。
- **Calameo ページ。** SVG または JPG 保存。*beta*
- **画像ギャラリー。** gallery-dl 経由で 250+ サイトを取得。
- **Scribd。** プレースホルダー。*planned*

### <img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="20" height="20" align="absmiddle" alt="画像" /> 画像 (9)

- **アップスケール。** Vulkan GPU 上で Real-ESRGAN 2x / 3x / 4x。*beta*
- **リサイズ。** 幅、高さ、フィット、割合による一括変換。
- **サイズ指定圧縮。** 指定 KB 以内で最大品質を探索。
- **メタデータと GPS。** ピクセル非再エンコードで EXIF・カメラ・位置情報を確認/削除。
- **重複写真。** 知覚ハッシュで再圧縮・縮小・トリミング後の重複を検出。
- **スクリーンショット結合。** スクロール撮影画像の重複を除去して結合。
- **アイコンパック。** `favicon.ico`、Web PNG、`apple-touch-icon`、macOS `.icns` 生成。
- **スプライトシート。** 分割、アトラス付きパッキング、一括リサイズ。
- **OCR。** 画像とスライドから文字抽出。*beta*

### <img src="https://api.iconify.design/ph/broom.svg?color=%231A9EB5" width="20" height="20" align="absmiddle" alt="システム" /> システム (10、Windows 専用は明記)

- **キャッシュ掃除。** OS ごとに一時ファイル、ログ、キャッシュを一覧確認後に削除。
- **ディスクアナライザー。** ツリーマップと大容量ファイル一覧、ゴミ箱移動対応。
- **hosts 広告ブロック。** 独自行に触れず専用ブロックで広告・テレメトリードメインを管理。
- **スタートアップ管理。** 起動項目の一覧と切り替え。*beta*
- **アンインストーラー。** アプリと残存ファイル削除。*beta*
- **プライバシーシールド。** Windows のテレメトリー、広告 ID、追跡設定を調整。Windows のみ。*beta*
- **Windows 強化。** hardentools の可逆セキュリティ設定（マクロ、AutoRun、スクリプトホスト、UAC、Defender）。Windows のみ。*beta*
- **Windows デブロート。** プリインストール Store アプリ削除。Windows のみ。*beta*
- **レジストリクリーナー。** `.reg` バックアップ作成後に孤立エントリ削除。Windows のみ。*beta*
- **ソフトウェアアップデーター。** winget、Chocolatey、Scoop で一括更新。Windows のみ。*beta*

### <img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="20" height="20" align="absmiddle" alt="ファイル" /> ファイル (5)

- **重複。** ハッシュ一致による同一ファイル検出。
- **一括リネーム。** 正規表現、連番、大文字小文字変換の事前プレビュー。
- **完全削除。** 削除前に内容を上書き。
- **ファイル検索。** Windows は Everything、macOS は Spotlight、Linux は fd を使用。
- **スリープ防止。** 長時間処理中のスリープを防止。

### <img src="https://api.iconify.design/ph/cloud-arrow-down.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="ダウンロード" /> ダウンロード (2)

- **高速ダウンロード。** aria2 で最大 16 接続、再開、チェックサム検証。
- **HLS / DASH マニフェスト。** カスタム Referer と Cookie 付きで `.m3u8` / `.mpd` を MP4 保存。

### <img src="https://api.iconify.design/ph/cursor-click.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="自動化" /> 自動化 (1)

- **オートクリッカー。** 速度、グローバルホットキー、回数制限、ランダム間隔を設定可能。*beta*

### <img src="https://api.iconify.design/ph/device-mobile.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="スマートフォン" /> スマートフォン (1)

- **スマートフォンへ送信。** ペアリング済み KDE Connect 端末へファイル、リンク、テキスト送信。

### <img src="https://api.iconify.design/ph/sparkle.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="AI" /> AI (6)

- **価格比較。** LiteLLM / models.dev データで各社 LLM 料金を比較。
- **AI 支出。** 日別・モデル別・タスク別のローカル記録。
- **ローカルモデル（Ollama）。** モデルの一覧、取得、削除。
- **テキストの人間らしい書き換え。** 設定した AI プロバイダーで文章を書き換え。*beta*
- **API キー。** ローカル保存、接続テスト、残高確認（OpenRouter、DeepSeek、SiliconFlow、New API）、Claude Code / Codex / Cherry Studio / opencode / `.env` 出力。
- **MCP サーバー。** 拡張機能のペアリングトークンとは別の専用 MCP トークン付きローカルブリッジで 37 ツールを公開。[AI エージェント向け MCP サーバー](#ai-エージェント向け-mcp-サーバー)を参照。*beta*

### <img src="https://api.iconify.design/ph/sword.svg?color=%238B949E" width="20" height="20" align="absmiddle" alt="CTF と解析" /> CTF と解析 (6)

ハッシュ検査、ファイル調査、古典暗号向けのオフラインツールです。

- **ハッシュと HMAC。** テキストやファイルの MD5、SHA 系、CRC-32、HMAC 計算と未知ハッシュ推定。
- **ファイル識別。** マジックバイト、可読文字列、エントロピー、末尾埋め込みデータ確認。
- **古典暗号。** シーザー、ROT13、アトバシュ、ヴィジュネル、レールフェンス暗号の変換と総当たり。
- **XOR。** 単バイトおよび繰り返しキー XOR の適用と推定。
- **エンコーディング。** base64、base32、hex、URL、HTML エンティティ、2 進数、モールス変換と判定。
- **頻度分析。** 文字ヒストグラム、エントロピー、一致指数計算。

AI ツールは **Settings > AI** のプロバイダー（OpenAI、Anthropic、Ollama / LM Studio 等の OpenAI 互換エンドポイント）を使用します。キーはローカルディスクのみに保存されログ出力されません。

---

## AI エージェント向け MCP サーバー

<p align="center">
  <img src="assets/readme/illustration-agents.png" alt="ターミナル前で小さなロボットとファイルやリンクをやり取りするペンギンのマスコット" width="900" />
</p>

**Tools > AI > MCP server** で有効化すると、ローカルブリッジ（`127.0.0.1:47720`〜`47729`）上の Streamable HTTP JSON-RPC（`POST /mcp`）で **37 ツール** を公開します。ブラウザ拡張機能のペアリングトークンとは別の専用 MCP トークンで保護されており（ペアリングトークンは拒否されます）、MCP トークンや生成されたクライアント設定は **Tools > AI > MCP server** から取得できます。*beta*

公開ツール:
- キュー/ダウンロード: `download_url`、`download_enqueue`、`downloads_queue`、`download_status`、`download_cancel`、`download_pause`、`download_resume`、`aria2_download`、`gallery_download`
- YouTube / X / Instagram: `youtube_sponsorblock`、`youtube_dislikes`、`x_post`、`x_thread`、`x_profile`、`x_search`、`x_trends`、`instagram_profile`
- PDF / 画像 / 音声: `pdf_info`、`pdf_merge`、`pdf_split`、`pdf_text`、`pdf_render`、`pdf_sanitize`、`tts_speak`、`transcribe`、`image_resize`、`ocr`
- ファイル / システム: `find_duplicates`、`file_search`、`disk_volumes`、`disk_scan`、`clean_scan`、`startup_items`、`installed_apps`
- AI: `ai_prices`、`ai_keys`、`humanize`

設定画面には Claude Code、Claude Desktop、Cursor、VS Code、Goose、Codex 向けの設定スニペットが表示されます。

---

## 組み込みプラグイン

3 つのコアプラグインは `src-tauri/plugins/` に配置され、デスクトップバイナリへ直接コンパイルされるため、外部取得や ABI 不一致は起きません。Marketplace でバージョン、作者、説明、有効スイッチ、権限を確認できます。

<p align="center">
  <img src="assets/readme/marketplace.webp" alt="Media Converter v1.0.3、Course Downloader v1.4.1、Telegram Downloader v1.2.1 を表示する LibreGet Marketplace" width="900" />
</p>

### <img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="Courses" /> Courses (`v1.4.1`)

**Hotmart**、**Udemy**、**Kiwify**、**Skool** に対応。アプリ内 WebView、拡張機能の Cookie、または対応箇所でのアカウント情報でログインします。Hotmart は OIDC ログイン（`check_token` フォールバック付き）に対応し、無料商品、クラブ限定アクセス、外部リンクも一覧表示します。Udemy は開始前にセクション選択と DRM 講義数を表示し、VTT から SRT への変換、HLS 高解像度確認、末尾ゼロトリム再開、コース資料保存を行います。DRM 保護講義はスキップされ報告されます。

### <img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="20" height="20" align="absmiddle" alt="Telegram" /> Telegram (`v1.2.1`)

QR コードまたは電話番号でログインします。参加チャンネル・グループを閲覧し、写真、動画、ドキュメント、音声で絞り込み、検索・進捗付きダウンロードを実行できます。保存先は `{download_dir}/LibreGram/{channel_name}/` です。

### <img src="https://api.iconify.design/ph/arrows-clockwise.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="Convert" /> Convert (`v1.0.3`)

オフラインで FFmpeg による動画・音声変換（コンテナ、コーデック、解像度、ビットレート、圧縮）を実行します。対応環境では GPU アクセラレーションを使います。

---

## その他の機能

- ページ、設定、ツールへ素早く移動するコマンドパレット（**Ctrl+K** / **Cmd+K**）。
- コピーしたリンクをトーストからキューへ追加するクリップボード検出。
- 拡張機能または `cookies.txt` から取り込み、ドメインごとにテストできる Cookie マネージャー。
- **Settings > AI** での URL 字幕要約（short / balanced / detailed、出力言語指定可）。
- 2 台の LibreGet 間で単語コードを使う P2P ファイル転送。
- トレイアイコン、OS 起動時の自動起動、最小化起動、ダウンロード中のスリープ防止。
- 完了・失敗ダウンロードごとの編集可能な yt-dlp コマンド履歴。
- 14 テーマ（`dark`、`light`、Catppuccin 4 種、`one-dark-pro`、`dracula`、NyxVamp 3 種、E-ink 3 種）＋ `system`。
- 12 言語: 英語、ポルトガル語、スペイン語、フランス語、イタリア語、ギリシャ語、ロシア語、日本語、ペルシャ語、ラオ語、簡体字中国語、繁体字中国語。
- Windows（x64）、macOS（Apple Silicon / Intel）、Linux（x86_64 / ARM64）ビルドに加え、Android ネイティブ APK（`arm64-v8a` / `x86_64`）。

---

## プライバシーと制限

<p align="center">
  <img src="assets/readme/illustration-privacy.png" alt="盾の中で緑の南京錠付きノートパソコンを持つペンギンのマスコット" width="700" />
</p>

処理はローカルマシンで実行されます。アカウント不要で、ダウンロード内容の中継サーバーやテレメトリーもありません。Cookie と API キーはローカルプロフィールに残ります。外部通信は指定したサイト、更新確認やツール取得のための GitHub、AI 機能利用時に設定した AI プロバイダーへのみ発生します。

LibreGet はユーザー自身のログインセッションで閲覧可能な内容だけを取得します。DRM 回避、ペイウォール突破、認証情報共有は行わず、DRM 保護講義はスキップして報告します。著作権および各サービスの利用規約を守って使用してください。詳細はアプリ内の **About > Terms & ethics** にあります。

---

## よくある質問

**LibreGet は無料ですか？**
はい。GPL-3.0 ライセンスで、有料プラン、広告、アカウント要求はありません。

**LibreGet は yt-dlp の GUI だけですか？**
いいえ。yt-dlp が 1,800+ サイトを扱い、LibreGet がその導入・検証・更新を担ったうえで、ネイティブエクストラクター、Nami アーカイバー、再開可能キュー、156 の Tools 機能、Courses / Telegram / Convert プラグインを提供します。

**購入した Udemy や Hotmart の講座をダウンロードできますか？**
はい。組み込み Courses プラグインが Hotmart、Udemy、Kiwify、Skool に対応します。アプリからログインして講座（Udemy はセクションも）を選んで保存できます。DRM 保護講義はスキップされ報告されます。

**Instagram のストーリーズ、親しい友達、ハイライトは取得できますか？**
はい。拡張機能で取得したセッションを使い、既読にせず保存します。

**X の動画、スレッド、プロフィールメディアは取得できますか？**
はい。公開投稿はログイン不要です。ブックマーク、フォロー一覧、Grok は X セッションが必要です。

**Pinterest ボードを元画質でバックアップできますか？**
はい。動画、セクション、Cookie 使用のシークレットボード、差分同期に対応します。

**中断したダウンロードは再開できますか？**
はい。途中ファイルを保持して再開し、レート制限時はバックオフ再試行します。

**対応出力形式は？**
動画は MP4 / MKV / WebM、音声は MP3 / M4A / Opus / FLAC / WAV、字幕は SRT / VTT / ASS（埋め込みまたは別ファイル）。

**Python、Node、ターミナルは必要ですか？**
いいえ。インストールして起動するだけで使えます。ターミナルが必要なのは macOS 初回起動時の Gatekeeper 解除のみです。

**Android アプリはありますか？**
はい。Android 8.0+（API 26+）向けの `LibreGet_x.y.z_android-arm64-v8a.apk` と `LibreGet_x.y.z_android-x86_64.apk` がリリースに含まれます。

**AI エージェントから操作できますか？**
はい。**Tools > AI > MCP server** を有効にすると、`POST /mcp` 経由で 37 ツールを Claude Code、Claude Desktop、Cursor、VS Code、Goose、Codex に公開できます。

**オフラインで動画を字幕に文字起こしできますか？**
はい。**Tools > Speech and subtitles > Transcribe** がローカルで whisper.cpp を実行します。

**USB メモリから動かせますか？**
はい。Windows で実行ファイル横に空の `portable.txt` を置くだけです。

**Linux のどのパッケージを選ぶべきですか？**
Debian / Ubuntu は `.deb`、Fedora / openSUSE / RHEL 系は `.rpm`、その他は `.AppImage` です。`x86_64` と `ARM64` が公開されています。Flathub には掲載されていません。

---

## コマンドライン

`libreget-cli` は各リリースに Windows（`x86_64-pc-windows-msvc`）、macOS（`aarch64-apple-darwin`、`x86_64-apple-darwin`）、Linux（`x86_64-unknown-linux-gnu`、`aarch64-unknown-linux-gnu`）向けで同梱されます。[最新リリース](https://github.com/OpenSelena/libreget/releases/latest)から `libreget-cli-<version>-<target>` を取得してください。

```bash
libreget-cli info <url>                                # タイトル、形式、サイズ確認
libreget-cli download <url> -q 1080 -o ~/Videos
libreget-cli download <url> --audio-only --subs en,ja
libreget-cli batch links.txt -m 3                      # 1 行 1 URL、並列 3
libreget-cli search "rust async" -n 20 --json          # YouTube/SoundCloud 検索 (NDJSON)
libreget-cli archive <url> --dest ~/Archive --max-gb 5 # 再開可能なチャンネル/プレイリスト/検索アーカイブ
libreget-cli import-cookies cookies.txt                # Netscape 形式
```

グローバルフラグ: `--json`、`--proxy <url>`。

Instagram では投稿の URL `https://www.instagram.com/p/SHORTCODE/` または個別のストーリーズの URL `https://www.instagram.com/stories/USERNAME/NUMERIC_ID/` を指定します。ストーリーズを閲覧できるアカウントをデフォルトのアカウントとしてインポートしてください。対象が見つからない場合、期限切れの場合、一意に特定できない場合は、アカウントのストーリーズを一括ダウンロードせずにエラーで終了します。Instagram からの直接ダウンロードでは `--audio-only` は使えません。

`libreget-cli --json info URL` でダウンロード前に種類を確認できます。写真は `Photo`、カルーセルは `Carousel` と表示され、カルーセルの項目数は `format_count` に入ります。カルーセルの `--json download` の最終レコードには、投稿順のファイルパス一覧が `file_paths` に、最後のファイルのパスが `file_path` に入ります。個別のストーリーズでは、どちらのコマンドも確認済みの `story_id` を 10 進数の文字列で返します。

---

## ソースからのビルド

ローカルビルドには [Rust](https://rustup.rs/)（[`rust-toolchain.toml`](rust-toolchain.toml) で `1.97.0` 固定）、[Node.js](https://nodejs.org/) 18+、[pnpm](https://pnpm.io/)（`package.json` で `10.29.3`）が必要です。

```bash
git clone https://github.com/OpenSelena/libreget.git
cd libreget
pnpm install
pnpm tauri dev
```

<details>
<summary>Linux のビルド依存関係</summary>

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf libasound2-dev libpipewire-0.3-dev clang libclang-dev
```

</details>

メンテナーのアップデーター署名鍵なしの本番ビルド:

```bash
pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

`courses`、`telegram`、`convert` プラグインは `src-tauri/plugins/` に置かれ、デスクトップバイナリへ組み込まれます。

---

## コード署名ポリシー

Windows の無料コード署名は [SignPath.io](https://about.signpath.io) へ申請しており、証明書は [SignPath Foundation](https://signpath.org) から発行されます。現在 `release-signing` ポリシーの審査待ちのため、Windows リリース成果物は未署名です。

- **コミッターおよびレビュアー**: [OpenSelena オーナー](https://github.com/orgs/OpenSelena/people?query=role%3Aowner)（`igect`、`ebnycuhie`）
- **承認者**: [OpenSelena オーナー](https://github.com/orgs/OpenSelena/people?query=role%3Aowner)（`igect`、`ebnycuhie`）
- **プライバシーポリシー**: [プライバシーと制限](#プライバシーと制限)を参照してください。

---

## クレジット

LibreGet は以下を利用しています:
- [yt-dlp](https://github.com/yt-dlp/yt-dlp)、[FFmpeg](https://ffmpeg.org/)、[gallery-dl](https://github.com/mikf/gallery-dl)、[aria2](https://aria2.github.io/)
- トレント用の [librqbit](https://github.com/ikatson/rqbit)
- ローカル文字起こし用の [whisper.cpp](https://github.com/ggerganov/whisper.cpp)
- [Tauri 2](https://tauri.app/)、[Rust](https://www.rust-lang.org/)、[SvelteKit](https://kit.svelte.dev/)（Svelte 5）
- [cat-catch](https://github.com/xifangczy/cat-catch)、[SponsorBlock](https://sponsor.ajay.app/)、[Return YouTube Dislike](https://returnyoutubedislike.com/)、[FxTwitter](https://github.com/FxEmbed/FxEmbed)、[Spicetify](https://spicetify.app/)

LibreGet は [OmniGet](https://github.com/tonhowtf/omniget) の独立フォークであり、OmniGet や Antonio Leandro とは無関係です。保守とリリースは [Igect](https://github.com/igect) が行っています。

---

## コントリビュートと翻訳

バグ報告とプルリクエストは [Issues](https://github.com/OpenSelena/libreget/issues) と [Pull requests](https://github.com/OpenSelena/libreget/pulls) へお寄せください。コミュニティサポートは [Telegram](https://t.me/OpenSelena) にあります。

[コントリビュートガイド](CONTRIBUTING.md) · [アクセシビリティ](ACCESSIBILITY.md) · [行動規範](CODE_OF_CONDUCT.md) · [セキュリティポリシー](SECURITY.md) ([igect@vk.com](mailto:igect@vk.com))

翻訳は [Weblate](https://hosted.weblate.org/engage/libreget/) で管理しています。コードとドキュメントの PR は `dev` ブランチ向けに出してください。

ペンギンのマスコットは LibreGet に帰属します。許可なく商用利用したり、誤解を招く第三者フォークへ同梱したりしないでください。

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily-rust.svg" alt="OpenSelena/libreget: Rust 本日のリポジトリ #2 | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily.svg" alt="OpenSelena/libreget: 本日のリポジトリ #3 | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly-rust.svg" alt="OpenSelena/libreget: Rust 今週のリポジトリ #3 | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly.svg" alt="OpenSelena/libreget: 今週のリポジトリ #16 | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://star-history.com/#OpenSelena/libreget&Date"><img src="https://api.star-history.com/svg?repos=OpenSelena/libreget&type=Date" alt="OpenSelena/libreget のスター履歴" width="600" /></a>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><b>LibreGet をダウンロード</b></a> · <a href="LICENSE">GPL-3.0</a>
</p>
