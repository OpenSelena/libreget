//! Radio Javan support via direct `api2` requests.
//!
//! `yt-dlp`'s built-in Radio Javan extractor is broken, so `libreget-mobile-core` queries
//! `https://www.radiojavan.com/api2/...` (and resolves `rj.app/{ma,a,ps}` short links with a
//! single no-redirect request) and emits yt-dlp-compatible info JSON (`Probed::Video` /
//! `Probed::List`) for `--load-info-json`.

use crate::engine::ytdlp::{info_from_json, Probed, MAX_ENTRIES};
use crate::errors::{self, ErrorCode, Failure};
use crate::model::Entry;
use futures_util::StreamExt;
use reqwest::StatusCode;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::time::Duration;
use url::Url;

pub const API_BASE: &str = "https://www.radiojavan.com/api2";
pub const SHORT_BASE: &str = "https://rj.app";
pub const PLAY_BASE: &str = "https://play.radiojavan.com";
pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";

const MAX_API_BYTES: usize = 8 * 1024 * 1024;
const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;
const API_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const API_BODY_TIMEOUT: Duration = Duration::from_secs(30);
const SHORT_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const ERROR_BODY_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_LIST_ENTRIES: usize = MAX_ENTRIES as usize;

#[derive(Debug, Clone)]
struct Endpoints {
    api_base: String,
    short_base: String,
    play_base: String,
}

impl Endpoints {
    fn production() -> Self {
        Self {
            api_base: API_BASE.to_string(),
            short_base: SHORT_BASE.to_string(),
            play_base: PLAY_BASE.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArtistTab {
    All,
    Songs,
    Videos,
    Podcasts,
    Albums,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RjTarget {
    Song(String),
    Podcast(String),
    PodcastShow(String),
    ShortPodcastShow(String),
    Video(String),
    Album(String),
    ShortAlbum(String),
    Mp3Playlist(String),
    VideoPlaylist(String),
    AutoPlaylist(String),
    Artist { name: String, tab: ArtistTab },
    ShortArtist(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RjItemKind {
    Song,
    Podcast,
    Video,
}

impl RjItemKind {
    fn id_prefix(self) -> &'static str {
        match self {
            RjItemKind::Song => "song",
            RjItemKind::Podcast => "podcast",
            RjItemKind::Video => "video",
        }
    }

    fn key_tag(self) -> u8 {
        match self {
            RjItemKind::Song => 0,
            RjItemKind::Podcast => 1,
            RjItemKind::Video => 2,
        }
    }
}

#[derive(Debug, Clone)]
struct RjStream {
    format_id: String,
    ext: String,
    url: String,
    width: u32,
    height: u32,
    bitrate_kbps: Option<f64>,
    is_audio: bool,
    is_hls: bool,
}

#[derive(Debug, Clone)]
struct RjItem {
    id: String,
    kind: RjItemKind,
    display_title: String,
    track_title: String,
    artist: String,
    uploader: String,
    album: Option<String>,
    description: Option<String>,
    release_year: Option<u32>,
    duration: Option<f64>,
    thumbnail: Option<String>,
    canonical_url: String,
    streams: Vec<RjStream>,
}

enum FetchError {
    HttpStatus(StatusCode),
    Failure(Failure),
}

impl FetchError {
    fn into_failure(self, url: &str, endpoint: &str) -> Failure {
        match self {
            FetchError::HttpStatus(status) => http_status_failure(status, url, endpoint),
            FetchError::Failure(f) => f,
        }
    }
}

fn is_rj_host(host: &str) -> bool {
    host == "radiojavan.com"
        || host.ends_with(".radiojavan.com")
        || host == "rj.app"
        || host.ends_with(".rj.app")
}

fn is_short_host(host: &str) -> bool {
    host == "rj.app" || host.ends_with(".rj.app")
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// RFC 3986 unreserved percent-encoder (spaces become `%20`, never `+`).
fn percent_encode(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

/// Strict UTF-8 percent-decoder matching `decodeURIComponent`: rejects malformed `%`
/// sequences (incomplete escapes or non-hex digits) and invalid UTF-8.
fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

fn decode_segment(raw: &str, plus_as_space: bool) -> Option<String> {
    let prepared = if plus_as_space {
        raw.replace('+', " ")
    } else {
        raw.to_string()
    };
    let decoded = percent_decode(&prepared)?;
    let trimmed = decoded.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    Some(trimmed.to_string())
}

fn url_path_lower(url_str: &str) -> String {
    if let Ok(parsed) = Url::parse(url_str.trim()) {
        return parsed.path().to_ascii_lowercase();
    }
    url_str
        .split(['?', '#'])
        .next()
        .unwrap_or(url_str)
        .trim()
        .to_ascii_lowercase()
}

fn is_hls_url(url_str: &str) -> bool {
    url_path_lower(url_str).ends_with(".m3u8")
}

fn parse_podcast_segments(rest: &[&str]) -> Option<RjTarget> {
    let first = decode_segment(rest.first()?, false)?;
    if first.eq_ignore_ascii_case("show") {
        decode_segment(rest.get(1)?, false).map(RjTarget::PodcastShow)
    } else {
        Some(RjTarget::Podcast(first))
    }
}

fn parse_playlist_segments(rest: &[&str]) -> Option<RjTarget> {
    let first = decode_segment(rest.first()?, false)?;
    match first.to_ascii_lowercase().as_str() {
        "mp3" | "mp3s" => decode_segment(rest.get(1)?, false).map(RjTarget::Mp3Playlist),
        "video" | "videos" => decode_segment(rest.get(1)?, false).map(RjTarget::VideoPlaylist),
        "podcast" | "podcasts" => None,
        _ => Some(RjTarget::AutoPlaylist(first)),
    }
}

fn parse_target(url_str: &str) -> Option<RjTarget> {
    let parsed = Url::parse(url_str.trim()).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    let host_owned = parsed.host_str()?.to_ascii_lowercase();
    let host = host_owned.strip_suffix('.').unwrap_or(&host_owned);
    if !is_rj_host(host) {
        return None;
    }
    let segments: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();
    let s0 = decode_segment(segments.first()?, false)?.to_ascii_lowercase();

    if is_short_host(host)
        || matches!(
            s0.as_str(),
            "m" | "p" | "v" | "pm" | "pv" | "ma" | "a" | "ps"
        )
    {
        let code = decode_segment(segments.get(1)?, false)?;
        return match s0.as_str() {
            "m" => Some(RjTarget::Song(code)),
            "p" => Some(RjTarget::Podcast(code)),
            "v" => Some(RjTarget::Video(code)),
            "pm" => Some(RjTarget::Mp3Playlist(code)),
            "pv" => Some(RjTarget::VideoPlaylist(code)),
            "ma" => Some(RjTarget::ShortAlbum(code)),
            "a" => Some(RjTarget::ShortArtist(code)),
            "ps" => Some(RjTarget::ShortPodcastShow(code)),
            _ => None,
        };
    }

    match s0.as_str() {
        "song" | "mp3" => decode_segment(segments.get(1)?, false).map(RjTarget::Song),
        "mp3s" => {
            match decode_segment(segments.get(1)?, false)?
                .to_ascii_lowercase()
                .as_str()
            {
                "mp3" => decode_segment(segments.get(2)?, false).map(RjTarget::Song),
                "album" => decode_segment(segments.get(2)?, false).map(RjTarget::Album),
                _ => None,
            }
        }
        "podcast" => parse_podcast_segments(&segments[1..]),
        "podcasts" => {
            match decode_segment(segments.get(1)?, false)?
                .to_ascii_lowercase()
                .as_str()
            {
                "podcast" => parse_podcast_segments(&segments[2..]),
                "show" => decode_segment(segments.get(2)?, false).map(RjTarget::PodcastShow),
                _ => None,
            }
        }
        "video" => decode_segment(segments.get(1)?, false).map(RjTarget::Video),
        "videos" => {
            if decode_segment(segments.get(1)?, false)?.eq_ignore_ascii_case("video") {
                decode_segment(segments.get(2)?, false).map(RjTarget::Video)
            } else {
                None
            }
        }
        "album" => decode_segment(segments.get(1)?, false).map(RjTarget::Album),
        "playlist" => parse_playlist_segments(&segments[1..]),
        "playlists" => {
            if decode_segment(segments.get(1)?, false)?.eq_ignore_ascii_case("playlist") {
                parse_playlist_segments(&segments[2..])
            } else {
                None
            }
        }
        "artist" | "artists" => {
            let name = decode_segment(segments.get(1)?, true)?;
            let tab = match segments.get(2) {
                None => ArtistTab::All,
                Some(seg) => match decode_segment(seg, false)?.to_ascii_lowercase().as_str() {
                    "mp3s" | "songs" | "tracks" => ArtistTab::Songs,
                    "videos" => ArtistTab::Videos,
                    "podcasts" => ArtistTab::Podcasts,
                    "albums" => ArtistTab::Albums,
                    _ => ArtistTab::All,
                },
            };
            Some(RjTarget::Artist { name, tab })
        }
        _ => None,
    }
}

/// Returns `true` when `url` is a supported Radio Javan link handled directly by this module.
pub fn handles(url: &str) -> bool {
    parse_target(url).is_some()
}

/// Probe a Radio Javan URL directly through `api2`. Returns `None` for non-Radio-Javan or
/// unsupported paths so the caller can fall through to other extractors/error reporting.
pub async fn probe(
    http: &reqwest::Client,
    no_redirect_http: crate::net::NoRedirectClient<'_>,
    url: &str,
    _note: &(dyn Fn(String) + Send + Sync),
) -> Option<Result<Probed, Failure>> {
    let target = parse_target(url)?;
    let endpoints = Endpoints::production();
    Some(probe_target(http, no_redirect_http, &endpoints, target, url).await)
}

async fn probe_target(
    http: &reqwest::Client,
    no_redirect_http: crate::net::NoRedirectClient<'_>,
    endpoints: &Endpoints,
    initial: RjTarget,
    original_url: &str,
) -> Result<Probed, Failure> {
    let target = match &initial {
        RjTarget::ShortAlbum(_) | RjTarget::ShortArtist(_) | RjTarget::ShortPodcastShow(_) => {
            let fallback;
            let client = match no_redirect_http {
                crate::net::NoRedirectClient::Client(c) => c,
                crate::net::NoRedirectClient::Unavailable(err) => {
                    return Err(errors::by_code(
                        ErrorCode::Network,
                        original_url,
                        format!("Failed to build no-redirect HTTP client: {err}"),
                    ));
                }
                crate::net::NoRedirectClient::Default => {
                    fallback = crate::net::build_no_redirect_slot(&crate::net::effective(
                        &crate::config::Settings::default(),
                    ))
                    .map_err(|e| {
                        errors::by_code(
                            ErrorCode::Network,
                            original_url,
                            format!("Failed to build no-redirect HTTP client: {e}"),
                        )
                    })?;
                    &fallback
                }
            };
            resolve_short_target(client, endpoints, initial, original_url).await?
        }
        _ => initial,
    };

    match &target {
        RjTarget::Song(id) => {
            let json = fetch_json(http, endpoints, "mp3", "id", id, original_url).await?;
            let item = parse_song_item(&json, endpoints, original_url)?;
            Ok(item_to_probed(item, endpoints, original_url))
        }
        RjTarget::Podcast(id) => {
            let json = fetch_json(http, endpoints, "podcast", "id", id, original_url).await?;
            let item = parse_podcast_item(&json, endpoints, original_url)?;
            Ok(item_to_probed(item, endpoints, original_url))
        }
        RjTarget::Video(id) => {
            let json = fetch_json(http, endpoints, "video", "id", id, original_url).await?;
            let item = parse_video_item(&json, endpoints, original_url)?;
            Ok(item_to_probed(item, endpoints, original_url))
        }
        RjTarget::Album(slug) => {
            let json = fetch_json(http, endpoints, "mp3", "id", slug, original_url).await?;
            parse_album_list(&json, slug, endpoints, original_url)
        }
        RjTarget::PodcastShow(slug) => {
            let json =
                fetch_json(http, endpoints, "podcast_show", "id", slug, original_url).await?;
            parse_podcast_show_list(&json, slug, endpoints, original_url)
        }
        RjTarget::Mp3Playlist(id) => {
            let json = fetch_json(http, endpoints, "mp3_playlist", "id", id, original_url).await?;
            parse_playlist_list(&json, id, RjItemKind::Song, endpoints, original_url)
        }
        RjTarget::VideoPlaylist(id) => {
            let json =
                fetch_json(http, endpoints, "video_playlist", "id", id, original_url).await?;
            parse_playlist_list(&json, id, RjItemKind::Video, endpoints, original_url)
        }
        RjTarget::AutoPlaylist(id) => {
            match fetch_json_inner(http, endpoints, "mp3_playlist", "id", id, original_url).await {
                Ok(mp3_json) => {
                    if !is_empty_playlist_json(&mp3_json) {
                        return parse_playlist_list(
                            &mp3_json,
                            id,
                            RjItemKind::Song,
                            endpoints,
                            original_url,
                        );
                    }
                }
                Err(FetchError::HttpStatus(StatusCode::NOT_FOUND | StatusCode::GONE)) => {}
                Err(err) => return Err(err.into_failure(original_url, "mp3_playlist")),
            }
            let video_json =
                fetch_json(http, endpoints, "video_playlist", "id", id, original_url).await?;
            parse_playlist_list(&video_json, id, RjItemKind::Video, endpoints, original_url)
        }
        RjTarget::Artist { name, tab } => {
            let json = fetch_json(http, endpoints, "artist", "query", name, original_url).await?;
            parse_artist_list(&json, name, *tab, endpoints, original_url)
        }
        RjTarget::ShortAlbum(_) | RjTarget::ShortArtist(_) | RjTarget::ShortPodcastShow(_) => {
            unreachable!("short targets are resolved above")
        }
    }
}

fn has_cf_mitigated_header(resp: &reqwest::Response) -> bool {
    resp.headers()
        .get("cf-mitigated")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("challenge"))
}

fn looks_like_cloudflare_body(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    lower.contains("cloudflare")
        || lower.contains("cf-chl")
        || lower.contains("cf-browser-verification")
        || lower.contains("just a moment")
        || lower.contains("attention required")
}

fn http_status_failure(status: StatusCode, url: &str, endpoint: &str) -> Failure {
    let code = match status {
        StatusCode::UNAUTHORIZED => ErrorCode::NeedLogin,
        StatusCode::FORBIDDEN => ErrorCode::Blocked,
        StatusCode::NOT_FOUND | StatusCode::GONE => ErrorCode::Unavailable,
        StatusCode::TOO_MANY_REQUESTS => ErrorCode::RateLimited,
        s if s.is_server_error() => ErrorCode::Network,
        _ => ErrorCode::Unknown,
    };
    // Emit numeric HTTP status only so `503 Service Unavailable` never collides with `unavailable`.
    let raw = format!(
        "Radio Javan API returned HTTP {} ({endpoint})",
        status.as_u16()
    );
    errors::by_code(code, url, raw)
}

async fn read_body_prefix(resp: reqwest::Response, max_bytes: usize, timeout: Duration) -> Vec<u8> {
    let mut out = Vec::with_capacity(max_bytes.min(8 * 1024));
    let mut stream = resp.bytes_stream();
    let _ = tokio::time::timeout(timeout, async {
        while let Some(Ok(chunk)) = stream.next().await {
            let remaining = max_bytes.saturating_sub(out.len());
            if remaining == 0 {
                break;
            }
            let take = chunk.len().min(remaining);
            out.extend_from_slice(&chunk[..take]);
            if out.len() >= max_bytes {
                break;
            }
        }
    })
    .await;
    out
}

async fn read_body_capped(
    resp: reqwest::Response,
    max_bytes: usize,
    timeout: Duration,
    url: &str,
    endpoint: &str,
) -> Result<Vec<u8>, Failure> {
    if resp
        .content_length()
        .is_some_and(|len| len > max_bytes as u64)
    {
        return Err(errors::by_code(
            ErrorCode::Unknown,
            url,
            format!("Radio Javan API ({endpoint}) response exceeded {max_bytes} byte limit"),
        ));
    }
    let cap = resp
        .content_length()
        .and_then(|len| usize::try_from(len).ok())
        .map(|len| len.min(max_bytes))
        .unwrap_or(0);
    let mut out = Vec::with_capacity(cap);
    let mut stream = resp.bytes_stream();
    let read_fut = async {
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| {
                errors::by_code(
                    ErrorCode::Network,
                    url,
                    format!("Failed reading Radio Javan API ({endpoint}) response: {e}"),
                )
            })?;
            if out.len().saturating_add(chunk.len()) > max_bytes {
                return Err(errors::by_code(
                    ErrorCode::Unknown,
                    url,
                    format!(
                        "Radio Javan API ({endpoint}) response exceeded {max_bytes} byte limit"
                    ),
                ));
            }
            out.extend_from_slice(&chunk);
        }
        Ok(out)
    };
    tokio::time::timeout(timeout, read_fut).await.map_err(|_| {
        errors::by_code(
            ErrorCode::Network,
            url,
            format!("Radio Javan API ({endpoint}) response body timed out"),
        )
    })?
}

async fn fetch_json_inner(
    http: &reqwest::Client,
    endpoints: &Endpoints,
    endpoint: &str,
    param_key: &str,
    param_val: &str,
    original_url: &str,
) -> Result<Value, FetchError> {
    let api_url = format!(
        "{}/{}?{}={}",
        endpoints.api_base.trim_end_matches('/'),
        endpoint,
        param_key,
        percent_encode(param_val)
    );
    let resp = tokio::time::timeout(
        API_REQUEST_TIMEOUT,
        http.get(&api_url)
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .send(),
    )
    .await
    .map_err(|_| {
        FetchError::Failure(errors::by_code(
            ErrorCode::Network,
            original_url,
            format!("Radio Javan API ({endpoint}) request timed out"),
        ))
    })?
    .map_err(|e| {
        FetchError::Failure(errors::by_code(
            ErrorCode::Network,
            original_url,
            format!("Failed to reach Radio Javan API ({endpoint}): {e}"),
        ))
    })?;

    let status = resp.status();
    if has_cf_mitigated_header(&resp) {
        return Err(FetchError::Failure(errors::by_code(
            ErrorCode::NeedVerify,
            original_url,
            format!(
                "Radio Javan blocked the request with a Cloudflare challenge (HTTP {})",
                status.as_u16()
            ),
        )));
    }

    if !status.is_success() {
        if matches!(
            status,
            StatusCode::FORBIDDEN | StatusCode::SERVICE_UNAVAILABLE
        ) {
            let prefix = read_body_prefix(resp, MAX_ERROR_BODY_BYTES, ERROR_BODY_TIMEOUT).await;
            let body = String::from_utf8_lossy(&prefix);
            if looks_like_cloudflare_body(&body) {
                return Err(FetchError::Failure(errors::by_code(
                    ErrorCode::NeedVerify,
                    original_url,
                    format!(
                        "Radio Javan blocked the request with a Cloudflare challenge (HTTP {})",
                        status.as_u16()
                    ),
                )));
            }
        }
        return Err(FetchError::HttpStatus(status));
    }

    let bytes = read_body_capped(
        resp,
        MAX_API_BYTES,
        API_BODY_TIMEOUT,
        original_url,
        endpoint,
    )
    .await
    .map_err(FetchError::Failure)?;
    let body = String::from_utf8(bytes).map_err(|e| {
        FetchError::Failure(errors::by_code(
            ErrorCode::Unknown,
            original_url,
            format!("Radio Javan API ({endpoint}) returned invalid UTF-8: {e}"),
        ))
    })?;
    let trimmed = body.trim();
    if trimmed.starts_with('<') {
        let code = if looks_like_cloudflare_body(trimmed) {
            ErrorCode::NeedVerify
        } else {
            ErrorCode::Unknown
        };
        return Err(FetchError::Failure(errors::by_code(
            code,
            original_url,
            format!("Radio Javan API returned HTML instead of JSON ({endpoint})"),
        )));
    }
    serde_json::from_str(trimmed).map_err(|e| {
        FetchError::Failure(errors::by_code(
            ErrorCode::Unknown,
            original_url,
            format!("Failed to parse Radio Javan API JSON ({endpoint}): {e}"),
        ))
    })
}

async fn fetch_json(
    http: &reqwest::Client,
    endpoints: &Endpoints,
    endpoint: &str,
    param_key: &str,
    param_val: &str,
    original_url: &str,
) -> Result<Value, Failure> {
    fetch_json_inner(
        http,
        endpoints,
        endpoint,
        param_key,
        param_val,
        original_url,
    )
    .await
    .map_err(|e| e.into_failure(original_url, endpoint))
}

fn short_link_failure(code: ErrorCode, message: String, raw: String) -> Failure {
    let mut f = Failure::new(code, message, raw);
    f.site = Some("Radio Javan".to_string());
    f
}

fn audio_ext_tie_rank(ext: &str) -> u8 {
    match ext {
        "m4a" => 3,
        "aac" => 2,
        "mp3" => 1,
        _ => 0,
    }
}

async fn resolve_short_target(
    no_redirect_http: &reqwest::Client,
    endpoints: &Endpoints,
    target: RjTarget,
    original_url: &str,
) -> Result<RjTarget, Failure> {
    let (prefix, code, kind_label, path_prefix) = match &target {
        RjTarget::ShortAlbum(code) => ("ma", code.as_str(), "album", "album"),
        RjTarget::ShortArtist(code) => ("a", code.as_str(), "artist", "artist"),
        RjTarget::ShortPodcastShow(code) => ("ps", code.as_str(), "podcast show", "podcast/show"),
        _ => return Ok(target),
    };
    let short_url = format!(
        "{}/{prefix}/{}",
        endpoints.short_base.trim_end_matches('/'),
        percent_encode(code)
    );
    let resp = tokio::time::timeout(
        SHORT_REQUEST_TIMEOUT,
        no_redirect_http
            .get(&short_url)
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .send(),
    )
    .await
    .map_err(|_| {
        errors::by_code(
            ErrorCode::Network,
            original_url,
            format!("Radio Javan short link ({prefix}/{code}) timed out"),
        )
    })?
    .map_err(|e| {
        errors::by_code(
            ErrorCode::Network,
            original_url,
            format!("Failed to reach Radio Javan short link ({prefix}/{code}): {e}"),
        )
    })?;

    let status = resp.status();
    let cf_header = has_cf_mitigated_header(&resp);
    let location = resp
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    if cf_header {
        return Err(short_link_failure(
            ErrorCode::NeedVerify,
            format!(
                "Radio Javan blocked this {kind_label} short link with a verification check. Paste the full play.radiojavan.com/{path_prefix}/... URL instead."
            ),
            format!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) hit a Cloudflare challenge (HTTP {}). Paste the full play.radiojavan.com/{path_prefix}/... URL instead.",
                status.as_u16()
            ),
        ));
    }

    if status.is_redirection() {
        if let Some(loc) = location.as_deref() {
            let resolve_with = |base_url: &str| {
                Url::parse(base_url)
                    .and_then(|base| base.join(loc))
                    .ok()
                    .and_then(|u| parse_target(u.as_str()))
            };
            let next = resolve_with(&short_url).or_else(|| {
                (loc.starts_with('/') && !loc.starts_with("//"))
                    .then(|| resolve_with(&endpoints.play_base))
                    .flatten()
            });
            if let Some(next) = next {
                if !matches!(
                    next,
                    RjTarget::ShortAlbum(_)
                        | RjTarget::ShortArtist(_)
                        | RjTarget::ShortPodcastShow(_)
                ) {
                    return Ok(next);
                }
            }
        }
    }

    let location_is_cf = location.as_deref().is_some_and(|l| {
        let lower = l.to_ascii_lowercase();
        lower.contains("cdn-cgi") || lower.contains("challenge")
    });
    if location_is_cf {
        return Err(short_link_failure(
            ErrorCode::NeedVerify,
            format!(
                "Radio Javan blocked this {kind_label} short link with a verification check. Paste the full play.radiojavan.com/{path_prefix}/... URL instead."
            ),
            format!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) redirected to a Cloudflare challenge. Paste the full play.radiojavan.com/{path_prefix}/... URL instead."
            ),
        ));
    }

    if matches!(status, StatusCode::NOT_FOUND | StatusCode::GONE) {
        return Err(errors::by_code(
            ErrorCode::Unavailable,
            original_url,
            format!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) returned HTTP {}",
                status.as_u16()
            ),
        ));
    }

    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(errors::by_code(
            ErrorCode::RateLimited,
            original_url,
            format!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) returned HTTP 429"
            ),
        ));
    }

    let body_bytes = read_body_prefix(resp, MAX_ERROR_BODY_BYTES, ERROR_BODY_TIMEOUT).await;
    let body = String::from_utf8_lossy(&body_bytes);
    if looks_like_cloudflare_body(&body) {
        return Err(short_link_failure(
            ErrorCode::NeedVerify,
            format!(
                "Radio Javan blocked this {kind_label} short link with a verification check. Paste the full play.radiojavan.com/{path_prefix}/... URL instead."
            ),
            format!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) hit a Cloudflare challenge (HTTP {}). Paste the full play.radiojavan.com/{path_prefix}/... URL instead.",
                status.as_u16()
            ),
        ));
    }

    if status.is_server_error() {
        return Err(errors::by_code(
            ErrorCode::Network,
            original_url,
            format!(
                "Radio Javan short link service returned HTTP {}",
                status.as_u16()
            ),
        ));
    }

    if status == StatusCode::FORBIDDEN {
        return Err(errors::by_code(
            ErrorCode::Blocked,
            original_url,
            format!(
                "Radio Javan short link service returned HTTP {}",
                status.as_u16()
            ),
        ));
    }

    Err(short_link_failure(
        ErrorCode::Unsupported,
        format!(
            "Could not resolve Radio Javan {kind_label} short link. Please paste the full play.radiojavan.com/{path_prefix}/... URL instead."
        ),
        format!(
            "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) did not redirect to a supported URL (HTTP {}).",
            status.as_u16()
        ),
    ))
}

fn non_empty_str(val: Option<&Value>) -> Option<String> {
    val.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn id_to_string(val: Option<&Value>) -> Option<String> {
    match val? {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_string())
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn parse_u32_field(val: Option<&Value>) -> Option<u32> {
    match val? {
        Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        Value::String(s) => s.trim().parse::<u32>().ok(),
        _ => None,
    }
}

fn parse_duration(val: Option<&Value>) -> Option<f64> {
    let d = match val? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    (d.is_finite() && d > 0.0).then_some(d)
}

fn parse_year(created_at: Option<&str>) -> Option<u32> {
    let s = created_at?.trim();
    if s.len() >= 4 && s.bytes().take(4).all(|b| b.is_ascii_digit()) {
        s[..4]
            .parse::<u32>()
            .ok()
            .filter(|&y| (1900..=2100).contains(&y))
    } else {
        None
    }
}

fn parse_release_year(json: &Value) -> Option<u32> {
    if let Some(y) =
        parse_u32_field(json.get("release_year")).filter(|&y| (1900..=2100).contains(&y))
    {
        return Some(y);
    }
    parse_year(json.get("created_at").and_then(Value::as_str))
}

fn clean_display_title(artist: &str, title: &str) -> String {
    let a = artist.trim();
    let t = title.trim();
    if a.is_empty() {
        t.to_string()
    } else if t.is_empty() {
        a.to_string()
    } else {
        format!("{a} - {t}")
    }
}

fn extract_cover_url(json: &Value) -> Option<String> {
    non_empty_str(json.get("photo_large"))
        .or_else(|| non_empty_str(json.get("photo")))
        .or_else(|| non_empty_str(json.get("thumbnail")))
}

fn parse_bitrate_from_path(path_lower: &str) -> Option<u32> {
    for segment in path_lower.split('/').filter(|s| !s.is_empty()) {
        match segment {
            "mp3-320" | "aac-320" | "320k" | "320kbps" => return Some(320),
            "aac-256" | "mp3-256" | "256k" | "256kbps" => return Some(256),
            "mp3-192" | "aac-192" | "192k" | "192kbps" => return Some(192),
            "aac-128" | "mp3-128" | "128k" | "128kbps" => return Some(128),
            "mp3-96" | "aac-96" | "96k" | "96kbps" => return Some(96),
            _ => {}
        }
    }
    for token in path_lower
        .split(['/', '-', '_', '.'])
        .filter(|s| !s.is_empty())
    {
        match token {
            "320k" | "320kbps" => return Some(320),
            "256k" | "256kbps" => return Some(256),
            "192k" | "192kbps" => return Some(192),
            "128k" | "128kbps" => return Some(128),
            "96k" | "96kbps" => return Some(96),
            _ => {}
        }
    }
    None
}

fn extract_audio_ext_and_bitrate(url: &str, default_ext: &str) -> (String, String, Option<f64>) {
    let path = url_path_lower(url);
    let ext = if path.ends_with(".m4a") {
        "m4a"
    } else if path.ends_with(".mp3") {
        "mp3"
    } else if path.ends_with(".aac") {
        "aac"
    } else {
        default_ext
    };
    let bitrate = parse_bitrate_from_path(&path);
    let codec = if ext == "m4a" { "aac" } else { ext };
    let id = match bitrate {
        Some(b) => format!("{codec}-{b}"),
        None => ext.to_string(),
    };
    (id, ext.to_string(), bitrate.map(f64::from))
}

fn push_unique_stream(out: &mut Vec<RjStream>, mut stream: RjStream) {
    if !stream.url.starts_with("http://") && !stream.url.starts_with("https://") {
        return;
    }
    if out.iter().any(|s| s.url == stream.url) {
        return;
    }
    if out.iter().any(|s| s.format_id == stream.format_id) {
        let base = stream.format_id.clone();
        let mut n = 2usize;
        while out.iter().any(|s| s.format_id == stream.format_id) {
            stream.format_id = format!("{base}-{n}");
            n += 1;
        }
    }
    out.push(stream);
}

fn build_audio_streams(json: &Value) -> Vec<RjStream> {
    let mut streams = Vec::new();
    for (field, default_ext) in [("link", "mp3"), ("hq_link", "m4a"), ("lq_link", "m4a")] {
        if let Some(url) = non_empty_str(json.get(field)) {
            let (format_id, ext, bitrate_kbps) = extract_audio_ext_and_bitrate(&url, default_ext);
            push_unique_stream(
                &mut streams,
                RjStream {
                    format_id,
                    ext,
                    url,
                    width: 0,
                    height: 0,
                    bitrate_kbps,
                    is_audio: true,
                    is_hls: false,
                },
            );
        }
    }
    if streams.is_empty() {
        if let Some(hls_url) =
            non_empty_str(json.get("hq_hls")).or_else(|| non_empty_str(json.get("hls_link")))
        {
            push_unique_stream(
                &mut streams,
                RjStream {
                    format_id: "hls".to_string(),
                    ext: "m4a".to_string(),
                    url: hls_url,
                    width: 0,
                    height: 0,
                    bitrate_kbps: None,
                    is_audio: true,
                    is_hls: true,
                },
            );
        }
    }
    streams
}

fn video_ext_from_path(path_lower: &str) -> &'static str {
    if path_lower.ends_with(".m4v") {
        "m4v"
    } else if path_lower.ends_with(".mov") {
        "mov"
    } else if path_lower.ends_with(".webm") {
        "webm"
    } else {
        "mp4"
    }
}

fn classify_video_stream(
    url: &str,
    default_id: &str,
    default_width: u32,
    default_height: u32,
) -> (String, String, u32, u32) {
    let path = url_path_lower(url);
    let ext = video_ext_from_path(&path).to_string();
    if path.contains("/4k/") {
        ("4k".to_string(), ext, 3840, 2160)
    } else if path.contains("/hd/") {
        ("hd".to_string(), ext, 1920, 1080)
    } else if path.contains("/hq/") {
        ("hq".to_string(), ext, 1280, 720)
    } else if path.contains("/iphone_high/") {
        ("sd".to_string(), ext, 480, 268)
    } else if path.contains("/lq/") {
        ("lq".to_string(), ext, 0, 360)
    } else {
        (default_id.to_string(), ext, default_width, default_height)
    }
}

fn push_video_candidate(
    streams: &mut Vec<RjStream>,
    url: String,
    default_id: &str,
    default_width: u32,
    default_height: u32,
) {
    let is_hls = is_hls_url(&url);
    let (format_id, ext, width, height) = if is_hls {
        ("hls".to_string(), "mp4".to_string(), 0, 0)
    } else {
        classify_video_stream(&url, default_id, default_width, default_height)
    };
    push_unique_stream(
        streams,
        RjStream {
            format_id,
            ext,
            url,
            width,
            height,
            bitrate_kbps: None,
            is_audio: false,
            is_hls,
        },
    );
}

fn build_video_streams(json: &Value) -> Vec<RjStream> {
    let mut streams = Vec::new();
    for (field, id, width, height) in [
        ("hd_4k_link", "4k", 3840, 2160),
        ("hq_link", "hq", 0, 0),
        ("lq_link", "lq", 0, 0),
        ("link", "mp4", 0, 0),
    ] {
        if let Some(url) = non_empty_str(json.get(field)) {
            push_video_candidate(&mut streams, url, id, width, height);
        }
    }
    if streams.is_empty() {
        for field in ["hls", "high", "high_web", "low", "low_web"] {
            if let Some(url) = non_empty_str(json.get(field)) {
                push_video_candidate(&mut streams, url, "mp4", 0, 0);
                if !streams.is_empty() {
                    break;
                }
            }
        }
    }
    streams
}

fn empty_streams_failure(json: &Value, kind_word: &str, url: &str) -> Failure {
    if json.get("premium_only").and_then(Value::as_bool) == Some(true) {
        errors::by_code(
            ErrorCode::NeedLogin,
            url,
            format!("This Radio Javan {kind_word} requires a Radio Javan Premium account"),
        )
    } else {
        errors::by_code(
            ErrorCode::NoMedia,
            url,
            format!("No downloadable link found for this Radio Javan {kind_word}"),
        )
    }
}

fn parse_song_item(json: &Value, endpoints: &Endpoints, req_url: &str) -> Result<RjItem, Failure> {
    let id = id_to_string(json.get("id")).ok_or_else(|| {
        errors::by_code(
            ErrorCode::Unavailable,
            req_url,
            "Radio Javan song missing id",
        )
    })?;
    let streams = build_audio_streams(json);
    if streams.is_empty() {
        return Err(empty_streams_failure(json, "song", req_url));
    }

    let artist = non_empty_str(json.get("artist")).unwrap_or_default();
    let track_title = non_empty_str(json.get("song"))
        .or_else(|| non_empty_str(json.get("title")))
        .unwrap_or_else(|| format!("track_{id}"));
    let permlink = non_empty_str(json.get("permlink")).unwrap_or_else(|| id.clone());
    let album = match json.get("album") {
        Some(Value::Object(obj)) => non_empty_str(obj.get("album")),
        Some(Value::String(s)) => {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_string())
        }
        _ => None,
    };

    Ok(RjItem {
        display_title: clean_display_title(&artist, &track_title),
        track_title,
        uploader: if artist.is_empty() {
            "Radio Javan".to_string()
        } else {
            artist.clone()
        },
        artist,
        album,
        description: non_empty_str(json.get("lyric")),
        release_year: parse_release_year(json),
        duration: parse_duration(json.get("duration")),
        thumbnail: extract_cover_url(json),
        canonical_url: format!(
            "{}/song/{}",
            endpoints.play_base.trim_end_matches('/'),
            percent_encode(&permlink)
        ),
        id,
        kind: RjItemKind::Song,
        streams,
    })
}

fn parse_podcast_item(
    json: &Value,
    endpoints: &Endpoints,
    req_url: &str,
) -> Result<RjItem, Failure> {
    let id = id_to_string(json.get("id")).ok_or_else(|| {
        errors::by_code(
            ErrorCode::Unavailable,
            req_url,
            "Radio Javan podcast missing id",
        )
    })?;
    let streams = build_audio_streams(json);
    if streams.is_empty() {
        return Err(empty_streams_failure(json, "podcast", req_url));
    }

    let artist = non_empty_str(json.get("podcast_artist"))
        .or_else(|| non_empty_str(json.get("artist")))
        .unwrap_or_default();
    let track_title = non_empty_str(json.get("title")).unwrap_or_else(|| format!("podcast_{id}"));
    let permlink = non_empty_str(json.get("permlink")).unwrap_or_else(|| id.clone());

    Ok(RjItem {
        display_title: clean_display_title(&artist, &track_title),
        track_title,
        uploader: if artist.is_empty() {
            "Radio Javan".to_string()
        } else {
            artist.clone()
        },
        artist,
        album: Some("Radio Javan Podcasts".to_string()),
        description: non_empty_str(json.get("tracklist")),
        release_year: parse_year(json.get("created_at").and_then(Value::as_str)),
        duration: parse_duration(json.get("duration")),
        thumbnail: extract_cover_url(json),
        canonical_url: format!(
            "{}/podcast/{}",
            endpoints.play_base.trim_end_matches('/'),
            percent_encode(&permlink)
        ),
        id,
        kind: RjItemKind::Podcast,
        streams,
    })
}

fn parse_video_item(json: &Value, endpoints: &Endpoints, req_url: &str) -> Result<RjItem, Failure> {
    let id = id_to_string(json.get("id")).ok_or_else(|| {
        errors::by_code(
            ErrorCode::Unavailable,
            req_url,
            "Radio Javan video missing id",
        )
    })?;
    let streams = build_video_streams(json);
    if streams.is_empty() {
        return Err(empty_streams_failure(json, "video", req_url));
    }

    let artist = non_empty_str(json.get("artist")).unwrap_or_default();
    let track_title = non_empty_str(json.get("song"))
        .or_else(|| non_empty_str(json.get("title")))
        .unwrap_or_else(|| format!("video_{id}"));
    let permlink = non_empty_str(json.get("permlink")).unwrap_or_else(|| id.clone());

    Ok(RjItem {
        display_title: clean_display_title(&artist, &track_title),
        track_title,
        uploader: if artist.is_empty() {
            "Radio Javan".to_string()
        } else {
            artist.clone()
        },
        artist,
        album: None,
        description: None,
        release_year: None,
        duration: parse_duration(json.get("duration")),
        thumbnail: extract_cover_url(json),
        canonical_url: format!(
            "{}/video/{}",
            endpoints.play_base.trim_end_matches('/'),
            percent_encode(&permlink)
        ),
        id,
        kind: RjItemKind::Video,
        streams,
    })
}

fn parse_item_by_kind(
    json: &Value,
    kind: RjItemKind,
    endpoints: &Endpoints,
    req_url: &str,
) -> Result<RjItem, Failure> {
    match kind {
        RjItemKind::Song => parse_song_item(json, endpoints, req_url),
        RjItemKind::Podcast => parse_podcast_item(json, endpoints, req_url),
        RjItemKind::Video => parse_video_item(json, endpoints, req_url),
    }
}

fn item_to_entry(item: &RjItem, n: u32) -> Entry {
    Entry {
        id: format!("{}:{}", item.kind.id_prefix(), item.id),
        title: item.display_title.clone(),
        dur: item.duration,
        thumb: item.thumbnail.clone(),
        url: item.canonical_url.clone(),
        n,
        item: None,
    }
}

fn collection_empty_failure(
    saw_premium: bool,
    saw_non_premium_error: bool,
    req_url: &str,
    raw: String,
) -> Failure {
    let code = if saw_premium && !saw_non_premium_error {
        ErrorCode::NeedLogin
    } else if saw_non_premium_error || saw_premium {
        ErrorCode::NoMedia
    } else {
        ErrorCode::Unavailable
    };
    errors::by_code(code, req_url, raw)
}

fn parse_album_list(
    json: &Value,
    slug: &str,
    endpoints: &Endpoints,
    req_url: &str,
) -> Result<Probed, Failure> {
    id_to_string(json.get("id")).ok_or_else(|| {
        errors::by_code(
            ErrorCode::Unavailable,
            req_url,
            "Radio Javan album missing id",
        )
    })?;
    let tracks = json
        .get("album_tracks")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| {
            errors::by_code(
                ErrorCode::Unavailable,
                req_url,
                format!("Radio Javan album '{slug}' has no tracks"),
            )
        })?;
    let album_name = match json.get("album") {
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().to_string(),
        Some(Value::Object(obj)) => {
            non_empty_str(obj.get("album")).unwrap_or_else(|| slug.to_string())
        }
        _ => non_empty_str(json.get("song")).unwrap_or_else(|| slug.to_string()),
    };
    let album_artist = non_empty_str(json.get("album_artist"))
        .or_else(|| non_empty_str(json.get("artist")))
        .unwrap_or_else(|| "Radio Javan".to_string());

    let mut entries = Vec::with_capacity(tracks.len().min(MAX_LIST_ENTRIES));
    let mut saw_premium = false;
    let mut saw_other_err = false;
    for (idx, t) in tracks.iter().enumerate() {
        if entries.len() >= MAX_LIST_ENTRIES {
            break;
        }
        match parse_song_item(t, endpoints, req_url) {
            Ok(item) => {
                let n = (entries.len() + 1) as u32;
                entries.push(item_to_entry(&item, n));
            }
            Err(f) => {
                if f.code == ErrorCode::NeedLogin {
                    saw_premium = true;
                } else {
                    saw_other_err = true;
                }
                tracing::warn!("[radiojavan] skipping album track {}: {}", idx + 1, f.raw);
            }
        }
    }
    if entries.is_empty() {
        return Err(collection_empty_failure(
            saw_premium,
            saw_other_err,
            req_url,
            format!("No downloadable tracks found in album '{album_name}'"),
        ));
    }
    Ok(Probed::List {
        title: Some(clean_display_title(&album_artist, &album_name)),
        entries,
        id: Some(format!("album:{slug}")),
    })
}

fn parse_podcast_show_list(
    json: &Value,
    slug: &str,
    endpoints: &Endpoints,
    req_url: &str,
) -> Result<Probed, Failure> {
    let podcasts = json
        .get("podcasts")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| {
            errors::by_code(
                ErrorCode::Unavailable,
                req_url,
                format!("Radio Javan podcast show '{slug}' has no episodes"),
            )
        })?;
    let mut entries = Vec::with_capacity(podcasts.len().min(MAX_LIST_ENTRIES));
    let mut saw_premium = false;
    let mut saw_other_err = false;
    for (idx, p) in podcasts.iter().enumerate() {
        if entries.len() >= MAX_LIST_ENTRIES {
            break;
        }
        match parse_podcast_item(p, endpoints, req_url) {
            Ok(item) => {
                let n = (entries.len() + 1) as u32;
                entries.push(item_to_entry(&item, n));
            }
            Err(f) => {
                if f.code == ErrorCode::NeedLogin {
                    saw_premium = true;
                } else {
                    saw_other_err = true;
                }
                tracing::warn!("[radiojavan] skipping show episode {}: {}", idx + 1, f.raw);
            }
        }
    }
    if entries.is_empty() {
        return Err(collection_empty_failure(
            saw_premium,
            saw_other_err,
            req_url,
            format!("No downloadable episodes found in podcast show '{slug}'"),
        ));
    }
    let title = non_empty_str(json.get("title")).unwrap_or_else(|| slug.to_string());
    Ok(Probed::List {
        title: Some(title),
        entries,
        id: Some(format!("podcast_show:{slug}")),
    })
}

fn playlist_items_slice(json: &Value) -> Option<&[Value]> {
    match json {
        Value::Array(a) => Some(a.as_slice()),
        Value::Object(obj) => obj
            .get("items")
            .or_else(|| obj.get("tracks"))
            .or_else(|| obj.get("mp3s"))
            .or_else(|| obj.get("videos"))
            .and_then(Value::as_array)
            .map(Vec::as_slice),
        _ => None,
    }
}

fn is_empty_playlist_json(json: &Value) -> bool {
    match json {
        Value::Array(a) => a.is_empty(),
        Value::Object(_) => playlist_items_slice(json).is_none_or(<[Value]>::is_empty),
        _ => false,
    }
}

fn parse_playlist_list(
    json: &Value,
    playlist_id: &str,
    default_kind: RjItemKind,
    endpoints: &Endpoints,
    req_url: &str,
) -> Result<Probed, Failure> {
    let arr = match json {
        Value::Array(a) => a.as_slice(),
        Value::Object(_) => playlist_items_slice(json).unwrap_or(&[]),
        _ => {
            return Err(errors::by_code(
                ErrorCode::Unknown,
                req_url,
                "Unexpected Radio Javan playlist response format",
            ))
        }
    };
    if arr.is_empty() {
        return Err(errors::by_code(
            ErrorCode::Unavailable,
            req_url,
            format!("Radio Javan playlist '{playlist_id}' is empty"),
        ));
    }
    let mut entries = Vec::with_capacity(arr.len().min(MAX_LIST_ENTRIES));
    let mut saw_premium = false;
    let mut saw_other_err = false;
    for (idx, raw_entry) in arr.iter().enumerate() {
        if entries.len() >= MAX_LIST_ENTRIES {
            break;
        }
        let kind = match raw_entry.get("type").and_then(Value::as_str) {
            Some("video") => RjItemKind::Video,
            Some("podcast") => RjItemKind::Podcast,
            Some("mp3") => RjItemKind::Song,
            _ => default_kind,
        };
        match parse_item_by_kind(raw_entry, kind, endpoints, req_url) {
            Ok(item) => {
                let n = (entries.len() + 1) as u32;
                entries.push(item_to_entry(&item, n));
            }
            Err(f) => {
                if f.code == ErrorCode::NeedLogin {
                    saw_premium = true;
                } else {
                    saw_other_err = true;
                }
                tracing::warn!("[radiojavan] skipping playlist item {}: {}", idx + 1, f.raw);
            }
        }
    }
    if entries.is_empty() {
        return Err(collection_empty_failure(
            saw_premium,
            saw_other_err,
            req_url,
            format!("No downloadable items found in Radio Javan playlist '{playlist_id}'"),
        ));
    }
    let label = match default_kind {
        RjItemKind::Video => "Radio Javan Video Playlist",
        _ => "Radio Javan Playlist",
    };
    let title = json
        .as_object()
        .and_then(|o| non_empty_str(o.get("title")))
        .unwrap_or_else(|| format!("{label} {playlist_id}"));
    Ok(Probed::List {
        title: Some(title),
        entries,
        id: Some(format!("playlist:{playlist_id}")),
    })
}

fn parse_artist_list(
    json: &Value,
    query: &str,
    tab: ArtistTab,
    endpoints: &Endpoints,
    req_url: &str,
) -> Result<Probed, Failure> {
    let artist_name = non_empty_str(json.get("artist")).unwrap_or_else(|| query.to_string());
    let play_base = endpoints.play_base.trim_end_matches('/');

    if tab == ArtistTab::Albums {
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        if let Some(albums) = json.get("albums").and_then(Value::as_array) {
            for a in albums {
                if entries.len() >= MAX_LIST_ENTRIES {
                    break;
                }
                let alb_obj = a.get("album").and_then(Value::as_object);
                let permlink = alb_obj
                    .and_then(|o| non_empty_str(o.get("permlink")))
                    .or_else(|| non_empty_str(a.get("permlink")));
                let Some(permlink) = permlink else {
                    continue;
                };
                if !seen.insert(permlink.clone()) {
                    continue;
                }
                let alb_title = alb_obj
                    .and_then(|o| non_empty_str(o.get("album")))
                    .or_else(|| non_empty_str(a.get("song")))
                    .or_else(|| non_empty_str(a.get("title")))
                    .unwrap_or_else(|| permlink.clone());
                let alb_artist = alb_obj
                    .and_then(|o| non_empty_str(o.get("artist")))
                    .or_else(|| non_empty_str(a.get("artist")))
                    .unwrap_or_else(|| artist_name.clone());
                let n = (entries.len() + 1) as u32;
                entries.push(Entry {
                    id: format!("album:{permlink}"),
                    title: clean_display_title(&alb_artist, &alb_title),
                    dur: None,
                    thumb: extract_cover_url(a),
                    url: format!("{play_base}/album/{}", percent_encode(&permlink)),
                    n,
                    item: None,
                });
            }
        }
        if entries.is_empty() {
            return Err(errors::by_code(
                ErrorCode::Unavailable,
                req_url,
                format!("No albums found for Radio Javan artist '{artist_name}'"),
            ));
        }
        return Ok(Probed::List {
            title: Some(format!("{artist_name} - Albums")),
            entries,
            id: Some(format!("artist:{artist_name}")),
        });
    }

    let mut seen: HashSet<(u8, String)> = HashSet::new();
    let mut entries = Vec::new();
    let mut saw_any_raw = false;
    let mut saw_premium = false;
    let mut saw_other_err = false;
    let mut push_array = |field: &str, kind: RjItemKind| {
        if let Some(arr) = json.get(field).and_then(Value::as_array) {
            for raw_entry in arr {
                if entries.len() >= MAX_LIST_ENTRIES {
                    break;
                }
                saw_any_raw = true;
                match parse_item_by_kind(raw_entry, kind, endpoints, req_url) {
                    Ok(item) => {
                        if seen.insert((kind.key_tag(), item.id.clone())) {
                            let n = (entries.len() + 1) as u32;
                            entries.push(item_to_entry(&item, n));
                        }
                    }
                    Err(f) => {
                        if f.code == ErrorCode::NeedLogin {
                            saw_premium = true;
                        } else {
                            saw_other_err = true;
                        }
                    }
                }
            }
        }
    };

    // Live `api2/artist` responses include album tracks inside `mp3s`; `albums` only holds
    // one lead-track stub per album, so do not emit it in `ArtistTab::All`.
    let suffix = match tab {
        ArtistTab::All => {
            push_array("mp3s", RjItemKind::Song);
            push_array("podcasts", RjItemKind::Podcast);
            push_array("videos", RjItemKind::Video);
            ""
        }
        ArtistTab::Songs => {
            push_array("mp3s", RjItemKind::Song);
            " - Songs"
        }
        ArtistTab::Podcasts => {
            push_array("podcasts", RjItemKind::Podcast);
            " - Podcasts"
        }
        ArtistTab::Videos => {
            push_array("videos", RjItemKind::Video);
            " - Videos"
        }
        ArtistTab::Albums => unreachable!(),
    };

    if entries.is_empty() {
        return Err(collection_empty_failure(
            saw_premium,
            saw_other_err || (saw_any_raw && !saw_premium),
            req_url,
            format!("No downloadable media found for Radio Javan artist '{artist_name}'"),
        ));
    }

    Ok(Probed::List {
        title: Some(format!("{artist_name}{suffix}")),
        entries,
        id: Some(format!("artist:{artist_name}")),
    })
}

fn item_to_info_json(item: &RjItem, endpoints: &Endpoints, original_url: &str) -> Value {
    let headers = json!({
        "User-Agent": USER_AGENT,
        "Referer": format!("{}/", endpoints.play_base.trim_end_matches('/')),
    });
    let mut formats = Vec::with_capacity(item.streams.len());
    for s in &item.streams {
        let mut f = Map::new();
        f.insert("format_id".into(), json!(s.format_id));
        f.insert("url".into(), json!(s.url));
        f.insert("ext".into(), json!(s.ext));
        f.insert(
            "protocol".into(),
            json!(if s.is_hls { "m3u8_native" } else { "https" }),
        );
        f.insert("http_headers".into(), headers.clone());
        if s.is_audio {
            f.insert("vcodec".into(), json!("none"));
            let acodec = if s.ext == "mp3" { "mp3" } else { "aac" };
            f.insert("acodec".into(), json!(acodec));
            if let Some(b) = s.bitrate_kbps.filter(|b| *b > 0.0) {
                f.insert("abr".into(), json!(b));
                f.insert("tbr".into(), json!(b));
            }
        } else {
            if s.width > 0 {
                f.insert("width".into(), json!(s.width));
            }
            if s.height > 0 {
                f.insert("height".into(), json!(s.height));
            }
        }
        formats.push(Value::Object(f));
    }

    let is_audio_item = matches!(item.kind, RjItemKind::Song | RjItemKind::Podcast);
    let primary_stream = if is_audio_item {
        let key = |s: &RjStream| {
            let br = s
                .bitrate_kbps
                .filter(|b| b.is_finite() && *b > 0.0)
                .unwrap_or(0.0);
            (br, audio_ext_tie_rank(&s.ext))
        };
        item.streams.iter().reduce(|best, s| {
            let (sb, sr) = key(s);
            let (bb, br) = key(best);
            match sb.total_cmp(&bb) {
                std::cmp::Ordering::Greater => s,
                std::cmp::Ordering::Equal if sr > br => s,
                _ => best,
            }
        })
    } else {
        item.streams
            .iter()
            .reduce(|best, s| if s.height > best.height { s } else { best })
    };
    let top_ext = primary_stream
        .map(|s| s.ext.as_str())
        .unwrap_or(if is_audio_item { "mp3" } else { "mp4" });

    let mut info = Map::new();
    info.insert("_type".into(), json!("video"));
    info.insert("id".into(), json!(item.id));
    info.insert("title".into(), json!(item.display_title));
    info.insert("webpage_url".into(), json!(item.canonical_url));
    info.insert("original_url".into(), json!(original_url));
    info.insert("webpage_url_domain".into(), json!("radiojavan.com"));
    info.insert("extractor".into(), json!("RadioJavan"));
    info.insert("extractor_key".into(), json!("RadioJavan"));
    info.insert("ext".into(), json!(top_ext));
    info.insert("epoch".into(), json!(crate::util::now_ms() / 1000));
    info.insert("http_headers".into(), headers);
    info.insert("uploader".into(), json!(item.uploader));
    if !item.artist.is_empty() {
        info.insert("artist".into(), json!(item.artist));
    }
    if is_audio_item && !item.track_title.is_empty() {
        info.insert("track".into(), json!(item.track_title));
    }
    if let Some(album) = &item.album {
        info.insert("album".into(), json!(album));
    }
    if let Some(desc) = &item.description {
        info.insert("description".into(), json!(desc));
    }
    if let Some(year) = item.release_year {
        info.insert("release_year".into(), json!(year));
    }
    if let Some(dur) = item.duration {
        info.insert("duration".into(), json!(dur));
    }
    if let Some(thumb) = &item.thumbnail {
        info.insert("thumbnail".into(), json!(thumb));
    }
    if !is_audio_item {
        if let Some(best) = primary_stream {
            if best.width > 0 {
                info.insert("width".into(), json!(best.width));
            }
            if best.height > 0 {
                info.insert("height".into(), json!(best.height));
            }
        }
    }
    info.insert("formats".into(), Value::Array(formats));
    Value::Object(info)
}

fn item_to_probed(item: RjItem, endpoints: &Endpoints, original_url: &str) -> Probed {
    let raw = item_to_info_json(&item, endpoints, original_url);
    Probed::Video {
        info: info_from_json(&raw),
        raw,
        playlist: None,
        extra: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        extract::Query,
        http::{header, HeaderValue},
        response::IntoResponse,
        routing::get,
        Router,
    };
    use std::collections::HashMap;
    use tokio::net::TcpListener;

    async fn spawn_mock(app: Router) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        format!("http://{addr}")
    }

    fn test_clients() -> (reqwest::Client, reqwest::Client) {
        let follow = reqwest::Client::builder().build().unwrap();
        let no_redir = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        (follow, no_redir)
    }

    #[test]
    fn url_parsing_all_forms_and_edge_cases() {
        assert_eq!(
            parse_target("https://play.radiojavan.com/song/ahllam-jorm"),
            Some(RjTarget::Song("ahllam-jorm".into()))
        );
        assert_eq!(
            parse_target("https://www.radiojavan.com/mp3/foo-bar"),
            Some(RjTarget::Song("foo-bar".into()))
        );
        assert_eq!(
            parse_target("https://www.radiojavan.com/mp3s/mp3/foo-bar"),
            Some(RjTarget::Song("foo-bar".into()))
        );
        assert_eq!(
            parse_target("https://www.radiojavan.com/mp3s/album/my-album"),
            Some(RjTarget::Album("my-album".into()))
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/album/my-album"),
            Some(RjTarget::Album("my-album".into()))
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/podcast/yalda-mix-2026-deejay-al"),
            Some(RjTarget::Podcast("yalda-mix-2026-deejay-al".into()))
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/podcast/show/radio-show"),
            Some(RjTarget::PodcastShow("radio-show".into()))
        );
        assert_eq!(
            parse_target("https://www.radiojavan.com/podcasts/podcast/ep-1"),
            Some(RjTarget::Podcast("ep-1".into()))
        );
        assert_eq!(
            parse_target("https://www.radiojavan.com/podcasts/podcast/show/my-show"),
            Some(RjTarget::PodcastShow("my-show".into()))
        );
        assert_eq!(
            parse_target("https://www.radiojavan.com/podcasts/show/my-show"),
            Some(RjTarget::PodcastShow("my-show".into()))
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/video/sasy-zakaria"),
            Some(RjTarget::Video("sasy-zakaria".into()))
        );
        assert_eq!(
            parse_target("https://www.radiojavan.com/videos/video/sasy-zakaria"),
            Some(RjTarget::Video("sasy-zakaria".into()))
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/playlist/mp3/301b2173e6e9"),
            Some(RjTarget::Mp3Playlist("301b2173e6e9".into()))
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/playlists/playlist/video/v123"),
            Some(RjTarget::VideoPlaylist("v123".into()))
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/playlist/abc123"),
            Some(RjTarget::AutoPlaylist("abc123".into()))
        );
        // Artist '+' -> space only on artist segments; literal '+' preserved on songs.
        assert_eq!(
            parse_target("https://play.radiojavan.com/artist/sami+beigi"),
            Some(RjTarget::Artist {
                name: "sami beigi".into(),
                tab: ArtistTab::All
            })
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/artist/sami%20beigi/albums"),
            Some(RjTarget::Artist {
                name: "sami beigi".into(),
                tab: ArtistTab::Albums
            })
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/artists/a%2Bb/songs"),
            Some(RjTarget::Artist {
                name: "a+b".into(),
                tab: ArtistTab::Songs
            })
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/artist/x/videos"),
            Some(RjTarget::Artist {
                name: "x".into(),
                tab: ArtistTab::Videos
            })
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/artist/x/podcasts"),
            Some(RjTarget::Artist {
                name: "x".into(),
                tab: ArtistTab::Podcasts
            })
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/song/a+b"),
            Some(RjTarget::Song("a+b".into()))
        );
        assert_eq!(
            parse_target("https://play.radiojavan.com/artist/%D8%B3%D8%A7%D9%85%DB%8C+%D8%A8%DB%8C%DA%AF%DB%8C"),
            Some(RjTarget::Artist {
                name: "سامی بیگی".into(),
                tab: ArtistTab::All
            })
        );
        // Short links on rj.app and play.radiojavan.com
        assert_eq!(
            parse_target("https://rj.app/m/abc"),
            Some(RjTarget::Song("abc".into()))
        );
        assert_eq!(
            parse_target("https://rj.app/p/abc"),
            Some(RjTarget::Podcast("abc".into()))
        );
        assert_eq!(
            parse_target("https://rj.app/v/abc"),
            Some(RjTarget::Video("abc".into()))
        );
        assert_eq!(
            parse_target("https://rj.app/pm/abc"),
            Some(RjTarget::Mp3Playlist("abc".into()))
        );
        assert_eq!(
            parse_target("https://rj.app/pv/abc"),
            Some(RjTarget::VideoPlaylist("abc".into()))
        );
        assert_eq!(
            parse_target("https://rj.app/ma/abc"),
            Some(RjTarget::ShortAlbum("abc".into()))
        );
        assert_eq!(
            parse_target("https://rj.app/a/abc"),
            Some(RjTarget::ShortArtist("abc".into()))
        );
        assert_eq!(
            parse_target("https://rj.app/ps/abc"),
            Some(RjTarget::ShortPodcastShow("abc".into()))
        );
        // Rejected / unsupported / spoofed / blank-decoded
        for bad in [
            "ftp://play.radiojavan.com/song/abc",
            "https://notrj.app/m/abc",
            "https://fakeradiojavan.com/song/abc",
            "https://example.com/rj.app/m/abc",
            "https://play.radiojavan.com/playlist/podcast/abc",
            "https://play.radiojavan.com/playlist/podcasts/abc",
            "https://play.radiojavan.com/playlist/mp3",
            "https://play.radiojavan.com/song/%20%20",
            "https://play.radiojavan.com/artist/+",
            "https://play.radiojavan.com/song/bad%FF",
            "https://play.radiojavan.com/song/%ZZ",
            "https://play.radiojavan.com/song/abc%2",
            "https://play.radiojavan.com/song/foo%00bar",
            "https://play.radiojavan.com/artist/foo/%ZZ",
            "https://play.radiojavan.com../song/abc",
            "https://rj.app/unknown/abc",
            "https://rj.app/m",
        ] {
            assert_eq!(parse_target(bad), None, "{bad}");
            assert!(!handles(bad), "{bad}");
        }
        assert!(handles("https://play.radiojavan.com/song/ahllam-jorm"));
        assert!(handles("https://play.radiojavan.com./song/ahllam-jorm"));
        assert!(handles("https://rj.app./m/zE1gnaal"));
        assert_eq!(
            crate::detect::known_site("https://play.radiojavan.com./song/ahllam-jorm"),
            Some("Radio Javan")
        );
        assert_eq!(
            crate::detect::known_site("https://rj.app./m/zE1gnaal"),
            Some("Radio Javan")
        );
        assert_eq!(
            crate::detect::detect("https://play.radiojavan.com./song/ahllam-jorm")
                .and_then(|d| d.plat),
            Some("radiojavan")
        );
        assert_eq!(
            crate::errors::site_name("https://play.radiojavan.com./song/ahllam-jorm"),
            Some("Radio Javan")
        );
        assert_eq!(
            crate::errors::site_name("https://rj.app./m/zE1gnaal"),
            Some("Radio Javan")
        );
        assert_eq!(
            crate::detect::known_site("https://play.radiojavan.com../song/ahllam-jorm"),
            None
        );
        assert_eq!(
            crate::errors::site_name("https://play.radiojavan.com../song/ahllam-jorm"),
            None
        );
        assert_eq!(percent_encode("sami beigi"), "sami%20beigi");
        assert_eq!(
            percent_decode("sami%20beigi").as_deref(),
            Some("sami beigi")
        );
        assert_eq!(percent_decode("%ZZ"), None);
        assert_eq!(percent_decode("abc%2"), None);
    }

    #[test]
    fn audio_and_video_info_json_shapes() {
        let ep = Endpoints::production();
        let song_json = json!({
            "id": 101,
            "permlink": "ahllam-jorm",
            "artist": "Ahllam",
            "song": "Jorm",
            "album": {"album": "Single"},
            "lyric": "Sample lyric",
            "release_year": 2026,
            "duration": 210.5,
            "photo_large": "https://cdn.example/cover.jpg",
            "link": "https://cdn.example/mp3/mp3-320/ahllam-jorm.mp3",
            "hq_link": "https://cdn.example/mp3/aac-256/ahllam-jorm.m4a",
            "lq_link": "https://cdn.example/mp3/aac-128/ahllam-jorm.m4a"
        });
        let song = parse_song_item(
            &song_json,
            &ep,
            "https://play.radiojavan.com/song/ahllam-jorm",
        )
        .unwrap();
        let raw = item_to_info_json(&song, &ep, "https://play.radiojavan.com/song/ahllam-jorm");
        assert_eq!(raw["ext"], "mp3");
        assert_eq!(raw["album"], "Single");
        assert_eq!(raw["artist"], "Ahllam");
        assert_eq!(raw["description"], "Sample lyric");
        assert_eq!(raw["release_year"], 2026);
        assert_eq!(raw["http_headers"]["User-Agent"], USER_AGENT);
        assert_eq!(
            raw["http_headers"]["Referer"],
            "https://play.radiojavan.com/"
        );
        let formats = raw["formats"].as_array().unwrap();
        assert_eq!(formats.len(), 3);
        assert_eq!(formats[0]["vcodec"], "none");
        assert_eq!(formats[0]["acodec"], "mp3");
        assert_eq!(formats[0]["abr"], 320.0);
        assert_eq!(formats[0]["tbr"], 320.0);
        assert_eq!(formats[1]["acodec"], "aac");
        assert_eq!(formats[1]["abr"], 256.0);
        assert_eq!(formats[1]["tbr"], 256.0);
        assert!(info_from_json(&raw).audio_only);

        // Equal-bitrate audio tie (live Radio Javan songs/playlists return mp3-256 + aac-256):
        // top-level ext prefers m4a to match yt-dlp's `-S abr,tbr,aext:m4a:aac:mp3`.
        let tied_song_json = json!({
            "id": 161228,
            "permlink": "Ahllam-Jorm",
            "artist": "Ahllam",
            "song": "Jorm",
            "link": "https://cdn.example/mp3/mp3-256/jorm.mp3",
            "hq_link": "https://cdn.example/mp3/aac-256/jorm.m4a",
            "lq_link": "https://cdn.example/mp3/aac-128/jorm.m4a"
        });
        let tied_song = parse_song_item(
            &tied_song_json,
            &ep,
            "https://play.radiojavan.com/song/ahllam-jorm",
        )
        .unwrap();
        let tied_raw = item_to_info_json(
            &tied_song,
            &ep,
            "https://play.radiojavan.com/song/ahllam-jorm",
        );
        assert_eq!(tied_raw["ext"], "m4a");
        assert_eq!(info_from_json(&tied_raw).ext.as_deref(), Some("m4a"));

        // Podcast where aac-256 outranks mp3-128: top-level ext is m4a.
        let pod_json = json!({
            "id": 101,
            "permlink": "yalda-mix",
            "podcast_artist": "Deejay Al",
            "title": "Yalda Mix",
            "tracklist": "01. Intro",
            "created_at": "2026-12-20 12:00:00",
            "link": "https://cdn.example/podcast/mp3-128/320k-remix.mp3",
            "hq_link": "https://cdn.example/podcast/aac-256/yalda.m4a"
        });
        let pod = parse_podcast_item(
            &pod_json,
            &ep,
            "https://play.radiojavan.com/podcast/yalda-mix",
        )
        .unwrap();
        let pod_raw = item_to_info_json(&pod, &ep, "https://play.radiojavan.com/podcast/yalda-mix");
        assert_eq!(pod_raw["ext"], "m4a");
        assert_eq!(pod_raw["formats"][0]["abr"], 128.0);
        assert_eq!(pod_raw["formats"][0]["tbr"], 128.0);
        assert_eq!(pod_raw["release_year"], 2026);
        assert_eq!(pod_raw["description"], "01. Intro");

        // HLS-only audio fallback.
        let hls_audio = json!({"id": 7, "title": "Live Set", "hq_hls": "https://cdn.example/a/index.m3u8?foo=1"});
        let hls_item =
            parse_podcast_item(&hls_audio, &ep, "https://play.radiojavan.com/podcast/7").unwrap();
        let hls_raw = item_to_info_json(&hls_item, &ep, "https://play.radiojavan.com/podcast/7");
        assert_eq!(hls_raw["ext"], "m4a");
        assert_eq!(hls_raw["formats"][0]["protocol"], "m3u8_native");
        assert_eq!(hls_raw["formats"][0]["vcodec"], "none");

        // Video classification: 4k, hd, hq, sd (.m4v), lq (height 360, width omitted), omit unknown vcodec.
        let vid_json = json!({
            "id": 202,
            "permlink": "sasy-zakaria",
            "artist": "Sasy",
            "song": "Zakaria",
            "hd_4k_link": "https://cdn.example/video/4k/a.mp4?sig=1",
            "hq_link": "https://cdn.example/video/hd/a.mp4",
            "lq_link": "https://cdn.example/video/lq/a.mp4",
            "link": "https://cdn.example/video/iphone_high/a.m4v"
        });
        let vid = parse_video_item(
            &vid_json,
            &ep,
            "https://play.radiojavan.com/video/sasy-zakaria",
        )
        .unwrap();
        let vid_raw =
            item_to_info_json(&vid, &ep, "https://play.radiojavan.com/video/sasy-zakaria");
        let vf = vid_raw["formats"].as_array().unwrap();
        assert_eq!(vid_raw["ext"], "mp4");
        assert_eq!(
            (vf[0]["width"].as_u64(), vf[0]["height"].as_u64()),
            (Some(3840), Some(2160))
        );
        assert_eq!(
            (vf[1]["width"].as_u64(), vf[1]["height"].as_u64()),
            (Some(1920), Some(1080))
        );
        assert!(vf[2].get("width").is_none() && vf[2]["height"] == 360);
        assert_eq!(vf[3]["ext"], "m4v");
        assert_eq!(
            (vf[3]["width"].as_u64(), vf[3]["height"].as_u64()),
            (Some(480), Some(268))
        );
        assert!(vf.iter().all(|f| f.get("vcodec").is_none()));
        assert!(!info_from_json(&vid_raw).audio_only);

        // Premium and empty-stream error mapping.
        let prem = parse_song_item(
            &json!({"id": 1, "premium_only": true}),
            &ep,
            "https://play.radiojavan.com/song/1",
        )
        .unwrap_err();
        assert_eq!(prem.code, ErrorCode::NeedLogin);
        let no_media =
            parse_song_item(&json!({"id": 1}), &ep, "https://play.radiojavan.com/song/1")
                .unwrap_err();
        assert_eq!(no_media.code, ErrorCode::NoMedia);
        let missing_id =
            parse_song_item(&json!({}), &ep, "https://play.radiojavan.com/song/1").unwrap_err();
        assert_eq!(missing_id.code, ErrorCode::Unavailable);
    }

    #[test]
    fn artist_dedup_namespacing_and_max_entries_cap() {
        let ep = Endpoints::production();
        let artist_json = json!({
            "artist": "Sami Beigi",
            "mp3s": [
                {"id": 42, "permlink": "song-a", "artist": "Sami Beigi", "song": "Song A", "link": "https://cdn/1.mp3"},
                {"id": 42, "permlink": "song-a-dup", "artist": "Sami Beigi", "song": "Dup", "link": "https://cdn/1b.mp3"}
            ],
            "podcasts": [
                {"id": 42, "permlink": "pod-a", "podcast_artist": "Sami Beigi", "title": "Pod A", "link": "https://cdn/2.mp3"}
            ],
            "videos": [
                {"id": 42, "permlink": "vid-a", "artist": "Sami Beigi", "song": "Vid A", "hq_link": "https://cdn/3.mp4"}
            ],
            "albums": [
                {"id": 99, "permlink": "lead-stub", "album": {"permlink": "real-album", "album": "Real Album", "artist": "Sami Beigi"}, "link": "https://cdn/99.mp3"}
            ]
        });
        let Probed::List { entries, .. } = parse_artist_list(
            &artist_json,
            "Sami Beigi",
            ArtistTab::All,
            &ep,
            "https://play.radiojavan.com/artist/sami+beigi",
        )
        .unwrap() else {
            panic!("expected list");
        };
        let ids: Vec<&str> = entries.iter().map(|e| e.id.as_str()).collect();
        // Numeric ID 42 across song/podcast/video stays distinct; album lead-track stub is omitted.
        assert_eq!(ids, ["song:42", "podcast:42", "video:42"]);
        assert!(entries.iter().all(|e| e.item.is_none()));

        let Probed::List {
            entries: albums, ..
        } = parse_artist_list(
            &artist_json,
            "Sami Beigi",
            ArtistTab::Albums,
            &ep,
            "https://play.radiojavan.com/artist/sami+beigi/albums",
        )
        .unwrap()
        else {
            panic!("expected album list");
        };
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].id, "album:real-album");
        assert_eq!(
            albums[0].url,
            "https://play.radiojavan.com/album/real-album"
        );

        // Enforce MAX_ENTRIES (500) cap.
        let many: Vec<Value> = (0..520)
            .map(|i| json!({"id": i, "song": format!("T{i}"), "link": format!("https://cdn/{i}.mp3")}))
            .collect();
        let Probed::List {
            entries: capped, ..
        } = parse_playlist_list(
            &json!({"title": "Huge", "items": many}),
            "big",
            RjItemKind::Song,
            &ep,
            "https://play.radiojavan.com/playlist/mp3/big",
        )
        .unwrap()
        else {
            panic!("expected capped list");
        };
        assert_eq!(capped.len(), MAX_LIST_ENTRIES);
        assert_eq!(capped.first().unwrap().n, 1);
        assert_eq!(capped.last().unwrap().n, MAX_ENTRIES);
    }

    #[tokio::test]
    async fn mock_short_links_and_error_classification() {
        let app = Router::new()
            .route(
                "/ma/ok-abs",
                get(|| async {
                    (
                        StatusCode::FOUND,
                        [(
                            header::LOCATION,
                            HeaderValue::from_static("https://play.radiojavan.com/album/my-album"),
                        )],
                    )
                }),
            )
            .route(
                "/ma/ok-rel",
                get(|| async {
                    (
                        StatusCode::FOUND,
                        [(
                            header::LOCATION,
                            HeaderValue::from_static("//play.radiojavan.com/album/rel-album"),
                        )],
                    )
                }),
            )
            .route(
                "/ma/ok-path-rel",
                get(|| async {
                    (
                        StatusCode::FOUND,
                        [(
                            header::LOCATION,
                            HeaderValue::from_static("/album/path-rel-album"),
                        )],
                    )
                }),
            )
            .route(
                "/ma/cf-loc",
                get(|| async {
                    (
                        StatusCode::FOUND,
                        [(
                            header::LOCATION,
                            HeaderValue::from_static("/cdn-cgi/l/challenge"),
                        )],
                    )
                }),
            )
            .route(
                "/a/nested",
                get(|| async {
                    (
                        StatusCode::FOUND,
                        [(
                            header::LOCATION,
                            HeaderValue::from_static("https://rj.app/ma/other"),
                        )],
                    )
                }),
            )
            .route("/ps/missing", get(|| async { StatusCode::NOT_FOUND }))
            .route(
                "/ma/plain-503",
                get(|| async { (StatusCode::SERVICE_UNAVAILABLE, "backend down") }),
            )
            .route(
                "/ma/cf-big",
                get(|| async {
                    let big = format!("{}just a moment cloudflare", "x".repeat(70 * 1024));
                    (StatusCode::FORBIDDEN, big)
                }),
            )
            .route(
                "/ma/cf-small",
                get(|| async {
                    let body = "<html><title>Just a moment...</title>cloudflare cf-chl</html>";
                    (StatusCode::FORBIDDEN, body)
                }),
            )
            .route(
                "/ma/cf-header",
                get(|| async {
                    (
                        StatusCode::FORBIDDEN,
                        [(
                            header::HeaderName::from_static("cf-mitigated"),
                            HeaderValue::from_static("challenge"),
                        )],
                        "blocked",
                    )
                }),
            );
        let base = spawn_mock(app).await;
        let ep = Endpoints {
            api_base: base.clone(),
            short_base: base,
            play_base: PLAY_BASE.to_string(),
        };
        let (_, no_redir) = test_clients();

        assert_eq!(
            resolve_short_target(
                &no_redir,
                &ep,
                RjTarget::ShortAlbum("ok-abs".into()),
                "https://rj.app/ma/ok-abs"
            )
            .await
            .unwrap(),
            RjTarget::Album("my-album".into())
        );
        assert_eq!(
            resolve_short_target(
                &no_redir,
                &ep,
                RjTarget::ShortAlbum("ok-rel".into()),
                "https://rj.app/ma/ok-rel"
            )
            .await
            .unwrap(),
            RjTarget::Album("rel-album".into())
        );
        assert_eq!(
            resolve_short_target(
                &no_redir,
                &ep,
                RjTarget::ShortAlbum("ok-path-rel".into()),
                "https://rj.app/ma/ok-path-rel"
            )
            .await
            .unwrap(),
            RjTarget::Album("path-rel-album".into())
        );
        let e_cf_loc = resolve_short_target(
            &no_redir,
            &ep,
            RjTarget::ShortAlbum("cf-loc".into()),
            "https://rj.app/ma/cf-loc",
        )
        .await
        .unwrap_err();
        assert_eq!(e_cf_loc.code, ErrorCode::NeedVerify);
        assert_eq!(e_cf_loc.site.as_deref(), Some("Radio Javan"));
        assert!(e_cf_loc.message.contains("play.radiojavan.com/album/..."));
        let e_nested = resolve_short_target(
            &no_redir,
            &ep,
            RjTarget::ShortArtist("nested".into()),
            "https://rj.app/a/nested",
        )
        .await
        .unwrap_err();
        assert_eq!(e_nested.code, ErrorCode::Unsupported);
        assert_eq!(e_nested.site.as_deref(), Some("Radio Javan"));
        assert!(e_nested.message.contains("play.radiojavan.com/artist/..."));
        assert_eq!(
            resolve_short_target(
                &no_redir,
                &ep,
                RjTarget::ShortPodcastShow("missing".into()),
                "https://rj.app/ps/missing"
            )
            .await
            .unwrap_err()
            .code,
            ErrorCode::Unavailable
        );
        let e503 = resolve_short_target(
            &no_redir,
            &ep,
            RjTarget::ShortAlbum("plain-503".into()),
            "https://rj.app/ma/plain-503",
        )
        .await
        .unwrap_err();
        assert_eq!(e503.code, ErrorCode::Network);
        assert!(e503.raw.contains("503"));
        assert!(!e503.raw.to_ascii_lowercase().contains("unavailable"));

        // CF detection via header and small HTML body; >64 KiB prefix stops before trailing marker.
        let e_cf_hdr = resolve_short_target(
            &no_redir,
            &ep,
            RjTarget::ShortAlbum("cf-header".into()),
            "https://rj.app/ma/cf-header",
        )
        .await
        .unwrap_err();
        assert_eq!(e_cf_hdr.code, ErrorCode::NeedVerify);
        assert_eq!(e_cf_hdr.site.as_deref(), Some("Radio Javan"));
        assert!(e_cf_hdr.message.contains("play.radiojavan.com/album/..."));
        let e_cf_small = resolve_short_target(
            &no_redir,
            &ep,
            RjTarget::ShortAlbum("cf-small".into()),
            "https://rj.app/ma/cf-small",
        )
        .await
        .unwrap_err();
        assert_eq!(e_cf_small.code, ErrorCode::NeedVerify);
        assert_eq!(e_cf_small.site.as_deref(), Some("Radio Javan"));
        assert!(e_cf_small.message.contains("play.radiojavan.com/album/..."));
        assert_eq!(
            resolve_short_target(
                &no_redir,
                &ep,
                RjTarget::ShortAlbum("cf-big".into()),
                "https://rj.app/ma/cf-big"
            )
            .await
            .unwrap_err()
            .code,
            ErrorCode::Blocked
        );
    }

    #[tokio::test]
    async fn mock_api_auto_playlist_and_errors() {
        let app = Router::new()
            .route(
                "/mp3_playlist",
                get(|Query(q): Query<HashMap<String, String>>| async move {
                    match q.get("id").map(String::as_str) {
                        Some("vid-only") => (StatusCode::NOT_FOUND, "not found").into_response(),
                        Some("empty-mp3") => {
                            (StatusCode::OK, r#"{"title":"E","items":[]}"#).into_response()
                        }
                        Some("err-503") => {
                            (StatusCode::SERVICE_UNAVAILABLE, "down").into_response()
                        }
                        Some("rate-429") => (StatusCode::TOO_MANY_REQUESTS, "slow").into_response(),
                        Some("html-200") => (StatusCode::OK, "<html>oops</html>").into_response(),
                        Some("cf-200") => (
                            StatusCode::OK,
                            "<html>Just a moment cloudflare</html>",
                        )
                            .into_response(),
                        Some("bad-nonempty") => {
                            (StatusCode::OK, r#"{"items":[{"broken":true}]}"#).into_response()
                        }
                        Some("plain-403") => (StatusCode::FORBIDDEN, "forbidden").into_response(),
                        _ => (
                            StatusCode::OK,
                            r#"{"title":"Songs","items":[{"id":1,"song":"S1","link":"https://cdn/1.mp3"}]}"#,
                        )
                            .into_response(),
                    }
                }),
            )
            .route(
                "/video_playlist",
                get(|Query(q): Query<HashMap<String, String>>| async move {
                    match q.get("id").map(String::as_str) {
                        Some("vid-only") | Some("empty-mp3") => (
                            StatusCode::OK,
                            r#"{"title":"Videos","items":[{"id":9,"song":"V1","hq_link":"https://cdn/hq/v.mp4"}]}"#,
                        )
                            .into_response(),
                        _ => (StatusCode::INTERNAL_SERVER_ERROR, "must not fallback").into_response(),
                    }
                }),
            );
        let base = spawn_mock(app).await;
        let ep = Endpoints {
            api_base: base.clone(),
            short_base: base,
            play_base: PLAY_BASE.to_string(),
        };
        let (http, no_redir) = test_clients();

        for id in ["vid-only", "empty-mp3"] {
            let Probed::List { entries, .. } = probe_target(
                &http,
                crate::net::NoRedirectClient::Client(&no_redir),
                &ep,
                RjTarget::AutoPlaylist(id.into()),
                &format!("https://play.radiojavan.com/playlist/{id}"),
            )
            .await
            .unwrap() else {
                panic!("expected video fallback list for {id}");
            };
            assert_eq!(entries[0].id, "video:9");
        }

        // Non-404/410 and non-empty parse errors must NOT fall back to video_playlist (which returns 500).
        let e503 = probe_target(
            &http,
            crate::net::NoRedirectClient::Client(&no_redir),
            &ep,
            RjTarget::AutoPlaylist("err-503".into()),
            "https://play.radiojavan.com/playlist/err-503",
        )
        .await
        .unwrap_err();
        assert_eq!(e503.code, ErrorCode::Network);
        assert!(e503.raw.contains("503"));

        let e429 = probe_target(
            &http,
            crate::net::NoRedirectClient::Client(&no_redir),
            &ep,
            RjTarget::AutoPlaylist("rate-429".into()),
            "https://play.radiojavan.com/playlist/rate-429",
        )
        .await
        .unwrap_err();
        assert_eq!(e429.code, ErrorCode::RateLimited);

        let ehtml = probe_target(
            &http,
            crate::net::NoRedirectClient::Client(&no_redir),
            &ep,
            RjTarget::AutoPlaylist("html-200".into()),
            "https://play.radiojavan.com/playlist/html-200",
        )
        .await
        .unwrap_err();
        assert_eq!(ehtml.code, ErrorCode::Unknown);

        let ecf = probe_target(
            &http,
            crate::net::NoRedirectClient::Client(&no_redir),
            &ep,
            RjTarget::AutoPlaylist("cf-200".into()),
            "https://play.radiojavan.com/playlist/cf-200",
        )
        .await
        .unwrap_err();
        assert_eq!(ecf.code, ErrorCode::NeedVerify);

        let ebad = probe_target(
            &http,
            crate::net::NoRedirectClient::Client(&no_redir),
            &ep,
            RjTarget::AutoPlaylist("bad-nonempty".into()),
            "https://play.radiojavan.com/playlist/bad-nonempty",
        )
        .await
        .unwrap_err();
        assert_eq!(ebad.code, ErrorCode::NoMedia);

        let e403 = probe_target(
            &http,
            crate::net::NoRedirectClient::Client(&no_redir),
            &ep,
            RjTarget::AutoPlaylist("plain-403".into()),
            "https://play.radiojavan.com/playlist/plain-403",
        )
        .await
        .unwrap_err();
        assert_eq!(e403.code, ErrorCode::Blocked);
    }

    #[tokio::test]
    async fn unavailable_no_redirect_fails_closed_for_short_links_only() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };

        let short_hits = Arc::new(AtomicUsize::new(0));
        let hits = short_hits.clone();
        let app = Router::new()
            .route(
                "/ma/alb1",
                get({
                    let hits = hits.clone();
                    move || async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        (
                            StatusCode::FOUND,
                            [(
                                header::LOCATION,
                                HeaderValue::from_static("https://play.radiojavan.com/album/a1"),
                            )],
                        )
                    }
                }),
            )
            .route(
                "/a/art1",
                get({
                    let hits = hits.clone();
                    move || async move {
                        hits.fetch_add(1, Ordering::SeqCst);
                        (
                            StatusCode::FOUND,
                            [(
                                header::LOCATION,
                                HeaderValue::from_static("https://play.radiojavan.com/artist/a1"),
                            )],
                        )
                    }
                }),
            )
            .route(
                "/ps/show1",
                get(move || async move {
                    hits.fetch_add(1, Ordering::SeqCst);
                    (
                        StatusCode::FOUND,
                        [(
                            header::LOCATION,
                            HeaderValue::from_static(
                                "https://play.radiojavan.com/podcast/show/s1",
                            ),
                        )],
                    )
                }),
            )
            .route(
                "/mp3",
                get(|| async {
                    (
                        StatusCode::OK,
                        r#"{"id":77,"permlink":"ok-song","artist":"Ahllam","song":"Jorm","link":"https://cdn.example/mp3/mp3-320/jorm.mp3"}"#,
                    )
                }),
            );
        let base = spawn_mock(app).await;
        let ep = Endpoints {
            api_base: base.clone(),
            short_base: base,
            play_base: PLAY_BASE.to_string(),
        };
        let (http, _) = test_clients();
        let unavailable = crate::net::NoRedirectClient::Unavailable("simulated builder error");

        for (target, url) in [
            (
                RjTarget::ShortAlbum("alb1".into()),
                "https://rj.app/ma/alb1",
            ),
            (
                RjTarget::ShortArtist("art1".into()),
                "https://rj.app/a/art1",
            ),
            (
                RjTarget::ShortPodcastShow("show1".into()),
                "https://rj.app/ps/show1",
            ),
        ] {
            let err = probe_target(&http, unavailable, &ep, target, url)
                .await
                .unwrap_err();
            assert_eq!(err.code, ErrorCode::Network, "{url}");
            assert_eq!(err.site.as_deref(), Some("Radio Javan"), "{url}");
            assert!(
                err.raw.contains("simulated builder error"),
                "{url}: {}",
                err.raw
            );
        }
        assert_eq!(
            short_hits.load(Ordering::SeqCst),
            0,
            "Unavailable no-redirect client must fail closed without issuing any HTTP request"
        );

        let Probed::Video { info, .. } = probe_target(
            &http,
            unavailable,
            &ep,
            RjTarget::Song("ok-song".into()),
            "https://play.radiojavan.com/song/ok-song",
        )
        .await
        .unwrap() else {
            panic!("expected video/audio probe result");
        };
        assert_eq!(info.title.as_deref(), Some("Ahllam - Jorm"));
    }

    #[tokio::test]
    #[ignore = "live network smoke test against radiojavan.com"]
    async fn live_smoke_five_samples_and_cover_fetch() {
        let (http, no_redir) = test_clients();
        let note = |_: String| {};
        let urls = [
            "https://play.radiojavan.com/podcast/yalda-mix-2026-deejay-al",
            "https://play.radiojavan.com/playlist/mp3/301b2173e6e9",
            "https://play.radiojavan.com/video/sasy-zakaria",
            "https://play.radiojavan.com/song/ahllam-jorm",
            "https://play.radiojavan.com/artist/sami+beigi",
        ];
        for url in urls {
            let res = probe(
                &http,
                crate::net::NoRedirectClient::Client(&no_redir),
                url,
                &note,
            )
            .await
            .expect("handled")
            .unwrap_or_else(|e| panic!("{url}: {e:?}"));
            match &res {
                Probed::Video { info, raw, .. } => {
                    println!(
                        "VIDEO/AUDIO {url}: title={:?} ext={:?} audio_only={} formats={}",
                        info.title,
                        info.ext,
                        info.audio_only,
                        raw["formats"].as_array().map_or(0, Vec::len)
                    );
                    if let Some(thumb) = info.thumbnail.as_deref() {
                        // Mirror Images.kt Covers.download headers (no Referer).
                        let resp = http
                            .get(thumb)
                            .header(
                                reqwest::header::USER_AGENT,
                                "Mozilla/5.0 (Linux; Android) LibreGet",
                            )
                            .send()
                            .await
                            .unwrap();
                        println!("  COVER {thumb} -> HTTP {}", resp.status().as_u16());
                        assert!(
                            resp.status().is_success(),
                            "cover fetch failed: {}",
                            resp.status()
                        );
                    }
                }
                Probed::List { title, entries, .. } => {
                    println!("LIST {url}: title={title:?} entries={}", entries.len());
                    assert!(!entries.is_empty());
                }
            }
        }
    }
}
