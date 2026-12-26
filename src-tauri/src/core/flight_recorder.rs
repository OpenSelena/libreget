//! Caixa-preta: os ultimos N eventos do app, redigidos, para anexar a um bug
//! report.
//!
//! O `download_log` que ja existe e por download e some no restart. Isto e
//! global e atravessa downloads, plugins e bootstrap — o que falta quando
//! alguem diz "parou de funcionar" e nao sabe dizer quando comecou.
//!
//! O item aqui e a **redacao**, nao o buffer. Um despejo de log que vaza cookie
//! ou token e pior que nenhum despejo, porque o usuario cola em issue publica
//! achando que e seguro. Por isso a redacao e funcao pura e testada por classe
//! de segredo, e o buffer e so um `VecDeque` limitado em eventos e em bytes.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};

/// Quantos eventos ficam retidos. Alto o bastante para cobrir uma sessao de
/// download, baixo o bastante para caber num comentario de issue.
pub const CAPACITY: usize = 500;

/// Teto em bytes do buffer inteiro. Sem ele, 500 eventos gigantes (um stack
/// trace, um JSON de yt-dlp) virariam dezenas de MiB de RAM sem limite.
pub const MAX_BYTES: usize = 5 * 1024 * 1024;

const REDACTED: &str = "[REDACTED]";

/// Redige uma linha inteira: URLs primeiro (query assinada, userinfo), depois
/// pares `chave=valor` e headers, por ultimo o diretorio pessoal.
pub fn redact(line: &str) -> String {
    redact_keyed(&redact_urls_in_text(line))
}

const SAFE_QUERY_KEYS: &[&str] = &[
    "v",
    "list",
    "t",
    "index",
    "start",
    "end",
    "time_continue",
    "id",
    "p",
    "page",
    "vid",
    "video_id",
    "playlist",
    "pl",
    "item_id",
    "bvid",
    "aid",
    "cid",
    "ep_id",
    "season_id",
    "story_fbid",
    "fbid",
    "hl",
    "lang",
];

const SAFE_VALUE_MAX: usize = 64;

/// Redige uma URL: fica scheme/host/porta/caminho e as chaves de query
/// `$SAFE_QUERY_KEYS` com valor curto e nao-token. Todo o resto (assinatura,
/// expiracao, userinfo, fragmento, segmento de caminho com cara de token)
/// vira `[REDACTED]`. E o que o WAL grava: uma URL assinada recuperada depois
/// nao pode ser reaberta como se ainda valesse — ver `LINK_EXPIRED`.
pub fn redact_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let Ok(parsed) = url::Url::parse(trimmed) else {
        return redact_non_url(trimmed);
    };
    if parsed.cannot_be_a_base() {
        return redact_non_url(trimmed);
    }
    let mut out = String::with_capacity(trimmed.len());
    out.push_str(parsed.scheme());
    out.push_str("://");
    if !parsed.username().is_empty() || parsed.password().is_some() {
        out.push_str(REDACTED);
        out.push('@');
    }
    if let Some(host) = parsed.host_str() {
        out.push_str(host);
    }
    if let Some(port) = parsed.port() {
        out.push(':');
        out.push_str(&port.to_string());
    }
    let segments: Vec<String> = parsed
        .path()
        .split('/')
        .map(|seg| {
            if segment_looks_like_token(seg) {
                REDACTED.to_string()
            } else {
                seg.to_string()
            }
        })
        .collect();
    out.push_str(&segments.join("/"));
    if let Some(query) = parsed.query() {
        out.push('?');
        out.push_str(&redact_query(query));
    }
    if parsed.fragment().is_some_and(|f| !f.is_empty()) {
        out.push('#');
        out.push_str(REDACTED);
    }
    out
}

fn redact_non_url(raw: &str) -> String {
    let cut = raw.find(['?', '#']).unwrap_or(raw.len());
    let mut out = redact_keyed(&raw[..cut]);
    if cut < raw.len() {
        out.push_str(REDACTED);
    }
    out
}

fn redact_query(query: &str) -> String {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (raw_key, value) = match pair.split_once('=') {
                Some((k, v)) => (k, Some(v)),
                None => (pair, None),
            };
            let key = urlencoding::decode(raw_key)
                .map(|k| k.into_owned())
                .unwrap_or_else(|_| raw_key.to_string());
            let key_is_plain = !key.is_empty()
                && key.len() <= 40
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '[' | ']'));
            if !key_is_plain {
                return REDACTED.to_string();
            }
            let safe = SAFE_QUERY_KEYS.iter().any(|s| s.eq_ignore_ascii_case(&key));
            match value {
                Some(v) if safe && v.len() <= SAFE_VALUE_MAX && !segment_looks_like_token(v) => {
                    format!("{raw_key}={v}")
                }
                Some(_) => format!("{raw_key}={REDACTED}"),
                None if safe => raw_key.to_string(),
                None => REDACTED.to_string(),
            }
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn segment_looks_like_token(seg: &str) -> bool {
    let decoded = urlencoding::decode(seg)
        .map(|s| s.into_owned())
        .unwrap_or_else(|_| seg.to_string());
    if decoded.starts_with("eyJ") && decoded.len() >= 20 {
        return true;
    }
    let mut run = 0usize;
    let mut has_digit = false;
    let mut has_alpha = false;
    for c in decoded.chars() {
        if c.is_ascii_alphanumeric() {
            run += 1;
            has_digit |= c.is_ascii_digit();
            has_alpha |= c.is_ascii_alphabetic();
            if run >= 24 && has_digit && has_alpha {
                return true;
            }
        } else {
            run = 0;
            has_digit = false;
            has_alpha = false;
        }
    }
    false
}

pub fn is_redacted_url(url: &str) -> bool {
    url.contains(REDACTED)
}

/// Redige toda URL completa dentro de um texto (titulo, mensagem de erro).
pub fn redact_urls(text: &str) -> String {
    redact_urls_in_text(text)
}

fn redact_urls_in_text(text: &str) -> String {
    // ASCII lowercase preserva offsets byte a byte, entao os indices achados
    // aqui valem para o texto original mesmo com UTF-8 multibyte no meio.
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    loop {
        let next = [
            lower[cursor..].find("https://"),
            lower[cursor..].find("http://"),
        ]
        .into_iter()
        .flatten()
        .min();
        let Some(rel) = next else { break };
        let start = cursor + rel;
        let mut end = text[start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>' | '`'))
            .map(|n| start + n)
            .unwrap_or(text.len());
        while end > start
            && !text[start..end].ends_with(REDACTED)
            && matches!(
                text.as_bytes()[end - 1],
                b'.' | b',' | b';' | b':' | b')' | b']' | b'}'
            )
        {
            end -= 1;
        }
        out.push_str(&text[cursor..start]);
        out.push_str(&redact_url(&text[start..end]));
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    out
}

/// Substitui todo segredo conhecido por um marcador estavel.
///
/// Blocklist e o inverso do que se quer para seguranca, mas aqui e inevitavel:
/// a entrada e log arbitrario de yt-dlp, ffmpeg e plugins, e nao existe forma de
/// enumerar o que e seguro. A mitigacao e cobrir por *classe* de segredo e
/// testar cada uma, em vez de por padrao literal.
fn redact_keyed(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;

    while !rest.is_empty() {
        match next_secret(rest) {
            Some((start, len, replacement)) => {
                // `get` em vez de indexar: offset fora de fronteira UTF-8
                // (log com multibyte colado no segredo) nao pode virar panic.
                let Some(head) = rest.get(..start) else { break };
                let Some(tail) = rest.get(start + len..) else {
                    break;
                };
                out.push_str(head);
                out.push_str(replacement);
                rest = tail;
            }
            None => {
                out.push_str(rest);
                break;
            }
        }
    }

    redact_home_paths(&out)
}

/// Acha o proximo segredo: `(offset, comprimento, substituto)`.
fn next_secret(hay: &str) -> Option<(usize, usize, &'static str)> {
    // ASCII-only: `to_lowercase` pode mudar o tamanho em bytes (ex.: 'İ')
    // e deslocar todos os offsets em relacao a `hay`.
    let lower = hay.to_ascii_lowercase();
    let mut best: Option<(usize, usize, &'static str)> = None;

    // Chave=valor, em query string, header ou linha de config.
    const KEYED: &[&str] = &[
        "cookie=",
        "cookies=",
        "token=",
        "access_token=",
        "refresh_token=",
        "api_key=",
        "apikey=",
        "key=",
        "password=",
        "passwd=",
        "pass=",
        "secret=",
        "authorization=",
        "sessdata=",
        "bili_jct=",
        "auth=",
        "session=",
        "sig=",
        "signature=",
        "expires=",
        "x-amz-credential=",
        "x-amz-security-token=",
        "x-goog-credential=",
        "policy=",
        "po_token=",
    ];
    for k in KEYED {
        if let Some(i) = lower.find(k) {
            let value_start = i + k.len();
            let value_len = hay[value_start..]
                .find(|c: char| c.is_whitespace() || c == '&' || c == ';' || c == '"' || c == '\'')
                .unwrap_or(hay.len() - value_start);
            if value_len > 0 {
                let cand = (value_start, value_len, REDACTED);
                if best.is_none_or(|(b, _, _)| cand.0 < b) {
                    best = Some(cand);
                }
            }
        }
    }

    // Header inteiro (`Cookie: ...`, `Authorization: ...` ate o fim da linha).
    for key in [
        "cookie:",
        "set-cookie:",
        "authorization:",
        "proxy-authorization:",
    ] {
        if let Some(i) = lower.find(key) {
            let start = i + key.len();
            let len = hay[start..].find(['\r', '\n']).unwrap_or(hay.len() - start);
            if len > 0 && best.is_none_or(|(b, _, _)| start < b) {
                best = Some((start, len, REDACTED));
            }
        }
    }

    // Flag de CLI cujo valor vai ate o fim da linha.
    for key in [
        "--password ",
        "--username ",
        "--proxy ",
        "--cookies ",
        "--add-header ",
    ] {
        if let Some(i) = lower.find(key) {
            let start = i + key.len();
            if start < hay.len() && best.is_none_or(|(b, _, _)| start < b) {
                best = Some((start, hay.len() - start, REDACTED));
            }
        }
    }

    // Userinfo em URL (`scheme://user:pass@host`): so a parte antes do `@`.
    for (i, _) in lower.match_indices("://") {
        let start = i + 3;
        let end = hay[start..]
            .find(|c: char| c == '/' || c.is_whitespace())
            .map(|n| start + n)
            .unwrap_or(hay.len());
        if let Some(at) = hay[start..end].rfind('@') {
            if best.is_none_or(|(b, _, _)| start < b) {
                best = Some((start, at + 1, "[REDACTED]@"));
            }
        }
    }

    // Header `Authorization: Bearer <token>`. O ramo `authorization:` acima ja
    // cobre o caso comum; este fica para "Bearer" solto na linha.
    if let Some(i) = lower.find("bearer ") {
        let value_start = i + "bearer ".len();
        let value_len = hay[value_start..]
            .find(char::is_whitespace)
            .unwrap_or(hay.len() - value_start);
        if value_len > 0 {
            let cand = (value_start, value_len, REDACTED);
            if best.is_none_or(|(b, _, _)| cand.0 < b) {
                best = Some(cand);
            }
        }
    }

    best
}

/// Troca o diretorio pessoal por `~`, nas tres convencoes.
///
/// Nome de usuario num path e identificavel e vaza sozinho — muita gente cola o
/// log sem olhar. Prefixo puro (`/Users/` sem nome depois) e pulado, nao
/// interrompe a busca: o proximo path da linha ainda precisa sair redigido.
fn redact_home_paths(line: &str) -> String {
    let mut out = line.to_string();
    for prefix in ["/Users/", "/home/", "\\Users\\"] {
        let mut cursor = 0;
        let sep = if prefix.contains('\\') { '\\' } else { '/' };
        while let Some(rel) = out[cursor..].find(prefix) {
            let i = cursor + rel;
            let after = i + prefix.len();
            let end = out[after..]
                .find(|c: char| c == sep || c.is_whitespace())
                .map(|e| after + e)
                .unwrap_or(out.len());
            if end == after {
                cursor = after;
                continue;
            }
            out.replace_range(i..end, "~");
            cursor = i + 1;
        }
    }
    out
}

/// Corta em `max` bytes sem partir um caractere UTF-8.
fn truncate_to_bytes(s: &str, max: usize) -> String {
    if s.len() <= max {
        s.to_string()
    } else {
        s[..s.floor_char_boundary(max)].to_string()
    }
}

/// Buffer circular limitado por contagem **e** por bytes, sem estado global.
///
/// Extraido de proposito: com o buffer atras de um `static`, dois testes que
/// gravam eventos disputam a mesma estrutura e um deles falha de forma
/// intermitente. Testar a estrutura direto elimina a corrida em vez de
/// contorna-la com serializacao de teste.
#[derive(Debug)]
pub struct Recorder {
    events: VecDeque<String>,
    capacity: usize,
    bytes: usize,
}

impl Recorder {
    pub fn new(capacity: usize) -> Self {
        Self {
            events: VecDeque::with_capacity(capacity.min(1024)),
            capacity: capacity.max(1),
            bytes: 0,
        }
    }

    /// Grava um evento. A redacao acontece **na entrada**, nao no despejo: um
    /// segredo que entra em claro ja vazou para quem tiver acesso a memoria, e
    /// o despejo pode ser esquecido. Eventos maiores que o teto sao truncados
    /// em fronteira UTF-8; o excedente desaloja os mais antigos primeiro.
    pub fn record(&mut self, event: &str) {
        let redacted = truncate_to_bytes(&redact(event), MAX_BYTES);
        while !self.events.is_empty()
            && (self.events.len() >= self.capacity || self.bytes + redacted.len() > MAX_BYTES)
        {
            match self.events.pop_front() {
                Some(old) => self.bytes = self.bytes.saturating_sub(old.len()),
                None => break,
            }
        }
        self.bytes = self.bytes.saturating_add(redacted.len());
        self.events.push_back(redacted);
    }

    /// Do mais antigo ao mais recente.
    pub fn dump(&self) -> Vec<String> {
        self.events.iter().cloned().collect()
    }

    /// Esvazia e devolve a memoria alocada: um `clear` que mantem o pico de
    /// alocacao nao limita nada.
    pub fn clear(&mut self) {
        self.events.clear();
        self.events.shrink_to_fit();
        self.bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Bytes ocupados pelos eventos retidos (apos redacao e truncamento).
    pub fn total_bytes(&self) -> usize {
        self.bytes
    }
}

static BUFFER: OnceLock<Mutex<Recorder>> = OnceLock::new();

fn buffer() -> &'static Mutex<Recorder> {
    BUFFER.get_or_init(|| Mutex::new(Recorder::new(CAPACITY)))
}

/// Lock tolerante a poison: um panic segurando o buffer nao pode calar o
/// recorder pelo resto da sessao — o evento perdido e exatamente o do crash.
fn lock_buffer() -> std::sync::MutexGuard<'static, Recorder> {
    buffer()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn record(event: &str) {
    lock_buffer().record(event);
}

pub fn dump() -> Vec<String> {
    lock_buffer().dump()
}

pub fn clear() {
    lock_buffer().clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redige_cookie_em_query_string() {
        let s = redact("GET /video?id=42&cookie=abc123def&x=1");
        assert!(!s.contains("abc123def"), "{s}");
        assert!(s.contains("cookie=[REDACTED]"), "{s}");
        // O resto da linha precisa sobreviver, senao o log perde utilidade.
        assert!(s.contains("id=42"), "{s}");
        assert!(s.contains("x=1"), "{s}");
    }

    #[test]
    fn redige_cada_classe_de_segredo() {
        let casos = [
            ("SESSDATA=deadbeef", "deadbeef"),
            ("bili_jct=abc99", "abc99"),
            ("Authorization: Bearer eyJhbGciOi", "eyJhbGciOi"),
            ("--api_key=sk-live-1234", "sk-live-1234"),
            ("password=hunter2", "hunter2"),
            ("access_token=ya29.a0Af", "ya29.a0Af"),
            ("?sig=9f8e7d6c", "9f8e7d6c"),
        ];
        for (entrada, segredo) in casos {
            let s = redact(entrada);
            assert!(!s.contains(segredo), "vazou {segredo:?} em {s:?}");
            assert!(s.contains("[REDACTED]"), "{s}");
        }
    }

    #[test]
    fn redige_o_nome_de_usuario_do_caminho() {
        // Path pessoal identifica a pessoa sozinho, e e o que mais aparece em
        // log colado em issue publica.
        for (entrada, proibido) in [
            ("/Users/openselena/Downloads/x.mp4", "openselena"),
            ("/home/maria/videos", "maria"),
            ("C:\\Users\\Joao\\AppData", "Joao"),
        ] {
            let s = redact(entrada);
            assert!(!s.contains(proibido), "vazou usuario em {s:?}");
            assert!(s.contains('~'), "{s}");
        }
    }

    #[test]
    fn linha_sem_segredo_atravessa_intacta() {
        // Redacao agressiva demais destroi o valor do log.
        let limpa = "[ytdlp] merging formats 137+140 into out.mp4";
        assert_eq!(redact(limpa), limpa);
    }

    #[test]
    fn multiplos_segredos_na_mesma_linha() {
        let s = redact("cookie=aaa&token=bbb&keep=ok");
        assert!(!s.contains("aaa") && !s.contains("bbb"), "{s}");
        assert!(s.contains("keep=ok"), "{s}");
        assert_eq!(s.matches("[REDACTED]").count(), 2, "{s}");
    }

    #[test]
    fn o_buffer_descarta_o_mais_antigo_e_preserva_a_ordem() {
        let mut r = Recorder::new(5);
        for i in 0..15 {
            r.record(&format!("evento {i}"));
        }
        let d = r.dump();
        assert_eq!(d.len(), 5);
        assert_eq!(d.first().unwrap(), "evento 10");
        assert_eq!(d.last().unwrap(), "evento 14");
    }

    #[test]
    fn o_buffer_guarda_redigido_e_nao_o_original() {
        // Redigir so no despejo deixaria o segredo em memoria e dependeria de
        // ninguem esquecer de chamar a redacao no caminho de saida.
        let mut r = Recorder::new(4);
        r.record("cookie=segredo_absoluto");
        assert!(!r.dump()[0].contains("segredo_absoluto"), "{:?}", r.dump());
    }

    #[test]
    fn capacidade_zero_nao_vira_buffer_que_engole_tudo() {
        let mut r = Recorder::new(0);
        r.record("a");
        r.record("b");
        assert_eq!(r.len(), 1);
        assert_eq!(r.dump(), vec!["b"]);
    }

    #[test]
    fn redact_url_preserva_video_e_remove_assinatura() {
        // A URL do usuario precisa continuar reabrivel (bumper `v=`/`t=`
        // seguros); a assinatura de CDN nao — e ela que expira.
        let s = redact_url(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s&token=supersecreto&sig=abc123",
        );
        assert!(s.contains("v=dQw4w9WgXcQ"), "{s}");
        assert!(s.contains("t=42s"), "{s}");
        assert!(!s.contains("supersecreto"), "{s}");
        assert!(!s.contains("abc123"), "{s}");
        assert!(s.contains("token=[REDACTED]"), "{s}");
    }

    #[test]
    fn redact_url_remove_userinfo_e_chaves_x_amz() {
        let s =
            redact_url("https://user:hunter2@example.com/f?X-Amz-Signature=feedface&Expires=999");
        assert!(!s.contains("hunter2"), "{s}");
        assert!(!s.contains("feedface"), "{s}");
        assert!(s.contains("[REDACTED]"), "{s}");
        assert!(is_redacted_url(&s));
    }

    #[test]
    fn redact_alcanca_url_com_token_no_meio_da_linha() {
        let s = redact("baixando https://cdn.example.com/v.mp4?sig=9f8e7d6c5b4a fim");
        assert!(!s.contains("9f8e7d6c5b4a"), "{s}");
        assert!(s.contains("cdn.example.com/v.mp4"), "{s}");
    }

    #[test]
    fn buffer_respeita_o_teto_de_bytes_desalojando_os_antigos() {
        // 500 eventos cabem na contagem, mas nao nos 5 MiB: sem o teto em
        // bytes isto seria ~10 MiB de RAM.
        let mut r = Recorder::new(CAPACITY);
        let grande = "a".repeat(20_000);
        for _ in 0..600 {
            r.record(&grande);
        }
        assert!(r.total_bytes() <= MAX_BYTES, "bytes={}", r.total_bytes());
        assert!(r.len() < 600, "len={}", r.len());
        r.clear();
        assert_eq!(r.total_bytes(), 0);
        assert!(r.is_empty());
    }

    #[test]
    fn evento_maior_que_o_teto_e_truncado_em_fronteira_utf8() {
        // 'é' tem 2 bytes: um corte em MAX_BYTES cairia no meio de um
        // caractere se fosse feito por indice cru.
        let mut r = Recorder::new(4);
        let enorme = "é".repeat(MAX_BYTES);
        r.record(&enorme);
        let d = r.dump();
        assert_eq!(d.len(), 1);
        assert!(d[0].len() <= MAX_BYTES, "len={}", d[0].len());
        assert!(d[0].is_char_boundary(d[0].len()));
        assert!(r.total_bytes() <= MAX_BYTES);
    }

    #[test]
    fn redact_nao_panica_com_multibyte_colado_no_segredo() {
        // 'İ' minusculo em Unicode ocupa 3 bytes (2 no original): com
        // `to_lowercase` os offsets deslocavam e o slice parti a linha.
        for entrada in [
            "İtoken=abc12345",
            "vídeo 🎬 cookie=segredo fim",
            "título https://example.com/á?token=xyz999 fim",
        ] {
            let s = redact(entrada);
            assert!(s.contains("[REDACTED]"), "{entrada:?} -> {s:?}");
            assert!(!s.contains("abc12345"), "{s:?}");
            assert!(!s.contains("segredo"), "{s:?}");
            assert!(!s.contains("xyz999"), "{s:?}");
        }
    }

    #[test]
    fn buffer_envenenado_nao_cala_o_recorder() {
        // Um panic segurando o mutex nao pode transformar todo `record`
        // seguinte em no-op silencioso pelo resto da sessao.
        let join = std::thread::spawn(|| {
            let _guard = buffer().lock().unwrap_or_else(|e| e.into_inner());
            panic!("envenena o buffer de proposito");
        });
        assert!(join.join().is_err());

        record("token=naovaazou123");
        let d = dump();
        assert!(
            d.iter().any(|l| l.contains("[REDACTED]")),
            "despejo apos poison: {d:?}"
        );
        clear();
    }
}
