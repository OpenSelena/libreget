#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RjContentKind {
    Audio,
    Video,
    Playlist,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RjUrlSummary {
    pub content_id: String,
    pub content_type: RjContentKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArtistTab {
    All,
    Songs,
    Videos,
    Podcasts,
    Albums,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RjTarget {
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

pub(crate) fn is_rj_host(host: &str) -> bool {
    host == "radiojavan.com"
        || host.ends_with(".radiojavan.com")
        || host == "rj.app"
        || host.ends_with(".rj.app")
}

pub fn is_radiojavan_url(url_str: &str) -> bool {
    let Ok(parsed) = url::Url::parse(url_str.trim()) else {
        return false;
    };
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return false;
    }
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    let host = host.strip_suffix('.').unwrap_or(&host);
    is_rj_host(host)
}

/// Parses a Radio Javan URL into a content ID and coarse content kind for `url_parser`.
///
/// Artist URLs intentionally map to `RjContentKind::Playlist` so the desktop UI enumerates
/// their tracks via `playlist_entries`.
pub fn parse_url_summary(url_str: &str) -> Option<RjUrlSummary> {
    let target = parse_target(url_str)?;
    let (content_id, content_type) = match target {
        RjTarget::Song(id) | RjTarget::Podcast(id) => (id, RjContentKind::Audio),
        RjTarget::Video(id) => (id, RjContentKind::Video),
        RjTarget::PodcastShow(id)
        | RjTarget::ShortPodcastShow(id)
        | RjTarget::Album(id)
        | RjTarget::ShortAlbum(id)
        | RjTarget::Mp3Playlist(id)
        | RjTarget::VideoPlaylist(id)
        | RjTarget::AutoPlaylist(id)
        | RjTarget::ShortArtist(id) => (id, RjContentKind::Playlist),
        RjTarget::Artist { name, .. } => (name, RjContentKind::Playlist),
    };
    Some(RjUrlSummary {
        content_id,
        content_type,
    })
}

/// Checks whether a URL points to an HLS playlist strictly by examining its path component
/// (case-insensitive), ignoring query parameters and fragments.
pub(crate) fn is_hls_url(url_str: &str) -> bool {
    if let Ok(parsed) = url::Url::parse(url_str.trim()) {
        return parsed.path().to_ascii_lowercase().ends_with(".m3u8");
    }
    let path = url_str
        .split(['?', '#'])
        .next()
        .unwrap_or(url_str)
        .trim()
        .to_ascii_lowercase();
    path.ends_with(".m3u8")
}

/// Returns the URL path component (without query/fragment) for extension/tier matching.
pub(crate) fn url_path_lower(url_str: &str) -> String {
    if let Ok(parsed) = url::Url::parse(url_str.trim()) {
        return parsed.path().to_ascii_lowercase();
    }
    url_str
        .split(['?', '#'])
        .next()
        .unwrap_or(url_str)
        .trim()
        .to_ascii_lowercase()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Strict UTF-8 percent-decoder matching `decodeURIComponent`: rejects malformed `%`
/// sequences (incomplete escapes or non-hex digits) and invalid UTF-8.
fn percent_decode_strict(input: &str) -> Option<String> {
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
    let decoded = percent_decode_strict(&prepared)?;
    let trimmed = decoded.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return None;
    }
    Some(trimmed.to_string())
}

pub(crate) fn parse_target(url_str: &str) -> Option<RjTarget> {
    let parsed = url::Url::parse(url_str.trim()).ok()?;
    if parsed.scheme() != "http" && parsed.scheme() != "https" {
        return None;
    }
    let host_owned = parsed.host_str()?.to_ascii_lowercase();
    let host = host_owned.strip_suffix('.').unwrap_or(&host_owned);
    if !is_rj_host(host) {
        return None;
    }

    let segments: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() {
        return None;
    }

    let s0 = decode_segment(segments[0], false)?.to_ascii_lowercase();
    let is_short_host = host == "rj.app" || host.ends_with(".rj.app");

    if is_short_host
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
