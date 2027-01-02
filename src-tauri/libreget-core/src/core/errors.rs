/// Codigo para link cuja assinatura/acesso foi removido antes de gravar no
/// WAL (ver `flight_recorder::redact_url`): reabrir a URL redigida nunca vai
/// funcionar, entao o erro diz isso em vez de um 403 generico.
pub const LINK_EXPIRED_CODE: &str = "LINK_EXPIRED";

pub const LINK_EXPIRED_MESSAGE: &str =
    "LINK_EXPIRED: This link has expired or had its access key removed for privacy. Paste the original link again.";

pub fn is_link_expired_error(error: &str) -> bool {
    let lower = error.to_lowercase();
    lower.contains("link_expired")
        || lower.contains("link expired")
        || lower.contains("expired link")
}

pub const BOT_CHECK_MESSAGE: &str = "Sign in to confirm you're not a bot.";

/// Prefer the final yt-dlp error over warnings from earlier extraction attempts.
pub fn is_bot_check(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    let error = lower
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with("error:"))
        .unwrap_or(&lower);
    error.contains("sign in to confirm you're not a bot")
        || error.contains("sign in to confirm you’re not a bot")
        || error.contains("sign in to confirm you are not a bot")
}

/// Categorias que não adianta tentar de novo: a fonte está quebrada ou o
/// pós-processamento falhou por falta de dados, não por azar de rede.
pub fn is_terminal_category(category: &str) -> bool {
    matches!(
        category,
        "not_found"
            | "broken_source"
            | "postprocess_failed"
            | "restricted"
            | "auth_required"
            | "link_expired"
    )
}

/// Codigo HTTP citado na mensagem (`HTTP Error 503`, `status 502`...), se houver.
fn http_status_code(lower: &str) -> Option<u16> {
    for marker in [
        "http error ",
        "http/1.1 ",
        "http/2 ",
        "http ",
        "status code ",
        "status ",
    ] {
        let mut rest = lower;
        while let Some(at) = rest.find(marker) {
            let after = &rest[at + marker.len()..];
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() == 3 {
                if let Ok(code) = digits.parse::<u16>() {
                    if (100..600).contains(&code) {
                        return Some(code);
                    }
                }
            }
            rest = &rest[at + marker.len()..];
        }
    }
    None
}

pub fn classify_download_error(error: &str) -> (&str, &str) {
    let lower = error.to_lowercase();

    // Antes de tudo: e a mensagem que o proprio app grava quando uma URL
    // redigida volta do WAL ou quando o downloader detecta assinatura morta.
    // Cair em `unknown` faria o retry automatico martelar um link que nunca
    // vai abrir de novo.
    if is_link_expired_error(error) {
        return ("link_expired", LINK_EXPIRED_MESSAGE);
    }

    if is_bot_check(error) {
        return ("auth_required", BOT_CHECK_MESSAGE);
    }

    // 5xx e temporaire por definicao: diferente de 403/404, tentar de novo
    // daqui a pouco e a resposta certa. Fica antes de `broken_source` para
    // que "unable to download video data: HTTP Error 503" seja retryable e
    // nao terminal.
    if http_status_code(&lower).is_some_and(|s| (500..600).contains(&s))
        || lower.contains("service unavailable")
        || lower.contains("bad gateway")
        || lower.contains("gateway timeout")
        || lower.contains("gateway time-out")
        || lower.contains("internal server error")
    {
        return (
            "server_error",
            "The server had a temporary error (service unavailable). Try again later.",
        );
    }

    // Antes de tudo que casa com "yt-dlp"/"ffmpeg": a mensagem do Reddit era
    // "yt-dlp: Preprocessing: Conversion failed!" e caía em `ytdlp_needed`,
    // que mandava instalar o yt-dlp que já estava instalado.
    if lower.contains("fragment") && (lower.contains("not found") || lower.contains("404"))
        || lower.contains("downloaded file is empty")
        || lower.contains("conflicting range")
        || lower.contains("unable to download video data")
        || lower.contains("no video formats found")
    {
        return (
            "broken_source",
            "The source served incomplete or missing media (fragments not found). The content is probably gone.",
        );
    }

    if lower.contains("conversion failed")
        || lower.contains("postprocessing:") && lower.contains("error")
    {
        return (
            "postprocess_failed",
            "Post-processing failed: the downloaded streams are incomplete or unsupported.",
        );
    }

    if lower.contains("cookie")
        || lower.contains("login")
        || lower.contains("sign in")
        || lower.contains("authentication")
        || lower.contains("403")
    {
        return ("auth_required", "This content requires login. Install the browser extension and visit the site while logged in.");
    }

    if lower.contains("captcha")
        || lower.contains("blocking")
        || lower.contains("rate limit")
        || lower.contains("429")
        || lower.contains("too many")
    {
        return (
            "rate_limited",
            "Too many requests. Try again in a few minutes.",
        );
    }

    if lower.contains("private") || lower.contains("restricted") || lower.contains("age") {
        return ("restricted", "This content is private or age-restricted.");
    }

    if lower.contains("downloaded file") && lower.contains("not found") {
        return (
            "file_missing",
            "Downloaded file could not be located in the output folder.",
        );
    }

    if lower.contains("not found")
        || lower.contains("404")
        || lower.contains("unavailable")
        || lower.contains("deleted")
    {
        return ("not_found", "Content not found or has been deleted.");
    }

    if lower.contains("ffmpeg") || lower.contains("mux") || lower.contains("merge") {
        return (
            "ffmpeg_needed",
            "FFmpeg is required for this download. Install it from Settings.",
        );
    }

    if lower.contains("yt-dlp") || lower.contains("ytdlp") || lower.contains("no downloader") {
        return (
            "ytdlp_needed",
            "yt-dlp is required. Install it from Settings.",
        );
    }

    if lower.contains("nsig") || lower.contains("signature") || lower.contains("cipher") {
        return (
            "ytdlp_outdated",
            "yt-dlp needs updating. Restart the app to auto-update.",
        );
    }

    ("unknown", error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_source_is_terminal_not_unknown() {
        for msg in [
            "yt-dlp: Preprocessing: Conversion failed!",
            "ERROR: fragment 1 not found, unable to continue",
            "ERROR: The downloaded file is empty",
            "ERROR: Conflicting range for fragment",
            "ERROR: unable to download video data: HTTP Error 404",
        ] {
            let (cat, _) = classify_download_error(msg);
            assert!(is_terminal_category(cat), "{msg} → {cat}");
            assert_ne!(cat, "unknown");
            assert_ne!(cat, "ytdlp_needed");
        }
    }

    #[test]
    fn server_errors_are_classified_and_retryable() {
        for msg in [
            "HTTP Error 503: Service Unavailable",
            "http error 500",
            "status code 502 Bad Gateway",
            "Internal Server Error",
            "unable to download video data: HTTP Error 504",
        ] {
            let (cat, _) = classify_download_error(msg);
            assert_eq!(cat, "server_error", "{msg} -> {cat}");
            assert!(!is_terminal_category(cat), "{msg} -> {cat}");
        }
        // 404 continua sendo fonte morta, nao erro de servidor.
        assert_eq!(
            classify_download_error("unable to download video data: HTTP Error 404").0,
            "broken_source"
        );
    }

    #[test]
    fn link_expired_is_terminal_and_named() {
        for msg in [
            LINK_EXPIRED_MESSAGE,
            "link_expired",
            "This link expired yesterday",
        ] {
            assert!(is_link_expired_error(msg), "{msg}");
            let (cat, hint) = classify_download_error(msg);
            assert_eq!(cat, "link_expired", "{msg} -> {cat}");
            assert!(hint.starts_with(LINK_EXPIRED_CODE), "{hint}");
            assert!(is_terminal_category(cat), "{msg} -> {cat}");
        }
        assert!(!is_link_expired_error("HTTP Error 503"));
    }

    #[test]
    fn network_and_rate_limit_still_retry() {
        assert!(!is_terminal_category(
            classify_download_error("HTTP Error 429").0
        ));
        assert!(!is_terminal_category(
            classify_download_error("connection reset").0
        ));
    }
}
