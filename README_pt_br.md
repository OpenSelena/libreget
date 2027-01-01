<!--
Palavras-chave de busca:
LibreGet é um gerenciador de downloads e caixa de utilitários de mídia gratuito e open source para Windows, macOS, Linux e Android.
baixar cursos online, baixar video youtube, baixar youtube music, yt-dlp gui, baixar instagram,
baixar story instagram, baixar reels, baixar video x, baixar twitter, baixar pinterest, backup de board pinterest,
baixar tiktok, baixar reddit, baixar vod twitch, baixar bilibili, baixar telegram, cliente torrent, magnet,
baixar legendas, transcrição whisper, texto para fala, ferramentas pdf, reparar pdf, pdf para markdown,
comprimir imagem, comprimir video, video para gif, ferramentas ctf, servidor mcp, nami archiver, tauri, rust, svelte.
-->

<p align="center">
  <img src="assets/readme/hero.webp" alt="LibreGet: cole um link e salve o arquivo. Barra de URL com botão Paste, ícones do Windows, macOS, Linux e Android e o mascote pinguim ao lado de uma caixa de download laranja." width="100%" />
</p>

<h1 align="center">LibreGet</h1>

<p align="center">
  <a href="README.md">English</a>
  · <a href="README.ja.md">日本語</a>
  · <b>Português (BR)</b>
  · <a href="README.ru.md">Русский</a>
  · <a href="README_zh_CN.md">简体中文</a>
</p>

<p align="center">
  <b>Gerenciador de downloads open source para YouTube, Instagram, X, Pinterest, TikTok, Bilibili, cursos online, Telegram, torrents e mais de 1.800 sites via yt-dlp.<br/>Salve, transcreva, converta e organize mídia offline no Windows, macOS, Linux e Android.</b>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><img src="https://img.shields.io/github/v/release/OpenSelena/libreget?style=for-the-badge&label=release&color=F28500" alt="Última versão" /></a>
  <a href="https://github.com/OpenSelena/libreget/releases"><img src="https://img.shields.io/github/downloads/OpenSelena/libreget/total?style=for-the-badge&label=downloads&color=1E6FE8" alt="Total de downloads" /></a>
  <a href="https://github.com/OpenSelena/libreget/stargazers"><img src="https://img.shields.io/github/stars/OpenSelena/libreget?style=for-the-badge&color=FFD426" alt="Estrelas no GitHub" /></a>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-2AA845?style=for-the-badge" alt="Licença GPL-3.0" /></a>
  <a href="https://t.me/OpenSelena"><img src="https://img.shields.io/badge/Telegram-canal-2CA5E0?style=for-the-badge&logo=telegram&logoColor=white" alt="Canal no Telegram" /></a>
  <a href="https://hosted.weblate.org/engage/libreget/"><img src="https://img.shields.io/weblate/progress/libreget?server=https%3A%2F%2Fhosted.weblate.org&style=for-the-badge&logo=weblate&logoColor=white" alt="Status da tradução" /></a>
</p>

<p align="center">
  <a href="https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm"><img src="assets/readme/badge-edge.svg" alt="Microsoft Edge Add-ons" /></a>
  <a href="https://addons.mozilla.org/firefox/addon/libreget/"><img src="assets/readme/badge-firefox.svg" alt="Firefox Add-ons" /></a>
</p>

<p align="center">
  <a href="#baixar-e-instalar"><img src="https://img.shields.io/badge/Baixar_LibreGet-v1.0.2-F28500?style=for-the-badge" alt="Baixar o LibreGet" height="40" /></a>
  &nbsp;
  <a href="#tools-156-utilitários-em-24-categorias"><img src="https://img.shields.io/badge/Ver_as_156_ferramentas-24_categorias-3D5BF0?style=for-the-badge" alt="Ver a seção Tools" height="40" /></a>
</p>

<p align="center">
  <a href="https://github.com/igect">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="assets/readme/created-by-dark.svg" />
      <source media="(prefers-color-scheme: light)" srcset="assets/readme/created-by-light.svg" />
      <img src="assets/readme/created-by-light.svg" alt="Criado por Igect" height="44" />
    </picture>
  </a>
</p>

---

## Sumário

- [Visão geral](#visão-geral)
- [Baixar e instalar](#baixar-e-instalar)
- [Primeiro download](#primeiro-download)
- [Fontes suportadas](#fontes-suportadas)
- [Extensão do navegador](#extensão-do-navegador)
- [Tools: 156 utilitários em 24 categorias](#tools-156-utilitários-em-24-categorias)
- [Servidor MCP para agentes de IA](#servidor-mcp-para-agentes-de-ia)
- [Plugins embutidos](#plugins-embutidos)
- [Outros recursos](#outros-recursos)
- [Privacidade e limites](#privacidade-e-limites)
- [Perguntas frequentes](#perguntas-frequentes)
- [Linha de comando](#linha-de-comando)
- [Compilar do código-fonte](#compilar-do-código-fonte)
- [Política de assinatura de código](#política-de-assinatura-de-código)
- [Créditos](#créditos)
- [Contribuir e traduzir](#contribuir-e-traduzir)

---

## Visão geral

O LibreGet substitui scripts avulsos, sites de download isolados e exportações manuais de cookies por uma única janela de desktop. Cole uma URL, veja título, miniatura e formatos disponíveis e inicie o download. O mesmo app mantém fila com retomada, arquiva perfis com o Nami, baixa de Courses e Telegram, converte mídia offline e reúne 156 utilitários locais em Tools.

yt-dlp, FFmpeg, aria2 e gallery-dl são instalados e atualizados por dentro do app. No desktop, o yt-dlp é conferido contra seu hash SHA-256 antes de executar.

<p align="center">
  <img src="assets/readme/home.webp" alt="Tela inicial do LibreGet com campo de URL, botão Colar e barra lateral" width="900" />
</p>

<p align="center">
  <img src="assets/readme/workflow.png" alt="Fluxo do LibreGet: cole um link, detecte o site, execute um extrator nativo ou yt-dlp e salve o arquivo na pasta" width="100%" />
</p>

### Comparação

| | LibreGet | yt-dlp sozinho | Downloaders web de um site | Downloaders pagos de cursos |
|---|---|---|---|---|
| Sites | Extratores nativos para cursos, Instagram, X, Pinterest, Bilibili, Telegram e torrents, mais 1.800+ via yt-dlp | 1.800+ | Um | Uma ou duas plataformas |
| Instalação | Um instalador ou pacote | Python, PATH, FFmpeg, flags | Nenhuma | Instalador e chave de licença |
| Conteúdo logado | Cookies do navegador sincronizados pela extensão ou `cookies.txt` | Exportação manual de `--cookies` | Raramente | Às vezes |
| Fila | Retomada, backoff, regras de roteamento, canais seguidos, comando editável | Um comando por vez | Não | Varia |
| Utilitários extras | 156 ferramentas em 24 categorias, arquivador Nami, conversor FFmpeg | Apenas arquivos | Apenas arquivos, muitas vezes recodificados | Apenas arquivos |
| Preço e licença | Grátis, GPL-3.0 | Grátis, Unlicense | Grátis com anúncios | Assinatura |

Quem prefere trabalhar no terminal e quer apenas os arquivos pode usar o yt-dlp diretamente ou o `libreget-cli`.

---

## Baixar e instalar

Baixe os arquivos na [última release](https://github.com/OpenSelena/libreget/releases/latest). As versões de desktop verificam atualizações dentro do app.

<table>
  <tr>
    <th align="left">Sistema</th>
    <th align="left">Arquivos da release</th>
    <th align="left">Gerenciador de pacotes</th>
  </tr>
  <tr>
    <td><b>Windows 10 / 11</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64-setup.exe"><code>LibreGet_1.0.2_x64-setup.exe</code></a> (instalador)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/libreget_1.0.2_x64-portable.exe"><code>libreget_1.0.2_x64-portable.exe</code></a> (sem instalação)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64_en-US.msi"><code>LibreGet_1.0.2_x64_en-US.msi</code></a> (instalador MSI)</td>
    <td><code>winget install -e --id OpenSelena.LibreGet</code></td>
  </tr>
  <tr>
    <td><b>macOS 10.15+</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_aarch64.dmg"><code>LibreGet_1.0.2_aarch64.dmg</code></a> (Apple Silicon)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_x64.dmg"><code>LibreGet_1.0.2_x64.dmg</code></a> (Intel)</td>
    <td><code>brew install --cask OpenSelena/tap/libreget</code></td>
  </tr>
  <tr>
    <td><b>Linux</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_amd64.deb"><code>LibreGet_1.0.2_amd64.deb</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_arm64.deb"><code>LibreGet_1.0.2_arm64.deb</code></a> (Debian, Ubuntu)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet-1.0.2-1.x86_64.rpm"><code>LibreGet-1.0.2-1.x86_64.rpm</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet-1.0.2-1.aarch64.rpm"><code>LibreGet-1.0.2-1.aarch64.rpm</code></a> (Fedora, openSUSE, família RHEL)<br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_amd64.AppImage"><code>LibreGet_1.0.2_amd64.AppImage</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_aarch64.AppImage"><code>LibreGet_1.0.2_aarch64.AppImage</code></a></td>
    <td>O AppImage atualiza pelos arquivos <code>.zsync</code> correspondentes</td>
  </tr>
  <tr>
    <td><b>Android 8.0+ (API 26+)</b></td>
    <td><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-arm64-v8a.apk"><code>LibreGet_1.0.2_android-arm64-v8a.apk</code></a><br/><a href="https://github.com/OpenSelena/libreget/releases/download/v1.0.2/LibreGet_1.0.2_android-x86_64.apk"><code>LibreGet_1.0.2_android-x86_64.apk</code></a></td>
    <td>App nativo em Jetpack Compose e Rust (<code>android-native/</code>)</td>
  </tr>
</table>

### Avisos na primeira abertura

As builds de Windows estão sem assinatura enquanto a SignPath Foundation conclui a revisão da política `release-signing`. As builds de macOS não são assinadas nem notarizadas. Cada sistema exibe um aviso na primeira execução.

**Windows.** No SmartScreen, clique em **Mais informações** e depois em **Executar assim mesmo**.

**macOS.** Se o Gatekeeper bloquear o app ou avisar que está danificado depois de movê-lo para Aplicativos, execute no Terminal:

```bash
xattr -cr /Applications/LibreGet.app
codesign --force --deep --sign - /Applications/LibreGet.app
```

Depois abra o LibreGet normalmente.

**Linux AppImage no Debian 12+ ou Ubuntu 24.04+.** Essas versões não trazem FUSE 2 por padrão. Instale com `sudo apt install libfuse2`, execute `./LibreGet_x.y.z_amd64.AppImage --appimage-extract-and-run` ou prefira o pacote `.deb`.

### Plugins de mídia no Linux

A interface desktop usa WebKitGTK, que reproduz `<video>` e `<audio>` via GStreamer. Sem os plugins do GStreamer, o processo web do WebKitGTK pode encerrar ao abrir um elemento de mídia. Os pacotes `.deb` e `.rpm` declaram essas dependências; no AppImage ou em sistemas mínimos (como Arch), instale uma vez:

```bash
sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav   # Debian, Ubuntu
sudo dnf install gstreamer1-plugins-good gstreamer1-plugins-bad-free gstreamer1-plugin-libav   # Fedora
sudo pacman -S gst-plugins-good gst-plugins-bad gst-libav   # Arch
```

`gstreamer1.0-plugins-good` (`gst-plugins-good`) fornece o sink de áudio esperado pelo WebKitGTK. Os outros dois trazem decodificadores H.264 e AAC.

### Modo portátil

No Windows, crie um arquivo vazio chamado `portable.txt` (ou `.portable`) ao lado do executável e reabra o app. Configurações, banco de dados, cookies, plugins, caches, yt-dlp e FFmpeg passam para a pasta `data` ao lado do executável em vez de `AppData`.

---

## Primeiro download

1. Abra o LibreGet. A configuração inicial pergunta idioma e tema e instala yt-dlp e FFmpeg. O yt-dlp é verificado por SHA-256 antes de rodar.
2. Copie uma URL suportada, link magnet ou arquivo `.torrent`.
3. Cole no campo da tela inicial. O LibreGet detecta o site, carrega título, miniatura e formatos disponíveis e inicia ao pressionar Enter.

A página Downloads lê velocidade, etapa e ETA diretamente do downloader ativo. Downloads interrompidos retomam de arquivos parciais. Hosts com limite de requisições usam retry com backoff, e a concorrência por host reduz quando recebe HTTP 429. Quando existe Python 3.10 ou mais novo instalado, o yt-dlp pode rodar como zipapp em vez de desempacotar o binário standalone a cada execução.

<p align="center">
  <img src="assets/readme/downloads.webp" alt="Página Downloads do LibreGet mostrando downloads concluídos do YouTube, Instagram e Bilibili com resolução, tamanho do arquivo e status" width="900" />
</p>

### Atalhos globais

Copie um link em qualquer lugar e pressione **Ctrl+Shift+D** (**Cmd+Shift+D** no macOS) para baixar da área de transferência. Pressione **Ctrl+Shift+M** para baixar apenas áudio (padrão `CmdOrCtrl+Shift+M`, desativado até você ligar). Também existe o atalho de recorte (`CmdOrCtrl+Shift+B`). Os três podem ser alterados em **Configurações > Downloads > Área de transferência e atalhos**.

---

## Fontes suportadas

O LibreGet usa extratores nativos para as plataformas principais e delega o restante ao [yt-dlp](https://github.com/yt-dlp/yt-dlp) (1.800+ sites) e ao [gallery-dl](https://github.com/mikf/gallery-dl) (250+ sites de galerias).

<table>
  <tr>
    <th align="left" colspan="2">Categoria</th>
    <th align="left">Sites e formatos</th>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="18" height="18" align="absmiddle" alt="Cursos online" /></td>
    <td valign="middle"><b>Cursos online</b></td>
    <td valign="middle">Hotmart, Udemy, Kiwify e Skool pelo plugin embutido Courses. Hotmart usa login OIDC (com fallback <code>check_token</code>). Udemy suporta seleção de seções, contagem de aulas com DRM, conversão VTT para SRT, recursos do curso e corte de bytes zerados na retomada.</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="18" height="18" align="absmiddle" alt="Vídeo e áudio" /></td>
    <td valign="middle"><b>Vídeo e áudio</b></td>
    <td valign="middle">YouTube (vídeos, playlists, canais, live desde o início, capítulos, SponsorBlock), Instagram, TikTok, X/Twitter, Reddit, Twitch (VODs, clipes, live), Vimeo, Bluesky, Threads, Pinterest, Douyin, Xiaohongshu</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="18" height="18" align="absmiddle" alt="Bilibili" /></td>
    <td valign="middle"><b>Bilibili (logado)</b></td>
    <td valign="middle">4K, HDR, Dolby Vision, Hi-Res sem perdas e Dolby Atmos conforme sua assinatura. Danmaku em XML, ASS ou JSON, arquivos NFO para Kodi e Jellyfin, templates de nome e 14 tipos de URL entre vídeos, bangumi, cursos cheese, espaço, favoritos, coleções, séries, destaques da semana, assistir depois, histórico e festivais.</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="18" height="18" align="absmiddle" alt="Galerias de imagens" /></td>
    <td valign="middle"><b>Galerias de imagens</b></td>
    <td valign="middle">Galerias e perfis de 250+ sites via gallery-dl (DeviantArt, Pixiv, ArtStation, Flickr, Tumblr, Imgur, Kemono e outros)</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/stack.svg?color=%23FFB340" width="18" height="18" align="absmiddle" alt="Lote e Nami" /></td>
    <td valign="middle"><b>Lote e Nami</b></td>
    <td valign="middle">Cole vários links ou carregue um <code>.txt</code>. O arquivador embutido Nami executa downloads de perfis e lotes (incluindo Instagram, TikTok, X e Facebook) com checkpoints, filtros, cookies e deduplicação por arquivo de histórico.</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="18" height="18" align="absmiddle" alt="Arquivos e transferência" /></td>
    <td valign="middle"><b>Arquivos e transferência</b></td>
    <td valign="middle">Arquivos <code>.torrent</code> e links magnet via <code>librqbit</code>, HTTP direto, manifestos HLS e DASH, e transferência ponto a ponto entre duas instalações do LibreGet com código de palavras</td>
  </tr>
  <tr>
    <td align="center" valign="middle" width="36"><img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="18" height="18" align="absmiddle" alt="Telegram" /></td>
    <td valign="middle"><b>Telegram</b></td>
    <td valign="middle">Fotos, vídeos, arquivos e áudio de canais e grupos dos quais você participa, salvos em <code>{download_dir}/LibreGram/{channel_name}/</code> pelo plugin embutido Telegram</td>
  </tr>
</table>

Configurações reutilizáveis incluem qualidade padrão, formato de áudio (MP3, M4A, Opus, FLAC ou WAV), idiomas e formato de legenda (SRT, VTT, ASS, embutida ou ao lado), incorporação de miniatura e metadados, modelo de nome, organização por plataforma, pular existentes, dividir por capítulos, limite de velocidade, downloads simultâneos e proxy. Regras enviam canais ou hosts correspondentes para a pasta e qualidade definidas. Canais seguidos verificam novidades em segundo plano e podem baixar automaticamente.

<p align="center">
  <img src="assets/readme/settings.webp" alt="Barra lateral de Configurações do LibreGet com Aparência, Tipografia, Downloads, Rede, Cookies, Canais, IA, Plugins e Avançado, exibindo subseções de Downloads" width="900" />
</p>

---

## Extensão do navegador

A extensão complementar é mantida em [OpenSelena/libreget-extension](https://github.com/OpenSelena/libreget-extension). Ela reconhece sites suportados (YouTube, Instagram, TikTok, X, Reddit, Twitch, Pinterest, Bluesky, Telegram, Vimeo, Udemy, Hotmart, Bilibili, SoundCloud) e envia a página ao LibreGet com um clique ou **Alt+O**. Em outros sites, detecta streams MP4, HLS, DASH, WebM e áudio no tráfego de rede e lista no popup.

Ao enviar um link, a extensão encaminha cookies e referer para que o LibreGet baixe conteúdo logado, como stories do Instagram, cursos pagos ou vídeos para membros. Os cookies ficam agrupados por domínio registrável (domínios `.com.br` não colidem entre si). O popup traz o botão **Force H.264** para YouTube.

A opção **Deep search** conecta às APIs do player da página para capturar playlists que não aparecem em requisições comuns e solicita permissão de hosts apenas quando ativada. O sniffer estima tamanho de streams HLS, combina trilhas separadas de vídeo e áudio, inspeciona os primeiros bytes para evitar salvar páginas HTML como mídia, permite editar regras de captura e oferece backup opcional da lista de extensões instaladas usando a permissão `management`.

<p align="center">
  <img src="assets/readme/extension.png" alt="Ilustração da extensão do navegador enviando cookies localmente para o aplicativo desktop LibreGet" width="100%" />
</p>

### Instalação pelas lojas (Edge e Firefox)

- <img src="assets/readme/icon-edge.svg" width="18" height="18" align="absmiddle" alt="Microsoft Edge" /> **Microsoft Edge**: instale pela [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/idgicdkhanahmhplpeamffngojdjjgdm).
- <img src="assets/readme/icon-firefox.svg" width="18" height="18" align="absmiddle" alt="Firefox" /> **Firefox**: instale pela [Mozilla Add-ons (AMO)](https://addons.mozilla.org/firefox/addon/libreget/).

Abra o LibreGet, acesse **Configurações > Plugins > Extensão do navegador** e clique em **Parear extensão**.

### Chrome, Brave e outros navegadores Chromium

Ainda não há publicação na Chrome Web Store. Instale pelo pacote da release:

1. No LibreGet, abra **Configurações > Plugins > Extensão do navegador** e clique em **Download latest** ao lado de Chrome / Brave, ou acesse diretamente as [releases de OpenSelena/libreget-extension](https://github.com/OpenSelena/libreget-extension/releases/latest).
2. Baixe e extraia `libreget-chrome-extension.zip` (para teste temporário no Firefox, use `libreget-firefox-extension.zip` em `about:debugging#/runtime/this-firefox` > **Carregar extensão temporária**).
3. Abra `chrome://extensions` no Chrome, Brave ou outro navegador Chromium.
4. Ative o **Modo do desenvolvedor** no canto superior direito.
5. Clique em **Carregar sem compactação** e selecione a pasta extraída.
6. Volte ao LibreGet em **Configurações > Plugins > Extensão do navegador** e clique em **Parear extensão**.

Os cookies capturados aparecem em **Configurações > Cookies**, onde Courses e as ferramentas de Instagram, X e Pinterest os reutilizam. Safari não é suportado.

### Pareamento manual e fallback com o app fechado

Se **Parear extensão** expirar, abra as opções da extensão (botão direito no ícone > Opções). No LibreGet, abra **Pareamento manual**, revele e copie o **Token de pareamento** e cole nas opções da extensão. A ponte local escuta em `127.0.0.1`, portas `47720` a `47729`, com token por instalação.

Se o LibreGet estiver fechado ao clicar na extensão, o envio usa o esquema `libreget://`, enfileirando o link sem cookies.

---

## Tools: 156 utilitários em 24 categorias

Cada bloco em Tools aciona um comando Rust isolado (JSON na entrada e na saída), definido em [`src/lib/tools/catalog.ts`](src/lib/tools/catalog.ts): **127 prontos**, **27 em beta** e **2 planejados**. A busca reconhece palavras-chave em inglês e português (`legenda` encontra ferramentas de subtítulos) e possui filtro por sistema operacional. Ferramentas exclusivas de Windows exibem o aviso no próprio bloco.

<p align="center">
  <img src="assets/readme/illustration-tools.png" alt="Mascote pinguim abrindo uma caixa de ferramentas com ícones de áudio, legendas, PDF, imagens, arquivos, automação, celular, IA e análise" width="900" />
</p>

<p align="center">
  <img src="assets/readme/tools.webp" alt="Hub Tools do LibreGet exibindo 24 categorias com ícones vetoriais uniformes: YouTube, Fala e legendas, Edição de vídeo, Áudio, Instagram, X, Reddit, Pinterest, Twitch, Bilibili, Spotify, Música, LinkedIn, Jogos, PDF, Documentos, Imagens, Sistema, Arquivos, Downloads, Automação, Celular, IA e CTF e análise" width="900" />
</p>

Legenda de status: sem marca significa pronta, *beta* significa funcional mas ainda não testada em todo tipo de conta ou ambiente, *planejada* indica bloco reservado que ainda não executa ação.

<table>
  <tr>
    <td><img src="assets/readme/tools-instagram.webp" alt="Ferramentas de Instagram no LibreGet: baixar post, baixar vários links, áudio do reel, stories, destaques, quem viu o story, ver perfil, foto em HD, baixar perfil, quem não segue de volta, fãs, mútuos, quem deixou de seguir, seguidores fantasmas, lista branca, exportar dados, análise, comparar perfis, explorar hashtag, comentários, curtidas, sorteio, publicar e agendar" /></td>
    <td><img src="assets/readme/tools-x.webp" alt="Ferramentas de X / Twitter no LibreGet: baixar post, desenrolar thread, post em imagem, raio-X do perfil, mídia do perfil, busca avançada, exportar bookmarks, quem não segue de volta, seu arquivo do X e Grok" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-pinterest.webp" alt="Ferramentas de Pinterest no LibreGet: baixar pin, backup de board, backup de perfil, busca sem IA nem anúncios, pins parecidos, achar a fonte, duplicados, paleta de cores, galeria offline e ideias de palavras-chave" /></td>
    <td><img src="assets/readme/tools-pdf.webp" alt="Ferramentas de PDF no LibreGet: juntar, dividir, comprimir, converter, OCR, reparar, senha e permissões, marca d'água e numeração, cortar margens, sumário, verificar tarjas, PDF seguro e PDF para Markdown" /></td>
  </tr>
  <tr>
    <td><img src="assets/readme/tools-linkedin.webp" alt="Ferramentas de LinkedIn no LibreGet: panorama dos dados, conexões, mensagens e pontuação do perfil, lidas offline do arquivo oficial" /></td>
    <td><img src="assets/readme/tools-ctf.webp" alt="Ferramentas de CTF e análise no LibreGet: hash e HMAC, identificar arquivo, cifras clássicas, XOR, codificações e análise de frequência" /></td>
  </tr>
</table>

### <img src="https://cdn.simpleicons.org/youtube/FF0000" width="20" height="20" align="absmiddle" alt="YouTube" /> YouTube (11)

- **Baixar vídeo.** Cole um link e escolha qualidade, formato e legendas usando o motor da tela inicial.
- **Metadados.** Salve informações, descrição e miniatura sem o vídeo.
- **Thumbnails.** Navegue pelas capas e salve em qualquer resolução disponível.
- **Legendas.** Baixe legendas ou junte dois idiomas em um arquivo bilíngue.
- **Comentários e capítulos.** Busque comentários ou capítulos, filtre e exporte em JSON ou CSV.
- **Chat da live.** Salve o replay do chat em JSON ou CSV.
- **Oficina de legendas.** Edite, traduza e ajuste o tempo de SRT, VTT e ASS com forma de onda, sincronia de dois pontos, localizar e substituir, autocorreção e gramática/tradução via IA.
- **SponsorBlock.** Veja segmentos de patrocínio, intro e encerramento e copie as flags do yt-dlp para pulá-los.
- **Dislikes.** Consulte likes, dislikes e nota via Return YouTube Dislike.
- **Thumbnail real.** Inspecione frames do CDN em 25%, 50% e 75% em vez da capa escolhida.
- **Forçar H.264.** Guia para o botão da extensão que mantém o YouTube em H.264 em vez de VP9 ou AV1.

### <img src="https://api.iconify.design/ph/waveform.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="Fala e legendas" /> Fala e legendas (8)

- **Transcrever.** Converta áudio ou vídeo em legendas offline com whisper.cpp. Modelos baixam sob demanda, com aceleração Metal no macOS.
- **Texto para fala.** Gere voz usando Microsoft Edge com arquivo de legenda sincronizado.
- **Traduzir legendas.** Traduza um SRT usando seu provedor de IA ou LibreTranslate mantendo os tempos.
- **Dublar a partir de legendas.** Gere uma trilha de voz temporizada a partir de um SRT e opcionalmente substitua o áudio do vídeo. *beta*
- **Clonar voz**, **Criar voz** e **Isolar vocais.** Conecte a uma instância local do VoiceStudio. *beta*
- **Ditado.** Pressione um atalho global, fale e insira o texto do whisper no cursor. *beta*

### <img src="https://api.iconify.design/ph/film-slate.svg?color=%23A05BF0" width="20" height="20" align="absmiddle" alt="Edição de vídeo" /> Edição de vídeo (14)

- **Cortar trecho.** Recorte parte de um vídeo local e envie o resultado para a fila de downloads.
- **Converter.** Altere contêiner, codec ou resolução pelo plugin Convert.
- **Comprimir para um tamanho.** Mire um tamanho exato (como 10 MB ou 25 MB) com codificação em duas passagens.
- **Vídeo para GIF.** Exporte um clipe como GIF ou WebP animado com paleta otimizada.
- **Cortar silêncio.** Detecte trechos silenciosos e corte imagem e áudio juntos.
- **Converter legendas.** Converta entre SRT, VTT e ASS, ou queime legendas no vídeo.
- **Ressincronizar legendas.** Desloque, ajuste para outro framerate ou alinhe por duas âncoras.
- **Restaurar vídeo.** Aplique filtros FFmpeg de deflicker, denoise e deband.
- **Estabilizar vídeo.** Estabilização vidstab em duas passagens.
- **Foto para figurinha.** Formate foto ou clipe para os limites de sticker do WhatsApp ou Telegram.
- **Legendas automáticas** e **Texto para fala.** Atalhos para as ferramentas de Fala e legendas.
- **Gravar tela.** Grave tela e áudio do sistema com FFmpeg e buffer de replay. *beta*
- **Editor de linha do tempo.** Bloco reservado. *planejada*

### <img src="https://api.iconify.design/ph/speaker-high.svg?color=%23F0405A" width="20" height="20" align="absmiddle" alt="Áudio" /> Áudio (2)

- **Normalizar loudness.** Normalização EBU R128 em duas passagens.
- **Remover ruído.** Reduza chiado, ventoinha e ruído de sala localmente com RNNoise.

### <img src="https://cdn.simpleicons.org/instagram/E4405F" width="20" height="20" align="absmiddle" alt="Instagram" /> Instagram (24)

Usa sua sessão do Instagram capturada pela extensão do navegador. Leituras têm espaçamento e ações de escrita param ao detectar limite de taxa.

- **Baixar post.** Salve foto, vídeo, reel, IGTV ou carrossel.
- **Baixar vários links.** Baixe em lote a partir de URLs coladas ou arquivo `.txt`.
- **Áudio do reel.** Salve apenas o áudio em M4A ou MP3.
- **Stories.** Baixe stories, incluindo melhores amigos, sem marcar como vistos.
- **Destaques.** Baixe um destaque ou todos de um perfil.
- **Quem viu meu story.** Liste e exporte visualizadores dos stories ativos.
- **Ver perfil.** Exiba bio, contagens, avatar em HD e se segue você de volta.
- **Foto de perfil em HD.** Salve a foto de perfil em resolução original.
- **Baixar perfil.** Salve posts, reels, marcados ou salvos com limite configurável.
- **Quem não segue de volta.** Compare seguidores e seguindo, proteja contas com lista branca e dê unfollow com pausa.
- **Fãs.** Liste quem segue você sem você seguir de volta, com opção de remover.
- **Mútuos.** Liste contas que se seguem mutuamente.
- **Quem deixou de seguir.** Compare snapshots salvos para ver quem entrou e saiu.
- **Seguidores fantasmas.** Classifique seguidores por curtidas e comentários.
- **Lista branca.** Proteja contas de sugestões de unfollow.
- **Exportar dados.** Leia offline o zip "Baixar suas informações" da Meta (solicitações pendentes, melhores amigos, bloqueados).
- **Análise de perfil.** Veja taxa de engajamento, cadência, melhores horários, hashtags e posts principais.
- **Comparar perfis.** Compare até seis perfis lado a lado.
- **Explorar hashtag.** Veja contagem, posts recentes e principais, hashtags relacionadas e baixe.
- **Exportar comentários.** Exporte comentários de um post para CSV com filtro.
- **Quem curtiu.** Liste e exporte contas que curtiram um post.
- **Sorteio.** Sorteie ganhadores entre comentários com regras de menções, palavra-chave e uma entrada por pessoa.
- **Publicar.** Envie foto, carrossel, reel, vídeo ou story via sessão ou Graph API. *beta*
- **Agendar posts.** Coloque posts na fila enquanto o LibreGet permanecer aberto. *beta*

### <picture><source media="(prefers-color-scheme: dark)" srcset="https://cdn.simpleicons.org/x/FFFFFF" /><img src="https://cdn.simpleicons.org/x/000000" width="20" height="20" align="absmiddle" alt="X" /></picture> X / Twitter (10)

Dados públicos usam a API do FxTwitter sem login. Dados privados (bookmarks, listas de seguidos e Grok no X) usam sua sessão do X salva no gerenciador de cookies.

- **Baixar post.** Salve vídeos, imagens e GIFs de um post.
- **Desenrolar thread.** Reúna uma thread em uma página e exporte em Markdown, HTML ou texto.
- **Post em imagem.** Gere uma imagem PNG do post.
- **Raio-X do perfil.** Analise engajamento, horários, top posts e hashtags.
- **Mídia do perfil.** Baixe fotos e vídeos de um perfil em qualidade original.
- **Busca avançada.** Monte buscas com operadores, veja tendências e exporte resultados.
- **Exportar bookmarks.** Exporte bookmarks e pastas para JSON, CSV, Markdown ou HTML. *beta*
- **Quem não segue de volta.** Compare seguindo e seguidores com lista branca. *beta*
- **Seu arquivo do X.** Analise o zip oficial offline (estatísticas, top posts, curtidas, listas).
- **Grok.** Consulte o Grok com busca ao vivo no X ou resuma threads via API da xAI ou sua sessão do X. *beta*

### <img src="https://cdn.simpleicons.org/reddit/FF4500" width="20" height="20" align="absmiddle" alt="Reddit" /> Reddit (3)

- **Baixar post.** Salve vídeo v.redd.it com áudio, galerias, imagens únicas e links externos.
- **Arquivar thread.** Salve post e comentários em Markdown, HTML e JSON bruto.
- **Ler exportação de dados.** Resuma offline o zip oficial de dados do Reddit.

### <img src="https://cdn.simpleicons.org/pinterest/E60023" width="20" height="20" align="absmiddle" alt="Pinterest" /> Pinterest (10)

Pins e boards públicos funcionam sem login. Cookies são necessários apenas para boards secretos e para remover dos salvos.

- **Baixar pin.** Salve imagens originais, vídeos MP4, GIFs, carrosséis ou páginas de story.
- **Backup de board.** Salve board ou seção com originais, vídeos, metadados CSV/JSON e sincronização incremental.
- **Backup de perfil.** Faça backup de boards públicos em pastas separadas e dos pins criados.
- **Busca sem IA nem anúncios.** Filtre imagens marcadas como IA, pins promovidos e vídeos antes de baixar.
- **Pins parecidos.** Navegue, filtre e baixe resultados de "Mais ideias".
- **Achar a fonte.** Veja link de destino, criador, verificação de link quebrado, Wayback Machine e busca reversa.
- **Duplicados num board.** Detecte pins idênticos e quase idênticos, com remoção opcional.
- **Paleta de cores.** Extraia paletas em hex, CSS ou JSON.
- **Galeria offline, PDF, CSV.** Exporte um board em HTML pesquisável, moodboard em PDF ou CSV.
- **Ideias de palavras-chave.** Obtenha sugestões, refinamentos e termos mais frequentes nos pins principais.

### <img src="https://cdn.simpleicons.org/twitch/9146FF" width="20" height="20" align="absmiddle" alt="Twitch" /> Twitch (2)

- **Pacote de emotes.** Baixe emotes e badges de um canal na Twitch, BTTV, FFZ e 7TV agrupados por provedor.
- **Chat do VOD.** Exporte replay de chat de VOD ou clipe em JSON, CSV e legendas com picos de atividade.

### <img src="https://cdn.simpleicons.org/bilibili/00A1D6" width="20" height="20" align="absmiddle" alt="Bilibili" /> Bilibili (2)

O download de vídeos fica na tela inicial. Estas duas ferramentas cuidam dos comentários danmaku.

- **Exportar danmaku.** Salve danmaku em XML, ASS ou JSON sem baixar o vídeo.
- **Queimar danmaku.** Desenhe os comentários em um clipe local e exporte em MP4.

### <img src="https://cdn.simpleicons.org/spotify/1DB954" width="20" height="20" align="absmiddle" alt="Spotify" /> Spotify (2)

- **Temas e cores.** Aplique temas do Spicetify ao cliente desktop do Spotify. *beta*
- **Extensões.** Instale extensões e apps do Marketplace do Spicetify. *beta*

### <img src="https://api.iconify.design/ph/music-notes.svg?color=%23FF5E7A" width="20" height="20" align="absmiddle" alt="Música" /> Música (3)

- **Playlist para M3U.** Combine uma playlist exportada com arquivos locais e grave `.m3u8` e `.pls`.
- **Letras sincronizadas.** Busque letras no LRCLIB e salve arquivos `.lrc` ao lado de cada faixa.
- **Histórico do Spotify.** Inspecione offline o arquivo completo de dados do Spotify.

### <img src="https://api.iconify.design/simple-icons/linkedin.svg?color=%232E8CE6" width="20" height="20" align="absmiddle" alt="LinkedIn" /> LinkedIn (4)

Processa localmente o arquivo oficial de dados exportados do LinkedIn sem exigir login.

- **Panorama dos dados.** Resuma conexões, mensagens, publicações e segmentação de anúncios.
- **Conexões.** Filtre, agrupe e exporte sua lista de conexões.
- **Mensagens.** Navegue pelas conversas e exporte localmente.
- **Pontuação do perfil.** Avalie a completude do perfil offline.

### <img src="https://api.iconify.design/ph/game-controller.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="Jogos" /> Jogos (3)

- **Álbum do Switch.** Importe capturas e clipes do cartão SD do Nintendo Switch nomeados por jogo e data.
- **Organizador de clipes.** Separe capturas do Game Bar, ShadowPlay, OBS e Steam em pastas por jogo.
- **Roda no Linux?** Consulte a classificação ProtonDB para um jogo ou para toda sua biblioteca Steam.

### <img src="https://api.iconify.design/ph/file-pdf.svg?color=%23F04850" width="20" height="20" align="absmiddle" alt="PDF" /> PDF (13)

- **Juntar.** Combine vários PDFs na ordem desejada.
- **Dividir.** Extraia páginas ou separe um PDF em vários arquivos.
- **Comprimir.** Reduza o tamanho de um PDF.
- **Converter.** Converta PDF para imagens ou Word e vice-versa.
- **OCR.** Torne PDFs escaneados pesquisáveis. *beta*
- **Reparar PDF.** Reconstrua arquivos com tabela xref quebrada, download truncado ou bytes extras no início.
- **Senha e permissões.** Criptografe com AES-128 ou remova a senha de um PDF que você já abre.
- **Marca d'água e numeração.** Adicione marcas d'água de texto ou numeração Bates.
- **Cortar margens.** Remova bordas brancas automaticamente ou manualmente.
- **Sumário.** Leia marcadores existentes ou crie um índice.
- **Verificar tarjas.** Detecte texto ainda presente sob tarjas pretas.
- **PDF seguro.** Rasterize páginas para remover scripts e formulários.
- **PDF para Markdown.** Exporte Markdown estruturado com títulos, listas e tabelas.

### <img src="https://api.iconify.design/ph/file-text.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="Documentos" /> Documentos (5)

- **SlideShare para PDF.** Baixe slides do SlideShare e reúna em um PDF.
- **Exportar Google Docs.** Exporte Docs, Slides e Sheets públicos em PDF, DOCX, PPTX ou XLSX.
- **Páginas do Calameo.** Salve páginas do Calameo como SVG ou JPG. *beta*
- **Galerias de imagens.** Baixe galerias e perfis de 250+ sites via gallery-dl.
- **Scribd.** Bloco reservado. *planejada*

### <img src="https://api.iconify.design/ph/images.svg?color=%23E0A800" width="20" height="20" align="absmiddle" alt="Imagens" /> Imagens (9)

- **Upscale.** Rode Real-ESRGAN em GPU Vulkan em 2x, 3x ou 4x. *beta*
- **Redimensionar imagens.** Redimensione em lote por largura, altura, ajuste ou percentual com conversão opcional.
- **Comprimir para um tamanho.** Encontre a maior qualidade que caiba no limite de KB desejado.
- **Metadados e GPS.** Veja e remova metadados EXIF, câmera e localização sem recodificar pixels.
- **Fotos duplicadas.** Detecte duplicatas recomprimidas, redimensionadas ou cortadas por hash perceptual.
- **Costurar screenshots.** Una capturas com rolagem em uma única imagem.
- **Pacote de ícones.** Gere `favicon.ico`, PNGs web, `apple-touch-icon` e `.icns` de macOS.
- **Spritesheet.** Fatie spritesheets em quadros, empacote com atlas ou redimensione em lote.
- **OCR.** Extraia texto de imagens e slides. *beta*

### <img src="https://api.iconify.design/ph/broom.svg?color=%231A9EB5" width="20" height="20" align="absmiddle" alt="Sistema" /> Sistema (10, itens exclusivos de Windows indicados)

- **Limpar caches.** Liste temporários, logs e caches por sistema e revise antes de remover.
- **Analisador de disco.** Veja o uso de espaço em treemap e lista dos maiores arquivos, com envio para a lixeira.
- **Bloquear anúncios via hosts.** Gerencie um bloco dedicado no arquivo hosts sem tocar nas suas linhas próprias.
- **Gerenciador de inicialização.** Liste e ative/desative itens da inicialização. *beta*
- **Desinstalador.** Remova programas e arquivos residuais. *beta*
- **Escudo de privacidade.** Ajuste telemetria, ID de anúncios e rastreamento do Windows. Apenas Windows. *beta*
- **Endurecer o Windows.** Alterne ajustes reversíveis do hardentools (macros, AutoRun, script host, UAC, Defender). Apenas Windows. *beta*
- **Debloat do Windows.** Remova apps pré-instalados da Microsoft Store. Apenas Windows. *beta*
- **Limpador de registro.** Analise entradas órfãs e salve backup `.reg` antes de remover. Apenas Windows. *beta*
- **Atualizador de programas.** Atualize apps em lote via winget, Chocolatey e Scoop. Apenas Windows. *beta*

### <img src="https://api.iconify.design/ph/folder-simple.svg?color=%23C8842E" width="20" height="20" align="absmiddle" alt="Arquivos" /> Arquivos (5)

- **Duplicados.** Encontre arquivos idênticos por hash.
- **Renomear em lote.** Pré-visualize regras com regex, contadores e caixa antes de aplicar.
- **Exclusão segura.** Sobrescreva dados antes de remover o arquivo.
- **Encontrar arquivos.** Busque com Everything no Windows, Spotlight no macOS ou fd no Linux.
- **Manter acordado.** Impeça suspensão do sistema durante tarefas longas.

### <img src="https://api.iconify.design/ph/cloud-arrow-down.svg?color=%231E6FE8" width="20" height="20" align="absmiddle" alt="Downloads" /> Downloads (2)

- **Download acelerado.** Baixe arquivos grandes com até 16 conexões, retomada e checksum via aria2.
- **Manifesto HLS / DASH.** Salve fluxos `.m3u8` ou `.mpd` em MP4 com FFmpeg, Referer e cookies.

### <img src="https://api.iconify.design/ph/cursor-click.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="Automação" /> Automação (1)

- **Auto clicker.** Cliques automáticos com velocidade configurável, atalho global, limites e intervalos aleatórios. *beta*

### <img src="https://api.iconify.design/ph/device-mobile.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="Celular" /> Celular (1)

- **Enviar para o celular.** Envie arquivos, links e texto para um dispositivo KDE Connect pareado.

### <img src="https://api.iconify.design/ph/sparkle.svg?color=%235C7CFF" width="20" height="20" align="absmiddle" alt="IA" /> IA (6)

- **Comparar preços.** Compare preços de LLMs entre provedores com dados de LiteLLM e models.dev.
- **Gastos com IA.** Acompanhe gastos locais por dia, modelo e tarefa.
- **Modelos locais (Ollama).** Liste, baixe e remova modelos locais do Ollama.
- **Humanizar texto.** Reescreva textos usando o provedor de IA configurado. *beta*
- **Chaves de API.** Guarde chaves localmente, teste conexões, consulte saldo (OpenRouter, DeepSeek, SiliconFlow, New API) e exporte para Claude Code, Codex, Cherry Studio, opencode ou `.env`.
- **Servidor MCP.** Exponha 37 ferramentas do LibreGet via Model Context Protocol na ponte local usando um token MCP dedicado (separado do token de pareamento da extensão). Veja [Servidor MCP para agentes de IA](#servidor-mcp-para-agentes-de-ia). *beta*

### <img src="https://api.iconify.design/ph/sword.svg?color=%238B949E" width="20" height="20" align="absmiddle" alt="CTF e análise" /> CTF e análise (6)

Utilitários offline para hashes, inspeção de arquivos e cifras clássicas.

- **Hash e HMAC.** Calcule MD5, família SHA, CRC-32 e HMAC de texto ou arquivo e identifique hashes desconhecidos.
- **Identificar arquivo.** Veja magic bytes, strings legíveis, entropia e dados ocultos após o fim do arquivo.
- **Cifras clássicas.** Codifique, decodifique ou faça força bruta em César, ROT13, Atbash, Vigenère e Rail Fence.
- **XOR.** Aplique ou recupere chaves XOR de byte único e repetidas.
- **Codificações.** Converta e detecte base64, base32, hex, URL, entidades HTML, binário e morse.
- **Análise de frequência.** Calcule histograma, entropia e índice de coincidência.

As ferramentas de IA usam o provedor definido em **Configurações > IA** (OpenAI, Anthropic ou qualquer endpoint local compatível com OpenAI, como Ollama ou LM Studio). As chaves ficam no disco e não vão para logs.

---

## Servidor MCP para agentes de IA

<p align="center">
  <img src="assets/readme/illustration-agents.png" alt="Mascote pinguim em um terminal trocando arquivos e links com um pequeno robô" width="900" />
</p>

Ative o servidor MCP em **Tools > IA > Servidor MCP**. O LibreGet expõe **37 ferramentas** via Streamable HTTP JSON-RPC (`POST /mcp`) na ponte local (`127.0.0.1:47720` a `47729`), protegidas por um token MCP dedicado e separado do token de pareamento da extensão (o endpoint rejeita o token de pareamento). Copie o token MCP ou a configuração gerada do cliente em **Tools > IA > Servidor MCP**. *beta*

As ferramentas expostas incluem:
- Fila de downloads: `download_url`, `download_enqueue`, `downloads_queue`, `download_status`, `download_cancel`, `download_pause`, `download_resume`, `aria2_download`, `gallery_download`
- YouTube, X e Instagram: `youtube_sponsorblock`, `youtube_dislikes`, `x_post`, `x_thread`, `x_profile`, `x_search`, `x_trends`, `instagram_profile`
- PDF, imagens e fala: `pdf_info`, `pdf_merge`, `pdf_split`, `pdf_text`, `pdf_render`, `pdf_sanitize`, `tts_speak`, `transcribe`, `image_resize`, `ocr`
- Arquivos e sistema: `find_duplicates`, `file_search`, `disk_volumes`, `disk_scan`, `clean_scan`, `startup_items`, `installed_apps`
- IA: `ai_prices`, `ai_keys`, `humanize`

A tela exibe trechos de configuração prontos para colar em Claude Code, Claude Desktop, Cursor, VS Code, Goose e Codex.

---

## Plugins embutidos

Os três plugins principais ficam em `src-tauri/plugins/` e são compilados diretamente no binário desktop, evitando falhas de download externo ou ABI. O Marketplace mostra versão, autor, descrição, chave para ativar e permissões.

<p align="center">
  <img src="assets/readme/marketplace.webp" alt="Marketplace do LibreGet listando Media Converter v1.0.3, Course Downloader v1.4.1 e Telegram Downloader v1.2.1 com autor, descrição, chaves e botões Uninstall" width="900" />
</p>

### <img src="https://api.iconify.design/ph/graduation-cap.svg?color=%23F28500" width="20" height="20" align="absmiddle" alt="Courses" /> Courses (`v1.4.1`)

Suporta **Hotmart**, **Udemy**, **Kiwify** e **Skool**. Entre pelo webview do app, com cookies da extensão ou com credenciais quando suportado. Hotmart usa login OIDC (com fallback `check_token`) e lista produtos gratuitos, acessos só do Club e links externos. Udemy mostra o sumário para escolha de seções e contagem de aulas com DRM antes de começar, converte legendas VTT para SRT, verifica HLS para resoluções maiores, apara bytes zerados na retomada e baixa recursos do curso. Aulas com DRM são puladas e informadas.

### <img src="https://cdn.simpleicons.org/telegram/2CA5E0" width="20" height="20" align="absmiddle" alt="Telegram" /> Telegram (`v1.2.1`)

Entre com QR code ou telefone. Navegue por canais e grupos, filtre por foto, vídeo, documento ou áudio, busque arquivos e baixe itens individuais ou lotes com progresso. Os arquivos ficam em `{download_dir}/LibreGram/{channel_name}/`.

### <img src="https://api.iconify.design/ph/arrows-clockwise.svg?color=%232AA845" width="20" height="20" align="absmiddle" alt="Convert" /> Convert (`v1.0.3`)

Conversão offline com FFmpeg para vídeo e áudio (contêiner, codec, resolução, bitrate e compressão) com aceleração por GPU quando suportada pelo sistema.

---

## Outros recursos

- Paleta de comandos (**Ctrl+K** ou **Cmd+K**) para ir a qualquer página, configuração ou ferramenta.
- Aviso de detecção da área de transferência para enfileirar links copiados.
- Gerenciador de cookies por domínio, alimentado pela extensão ou importação de `cookies.txt`, com teste por domínio.
- Resumos de transcrições de URL em **Configurações > IA** (curto, equilibrado ou detalhado no idioma escolhido).
- Transferência ponto a ponto de arquivos por código de palavras entre duas instalações do LibreGet.
- Ícone na bandeja, iniciar com o sistema, iniciar minimizado e impedir suspensão durante downloads.
- Histórico editável do comando yt-dlp em downloads concluídos e com falha.
- 14 temas (`dark`, `light`, 4 variantes Catppuccin, `one-dark-pro`, `dracula`, 3 NyxVamp e 3 E-ink), mais `system`.
- 12 idiomas: inglês, português, espanhol, francês, italiano, grego, russo, japonês, persa, laosiano, chinês simplificado e chinês tradicional.
- Builds desktop para Windows (x64), macOS (Apple Silicon e Intel) e Linux (x86_64 e ARM64), mais APKs nativos para Android (`arm64-v8a` e `x86_64`).

---

## Privacidade e limites

<p align="center">
  <img src="assets/readme/illustration-privacy.png" alt="Mascote pinguim segurando um notebook com o ícone do LibreGet e um cadeado verde dentro de um escudo" width="700" />
</p>

O processamento acontece no seu computador. O LibreGet não exige conta, não passa seus downloads por servidor próprio e não envia telemetria sobre o que você baixa. Cookies e chaves de API ficam no perfil local. Conexões de saída vão apenas aos sites pedidos, ao GitHub para verificar atualizações e baixar ferramentas gerenciadas e ao provedor de IA configurado ao usar recursos de IA.

O LibreGet baixa apenas conteúdo que sua própria sessão logada já acessa. Ele não burla DRM, não quebra paywalls e não compartilha credenciais; aulas com DRM são puladas e informadas. Você responde por respeitar direitos autorais e os termos de uso de cada plataforma. Veja **Sobre > Termos e ética** no app.

---

## Perguntas frequentes

**O LibreGet é gratuito?**
Sim. Licença GPL-3.0, sem plano pago, sem anúncios e sem conta obrigatória.

**O LibreGet é apenas uma interface para o yt-dlp?**
Não. O yt-dlp cobre mais de 1.800 sites, e o LibreGet o baixa, verifica e atualiza. Além disso, o app traz extratores nativos, arquivamento de perfis com Nami, fila com retomada, 156 utilitários em Tools e os plugins embutidos Courses, Telegram e Convert.

**Dá para baixar cursos da Udemy ou da Hotmart que eu comprei?**
Sim. O plugin embutido Courses suporta Hotmart, Udemy, Kiwify e Skool. Entre pelo app, escolha o curso (e seções na Udemy) e baixe aulas e anexos. Aulas com DRM são puladas e informadas.

**Dá para baixar stories, melhores amigos ou destaques do Instagram?**
Sim, usando sua sessão capturada pela extensão do navegador. Stories são baixados sem marcar como vistos.

**Dá para baixar vídeos, threads ou toda a mídia de um perfil no X?**
Sim. Posts públicos não exigem login. Bookmarks, listas de seguidos e Grok no X exigem sua sessão.

**Dá para fazer backup de um board do Pinterest em qualidade original?**
Sim, incluindo vídeos, seções, boards secretos com cookies e sincronização incremental.

**Ele retoma downloads interrompidos?**
Sim. Arquivos parciais ficam no disco e continuam depois, e respostas com limite de taxa repetem com backoff.

**Quais formatos de saída são suportados?**
Vídeo: MP4, MKV ou WebM. Áudio: MP3, M4A, Opus, FLAC ou WAV. Legendas: SRT, VTT ou ASS (embutida ou separada).

**Precisa de Python, Node ou terminal?**
Não. Instale e abra o app. O único comando de terminal é remover a quarentena do Gatekeeper no macOS na primeira abertura.

**Existe app para Android?**
Sim. As releases trazem `LibreGet_x.y.z_android-arm64-v8a.apk` e `LibreGet_x.y.z_android-x86_64.apk` para Android 8.0+ (API 26+).

**Um agente de IA pode controlar o LibreGet?**
Sim. Ative o servidor MCP em **Tools > IA > Servidor MCP** para expor 37 ferramentas via `POST /mcp` para Claude Code, Claude Desktop, Cursor, VS Code, Goose e Codex.

**Dá para transcrever vídeo offline?**
Sim. **Tools > Fala e legendas > Transcrever** executa whisper.cpp localmente. Modelos são baixados sob demanda.

**Dá para rodar de um pendrive?**
Sim, no Windows, colocando um arquivo vazio `portable.txt` ao lado do executável.

**Qual pacote Linux escolher?**
Debian e Ubuntu: `.deb`. Fedora, openSUSE e família RHEL: `.rpm`. Outras distribuições: `.AppImage`. Há builds `x86_64` e `ARM64`. O LibreGet não está no Flathub.

---

## Linha de comando

O `libreget-cli` sai em todas as releases para Windows (`x86_64-pc-windows-msvc`), macOS (`aarch64-apple-darwin`, `x86_64-apple-darwin`) e Linux (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`). Baixe `libreget-cli-<versão>-<alvo>` na [última release](https://github.com/OpenSelena/libreget/releases/latest).

```bash
libreget-cli info <url>                                # título, formatos e tamanho
libreget-cli download <url> -q 1080 -o ~/Videos
libreget-cli download <url> --audio-only --subs en,pt
libreget-cli batch links.txt -m 3                      # uma URL por linha, 3 simultâneas
libreget-cli search "rust async" -n 20 --json          # busca no YouTube/SoundCloud (NDJSON)
libreget-cli archive <url> --dest ~/Archive --max-gb 5 # arquivo retomável de canal/playlist/busca
libreget-cli import-cookies cookies.txt                # formato Netscape
```

Flags globais: `--json` e `--proxy <url>`.

Para o Instagram, use o link de uma publicação como `https://www.instagram.com/p/SHORTCODE/` ou de um Story individual como `https://www.instagram.com/stories/USERNAME/NUMERIC_ID/`. Para baixar Stories, importe como padrão uma conta com acesso ao conteúdo. Se o Story não for encontrado, tiver expirado ou houver mais de uma correspondência, o comando falha sem baixar todos os Stories da conta. Downloads diretos do Instagram não aceitam `--audio-only`.

Use `libreget-cli --json info URL` para conferir o tipo de mídia antes de baixar. Fotos retornam `Photo`. Carrosséis retornam `Carousel` e a quantidade de itens em `format_count`. No último registro de `--json download` de um carrossel, `file_paths` lista os caminhos dos arquivos na ordem da publicação e `file_path` indica o último arquivo. Para um Story individual, os dois comandos retornam o `story_id` verificado como uma sequência de dígitos decimais em uma string.

---

## Compilar do código-fonte

Para compilar localmente, instale [Rust](https://rustup.rs/) (versão fixada em `1.97.0` em [`rust-toolchain.toml`](rust-toolchain.toml)), [Node.js](https://nodejs.org/) 18+ e [pnpm](https://pnpm.io/) (`10.29.3` em `package.json`).

```bash
git clone https://github.com/OpenSelena/libreget.git
cd libreget
pnpm install
pnpm tauri dev
```

<details>
<summary>Dependências de build no Linux</summary>

```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf libasound2-dev libpipewire-0.3-dev clang libclang-dev
```

</details>

Build de produção sem a chave privada de atualização do mantenedor:

```bash
pnpm tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

Os plugins `courses`, `telegram` e `convert` ficam em `src-tauri/plugins/` e compilam diretamente no binário desktop.

---

## Política de assinatura de código

Assinatura gratuita no Windows solicitada à [SignPath.io](https://about.signpath.io), com certificados emitidos pela [SignPath Foundation](https://signpath.org). Os artefatos de release do Windows estão sem assinatura enquanto a revisão da política `release-signing` está pendente.

- **Committers e revisores**: [Proprietários da OpenSelena](https://github.com/orgs/OpenSelena/people?query=role%3Aowner) (`igect`, `ebnycuhie`)
- **Aprovadores**: [Proprietários da OpenSelena](https://github.com/orgs/OpenSelena/people?query=role%3Aowner) (`igect`, `ebnycuhie`)
- **Política de privacidade**: Veja [Privacidade e limites](#privacidade-e-limites).

---

## Créditos

O LibreGet usa:
- [yt-dlp](https://github.com/yt-dlp/yt-dlp), [FFmpeg](https://ffmpeg.org/), [gallery-dl](https://github.com/mikf/gallery-dl) e [aria2](https://aria2.github.io/)
- [librqbit](https://github.com/ikatson/rqbit) para torrents
- [whisper.cpp](https://github.com/ggerganov/whisper.cpp) para transcrição local
- [Tauri 2](https://tauri.app/), [Rust](https://www.rust-lang.org/) e [SvelteKit](https://kit.svelte.dev/) com Svelte 5
- [cat-catch](https://github.com/xifangczy/cat-catch), [SponsorBlock](https://sponsor.ajay.app/), [Return YouTube Dislike](https://returnyoutubedislike.com/), [FxTwitter](https://github.com/FxEmbed/FxEmbed) e [Spicetify](https://spicetify.app/)

O LibreGet é um fork independente de [OmniGet](https://github.com/tonhowtf/omniget) e não tem afiliação com OmniGet ou Antonio Leandro. Manutenção e releases são conduzidas por [Igect](https://github.com/igect).

---

## Contribuir e traduzir

Envie bugs e pull requests em [Issues](https://github.com/OpenSelena/libreget/issues) e [Pull requests](https://github.com/OpenSelena/libreget/pulls). Suporte da comunidade no [Telegram](https://t.me/OpenSelena).

[Guia de contribuição](CONTRIBUTING.md) · [Acessibilidade](ACCESSIBILITY.md) · [Código de conduta](CODE_OF_CONDUCT.md) · [Política de segurança](SECURITY.md) ([igect@vk.com](mailto:igect@vk.com))

As traduções acontecem no [Weblate](https://hosted.weblate.org/engage/libreget/). Pull requests de código e documentação devem mirar a branch `dev`.

O mascote pinguim pertence ao LibreGet. Não use ativos da marca comercialmente nem os empacote em forks enganosos de terceiros sem permissão.

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily-rust.svg" alt="OpenSelena/libreget: #2 Repositório do Dia em Rust | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-daily.svg" alt="OpenSelena/libreget: #3 Repositório do Dia | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly-rust.svg" alt="OpenSelena/libreget: #3 Repositório da Semana em Rust | Trendshift" /></a>
  <a href="https://trendshift.io/repositories/271692?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-271692"><img src="assets/readme/badge-trendshift-weekly.svg" alt="OpenSelena/libreget: #16 Repositório da Semana | Trendshift" /></a>
</p>

<p align="center">
  <a href="https://star-history.com/#OpenSelena/libreget&Date"><img src="https://api.star-history.com/svg?repos=OpenSelena/libreget&type=Date" alt="Histórico de estrelas de OpenSelena/libreget" width="600" /></a>
</p>

<p align="center">
  <a href="https://github.com/OpenSelena/libreget/releases/latest"><b>Baixar o LibreGet</b></a> · <a href="LICENSE">GPL-3.0</a>
</p>
