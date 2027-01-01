<!--
Ключевые слова для поиска:
LibreGet: бесплатный загрузчик медиа и набор утилит с открытым кодом для Windows, macOS, Linux и Android.
загрузчик онлайн-курсов, загрузчик youtube, загрузчик youtube music, yt-dlp gui, загрузчик instagram,
загрузчик сторис instagram, загрузчик reels, загрузчик видео x, загрузчик twitter, загрузчик pinterest,
бэкап досок pinterest, загрузчик tiktok, загрузчик reddit, загрузчик vod twitch, загрузчик bilibili,
загрузчик telegram, торрент-клиент, magnet, загрузчик субтитров, транскрибация whisper, синтез речи,
инструменты pdf, восстановление pdf, pdf в markdown, сжатие изображений, сжатие видео, видео в gif,
инструменты ctf, сервер mcp, архиватор nami, tauri, rust, svelte.
-->

<p align="center">
  <img src="assets/readme/hero.webp" alt="LibreGet: вставьте ссылку и получите файл. Поле URL с кнопкой Paste, значки Windows, macOS, Linux и Android и маскот-пингвин рядом с оранжевой коробкой загрузки." width="100%" />
</p>

<h1 align="center">LibreGet</h1>

<p align="center">
  <a href="README.md">English</a>
  · <a href="README.ja.md">日本語</a>
  · <a href="README_pt_br.md">Português (BR)</a>
  · <b>Русский</b>
  · <a href="README_zh_CN.md">简体中文</a>
</p>

<p align="center">
  <b>Менеджер загрузок с открытым кодом для YouTube, Instagram, X, Pinterest, TikTok, Bilibili, онлайн-курсов, Telegram, торрентов и 1 800+ сайтов через yt-dlp.<br/>Сохраняйте, транскрибируйте, конвертируйте и организуйте медиа офлайн на Windows, macOS, Linux и Android.</b>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><img src="https://img.shields.io/github/v/release/OpenSelena/libreget?style=for-the-badge&label=release&color=F28500" alt="Последний релиз" /></a>
  <a href="https://github.com/OpenSelena/libreget/releases"><img src="https://img.shields.io/github/downloads/OpenSelena/libreget/total?style=for-the-badge&label=downloads&color=1E6FE8" alt="Всего загрузок" /></a>
  <a href="https://github.com/OpenSelena/libreget/stargazers"><img src="https://img.shields.io/github/stars/OpenSelena/libreget?style=for-the-badge&color=FFD426" alt="Звёзды на GitHub" /></a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2AA845?style=for-the-badge" alt="Лицензия GPL-3.0" /></a>
  <a href="https://t.me/OpenSelena"><img src="https://img.shields.io/badge/Telegram-channel-2CA5E0?style=for-the-badge&logo=telegram&logoColor=white" alt="Канал в Telegram" /></a>
  <a href="https://hosted.weblate.org/engage/libreget/"><img src="https://img.shields.io/weblate/progress/libreget?server=https%3A%2F%2Fhosted.weblate.org&style=for-the-badge&logo=weblate&logoColor=white" alt="Статус перевода" /></a>
</p>

<p align="center">
  <a href="https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm"><img src="assets/readme/badge-edge.svg" alt="Microsoft Edge Add-ons" /></a>
  <a href="https://addons.mozilla.org/firefox/addon/libreget/"><img src="assets/readme/badge-firefox.svg" alt="Firefox Add-ons" /></a>
</p>

<p align="center">
  <a href="#скачать-и-установить"><img src="https://img.shields.io/badge/Download_LibreGet-v1.0.2-F28500?style=for-the-badge" alt="Скачать LibreGet" height="40" /></a>
  &nbsp;
  <a href="#инструменты-156-утилит-в-24-категориях"><img src="https://img.shields.io/badge/See_the_156_tools-24_categories-3D5BF0?style=for-the-badge" alt="Открыть раздел инструментов" height="40" /></a>
</p>

<p align="center">
  <a href="https://github.com/igect">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme/created-by-dark.svg" />
      <source media="(prefers-color-scheme: light)" srcset="assets/readme/created-by-light.svg" />
      <img src="assets/readme/created-by-light.svg" alt="Создано Igect" height="44" />
    </picture>
  </a>
</p>

---

## Содержание

- [Обзор](#обзор)
- [Скачать и установить](#скачать-и-установить)
- [Первая загрузка](#первая-загрузка)
- [Поддерживаемые источники](#поддерживаемые-источники)
- [Расширение для браузера](#расширение-для-браузера)
- [Инструменты: 156 утилит в 24 категориях](#инструменты-156-утилит-в-24-категориях)
- [MCP-сервер для ИИ-агентов](#mcp-сервер-для-ии-агентов)
- [Встроенные плагины](#встроенные-плагины)
- [Другие возможности](#другие-возможности)
- [Приватность и ограничения](#приватность-и-ограничения)
- [Частые вопросы](#частые-вопросы)
- [Командная строка](#командная-строка)
- [Сборка из исходников](#сборка-из-исходников)
- [Политика подписи кода](#политика-подписи-кода)
- [Благодарности](#благодарности)
- [Участие и переводы](#участие-и-переводы)

---

## Обзор

LibreGet объединяет отдельные скрипты, односайтовые веб-сервисы и ручной экспорт cookies в одном десктопном окне. Вставьте URL, проверьте заголовок, превью и форматы, затем запустите загрузку. В том же приложении работают очередь с докачкой, архиватор профилей Nami, плагины Courses и Telegram, офлайн-конвертер медиа и 156 локальных утилит.

yt-dlp, FFmpeg, aria2 и gallery-dl устанавливаются и обновляются внутри приложения. На десктопе yt-dlp проверяется по SHA-256 перед запуском.

<p align="center">
  <img src="assets/readme/home.webp" alt="Главный экран LibreGet с полем ввода URL, кнопкой Paste и боковой панелью" width="900" />
</p>

<p align="center">
  <img src="assets/readme/workflow.png" alt="Схема работы LibreGet: вставьте ссылку, определите сайт, выполните нативный экстрактор или yt-dlp и сохраните файл в папку" width="100%" />
</p>

### Сравнение

| | LibreGet | Только yt-dlp | Односайтовые веб-загрузчики | Платные загрузчики курсов |
|---|---|---|---|---|
| Сайты | Нативные экстракторы для курсов, Instagram, X, Pinterest, Bilibili, Telegram и торрентов, плюс 1 800+ через yt-dlp | 1 800+ | Один | Одна-две платформы |
| Установка | Один установщик или архив | Python, PATH, FFmpeg, флаги | Нет | Установщик и ключ лицензии |
| Контент с входом | Cookies браузера через расширение или `cookies.txt` | Ручной экспорт `--cookies` | Редко | Иногда |
| Очередь | Докачка, backoff, правила маршрутизации, отслеживаемые каналы, редактируемая команда | Одна команда за раз | Нет | По-разному |
| Доп. утилиты | 156 инструментов в 24 категориях, архиватор Nami, конвертер FFmpeg | Только файлы | Только файлы, часто с перекодированием | Только файлы |
| Цена и лицензия | Бесплатно, GPL-3.0 | Бесплатно, Unlicense | Бесплатно с рекламой | Подписка |

Если вы работаете только в терминале и вам нужны лишь исходные файлы, подойдут yt-dlp или `libreget-cli`.

---

## Скачать и установить

Сборки доступны на странице [последнего релиза](https://github.com/OpenSelena/libreget/releases/latest). Десктопные версии проверяют обновления внутри приложения.

<table>
  <tr>
    <th align="left">Система</th>
    <th align="left">Файлы релиза</th>
    <th align="left">Пакетный менеджер</th>
  </tr>
  <tr>
    <td><b>Windows 10 / 11</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64-setup.exe"><code>LibreGet_1.0.2_x64-setup.exe</code></a> (установщик)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/libreget_1.0.2_x64-portable.exe"><code>libreget_1.0.2_x64-portable.exe</code></a> (без установки)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64_en-US.msi"><code>LibreGet_1.0.2_x64_en-US.msi</code></a> (MSI-пакет)</td>
    <td><code>winget install -e --id OpenSelena.LibreGet</code></td>
  </tr>
  <tr>
    <td><b>macOS 10.15+</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_aarch64.dmg"><code>LibreGet_1.0.2_aarch64.dmg</code></a> (Apple Silicon)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64.dmg"><code>LibreGet_1.0.2_x64.dmg</code></a> (Intel)</td>
    <td><code>brew install --cask OpenSelena/tap/libreget</code></td>
  </tr>
  <tr>
    <td><b>Linux</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_amd64.deb"><code>LibreGet_1.0.2_amd64.deb</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_arm64.deb"><code>LibreGet_1.0.2_arm64.deb</code></a> (Debian, Ubuntu)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet-1.0.2-1.x86_64.rpm"><code>LibreGet-1.0.2-1.x86_64.rpm</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet-1.0.2-1.aarch64.rpm"><code>LibreGet-1.0.2-1.aarch64.rpm</code></a> (Fedora, openSUSE, семейство RHEL)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_amd64.AppImage"><code>LibreGet_1.0.2_amd64.AppImage</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_aarch64.AppImage"><code>LibreGet_1.0.2_aarch64.AppImage</code></a></td>
    <td>AppImage обновляется через соответствующие файлы <code>.zsync</code></td>
  </tr>
  <tr>
    <td><b>Android 8.0+ (API 26+)</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-arm64-v8a.apk"><code>LibreGet_1.0.2_android-arm64-v8a.apk</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-x86_64.apk"><code>LibreGet_1.0.2_android-x86_64.apk</code></a></td>
    <td>Нативное приложение на Jetpack Compose и Rust (<code>android-native/</code>)</td>
  </tr>
</table>

### Предупреждения при первом запуске

Релизы для Windows пока не подписаны, поскольку SignPath Foundation завершает проверку политики `release-signing`. Сборки для macOS не подписаны и не нотаризованы. При первом запуске ОС покажет предупреждение.

**Windows.** В окне SmartScreen нажмите **Подробнее**, затем **Выполнить в любом случае**.

**macOS.** Если после переноса в Программы Gatekeeper блокирует приложение или пишет, что оно повреждено, выполните в Терминале:

```bash
xattr -cr /Applications/LibreGet.app
codesign --force --deep --sign - /Applications/LibreGet.app
```

Затем откройте LibreGet как обычно.

**Linux AppImage на Debian 12+ и Ubuntu 24.04+.** В этих выпусках нет FUSE 2. Установите `sudo apt install libfuse2`, запустите `./LibreGet_x.y.z_amd64.AppImage --appimage-extract-and-run` или выберите пакет `.deb`.

### Медиаплагины Linux

Интерфейс работает через WebKitGTK, который воспроизводит `<video>` и `<audio>` средствами GStreamer. Без плагинов GStreamer веб-процесс WebKitGTK может аварийно завершиться при открытии медиаплеера. Пакеты `.deb` и `.rpm` тянут зависимости сами; для AppImage и минимальных систем (например Arch) установите один раз:

```bash
sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav   # Debian, Ubuntu
sudo dnf install gstreamer1-plugins-good gstreamer1-plugins-bad-free gstreamer1-plugin-libav   # Fedora
sudo pacman -S gst-plugins-good gst-plugins-bad gst-libav   # Arch
```

`gstreamer1.0-plugins-good` (`gst-plugins-good`) даёт аудиовывод для WebKitGTK, а два других пакета содержат декодеры H.264 и AAC.

### Портативный режим

На Windows создайте пустой файл `portable.txt` (или `.portable`) рядом с исполняемым файлом и перезапустите приложение. Настройки, база данных, cookies, плагины, кэши, yt-dlp и FFmpeg переместятся в папку `data` рядом с `.exe` вместо `AppData`.

---

## Первая загрузка

1. Запустите LibreGet. Мастер спросит язык и тему, затем установит yt-dlp и FFmpeg. Перед запуском yt-dlp проверяется по SHA-256.
2. Скопируйте поддерживаемый URL, magnet-ссылку или путь к `.torrent`.
3. Вставьте его в поле на главном экране. LibreGet определит сайт, загрузит заголовок, превью и форматы и начнёт загрузку по Enter.

Страница «Загрузки» читает скорость, этап и ETA напрямую от загрузчика. Прерванные загрузки продолжаются из частичных файлов. При ограничении скорости выполняется повтор с backoff, а параллелизм на хост снижается при HTTP 429. Если установлен Python 3.10 или новее, yt-dlp может запускаться как zipapp без распаковки отдельного бинарника при каждом старте.

<p align="center">
  <img src="assets/readme/downloads.webp" alt="Страница загрузок LibreGet с завершёнными загрузками с YouTube, Instagram и Bilibili: разрешение, размер файла и статус" width="900" />
</p>

### Глобальные горячие клавиши

Скопируйте ссылку и нажмите **Ctrl+Shift+D** (**Cmd+Shift+D** на macOS) для загрузки из буфера обмена. **Ctrl+Shift+M** сохраняет только аудио (по умолчанию `CmdOrCtrl+Shift+M`, выключена до ручного включения). Также есть клавиша клипа (`CmdOrCtrl+Shift+B`). Все три меняются в **Настройки > Загрузки > Буфер обмена и горячие клавиши**.

---

## Поддерживаемые источники

LibreGet использует нативные экстракторы для основных платформ и передаёт остальные [yt-dlp](https://github.com/yt-dlp/yt-dlp) (1 800+ сайтов) и [gallery-dl](https://github.com/mikf/gallery-dl) (250+ галерей).

<table>
  <tr>
    <th align="left" colspan="2">Категория</th>
    <th align="left">Сайты и форматы</th>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="18" height="18" align="absmiddle" alt="Онлайн-курсы" /></td>
    <td valign="middle"><b>Онлайн-курсы</b></td>
    <td valign="middle">Hotmart, Udemy, Kiwify и Skool через встроенный плагин Courses. Hotmart использует OIDC-вход (с резервом <code>check_token</code>). Udemy поддерживает выбор разделов, подсчёт DRM-уроков, конвертацию VTT в SRT, ресурсы курса и обрезку нулевого хвоста при докачке.</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="18" height="18" align="absmiddle" alt="Видео и аудио" /></td>
    <td valign="middle"><b>Видео и аудио</b></td>
    <td valign="middle">YouTube (видео, плейлисты, каналы, эфир с начала, главы, SponsorBlock), Instagram, TikTok, X/Twitter, Reddit, Twitch (VOD, клипы, эфир), Vimeo, Bluesky, Threads, Pinterest, Douyin, Xiaohongshu</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="18" height="18" align="absmiddle" alt="Bilibili" /></td>
    <td valign="middle"><b>Bilibili (с входом)</b></td>
    <td valign="middle">4K, HDR, Dolby Vision, Hi-Res без потерь и Dolby Atmos согласно подписке. Данмаку в XML, ASS или JSON, NFO для Kodi и Jellyfin, шаблоны имён и 14 типов URL (видео, бангуми, курсы cheese, профиль, избранное, коллекции, серии, недельный топ, посмотреть позже, история, фестиваль).</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="18" height="18" align="absmiddle" alt="Галереи изображений" /></td>
    <td valign="middle"><b>Галереи изображений</b></td>
    <td valign="middle">Галереи и профили с 250+ сайтов через gallery-dl (DeviantArt, Pixiv, ArtStation, Flickr, Tumblr, Imgur, Kemono и другие)</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/stack.svg?color=%23FFB340" width="18" height="18" align="absmiddle" alt="Пакетно и Nami" /></td>
    <td valign="middle"><b>Пакетно и Nami</b></td>
    <td valign="middle">Вставьте список ссылок или загрузите <code>.txt</code>. Встроенный архиватор Nami скачивает профили и пакеты (включая Instagram, TikTok, X и Facebook) с контрольными точками, фильтрами, cookies и дедупликацией по архиву.</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="18" height="18" align="absmiddle" alt="Файлы и передача" /></td>
    <td valign="middle"><b>Файлы и передача</b></td>
    <td valign="middle">Файлы <code>.torrent</code> и magnet-ссылки через <code>librqbit</code>, прямые HTTP-файлы, манифесты HLS и DASH и P2P-передача файлов между двумя установками LibreGet по коду из слов</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="18" height="18" align="absmiddle" alt="Telegram" /></td>
    <td valign="middle"><b>Telegram</b></td>
    <td valign="middle">Фото, видео, файлы и аудио из ваших каналов и групп, сохраняемые в <code>{download_dir}/LibreGram/{channel_name}/</code> через встроенный плагин Telegram</td>
  </tr>
</table>

Доступны постоянные параметры: качество по умолчанию, формат аудио (MP3, M4A, Opus, FLAC, WAV), языки и формат субтитров (SRT, VTT, ASS, встроенные или рядом), встраивание обложки и метаданных, шаблон имени, сортировка по платформам, пропуск существующих, деление по главам, лимит скорости, число параллельных загрузок и прокси. Правила направляют каналы и хосты в выбранную папку и качество. Отслеживаемые каналы проверяются в фоне и могут качать новинки автоматически.

<p align="center">
  <img src="assets/readme/settings.webp" alt="Боковая панель настроек LibreGet с разделами Внешний вид, Типографика, Загрузки, Сеть, Cookies, Каналы, ИИ, Плагины и Дополнительно" width="900" />
</p>

---

## Расширение для браузера

Расширение поддерживается в [OpenSelena/libreget-extension](https://github.com/OpenSelena/libreget-extension). Оно распознаёт поддерживаемые страницы (YouTube, Instagram, TikTok, X, Reddit, Twitch, Pinterest, Bluesky, Telegram, Vimeo, Udemy, Hotmart, Bilibili, SoundCloud) и отправляет их в LibreGet кликом или по **Alt+O**. На остальных сайтах оно перехватывает потоки MP4, HLS, DASH, WebM и аудио и показывает их во всплывающем окне.

Вместе со ссылкой передаются cookies и referer, что позволяет загружать сторис Instagram, купленные курсы и видео для участников. Cookies группируются по регистрируемому домену (сайты `.com.br` не смешиваются). В окне расширения есть переключатель **Force H.264** для YouTube.

Необязательный режим **Deep search** подключается к API плеера страницы для поиска плейлистов вне обычных сетевых запросов и запрашивает доступ ко всем сайтам только при включении. Сниффер оценивает размер HLS-потока, объединяет раздельные видео и аудио дорожки, проверяет первые байты против сохранения HTML-ошибок, позволяет править правила захвата и предлагает резервную копию списка расширений через право `management`.

<p align="center">
  <img src="assets/readme/extension.png" alt="Иллюстрация локальной отправки cookies из расширения браузера в десктопное приложение LibreGet" width="100%" />
</p>

### Установка из магазинов (Edge и Firefox)

- <img src="assets/readme/icon-edge.svg" width="18" height="18" align="absmiddle" alt="Microsoft Edge" /> **Microsoft Edge**: [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm).
- <img src="assets/readme/icon-firefox.svg" width="18" height="18" align="absmiddle" alt="Firefox" /> **Firefox**: [Mozilla Add-ons (AMO)](https://addons.mozilla.org/firefox/addon/libreget/).

Запустите LibreGet, откройте **Настройки > Плагины > Расширение для браузера** и нажмите **Связать расширение**.

### Chrome, Brave и другие браузеры Chromium

Публикации в Chrome Web Store пока нет. Установите из архива релиза:

1. В LibreGet откройте **Настройки > Плагины > Расширение для браузера** и нажмите **Download latest** рядом с Chrome / Brave либо перейдите к [релизам OpenSelena/libreget-extension](https://github.com/OpenSelena/libreget-extension/releases/latest).
2. Скачайте и распакуйте `libreget-chrome-extension.zip` (для временной проверки в Firefox используйте `libreget-firefox-extension.zip` через `about:debugging#/runtime/this-firefox` > **Загрузить временное дополнение**).
3. Откройте `chrome://extensions` в Chrome, Brave или другом браузере Chromium.
4. Включите **Режим разработчика** в правом верхнем углу.
5. Нажмите **Загрузить распакованное расширение** и выберите папку.
6. Вернитесь в LibreGet в **Настройки > Плагины > Расширение для браузера** и нажмите **Связать расширение**.

Cookies попадают в **Настройки > Cookies**, где их используют Courses и инструменты Instagram, X и Pinterest. Safari не поддерживается.

### Ручное сопряжение и запуск при закрытом приложении

Если **Связать расширение** завершилось по таймауту, откройте параметры расширения (правый клик по значку > Параметры). В LibreGet раскройте **Ручное сопряжение**, скопируйте **Токен связывания** и вставьте его в расширение. Локальный мост слушает `127.0.0.1` порты `47720` до `47729` с уникальным токеном установки.

Если LibreGet закрыт, расширение использует схему `libreget://`, которая ставит ссылку в очередь без cookies.

---

## Инструменты: 156 утилит в 24 категориях

Каждая плитка соответствует отдельной Rust-команде (JSON на входе и выходе), описанной в [`src/lib/tools/catalog.ts`](src/lib/tools/catalog.ts): **127 готово**, **27 бета**, **2 в планах**. Поиск понимает английские и португальские ключи (`legenda` находит субтитры) и фильтрует по ОС. Инструменты только для Windows помечены на плитке.

<p align="center">
  <img src="assets/readme/illustration-tools.png" alt="Маскот-пингвин открывает ящик с иконками инструментов для аудио, субтитров, PDF, изображений, файлов, автоматизации, телефона, ИИ и анализа" width="900" />
</p>

<p align="center">
  <img src="assets/readme/tools.webp" alt="Хаб Инструментов LibreGet с 24 категориями и едиными векторными иконками: YouTube, Речь и субтитры, Видеомонтаж, Аудио, Instagram, X, Reddit, Pinterest, Twitch, Bilibili, Spotify, Музыка, LinkedIn, Игры, PDF, Документы, Изображения, Система, Файлы, Загрузки, Автоматизация, Телефон, ИИ, CTF и анализ" width="900" />
</p>

Обозначения: без метки (готово), *бета* (работает, но не проверено на всех аккаунтах и окружениях), *в планах* (плитка-заглушка без действия).

<table>
  <tr>
    <td><img src="assets/readme/tools-instagram.webp" alt="Инструменты Instagram: скачать пост, пакетная загрузка, звук из рилса, истории, актуальное, зрители историй, просмотр профиля, HD-аватар, скачивание профиля, невзаимные, фанаты, взаимные, отписки, призрачные подписчики, белый список, экспорт данных, аналитика, сравнение профилей, хэштеги, комментарии, лайки, розыгрыш, публикация и планирование" /></td>
    <td><img src="assets/readme/tools-x.webp" alt="Инструменты X / Twitter: скачать пост, развернуть тред, пост в изображение, анализ профиля, медиа профиля, расширенный поиск, экспорт закладок, невзаимные, архив X и Grok" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-pinterest.webp" alt="Инструменты Pinterest: скачать пин, резервная копия доски, резервная копия профиля, поиск без ИИ и рекламы, похожие пины, поиск источника, дубли, палитра цветов, офлайн-галерея и идеи ключевых слов" /></td>
    <td><img src="assets/readme/tools-pdf.webp" alt="Инструменты PDF: объединение, разделение, сжатие, конвертация, OCR, восстановление, пароль и права, водяной знак и нумерация, обрезка полей, оглавление, проверка скрытого текста, безопасный PDF и PDF в Markdown" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-linkedin.webp" alt="Инструменты LinkedIn: обзор данных, контакты, сообщения и оценка профиля из официального экспорта офлайн" /></td>
    <td><img src="assets/readme/tools-ctf.webp" alt="Инструменты CTF и анализа: хеш и HMAC, определение файла, классические шифры, XOR, кодировки и частотный анализ" /></td>
  </tr>
</table>

### <img src="https://cdn.simpleicons.org/youtube/FF0000" width="20" height="20" align="absmiddle" alt="YouTube" /> YouTube (11)

- **Скачать видео.** Тот же движок, что на главном экране, с выбором качества, формата и субтитров.
- **Метаданные.** Сохраняет описание, сведения и обложку без видео.
- **Обложки.** Просмотр и сохранение обложек в любом доступном разрешении.
- **Субтитры.** Загрузка или объединение двух языков в двуязычный файл.
- **Комментарии и главы.** Загрузка, фильтрация и экспорт в JSON/CSV.
- **Чат эфира.** Сохранение повтора чата в JSON/CSV.
- **Редактор субтитров.** SRT/VTT/ASS с осциллограммой, синхронизацией по двум точкам, поиском/заменой, автоисправлением и ИИ-переводом/проверкой.
- **SponsorBlock.** Просмотр сегментов спонсоров, интро и аутро и копирование флагов пропуска.
- **Дизлайки.** Лайки, дизлайки и рейтинг из Return YouTube Dislike.
- **Настоящая обложка.** Кадры CDN на 25%, 50% и 75%.
- **Принудительно H.264.** Подсказка по переключателю расширения для удержания H.264 вместо VP9/AV1.

### <img src="https://api.iconify.design/ph/waveform.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="Речь и субтитры" /> Речь и субтитры (8)

- **Распознавание речи.** Офлайн-субтитры через whisper.cpp (модели скачиваются по запросу, Metal на macOS).
- **Текст в речь.** Голоса Microsoft Edge с синхронными субтитрами.
- **Перевод субтитров.** Перевод SRT через ИИ-провайдера или LibreTranslate с сохранением тайминга.
- **Озвучка по субтитрам.** Голосовая дорожка из SRT с опциональной заменой звука видео. *бета*
- **Клонирование голоса**, **Дизайн голоса** и **Выделение вокала.** Подключение к локальному VoiceStudio. *бета*
- **Диктовка.** Глобальная клавиша и ввод распознанного whisper текста в позицию курсора. *бета*

### <img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="20" height="20" align="absmiddle" alt="Видеомонтаж" /> Видеомонтаж (14)

- **Вырезать клип.** Обрезка локального видео с отправкой результата в очередь.
- **Конвертировать.** Смена контейнера, кодека или разрешения через плагин Convert.
- **Сжатие до размера.** Двухпроходное кодирование под целевой объём (например 10 или 25 МБ).
- **Видео в GIF.** Оптимизированный по палитре GIF или анимированный WebP.
- **Вырезание тишины.** Поиск пауз и синхронная обрезка видео и аудио.
- **Конвертация субтитров.** Преобразование SRT/VTT/ASS и вшивание в картинку.
- **Ресинхронизация субтитров.** Сдвиг, растяжение под FPS или выравнивание по двум якорям.
- **Восстановление видео.** Фильтры FFmpeg для подавления мерцания, шума и полос.
- **Стабилизация видео.** Двухпроходная стабилизация vidstab.
- **Фото в стикер.** Подготовка фото или клипа под лимиты стикеров WhatsApp и Telegram.
- **Автосубтитры** и **Синтез речи.** Переход к инструментам раздела речи.
- **Запись экрана.** Запись экрана и звука через FFmpeg с буфером повтора. *бета*
- **Редактор таймлайна.** Плитка-заглушка. *в планах*

### <img src="https://api.iconify.design/ph/speaker-high.svg?color=%23F0405A" width="20" height="20" align="absmiddle" alt="Аудио" /> Аудио (2)

- **Нормализация громкости.** Двухпроходный EBU R128.
- **Подавление шума.** Локальное снижение шипения и шума через RNNoise.

### <img src="https://cdn.simpleicons.org/instagram/E4405F" width="20" height="20" align="absmiddle" alt="Instagram" /> Instagram (24)

Работает через сессию Instagram из расширения. Чтение идёт с задержками, запись останавливается при лимите запросов.

- **Скачать пост.** Фото, видео, рилс, IGTV или карусель.
- **Скачать много ссылок.** Пакетно из вставленного списка или `.txt`.
- **Звук из рилса.** Сохранение M4A или MP3.
- **Истории.** Включая близких друзей, без отметки о просмотре.
- **Актуальное.** Одна подборка или все.
- **Кто смотрел историю.** Список и экспорт зрителей.
- **Просмотр профиля.** Био, счётчики, HD-аватар и взаимность подписки.
- **Фото профиля в HD.** Сохранение оригинала.
- **Скачать профиль.** Посты, рилсы, отметки и сохранённое с лимитом.
- **Кто не подписан в ответ.** Сверка с белым списком и плавная отписка.
- **Фанаты.** Подписчики без вашей обратной подписки с опцией удаления.
- **Взаимные подписки.** Общие взаимные аккаунты.
- **Кто отписался.** Сравнение снимков списков во времени.
- **Призрачные подписчики.** Ранжирование по лайкам и комментариям.
- **Белый список.** Защита аккаунтов от отписки.
- **Экспорт данных.** Офлайн-чтение архива Meta «Скачать информацию».
- **Аналитика профиля.** Вовлечённость, частота, лучшие часы, хэштеги, топ-посты.
- **Сравнение профилей.** До 6 профилей одновременно.
- **Исследование хэштегов.** Счётчики, свежие/лучшие посты, связанные теги и загрузка.
- **Экспорт комментариев.** Фильтрация и CSV.
- **Кто лайкнул.** Список и экспорт.
- **Розыгрыш.** Выбор победителей по упоминаниям, ключевому слову и правилу одной заявки.
- **Публикация.** Фото, карусель, рилс, видео или история через сессию или Graph API. *бета*
- **Планирование.** Очередь публикаций, пока LibreGet открыт. *бета*

### <picture><source media="(prefers-color-scheme: dark)" srcset="https://cdn.simpleicons.org/x/FFFFFF" /><img src="https://cdn.simpleicons.org/x/000000" width="20" height="20" align="absmiddle" alt="X" /></picture> X / Twitter (10)

Публичные данные идут через FxTwitter API без входа. Приватные (закладки, подписки, Grok в X) используют сессию из менеджера cookies.

- **Скачать пост.** Видео, изображения и GIF.
- **Развернуть тред.** Объединение в страницу и экспорт в Markdown, HTML или текст.
- **Пост в изображение.** Рендер в PNG.
- **Анализ профиля.** Вовлечённость, время публикаций, топ-посты и теги.
- **Медиа профиля.** Фото и видео в оригинальном качестве.
- **Расширенный поиск.** Операторы, тренды и экспорт результатов.
- **Экспорт закладок.** Папки и закладки в JSON, CSV, Markdown или HTML. *бета*
- **Кто не подписан в ответ.** Сверка с белым списком. *бета*
- **Ваш архив X.** Офлайн-разбор официального ZIP.
- **Grok.** Запросы с живым поиском по X или резюме тредов через xAI API либо сессию X. *бета*

### <img src="https://cdn.simpleicons.org/reddit/FF4500" width="20" height="20" align="absmiddle" alt="Reddit" /> Reddit (3)

- **Скачать пост.** Видео v.redd.it со звуком, галереи, одиночные изображения и внешние ссылки.
- **Архив треда.** Пост и комментарии в Markdown, HTML и JSON.
- **Чтение экспорта данных.** Офлайн-сводка официального ZIP Reddit.

### <img src="https://cdn.simpleicons.org/pinterest/E60023" width="20" height="20" align="absmiddle" alt="Pinterest" /> Pinterest (10)

Публичные пины и доски работают без входа. Cookies нужны только для секретных досок и снятия сохранения.

- **Скачать пин.** Оригинальные фото, видео MP4, GIF, карусели и страницы историй.
- **Резервная копия доски.** Оригиналы, видео, CSV/JSON и инкрементальная синхронизация.
- **Резервная копия профиля.** Публичные доски по папкам и созданные пины.
- **Поиск без ИИ и рекламы.** Фильтр ИИ-изображений, рекламы и видео перед загрузкой.
- **Похожие пины.** Просмотр, фильтр и загрузка «Ещё похожего».
- **Найти источник.** Ссылка назначения, автор, проверка битых ссылок, Wayback Machine и обратный поиск.
- **Дубли на доске.** Точные и похожие копии с опциональным удалением из сохранённого.
- **Цветовая палитра.** Экспорт в hex, CSS или JSON.
- **Офлайн-галерея, PDF, CSV.** HTML-галерея с поиском, PDF-мудборд или таблица.
- **Идеи ключевых слов.** Подсказки, уточнения и частые термины.

### <img src="https://cdn.simpleicons.org/twitch/9146FF" width="20" height="20" align="absmiddle" alt="Twitch" /> Twitch (2)

- **Пакет эмоутов.** Эмоуты и значки Twitch, BTTV, FFZ и 7TV по провайдерам.
- **Чат VOD.** Повтор чата в JSON, CSV и субтитрах с отметками пиков активности.

### <img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="20" height="20" align="absmiddle" alt="Bilibili" /> Bilibili (2)

Видео загружается с главного экрана. Здесь находятся два инструмента для данмаку.

- **Экспорт данмаку.** XML, ASS или JSON без загрузки видео.
- **Вшивание данмаку.** Наложение комментариев на локальный клип в MP4.

### <img src="https://cdn.simpleicons.org/spotify/1DB954" width="20" height="20" align="absmiddle" alt="Spotify" /> Spotify (2)

- **Темы и цвета.** Темы Spicetify для десктопного клиента Spotify. *бета*
- **Расширения.** Установка расширений и приложений Spicetify Marketplace. *бета*

### <img src="https://api.iconify.design/ph/music-notes.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="Музыка" /> Музыка (3)

- **Плейлист в M3U.** Сопоставление экспортированного плейлиста с локальными файлами и запись `.m3u8` / `.pls`.
- **Синхронные тексты.** Получение текстов с LRCLIB и сохранение `.lrc` рядом с треком.
- **История Spotify.** Офлайн-просмотр полного экспорта данных Spotify.

### <img src="https://api.iconify.design/simple-icons/linkedin.svg?color=%232E8CE6" width="20" height="20" align="absmiddle" alt="LinkedIn" /> LinkedIn (4)

Офлайн-разбор официального архива экспорта LinkedIn без входа.

- **Обзор данных.** Контакты, сообщения, посты и рекламные сегменты.
- **Контакты.** Фильтрация, группировка и экспорт.
- **Сообщения.** Просмотр диалогов и локальный экспорт.
- **Оценка профиля.** Проверка полноты офлайн.

### <img src="https://api.iconify.design/ph/game-controller.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="Игры" /> Игры (3)

- **Альбом Switch.** Импорт скриншотов и клипов с SD-карты Nintendo Switch с именами по игре и дате.
- **Организатор клипов.** Сортировка записей Game Bar, ShadowPlay, OBS и Steam по папкам игр.
- **Запустится на Linux?** Рейтинг ProtonDB для игры или всей библиотеки Steam.

### <img src="https://api.iconify.design/ph/file-pdf.svg?color=%23F04850" width="20" height="20" align="absmiddle" alt="PDF" /> PDF (13)

- **Объединить.** Склейка PDF в заданном порядке.
- **Разделить.** Извлечение страниц или разбиение на файлы.
- **Сжать.** Уменьшение объёма.
- **Конвертировать.** PDF в изображения/Word и обратно.
- **OCR.** Распознавание текста для сканов. *бета*
- **Восстановление PDF.** Пересборка файлов с битым xref, обрывом или мусором в начале.
- **Пароль и права.** Шифрование AES-128 или снятие известного пароля.
- **Водяной знак и нумерация.** Текстовые метки и нумерация Бейтса.
- **Обрезка полей.** Автоматическая или ручная обрезка белых полей.
- **Оглавление.** Чтение закладок и создание структуры.
- **Проверка скрытого текста.** Поиск текста под чёрными плашками.
- **Безопасный PDF.** Растеризация страниц для удаления скриптов и форм.
- **PDF в Markdown.** Экспорт заголовков, списков и таблиц.

### <img src="https://api.iconify.design/ph/file-text.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="Документы" /> Документы (5)

- **SlideShare в PDF.** Скачивание слайдов и сборка в один PDF.
- **Экспорт Google Docs.** Публичные Docs, Slides и Sheets в PDF, DOCX, PPTX или XLSX.
- **Страницы Calameo.** Сохранение в SVG или JPG. *бета*
- **Галереи изображений.** 250+ сайтов через gallery-dl.
- **Scribd.** Плитка-заглушка. *в планах*

### <img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="20" height="20" align="absmiddle" alt="Изображения" /> Изображения (9)

- **Увеличение.** Real-ESRGAN на Vulkan GPU (2x, 3x, 4x). *бета*
- **Изменение размера.** Пакетное масштабирование и конвертация формата.
- **Сжатие до размера.** Подбор максимального качества под лимит в КБ.
- **Метаданные и GPS.** Просмотр и удаление EXIF без перекодирования.
- **Дубликаты фото.** Поиск пересжатых и обрезанных копий через перцептивный хеш.
- **Склейка скриншотов.** Объединение перекрывающихся скриншотов прокрутки.
- **Набор иконок.** Создание `favicon.ico`, PNG, `apple-touch-icon` и macOS `.icns`.
- **Спрайт-лист.** Нарезка, упаковка с атласом и пакетное изменение размера.
- **OCR.** Извлечение текста из изображений и слайдов. *бета*

### <img src="https://api.iconify.design/ph/broom.svg?color=%231A9EB5" width="20" height="20" align="absmiddle" alt="Система" /> Система (10, только для Windows отмечены)

- **Очистка кэшей.** Просмотр временных файлов, логов и кэшей перед удалением.
- **Анализ диска.** Карта-дерево, крупные файлы и отправка в корзину.
- **Блокировка рекламы через hosts.** Отдельный блок для доменов рекламы и телеметрии без правки ваших строк.
- **Автозагрузка.** Список и переключение элементов. *бета*
- **Деинсталлятор.** Удаление программ и остатков. *бета*
- **Щит конфиденциальности.** Телеметрия, рекламный ID и отслеживание Windows. Только Windows. *бета*
- **Усиление Windows.** Обратимые настройки hardentools (макросы, AutoRun, script host, UAC, Defender). Только Windows. *бета*
- **Очистка Windows.** Удаление предустановленных приложений Store. Только Windows. *бета*
- **Очистка реестра.** Поиск осиротевших записей и резервная копия `.reg`. Только Windows. *бета*
- **Обновление ПО.** Пакетное обновление через winget, Chocolatey и Scoop. Только Windows. *бета*

### <img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="20" height="20" align="absmiddle" alt="Файлы" /> Файлы (5)

- **Дубликаты.** Побайтово одинаковые файлы по хешу.
- **Массовое переименование.** Предпросмотр regex, счётчиков и регистра.
- **Необратимое удаление.** Перезапись данных перед удалением.
- **Поиск файлов.** Everything на Windows, Spotlight на macOS, fd на Linux.
- **Предотвращение сна.** Защита от засыпания во время долгих задач.

### <img src="https://api.iconify.design/ph/cloud-arrow-down.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="Загрузки" /> Загрузки (2)

- **Ускоренная загрузка.** До 16 соединений, докачка и контрольные суммы через aria2.
- **Манифест HLS / DASH.** Сохранение `.m3u8` / `.mpd` в MP4 с FFmpeg, Referer и cookies.

### <img src="https://api.iconify.design/ph/cursor-click.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="Автоматизация" /> Автоматизация (1)

- **Авто-кликер.** Скорость, горячая клавиша, лимиты и случайные интервалы. *бета*

### <img src="https://api.iconify.design/ph/device-mobile.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="Телефон" /> Телефон (1)

- **Отправить на телефон.** Файлы, ссылки и текст на сопряжённое устройство KDE Connect.

### <img src="https://api.iconify.design/ph/sparkle.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="ИИ" /> ИИ (6)

- **Сравнение цен.** Цены LLM по данным LiteLLM и models.dev.
- **Расходы на ИИ.** Локальный учёт по дням, моделям и задачам.
- **Локальные модели (Ollama).** Список, загрузка и удаление моделей.
- **Сделать текст живым.** Переписывание текста через выбранного ИИ-провайдера. *бета*
- **API-ключи.** Локальное хранилище, тест связи, баланс (OpenRouter, DeepSeek, SiliconFlow, New API) и экспорт в Claude Code, Codex, Cherry Studio, opencode или `.env`.
- **MCP-сервер.** Публикует 37 инструментов по Model Context Protocol через локальный мост за отдельным MCP-токеном (не совпадает с токеном сопряжения расширения). См. [MCP-сервер для ИИ-агентов](#mcp-сервер-для-ии-агентов). *бета*

### <img src="https://api.iconify.design/ph/sword.svg?color=%238B949E" width="20" height="20" align="absmiddle" alt="CTF и анализ" /> CTF и анализ (6)

Офлайн-утилиты для проверки хешей, анализа файлов и классических шифров.

- **Хеш и HMAC.** MD5, SHA, CRC-32, HMAC и определение неизвестного формата.
- **Что это за файл.** Сигнатура, строки, энтропия и скрытые данные в хвосте.
- **Классические шифры.** Цезарь, ROT13, Атбаш, Виженер и Rail Fence с перебором.
- **XOR.** Применение и восстановление однобайтовых и повторяющихся ключей.
- **Кодировки.** base64, base32, hex, URL, HTML-сущности, двоичный код и Морзе.
- **Частотный анализ.** Гистограмма, энтропия и индекс совпадений.

ИИ-инструменты используют провайдера из **Настройки > ИИ** (OpenAI, Anthropic или любой OpenAI-совместимый локальный сервер вроде Ollama или LM Studio). Ключи хранятся на диске и не пишутся в логи.

---

## MCP-сервер для ИИ-агентов

<p align="center">
  <img src="assets/readme/illustration-agents.png" alt="Маскот-пингвин за терминалом обменивается файлами и ссылками с маленьким роботом" width="900" />
</p>

Включите MCP-сервер в **Инструменты > ИИ > MCP-сервер**. LibreGet открывает **37 инструментов** по Streamable HTTP JSON-RPC (`POST /mcp`) на локальном мосту (`127.0.0.1:47720` до `47729`) за отдельным MCP-токеном, не совпадающим с токеном сопряжения браузерного расширения (эндпоинт отклоняет токен сопряжения). Скопируйте MCP-токен или готовую конфигурацию клиента в **Инструменты > ИИ > MCP-сервер**. *бета*

Доступные инструменты:
- Очередь загрузок: `download_url`, `download_enqueue`, `downloads_queue`, `download_status`, `download_cancel`, `download_pause`, `download_resume`, `aria2_download`, `gallery_download`
- YouTube, X и Instagram: `youtube_sponsorblock`, `youtube_dislikes`, `x_post`, `x_thread`, `x_profile`, `x_search`, `x_trends`, `instagram_profile`
- PDF, изображения и речь: `pdf_info`, `pdf_merge`, `pdf_split`, `pdf_text`, `pdf_render`, `pdf_sanitize`, `tts_speak`, `transcribe`, `image_resize`, `ocr`
- Файлы и система: `find_duplicates`, `file_search`, `disk_volumes`, `disk_scan`, `clean_scan`, `startup_items`, `installed_apps`
- ИИ: `ai_prices`, `ai_keys`, `humanize`

Страница выводит готовые фрагменты конфигурации для Claude Code, Claude Desktop, Cursor, VS Code, Goose и Codex.

---

## Встроенные плагины

Три основных плагина находятся в `src-tauri/plugins/` и компилируются прямо в десктопный бинарник, исключая внешние загрузки и ошибки ABI. Marketplace показывает версию, автора, описание, переключатель и разрешения.

<p align="center">
  <img src="assets/readme/marketplace.webp" alt="Marketplace LibreGet со списком Media Converter v1.0.3, Course Downloader v1.4.1 и Telegram Downloader v1.2.1" width="900" />
</p>

### <img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="Courses" /> Courses (`v1.4.1`)

Поддерживает **Hotmart**, **Udemy**, **Kiwify** и **Skool**. Вход через встроенный webview, cookies из расширения или учётные данные там, где поддерживается. Hotmart использует OIDC (с резервом `check_token`) и показывает бесплатные курсы, доступ Club и внешние ссылки. Udemy отображает план курса для выбора разделов и числа DRM-лекций, переводит VTT в SRT, проверяет высокие разрешения HLS, обрезает нулевой хвост при докачке и скачивает материалы курса. Уроки с DRM пропускаются с уведомлением.

### <img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="20" height="20" align="absmiddle" alt="Telegram" /> Telegram (`v1.2.1`)

Вход по QR-коду или телефону. Просмотр каналов и групп, фильтры по фото, видео, документам и аудио, поиск и загрузка отдельных файлов или пакетов. Файлы сохраняются в `{download_dir}/LibreGram/{channel_name}/`.

### <img src="https://api.iconify.design/ph/arrows-clockwise.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="Convert" /> Convert (`v1.0.3`)

Офлайн-конвертация видео и аудио через FFmpeg (контейнер, кодек, разрешение, битрейт, сжатие) с аппаратным GPU-ускорением при поддержке системой.

---

## Другие возможности

- Палитра команд (**Ctrl+K** или **Cmd+K**) для перехода к любой странице, настройке или инструменту.
- Уведомление из буфера обмена для постановки скопированной ссылки в очередь.
- Менеджер cookies по доменам с импортом `cookies.txt` и проверкой соединения.
- Сводки субтитров по URL в **Настройки > ИИ** (короткая, сбалансированная или подробная на выбранном языке).
- P2P-передача файлов по коду из слов между двумя установками LibreGet.
- Значок в трее, автозапуск, запуск свёрнутым и запрет сна во время загрузок.
- Редактируемая история команд yt-dlp для завершённых и прерванных загрузок.
- 14 тем (`dark`, `light`, 4 варианта Catppuccin, `one-dark-pro`, `dracula`, 3 NyxVamp и 3 E-ink) плюс `system`.
- 12 языков: английский, португальский, испанский, французский, итальянский, греческий, русский, японский, персидский, лаосский, упрощённый и традиционный китайский.
- Десктопные сборки для Windows (x64), macOS (Apple Silicon и Intel), Linux (x86_64 и ARM64), плюс нативные APK для Android (`arm64-v8a` и `x86_64`).

---

## Приватность и ограничения

<p align="center">
  <img src="assets/readme/illustration-privacy.png" alt="Маскот-пингвин держит ноутбук со значком LibreGet и зелёным замком внутри щита" width="700" />
</p>

Обработка выполняется локально. LibreGet не требует аккаунта, не пропускает загрузки через свои серверы и не отправляет телеметрию о скачанном. Cookies и API-ключи остаются в локальном профиле. Исходящие запросы идут только на запрашиваемые сайты, на GitHub за обновлениями и инструментами и к выбранному ИИ-провайдеру при использовании ИИ-функций.

LibreGet скачивает только то, что уже доступно вашей авторизованной сессии. Он не обходит DRM, не взламывает пейволлы и не передаёт учётные данные; уроки с DRM пропускаются и фиксируются в отчёте. Соблюдение авторских прав и правил платформ остаётся на пользователе. См. **О программе > Условия и этика**.

---

## Частые вопросы

**LibreGet бесплатный?**
Да. Лицензия GPL-3.0, без платных тарифов, рекламы и обязательной регистрации.

**LibreGet просто оболочка для yt-dlp?**
Нет. yt-dlp отвечает за 1 800+ сайтов, а LibreGet скачивает, проверяет и обновляет его, добавляя нативные экстракторы, архиватор Nami, очередь с докачкой, 156 утилит в разделе инструментов и встроенные плагины Courses, Telegram и Convert.

**Можно скачать купленные курсы Udemy или Hotmart?**
Да. Плагин Courses поддерживает Hotmart, Udemy, Kiwify и Skool. Войдите в приложении, выберите курс (на Udemy также разделы) и скачайте уроки и вложения. Уроки с DRM пропускаются с уведомлением.

**Можно скачать сторис, близких друзей и актуальное Instagram?**
Да, через сессию браузера из расширения. Истории скачиваются без отметки о просмотре.

**Можно скачать видео, тред или все медиа профиля X?**
Да. Публичные посты доступны без входа. Для закладок, списков подписок и Grok нужна сессия X.

**Можно сохранить доску Pinterest в оригинальном качестве?**
Да, включая видео, разделы, секретные доски с cookies и инкрементальную синхронизацию.

**Прерванные загрузки продолжаются?**
Да. Частичные файлы сохраняются и докачиваются, а при лимитах выполняется повтор с backoff.

**Какие форматы поддерживаются?**
Видео: MP4, MKV или WebM. Аудио: MP3, M4A, Opus, FLAC или WAV. Субтитры: SRT, VTT или ASS (встроенные или рядом).

**Нужны Python, Node или терминал?**
Нет. Достаточно установить и запустить приложение. Терминал нужен только для снятия карантина Gatekeeper в macOS при первом запуске.

**Есть приложение для Android?**
Да. В релизы входят `LibreGet_x.y.z_android-arm64-v8a.apk` и `LibreGet_x.y.z_android-x86_64.apk` для Android 8.0+ (API 26+).

**Может ли ИИ-агент управлять LibreGet?**
Да. Включите **Инструменты > ИИ > MCP-сервер**, чтобы открыть 37 инструментов через `POST /mcp` для Claude Code, Claude Desktop, Cursor, VS Code, Goose и Codex.

**Можно транскрибировать видео офлайн?**
Да. **Инструменты > Речь и субтитры > Распознавание речи** запускает whisper.cpp локально. Модели скачиваются по запросу.

**Можно запускать с флешки?**
Да, на Windows, поместив пустой файл `portable.txt` рядом с `.exe`.

**Какой пакет Linux выбрать?**
Debian и Ubuntu: `.deb`. Fedora, openSUSE и семейство RHEL: `.rpm`. Остальные: `.AppImage`. Доступны `x86_64` и `ARM64`. В Flathub LibreGet не опубликован.

---

## Командная строка

`libreget-cli` публикуется в каждом релизе для Windows (`x86_64-pc-windows-msvc`), macOS (`aarch64-apple-darwin`, `x86_64-apple-darwin`) и Linux (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`). Скачайте `libreget-cli-<version>-<target>` из [последнего релиза](https://github.com/OpenSelena/libreget/releases/latest).

```bash
libreget-cli info <url>                                # заголовок, форматы и размер
libreget-cli download <url> -q 1080 -o ~/Videos
libreget-cli download <url> --audio-only --subs en,ru
libreget-cli batch links.txt -m 3                      # по одному URL в строке, 3 потока
libreget-cli search "rust async" -n 20 --json          # поиск YouTube/SoundCloud (NDJSON)
libreget-cli archive <url> --dest ~/Archive --max-gb 5 # докачиваемый архив канала/плейлиста/выборки
libreget-cli import-cookies cookies.txt                # формат Netscape
```

Глобальные флаги: `--json` и `--proxy <url>`.

Для Instagram используйте ссылку на публикацию `https://www.instagram.com/p/SHORTCODE/` или отдельную историю `https://www.instagram.com/stories/USERNAME/NUMERIC_ID/`. Импортируйте аккаунт, которому доступна история, и выберите его основным. Если история не найдена, срок её действия истёк или найдено несколько совпадений, команда завершится с ошибкой и не скачает все истории аккаунта. При прямой загрузке из Instagram флаг `--audio-only` не поддерживается.

Проверить тип публикации перед загрузкой можно командой `libreget-cli --json info URL`. Для фото она вернёт `Photo`, для карусели — `Carousel` и число элементов в `format_count`. В последней записи `--json download` для карусели поле `file_paths` содержит пути к файлам в порядке публикации, а `file_path` — путь к последнему файлу. Для отдельной истории обе команды возвращают проверенный `story_id` в виде строки десятичных цифр.

---

## Сборка из исходников

Для локальной сборки нужны [Rust](https://rustup.rs/) (`1.97.0` в [`rust-toolchain.toml`](rust-toolchain.toml)), [Node.js](https://nodejs.org/) 18+ и [pnpm](https://pnpm.io/) (`10.29.3` в `package.json`).

```bash
git clone https://github.com/OpenSelena/libreget.git
cd libreget
pnpm install
pnpm tauri dev
```

<details>
<summary>Зависимости сборки для Linux</summary>

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf libasound2-dev libpipewire-0.3-dev clang libclang-dev
```

</details>

Релизная сборка без ключа подписи обновлений мейнтейнера:

```bash
pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

Плагины `courses`, `telegram` и `convert` лежат в `src-tauri/plugins/` и собираются в десктопный бинарник.

---

## Политика подписи кода

Бесплатная подпись кода для Windows запрошена у [SignPath.io](https://about.signpath.io), сертификаты выдаёт [SignPath Foundation](https://signpath.org). Пока проверка политики `release-signing` не завершена, релизные артефакты Windows не подписаны.

- **Коммиттеры и рецензенты**: [Владельцы OpenSelena](https://github.com/orgs/OpenSelena/people?query=role%3Aowner) (`igect`, `ebnycuhie`)
- **Утверждающие релизы**: [Владельцы OpenSelena](https://github.com/orgs/OpenSelena/people?query=role%3Aowner) (`igect`, `ebnycuhie`)
- **Политика конфиденциальности**: См. [Приватность и ограничения](#приватность-и-ограничения).

---

## Благодарности

LibreGet использует:
- [yt-dlp](https://github.com/yt-dlp/yt-dlp), [FFmpeg](https://ffmpeg.org/), [gallery-dl](https://github.com/mikf/gallery-dl) и [aria2](https://aria2.github.io/)
- [librqbit](https://github.com/ikatson/rqbit) для торрентов
- [whisper.cpp](https://github.com/ggerganov/whisper.cpp) для локальной транскрибации
- [Tauri 2](https://tauri.app/), [Rust](https://www.rust-lang.org/) и [SvelteKit](https://kit.svelte.dev/) с Svelte 5
- [cat-catch](https://github.com/xifangczy/cat-catch), [SponsorBlock](https://sponsor.ajay.app/), [Return YouTube Dislike](https://returnyoutubedislike.com/), [FxTwitter](https://github.com/FxEmbed/FxEmbed) и [Spicetify](https://spicetify.app/)

LibreGet является независимым форком [OmniGet](https://github.com/tonhowtf/omniget) и не связан с OmniGet или Antonio Leandro. Поддержкой и релизами занимается [Igect](https://github.com/igect).

---

## Участие и переводы

Отчёты об ошибках и pull request'ы отправляйте в [Issues](https://github.com/OpenSelena/libreget/issues) и [Pull requests](https://github.com/OpenSelena/libreget/pulls). Поддержка сообщества работает в [Telegram](https://t.me/OpenSelena).

[Руководство по участию](CONTRIBUTING.md) · [Доступность](ACCESSIBILITY.md) · [Кодекс поведения](CODE_OF_CONDUCT.md) · [Политика безопасности](SECURITY.md) ([igect@vk.com](mailto:igect@vk.com))

Переводы ведутся на [Weblate](https://hosted.weblate.org/engage/libreget/). Pull request'ы с кодом и документацией направляйте в ветку `dev`.

Маскот-пингвин принадлежит LibreGet. Не используйте материалы бренда в коммерческих целях и не включайте их в вводящие в заблуждение форки без разрешения.

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily-rust.svg" alt="OpenSelena/libreget: #2 Rust репозиторий дня | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily.svg" alt="OpenSelena/libreget: #3 репозиторий дня | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly-rust.svg" alt="OpenSelena/libreget: #3 Rust репозиторий недели | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly.svg" alt="OpenSelena/libreget: #16 репозиторий недели | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://star-history.com/#OpenSelena/libreget&Date"><img src="https://api.star-history.com/svg?repos=OpenSelena/libreget&type=Date" alt="История звёзд OpenSelena/libreget" width="600" /></a>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><b>Скачать LibreGet</b></a> · <a href="LICENSE">GPL-3.0</a>
</p>
