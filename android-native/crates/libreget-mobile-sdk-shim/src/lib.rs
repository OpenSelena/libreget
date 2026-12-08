//! Minimal `libreget_core` type surface needed by `libreget-plugin-telegram` on mobile
//! without pulling in Tauri or desktop `src-tauri` dependencies.

pub mod platforms {
    pub struct Platform;

    pub mod traits {
        use async_trait::async_trait;

        use crate::models::media::{DownloadOptions, DownloadResult, MediaInfo};
        pub use crate::models::progress::ProgressUpdate;

        #[async_trait]
        pub trait PlatformDownloader: Send + Sync {
            fn name(&self) -> &str;
            fn can_handle(&self, url: &str) -> bool;
            async fn get_media_info(&self, url: &str) -> anyhow::Result<MediaInfo>;
            async fn download(
                &self,
                info: &MediaInfo,
                opts: &DownloadOptions,
                progress: tokio::sync::mpsc::Sender<ProgressUpdate>,
            ) -> anyhow::Result<DownloadResult>;
        }
    }
}

pub mod models {
    pub mod progress {
        #[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
        pub struct StreamInfo {
            pub format_id: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub height: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub width: Option<u32>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub fps: Option<f64>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub vcodec: Option<String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub acodec: Option<String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub ext: Option<String>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub filesize: Option<u64>,
            #[serde(skip_serializing_if = "Option::is_none")]
            pub format_note: Option<String>,
        }

        #[derive(Debug, Clone, Default)]
        pub struct ProgressUpdate {
            pub percent: f64,
            pub downloaded_bytes: Option<u64>,
            pub total_bytes: Option<u64>,
            pub speed_bps: Option<f64>,
            pub eta_seconds: Option<u64>,
            pub phase: Option<String>,
            pub stream: Option<StreamInfo>,
            pub fragment_index: Option<u32>,
            pub fragment_count: Option<u32>,
            pub planned_formats: Option<Vec<String>>,
        }

        impl ProgressUpdate {
            pub fn percent(percent: f64) -> Self {
                Self {
                    percent,
                    ..Default::default()
                }
            }

            pub fn phase(phase: &str, percent: f64) -> Self {
                Self {
                    percent,
                    phase: Some(phase.to_string()),
                    ..Default::default()
                }
            }

            pub fn rich(
                percent: f64,
                downloaded_bytes: Option<u64>,
                total_bytes: Option<u64>,
                speed_bps: Option<f64>,
                eta_seconds: Option<u64>,
            ) -> Self {
                Self {
                    percent,
                    downloaded_bytes,
                    total_bytes,
                    speed_bps,
                    eta_seconds,
                    ..Default::default()
                }
            }
        }
    }

    pub mod media {
        use serde::{Deserialize, Serialize};
        use std::collections::HashMap;
        use std::path::PathBuf;
        use tokio_util::sync::CancellationToken;

        #[derive(Debug, Clone, Serialize, Deserialize)]
        pub struct MediaInfo {
            pub title: String,
            pub author: String,
            pub platform: String,
            pub duration_seconds: Option<f64>,
            pub thumbnail_url: Option<String>,
            pub available_qualities: Vec<VideoQuality>,
            pub media_type: MediaType,
            pub file_size_bytes: Option<u64>,
        }

        #[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
        pub enum MediaType {
            Video,
            Audio,
            Photo,
            Gif,
            Carousel,
            Playlist,
            Course,
            File,
        }

        #[derive(Debug, Clone, Serialize, Deserialize)]
        pub struct VideoQuality {
            pub label: String,
            pub width: u32,
            pub height: u32,
            pub url: String,
            pub format: String,
        }

        #[derive(Clone)]
        pub struct DownloadOptions {
            pub quality: Option<String>,
            pub output_dir: PathBuf,
            pub filename_template: Option<String>,
            pub download_subtitles: bool,
            pub include_auto_subtitles: bool,
            pub download_mode: Option<String>,
            pub audio_format: Option<String>,
            pub format_id: Option<String>,
            pub referer: Option<String>,
            pub extra_headers: Option<HashMap<String, String>>,
            pub page_url: Option<String>,
            pub user_agent: Option<String>,
            pub cancel_token: CancellationToken,
            pub concurrent_fragments: u32,
            pub ytdlp_path: Option<PathBuf>,
            pub torrent_listen_port: Option<u16>,
            pub torrent_id_slot: Option<std::sync::Arc<tokio::sync::Mutex<Option<usize>>>>,
            pub custom_ytdlp_args: Option<Vec<String>>,
            pub torrent_files: Option<Vec<usize>>,
            pub torrent_auto_trackers: bool,
            pub torrent_upnp: bool,
        }

        #[derive(Debug, Clone, Serialize, Deserialize)]
        pub struct DownloadResult {
            pub file_path: PathBuf,
            pub file_size_bytes: u64,
            pub duration_seconds: f64,
            #[serde(default)]
            pub torrent_id: Option<usize>,
        }
    }

    pub mod settings {
        use serde::{Deserialize, Serialize};

        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(default)]
        pub struct TelegramSettings {
            pub concurrent_downloads: u32,
            pub fix_file_extensions: bool,
        }

        impl Default for TelegramSettings {
            fn default() -> Self {
                Self {
                    concurrent_downloads: 3,
                    fix_file_extensions: true,
                }
            }
        }

        #[derive(Debug, Clone, Default, Serialize, Deserialize)]
        #[serde(default)]
        pub struct AppSettings {
            pub telegram: TelegramSettings,
        }

        pub fn default_filename_template() -> String {
            "%(title).200s.%(ext)s".into()
        }
    }
}
