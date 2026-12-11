//! Nami creator downloader for Instagram, TikTok, Facebook, and X.
//!
//! Uses pure-Python `gallery-dl --Print after:FILE_OK:{_path}` (avoiding `/bin/sh` `--exec`
//! on sandboxed Android) with `yt-dlp` fallback for creator video feeds, reads site cookies
//! from [`crate::login::FileStore`] via ephemeral mode-0600 Netscape files, and imports
//! downloaded items directly into the SQLite [`crate::library::Library`].

use crate::config::Paths;
use crate::ffmpeg;
use crate::library::NewAsset;
use crate::login::{self, CookieFile, FileStore};
use crate::queue::Core;
use crate::tools::Tool;
use crate::util::now_ms;
use anyhow::{anyhow, bail, Context, Result};
use libreget_nami::downloader::{run_tier1, Tier1Hooks};
use libreget_nami::filters::{format_yyyymmdd, parse_date_boundary, Boundary};
use libreget_nami::{
    MediaItem as Tier1MediaItem, ParsedProfile as Tier1Profile, Platform as Tier1Platform,
    SubDir as Tier1SubDir, Tier1RunRequest,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio_util::sync::CancellationToken;

pub const NAMI_PLATFORMS: &[&str] = &["instagram", "tiktok", "facebook", "x"];
pub const GDL_ARCHIVE: &str = "archive_gallery-dl.sqlite3";
pub const YTDLP_ARCHIVE: &str = "archive_yt-dlp.txt";
pub const DEFAULT_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const PHOTO_FILTER: &str =
    "extension in ('jpg','jpeg','png','gif','webp','bmp','jfif','heic','avif','tiff','svg')";
const VIDEO_FILTER: &str =
    "extension in ('mp4','webm','mkv','mov','avi','m4v','flv','wmv','3gp','mpeg','mpg','ts','f4v','mts','m2ts')";

static STORAGE_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profile {
    pub url: String,
    pub username: Option<String>,
    pub platform: String,
    pub added_at: i64,
    pub last_pulled_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatorProbe {
    pub platform: String,
    pub url: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub has_cookies: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub download_id: String,
    pub url: String,
    pub platform: String,
    pub message: String,
    pub files_downloaded: u32,
    pub stage: Option<String>,
    pub stage_index: u32,
    pub stage_total: u32,
    #[serde(default)]
    pub is_log: bool,
}

fn resolve_nami_user_agent(login_store: Option<&FileStore>) -> String {
    if let Some(ua) = login_store.and_then(|s| s.stored_user_agent()) {
        return ua;
    }
    if cfg!(target_os = "android") {
        DEFAULT_UA.to_string()
    } else {
        login::login_user_agent()
    }
}

fn is_windows_chrome_ua(ua: &str) -> bool {
    let lower = ua.to_ascii_lowercase();
    lower.contains("windows") && lower.contains("chrome/") && !lower.contains("edg/")
}

fn emit_log(
    on_progress: &Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    download_id: &str,
    url: &str,
    platform: &str,
    files_downloaded: u32,
    stage: Option<&str>,
    stage_index: u32,
    stage_total: u32,
    message: impl Into<String>,
) {
    on_progress(DownloadProgress {
        download_id: download_id.to_string(),
        url: url.to_string(),
        platform: platform.to_string(),
        message: message.into(),
        files_downloaded,
        stage: stage.map(ToString::to_string),
        stage_index,
        stage_total,
        is_log: true,
    });
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadResult {
    pub success: bool,
    pub message: String,
    pub files_count: u32,
    pub cancelled: bool,
    pub asset_ids: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullItemResult {
    pub success: bool,
    pub profile_url: String,
    pub platform: String,
    pub username: Option<String>,
    pub files_downloaded: u32,
    pub message: String,
    pub early_exited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PullAllSummary {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub total_files_downloaded: u32,
    pub results: Vec<PullItemResult>,
}

#[derive(Debug, Clone)]
pub struct NamiRunOptions {
    pub since: Option<String>,
    pub until: Option<String>,
    pub limit: Option<u32>,
    pub resume: bool,
    pub write_metadata: bool,
}

impl Default for NamiRunOptions {
    fn default() -> Self {
        Self {
            since: None,
            until: None,
            limit: None,
            resume: true,
            write_metadata: false,
        }
    }
}

pub struct GalleryDlArgsOptions<'a> {
    pub dest_dir: &'a Path,
    pub content_type: &'a str,
    pub platform: &'a str,
    pub clean_url: &'a str,
    pub username: &'a str,
    pub cookie_path: Option<&'a Path>,
    pub user_agent: Option<&'a str>,
    pub skip_replies: bool,
    pub abort_after_duplicates: Option<u32>,
    pub since: Option<&'a str>,
    pub until: Option<&'a str>,
    pub limit: Option<u32>,
    pub write_metadata: bool,
}

pub struct YtDlpArgsOptions<'a> {
    pub dest_dir: &'a Path,
    pub platform: &'a str,
    pub clean_url: &'a str,
    pub cookie_path: Option<&'a Path>,
    pub user_agent: Option<&'a str>,
    pub skip_replies: bool,
    pub break_on_existing: bool,
    pub since: Option<&'a str>,
    pub until: Option<&'a str>,
    pub limit: Option<u32>,
    pub write_metadata: bool,
}

pub fn normalize_platform(raw: &str) -> Result<String> {
    let p = raw.trim().to_ascii_lowercase();
    if NAMI_PLATFORMS.contains(&p.as_str()) {
        Ok(p)
    } else if p == "twitter" {
        Ok("x".to_string())
    } else {
        bail!("Unsupported creator platform: {raw}")
    }
}

pub fn platform_display_name(platform: &str) -> String {
    match platform.trim().to_ascii_lowercase().as_str() {
        "instagram" => "Instagram".to_string(),
        "tiktok" => "TikTok".to_string(),
        "facebook" => "Facebook".to_string(),
        "x" | "twitter" => "X".to_string(),
        other => other.to_string(),
    }
}

pub fn parse_shortcut_prefix(raw: &str) -> Option<(&'static str, &str)> {
    let trimmed = raw.trim();
    if trimmed.contains("://") || trimmed.contains('/') {
        return None;
    }
    let (prefix, rest) = trimmed.split_once(':')?;
    let plat = match prefix.trim().to_ascii_lowercase().as_str() {
        "ig" | "instagram" => "instagram",
        "tt" | "tiktok" => "tiktok",
        "fb" | "facebook" => "facebook",
        "x" | "twitter" => "x",
        _ => return None,
    };
    let handle = rest.trim();
    if handle.is_empty() {
        None
    } else {
        Some((plat, handle))
    }
}

pub fn detect_platform(url_or_handle: &str) -> Option<&'static str> {
    if let Some((plat, _)) = parse_shortcut_prefix(url_or_handle) {
        return Some(plat);
    }
    let low = url_or_handle.trim().to_ascii_lowercase();
    let host = if let Some(after_scheme) = low.split("://").nth(1) {
        after_scheme.split('/').next().unwrap_or("")
    } else if low.contains('/') {
        low.split('/').next().unwrap_or("")
    } else {
        return None;
    };
    let host = host.split(':').next().unwrap_or("");
    if host == "instagram.com" || host.ends_with(".instagram.com") {
        Some("instagram")
    } else if host == "tiktok.com" || host.ends_with(".tiktok.com") {
        Some("tiktok")
    } else if host == "facebook.com"
        || host.ends_with(".facebook.com")
        || host == "fb.com"
        || host == "fb.watch"
    {
        Some("facebook")
    } else if host == "x.com"
        || host.ends_with(".x.com")
        || host == "twitter.com"
        || host.ends_with(".twitter.com")
    {
        Some("x")
    } else {
        None
    }
}

pub fn sanitize_path_component(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '.' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.').to_string();
    let lower = trimmed.to_ascii_lowercase();
    const RESERVED: &[&str] = &[
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
        "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    if trimmed.is_empty() || RESERVED.contains(&lower.as_str()) {
        return "unknown_user".to_string();
    }
    trimmed.chars().take(120).collect()
}

pub fn normalize_profile_url(platform: &str, raw_input: &str) -> String {
    let trimmed = raw_input.trim();
    let (resolved_plat, handle_or_url) = parse_shortcut_prefix(trimmed)
        .map(|(p, rest)| (p.to_string(), rest))
        .unwrap_or_else(|| {
            (
                normalize_platform(platform).unwrap_or_else(|_| platform.to_ascii_lowercase()),
                trimmed,
            )
        });
    let plat = resolved_plat;

    if !handle_or_url.contains("://") && !handle_or_url.contains('/') {
        let username = handle_or_url.trim_start_matches('@').to_ascii_lowercase();
        return match plat.as_str() {
            "instagram" => format!("https://www.instagram.com/{username}/"),
            "tiktok" => format!("https://www.tiktok.com/@{username}"),
            "facebook" => format!("https://www.facebook.com/{username}"),
            "x" => format!("https://x.com/{username}"),
            _ => handle_or_url.to_string(),
        };
    }

    let without_scheme = handle_or_url
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let (host_and_path, query_part) = without_scheme
        .split_once(['?', '#'])
        .unwrap_or((without_scheme, ""));

    let mut parts = host_and_path.splitn(2, '/');
    let host = parts.next().unwrap_or("").to_ascii_lowercase();
    let raw_path = parts.next().unwrap_or("").trim_matches('/');

    if plat == "facebook" && raw_path.eq_ignore_ascii_case("profile.php") {
        for pair in query_part.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                if k.eq_ignore_ascii_case("id") && !v.is_empty() {
                    return format!("https://www.facebook.com/profile.php?id={v}");
                }
            }
        }
    }

    if plat == "x" {
        if raw_path.eq_ignore_ascii_case("i/history/likes")
            || raw_path.starts_with("i/history/likes")
        {
            return "https://x.com/i/history/likes".to_string();
        }
        if raw_path.eq_ignore_ascii_case("i/bookmarks") || raw_path.starts_with("i/bookmarks") {
            return "https://x.com/i/bookmarks".to_string();
        }
    }

    let first_seg = raw_path.split('/').next().unwrap_or("").trim();
    match plat.as_str() {
        "instagram" => {
            let clean = first_seg.trim_start_matches('@').to_ascii_lowercase();
            if clean.is_empty() {
                "https://www.instagram.com/".to_string()
            } else {
                format!("https://www.instagram.com/{clean}/")
            }
        }
        "tiktok" => {
            let clean = first_seg.trim_start_matches('@').to_ascii_lowercase();
            if clean.is_empty() {
                "https://www.tiktok.com/".to_string()
            } else {
                format!("https://www.tiktok.com/@{clean}")
            }
        }
        "facebook" => {
            if raw_path.is_empty() {
                "https://www.facebook.com/".to_string()
            } else {
                format!("https://www.facebook.com/{raw_path}")
            }
        }
        "x" => {
            let clean = first_seg.trim_start_matches('@').to_ascii_lowercase();
            if clean.is_empty() {
                "https://x.com/".to_string()
            } else {
                format!("https://x.com/{clean}")
            }
        }
        _ => {
            let canonical_host = host.trim_start_matches("www.");
            if raw_path.is_empty() {
                format!("https://{canonical_host}/")
            } else {
                format!("https://{canonical_host}/{raw_path}")
            }
        }
    }
}

pub fn extract_username(url: &str) -> Option<String> {
    let trimmed = url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.contains("/i/history/likes") {
        return Some("i_history_likes".to_string());
    }
    if trimmed.contains("/i/bookmarks") {
        return Some("i_bookmarks".to_string());
    }

    if trimmed.contains("profile.php") {
        if let Some((_, q)) = trimmed.split_once('?') {
            for pair in q.split('&') {
                if let Some((k, v)) = pair.split_once('=') {
                    if k.eq_ignore_ascii_case("id") && !v.is_empty() {
                        return Some(sanitize_path_component(v));
                    }
                }
            }
        }
    }

    let candidate = if let Some((_, rest)) = trimmed.split_once("://") {
        let mut parts = rest.split('/');
        parts.next()?;
        parts.next()?
    } else {
        trimmed
    };

    let cleaned = candidate.split(['?', '#']).next()?.trim_start_matches('@');
    if cleaned.is_empty() || ["p", "reel", "tv", "stories", "highlights"].contains(&cleaned) {
        return None;
    }
    Some(sanitize_path_component(cleaned))
}

fn profiles_path(data_dir: &Path) -> PathBuf {
    data_dir.join("nami").join("profiles.json")
}

fn atomic_write(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!("json.tmp.{}", now_ms()));
    std::fs::write(&tmp, content)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn read_profiles_map(path: &Path) -> Result<serde_json::Map<String, serde_json::Value>> {
    if !path.is_file() {
        return Ok(serde_json::Map::new());
    }
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    let val: serde_json::Value = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse {}", path.display()))?;
    Ok(val.as_object().cloned().unwrap_or_default())
}

pub fn load_profiles(data_dir: &Path, platform: Option<&str>) -> Result<Vec<Profile>> {
    let _g = STORAGE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = profiles_path(data_dir);
    let map = read_profiles_map(&path)?;
    let mut out = Vec::new();
    let target_platforms: Vec<String> = match platform {
        Some(p) if !p.trim().is_empty() => vec![normalize_platform(p)?],
        _ => NAMI_PLATFORMS.iter().map(|s| s.to_string()).collect(),
    };
    for plat in target_platforms {
        if let Some(arr) = map.get(&plat).and_then(|v| v.as_array()) {
            for item in arr {
                if let Ok(mut p) = serde_json::from_value::<Profile>(item.clone()) {
                    p.platform = plat.clone();
                    out.push(p);
                }
            }
        }
    }
    out.sort_by(|a, b| b.added_at.cmp(&a.added_at).then_with(|| a.url.cmp(&b.url)));
    Ok(out)
}

pub fn save_profile(data_dir: &Path, platform: Option<&str>, raw_input: &str) -> Result<Profile> {
    let raw = raw_input.trim();
    if raw.is_empty() {
        bail!("Creator URL or handle cannot be empty");
    }
    let plat = match platform {
        Some(p) if !p.trim().is_empty() => normalize_platform(p)?,
        _ => detect_platform(raw)
            .map(str::to_string)
            .ok_or_else(|| anyhow!("Please choose a platform or paste a full creator URL"))?,
    };
    let url = normalize_profile_url(&plat, raw);
    let username = extract_username(&url);

    let _g = STORAGE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = profiles_path(data_dir);
    let mut map = read_profiles_map(&path)?;
    let existing = map
        .get(&plat)
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    for entry in &existing {
        let existing_url = entry.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if existing_url == url || normalize_profile_url(&plat, existing_url) == url {
            bail!("Creator profile already saved");
        }
        if let Some(new_user) = &username {
            if let Some(existing_user) = entry.get("username").and_then(|v| v.as_str()) {
                if !existing_user.is_empty() && existing_user.eq_ignore_ascii_case(new_user) {
                    bail!("Creator profile already saved");
                }
            }
        }
    }

    let profile = Profile {
        url,
        username,
        platform: plat.clone(),
        added_at: (now_ms() / 1000) as i64,
        last_pulled_at: None,
    };

    let mut next = existing;
    next.push(serde_json::to_value(&profile)?);
    map.insert(plat, serde_json::Value::Array(next));
    atomic_write(&path, &serde_json::to_string_pretty(&map)?)?;
    Ok(profile)
}

fn collect_removed_usernames(
    arr: &[serde_json::Value],
    plat: &str,
    profile_url: &str,
    normalized_target: &str,
) -> Vec<String> {
    arr.iter()
        .filter_map(|entry| {
            let u = entry.get("url").and_then(|v| v.as_str()).unwrap_or("");
            if u == profile_url || normalize_profile_url(plat, u) == normalized_target {
                entry
                    .get("username")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .or_else(|| extract_username(&normalized_target))
            } else {
                None
            }
        })
        .collect()
}

fn delete_profile_entries(data_dir: &Path, plat: &str, profile_url: &str) -> Result<Vec<String>> {
    let normalized_target = normalize_profile_url(plat, profile_url);
    let _g = STORAGE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = profiles_path(data_dir);
    let mut map = read_profiles_map(&path)?;
    let Some(arr) = map.get_mut(plat).and_then(|v| v.as_array_mut()) else {
        return Ok(Vec::new());
    };
    let removed_users = collect_removed_usernames(arr, plat, profile_url, &normalized_target);
    if removed_users.is_empty() {
        return Ok(Vec::new());
    }
    arr.retain(|entry| {
        let u = entry.get("url").and_then(|v| v.as_str()).unwrap_or("");
        u != profile_url && normalize_profile_url(plat, u) != normalized_target
    });
    atomic_write(&path, &serde_json::to_string_pretty(&map)?)?;
    Ok(removed_users)
}

fn purge_profile_state_dirs(data_dir: &Path, plat: &str, usernames: &[String]) {
    for username in usernames {
        let safe_user = sanitize_path_component(username);
        let state_dir = data_dir
            .join("nami")
            .join("state")
            .join(plat)
            .join(&safe_user);
        if state_dir.exists() {
            let _ = std::fs::remove_dir_all(&state_dir);
        }
    }
}

pub fn delete_profile(data_dir: &Path, platform: &str, profile_url: &str) -> Result<bool> {
    let plat = normalize_platform(platform)?;
    let removed_users = delete_profile_entries(data_dir, &plat, profile_url)?;
    if removed_users.is_empty() {
        return Ok(false);
    }
    purge_profile_state_dirs(data_dir, &plat, &removed_users);
    Ok(true)
}

pub fn delete_profile_and_cleanup(
    paths: &Paths,
    platform: &str,
    profile_url: &str,
) -> Result<bool> {
    let plat = normalize_platform(platform)?;
    let removed_users = delete_profile_entries(&paths.data, &plat, profile_url)?;
    if removed_users.is_empty() {
        return Ok(false);
    }
    purge_profile_state_dirs(&paths.data, &plat, &removed_users);
    let plat_display = platform_display_name(&plat);
    for username in &removed_users {
        let safe_user = sanitize_path_component(username);
        for base in [&paths.pictures, &paths.movies] {
            let dir = base.join("Nami").join(&plat_display).join(&safe_user);
            if dir.exists() {
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }
    Ok(true)
}

pub fn update_profile_last_pulled(data_dir: &Path, platform: &str, profile_url: &str) {
    let Ok(plat) = normalize_platform(platform) else {
        return;
    };
    let normalized_target = normalize_profile_url(&plat, profile_url);
    let _g = STORAGE_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let path = profiles_path(data_dir);
    let Ok(mut map) = read_profiles_map(&path) else {
        return;
    };
    let Some(arr) = map.get_mut(&plat).and_then(|v| v.as_array_mut()) else {
        return;
    };
    let ts = (now_ms() / 1000) as i64;
    let mut changed = false;
    for entry in arr {
        let u = entry.get("url").and_then(|v| v.as_str()).unwrap_or("");
        if u == profile_url || normalize_profile_url(&plat, u) == normalized_target {
            if let Some(obj) = entry.as_object_mut() {
                obj.insert("last_pulled_at".to_string(), serde_json::json!(ts));
                changed = true;
            }
        }
    }
    if changed {
        if let Ok(content) = serde_json::to_string_pretty(&map) {
            if let Err(e) = atomic_write(&path, &content) {
                tracing::warn!("Failed saving Nami profile update {}: {e}", path.display());
            }
        }
    }
}

pub async fn probe_creator(
    http: &reqwest::Client,
    login_store: Option<&FileStore>,
    platform: Option<&str>,
    raw_input: &str,
) -> Result<CreatorProbe> {
    let raw = raw_input.trim();
    if raw.is_empty() {
        bail!("Enter a creator URL or @handle");
    }
    let plat = match platform {
        Some(p) if !p.trim().is_empty() => normalize_platform(p)?,
        _ => detect_platform(raw)
            .map(str::to_string)
            .ok_or_else(|| anyhow!("Please select Instagram, TikTok, Facebook, or X"))?,
    };
    let url = normalize_profile_url(&plat, raw);
    let username = extract_username(&url);
    let has_cookies = login_store
        .map(|s| s.site_cookie_count(&plat) > 0)
        .unwrap_or(false);

    let mut avatar_url = None;
    let mut display_name = None;

    if plat == "facebook" {
        if let Some(ref handle) = username {
            if handle != "unknown_user" {
                avatar_url = Some(format!(
                    "https://graph.facebook.com/{handle}/picture?type=large"
                ));
            }
        }
    }

    if let Ok(resp) = http
        .get(&url)
        .header(reqwest::header::USER_AGENT, DEFAULT_UA)
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(html) = resp.text().await {
                if display_name.is_none() {
                    display_name = extract_meta_content(&html, "og:title");
                }
                if avatar_url.is_none() {
                    avatar_url = extract_meta_content(&html, "og:image");
                }
            }
        }
    }

    Ok(CreatorProbe {
        platform: plat,
        url,
        username,
        display_name,
        avatar_url,
        has_cookies,
    })
}

fn extract_meta_content(html: &str, property: &str) -> Option<String> {
    let marker = format!("property=\"{property}\"");
    let alt_marker = format!("name=\"{property}\"");
    for line in html.split('>') {
        let lower = line.to_ascii_lowercase();
        if lower.contains(&marker) || lower.contains(&alt_marker) {
            if let Some(pos) = lower.find("content=\"") {
                let start = pos + "content=\"".len();
                if let Some(end) = line[start..].find('"') {
                    let val = line[start..start + end].trim();
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
        }
    }
    None
}

fn platform_sleep(platform: &str) -> &'static str {
    match platform.to_ascii_lowercase().as_str() {
        "tiktok" => "0.6-1.2",
        "instagram" => "0.8-1.4",
        "facebook" => "1.5-2.5",
        _ => "0.8-1.5",
    }
}

pub(crate) fn push_gallery_dl_client_headers(args: &mut Vec<String>, effective_ua: &str) {
    args.extend([
        "-o".to_string(),
        format!("user-agent={effective_ua}"),
        "-o".to_string(),
        "cookies-update=false".to_string(),
    ]);
    if is_windows_chrome_ua(effective_ua) {
        args.extend([
            "-o".to_string(),
            "headers.sec-ch-ua=\"Google Chrome\";v=\"131\", \"Chromium\";v=\"131\", \"Not_A Brand\";v=\"24\"".to_string(),
            "-o".to_string(),
            "headers.sec-ch-ua-mobile=?0".to_string(),
            "-o".to_string(),
            "headers.sec-ch-ua-platform=\"Windows\"".to_string(),
        ]);
    } else if effective_ua.to_ascii_lowercase().contains("android") {
        args.extend([
            "-o".to_string(),
            "headers.sec-ch-ua-mobile=?1".to_string(),
            "-o".to_string(),
            "headers.sec-ch-ua-platform=\"Android\"".to_string(),
        ]);
    }
}

pub fn build_gallery_dl_args(opts: &GalleryDlArgsOptions) -> Vec<String> {
    let effective_ua = opts.user_agent.unwrap_or(DEFAULT_UA);
    let mut args = vec![
        "-D".to_string(),
        opts.dest_dir.to_string_lossy().to_string(),
    ];
    push_gallery_dl_client_headers(&mut args, effective_ua);
    args.extend([
        "--download-archive".to_string(),
        opts.dest_dir
            .join(GDL_ARCHIVE)
            .to_string_lossy()
            .to_string(),
        "--retries".to_string(),
        "3".to_string(),
        "--sleep-429".to_string(),
        "10".to_string(),
        "--verbose".to_string(),
        // Pure-Python print postprocessor avoids spawning `/bin/sh` (`--exec`) inside Android sandboxes.
        "--Print".to_string(),
        "after:FILE_OK:{_path}".to_string(),
    ]);

    if let Some(threshold) = opts.abort_after_duplicates {
        if threshold > 0 {
            args.push("--abort".to_string());
            args.push(threshold.to_string());
        }
    }

    if let Some(since_ts) = parse_date_boundary(opts.since, Boundary::Since) {
        args.push("--date-after".to_string());
        args.push(since_ts.to_string());
    }

    if let Some(until_ts) = parse_date_boundary(opts.until, Boundary::Until) {
        args.push("--date-before".to_string());
        args.push(until_ts.to_string());
    }

    if let Some(limit) = opts.limit.filter(|&l| l > 0) {
        args.push("--range".to_string());
        args.push(format!("1-{limit}"));
    }

    if opts.write_metadata {
        args.push("--write-metadata".to_string());
    }

    let sleep_delay = platform_sleep(opts.platform);
    let mut target_url = opts.clean_url.to_string();

    match opts.content_type {
        "photos" => {
            args.push("--filter".to_string());
            args.push(PHOTO_FILTER.to_string());
            if opts.platform.eq_ignore_ascii_case("tiktok") {
                args.push("-o".to_string());
                args.push("videos=false".to_string());
                args.push("-o".to_string());
                args.push("audio=false".to_string());
            } else if opts.platform.eq_ignore_ascii_case("instagram") {
                args.push("-o".to_string());
                args.push("videos=false".to_string());
                args.push("-o".to_string());
                args.push("include=posts,reels".to_string());
            }
            args.push("--sleep-request".to_string());
            args.push(sleep_delay.to_string());
        }
        "videos" => {
            args.push("--filter".to_string());
            args.push(VIDEO_FILTER.to_string());
            if opts.platform.eq_ignore_ascii_case("instagram") {
                args.push("-o".to_string());
                args.push("include=posts,reels".to_string());
            } else if opts.platform.eq_ignore_ascii_case("tiktok") {
                args.push("-o".to_string());
                args.push("format=best".to_string());
            }
            args.push("--sleep-request".to_string());
            args.push(sleep_delay.to_string());
        }
        "stories" => {
            if opts.platform.eq_ignore_ascii_case("instagram") {
                args.push("-o".to_string());
                args.push("include=stories".to_string());
                args.push("--sleep-request".to_string());
                args.push("2.0-3.0".to_string());
                if !opts.username.is_empty() && opts.username != "unknown_user" {
                    target_url = format!("https://www.instagram.com/stories/{}/", opts.username);
                }
            }
        }
        "highlights" => {
            if opts.platform.eq_ignore_ascii_case("instagram") {
                args.push("-o".to_string());
                args.push("include=highlights".to_string());
                args.push("--sleep-request".to_string());
                args.push("2.0-3.0".to_string());
                if !opts.username.is_empty() && opts.username != "unknown_user" {
                    target_url = format!("https://www.instagram.com/{}/highlights/", opts.username);
                }
            }
        }
        _ => {
            if opts.platform.eq_ignore_ascii_case("tiktok") {
                args.push("-o".to_string());
                args.push("format=best".to_string());
            }
            args.push("--sleep-request".to_string());
            args.push(sleep_delay.to_string());
        }
    }

    if let Some(cookie_path) = opts.cookie_path {
        args.push("--cookies".to_string());
        args.push(cookie_path.to_string_lossy().to_string());
    }

    if opts.platform.eq_ignore_ascii_case("x") && opts.skip_replies {
        args.push("--filter".to_string());
        args.push("not reply or in_reply_to_user_id == user_id".to_string());
    }

    args.push("--".to_string());
    args.push(target_url);
    args
}

pub fn build_yt_dlp_args(opts: &YtDlpArgsOptions) -> Vec<String> {
    let out_template = opts
        .dest_dir
        .join("%(title).150B [%(id)s].%(ext)s")
        .to_string_lossy()
        .to_string();
    let mut args = vec![
        "-o".to_string(),
        out_template,
        "--windows-filenames".to_string(),
        "--newline".to_string(),
        "--ignore-errors".to_string(),
        "--no-overwrites".to_string(),
        "--user-agent".to_string(),
        opts.user_agent.unwrap_or(DEFAULT_UA).to_string(),
        "--download-archive".to_string(),
        opts.dest_dir
            .join(YTDLP_ARCHIVE)
            .to_string_lossy()
            .to_string(),
        "--concurrent-fragments".to_string(),
        "4".to_string(),
        "--retries".to_string(),
        "3".to_string(),
        "--fragment-retries".to_string(),
        "5".to_string(),
        "--print".to_string(),
        "after_move:FILE_OK:%(filepath)s".to_string(),
    ];

    if opts.break_on_existing {
        args.push("--break-on-existing".to_string());
    }

    if let Some(since_ts) = parse_date_boundary(opts.since, Boundary::Since) {
        args.push("--dateafter".to_string());
        args.push(format_yyyymmdd(since_ts));
    }

    if let Some(until_ts) = parse_date_boundary(opts.until, Boundary::Until) {
        args.push("--datebefore".to_string());
        args.push(format_yyyymmdd(until_ts));
    }

    if let Some(limit) = opts.limit.filter(|&l| l > 0) {
        args.push("--max-downloads".to_string());
        args.push(limit.to_string());
    }

    if opts.write_metadata {
        args.push("--write-info-json".to_string());
        args.push("--write-description".to_string());
    }

    let plat_lower = opts.platform.to_ascii_lowercase();
    if plat_lower == "tiktok" {
        args.push("--sleep-requests".to_string());
        args.push("0.75".to_string());
        args.push("--sleep-interval".to_string());
        args.push("2".to_string());
        args.push("--max-sleep-interval".to_string());
        args.push("4".to_string());
        args.push("--retry-sleep".to_string());
        args.push("429:exp=5:30".to_string());
    } else if plat_lower == "instagram" {
        args.push("--sleep-requests".to_string());
        args.push("2".to_string());
        args.push("--sleep-interval".to_string());
        args.push("3".to_string());
        args.push("--max-sleep-interval".to_string());
        args.push("6".to_string());
        args.push("--retry-sleep".to_string());
        args.push("429:exp=10:60".to_string());
    } else {
        args.push("--sleep-requests".to_string());
        args.push("1".to_string());
        args.push("--retry-sleep".to_string());
        args.push("429:exp=5:30".to_string());
    }

    if let Some(cookie_path) = opts.cookie_path {
        args.push("--cookies".to_string());
        args.push(cookie_path.to_string_lossy().to_string());
    }

    if plat_lower == "x" && opts.skip_replies {
        args.push("--match-filter".to_string());
        args.push("!in_reply_to_status_id".to_string());
    }

    args.push("--".to_string());
    args.push(opts.clean_url.to_string());
    args
}

pub fn sync_cross_engine_archives(dest_dir: &Path, platform: &str) {
    let ytdlp_path = dest_dir.join(YTDLP_ARCHIVE);
    let text_path = dest_dir.join("archive.txt");
    let extractor = match platform.trim().to_ascii_lowercase().as_str() {
        "x" | "twitter" => "twitter",
        "instagram" => "instagram",
        "tiktok" => "tiktok",
        "facebook" => "facebook",
        _ => "generic",
    };
    let mut existing_lines = Vec::new();
    let mut ids = std::collections::BTreeSet::new();
    if let Ok(content) = std::fs::read_to_string(&ytdlp_path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            existing_lines.push(line.to_string());
            if !trimmed.starts_with('#') {
                if let Some(id) = trimmed.split_whitespace().last() {
                    ids.insert(id.to_string());
                }
            }
        }
    }
    if let Ok(content) = std::fs::read_to_string(&text_path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                if let Some(id) = trimmed.split_whitespace().last() {
                    if ids.insert(id.to_string()) {
                        existing_lines.push(format!("{extractor} {id}"));
                    }
                }
            }
        }
    }
    if !ids.is_empty() {
        let yt_out = existing_lines.join("\n") + "\n";
        let txt_out: String = ids.into_iter().map(|id| format!("{id}\n")).collect();
        if let Err(e) = std::fs::write(&ytdlp_path, &yt_out) {
            tracing::warn!("Failed updating Nami archive {}: {e}", ytdlp_path.display());
        }
        if let Err(e) = std::fs::write(&text_path, &txt_out) {
            tracing::warn!("Failed updating Nami index {}: {e}", text_path.display());
        }
    }
}

pub async fn import_downloaded_file_with_caption(
    core: &Core,
    path: &Path,
    page_url: &str,
    platform: &str,
    uploader: &str,
    caption: Option<&str>,
) -> Result<(i64, Option<String>)> {
    import_downloaded_file_with_details(core, path, None, page_url, platform, uploader, caption)
        .await
}

#[allow(clippy::too_many_arguments)]
async fn import_downloaded_file_inner(
    core: &Core,
    path: &Path,
    item_url: Option<&str>,
    page_url: &str,
    platform: &str,
    uploader: &str,
    caption: Option<&str>,
    emit_library_event: bool,
) -> Result<(i64, Option<String>)> {
    let tools = core.toolbox();
    let probe = ffmpeg::probe(&tools, path).await.ok();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let kind = probe
        .as_ref()
        .map(|p| p.kind.clone())
        .filter(|k| !k.is_empty())
        .unwrap_or_else(|| crate::detect::media_kind_of_ext(&ext).to_string());
    let format = probe
        .as_ref()
        .map(|p| p.format.clone())
        .filter(|f| !f.is_empty())
        .unwrap_or_else(|| ext.to_ascii_uppercase());
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let duration = probe.as_ref().and_then(|p| p.duration);
    let width = probe.as_ref().and_then(|p| p.width);
    let height = probe.as_ref().and_then(|p| p.height);

    let thumb = if matches!(kind.as_str(), "video" | "image") {
        let target = core.paths.thumbs.join(format!("nami-{}.jpg", now_ms()));
        ffmpeg::thumbnail(&tools, path, &kind, duration, &target)
            .await
            .ok()
            .map(|_| target)
    } else {
        None
    };
    let thumb_str = thumb.as_ref().map(|p| p.to_string_lossy().to_string());
    let title = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    let asset = NewAsset {
        kind,
        title,
        description: caption.unwrap_or("").to_string(),
        source_url: item_url.unwrap_or(page_url).to_string(),
        page_url: page_url.to_string(),
        site: platform_display_name(platform),
        uploader: uploader.to_string(),
        path: path.to_path_buf(),
        format,
        width,
        height,
        duration,
        size,
        thumb,
        tags: vec!["nami".to_string(), platform.to_ascii_lowercase()],
        parent_id: None,
        live: false,
        clip: false,
    };
    let id = core.lib.add(&asset)?;
    crate::categorize::on_added(core, id);
    if emit_library_event {
        core.emit_library();
    }
    Ok((id, thumb_str))
}

pub async fn import_downloaded_file_with_details(
    core: &Core,
    path: &Path,
    item_url: Option<&str>,
    page_url: &str,
    platform: &str,
    uploader: &str,
    caption: Option<&str>,
) -> Result<(i64, Option<String>)> {
    import_downloaded_file_inner(
        core, path, item_url, page_url, platform, uploader, caption, true,
    )
    .await
}

pub async fn import_downloaded_file(
    core: &Core,
    path: &Path,
    page_url: &str,
    platform: &str,
    uploader: &str,
) -> Result<(i64, Option<String>)> {
    import_downloaded_file_with_caption(core, path, page_url, platform, uploader, None).await
}

fn prepare_cookie_file(
    core: &Core,
    login_store: Option<&FileStore>,
    platform: &str,
) -> Option<CookieFile> {
    let store = login_store?;
    let cookies = store.site_cookies(platform);
    if cookies.is_empty() {
        return None;
    }
    match CookieFile::write(&login::auth_dir(&core.paths), &cookies) {
        Ok(file) => Some(file),
        Err(e) => {
            tracing::warn!("Failed writing Nami cookie file for {platform}: {e}");
            None
        }
    }
}

struct AndroidTier1Hooks {
    core: Core,
    download_id: String,
    page_url: String,
    platform: String,
    username: String,
    base_count: u32,
    stage_index: u32,
    stage_total: u32,
    asset_ids: Arc<Mutex<Vec<i64>>>,
    cancel: CancellationToken,
    on_progress: Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    on_file: Arc<dyn Fn(i64, Option<String>) + Send + Sync>,
}

impl Tier1Hooks for AndroidTier1Hooks {
    fn on_progress(&self, ev: libreget_nami::ProgressEvent) {
        if self.cancel.is_cancelled() {
            return;
        }
        (self.on_progress)(DownloadProgress {
            download_id: self.download_id.clone(),
            url: self.page_url.clone(),
            platform: self.platform.clone(),
            message: ev.message,
            files_downloaded: self.base_count + ev.downloaded,
            stage: Some(ev.stage),
            stage_index: self.stage_index,
            stage_total: self.stage_total,
            is_log: false,
        });
    }

    fn is_duplicate(&self, item: &Tier1MediaItem) -> bool {
        self.core
            .lib
            .find_by_url(&item.url, false)
            .ok()
            .flatten()
            .is_some()
    }

    fn on_file_saved(
        &self,
        item: &Tier1MediaItem,
        path: &Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        let path = path.to_path_buf();
        let caption = item.caption.clone();
        let item_url = item.url.clone();
        Box::pin(async move {
            if self.cancel.is_cancelled() {
                return;
            }
            let imported = tokio::select! {
                biased;
                _ = self.cancel.cancelled() => return,
                res = import_downloaded_file_inner(
                    &self.core,
                    &path,
                    Some(item_url.as_str()),
                    &self.page_url,
                    &self.platform,
                    &self.username,
                    caption.as_deref(),
                    false,
                ) => res,
            };
            if let Ok((asset_id, thumb)) = imported {
                self.asset_ids
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .push(asset_id);
                if !self.cancel.is_cancelled() {
                    (self.on_file)(asset_id, thumb);
                }
            }
        })
    }
}

pub fn summarize_download_outcome(
    total_files: u32,
    failures: &[String],
    asset_ids: Vec<i64>,
) -> DownloadResult {
    if !failures.is_empty() {
        let joined = failures.join("; ");
        let msg = if total_files > 0 {
            format!("Downloaded {total_files} items, failed stages: {joined}")
        } else {
            failures.join("\n")
        };
        DownloadResult {
            success: false,
            message: msg,
            files_count: total_files,
            cancelled: false,
            asset_ids,
        }
    } else {
        DownloadResult {
            success: true,
            message: if total_files == 0 {
                "Up to date — no new items found".to_string()
            } else {
                format!("Downloaded {total_files} items")
            },
            files_count: total_files,
            cancelled: false,
            asset_ids,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn run_download(
    core: &Core,
    login_store: Option<&FileStore>,
    download_id: &str,
    url: &str,
    platform_hint: Option<&str>,
    content_type: &str,
    skip_replies: bool,
    early_exit_threshold: Option<u32>,
    cancel: CancellationToken,
    on_progress: Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    on_file: Arc<dyn Fn(i64, Option<String>) + Send + Sync>,
) -> Result<DownloadResult> {
    run_download_with_options(
        core,
        login_store,
        download_id,
        url,
        platform_hint,
        content_type,
        skip_replies,
        early_exit_threshold,
        &NamiRunOptions::default(),
        cancel,
        on_progress,
        on_file,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn run_download_with_options(
    core: &Core,
    login_store: Option<&FileStore>,
    download_id: &str,
    url: &str,
    platform_hint: Option<&str>,
    content_type: &str,
    skip_replies: bool,
    early_exit_threshold: Option<u32>,
    options: &NamiRunOptions,
    cancel: CancellationToken,
    on_progress: Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    on_file: Arc<dyn Fn(i64, Option<String>) + Send + Sync>,
) -> Result<DownloadResult> {
    let raw_url = url.trim();
    if raw_url.is_empty() {
        bail!("Creator URL cannot be empty");
    }
    let plat = match platform_hint {
        Some(p) if !p.trim().is_empty() => normalize_platform(p)?,
        _ => detect_platform(raw_url)
            .map(str::to_string)
            .ok_or_else(|| anyhow!("Unsupported creator URL: {raw_url}"))?,
    };
    let clean_url = normalize_profile_url(&plat, raw_url);
    let username = extract_username(&clean_url).unwrap_or_else(|| "unknown_user".to_string());
    let tools = core.toolbox();

    let cookie_file = prepare_cookie_file(core, login_store, &plat);
    let cookie_path = cookie_file.as_ref().map(|f| f.path());
    let ua = resolve_nami_user_agent(login_store);
    let has_cookies = cookie_path.is_some();

    let since_ts = parse_date_boundary(options.since.as_deref(), Boundary::Since);
    let until_ts = parse_date_boundary(options.until.as_deref(), Boundary::Until);

    let state_base = core
        .paths
        .data
        .join("nami")
        .join("state")
        .join(&plat)
        .join(sanitize_path_component(&username));
    let _ = std::fs::create_dir_all(&state_base);

    let plat_display = platform_display_name(&plat);
    let safe_user = sanitize_path_component(&username);
    let photos_dir = core
        .paths
        .pictures
        .join("Nami")
        .join(&plat_display)
        .join(&safe_user)
        .join("photos");
    let videos_dir = core
        .paths
        .movies
        .join("Nami")
        .join(&plat_display)
        .join(&safe_user)
        .join("videos");

    let mut total_files = 0u32;
    let mut asset_ids = Vec::new();
    let mut failures = Vec::new();
    let mut tier1_handled_all = false;
    let mut tier1_explicit_auth = false;

    if let Some(t1_plat) = Tier1Platform::parse(&plat) {
        let mut t1_stages = match content_type.to_ascii_lowercase().as_str() {
            "photos" => vec![Tier1SubDir::Photos],
            "videos" => vec![Tier1SubDir::Videos],
            "stories" => vec![Tier1SubDir::Stories],
            "highlights" => vec![Tier1SubDir::Highlights],
            _ => vec![Tier1SubDir::All],
        };
        if plat == "instagram" && has_cookies && content_type.eq_ignore_ascii_case("all") {
            t1_stages.push(Tier1SubDir::Stories);
            t1_stages.push(Tier1SubDir::Highlights);
        }

        let http_client = core.http();
        let stage_total = t1_stages.len() as u32;
        let mut t1_all_clean = true;

        for (idx, sub_dir) in t1_stages.iter().enumerate() {
            if cancel.is_cancelled() {
                return Ok(DownloadResult {
                    success: false,
                    message: "Download cancelled".to_string(),
                    files_count: total_files,
                    cancelled: true,
                    asset_ids,
                });
            }
            let remaining_limit = options.limit.map(|lim| lim.saturating_sub(total_files));
            if remaining_limit == Some(0) {
                break;
            }

            let (p_dir, v_dir) = match sub_dir {
                Tier1SubDir::Stories | Tier1SubDir::Highlights => {
                    let sub_dir_path = core
                        .paths
                        .movies
                        .join("Nami")
                        .join(&plat_display)
                        .join(&safe_user)
                        .join(match sub_dir {
                            Tier1SubDir::Stories => "stories",
                            Tier1SubDir::Highlights => "highlights",
                            _ => "videos",
                        });
                    (sub_dir_path.clone(), sub_dir_path)
                }
                _ => (photos_dir.clone(), videos_dir.clone()),
            };
            let stage_state_dir = state_base.join(match sub_dir {
                Tier1SubDir::All => "all",
                Tier1SubDir::Photos => "photos",
                Tier1SubDir::Videos => "videos",
                Tier1SubDir::Stories => "stories",
                Tier1SubDir::Highlights => "highlights",
            });
            let imported_stage_ids = Arc::new(Mutex::new(Vec::new()));
            let hooks = Arc::new(AndroidTier1Hooks {
                core: core.clone(),
                download_id: download_id.to_string(),
                page_url: clean_url.clone(),
                platform: plat.clone(),
                username: username.clone(),
                base_count: total_files,
                stage_index: (idx + 1) as u32,
                stage_total,
                asset_ids: imported_stage_ids.clone(),
                cancel: cancel.clone(),
                on_progress: on_progress.clone(),
                on_file: on_file.clone(),
            });

            let req = Tier1RunRequest {
                profile: Tier1Profile {
                    platform: t1_plat,
                    username: username.clone(),
                    clean_url: clean_url.clone(),
                },
                sub_dir: *sub_dir,
                photo_dest_dir: p_dir.clone(),
                video_dest_dir: v_dir.clone(),
                archive_dir: stage_state_dir.clone(),
                checkpoint_dir: stage_state_dir,
                cookie_path: cookie_path.map(Path::to_path_buf),
                since: since_ts,
                until: until_ts,
                limit: remaining_limit,
                early_exit_threshold,
                skip_replies,
                resume: options.resume,
                write_metadata: options.write_metadata,
                skip_sleep: false,
                user_agent: Some(ua.clone()),
            };

            let t1_outcome = run_tier1(http_client.clone(), &req, hooks, &cancel).await;
            total_files += t1_outcome.downloaded;
            asset_ids.extend(
                imported_stage_ids
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .drain(..),
            );

            if t1_outcome.cancelled {
                return Ok(DownloadResult {
                    success: false,
                    message: "Download cancelled".to_string(),
                    files_count: total_files,
                    cancelled: true,
                    asset_ids,
                });
            }
            if let Some(auth_err) = t1_outcome.auth_error {
                tier1_explicit_auth = true;
                t1_all_clean = false;
                emit_log(
                    &on_progress,
                    download_id,
                    &clean_url,
                    &plat,
                    total_files,
                    Some(sub_dir.stage_label()),
                    (idx + 1) as u32,
                    stage_total,
                    format!("Tier-1 auth blocked: {auth_err}"),
                );
                failures.push(format!("{}: {auth_err}", sub_dir.stage_label()));
                continue;
            }
            if !t1_outcome.completed_cleanly
                && t1_outcome.downloaded == 0
                && t1_outcome.skipped == 0
            {
                t1_all_clean = false;
                if let Some(err) = t1_outcome.error {
                    emit_log(
                        &on_progress,
                        download_id,
                        &clean_url,
                        &plat,
                        total_files,
                        Some(sub_dir.stage_label()),
                        (idx + 1) as u32,
                        stage_total,
                        format!(
                            "Tier-1 failed ({}): {err}; switching to gallery-dl fallback",
                            sub_dir.stage_label()
                        ),
                    );
                    failures.push(format!("Tier 1 ({}): {err}", sub_dir.stage_label()));
                } else {
                    emit_log(
                        &on_progress,
                        download_id,
                        &clean_url,
                        &plat,
                        total_files,
                        Some(sub_dir.stage_label()),
                        (idx + 1) as u32,
                        stage_total,
                        format!(
                            "Tier-1 {} yielded 0 items; trying gallery-dl fallback",
                            sub_dir.stage_label()
                        ),
                    );
                }
            }
        }

        if t1_all_clean && failures.is_empty() {
            tier1_handled_all = true;
        }
    }

    if tier1_handled_all || tier1_explicit_auth {
        if !tier1_handled_all {
            return Ok(summarize_download_outcome(
                total_files,
                &failures,
                asset_ids,
            ));
        }
        update_profile_last_pulled(&core.paths.data, &plat, &clean_url);
        return Ok(summarize_download_outcome(
            total_files,
            &failures,
            asset_ids,
        ));
    }

    if !tools.has(Tool::GalleryDl) && !tools.has(Tool::YtDlp) {
        if failures.is_empty() {
            bail!("Download engine is not ready yet");
        }
        return Ok(summarize_download_outcome(
            total_files,
            &failures,
            asset_ids,
        ));
    }

    failures.clear();
    let mut stages: Vec<&str> = match content_type.to_ascii_lowercase().as_str() {
        "photos" => vec!["photos"],
        "videos" => vec!["videos"],
        "stories" => vec!["stories"],
        "highlights" => vec!["highlights"],
        _ => vec!["photos", "videos"],
    };
    if plat == "instagram" && has_cookies && content_type.eq_ignore_ascii_case("all") {
        stages.push("stories");
        stages.push("highlights");
    }

    let stage_total = stages.len() as u32;

    for (idx, stage) in stages.iter().enumerate() {
        if cancel.is_cancelled() {
            return Ok(DownloadResult {
                success: false,
                message: "Download cancelled".to_string(),
                files_count: total_files,
                cancelled: true,
                asset_ids,
            });
        }
        let remaining_limit = options.limit.map(|lim| lim.saturating_sub(total_files));
        if remaining_limit == Some(0) {
            break;
        }

        let output_root = if *stage == "photos" {
            &core.paths.pictures
        } else {
            &core.paths.movies
        };
        let dest_dir = output_root
            .join("Nami")
            .join(sanitize_path_component(&plat_display))
            .join(&safe_user)
            .join(stage);
        std::fs::create_dir_all(&dest_dir)?;

        let stage_label = match *stage {
            "photos" => "Photos",
            "videos" => "Videos",
            "stories" => "Stories",
            "highlights" => "Highlights",
            _ => "Media",
        };
        let stage_index = (idx + 1) as u32;

        let mut stage_count = 0u32;
        if tools.has(Tool::GalleryDl) {
            on_progress(DownloadProgress {
                download_id: download_id.to_string(),
                url: clean_url.clone(),
                platform: plat.clone(),
                message: format!("Starting {stage_label}..."),
                files_downloaded: total_files,
                stage: Some(stage_label.to_string()),
                stage_index,
                stage_total,
                is_log: false,
            });
            let args = build_gallery_dl_args(&GalleryDlArgsOptions {
                dest_dir: &dest_dir,
                content_type: stage,
                platform: &plat,
                clean_url: &clean_url,
                username: &username,
                cookie_path,
                user_agent: Some(&ua),
                skip_replies,
                abort_after_duplicates: early_exit_threshold,
                since: options.since.as_deref(),
                until: options.until.as_deref(),
                limit: remaining_limit,
                write_metadata: options.write_metadata,
            });
            match run_tool_stage(
                core,
                Tool::GalleryDl,
                &args,
                &dest_dir,
                &clean_url,
                &plat,
                &username,
                download_id,
                total_files,
                stage_label,
                stage_index,
                stage_total,
                &cancel,
                &on_progress,
                &on_file,
            )
            .await
            {
                Ok(res) => {
                    stage_count += res.files_count;
                    asset_ids.extend(res.asset_ids);
                    if res.cancelled || cancel.is_cancelled() {
                        return Ok(DownloadResult {
                            success: false,
                            message: "Download cancelled".to_string(),
                            files_count: total_files + stage_count,
                            cancelled: true,
                            asset_ids,
                        });
                    }
                    if !res.success {
                        failures.push(format!("{stage}: {}", res.message));
                    }
                }
                Err(e) => failures.push(format!("{stage}: {e:#}")),
            }
            sync_cross_engine_archives(&dest_dir, &plat);
        }

        let after_gdl_limit = options
            .limit
            .map(|lim| lim.saturating_sub(total_files + stage_count));
        if *stage == "videos"
            && stage_count == 0
            && after_gdl_limit != Some(0)
            && !cancel.is_cancelled()
            && tools.has(Tool::YtDlp)
        {
            on_progress(DownloadProgress {
                download_id: download_id.to_string(),
                url: clean_url.clone(),
                platform: plat.clone(),
                message: "Checking videos...".to_string(),
                files_downloaded: total_files,
                stage: Some(stage_label.to_string()),
                stage_index,
                stage_total,
                is_log: false,
            });
            let args = build_yt_dlp_args(&YtDlpArgsOptions {
                dest_dir: &dest_dir,
                platform: &plat,
                clean_url: &clean_url,
                cookie_path,
                user_agent: Some(&ua),
                skip_replies,
                break_on_existing: early_exit_threshold.is_some_and(|n| n > 0),
                since: options.since.as_deref(),
                until: options.until.as_deref(),
                limit: after_gdl_limit,
                write_metadata: options.write_metadata,
            });
            match run_tool_stage(
                core,
                Tool::YtDlp,
                &args,
                &dest_dir,
                &clean_url,
                &plat,
                &username,
                download_id,
                total_files,
                stage_label,
                stage_index,
                stage_total,
                &cancel,
                &on_progress,
                &on_file,
            )
            .await
            {
                Ok(res) => {
                    stage_count += res.files_count;
                    asset_ids.extend(res.asset_ids);
                    if res.cancelled || cancel.is_cancelled() {
                        return Ok(DownloadResult {
                            success: false,
                            message: "Download cancelled".to_string(),
                            files_count: total_files + stage_count,
                            cancelled: true,
                            asset_ids,
                        });
                    }
                    if !res.success && stage_count == 0 {
                        failures.push(format!("{stage} (yt-dlp): {}", res.message));
                    }
                }
                Err(e) => failures.push(format!("{stage} (yt-dlp): {e:#}")),
            }
            sync_cross_engine_archives(&dest_dir, &plat);
        }

        total_files += stage_count;
    }

    if cancel.is_cancelled() {
        return Ok(DownloadResult {
            success: false,
            message: "Download cancelled".to_string(),
            files_count: total_files,
            cancelled: true,
            asset_ids,
        });
    }

    update_profile_last_pulled(&core.paths.data, &plat, &clean_url);
    Ok(summarize_download_outcome(
        total_files,
        &failures,
        asset_ids,
    ))
}

#[allow(clippy::too_many_arguments)]
async fn run_tool_stage(
    core: &Core,
    tool: Tool,
    args: &[String],
    dest_dir: &Path,
    page_url: &str,
    platform: &str,
    uploader: &str,
    download_id: &str,
    base_count: u32,
    stage_label: &str,
    stage_index: u32,
    stage_total: u32,
    cancel: &CancellationToken,
    on_progress: &Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    on_file: &Arc<dyn Fn(i64, Option<String>) + Send + Sync>,
) -> Result<DownloadResult> {
    let mut cmd = core.toolbox().command(tool)?;
    cmd.args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.as_std_mut().process_group(0);
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to launch {}", tool.exe()))?;
    let child_pid = child.id();
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");

    let count = Arc::new(AtomicU32::new(0));
    let imported_ids = Arc::new(Mutex::new(Vec::new()));
    let stderr_tail = Arc::new(Mutex::new(VecDeque::<String>::with_capacity(24)));

    let core_out = core.clone();
    let dest_out = dest_dir.to_path_buf();
    let page_out = page_url.to_string();
    let plat_out = platform.to_string();
    let user_out = uploader.to_string();
    let id_out = download_id.to_string();
    let stage_out = stage_label.to_string();
    let count_out = count.clone();
    let ids_out = imported_ids.clone();
    let progress_out = on_progress.clone();
    let file_out = on_file.clone();
    let cancel_out = cancel.clone();

    let out_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        loop {
            let line = tokio::select! {
                biased;
                _ = cancel_out.cancelled() => break,
                res = lines.next_line() => match res {
                    Ok(Some(l)) => l,
                    _ => break,
                },
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let extracted = trimmed
                .find("FILE_OK:")
                .map(|p| trimmed[p + "FILE_OK:".len()..].trim().to_string())
                .or_else(|| {
                    if trimmed.contains("[download]") && trimmed.contains("Destination:") {
                        trimmed
                            .find("Destination:")
                            .map(|p| trimmed[p + "Destination:".len()..].trim().to_string())
                    } else {
                        None
                    }
                });

            if let Some(raw_path) = extracted {
                if cancel_out.is_cancelled() {
                    break;
                }
                let resolved = resolve_downloaded_path(&dest_out, &raw_path);
                if resolved.is_file() {
                    let cur = count_out.fetch_add(1, Ordering::SeqCst) + 1;
                    let imported = tokio::select! {
                        biased;
                        _ = cancel_out.cancelled() => break,
                        res = import_downloaded_file_inner(
                            &core_out,
                            &resolved,
                            None,
                            &page_out,
                            &plat_out,
                            &user_out,
                            None,
                            false,
                        ) => res,
                    };
                    if let Ok((asset_id, thumb)) = imported {
                        ids_out
                            .lock()
                            .unwrap_or_else(|p| p.into_inner())
                            .push(asset_id);
                        if !cancel_out.is_cancelled() {
                            file_out(asset_id, thumb);
                        }
                    }
                    if cancel_out.is_cancelled() {
                        break;
                    }
                    let short = resolved
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&raw_path);
                    progress_out(DownloadProgress {
                        download_id: id_out.clone(),
                        url: page_out.clone(),
                        platform: plat_out.clone(),
                        message: format!("Downloaded: {short}"),
                        files_downloaded: base_count + cur,
                        stage: Some(stage_out.clone()),
                        stage_index,
                        stage_total,
                        is_log: false,
                    });
                }
            } else {
                if is_redundant_tool_path_line(trimmed, &dest_out) {
                    continue;
                }
                let cur = count_out.load(Ordering::SeqCst);
                progress_out(DownloadProgress {
                    download_id: id_out.clone(),
                    url: page_out.clone(),
                    platform: plat_out.clone(),
                    message: trimmed.to_string(),
                    files_downloaded: base_count + cur,
                    stage: Some(stage_out.clone()),
                    stage_index,
                    stage_total,
                    is_log: true,
                });
            }
        }
    });

    let id_err = download_id.to_string();
    let page_err = page_url.to_string();
    let plat_err = platform.to_string();
    let stage_err = stage_label.to_string();
    let count_err = count.clone();
    let tail_err = stderr_tail.clone();
    let progress_err = on_progress.clone();
    let cancel_err = cancel.clone();

    let err_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        loop {
            let line = tokio::select! {
                biased;
                _ = cancel_err.cancelled() => break,
                res = lines.next_line() => match res {
                    Ok(Some(l)) => l,
                    _ => break,
                },
            };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            {
                let mut g = tail_err.lock().unwrap_or_else(|p| p.into_inner());
                if g.len() >= 24 {
                    g.pop_front();
                }
                g.push_back(trimmed.to_string());
            }
            let lower = trimmed.to_ascii_lowercase();
            let is_debug = lower.starts_with("[debug]") || lower.contains("][debug]");
            if !cancel_err.is_cancelled() && !is_debug {
                let cur = count_err.load(Ordering::SeqCst);
                let is_noisy = lower.contains("sleeping") || lower.contains("[info]");
                progress_err(DownloadProgress {
                    download_id: id_err.clone(),
                    url: page_err.clone(),
                    platform: plat_err.clone(),
                    message: trimmed.to_string(),
                    files_downloaded: base_count + cur,
                    stage: Some(stage_err.clone()),
                    stage_index,
                    stage_total,
                    is_log: is_noisy,
                });
            }
        }
    });

    let status = tokio::select! {
        biased;
        _ = cancel.cancelled() => {
            if let Some(pid) = child_pid {
                #[cfg(unix)]
                crate::tools::kill_process_group(pid);
                crate::tools::kill_tree(pid);
            }
            let _ = child.start_kill();
            out_task.abort();
            err_task.abort();
            let dest_clean = dest_dir.to_path_buf();
            tokio::spawn(async move {
                let _ = child.wait().await;
                cleanup_partial_files(&dest_clean);
            });
            let ids = imported_ids.lock().unwrap_or_else(|p| p.into_inner()).clone();
            return Ok(DownloadResult {
                success: false,
                message: "Download cancelled".to_string(),
                files_count: count.load(Ordering::SeqCst),
                cancelled: true,
                asset_ids: ids,
            });
        }
        st = child.wait() => st?,
    };

    let _ = out_task.await;
    let _ = err_task.await;
    let total = count.load(Ordering::SeqCst);
    let ids = imported_ids
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .clone();
    let tail = stderr_tail
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");

    if status.success() || total > 0 {
        Ok(DownloadResult {
            success: true,
            message: format!("Completed ({total} items)"),
            files_count: total,
            cancelled: false,
            asset_ids: ids,
        })
    } else {
        let code = status.code().unwrap_or(-1);
        let msg = if tail.is_empty() {
            format!("{} exited with code {code}", tool.exe())
        } else {
            tail
        };
        Ok(DownloadResult {
            success: false,
            message: msg,
            files_count: total,
            cancelled: false,
            asset_ids: ids,
        })
    }
}

fn is_redundant_tool_path_line(trimmed: &str, dest_dir: &Path) -> bool {
    let raw = trimmed.strip_prefix("# ").unwrap_or(trimmed).trim();
    let dest = dest_dir.to_string_lossy();
    (!dest.is_empty() && raw.starts_with(dest.as_ref())) || raw.contains("/files/downloads/Nami/")
}

fn cleanup_partial_files(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            cleanup_partial_files(&path);
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if matches!(ext.as_str(), "part" | "ytdl" | "tmp") {
            let _ = std::fs::remove_file(&path);
        }
    }
}

fn resolve_downloaded_path(dest_dir: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_file() {
        return p;
    }
    let joined = dest_dir.join(&p);
    if joined.is_file() {
        return joined;
    }
    if let Some(name) = p.file_name() {
        let by_name = dest_dir.join(name);
        if by_name.is_file() {
            return by_name;
        }
    }
    joined
}

#[allow(clippy::too_many_arguments)]
pub async fn pull_all(
    core: &Core,
    login_store: Option<&FileStore>,
    platform_filter: Option<&str>,
    early_exit_threshold: u32,
    cancel: CancellationToken,
    on_progress: Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    on_file: Arc<dyn Fn(i64, Option<String>) + Send + Sync>,
) -> Result<PullAllSummary> {
    pull_all_with_options(
        core,
        login_store,
        platform_filter,
        early_exit_threshold,
        &NamiRunOptions::default(),
        cancel,
        on_progress,
        on_file,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn pull_all_with_options(
    core: &Core,
    login_store: Option<&FileStore>,
    platform_filter: Option<&str>,
    early_exit_threshold: u32,
    options: &NamiRunOptions,
    cancel: CancellationToken,
    on_progress: Arc<dyn Fn(DownloadProgress) + Send + Sync>,
    on_file: Arc<dyn Fn(i64, Option<String>) + Send + Sync>,
) -> Result<PullAllSummary> {
    let profiles = load_profiles(&core.paths.data, platform_filter)?;
    let total = profiles.len();
    let mut results = Vec::with_capacity(total);
    let mut succeeded = 0usize;
    let mut failed = 0usize;
    let mut total_files = 0u32;

    for (idx, p) in profiles.iter().enumerate() {
        if cancel.is_cancelled() {
            break;
        }
        let dl_id = format!("pull-{idx}-{}", now_ms());
        on_progress(DownloadProgress {
            download_id: dl_id.clone(),
            url: p.url.clone(),
            platform: p.platform.clone(),
            message: format!(
                "Downloading {} ({}/{total})...",
                p.username.as_deref().unwrap_or(&p.url),
                idx + 1
            ),
            files_downloaded: total_files,
            stage: Some(platform_display_name(&p.platform)),
            stage_index: (idx + 1) as u32,
            stage_total: total as u32,
            is_log: false,
        });

        match run_download_with_options(
            core,
            login_store,
            &dl_id,
            &p.url,
            Some(&p.platform),
            "all",
            true,
            Some(early_exit_threshold),
            options,
            cancel.clone(),
            on_progress.clone(),
            on_file.clone(),
        )
        .await
        {
            Ok(res) => {
                if res.success {
                    succeeded += 1;
                } else {
                    failed += 1;
                }
                total_files += res.files_count;
                let early_exited = res.message.contains("Up to date");
                results.push(PullItemResult {
                    success: res.success,
                    profile_url: p.url.clone(),
                    platform: p.platform.clone(),
                    username: p.username.clone(),
                    files_downloaded: res.files_count,
                    message: res.message,
                    early_exited,
                });
            }
            Err(e) => {
                failed += 1;
                results.push(PullItemResult {
                    success: false,
                    profile_url: p.url.clone(),
                    platform: p.platform.clone(),
                    username: p.username.clone(),
                    files_downloaded: 0,
                    message: format!("{e:#}"),
                    early_exited: false,
                });
            }
        }

        if idx + 1 < total && !cancel.is_cancelled() {
            let jitter = 1500 + (now_ms().max(0) as u64 % 1000);
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(jitter)) => {}
                _ = cancel.cancelled() => break,
            }
        }
    }

    Ok(PullAllSummary {
        total,
        succeeded,
        failed,
        total_files_downloaded: total_files,
        results,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_handles_and_urls() {
        assert_eq!(
            normalize_profile_url("instagram", "@NatGeo"),
            "https://www.instagram.com/natgeo/"
        );
        assert_eq!(
            normalize_profile_url("tiktok", "https://www.tiktok.com/@charli/video/123"),
            "https://www.tiktok.com/@charli"
        );
        assert_eq!(
            normalize_profile_url("x", "https://twitter.com/OpenSelena?s=20"),
            "https://x.com/openselena"
        );
        assert_eq!(
            normalize_profile_url(
                "facebook",
                "https://m.facebook.com/profile.php?id=10001234&ref=ts"
            ),
            "https://www.facebook.com/profile.php?id=10001234"
        );
    }

    #[test]
    fn gallery_dl_args_use_print_and_cookies_never_exec() {
        let dest = PathBuf::from("/tmp/nami/instagram/test/photos");
        let cookie = PathBuf::from("/tmp/auth/c-123.txt");
        let args = build_gallery_dl_args(&GalleryDlArgsOptions {
            dest_dir: &dest,
            content_type: "photos",
            platform: "instagram",
            clean_url: "https://www.instagram.com/test/",
            username: "test",
            cookie_path: Some(&cookie),
            user_agent: None,
            skip_replies: false,
            abort_after_duplicates: Some(5),
            since: Some("2025-01-01"),
            until: Some("2025-12-31"),
            limit: Some(25),
            write_metadata: true,
        });
        assert!(!args.iter().any(|a| a == "--exec"));
        assert!(!args.iter().any(|a| a == "--cookies-from-browser"));
        assert!(args
            .windows(2)
            .any(|w| w == ["--Print", "after:FILE_OK:{_path}"]));
        assert!(args.windows(2).any(|w| w == ["--abort", "5"]));
        assert!(args.windows(2).any(|w| w == ["--range", "1-25"]));
        assert!(args.contains(&"--write-metadata".to_string()));
        assert!(args.contains(&"--date-after".to_string()));
        assert!(args.contains(&"--date-before".to_string()));
        assert!(args
            .windows(2)
            .any(|w| w == ["--cookies", "/tmp/auth/c-123.txt"]));
        assert_eq!(args[args.len() - 2], "--");
        assert_eq!(args[args.len() - 1], "https://www.instagram.com/test/");
    }

    #[test]
    fn gallery_dl_args_align_android_ua_and_client_hints() {
        let dest = PathBuf::from("/tmp/nami/instagram/test/photos");
        let android_ua = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
        let args = build_gallery_dl_args(&GalleryDlArgsOptions {
            dest_dir: &dest,
            content_type: "photos",
            platform: "instagram",
            clean_url: "https://www.instagram.com/test/",
            username: "test",
            cookie_path: None,
            user_agent: Some(android_ua),
            skip_replies: false,
            abort_after_duplicates: None,
            since: None,
            until: None,
            limit: None,
            write_metadata: false,
        });
        assert!(!args.iter().any(|a| a.contains("Windows")));
        assert!(args.contains(&"headers.sec-ch-ua-platform=\"Android\"".to_string()));
        assert!(args.contains(&"headers.sec-ch-ua-mobile=?1".to_string()));
        assert!(args.contains(&"--verbose".to_string()));
    }

    #[test]
    fn yt_dlp_args_break_on_existing_and_print_filepath() {
        let dest = PathBuf::from("/tmp/nami/tiktok/creator/videos");
        let args = build_yt_dlp_args(&YtDlpArgsOptions {
            dest_dir: &dest,
            platform: "tiktok",
            clean_url: "https://www.tiktok.com/@creator",
            cookie_path: None,
            user_agent: None,
            skip_replies: false,
            break_on_existing: true,
            since: Some("2025-02-01"),
            until: None,
            limit: Some(15),
            write_metadata: true,
        });
        assert!(args.contains(&"--break-on-existing".to_string()));
        assert!(args.windows(2).any(|w| w == ["--dateafter", "20250201"]));
        assert!(args.windows(2).any(|w| w == ["--max-downloads", "15"]));
        assert!(args.contains(&"--write-info-json".to_string()));
        assert!(args.contains(&"--write-description".to_string()));
        assert!(args
            .windows(2)
            .any(|w| w == ["--print", "after_move:FILE_OK:%(filepath)s"]));
        assert_eq!(args[args.len() - 2], "--");
    }

    #[test]
    fn partial_stage_failure_does_not_mask_error() {
        let res = summarize_download_outcome(7, &["videos: exit 1".to_string()], vec![10, 11]);
        assert!(!res.success);
        assert_eq!(res.files_count, 7);
        assert!(res.message.contains("videos: exit 1"));
    }

    #[test]
    fn shortcut_prefixes_resolve_platform_and_url() {
        assert_eq!(detect_platform("tt:zachking"), Some("tiktok"));
        assert_eq!(
            normalize_profile_url("instagram", "ig:@NatGeo"),
            "https://www.instagram.com/natgeo/"
        );
    }

    #[test]
    fn profile_crud_roundtrip_and_dedup() {
        let dir = tempfile::tempdir().unwrap();
        let p = save_profile(dir.path(), Some("instagram"), "@Alice").unwrap();
        assert_eq!(p.platform, "instagram");
        assert_eq!(p.username.as_deref(), Some("alice"));
        assert!(save_profile(dir.path(), None, "https://instagram.com/alice/").is_err());

        let loaded = load_profiles(dir.path(), None).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].url, "https://www.instagram.com/alice/");

        update_profile_last_pulled(dir.path(), "instagram", "https://www.instagram.com/alice/");
        let after_pull = load_profiles(dir.path(), Some("instagram")).unwrap();
        assert!(after_pull[0].last_pulled_at.is_some());

        assert!(delete_profile(dir.path(), "instagram", "https://instagram.com/alice").unwrap());
        assert!(load_profiles(dir.path(), None).unwrap().is_empty());
    }

    #[test]
    fn delete_profile_and_cleanup_removes_state_and_staging_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let dl = tmp.path().join("downloads");
        let thumbs = tmp.path().join("thumbs");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&dl).unwrap();
        std::fs::create_dir_all(&thumbs).unwrap();
        let paths = Paths {
            data: data.clone(),
            work: dl.clone(),
            movies: dl.clone(),
            music: dl.clone(),
            pictures: dl.clone(),
            documents: dl.clone(),
            thumbs,
            shares: dl.clone(),
        };

        save_profile(&data, Some("instagram"), "@Alice").unwrap();
        let state_dir = data
            .join("nami")
            .join("state")
            .join("instagram")
            .join("alice");
        let staging_dir = dl
            .join("Nami")
            .join("Instagram")
            .join("alice")
            .join("photos");
        std::fs::create_dir_all(&state_dir).unwrap();
        std::fs::create_dir_all(&staging_dir).unwrap();
        std::fs::write(state_dir.join("checkpoint.json"), "{}").unwrap();
        std::fs::write(staging_dir.join("leftover.jpg"), "data").unwrap();

        assert!(
            delete_profile_and_cleanup(&paths, "instagram", "https://instagram.com/alice").unwrap()
        );
        assert!(!state_dir.exists());
        assert!(!dl.join("Nami").join("Instagram").join("alice").exists());
    }

    #[test]
    fn redundant_tool_paths_and_partial_files_clean_cleanly() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("photos");
        std::fs::create_dir_all(&dest).unwrap();
        let raw_line = dest.join("403010.jpg").to_string_lossy().to_string();
        let skipped_line = format!("# {}", dest.join("403011.jpg").display());
        assert!(is_redundant_tool_path_line(&raw_line, &dest));
        assert!(is_redundant_tool_path_line(&skipped_line, &dest));
        assert!(!is_redundant_tool_path_line(
            "Downloading 403010.jpg",
            &dest
        ));

        let part = dest.join("video.mp4.part");
        let keep = dest.join("video.mp4");
        std::fs::write(&part, "partial").unwrap();
        std::fs::write(&keep, "complete").unwrap();
        cleanup_partial_files(&dest);
        assert!(!part.exists());
        assert!(keep.exists());
    }
}
