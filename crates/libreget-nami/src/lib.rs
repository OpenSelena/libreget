use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub mod archive;
pub mod checkpoint;
pub mod downloader;
pub mod extractors;
pub mod filters;
pub mod http;
pub mod metadata;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Instagram,
    Tiktok,
    Facebook,
    X,
}

impl Platform {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "instagram" | "ig" => Some(Self::Instagram),
            "tiktok" | "tt" => Some(Self::Tiktok),
            "facebook" | "fb" => Some(Self::Facebook),
            "x" | "twitter" => Some(Self::X),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Instagram => "instagram",
            Self::Tiktok => "tiktok",
            Self::Facebook => "facebook",
            Self::X => "x",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Instagram => "Instagram",
            Self::Tiktok => "TikTok",
            Self::Facebook => "Facebook",
            Self::X => "X",
        }
    }

    pub fn cookie_domain(self) -> &'static str {
        match self {
            Self::Instagram => "instagram.com",
            Self::Tiktok => "tiktok.com",
            Self::Facebook => "facebook.com",
            Self::X => "x.com",
        }
    }

    pub fn referer(self) -> &'static str {
        match self {
            Self::Instagram => "https://www.instagram.com/",
            Self::Tiktok => "https://www.tiktok.com/",
            Self::Facebook => "https://www.facebook.com/",
            Self::X => "https://x.com/",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SubDir {
    Photos,
    Videos,
    Stories,
    Highlights,
    All,
}

impl SubDir {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "photos" => Self::Photos,
            "videos" => Self::Videos,
            "stories" => Self::Stories,
            "highlights" => Self::Highlights,
            _ => Self::All,
        }
    }

    pub fn stage_label(self) -> &'static str {
        match self {
            Self::Photos => "Photos",
            Self::Videos => "Videos",
            Self::Stories => "Stories",
            Self::Highlights => "Highlights",
            Self::All => "All",
        }
    }

    pub fn allows(self, media_type: MediaType) -> bool {
        match self {
            Self::Photos => media_type == MediaType::Photo,
            Self::Videos => media_type == MediaType::Video,
            Self::Stories | Self::Highlights | Self::All => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaType {
    Photo,
    Video,
}

impl MediaType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Photo => "photo",
            Self::Video => "video",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: String,
    pub url: String,
    pub filename: String,
    pub extension: String,
    pub media_type: MediaType,
    pub caption: Option<String>,
    pub date: Option<i64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub thumbnail_url: Option<String>,
    pub author: Option<String>,
    pub platform: Option<Platform>,
    pub carousel_id: Option<String>,
    pub carousel_index: Option<u32>,
    pub carousel_total: Option<u32>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct ParsedProfile {
    pub platform: Platform,
    pub username: String,
    pub clean_url: String,
}

#[derive(Debug, Clone, Default)]
pub struct ProgressEvent {
    pub stage: String,
    pub found: u32,
    pub downloaded: u32,
    pub skipped: u32,
    pub message: String,
    pub current_file: Option<String>,
    pub file_path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Tier1RunRequest {
    pub profile: ParsedProfile,
    pub sub_dir: SubDir,
    pub photo_dest_dir: PathBuf,
    pub video_dest_dir: PathBuf,
    pub archive_dir: PathBuf,
    pub checkpoint_dir: PathBuf,
    pub cookie_path: Option<PathBuf>,
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub limit: Option<u32>,
    pub early_exit_threshold: Option<u32>,
    pub skip_replies: bool,
    pub resume: bool,
    pub write_metadata: bool,
    pub skip_sleep: bool,
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Tier1Outcome {
    pub downloaded: u32,
    pub skipped: u32,
    pub early_exited: bool,
    pub completed_cleanly: bool,
    pub cancelled: bool,
    pub auth_error: Option<String>,
    pub error: Option<String>,
}

static RNG_COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

/// Non-cryptographic SplitMix64 helper used strictly for jitter delays and web telemetry IDs.
pub fn next_random_u64() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678_9ABC_DEF0);
    let seq = RNG_COUNTER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    let mut z = nanos ^ seq;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
