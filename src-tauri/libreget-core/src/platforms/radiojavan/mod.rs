mod api;
mod tagging;
mod url;

#[cfg(test)]
mod tests;

use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use anyhow::anyhow;
use async_trait::async_trait;
use futures::StreamExt;
use tokio::sync::mpsc;

use crate::core::direct_downloader;
use crate::core::hls_downloader::HlsDownloader;
use crate::models::media::{
    DownloadOptions, DownloadResult, FormatInfo, MediaInfo, MediaType, VideoQuality,
};
use crate::models::progress::ProgressUpdate;
use crate::platforms::traits::PlatformDownloader;

use api::{
    stream_from_quality, CoverCache, RjApiClient, RjCollection, RjItem, RjItemKind, RjMediaStream,
    USER_AGENT,
};
use url::{parse_target, RjTarget};

pub use url::{is_radiojavan_url, parse_url_summary, RjContentKind, RjUrlSummary};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbedPrefs {
    pub metadata: bool,
    pub thumbnail: bool,
}

impl Default for EmbedPrefs {
    fn default() -> Self {
        Self {
            metadata: true,
            thumbnail: true,
        }
    }
}

tokio::task_local! {
    pub static CURRENT_EMBED_PREFS: EmbedPrefs;
}

pub fn current_embed_prefs() -> EmbedPrefs {
    CURRENT_EMBED_PREFS.try_with(|p| *p).unwrap_or_default()
}

const MAX_FILENAME_STEM_CHARS: usize = 120;
const MAX_WINDOWS_PATH_CHARS: usize = 259;
const MAX_FILENAME_BYTES: usize = 255;
const MIN_STEM_BUDGET: usize = 8;
const ENRICH_CONCURRENCY: usize = 4;
const PARTIAL_FAILURE_TITLE_CAP: usize = 5;
const DOWNLOAD_SIDECAR_SUFFIXES: [&str; 3] =
    [".part", ".part.resume.json", ".part.resume.json.tmp"];
const DOWNLOAD_SIDECAR_RESERVE: usize = ".part.resume.json.tmp".len();

fn append_os_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut os = path.as_os_str().to_owned();
    os.push(suffix);
    PathBuf::from(os)
}

struct RemoveOnDrop {
    path: PathBuf,
    disarmed: bool,
    remove_sidecars: bool,
}

impl RemoveOnDrop {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            disarmed: false,
            remove_sidecars: false,
        }
    }

    fn with_part(path: PathBuf) -> Self {
        Self {
            path,
            disarmed: false,
            remove_sidecars: true,
        }
    }

    fn disarm(&mut self) {
        self.disarmed = true;
    }
}

impl Drop for RemoveOnDrop {
    fn drop(&mut self) {
        if self.remove_sidecars {
            // Always clean up per-job downloader sidecars (even after disarming the main
            // staged path on publish) so files orphaned by segmented->single fallbacks never leak.
            for suffix in DOWNLOAD_SIDECAR_SUFFIXES {
                let _ = std::fs::remove_file(append_os_suffix(&self.path, suffix));
            }
        }
        if !self.disarmed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
type DirKey = String;
#[cfg(not(any(windows, target_os = "macos")))]
type DirKey = std::ffi::OsString;

fn normalize_path_lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        if !matches!(comp, std::path::Component::CurDir) {
            out.push(comp.as_os_str());
        }
    }
    if out.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        out
    }
}

async fn canonical_dir_key(dir: &Path) -> DirKey {
    let resolved = tokio::fs::canonicalize(dir)
        .await
        .unwrap_or_else(|_| normalize_path_lexical(dir));
    #[cfg(any(windows, target_os = "macos"))]
    {
        let mut s = resolved.to_string_lossy().to_lowercase();
        #[cfg(windows)]
        {
            s = s.replace('/', "\\");
            while s.len() > 3 && s.ends_with('\\') && !s.ends_with(":\\") {
                s.pop();
            }
        }
        #[cfg(target_os = "macos")]
        {
            while s.len() > 1 && s.ends_with('/') {
                s.pop();
            }
        }
        s
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        resolved.into_os_string()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct InFlightPathKey {
    dir: DirKey,
    filename_lower: String,
}

fn in_flight_paths() -> &'static Mutex<HashSet<InFlightPathKey>> {
    static SET: OnceLock<Mutex<HashSet<InFlightPathKey>>> = OnceLock::new();
    SET.get_or_init(|| Mutex::new(HashSet::new()))
}

struct InFlightPathGuard {
    key: Option<InFlightPathKey>,
}

impl Drop for InFlightPathGuard {
    fn drop(&mut self) {
        if let Some(key) = self.key.take() {
            let mut active = in_flight_paths().lock().unwrap_or_else(|e| e.into_inner());
            active.remove(&key);
        }
    }
}

fn short_temp_path(parent: &Path, normal_prefix: &str, compact_prefix: &str, ext: &str) -> PathBuf {
    let hex = uuid::Uuid::new_v4().simple().to_string();
    let ext = ext.trim().trim_start_matches('.');
    let format_tmp = |prefix: &str, tok: &str| {
        if ext.is_empty() {
            format!("{prefix}{tok}")
        } else {
            format!("{prefix}{tok}.{ext}")
        }
    };
    let normal = format_tmp(normal_prefix, &hex[..8]);
    // Reserve room for `.part.resume.json.tmp` sidecars written by direct/segmented downloaders.
    if utf16_len(&parent.to_string_lossy())
        .saturating_add(1)
        .saturating_add(utf16_len(&normal))
        .saturating_add(DOWNLOAD_SIDECAR_RESERVE)
        <= MAX_WINDOWS_PATH_CHARS
    {
        parent.join(normal)
    } else {
        parent.join(format_tmp(compact_prefix, &hex[..6]))
    }
}

fn plan_download_path(
    out_dir: &Path,
    _final_path: &Path,
    extract_audio: bool,
    stream_ext: &str,
) -> (PathBuf, RemoveOnDrop) {
    let (normal_prefix, compact_prefix) = if extract_audio {
        (".rj_v_", ".v")
    } else {
        (".rj_s_", ".s")
    };
    let stage_path = short_temp_path(out_dir, normal_prefix, compact_prefix, stream_ext);
    (stage_path.clone(), RemoveOnDrop::with_part(stage_path))
}

fn target_audio_ext(audio_format: Option<&str>) -> anyhow::Result<&'static str> {
    match audio_format
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        None | Some("aac" | "m4a") => Ok("m4a"),
        Some("mp3") => Ok("mp3"),
        Some("flac") => Ok("flac"),
        Some("wav") => Ok("wav"),
        Some("opus") => Ok("opus"),
        Some("ogg") => Ok("ogg"),
        Some(other) => Err(anyhow!(
            "Unsupported Radio Javan audio format '{other}'. Supported formats: mp3, m4a, aac, flac, wav, opus, ogg"
        )),
    }
}

async fn run_ffmpeg_audio_extract(
    ffmpeg_path: &Path,
    input: &Path,
    output: &Path,
    codec_args: &[&str],
    cancel: &tokio_util::sync::CancellationToken,
) -> anyhow::Result<std::process::Output> {
    let mut cmd = crate::core::process::command(ffmpeg_path);
    cmd.args(["-y", "-loglevel", "error", "-i"])
        .arg(input)
        .arg("-vn")
        .args(codec_args)
        .arg(output)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = cmd
        .spawn()
        .map_err(|e| anyhow!("Failed to launch ffmpeg: {e}"))?;
    tokio::select! {
        _ = cancel.cancelled() => {
            anyhow::bail!("Download cancelled");
        }
        res = child.wait_with_output() => {
            res.map_err(|e| anyhow!("Failed waiting for ffmpeg: {e}"))
        }
    }
}

async fn publish_staged_file(
    staged_path: &Path,
    final_path: &Path,
    cancel: &tokio_util::sync::CancellationToken,
    kind_label: &str,
) -> anyhow::Result<()> {
    let mut last_err = None;
    for attempt in 0..3 {
        if cancel.is_cancelled() {
            anyhow::bail!("Download cancelled");
        }
        match tokio::fs::rename(staged_path, final_path).await {
            Ok(()) => return Ok(()),
            Err(e) if attempt < 2 => {
                tracing::warn!(
                    "[radiojavan] rename failed while finalizing {kind_label} '{}' (attempt {}): {}, retrying...",
                    final_path.display(),
                    attempt + 1,
                    e
                );
                last_err = Some(e);
                tokio::select! {
                    _ = cancel.cancelled() => anyhow::bail!("Download cancelled"),
                    _ = tokio::time::sleep(std::time::Duration::from_millis(150 * (attempt as u64 + 1))) => {}
                }
            }
            Err(e) => {
                last_err = Some(e);
            }
        }
    }
    Err(anyhow!(
        "Failed to finalize {kind_label} '{}': {}",
        final_path.display(),
        last_err.map(|e| e.to_string()).unwrap_or_default()
    ))
}

async fn extract_audio_to_staged_file(
    video_path: &Path,
    out_dir: &Path,
    audio_ext: &str,
    cancel: &tokio_util::sync::CancellationToken,
) -> anyhow::Result<(PathBuf, RemoveOnDrop, u64)> {
    if cancel.is_cancelled() {
        anyhow::bail!("Download cancelled");
    }
    let ffmpeg_path = crate::core::dependencies::find_tool("ffmpeg")
        .await
        .ok_or_else(|| anyhow!("FFmpeg is required to extract audio from a Radio Javan video"))?;

    let tmp_audio = short_temp_path(out_dir, ".rj_a_", ".a", audio_ext);
    let tmp_guard = RemoveOnDrop::new(tmp_audio.clone());

    let primary_args: &[&str] = match audio_ext {
        "mp3" => &["-c:a", "libmp3lame", "-q:a", "0"],
        "m4a" => &["-c:a", "copy"],
        "flac" => &["-c:a", "flac"],
        "wav" => &["-c:a", "pcm_s16le"],
        "opus" => &["-c:a", "libopus", "-b:a", "192k"],
        "ogg" => &["-c:a", "libvorbis", "-q:a", "6"],
        _ => &["-c:a", "aac", "-b:a", "256k"],
    };

    let mut out =
        run_ffmpeg_audio_extract(&ffmpeg_path, video_path, &tmp_audio, primary_args, cancel)
            .await?;
    if !out.status.success() && audio_ext == "m4a" {
        if cancel.is_cancelled() {
            anyhow::bail!("Download cancelled");
        }
        out = run_ffmpeg_audio_extract(
            &ffmpeg_path,
            video_path,
            &tmp_audio,
            &["-c:a", "aac", "-b:a", "256k"],
            cancel,
        )
        .await?;
    }
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!(
            "Conversion failed during audio extraction: {}",
            stderr.trim()
        );
    }

    if cancel.is_cancelled() {
        anyhow::bail!("Download cancelled");
    }

    let size = tokio::fs::metadata(&tmp_audio).await?.len();
    if size == 0 {
        anyhow::bail!("Conversion failed during audio extraction: output file is empty");
    }
    Ok((tmp_audio, tmp_guard, size))
}

#[cfg(test)]
async fn extract_audio_from_video(
    video_path: &Path,
    audio_path: &Path,
    audio_ext: &str,
    cancel: &tokio_util::sync::CancellationToken,
) -> anyhow::Result<u64> {
    let parent = audio_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let (tmp_audio, mut tmp_guard, size) =
        extract_audio_to_staged_file(video_path, parent, audio_ext, cancel).await?;
    publish_staged_file(&tmp_audio, audio_path, cancel, "extracted audio").await?;
    tmp_guard.disarm();
    Ok(size)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RjPlaylistEntry {
    pub index: u32,
    pub title: String,
    pub url: String,
}

struct BatchStats {
    total: usize,
    total_bytes: u64,
    last_path: PathBuf,
    success_count: usize,
    failed_count: usize,
    failed_titles: Vec<String>,
    last_err: Option<anyhow::Error>,
}

impl BatchStats {
    fn new(total: usize, collection_dir: &Path) -> Self {
        Self {
            total,
            total_bytes: 0,
            last_path: collection_dir.to_path_buf(),
            success_count: 0,
            failed_count: 0,
            failed_titles: Vec::new(),
            last_err: None,
        }
    }

    fn record_ok(&mut self, res: DownloadResult) {
        self.success_count += 1;
        self.total_bytes = self.total_bytes.saturating_add(res.file_size_bytes);
        self.last_path = res.file_path;
    }

    fn record_err(&mut self, label: &str, err: anyhow::Error) {
        self.failed_count += 1;
        if self.failed_titles.len() < PARTIAL_FAILURE_TITLE_CAP {
            self.failed_titles.push(label.to_string());
        }
        let line = format!("[radiojavan] item '{label}' failed: {err}");
        tracing::warn!("{line}");
        if let Some(id) = crate::core::log_hook::current_download_id() {
            crate::core::log_hook::emit_log(id, &line);
        }
        self.last_err = Some(err);
    }

    fn finish(self, collection_dir: PathBuf, empty_msg: &str) -> anyhow::Result<DownloadResult> {
        if self.success_count == 0 {
            return Err(self.last_err.unwrap_or_else(|| anyhow!("{empty_msg}")));
        }

        if self.failed_count > 0 {
            let mut names = self.failed_titles.join(", ");
            if self.failed_count > self.failed_titles.len() {
                names.push_str(", ...");
            }
            let err_note = self
                .last_err
                .as_ref()
                .map(|e| format!("; last error: {e}"))
                .unwrap_or_default();
            let summary = format!(
                "[radiojavan] partial download: {}/{} succeeded, {} failed ({}){err_note}",
                self.success_count, self.total, self.failed_count, names
            );
            tracing::warn!("{summary}");
            if let Some(id) = crate::core::log_hook::current_download_id() {
                crate::core::log_hook::emit_log(id, &summary);
            }
        }

        Ok(DownloadResult {
            file_path: if self.success_count > 1 {
                collection_dir
            } else {
                self.last_path
            },
            file_size_bytes: self.total_bytes,
            duration_seconds: 0.0,
            torrent_id: None,
        })
    }
}

pub struct RadioJavanDownloader {
    api: RjApiClient,
}

impl Default for RadioJavanDownloader {
    fn default() -> Self {
        Self::new()
    }
}

struct ItemOutput<'a> {
    dir: &'a Path,
    filename_prefix: Option<&'a str>,
    used_filenames: Option<&'a mut HashSet<String>>,
    batch_reservations: Option<&'a mut Vec<InFlightPathGuard>>,
    cover_cache: Option<&'a mut CoverCache>,
}

impl<'a> ItemOutput<'a> {
    fn single(dir: &'a Path) -> Self {
        Self {
            dir,
            filename_prefix: None,
            used_filenames: None,
            batch_reservations: None,
            cover_cache: None,
        }
    }
}

struct SubdirBatch<'a> {
    parent_dir: &'a Path,
    used_dirs: &'a mut HashSet<String>,
    reservations: &'a mut Vec<InFlightPathGuard>,
    cover_cache: &'a mut CoverCache,
}

impl RadioJavanDownloader {
    pub fn new() -> Self {
        Self {
            api: RjApiClient::new(),
        }
    }

    /// Shared process-wide singleton so IPC handlers and `PlatformRegistry` reuse one
    /// HTTP/2+TLS connection pool while still honoring proxy updates dynamically.
    pub fn shared() -> Arc<Self> {
        static INSTANCE: OnceLock<Arc<RadioJavanDownloader>> = OnceLock::new();
        INSTANCE.get_or_init(|| Arc::new(Self::new())).clone()
    }

    #[cfg(test)]
    fn with_api_base(api_base: String) -> Self {
        Self {
            api: RjApiClient::with_api_base(api_base),
        }
    }

    #[cfg(test)]
    fn with_bases(api_base: String, short_base: String) -> Self {
        Self {
            api: RjApiClient::with_bases(api_base, short_base),
        }
    }

    pub fn is_radiojavan_url(url_str: &str) -> bool {
        url::is_radiojavan_url(url_str)
    }

    pub async fn get_playlist_entries(&self, url: &str) -> anyhow::Result<Vec<RjPlaylistEntry>> {
        let target = parse_target(url).ok_or_else(|| anyhow!("Unsupported Radio Javan URL"))?;
        match target {
            RjTarget::Album(_)
            | RjTarget::ShortAlbum(_)
            | RjTarget::PodcastShow(_)
            | RjTarget::ShortPodcastShow(_)
            | RjTarget::Mp3Playlist(_)
            | RjTarget::VideoPlaylist(_)
            | RjTarget::AutoPlaylist(_)
            | RjTarget::Artist { .. }
            | RjTarget::ShortArtist(_) => {
                let resolved = self.api.resolve_short_target(target).await?;
                let col = self.api.fetch_collection(&resolved).await?;
                Ok(collection_entries(&col))
            }
            _ => Err(anyhow!(
                "URL is not a Radio Javan album, playlist, podcast show, or artist"
            )),
        }
    }

    pub async fn get_formats(&self, url: &str) -> anyhow::Result<Vec<FormatInfo>> {
        let target = parse_target(url).ok_or_else(|| anyhow!("Unsupported Radio Javan URL"))?;
        let resolved = self.api.resolve_short_target(target).await?;
        match resolved {
            RjTarget::Song(_) | RjTarget::Podcast(_) | RjTarget::Video(_) => {
                let item = self.api.fetch_single_item(&resolved).await?;
                Ok(item
                    .streams
                    .iter()
                    .map(|s| FormatInfo {
                        format_id: s.format_id.clone(),
                        ext: s.ext.clone(),
                        resolution: (s.height > 0).then(|| s.label.clone()),
                        width: (s.width > 0).then_some(s.width),
                        height: (s.height > 0).then_some(s.height),
                        fps: None,
                        // API payloads do not declare video codecs; avoid fabricating h264.
                        vcodec: None,
                        acodec: if s.has_audio {
                            match s.ext.as_str() {
                                "m4a" | "aac" => Some("aac".to_string()),
                                "mp3" => Some("mp3".to_string()),
                                _ => None,
                            }
                        } else {
                            None
                        },
                        filesize: None,
                        tbr: s.tbr_kbps,
                        has_video: s.has_video,
                        has_audio: s.has_audio,
                        format_note: Some(s.label.clone()),
                    })
                    .collect())
            }
            _ => Ok(Vec::new()),
        }
    }

    async fn download_item(
        &self,
        item: &mut RjItem,
        out: ItemOutput<'_>,
        opts: &DownloadOptions,
        progress: mpsc::Sender<ProgressUpdate>,
    ) -> anyhow::Result<DownloadResult> {
        if opts.cancel_token.is_cancelled() {
            anyhow::bail!("Download cancelled");
        }

        let stream = select_stream(&item.streams, opts)
            .ok_or_else(|| anyhow!("No downloadable stream found for '{}'", item.display_title))?;

        let extract_audio = item.kind == RjItemKind::Video
            && opts
                .download_mode
                .as_deref()
                .is_some_and(|m| m.eq_ignore_ascii_case("audio"));
        let audio_ext = if extract_audio {
            Some(target_audio_ext(opts.audio_format.as_deref())?)
        } else {
            None
        };

        tokio::fs::create_dir_all(out.dir).await?;

        let stem_base = match out.filename_prefix {
            Some(prefix) => format!("{prefix} - {}", item.display_title),
            None => item.display_title.clone(),
        };
        let final_ext = audio_ext.unwrap_or(stream.ext.as_str());
        // Reserve room for collision suffix " (99)" / " (999)" (6 bytes) so filenames stay within
        // both Windows MAX_PATH (UTF-16 units) and POSIX NAME_MAX (255 UTF-8 bytes).
        let budget_units = stem_budget_for_path(out.dir, final_ext, 6);
        let budget_bytes = utf8_stem_budget(final_ext, 6);
        let dir_key = canonical_dir_key(out.dir).await;
        let (final_filename, path_reservation) = reserve_output_filename(
            dir_key,
            &stem_base,
            final_ext,
            budget_units,
            budget_bytes,
            out.used_filenames,
        );
        let final_path = out.dir.join(final_filename);
        let (download_path, download_stage_guard) =
            plan_download_path(out.dir, &final_path, extract_audio, &stream.ext);

        let _ = progress.send(ProgressUpdate::percent(0.0)).await;

        let client = self.api.data_client().await?;
        let dl_res = if stream.is_hls {
            let hls = HlsDownloader::with_client(client)
                .with_user_agent_override(Some(USER_AGENT.to_string()))
                .with_progress(progress.clone());
            let out_str = download_path.to_string_lossy().to_string();
            hls.download(
                &stream.url,
                &out_str,
                "https://play.radiojavan.com/",
                None,
                opts.cancel_token.clone(),
                opts.concurrent_fragments.max(1),
                3,
            )
            .await
            .map(|res| res.file_size)
        } else {
            let mut headers = reqwest::header::HeaderMap::new();
            headers.insert(
                reqwest::header::REFERER,
                reqwest::header::HeaderValue::from_static("https://play.radiojavan.com/"),
            );
            direct_downloader::download_direct_with_headers(
                &client,
                &stream.url,
                &download_path,
                progress.clone(),
                Some(headers),
                Some(&opts.cancel_token),
            )
            .await
        };
        let mut downloaded_bytes = match dl_res {
            Ok(bytes) => bytes,
            Err(e) => {
                if opts.cancel_token.is_cancelled() || e.to_string().contains("cancelled") {
                    anyhow::bail!("Download cancelled");
                }
                let msg = e.to_string();
                if msg.contains("403") {
                    return Err(anyhow!("Radio Javan request blocked: {msg}"));
                }
                return Err(anyhow!("Radio Javan media download failed: {msg}"));
            }
        };

        if opts.cancel_token.is_cancelled() {
            anyhow::bail!("Download cancelled");
        }

        let (staged_output, mut output_stage_guard) = if let Some(ae) = audio_ext {
            let _ = progress
                .send(ProgressUpdate::phase("converting", 95.0))
                .await;
            let (audio_stage_path, audio_stage_guard, extracted_bytes) =
                extract_audio_to_staged_file(&download_path, out.dir, ae, &opts.cancel_token)
                    .await?;
            drop(download_stage_guard);
            downloaded_bytes = extracted_bytes;
            (audio_stage_path, audio_stage_guard)
        } else {
            (download_path, download_stage_guard)
        };

        let embed_prefs = current_embed_prefs();
        if (embed_prefs.metadata || embed_prefs.thumbnail)
            && matches!(final_ext, "mp3" | "m4a" | "flac" | "opus" | "ogg" | "wav")
            && (item.audio_meta.is_some() || extract_audio)
        {
            let _ = progress
                .send(ProgressUpdate::phase("finalizing", 99.0))
                .await;
            if embed_prefs.metadata && item.needs_full_meta {
                tokio::select! {
                    _ = opts.cancel_token.cancelled() => anyhow::bail!("Download cancelled"),
                    _ = self.api.enrich_audio_meta(item) => {}
                }
            }
            let meta = item.audio_meta.clone().unwrap_or_else(|| api::RjAudioMeta {
                title: item.display_title.clone(),
                artist: item.author.clone(),
                album: None,
                album_artist: None,
                track_number: None,
                track_total: None,
                year: None,
                comment: None,
                lyrics: None,
                source_url: (!item.canonical_url.is_empty()).then(|| item.canonical_url.clone()),
                cover_url: item.thumbnail_url.clone(),
            });
            let cover = if embed_prefs.thumbnail {
                match meta.cover_url.as_deref() {
                    Some(url) => {
                        tokio::select! {
                            _ = opts.cancel_token.cancelled() => anyhow::bail!("Download cancelled"),
                            c = self.api.fetch_cover_bytes(url, out.cover_cache) => c,
                        }
                    }
                    None => None,
                }
            } else {
                None
            };
            let write_meta = embed_prefs.metadata;
            if write_meta || cover.is_some() {
                let tag_path = staged_output.clone();
                let cancel = opts.cancel_token.clone();
                let tag_res = tokio::task::spawn_blocking(move || {
                    tagging::write_tags_atomic_opts(
                        &tag_path,
                        write_meta.then_some(&meta),
                        cover,
                        Some(&cancel),
                    )
                })
                .await;
                if opts.cancel_token.is_cancelled() {
                    anyhow::bail!("Download cancelled");
                }
                match tag_res {
                    Ok(Ok(())) => {
                        if let Ok(m) = tokio::fs::metadata(&staged_output).await {
                            downloaded_bytes = m.len();
                        }
                    }
                    Ok(Err(e)) => {
                        tracing::warn!(
                            "[radiojavan] audio tagging failed for '{}': {}",
                            final_path.display(),
                            e
                        );
                    }
                    Err(e) => {
                        tracing::warn!(
                            "[radiojavan] audio tagging task failed for '{}': {}",
                            final_path.display(),
                            e
                        );
                    }
                }
            }
        }

        publish_staged_file(
            &staged_output,
            &final_path,
            &opts.cancel_token,
            "media file",
        )
        .await?;
        output_stage_guard.disarm();
        drop(output_stage_guard);
        if let Some(held) = out.batch_reservations {
            held.push(path_reservation);
        } else {
            drop(path_reservation);
        }

        let _ = progress.send(ProgressUpdate::percent(100.0)).await;

        Ok(DownloadResult {
            file_path: final_path,
            file_size_bytes: downloaded_bytes,
            duration_seconds: item.duration_seconds.unwrap_or(0.0),
            torrent_id: None,
        })
    }

    async fn download_items_into_dir(
        &self,
        col: RjCollection,
        collection_dir: &Path,
        selected_urls: &HashSet<&str>,
        cover_cache: &mut CoverCache,
        opts: &DownloadOptions,
        progress: mpsc::Sender<ProgressUpdate>,
    ) -> anyhow::Result<DownloadResult> {
        let is_album = col.is_album;
        let orig_len = col.items.len();
        let mut selected_items: Vec<(usize, RjItem)> = col
            .items
            .into_iter()
            .enumerate()
            .filter(|(_, item)| {
                selected_urls.is_empty() || selected_urls.contains(item.canonical_url.as_str())
            })
            .collect();

        if selected_items.is_empty() {
            return Err(anyhow!("No selected Radio Javan items matched"));
        }
        if !selected_urls.is_empty() {
            let matched: HashSet<&str> = selected_items
                .iter()
                .map(|(_, item)| item.canonical_url.as_str())
                .collect();
            if selected_urls.iter().any(|u| !matched.contains(u)) {
                return Err(anyhow!(
                    "Radio Javan playlist changed since preview; please refresh and retry"
                ));
            }
        }

        let total = selected_items.len();
        let pad_width = if orig_len >= 100 { 3 } else { 2 };
        let mut stats = BatchStats::new(total, collection_dir);
        let mut used_filenames = HashSet::new();
        let mut batch_reservations = Vec::new();
        let mut completed_pos = 0usize;

        while !selected_items.is_empty() {
            if opts.cancel_token.is_cancelled() {
                anyhow::bail!("Download cancelled");
            }

            let chunk_len = ENRICH_CONCURRENCY.min(selected_items.len());
            let chunk: Vec<(usize, RjItem)> = selected_items.drain(..chunk_len).collect();

            // Bounded parallel metadata enrichment per chunk so track 1 starts quickly
            // without hammering the API for huge artist discographies, while cancelling promptly.
            let api = &self.api;
            let cancel = &opts.cancel_token;
            let enrich_meta = current_embed_prefs().metadata;
            let enrich_fut = futures::stream::iter(chunk)
                .map(|(orig_idx, mut item)| async move {
                    if enrich_meta && !cancel.is_cancelled() && item.needs_full_meta {
                        api.enrich_audio_meta(&mut item).await;
                    }
                    (orig_idx, item)
                })
                .buffer_unordered(ENRICH_CONCURRENCY)
                .collect::<Vec<(usize, RjItem)>>();
            let mut enriched = tokio::select! {
                _ = cancel.cancelled() => anyhow::bail!("Download cancelled"),
                res = enrich_fut => res,
            };

            enriched.sort_by_key(|(orig_idx, _)| *orig_idx);

            for (orig_idx, mut item) in enriched {
                if opts.cancel_token.is_cancelled() {
                    anyhow::bail!("Download cancelled");
                }

                let prefix_num = if is_album {
                    item.track_number
                        .or_else(|| u32::try_from(orig_idx + 1).ok())
                        .unwrap_or(u32::MAX)
                } else {
                    u32::try_from(orig_idx + 1).unwrap_or(u32::MAX)
                };
                let prefix = format!("{prefix_num:0width$}", width = pad_width);

                let (item_tx, item_rx) = mpsc::channel::<ProgressUpdate>(16);
                let fwd = spawn_forwarder(
                    completed_pos,
                    total,
                    stats.total_bytes,
                    item_rx,
                    progress.clone(),
                );

                match self
                    .download_item(
                        &mut item,
                        ItemOutput {
                            dir: collection_dir,
                            filename_prefix: Some(&prefix),
                            used_filenames: Some(&mut used_filenames),
                            batch_reservations: Some(&mut batch_reservations),
                            cover_cache: Some(cover_cache),
                        },
                        opts,
                        item_tx,
                    )
                    .await
                {
                    Ok(res) => stats.record_ok(res),
                    Err(e) => {
                        if opts.cancel_token.is_cancelled() {
                            let _ = fwd.await;
                            anyhow::bail!("Download cancelled");
                        }
                        stats.record_err(&item.display_title, e);
                    }
                }
                let _ = fwd.await;
                completed_pos += 1;
            }
        }

        stats.finish(
            collection_dir.to_path_buf(),
            "Radio Javan download finished without any files",
        )
    }

    async fn download_album_subdir(
        &self,
        album_target: &RjTarget,
        batch: SubdirBatch<'_>,
        opts: &DownloadOptions,
        sub_tx: mpsc::Sender<ProgressUpdate>,
    ) -> anyhow::Result<DownloadResult> {
        let album_col = tokio::select! {
            _ = opts.cancel_token.cancelled() => anyhow::bail!("Download cancelled"),
            res = self.api.fetch_collection(album_target) => res,
        }?;
        tokio::fs::create_dir_all(batch.parent_dir).await?;
        let parent_key = canonical_dir_key(batch.parent_dir).await;
        // Reserve room for `/<01 - track (99)>.mp3.part` inside the album subfolder.
        let dir_budget = stem_budget_for_path(batch.parent_dir, "", 40);
        let (album_dirname, album_dir_guard) = reserve_output_dirname(
            parent_key,
            &album_col.title,
            dir_budget,
            Some(batch.used_dirs),
        );
        batch.reservations.push(album_dir_guard);
        let album_dir = batch.parent_dir.join(album_dirname);
        let empty_sel: HashSet<&str> = HashSet::new();
        self.download_items_into_dir(
            album_col,
            &album_dir,
            &empty_sel,
            batch.cover_cache,
            opts,
            sub_tx,
        )
        .await
    }

    async fn download_collection(
        &self,
        target: &RjTarget,
        info: &MediaInfo,
        opts: &DownloadOptions,
        progress: mpsc::Sender<ProgressUpdate>,
    ) -> anyhow::Result<DownloadResult> {
        let col = tokio::select! {
            _ = opts.cancel_token.cancelled() => anyhow::bail!("Download cancelled"),
            res = self.api.fetch_collection(target) => res,
        }?;
        let selected_urls: HashSet<&str> = info
            .available_qualities
            .iter()
            .map(|q| q.url.as_str())
            .collect();

        tokio::fs::create_dir_all(&opts.output_dir).await?;
        let parent_key = canonical_dir_key(&opts.output_dir).await;
        let reserve_nested = if col.album_urls.is_empty() { 40 } else { 80 };
        let dir_budget = stem_budget_for_path(&opts.output_dir, "", reserve_nested);
        let (collection_dirname, _collection_dir_guard) =
            reserve_output_dirname(parent_key, &col.title, dir_budget, None);
        let collection_dir = opts.output_dir.join(collection_dirname);
        tokio::fs::create_dir_all(&collection_dir).await?;

        let mut cover_cache = CoverCache::new();

        // Artist `/albums` tab lists album URLs; expand each selected album into a unique subfolder.
        if !col.album_urls.is_empty() {
            let chosen: Vec<&RjPlaylistEntry> = col
                .album_urls
                .iter()
                .filter(|e| selected_urls.is_empty() || selected_urls.contains(e.url.as_str()))
                .collect();
            if chosen.is_empty() {
                return Err(anyhow!("No selected Radio Javan albums found"));
            }
            if !selected_urls.is_empty() {
                let matched: HashSet<&str> = chosen.iter().map(|e| e.url.as_str()).collect();
                if selected_urls.iter().any(|u| !matched.contains(u)) {
                    return Err(anyhow!(
                        "Radio Javan album list changed since preview; please refresh and retry"
                    ));
                }
            }

            let total = chosen.len();
            let mut stats = BatchStats::new(total, &collection_dir);
            let mut used_dirs = HashSet::new();
            let mut batch_reservations = Vec::new();

            for (i, entry) in chosen.iter().enumerate() {
                if opts.cancel_token.is_cancelled() {
                    anyhow::bail!("Download cancelled");
                }
                let Some(album_target) = parse_target(&entry.url) else {
                    stats.record_err(
                        &entry.title,
                        anyhow!("Unsupported album URL: {}", entry.url),
                    );
                    continue;
                };
                let (sub_tx, sub_rx) = mpsc::channel::<ProgressUpdate>(16);
                let fwd = spawn_forwarder(i, total, stats.total_bytes, sub_rx, progress.clone());

                let res = self
                    .download_album_subdir(
                        &album_target,
                        SubdirBatch {
                            parent_dir: &collection_dir,
                            used_dirs: &mut used_dirs,
                            reservations: &mut batch_reservations,
                            cover_cache: &mut cover_cache,
                        },
                        opts,
                        sub_tx,
                    )
                    .await;
                match res {
                    Ok(dl) => stats.record_ok(dl),
                    Err(e) => {
                        if opts.cancel_token.is_cancelled() {
                            let _ = fwd.await;
                            anyhow::bail!("Download cancelled");
                        }
                        stats.record_err(&entry.title, e);
                    }
                }
                let _ = fwd.await;
            }

            let out = stats.finish(collection_dir, "No albums downloaded from Radio Javan")?;
            let _ = progress.send(ProgressUpdate::percent(100.0)).await;
            return Ok(out);
        }

        let res = self
            .download_items_into_dir(
                col,
                &collection_dir,
                &selected_urls,
                &mut cover_cache,
                opts,
                progress.clone(),
            )
            .await?;
        let _ = progress.send(ProgressUpdate::percent(100.0)).await;
        Ok(res)
    }

    async fn download_from_entries_fallback(
        &self,
        info: &MediaInfo,
        opts: &DownloadOptions,
        progress: mpsc::Sender<ProgressUpdate>,
    ) -> anyhow::Result<DownloadResult> {
        tokio::fs::create_dir_all(&opts.output_dir).await?;
        let parent_key = canonical_dir_key(&opts.output_dir).await;
        let dir_budget = stem_budget_for_path(&opts.output_dir, "", 80);
        let (collection_dirname, _collection_dir_guard) =
            reserve_output_dirname(parent_key, &info.title, dir_budget, None);
        let collection_dir = opts.output_dir.join(collection_dirname);
        tokio::fs::create_dir_all(&collection_dir).await?;

        let total = info.available_qualities.len();
        if total == 0 {
            return Err(anyhow!("No Radio Javan entries to download"));
        }
        let pad_width = if total >= 100 { 3 } else { 2 };
        let mut stats = BatchStats::new(total, &collection_dir);
        let mut used_filenames = HashSet::new();
        let mut used_dirs = HashSet::new();
        let mut batch_reservations = Vec::new();
        let mut cover_cache = CoverCache::new();

        for (i, entry) in info.available_qualities.iter().enumerate() {
            if opts.cancel_token.is_cancelled() {
                anyhow::bail!("Download cancelled");
            }
            let Some(target) = parse_target(&entry.url) else {
                stats.record_err(
                    &entry.label,
                    anyhow!("Unsupported entry URL: {}", entry.url),
                );
                continue;
            };
            let (item_tx, item_rx) = mpsc::channel::<ProgressUpdate>(16);
            let fwd = spawn_forwarder(i, total, stats.total_bytes, item_rx, progress.clone());

            let target = match self.api.resolve_short_target(target).await {
                Ok(t) => t,
                Err(e) => {
                    drop(item_tx);
                    let _ = fwd.await;
                    if opts.cancel_token.is_cancelled() {
                        anyhow::bail!("Download cancelled");
                    }
                    stats.record_err(&entry.label, e);
                    continue;
                }
            };

            let res = match target {
                RjTarget::Album(_) => {
                    self.download_album_subdir(
                        &target,
                        SubdirBatch {
                            parent_dir: &collection_dir,
                            used_dirs: &mut used_dirs,
                            reservations: &mut batch_reservations,
                            cover_cache: &mut cover_cache,
                        },
                        opts,
                        item_tx,
                    )
                    .await
                }
                _ => match self.api.fetch_single_item(&target).await {
                    Ok(mut item) => {
                        let prefix_num = u32::try_from(i + 1).unwrap_or(u32::MAX);
                        let prefix = format!("{prefix_num:0width$}", width = pad_width);
                        self.download_item(
                            &mut item,
                            ItemOutput {
                                dir: &collection_dir,
                                filename_prefix: Some(&prefix),
                                used_filenames: Some(&mut used_filenames),
                                batch_reservations: Some(&mut batch_reservations),
                                cover_cache: Some(&mut cover_cache),
                            },
                            opts,
                            item_tx,
                        )
                        .await
                    }
                    Err(e) => {
                        drop(item_tx);
                        Err(e)
                    }
                },
            };

            match res {
                Ok(dl) => stats.record_ok(dl),
                Err(e) => {
                    if opts.cancel_token.is_cancelled() {
                        let _ = fwd.await;
                        anyhow::bail!("Download cancelled");
                    }
                    stats.record_err(&entry.label, e);
                }
            }
            let _ = fwd.await;
        }

        let out = stats.finish(
            collection_dir,
            "Radio Javan download finished without any files",
        )?;
        let _ = progress.send(ProgressUpdate::percent(100.0)).await;
        Ok(out)
    }
}

fn spawn_forwarder(
    index: usize,
    total: usize,
    base_bytes: u64,
    mut item_rx: mpsc::Receiver<ProgressUpdate>,
    progress_tx: mpsc::Sender<ProgressUpdate>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut max_pct = 0.0_f64;
        let mut max_item_bytes = 0_u64;
        while let Some(pu) = item_rx.recv().await {
            if pu.percent >= 0.0 {
                max_pct = max_pct.max(pu.percent.min(100.0));
            }
            if let Some(b) = pu.downloaded_bytes {
                max_item_bytes = max_item_bytes.max(b);
            }
            let overall = (index as f64 / total as f64) * 100.0 + (max_pct / total as f64);
            let cumulative = (base_bytes > 0 || max_item_bytes > 0)
                .then_some(base_bytes.saturating_add(max_item_bytes));
            // Only forward per-item total_bytes/eta_seconds when total == 1 so multi-item
            // collections never misreport a single track's size as the whole collection total.
            let est_total = pu
                .total_bytes
                .filter(|_| total == 1)
                .map(|t| base_bytes.saturating_add(t));
            let eta_seconds = if total == 1 { pu.eta_seconds } else { None };
            let _ = progress_tx
                .send(ProgressUpdate {
                    percent: overall,
                    downloaded_bytes: cumulative,
                    total_bytes: est_total,
                    speed_bps: pu.speed_bps,
                    eta_seconds,
                    phase: pu.phase,
                    ..Default::default()
                })
                .await;
        }
    })
}

#[async_trait]
impl PlatformDownloader for RadioJavanDownloader {
    fn name(&self) -> &str {
        "radiojavan"
    }

    fn can_handle(&self, url: &str) -> bool {
        Self::is_radiojavan_url(url)
    }

    async fn get_media_info(&self, url: &str) -> anyhow::Result<MediaInfo> {
        let target = parse_target(url).ok_or_else(|| anyhow!("Unsupported Radio Javan URL"))?;
        let resolved = self.api.resolve_short_target(target).await?;

        match resolved {
            RjTarget::Song(_) | RjTarget::Podcast(_) | RjTarget::Video(_) => {
                let item = self.api.fetch_single_item(&resolved).await?;
                Ok(item_to_media_info(&item))
            }
            RjTarget::Album(_)
            | RjTarget::PodcastShow(_)
            | RjTarget::Mp3Playlist(_)
            | RjTarget::VideoPlaylist(_)
            | RjTarget::AutoPlaylist(_)
            | RjTarget::Artist { .. } => {
                let col = self.api.fetch_collection(&resolved).await?;
                Ok(collection_to_media_info(&col))
            }
            RjTarget::ShortAlbum(_) | RjTarget::ShortArtist(_) | RjTarget::ShortPodcastShow(_) => {
                Err(anyhow!("Short link could not be resolved"))
            }
        }
    }

    async fn download(
        &self,
        info: &MediaInfo,
        opts: &DownloadOptions,
        progress: mpsc::Sender<ProgressUpdate>,
    ) -> anyhow::Result<DownloadResult> {
        if info.media_type == MediaType::Playlist {
            if let Some(page_url) = opts.page_url.as_deref() {
                if let Some(target) = parse_target(page_url) {
                    let resolved_res = tokio::select! {
                        _ = opts.cancel_token.cancelled() => {
                            anyhow::bail!("Download cancelled");
                        }
                        res = self.api.resolve_short_target(target) => res,
                    };
                    match resolved_res {
                        Ok(resolved) => {
                            return self
                                .download_collection(&resolved, info, opts, progress)
                                .await;
                        }
                        Err(e) => {
                            if opts.cancel_token.is_cancelled() {
                                anyhow::bail!("Download cancelled");
                            }
                            tracing::warn!(
                                "[radiojavan] short-link resolution failed for '{}': {}; falling back to cached entries",
                                page_url,
                                e
                            );
                        }
                    }
                }
            }
            return self
                .download_from_entries_fallback(info, opts, progress)
                .await;
        }

        // Prefer re-fetching from page_url so tags (lyrics, tracklist, album, track #) and CDN links are fresh.
        if let Some(page_url) = opts.page_url.as_deref() {
            if let Some(target) = parse_target(page_url) {
                if matches!(
                    target,
                    RjTarget::Song(_) | RjTarget::Podcast(_) | RjTarget::Video(_)
                ) {
                    let item_res = tokio::select! {
                        _ = opts.cancel_token.cancelled() => {
                            anyhow::bail!("Download cancelled");
                        }
                        res = self.api.fetch_single_item(&target) => res,
                    };
                    match item_res {
                        Ok(mut item) => {
                            return self
                                .download_item(
                                    &mut item,
                                    ItemOutput::single(&opts.output_dir),
                                    opts,
                                    progress,
                                )
                                .await;
                        }
                        Err(e) => {
                            if opts.cancel_token.is_cancelled() {
                                anyhow::bail!("Download cancelled");
                            }
                            tracing::warn!(
                                "[radiojavan] metadata refresh failed for '{}': {}; falling back to cached MediaInfo qualities",
                                page_url,
                                e
                            );
                        }
                    }
                }
            }
        }

        // Fallback: download directly from MediaInfo qualities (e.g. CLI or unit tests without page_url).
        let is_video = info.media_type == MediaType::Video;
        let mut streams = Vec::new();
        for q in &info.available_qualities {
            api::push_unique_stream(&mut streams, stream_from_quality(q, is_video));
        }

        let mut item = RjItem {
            id: String::new(),
            permlink: String::new(),
            kind: if is_video {
                RjItemKind::Video
            } else {
                RjItemKind::Song
            },
            display_title: info.title.clone(),
            author: info.author.clone(),
            duration_seconds: info.duration_seconds,
            thumbnail_url: info.thumbnail_url.clone(),
            canonical_url: String::new(),
            streams,
            audio_meta: (!is_video).then(|| api::RjAudioMeta {
                title: info.title.clone(),
                artist: info.author.clone(),
                album: None,
                album_artist: None,
                track_number: None,
                track_total: None,
                year: None,
                comment: None,
                lyrics: None,
                source_url: opts.page_url.clone(),
                cover_url: info.thumbnail_url.clone(),
            }),
            track_number: None,
            needs_full_meta: false,
        };

        self.download_item(
            &mut item,
            ItemOutput::single(&opts.output_dir),
            opts,
            progress,
        )
        .await
    }
}

fn collection_entries(col: &RjCollection) -> Vec<RjPlaylistEntry> {
    if !col.album_urls.is_empty() {
        return col.album_urls.clone();
    }
    col.items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let label = if col.is_album {
                match item.track_number {
                    Some(n) => format!("{n:02} - {}", item.display_title),
                    None => item.display_title.clone(),
                }
            } else {
                item.display_title.clone()
            };
            RjPlaylistEntry {
                index: u32::try_from(i + 1).unwrap_or(u32::MAX),
                title: label,
                url: item.canonical_url.clone(),
            }
        })
        .collect()
}

fn item_to_media_info(item: &RjItem) -> MediaInfo {
    MediaInfo {
        title: item.display_title.clone(),
        author: item.author.clone(),
        platform: "radiojavan".to_string(),
        duration_seconds: item.duration_seconds,
        thumbnail_url: item.thumbnail_url.clone(),
        available_qualities: item
            .streams
            .iter()
            .map(|s| VideoQuality {
                label: s.label.clone(),
                width: s.width,
                height: s.height,
                url: s.url.clone(),
                format: if s.is_hls {
                    "hls".to_string()
                } else {
                    s.ext.clone()
                },
            })
            .collect(),
        media_type: item.kind.media_type(),
        file_size_bytes: None,
    }
}

fn collection_to_media_info(col: &RjCollection) -> MediaInfo {
    let available_qualities = if !col.album_urls.is_empty() {
        col.album_urls
            .iter()
            .map(|e| VideoQuality {
                label: e.title.clone(),
                width: 0,
                height: 0,
                url: e.url.clone(),
                format: "album".to_string(),
            })
            .collect()
    } else {
        col.items
            .iter()
            .map(|item| VideoQuality {
                label: item.display_title.clone(),
                width: 0,
                height: 0,
                url: item.canonical_url.clone(),
                format: item.kind.as_format_tag().to_string(),
            })
            .collect()
    };

    MediaInfo {
        title: col.title.clone(),
        author: col.author.clone(),
        platform: "radiojavan".to_string(),
        duration_seconds: None,
        thumbnail_url: col.thumbnail_url.clone(),
        available_qualities,
        media_type: MediaType::Playlist,
        file_size_bytes: None,
    }
}

fn cmp_best_audio(a: &RjMediaStream, b: &RjMediaStream) -> Ordering {
    let a_direct = u8::from(!a.is_hls);
    let b_direct = u8::from(!b.is_hls);
    let tbr_cmp = a
        .tbr_kbps
        .unwrap_or(0.0)
        .total_cmp(&b.tbr_kbps.unwrap_or(0.0));
    if tbr_cmp != Ordering::Equal {
        // When both have known bitrates (or one is direct with bitrate vs HLS with None),
        // highest bitrate wins regardless of container.
        if a.tbr_kbps.is_some() || b.tbr_kbps.is_some() {
            return tbr_cmp;
        }
    }
    let a_codec = if matches!(a.ext.as_str(), "m4a" | "aac") {
        2u8
    } else if a.ext == "mp3" {
        1u8
    } else {
        0u8
    };
    let b_codec = if matches!(b.ext.as_str(), "m4a" | "aac") {
        2u8
    } else if b.ext == "mp3" {
        1u8
    } else {
        0u8
    };
    a_direct.cmp(&b_direct).then_with(|| a_codec.cmp(&b_codec))
}

fn cmp_worst_audio(a: &RjMediaStream, b: &RjMediaStream) -> Ordering {
    let a_tbr = a.tbr_kbps.unwrap_or(f64::MAX);
    let b_tbr = b.tbr_kbps.unwrap_or(f64::MAX);
    a_tbr.total_cmp(&b_tbr).then_with(|| {
        // Prefer AAC on bitrate tie (better quality/size ratio) and non-HLS over HLS.
        let a_pref = (
            u8::from(a.is_hls),
            u8::from(!matches!(a.ext.as_str(), "m4a" | "aac")),
        );
        let b_pref = (
            u8::from(b.is_hls),
            u8::from(!matches!(b.ext.as_str(), "m4a" | "aac")),
        );
        a_pref.cmp(&b_pref)
    })
}

fn select_video_by_height(streams: &[RjMediaStream], target_h: u32) -> Option<&RjMediaStream> {
    streams
        .iter()
        .filter(|s| !s.is_hls && s.height > 0 && s.height <= target_h)
        .max_by_key(|s| s.height)
        .or_else(|| {
            streams
                .iter()
                .filter(|s| !s.is_hls && s.height > 0)
                .min_by_key(|s| s.height)
        })
        .or_else(|| {
            streams
                .iter()
                .filter(|s| s.height > 0 && s.height <= target_h)
                .max_by_key(|s| s.height)
        })
}

fn select_stream<'a>(
    streams: &'a [RjMediaStream],
    opts: &DownloadOptions,
) -> Option<&'a RjMediaStream> {
    if streams.is_empty() {
        return None;
    }

    // 1. Explicit format_id from FormatSelector
    if let Some(fid) = opts
        .format_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(m) = streams
            .iter()
            .find(|s| s.format_id.eq_ignore_ascii_case(fid))
        {
            return Some(m);
        }
    }

    let is_audio_only = streams.iter().all(|s| !s.has_video);
    if is_audio_only {
        #[derive(Clone, Copy)]
        enum AudioExtFilter {
            Mp3,
            Aac,
        }

        let mut want_format = opts.audio_format.as_deref().and_then(|s| {
            match s.trim().to_ascii_lowercase().as_str() {
                "m4a" | "aac" => Some(AudioExtFilter::Aac),
                "mp3" => Some(AudioExtFilter::Mp3),
                _ => None,
            }
        });
        let mut want_bitrate: Option<u32> = None;
        let mut want_low = false;

        if let Some(q) = opts
            .quality
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
        {
            if matches!(q.as_str(), "low" | "lq" | "worst") {
                want_low = true;
            }
            for token in q.split(['-', '_', ' ', '/']).filter(|t| !t.is_empty()) {
                match token {
                    "aac" | "m4a" => {
                        want_format.get_or_insert(AudioExtFilter::Aac);
                    }
                    "mp3" => {
                        want_format.get_or_insert(AudioExtFilter::Mp3);
                    }
                    "320" | "320k" | "320kbps" => want_bitrate = Some(320),
                    "256" | "256k" | "256kbps" => want_bitrate = Some(256),
                    "192" | "192k" | "192kbps" => want_bitrate = Some(192),
                    "128" | "128k" | "128kbps" => want_bitrate = Some(128),
                    "96" | "96k" | "96kbps" => want_bitrate = Some(96),
                    _ => {}
                }
            }
        }

        let matches_format = |s: &&RjMediaStream| match want_format {
            Some(AudioExtFilter::Aac) => matches!(s.ext.as_str(), "m4a" | "aac"),
            Some(AudioExtFilter::Mp3) => s.ext == "mp3",
            None => true,
        };
        let pool: Vec<&RjMediaStream> = if want_format.is_some() {
            let filtered: Vec<&RjMediaStream> = streams.iter().filter(matches_format).collect();
            if filtered.is_empty() {
                streams.iter().collect()
            } else {
                filtered
            }
        } else {
            streams.iter().collect()
        };

        if let Some(target_kbps) = want_bitrate {
            if let Some(m) = pool
                .iter()
                .copied()
                .filter(|s| s.tbr_kbps.is_some_and(|b| b.round() as u32 == target_kbps))
                .max_by(|a, b| cmp_best_audio(a, b))
            {
                return Some(m);
            }
            if target_kbps <= 128 {
                want_low = true;
            }
        }

        if want_low {
            return pool.into_iter().min_by(|a, b| cmp_worst_audio(a, b));
        }

        // Default (`auto` / `best` / `highest`): highest bitrate regardless of container; AAC wins ties.
        return pool.into_iter().max_by(|a, b| cmp_best_audio(a, b));
    }

    // Video quality selection
    if let Some(q) = opts
        .quality
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
    {
        if q == "best" || q == "highest" || q == "4k" || q == "2160p" {
            return streams
                .iter()
                .filter(|s| !s.is_hls)
                .max_by_key(|s| s.height)
                .or_else(|| streams.iter().max_by_key(|s| s.height))
                .or_else(|| streams.first());
        }
        if q == "hd" {
            if let Some(m) = streams.iter().find(|s| s.format_id == "hd") {
                return Some(m);
            }
            if let Some(m) = select_video_by_height(streams, 1080) {
                return Some(m);
            }
        }
        if q == "hq" {
            if let Some(m) = streams.iter().find(|s| s.format_id == "hq") {
                return Some(m);
            }
            if let Some(m) = select_video_by_height(streams, 720) {
                return Some(m);
            }
        }
        if q == "sd" || q == "lq" {
            if let Some(m) = streams.iter().find(|s| s.format_id == q) {
                return Some(m);
            }
        }
        if q == "low" || q == "lq" || q == "sd" || q == "worst" {
            return streams
                .iter()
                .filter(|s| !s.is_hls && s.height > 0)
                .min_by_key(|s| s.height)
                .or_else(|| streams.iter().rev().find(|s| !s.is_hls))
                .or_else(|| streams.last());
        }
        if let Ok(h) = q.trim_end_matches('p').parse::<u32>() {
            if let Some(m) = select_video_by_height(streams, h) {
                return Some(m);
            }
        }
    }

    streams
        .iter()
        .filter(|s| !s.is_hls)
        .max_by_key(|s| s.height)
        .or_else(|| streams.first())
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn truncate_utf16(s: &str, max_units: usize) -> &str {
    let mut used = 0usize;
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        let len = ch.len_utf16();
        if used + len > max_units {
            break;
        }
        used += len;
        end = idx + ch.len_utf8();
    }
    &s[..end]
}

fn truncate_utf8(s: &str, max_bytes: usize) -> &str {
    let mut end = 0usize;
    for (idx, ch) in s.char_indices() {
        let next = idx + ch.len_utf8();
        if next > max_bytes {
            break;
        }
        end = next;
    }
    &s[..end]
}

fn utf8_stem_budget(ext: &str, reserve_extra: usize) -> usize {
    let ext_overhead = if ext.is_empty() { 0 } else { 1 + ext.len() };
    MAX_FILENAME_BYTES
        .saturating_sub(ext_overhead.saturating_add(reserve_extra))
        .max(MIN_STEM_BUDGET)
}

fn trim_windows_stem(s: &str) -> &str {
    s.trim_start()
        .trim_end_matches(|c: char| c == '.' || c.is_whitespace())
}

fn stem_budget_for_path(parent_dir: &Path, ext: &str, reserve_extra: usize) -> usize {
    // Windows MAX_PATH counts UTF-16 code units, not Unicode scalar values.
    let dir_units = utf16_len(&parent_dir.to_string_lossy());
    let ext_overhead = if ext.is_empty() {
        0
    } else {
        1 + utf16_len(ext)
    };
    let used = dir_units
        .saturating_add(1)
        .saturating_add(ext_overhead)
        .saturating_add(reserve_extra);
    MAX_WINDOWS_PATH_CHARS
        .saturating_sub(used)
        .clamp(MIN_STEM_BUDGET, MAX_FILENAME_STEM_CHARS)
}

fn find_unique_name<T>(
    stem: &str,
    ext: Option<&str>,
    max_stem_units: usize,
    max_stem_bytes: usize,
    mut try_claim: impl FnMut(String) -> Option<T>,
) -> T {
    let format_name = |s: &str| match ext {
        Some(e) => format!("{s}.{e}"),
        None => s.to_string(),
    };
    let base_stem = sanitize_stem_with_limits(stem, max_stem_units, max_stem_bytes);
    if let Some(claimed) = try_claim(format_name(&base_stem)) {
        return claimed;
    }
    let mut n = 2usize;
    loop {
        let suffix = format!(" ({n})");
        let unit_budget = max_stem_units.saturating_sub(utf16_len(&suffix)).max(1);
        let byte_budget = max_stem_bytes.saturating_sub(suffix.len()).max(1);
        let prefix = sanitize_stem_with_limits(&base_stem, unit_budget, byte_budget);
        let candidate_stem = format!("{prefix}{suffix}");
        if let Some(claimed) = try_claim(format_name(&candidate_stem)) {
            return claimed;
        }
        n += 1;
    }
}

fn reserve_output_entry(
    dir_key: DirKey,
    stem: &str,
    ext: Option<&str>,
    max_stem_units: usize,
    max_stem_bytes: usize,
    mut used_names: Option<&mut HashSet<String>>,
) -> (String, InFlightPathGuard) {
    let ext = ext
        .map(|e| e.trim().trim_start_matches('.'))
        .filter(|e| !e.is_empty());
    let mut active = in_flight_paths().lock().unwrap_or_else(|e| e.into_inner());
    find_unique_name(stem, ext, max_stem_units, max_stem_bytes, |candidate| {
        let lower = candidate.to_lowercase();
        if used_names
            .as_deref()
            .is_some_and(|used| used.contains(&lower))
        {
            return None;
        }
        let key = InFlightPathKey {
            dir: dir_key.clone(),
            filename_lower: lower.clone(),
        };
        if !active.insert(key.clone()) {
            return None;
        }
        if let Some(used) = used_names.as_deref_mut() {
            used.insert(lower);
        }
        Some((candidate, InFlightPathGuard { key: Some(key) }))
    })
}

fn reserve_output_filename(
    dir_key: DirKey,
    stem: &str,
    ext: &str,
    max_stem_units: usize,
    max_stem_bytes: usize,
    used_filenames: Option<&mut HashSet<String>>,
) -> (String, InFlightPathGuard) {
    reserve_output_entry(
        dir_key,
        stem,
        Some(ext),
        max_stem_units,
        max_stem_bytes,
        used_filenames,
    )
}

fn reserve_output_dirname(
    dir_key: DirKey,
    stem: &str,
    max_stem_units: usize,
    used_dirs: Option<&mut HashSet<String>>,
) -> (String, InFlightPathGuard) {
    reserve_output_entry(
        dir_key,
        stem,
        None,
        max_stem_units,
        utf8_stem_budget("", 6),
        used_dirs,
    )
}

#[cfg(test)]
fn unique_with_limits(
    stem: &str,
    ext: Option<&str>,
    max_stem_units: usize,
    max_stem_bytes: usize,
    used: &mut HashSet<String>,
) -> String {
    find_unique_name(stem, ext, max_stem_units, max_stem_bytes, |candidate| {
        used.insert(candidate.to_lowercase()).then_some(candidate)
    })
}

#[cfg(test)]
fn unique_filename_with_bytes(
    stem: &str,
    ext: &str,
    max_stem_units: usize,
    max_stem_bytes: usize,
    used: &mut HashSet<String>,
) -> String {
    unique_with_limits(stem, Some(ext), max_stem_units, max_stem_bytes, used)
}

#[cfg(test)]
fn unique_filename(
    stem: &str,
    ext: &str,
    max_stem_chars: usize,
    used: &mut HashSet<String>,
) -> String {
    unique_filename_with_bytes(stem, ext, max_stem_chars, utf8_stem_budget(ext, 6), used)
}

#[cfg(test)]
fn unique_dirname(stem: &str, max_stem_chars: usize, used: &mut HashSet<String>) -> String {
    unique_with_limits(stem, None, max_stem_chars, utf8_stem_budget("", 6), used)
}

fn is_windows_reserved_name(name: &str) -> bool {
    let base = name
        .split('.')
        .next()
        .unwrap_or(name)
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        base.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

fn sanitize_stem_with_limits(raw: &str, max_units: usize, max_bytes: usize) -> String {
    let unit_limit = max_units.max(1);
    let byte_limit = max_bytes.max(1);
    // Explicitly enable Windows reserved-name rules on all OSes so filenames and tests stay portable.
    let cleaned = sanitize_filename::sanitize_with_options(
        raw,
        sanitize_filename::Options {
            windows: true,
            ..Default::default()
        },
    );
    let trimmed = trim_windows_stem(&cleaned);
    let truncated = truncate_utf8(truncate_utf16(trimmed, unit_limit), byte_limit);
    let final_stem = trim_windows_stem(truncated);
    if final_stem.is_empty() {
        truncate_utf8(truncate_utf16("radiojavan_media", unit_limit), byte_limit).to_string()
    } else if is_windows_reserved_name(final_stem) {
        let mut safe = String::with_capacity(final_stem.len() + 1);
        safe.push('_');
        let inner = truncate_utf8(
            truncate_utf16(final_stem, unit_limit.saturating_sub(1)),
            byte_limit.saturating_sub(1),
        );
        safe.push_str(inner);
        trim_windows_stem(&safe).to_string()
    } else {
        final_stem.to_string()
    }
}

#[cfg(test)]
fn sanitize_stem_with_limit(raw: &str, max_units: usize) -> String {
    sanitize_stem_with_limits(raw, max_units, MAX_FILENAME_BYTES)
}

#[cfg(test)]
fn sanitize_stem(raw: &str) -> String {
    sanitize_stem_with_limit(raw, MAX_FILENAME_STEM_CHARS)
}
