use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Context};
use futures::StreamExt;
use lofty::picture::MimeType;
use reqwest::StatusCode;
use serde_json::Value;
use tokio::sync::RwLock;

use crate::models::media::{MediaType, VideoQuality};
use crate::models::settings::ProxySettings;

use super::tagging::sniff_image_mime;
use super::url::{is_hls_url, parse_target, url_path_lower, ArtistTab, RjTarget};
use super::RjPlaylistEntry;

pub(crate) const API_BASE: &str = "https://www.radiojavan.com/api2";
pub(crate) const SHORT_BASE: &str = "https://rj.app";
pub(crate) const PLAY_BASE: &str = "https://play.radiojavan.com";
pub(crate) const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/159.0.0.0 Safari/537.36";

pub(crate) const MAX_API_BYTES: usize = 8 * 1024 * 1024;
pub(crate) const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;
pub(crate) const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;
const API_BODY_TIMEOUT: Duration = Duration::from_secs(30);
const COVER_TIMEOUT: Duration = Duration::from_secs(15);

pub(crate) type CoverCache = HashMap<String, Option<(Arc<[u8]>, MimeType)>>;

#[derive(Debug, Clone)]
pub(crate) struct RjMediaStream {
    pub(crate) format_id: String,
    pub(crate) label: String,
    pub(crate) ext: String,
    pub(crate) url: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) tbr_kbps: Option<f64>,
    pub(crate) has_video: bool,
    pub(crate) has_audio: bool,
    pub(crate) is_hls: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct RjAudioMeta {
    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) album: Option<String>,
    pub(crate) album_artist: Option<String>,
    pub(crate) track_number: Option<u32>,
    pub(crate) track_total: Option<u32>,
    pub(crate) year: Option<u32>,
    pub(crate) comment: Option<String>,
    pub(crate) lyrics: Option<String>,
    pub(crate) source_url: Option<String>,
    pub(crate) cover_url: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct RjItem {
    pub(crate) id: String,
    pub(crate) permlink: String,
    pub(crate) kind: RjItemKind,
    pub(crate) display_title: String,
    pub(crate) author: String,
    pub(crate) duration_seconds: Option<f64>,
    pub(crate) thumbnail_url: Option<String>,
    pub(crate) canonical_url: String,
    pub(crate) streams: Vec<RjMediaStream>,
    pub(crate) audio_meta: Option<RjAudioMeta>,
    pub(crate) track_number: Option<u32>,
    pub(crate) needs_full_meta: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RjItemKind {
    Song,
    Podcast,
    Video,
}

impl RjItemKind {
    pub(crate) fn as_format_tag(self) -> &'static str {
        match self {
            RjItemKind::Song => "mp3",
            RjItemKind::Podcast => "podcast",
            RjItemKind::Video => "video",
        }
    }

    pub(crate) fn media_type(self) -> MediaType {
        match self {
            RjItemKind::Song | RjItemKind::Podcast => MediaType::Audio,
            RjItemKind::Video => MediaType::Video,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RjCollection {
    pub(crate) title: String,
    pub(crate) author: String,
    pub(crate) thumbnail_url: Option<String>,
    pub(crate) items: Vec<RjItem>,
    pub(crate) album_urls: Vec<RjPlaylistEntry>,
    pub(crate) is_album: bool,
}

enum FetchError {
    HttpStatus(StatusCode),
    Other(anyhow::Error),
}

impl FetchError {
    fn into_anyhow(self) -> anyhow::Error {
        match self {
            FetchError::HttpStatus(StatusCode::GONE) => {
                anyhow!("Radio Javan API resource was not found (HTTP 410)")
            }
            FetchError::HttpStatus(status) => {
                anyhow!("Radio Javan API returned HTTP {}", status.as_u16())
            }
            FetchError::Other(err) => err,
        }
    }
}

#[derive(Clone)]
struct ClientPair {
    proxy_key: Option<String>,
    api_client: reqwest::Client,
    media_client: reqwest::Client,
    no_redirect_client: reqwest::Client,
}

pub(crate) struct RjApiClient {
    clients: RwLock<Option<ClientPair>>,
    pub(crate) api_base: String,
    pub(crate) short_base: String,
}

pub(crate) fn proxy_key_from(proxy: &ProxySettings) -> Option<String> {
    if !proxy.enabled || proxy.host.is_empty() {
        return None;
    }
    let scheme = match proxy.proxy_type.as_str() {
        "socks5" => "socks5",
        "https" => "https",
        _ => "http",
    };
    if !proxy.username.is_empty() {
        Some(format!(
            "{}://{}:{}@{}:{}",
            scheme, proxy.username, proxy.password, proxy.host, proxy.port
        ))
    } else {
        Some(format!("{}://{}:{}", scheme, proxy.host, proxy.port))
    }
}

pub(crate) fn build_http_client(
    proxy: &ProxySettings,
    timeout: Option<Duration>,
    read_timeout: Option<Duration>,
    connect_timeout: Duration,
    follow_redirects: bool,
) -> anyhow::Result<reqwest::Client> {
    let mut builder = crate::core::http_client::apply_proxy(reqwest::Client::builder(), proxy)
        .user_agent(USER_AGENT)
        .connect_timeout(connect_timeout);
    if let Some(t) = timeout {
        builder = builder.timeout(t);
    }
    if let Some(rt) = read_timeout {
        builder = builder.read_timeout(rt);
    }
    if !follow_redirects {
        builder = builder.redirect(reqwest::redirect::Policy::none());
    }
    builder
        .build()
        .context("Failed to build Radio Javan HTTP client")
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

/// Reads up to `max_bytes` from a response body without erroring when the body
/// exceeds `max_bytes`, for inspecting error/Cloudflare HTML prefixes.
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

#[derive(Debug)]
struct BodyTooLarge(String);

impl std::fmt::Display for BodyTooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for BodyTooLarge {}

pub(crate) async fn read_body_capped(
    resp: reqwest::Response,
    max_bytes: usize,
    timeout: Duration,
    label: &str,
) -> anyhow::Result<Vec<u8>> {
    if resp
        .content_length()
        .is_some_and(|len| len > max_bytes as u64)
    {
        return Err(anyhow::Error::new(BodyTooLarge(format!(
            "{label} response exceeded {max_bytes} byte limit"
        ))));
    }
    let capacity = resp
        .content_length()
        .and_then(|len| usize::try_from(len).ok())
        .map(|len| len.min(max_bytes))
        .unwrap_or(0);
    let mut out = Vec::with_capacity(capacity);
    let mut stream = resp.bytes_stream();
    let read_fut = async {
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.with_context(|| format!("Failed reading {label} response body"))?;
            if out.len().saturating_add(chunk.len()) > max_bytes {
                return Err(anyhow::Error::new(BodyTooLarge(format!(
                    "{label} response exceeded {max_bytes} byte limit"
                ))));
            }
            out.extend_from_slice(&chunk);
        }
        Ok::<_, anyhow::Error>(out)
    };
    tokio::time::timeout(timeout, read_fut)
        .await
        .map_err(|_| anyhow!("{label} response body timed out"))?
}

impl RjApiClient {
    pub(crate) fn new() -> Self {
        Self {
            clients: RwLock::new(None),
            api_base: API_BASE.to_string(),
            short_base: SHORT_BASE.to_string(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_api_base(api_base: String) -> Self {
        Self {
            clients: RwLock::new(None),
            api_base: api_base.trim_end_matches('/').to_string(),
            short_base: SHORT_BASE.to_string(),
        }
    }

    #[cfg(test)]
    pub(crate) fn with_bases(api_base: String, short_base: String) -> Self {
        Self {
            clients: RwLock::new(None),
            api_base: api_base.trim_end_matches('/').to_string(),
            short_base: short_base.trim_end_matches('/').to_string(),
        }
    }

    /// Returns a pooled HTTP/2+TLS client tuple matching the current global proxy snapshot,
    /// rebuilding immediately when startup or runtime proxy settings change.
    pub(crate) async fn get_clients(
        &self,
    ) -> anyhow::Result<(reqwest::Client, reqwest::Client, reqwest::Client)> {
        let proxy_snapshot = crate::core::http_client::get_proxy_snapshot();
        self.clients_for(&proxy_snapshot).await
    }

    pub(crate) async fn clients_for(
        &self,
        proxy_snapshot: &ProxySettings,
    ) -> anyhow::Result<(reqwest::Client, reqwest::Client, reqwest::Client)> {
        let current_key = proxy_key_from(proxy_snapshot);

        {
            let guard = self.clients.read().await;
            if let Some(pair) = guard.as_ref() {
                if pair.proxy_key == current_key {
                    return Ok((
                        pair.api_client.clone(),
                        pair.media_client.clone(),
                        pair.no_redirect_client.clone(),
                    ));
                }
            }
        }

        let mut guard = self.clients.write().await;
        if let Some(pair) = guard.as_ref() {
            if pair.proxy_key == current_key {
                return Ok((
                    pair.api_client.clone(),
                    pair.media_client.clone(),
                    pair.no_redirect_client.clone(),
                ));
            }
        }

        let api_client = build_http_client(
            proxy_snapshot,
            Some(API_BODY_TIMEOUT),
            None,
            Duration::from_secs(15),
            true,
        )?;
        // Leave total timeout unset so large/slow media downloads can finish, while
        // read_timeout bounds stalled response headers and HLS playlist reads.
        let media_client = build_http_client(
            proxy_snapshot,
            None,
            Some(Duration::from_secs(45)),
            Duration::from_secs(15),
            true,
        )?;
        let no_redirect_client = build_http_client(
            proxy_snapshot,
            Some(Duration::from_secs(15)),
            None,
            Duration::from_secs(10),
            false,
        )?;
        *guard = Some(ClientPair {
            proxy_key: current_key,
            api_client: api_client.clone(),
            media_client: media_client.clone(),
            no_redirect_client: no_redirect_client.clone(),
        });
        Ok((api_client, media_client, no_redirect_client))
    }

    #[cfg(test)]
    pub(crate) async fn cached_proxy_key(&self) -> Option<String> {
        self.clients
            .read()
            .await
            .as_ref()
            .and_then(|p| p.proxy_key.clone())
    }

    pub(crate) async fn data_client(&self) -> anyhow::Result<reqwest::Client> {
        Ok(self.get_clients().await?.1)
    }

    async fn fetch_json_inner(
        &self,
        endpoint: &str,
        param_key: &str,
        param_val: &str,
    ) -> Result<Value, FetchError> {
        let url = format!(
            "{}/{}?{}={}",
            self.api_base,
            endpoint,
            param_key,
            urlencoding::encode(param_val)
        );
        let (client, _, _) = self.get_clients().await.map_err(FetchError::Other)?;

        let resp = client
            .get(&url)
            .send()
            .await
            .with_context(|| format!("Failed to reach Radio Javan API ({endpoint})"))
            .map_err(FetchError::Other)?;

        let status = resp.status();
        if has_cf_mitigated_header(&resp) {
            return Err(FetchError::Other(anyhow!(
                "Radio Javan blocked the request with a Cloudflare challenge (HTTP {})",
                status.as_u16()
            )));
        }

        if !status.is_success() {
            if matches!(
                status,
                StatusCode::FORBIDDEN | StatusCode::SERVICE_UNAVAILABLE
            ) {
                let err_bytes =
                    read_body_prefix(resp, MAX_ERROR_BODY_BYTES, Duration::from_secs(5)).await;
                let err_body = String::from_utf8_lossy(&err_bytes);
                if looks_like_cloudflare_body(&err_body) {
                    return Err(FetchError::Other(anyhow!(
                        "Radio Javan blocked the request with a Cloudflare challenge (HTTP {})",
                        status.as_u16()
                    )));
                }
            }
            return Err(FetchError::HttpStatus(status));
        }

        let bytes = read_body_capped(resp, MAX_API_BYTES, API_BODY_TIMEOUT, endpoint)
            .await
            .map_err(FetchError::Other)?;
        let body = String::from_utf8(bytes)
            .with_context(|| format!("Radio Javan API returned invalid UTF-8 ({endpoint})"))
            .map_err(FetchError::Other)?;
        let trimmed = body.trim();
        if trimmed.starts_with('<') {
            if looks_like_cloudflare_body(trimmed) {
                return Err(FetchError::Other(anyhow!(
                    "Radio Javan blocked the request with a Cloudflare challenge (HTTP 200)"
                )));
            }
            return Err(FetchError::Other(anyhow!(
                "Radio Javan API returned an unexpected HTML response (endpoint: {endpoint})"
            )));
        }

        serde_json::from_str(trimmed)
            .with_context(|| format!("Failed to parse Radio Javan API JSON ({endpoint})"))
            .map_err(FetchError::Other)
    }

    async fn fetch_json(
        &self,
        endpoint: &str,
        param_key: &str,
        param_val: &str,
    ) -> anyhow::Result<Value> {
        self.fetch_json_inner(endpoint, param_key, param_val)
            .await
            .map_err(FetchError::into_anyhow)
    }

    /// Resolves `rj.app/ma/`, `rj.app/a/`, and `rj.app/ps/` short links by inspecting a single
    /// HTTP redirect `Location` header without following into Cloudflare pages.
    pub(crate) async fn resolve_short_target(&self, target: RjTarget) -> anyhow::Result<RjTarget> {
        let (prefix, code, kind_label, path_prefix) = match &target {
            RjTarget::ShortAlbum(code) => ("ma", code.as_str(), "album", "album"),
            RjTarget::ShortArtist(code) => ("a", code.as_str(), "artist", "artist"),
            RjTarget::ShortPodcastShow(code) => {
                ("ps", code.as_str(), "podcast show", "podcast/show")
            }
            _ => return Ok(target),
        };

        let short_url = format!("{}/{prefix}/{}", self.short_base, urlencoding::encode(code));
        let (_, _, no_redirect_client) = self.get_clients().await?;
        let resp = no_redirect_client
            .get(&short_url)
            .send()
            .await
            .with_context(|| format!("Failed to reach Radio Javan short link ({prefix}/{code})"))?;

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
            return Err(anyhow!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) cannot be resolved because of a Cloudflare-protected page. Please paste the full play.radiojavan.com/{path_prefix}/... URL instead."
            ));
        }

        if status.is_redirection() {
            if let Some(loc) = location.as_deref() {
                let resolve_with = |base_url: &str| {
                    url::Url::parse(base_url)
                        .and_then(|base| base.join(loc))
                        .ok()
                        .and_then(|u| parse_target(u.as_str()))
                };
                let next = resolve_with(&short_url).or_else(|| {
                    (loc.starts_with('/') && !loc.starts_with("//"))
                        .then(|| resolve_with(PLAY_BASE))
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
            return Err(anyhow!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) cannot be resolved because of a Cloudflare-protected page. Please paste the full play.radiojavan.com/{path_prefix}/... URL instead."
            ));
        }

        if matches!(status, StatusCode::NOT_FOUND | StatusCode::GONE) {
            return Err(anyhow!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) was not found (HTTP {})",
                status.as_u16()
            ));
        }

        let body_bytes = read_body_prefix(resp, MAX_ERROR_BODY_BYTES, Duration::from_secs(5)).await;
        let body = String::from_utf8_lossy(&body_bytes);
        if looks_like_cloudflare_body(&body) {
            return Err(anyhow!(
                "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) cannot be resolved because of a Cloudflare-protected page. Please paste the full play.radiojavan.com/{path_prefix}/... URL instead."
            ));
        }

        if status.is_server_error() || status == StatusCode::FORBIDDEN {
            // Use numeric code so `503 Service Unavailable` does not collide with `errors.rs` "unavailable" -> not_found.
            return Err(anyhow!(
                "Radio Javan short link service returned HTTP {}",
                status.as_u16()
            ));
        }

        Err(anyhow!(
            "Radio Javan {kind_label} short link (rj.app/{prefix}/{code}) did not redirect to a supported URL (HTTP {}). Please paste the full play.radiojavan.com/{path_prefix}/... URL instead.",
            status.as_u16()
        ))
    }

    pub(crate) async fn fetch_single_item(&self, target: &RjTarget) -> anyhow::Result<RjItem> {
        match target {
            RjTarget::Song(id) => {
                let json = self.fetch_json("mp3", "id", id).await?;
                parse_song_item(&json, None, None)
            }
            RjTarget::Podcast(id) => {
                let json = self.fetch_json("podcast", "id", id).await?;
                parse_podcast_item(&json)
            }
            RjTarget::Video(id) => {
                let json = self.fetch_json("video", "id", id).await?;
                parse_video_item(&json)
            }
            _ => Err(anyhow!("Expected single Radio Javan media item URL")),
        }
    }

    pub(crate) async fn fetch_collection(&self, target: &RjTarget) -> anyhow::Result<RjCollection> {
        match target {
            RjTarget::Album(slug) => {
                let json = self.fetch_json("mp3", "id", slug).await?;
                parse_album_collection(&json, slug)
            }
            RjTarget::PodcastShow(slug) => {
                let json = self.fetch_json("podcast_show", "id", slug).await?;
                parse_podcast_show_collection(&json, slug)
            }
            RjTarget::Mp3Playlist(id) => {
                let json = self.fetch_json("mp3_playlist", "id", id).await?;
                parse_playlist_collection(&json, id, RjItemKind::Song)
            }
            RjTarget::VideoPlaylist(id) => {
                let json = self.fetch_json("video_playlist", "id", id).await?;
                parse_playlist_collection(&json, id, RjItemKind::Video)
            }
            RjTarget::AutoPlaylist(id) => {
                match self.fetch_json_inner("mp3_playlist", "id", id).await {
                    Ok(mp3_json) => {
                        let is_empty = match &mp3_json {
                            Value::Array(a) => a.is_empty(),
                            Value::Object(obj) => obj
                                .get("items")
                                .or_else(|| obj.get("tracks"))
                                .or_else(|| obj.get("mp3s"))
                                .or_else(|| obj.get("videos"))
                                .and_then(|v| v.as_array())
                                .is_none_or(Vec::is_empty),
                            _ => false,
                        };
                        if !is_empty {
                            return parse_playlist_collection(&mp3_json, id, RjItemKind::Song);
                        }
                    }
                    Err(FetchError::HttpStatus(StatusCode::NOT_FOUND | StatusCode::GONE)) => {}
                    Err(err) => return Err(err.into_anyhow()),
                }
                let video_json = self.fetch_json("video_playlist", "id", id).await?;
                parse_playlist_collection(&video_json, id, RjItemKind::Video)
            }
            RjTarget::Artist { name, tab } => {
                let json = self.fetch_json("artist", "query", name).await?;
                parse_artist_collection(&json, name, *tab)
            }
            _ => Err(anyhow!(
                "Expected Radio Javan album, playlist, or artist URL"
            )),
        }
    }

    pub(crate) async fn fetch_cover_bytes(
        &self,
        url: &str,
        cache: Option<&mut CoverCache>,
    ) -> Option<(Arc<[u8]>, MimeType)> {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return None;
        }
        if let Some(c) = cache.as_deref() {
            if let Some(cached) = c.get(url) {
                return cached.clone();
            }
        }

        let client = match self.get_clients().await {
            Ok((c, _, _)) => c,
            Err(e) => {
                tracing::warn!("[radiojavan] cover fetch client init failed: {e}");
                return None;
            }
        };
        let deadline = tokio::time::Instant::now() + COVER_TIMEOUT;
        // Distinguish permanent misses (404/410, invalid image, oversized) from transient
        // failures (timeouts, network errors, 5xx, 403/407/408/425/429) so one blip does not
        // blank out a whole album.
        let (fetched, cacheable) = async {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                return (None, false);
            }
            let Ok(Ok(resp)) = tokio::time::timeout(remaining, client.get(url).send()).await else {
                return (None, false);
            };
            let status = resp.status();
            if !status.is_success() {
                let permanent = matches!(status, StatusCode::NOT_FOUND | StatusCode::GONE)
                    || (status.is_client_error()
                        && !matches!(
                            status,
                            StatusCode::FORBIDDEN
                                | StatusCode::PROXY_AUTHENTICATION_REQUIRED
                                | StatusCode::REQUEST_TIMEOUT
                                | StatusCode::TOO_EARLY
                                | StatusCode::TOO_MANY_REQUESTS
                        ));
                return (None, permanent);
            }
            let body_timeout = deadline.saturating_duration_since(tokio::time::Instant::now());
            if body_timeout.is_zero() {
                return (None, false);
            }
            let bytes =
                match read_body_capped(resp, MAX_COVER_BYTES, body_timeout, "cover art").await {
                    Ok(b) => b,
                    Err(e) => {
                        let permanent = e.downcast_ref::<BodyTooLarge>().is_some();
                        return (None, permanent);
                    }
                };
            if bytes.is_empty() {
                return (None, true);
            }
            let Some(mime) = sniff_image_mime(&bytes) else {
                return (None, true);
            };
            (Some((Arc::<[u8]>::from(bytes), mime)), true)
        }
        .await;

        if cacheable {
            if let Some(c) = cache {
                c.insert(url.to_string(), fetched.clone());
            }
        }
        fetched
    }

    pub(crate) async fn enrich_audio_meta(&self, item: &mut RjItem) {
        let Some(base) = item.audio_meta.as_mut() else {
            item.needs_full_meta = false;
            return;
        };
        let missing = match item.kind {
            RjItemKind::Song => base.lyrics.is_none(),
            RjItemKind::Podcast => base.comment.is_none(),
            RjItemKind::Video => false,
        };
        if !item.needs_full_meta || !missing {
            item.needs_full_meta = false;
            return;
        }
        let lookup = if !item.permlink.is_empty() {
            item.permlink.as_str()
        } else if !item.id.is_empty() {
            item.id.as_str()
        } else {
            item.needs_full_meta = false;
            return;
        };
        let target = match item.kind {
            RjItemKind::Song => RjTarget::Song(lookup.to_string()),
            RjItemKind::Podcast => RjTarget::Podcast(lookup.to_string()),
            RjItemKind::Video => return,
        };
        item.needs_full_meta = false;
        let Ok(full) = self.fetch_single_item(&target).await else {
            return;
        };
        if let Some(full_meta) = full.audio_meta {
            base.lyrics = base.lyrics.take().or(full_meta.lyrics);
            base.comment = base.comment.take().or(full_meta.comment);
            base.year = base.year.or(full_meta.year);
            base.album = base.album.take().or(full_meta.album);
            base.album_artist = base.album_artist.take().or(full_meta.album_artist);
            base.track_number = base.track_number.or(full_meta.track_number);
            base.track_total = base.track_total.or(full_meta.track_total);
            base.source_url = base.source_url.take().or(full_meta.source_url);
            base.cover_url = base.cover_url.take().or(full_meta.cover_url);
        }
    }
}

fn non_empty_str(val: Option<&Value>) -> Option<String> {
    val.and_then(|v| v.as_str())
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

pub(crate) fn parse_u32_field(val: Option<&Value>) -> Option<u32> {
    match val? {
        Value::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        Value::String(s) => s.trim().parse::<u32>().ok(),
        _ => None,
    }
}

pub(crate) fn parse_duration(val: Option<&Value>) -> Option<f64> {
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
    parse_year(json.get("created_at").and_then(|v| v.as_str()))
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
    // Prefer exact known directory/segment markers first so filenames like
    // `/mp3-128/320k-remix.mp3` never misreport the wrong bitrate.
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

pub(crate) fn extract_audio_ext_and_bitrate(
    url: &str,
    default_ext: &str,
) -> (String, String, Option<f64>) {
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

    let tbr_u32 = parse_bitrate_from_path(&path);
    let codec = if ext == "m4a" { "aac" } else { ext };
    let id = match tbr_u32 {
        Some(b) => format!("{codec}-{b}"),
        None => ext.to_string(),
    };

    (id, ext.to_string(), tbr_u32.map(f64::from))
}

pub(crate) fn push_unique_stream(out: &mut Vec<RjMediaStream>, mut stream: RjMediaStream) {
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

pub(crate) fn classify_video_stream(
    url: &str,
    default_id: &str,
    default_label: &str,
    default_width: u32,
    default_height: u32,
) -> (String, String, String, u32, u32) {
    let path = url_path_lower(url);
    let ext = video_ext_from_path(&path).to_string();
    if path.contains("/4k/") {
        ("4k".to_string(), "4K".to_string(), ext, 3840, 2160)
    } else if path.contains("/hd/") {
        ("hd".to_string(), "1080p (HD)".to_string(), ext, 1920, 1080)
    } else if path.contains("/hq/") {
        ("hq".to_string(), "720p (HQ)".to_string(), ext, 1280, 720)
    } else if path.contains("/iphone_high/") {
        ("sd".to_string(), "SD".to_string(), ext, 480, 268)
    } else if path.contains("/lq/") {
        ("lq".to_string(), "LQ".to_string(), ext, 0, 360)
    } else {
        (
            default_id.to_string(),
            default_label.to_string(),
            ext,
            default_width,
            default_height,
        )
    }
}

pub(crate) fn stream_from_quality(q: &VideoQuality, is_video: bool) -> RjMediaStream {
    let is_hls = q.format == "hls" || is_hls_url(&q.url);
    if is_video {
        if is_hls {
            RjMediaStream {
                format_id: "hls".to_string(),
                label: q.label.clone(),
                ext: "mp4".to_string(),
                url: q.url.clone(),
                width: q.width,
                height: q.height,
                tbr_kbps: None,
                has_video: true,
                has_audio: true,
                is_hls: true,
            }
        } else {
            let (fmt_id, label, ext, w, h) =
                classify_video_stream(&q.url, "mp4", &q.label, q.width, q.height);
            RjMediaStream {
                format_id: fmt_id,
                label,
                ext,
                url: q.url.clone(),
                width: w,
                height: h,
                tbr_kbps: None,
                has_video: true,
                has_audio: true,
                is_hls: false,
            }
        }
    } else if is_hls {
        RjMediaStream {
            format_id: "hls".to_string(),
            label: q.label.clone(),
            ext: "m4a".to_string(),
            url: q.url.clone(),
            width: 0,
            height: 0,
            tbr_kbps: None,
            has_video: false,
            has_audio: true,
            is_hls: true,
        }
    } else {
        let (format_id, ext, tbr) = extract_audio_ext_and_bitrate(&q.url, &q.format);
        RjMediaStream {
            format_id,
            label: q.label.clone(),
            ext,
            url: q.url.clone(),
            width: 0,
            height: 0,
            tbr_kbps: tbr,
            has_video: false,
            has_audio: true,
            is_hls: false,
        }
    }
}

fn build_audio_streams(json: &Value) -> Vec<RjMediaStream> {
    let mut streams = Vec::new();
    let candidates = [("link", "mp3"), ("hq_link", "m4a"), ("lq_link", "m4a")];
    for (field, default_ext) in candidates {
        if let Some(url) = non_empty_str(json.get(field)) {
            let (format_id, ext, tbr) = extract_audio_ext_and_bitrate(&url, default_ext);
            let label = match tbr {
                Some(b) => format!(
                    "{} {}kbps ({})",
                    ext.to_ascii_uppercase(),
                    b.round() as u64,
                    ext
                ),
                None => ext.to_ascii_uppercase(),
            };
            push_unique_stream(
                &mut streams,
                RjMediaStream {
                    format_id,
                    label,
                    ext,
                    url,
                    width: 0,
                    height: 0,
                    tbr_kbps: tbr,
                    has_video: false,
                    has_audio: true,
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
                RjMediaStream {
                    format_id: "hls".to_string(),
                    label: "HLS audio".to_string(),
                    ext: "m4a".to_string(),
                    url: hls_url,
                    width: 0,
                    height: 0,
                    tbr_kbps: None,
                    has_video: false,
                    has_audio: true,
                    is_hls: true,
                },
            );
        }
    }
    streams
}

fn push_video_candidate(
    streams: &mut Vec<RjMediaStream>,
    url: String,
    default_id: &str,
    default_label: &str,
    default_width: u32,
    default_height: u32,
) {
    let is_hls = is_hls_url(&url);
    let (fmt_id, label, ext, w, height) = if is_hls {
        (
            "hls".to_string(),
            "HLS".to_string(),
            "mp4".to_string(),
            0,
            0,
        )
    } else {
        classify_video_stream(
            &url,
            default_id,
            default_label,
            default_width,
            default_height,
        )
    };
    push_unique_stream(
        streams,
        RjMediaStream {
            format_id: fmt_id,
            label,
            ext,
            url,
            width: w,
            height,
            tbr_kbps: None,
            has_video: true,
            has_audio: true,
            is_hls,
        },
    );
}

fn build_video_streams(json: &Value) -> Vec<RjMediaStream> {
    let mut streams = Vec::new();
    let candidates = [
        ("hd_4k_link", "4k", "4K", 3840, 2160),
        ("hq_link", "hq", "HQ", 0, 0),
        ("lq_link", "lq", "LQ", 0, 0),
        ("link", "mp4", "MP4", 0, 0),
    ];
    for (field, id, default_label, width, default_height) in candidates {
        if let Some(url) = non_empty_str(json.get(field)) {
            push_video_candidate(&mut streams, url, id, default_label, width, default_height);
        }
    }
    if streams.is_empty() {
        for field in ["hls", "high", "high_web", "low", "low_web"] {
            if let Some(url) = non_empty_str(json.get(field)) {
                push_video_candidate(&mut streams, url, "mp4", "MP4", 0, 0);
                if !streams.is_empty() {
                    break;
                }
            }
        }
    }
    streams
}

fn check_empty_streams(json: &Value, kind_word: &str) -> anyhow::Error {
    if json.get("premium_only").and_then(|v| v.as_bool()) == Some(true) {
        anyhow!("This Radio Javan {kind_word} requires a Radio Javan Premium account.")
    } else {
        anyhow!("No downloadable link found for this Radio Javan {kind_word}")
    }
}

pub(crate) fn parse_song_item(
    json: &Value,
    album_override: Option<(&str, Option<&str>)>,
    track_total: Option<u32>,
) -> anyhow::Result<RjItem> {
    let id = id_to_string(json.get("id")).ok_or_else(|| anyhow!("Radio Javan song not found"))?;
    let streams = build_audio_streams(json);
    if streams.is_empty() {
        return Err(check_empty_streams(json, "song"));
    }

    let artist = non_empty_str(json.get("artist")).unwrap_or_default();
    let song = non_empty_str(json.get("song"))
        .or_else(|| non_empty_str(json.get("title")))
        .unwrap_or_else(|| format!("track_{id}"));
    let display_title = clean_display_title(&artist, &song);
    let permlink = non_empty_str(json.get("permlink")).unwrap_or_else(|| id.clone());
    let canonical_url = format!("{PLAY_BASE}/song/{}", urlencoding::encode(&permlink));
    let cover_url = extract_cover_url(json);

    let (album_name, album_artist, mut track_number) = match json.get("album") {
        Some(Value::Object(obj)) => {
            let name = non_empty_str(obj.get("album"));
            let aa = non_empty_str(obj.get("artist"));
            let tn = parse_u32_field(obj.get("track")).filter(|&n| n > 0);
            (name, aa, tn)
        }
        Some(Value::String(s)) if !s.trim().is_empty() => (Some(s.trim().to_string()), None, None),
        _ => (None, None, None),
    };

    let mut effective_track_total = track_total;
    if let Some(tracks) = json.get("album_tracks").and_then(|v| v.as_array()) {
        if !tracks.is_empty() {
            effective_track_total =
                effective_track_total.or_else(|| u32::try_from(tracks.len()).ok());
            if track_number.is_none() {
                track_number = tracks.iter().enumerate().find_map(|(i, t)| {
                    if id_to_string(t.get("id")).as_deref() == Some(id.as_str()) {
                        parse_u32_field(t.get("album").and_then(|a| a.get("track")))
                            .filter(|&n| n > 0)
                            .or_else(|| u32::try_from(i + 1).ok())
                    } else {
                        None
                    }
                });
            }
        }
    }

    let (album_name, album_artist) = match album_override {
        Some((alb, aa)) => (
            album_name.or_else(|| Some(alb.to_string())),
            album_artist.or_else(|| aa.map(str::to_string)),
        ),
        None => (
            album_name,
            album_artist.or_else(|| non_empty_str(json.get("album_artist"))),
        ),
    };

    let year = parse_release_year(json);
    let lyrics = non_empty_str(json.get("lyric"));
    let source_url = non_empty_str(json.get("share_link")).or_else(|| Some(canonical_url.clone()));

    Ok(RjItem {
        id,
        permlink,
        kind: RjItemKind::Song,
        display_title,
        author: if artist.is_empty() {
            "Radio Javan".to_string()
        } else {
            artist.clone()
        },
        duration_seconds: parse_duration(json.get("duration")),
        thumbnail_url: cover_url.clone(),
        canonical_url,
        streams,
        audio_meta: Some(RjAudioMeta {
            title: song,
            artist,
            album: album_name,
            album_artist,
            track_number,
            track_total: effective_track_total,
            year,
            comment: None,
            lyrics,
            source_url,
            cover_url,
        }),
        track_number,
        needs_full_meta: false,
    })
}

pub(crate) fn parse_podcast_item(json: &Value) -> anyhow::Result<RjItem> {
    let id =
        id_to_string(json.get("id")).ok_or_else(|| anyhow!("Radio Javan podcast not found"))?;
    let streams = build_audio_streams(json);
    if streams.is_empty() {
        return Err(check_empty_streams(json, "podcast"));
    }

    let artist = non_empty_str(json.get("podcast_artist"))
        .or_else(|| non_empty_str(json.get("artist")))
        .unwrap_or_default();
    let title = non_empty_str(json.get("title")).unwrap_or_else(|| format!("podcast_{id}"));
    let display_title = clean_display_title(&artist, &title);
    let permlink = non_empty_str(json.get("permlink")).unwrap_or_else(|| id.clone());
    let canonical_url = format!("{PLAY_BASE}/podcast/{}", urlencoding::encode(&permlink));
    let cover_url = extract_cover_url(json);
    let year = parse_year(json.get("created_at").and_then(|v| v.as_str()));
    let tracklist = non_empty_str(json.get("tracklist"));
    let source_url = non_empty_str(json.get("share_link")).or_else(|| Some(canonical_url.clone()));

    Ok(RjItem {
        id,
        permlink,
        kind: RjItemKind::Podcast,
        display_title,
        author: if artist.is_empty() {
            "Radio Javan".to_string()
        } else {
            artist.clone()
        },
        duration_seconds: parse_duration(json.get("duration")),
        thumbnail_url: cover_url.clone(),
        canonical_url,
        streams,
        audio_meta: Some(RjAudioMeta {
            title,
            artist,
            album: Some("Radio Javan Podcasts".to_string()),
            album_artist: None,
            track_number: None,
            track_total: None,
            year,
            comment: tracklist,
            lyrics: None,
            source_url,
            cover_url,
        }),
        track_number: None,
        needs_full_meta: false,
    })
}

pub(crate) fn parse_video_item(json: &Value) -> anyhow::Result<RjItem> {
    let id = id_to_string(json.get("id")).ok_or_else(|| anyhow!("Radio Javan video not found"))?;
    let streams = build_video_streams(json);
    if streams.is_empty() {
        return Err(check_empty_streams(json, "video"));
    }

    let artist = non_empty_str(json.get("artist")).unwrap_or_default();
    let song = non_empty_str(json.get("song"))
        .or_else(|| non_empty_str(json.get("title")))
        .unwrap_or_else(|| format!("video_{id}"));
    let display_title = clean_display_title(&artist, &song);
    let permlink = non_empty_str(json.get("permlink")).unwrap_or_else(|| id.clone());
    let canonical_url = format!("{PLAY_BASE}/video/{}", urlencoding::encode(&permlink));

    Ok(RjItem {
        id,
        permlink,
        kind: RjItemKind::Video,
        display_title,
        author: if artist.is_empty() {
            "Radio Javan".to_string()
        } else {
            artist
        },
        duration_seconds: parse_duration(json.get("duration")),
        thumbnail_url: extract_cover_url(json),
        canonical_url,
        streams,
        audio_meta: None,
        track_number: None,
        needs_full_meta: false,
    })
}

fn parse_item_by_kind(
    entry: &Value,
    kind: RjItemKind,
    album_override: Option<(&str, Option<&str>)>,
    track_total: Option<u32>,
) -> anyhow::Result<RjItem> {
    match kind {
        RjItemKind::Song => parse_song_item(entry, album_override, track_total),
        RjItemKind::Podcast => parse_podcast_item(entry),
        RjItemKind::Video => parse_video_item(entry),
    }
}

pub(crate) fn parse_album_collection(json: &Value, slug: &str) -> anyhow::Result<RjCollection> {
    id_to_string(json.get("id")).ok_or_else(|| anyhow!("Radio Javan album not found"))?;

    let album_tracks = json
        .get("album_tracks")
        .and_then(|v| v.as_array())
        .ok_or_else(|| anyhow!("No album_tracks found for Radio Javan album '{slug}'"))?;

    if album_tracks.is_empty() {
        return Err(anyhow!("Radio Javan album '{slug}' contains no tracks"));
    }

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
    let total = u32::try_from(album_tracks.len()).ok();
    let album_year = parse_release_year(json);

    let mut items = Vec::with_capacity(album_tracks.len());
    let mut saw_premium = false;
    let mut saw_other_err = false;
    for (idx, t) in album_tracks.iter().enumerate() {
        match parse_item_by_kind(
            t,
            RjItemKind::Song,
            Some((&album_name, Some(&album_artist))),
            total,
        ) {
            Ok(mut item) => {
                item.needs_full_meta = true;
                if item.track_number.is_none() {
                    let tn = u32::try_from(idx + 1).ok();
                    item.track_number = tn;
                    if let Some(meta) = item.audio_meta.as_mut() {
                        meta.track_number = tn;
                    }
                }
                if let Some(meta) = item.audio_meta.as_mut() {
                    if meta.year.is_none() {
                        meta.year = album_year;
                    }
                }
                items.push(item);
            }
            Err(e) => {
                if e.to_string()
                    .to_ascii_lowercase()
                    .contains("requires a radio javan premium")
                {
                    saw_premium = true;
                } else {
                    saw_other_err = true;
                }
                tracing::warn!("[radiojavan] skipping album track {}: {}", idx + 1, e);
            }
        }
    }

    if items.is_empty() {
        if saw_premium && !saw_other_err {
            return Err(anyhow!(
                "This Radio Javan album requires a Radio Javan Premium account."
            ));
        }
        return Err(anyhow!(
            "No downloadable tracks found in album '{album_name}'"
        ));
    }

    let thumbnail =
        extract_cover_url(json).or_else(|| items.first().and_then(|i| i.thumbnail_url.clone()));

    Ok(RjCollection {
        title: clean_display_title(&album_artist, &album_name),
        author: album_artist,
        thumbnail_url: thumbnail,
        items,
        album_urls: Vec::new(),
        is_album: true,
    })
}

pub(crate) fn parse_podcast_show_collection(
    json: &Value,
    slug: &str,
) -> anyhow::Result<RjCollection> {
    let podcasts = json
        .get("podcasts")
        .and_then(|v| v.as_array())
        .ok_or_else(|| anyhow!("Radio Javan podcast show '{slug}' not found"))?;

    if podcasts.is_empty() {
        return Err(anyhow!(
            "Radio Javan podcast show '{slug}' contains no episodes"
        ));
    }

    let mut items = Vec::with_capacity(podcasts.len());
    let mut saw_premium = false;
    let mut saw_other_err = false;
    for (idx, entry) in podcasts.iter().enumerate() {
        match parse_item_by_kind(entry, RjItemKind::Podcast, None, None) {
            Ok(mut item) => {
                item.needs_full_meta = true;
                items.push(item);
            }
            Err(e) => {
                if e.to_string()
                    .to_ascii_lowercase()
                    .contains("requires a radio javan premium")
                {
                    saw_premium = true;
                } else {
                    saw_other_err = true;
                }
                tracing::warn!("[radiojavan] skipping show episode {}: {}", idx + 1, e);
            }
        }
    }

    if items.is_empty() {
        if saw_premium && !saw_other_err {
            return Err(anyhow!(
                "This Radio Javan podcast show requires a Radio Javan Premium account."
            ));
        }
        return Err(anyhow!(
            "No downloadable episodes found in Radio Javan podcast show '{slug}'"
        ));
    }

    let title = non_empty_str(json.get("title")).unwrap_or_else(|| slug.to_string());
    let thumbnail = extract_cover_url(json)
        .or_else(|| non_empty_str(json.get("thumb")))
        .or_else(|| items.first().and_then(|i| i.thumbnail_url.clone()));

    Ok(RjCollection {
        title,
        author: "Radio Javan".to_string(),
        thumbnail_url: thumbnail,
        items,
        album_urls: Vec::new(),
        is_album: false,
    })
}

pub(crate) fn parse_playlist_collection(
    json: &Value,
    playlist_id: &str,
    default_kind: RjItemKind,
) -> anyhow::Result<RjCollection> {
    let (arr, title_opt) = match json {
        Value::Array(a) => (a.as_slice(), None),
        Value::Object(obj) => {
            let list = obj
                .get("items")
                .or_else(|| obj.get("tracks"))
                .or_else(|| obj.get("mp3s"))
                .or_else(|| obj.get("videos"))
                .and_then(|v| v.as_array())
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let title = non_empty_str(obj.get("title"));
            (list, title)
        }
        _ => return Err(anyhow!("Unexpected Radio Javan playlist response format")),
    };

    if arr.is_empty() {
        return Err(anyhow!(
            "Radio Javan playlist '{playlist_id}' is empty or not found"
        ));
    }

    let mut items = Vec::with_capacity(arr.len());
    let mut saw_premium = false;
    let mut saw_other_err = false;
    for (idx, entry) in arr.iter().enumerate() {
        let entry_kind = match entry.get("type").and_then(|v| v.as_str()) {
            Some("video") => RjItemKind::Video,
            Some("podcast") => RjItemKind::Podcast,
            Some("mp3") => RjItemKind::Song,
            _ => default_kind,
        };
        match parse_item_by_kind(entry, entry_kind, None, None) {
            Ok(mut item) => {
                item.needs_full_meta = matches!(item.kind, RjItemKind::Song | RjItemKind::Podcast);
                items.push(item);
            }
            Err(e) => {
                if e.to_string()
                    .to_ascii_lowercase()
                    .contains("requires a radio javan premium")
                {
                    saw_premium = true;
                } else {
                    saw_other_err = true;
                }
                tracing::warn!("[radiojavan] skipping playlist item {}: {}", idx + 1, e);
            }
        }
    }

    if items.is_empty() {
        if saw_premium && !saw_other_err {
            return Err(anyhow!(
                "This Radio Javan playlist requires a Radio Javan Premium account."
            ));
        }
        return Err(anyhow!(
            "No downloadable items found in Radio Javan playlist '{playlist_id}'"
        ));
    }

    let label = match default_kind {
        RjItemKind::Video => "Radio Javan Video Playlist",
        _ => "Radio Javan Playlist",
    };

    Ok(RjCollection {
        title: title_opt.unwrap_or_else(|| format!("{label} {playlist_id}")),
        author: "Radio Javan".to_string(),
        thumbnail_url: items.first().and_then(|i| i.thumbnail_url.clone()),
        items,
        album_urls: Vec::new(),
        is_album: false,
    })
}

pub(crate) fn parse_artist_collection(
    json: &Value,
    query: &str,
    tab: ArtistTab,
) -> anyhow::Result<RjCollection> {
    let artist_name = non_empty_str(json.get("artist")).unwrap_or_else(|| query.to_string());
    let thumbnail = non_empty_str(json.get("photo"))
        .or_else(|| non_empty_str(json.get("photo_thumb")))
        .or_else(|| non_empty_str(json.get("background")));

    if tab == ArtistTab::Albums {
        let mut seen = HashSet::new();
        let mut album_urls = Vec::new();
        if let Some(albums) = json.get("albums").and_then(|v| v.as_array()) {
            for a in albums {
                let alb_obj = a.get("album").and_then(|v| v.as_object());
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
                let index = u32::try_from(album_urls.len() + 1).unwrap_or(u32::MAX);
                album_urls.push(RjPlaylistEntry {
                    index,
                    title: clean_display_title(&alb_artist, &alb_title),
                    url: format!("{PLAY_BASE}/album/{}", urlencoding::encode(&permlink)),
                });
            }
        }
        if album_urls.is_empty() {
            return Err(anyhow!(
                "No albums found for Radio Javan artist '{artist_name}'"
            ));
        }
        return Ok(RjCollection {
            title: format!("{artist_name} - Albums"),
            author: artist_name,
            thumbnail_url: thumbnail,
            items: Vec::new(),
            album_urls,
            is_album: false,
        });
    }

    let mut seen: HashSet<(u8, String)> = HashSet::new();
    let mut items = Vec::new();
    let mut saw_premium = false;
    let mut saw_other_err = false;
    let mut push_array = |field: &str, kind: RjItemKind, key_tag: u8| {
        if let Some(arr) = json.get(field).and_then(|v| v.as_array()) {
            for entry in arr {
                match parse_item_by_kind(entry, kind, None, None) {
                    Ok(mut item) => {
                        if seen.insert((key_tag, item.id.clone())) {
                            item.needs_full_meta =
                                matches!(item.kind, RjItemKind::Song | RjItemKind::Podcast);
                            items.push(item);
                        }
                    }
                    Err(e) => {
                        if e.to_string()
                            .to_ascii_lowercase()
                            .contains("requires a radio javan premium")
                        {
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
    // one lead-track stub per album, so do not feed it as standalone singles.
    let suffix = match tab {
        ArtistTab::All => {
            push_array("mp3s", RjItemKind::Song, 0);
            push_array("podcasts", RjItemKind::Podcast, 1);
            push_array("videos", RjItemKind::Video, 2);
            ""
        }
        ArtistTab::Songs => {
            push_array("mp3s", RjItemKind::Song, 0);
            " - Songs"
        }
        ArtistTab::Podcasts => {
            push_array("podcasts", RjItemKind::Podcast, 1);
            " - Podcasts"
        }
        ArtistTab::Videos => {
            push_array("videos", RjItemKind::Video, 2);
            " - Videos"
        }
        ArtistTab::Albums => unreachable!(),
    };

    if items.is_empty() {
        if saw_premium && !saw_other_err {
            return Err(anyhow!(
                "This Radio Javan artist requires a Radio Javan Premium account."
            ));
        }
        return Err(anyhow!(
            "No downloadable media found for Radio Javan artist '{artist_name}'"
        ));
    }

    Ok(RjCollection {
        title: format!("{artist_name}{suffix}"),
        author: artist_name,
        thumbnail_url: thumbnail,
        items,
        album_urls: Vec::new(),
        is_album: false,
    })
}
