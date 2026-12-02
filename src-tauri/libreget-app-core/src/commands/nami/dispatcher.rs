#![allow(clippy::all)]

use super::args::{
    build_gallery_dl_args, build_yt_dlp_args, GalleryDlArgsOptions, YtDlpArgsOptions,
};
use super::cookies::resolve_active_cookies;
use super::fetcher::{ensure_latest_gallery_dl, resolve_gallery_dl, resolve_yt_dlp};
use super::ledger::{self, NamiMediaRecord};
use crate::runtime::CoreRuntime;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DownloadResult {
    pub success: bool,
    pub message: String,
    pub files_count: u32,
    pub cancelled: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DownloadProgress {
    pub message: String,
    pub files_downloaded: u32,
    pub stage: Option<String>,
    pub stage_index: Option<u32>,
    pub stage_total: Option<u32>,
}

struct RunningDownload {
    pid: Option<u32>,
    cancelled: Arc<AtomicBool>,
    cancel_token: CancellationToken,
}

static RUNNING_DOWNLOADS: LazyLock<Mutex<HashMap<String, RunningDownload>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn get_running_downloads() -> std::sync::MutexGuard<'static, HashMap<String, RunningDownload>> {
    RUNNING_DOWNLOADS.lock().unwrap_or_else(|p| p.into_inner())
}

pub struct DownloadRegistration {
    pub id: String,
    pub cancelled: Arc<AtomicBool>,
    pub cancel_token: CancellationToken,
}

impl DownloadRegistration {
    pub fn new(id: &str) -> Result<Self, String> {
        let mut map = get_running_downloads();
        if map.contains_key(id) {
            return Err("A download with this ID is already registered".to_string());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel_token = CancellationToken::new();
        map.insert(
            id.to_string(),
            RunningDownload {
                pid: None,
                cancelled: cancelled.clone(),
                cancel_token: cancel_token.clone(),
            },
        );
        Ok(Self {
            id: id.to_string(),
            cancelled,
            cancel_token,
        })
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || self.cancel_token.is_cancelled()
    }

    pub fn set_pid(&self, pid: Option<u32>) {
        let mut map = get_running_downloads();
        if let Some(rd) = map.get_mut(&self.id) {
            rd.pid = pid;
        }
    }
}

impl Drop for DownloadRegistration {
    fn drop(&mut self) {
        let removed = get_running_downloads().remove(&self.id);
        if std::thread::panicking() {
            if let Some(rd) = removed {
                rd.cancel_token.cancel();
                if let Some(pid) = rd.pid {
                    kill_process_tree(pid);
                }
            }
        }
    }
}

pub fn kill_process_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut kill_cmd = std::process::Command::new("taskkill");
        kill_cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
        kill_cmd.creation_flags(0x08000000);
        let _ = kill_cmd.output();
    }
    #[cfg(all(not(target_os = "windows"), not(target_os = "android")))]
    {
        let _ = std::process::Command::new("kill")
            .args(["-9", &format!("-{}", pid)])
            .output();
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .output();
    }
    #[cfg(target_os = "android")]
    {
        let _ = pid;
    }
}

pub fn cancel_running_download(download_id: &str) -> Result<String, String> {
    let (pid, token) = {
        let mut map = get_running_downloads();
        let rd = map
            .get_mut(download_id)
            .ok_or("No running download found for that ID")?;
        rd.cancelled.store(true, Ordering::SeqCst);
        (rd.pid, rd.cancel_token.clone())
    };
    token.cancel();
    if let Some(pid) = pid {
        kill_process_tree(pid);
    }
    Ok("Download cancelled".to_string())
}

pub fn detect_platform_name(url: &str) -> &'static str {
    let low = url.to_lowercase();
    let host = if let Some(after_scheme) = low.split("://").nth(1) {
        after_scheme.split('/').next().unwrap_or("")
    } else {
        low.split('/').next().unwrap_or("")
    };
    let host = host.split(':').next().unwrap_or("");

    if host == "instagram.com" || host.ends_with(".instagram.com") {
        "Instagram"
    } else if host == "tiktok.com" || host.ends_with(".tiktok.com") {
        "TikTok"
    } else if host == "facebook.com" || host.ends_with(".facebook.com") {
        "Facebook"
    } else if host == "x.com"
        || host.ends_with(".x.com")
        || host == "twitter.com"
        || host.ends_with(".twitter.com")
    {
        "X"
    } else {
        "Other"
    }
}

pub fn sanitize_path_component(input: &str) -> String {
    let mut cleaned: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '.' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();

    while cleaned.starts_with('.') || cleaned.starts_with('-') || cleaned.starts_with(' ') {
        cleaned.remove(0);
    }
    while cleaned.ends_with('.') || cleaned.ends_with(' ') {
        cleaned.pop();
    }
    while cleaned.contains("..") {
        cleaned = cleaned.replace("..", "_");
    }
    let trimmed = cleaned.trim().trim_matches('_');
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

pub fn sync_cross_engine_archives(dest_dir: &Path) {
    let ytdlp_path = dest_dir.join(super::args::YTDLP_ARCHIVE);
    let text_path = dest_dir.join("archive.txt");

    let mut ids = std::collections::BTreeSet::new();

    if let Ok(content) = fs::read_to_string(&ytdlp_path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                if let Some(id) = trimmed.split_whitespace().last() {
                    ids.insert(id.to_string());
                }
            }
        }
    }

    if let Ok(content) = fs::read_to_string(&text_path) {
        for line in content.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                if let Some(id) = trimmed.split_whitespace().last() {
                    ids.insert(id.to_string());
                }
            }
        }
    }

    if !ids.is_empty() {
        let synced = ids
            .into_iter()
            .map(|id| format!("{}\n", id))
            .collect::<String>();
        let _ = fs::write(&ytdlp_path, &synced);
        let _ = fs::write(&text_path, &synced);
    }
}

pub fn extract_username_generic(url: &str) -> Option<String> {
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

    let candidate = if trimmed.contains("://") {
        let after_scheme = trimmed.split("://").nth(1).unwrap_or(trimmed);
        let mut parts = after_scheme.split('/');
        parts.next()?;
        parts.next()?
    } else {
        trimmed
    };

    let cleaned = candidate.split(['?', '#']).next()?;
    let cleaned = cleaned.trim_start_matches('@');
    if cleaned.is_empty() || ["p", "reel", "tv", "stories", "highlights"].contains(&cleaned) {
        return None;
    }

    Some(sanitize_path_component(cleaned))
}

pub async fn execute_download_workflow(
    rt: Arc<CoreRuntime>,
    url: String,
    output_dir: String,
    cookies_file: Option<String>,
    content_type: String,
    download_id: String,
    app_data_dir: PathBuf,
    skip_replies: Option<bool>,
    early_exit_threshold: Option<u32>,
) -> Result<DownloadResult, String> {
    let reg = DownloadRegistration::new(&download_id)?;

    // 1. Ensure primary engine exists (auto-fetch / provision if needed)
    let gallery_bin = match resolve_gallery_dl(&app_data_dir).await {
        Some(p) => p,
        None => {
            rt.emit(
                &format!("download_{}", download_id),
                &DownloadProgress {
                    message: "Provisioning download engine...".to_string(),
                    files_downloaded: 0,
                    stage: Some("Setup".to_string()),
                    stage_index: Some(0),
                    stage_total: Some(1),
                },
            );
            ensure_latest_gallery_dl(&app_data_dir).await?
        }
    };

    let yt_bin = resolve_yt_dlp(&app_data_dir).await;

    // 2. Discover and create ephemeral cookie sandbox if cookies exist
    let platform_name = detect_platform_name(&url);

    let browser_setting: Option<String> = {
        let settings_path = app_data_dir.join("app_settings.json");
        fs::read_to_string(&settings_path)
            .ok()
            .and_then(|c| serde_json::from_str::<super::AppSettings>(&c).ok())
            .and_then(|s| s.browser_cookies)
    };

    let resolved_cookies = resolve_active_cookies(
        platform_name,
        cookies_file.as_deref(),
        browser_setting.as_deref(),
        &app_data_dir,
    );

    let active_cookie_str = resolved_cookies
        .cookie_file_path()
        .map(|p| p.to_string_lossy().to_string());
    let active_browser_arg = resolved_cookies.browser_arg().map(|s| s.to_string());

    // 3. Plan stages
    let mut sub_types: Vec<&str> = match content_type.as_str() {
        "photos" => vec!["photos"],
        "videos" => vec!["videos"],
        "stories" => vec!["stories"],
        "highlights" => vec!["highlights"],
        _ => vec!["photos", "videos"],
    };

    if platform_name == "Instagram" && resolved_cookies.has_cookies() && content_type == "all" {
        sub_types.push("stories");
        sub_types.push("highlights");
    }

    let stage_total = sub_types.len() as u32;
    let mut total_files = 0u32;
    let mut failures: Vec<String> = Vec::new();

    for (idx, sub_type) in sub_types.into_iter().enumerate() {
        if reg.is_cancelled() {
            return Ok(DownloadResult {
                success: false,
                message: "Download cancelled".to_string(),
                files_count: total_files,
                cancelled: true,
            });
        }

        let stage_index = idx as u32 + 1;
        let stage_label = match sub_type {
            "photos" => "Photos",
            "videos" => "Videos",
            "stories" => "Stories",
            "highlights" => "Highlights",
            _ => "Media",
        };

        rt.emit(
            &format!("download_{}", download_id),
            &DownloadProgress {
                message: format!("Starting {}", stage_label),
                files_downloaded: total_files,
                stage: Some(stage_label.to_string()),
                stage_index: Some(stage_index),
                stage_total: Some(stage_total),
            },
        );

        match run_single_stage(
            &rt,
            &gallery_bin,
            yt_bin.as_deref(),
            &url,
            &output_dir,
            active_cookie_str.as_deref(),
            active_browser_arg.as_deref(),
            sub_type,
            &reg,
            platform_name,
            total_files,
            stage_index,
            stage_total,
            skip_replies,
            early_exit_threshold,
        )
        .await
        {
            Ok(result) => {
                total_files += result.files_count;
                if result.cancelled || reg.is_cancelled() {
                    return Ok(DownloadResult {
                        success: false,
                        message: "Download cancelled".to_string(),
                        files_count: total_files,
                        cancelled: true,
                    });
                }
                if !result.success {
                    failures.push(format!("{}: {}", sub_type, result.message));
                }
            }
            Err(e) => {
                if reg.is_cancelled() {
                    return Ok(DownloadResult {
                        success: false,
                        message: "Download cancelled".to_string(),
                        files_count: total_files,
                        cancelled: true,
                    });
                }
                failures.push(format!("{}: {}", sub_type, e));
            }
        }
    }

    if reg.is_cancelled() {
        return Ok(DownloadResult {
            success: false,
            message: "Download cancelled".to_string(),
            files_count: total_files,
            cancelled: true,
        });
    }

    if failures.is_empty() || total_files > 0 {
        Ok(DownloadResult {
            success: true,
            message: format!(
                "Download completed successfully. {} files downloaded.",
                total_files
            ),
            files_count: total_files,
            cancelled: false,
        })
    } else {
        Ok(DownloadResult {
            success: false,
            message: failures.join("\n"),
            files_count: total_files,
            cancelled: false,
        })
    }
}

async fn export_virtual_stage_records(
    destination_uri: &str,
    records: &[(NamiMediaRecord, PathBuf)],
) {
    for (record, staged_path) in records {
        if !staged_path.is_file() {
            continue;
        }
        let title = staged_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("nami_media");
        let bucket = format!("Nami_{}", sanitize_path_component(&record.platform));
        if let Some(exported) = crate::providers::app_hooks()
            .post_download_export(staged_path, title, &bucket, destination_uri, true)
            .await
        {
            let mut updated = record.clone();
            updated.file_path = exported.to_string_lossy().to_string();
            let _ = ledger::record_media(&updated);
        }
    }
}

async fn run_single_stage(
    rt: &Arc<CoreRuntime>,
    gallery_bin: &Path,
    yt_bin: Option<&Path>,
    url: &str,
    output_dir: &str,
    cookie_path: Option<&str>,
    browser_cookie_arg: Option<&str>,
    content_type: &str,
    reg: &DownloadRegistration,
    platform_name: &str,
    base_count: u32,
    stage_index: u32,
    stage_total: u32,
    skip_replies: Option<bool>,
    early_exit_threshold: Option<u32>,
) -> Result<DownloadResult, String> {
    if reg.is_cancelled() {
        return Ok(DownloadResult {
            success: false,
            message: "Download cancelled".to_string(),
            files_count: 0,
            cancelled: true,
        });
    }

    let username = extract_username_generic(url).unwrap_or_else(|| "unknown_user".to_string());
    let media_folder = match content_type {
        "photos" => "photos",
        "videos" => "videos",
        "stories" => "stories",
        "highlights" => "highlights",
        _ => "all",
    };

    let virtual_export = libreget_core::fs_paths::is_virtual_output_uri(output_dir);
    let base_output_dir = libreget_core::fs_paths::resolve_local_output_dir(output_dir);

    let final_dest = base_output_dir
        .join("Nami")
        .join(sanitize_path_component(platform_name))
        .join(sanitize_path_component(&username))
        .join(media_folder);

    fs::create_dir_all(&final_dest).map_err(|e| {
        format!(
            "Failed to create output folder {}: {}",
            final_dest.display(),
            e
        )
    })?;

    let media_type_name = match content_type {
        "photos" => "Photos",
        "videos" => "Videos",
        "stories" => "Stories",
        "highlights" => "Highlights",
        _ => "Media",
    };

    // Primary execution via gallery-dl
    let gdl_opts = GalleryDlArgsOptions {
        dest_dir: &final_dest,
        content_type,
        platform: platform_name,
        clean_url: url,
        username: &username,
        cookie_path,
        browser_cookie_arg,
        custom_ua: None,
        proxy: None,
        skip_replies,
        abort_after_duplicates: early_exit_threshold,
    };
    let gdl_args = build_gallery_dl_args(&gdl_opts);

    let target_context = Some((
        final_dest.clone(),
        platform_name.to_string(),
        username.clone(),
        url.to_string(),
    ));

    let (gdl_result, gdl_records) = run_process_stream(
        rt,
        "gallery-dl",
        gallery_bin,
        &gdl_args,
        reg,
        base_count,
        media_type_name,
        stage_index,
        stage_total,
        target_context.clone(),
    )
    .await?;

    sync_cross_engine_archives(&final_dest);
    if virtual_export && !gdl_records.is_empty() {
        export_virtual_stage_records(output_dir, &gdl_records).await;
    }

    // Dual-Engine Fallback for Videos
    if content_type == "videos" && gdl_result.files_count == 0 && !reg.is_cancelled() {
        if let Some(yt_executable) = yt_bin {
            rt.emit(
                &format!("download_{}", reg.id),
                &DownloadProgress {
                    message: "Switching to secondary video engine (yt-dlp)...".to_string(),
                    files_downloaded: base_count,
                    stage: Some(media_type_name.to_string()),
                    stage_index: Some(stage_index),
                    stage_total: Some(stage_total),
                },
            );

            let yt_opts = YtDlpArgsOptions {
                dest_dir: &final_dest,
                platform: platform_name,
                clean_url: url,
                cookie_path,
                browser_cookie_arg,
                proxy: None,
                skip_replies,
                break_on_existing: early_exit_threshold.map(|t| t > 0),
            };
            let yt_args = build_yt_dlp_args(&yt_opts);

            let (yt_result, yt_records) = run_process_stream(
                rt,
                "yt-dlp",
                yt_executable,
                &yt_args,
                reg,
                base_count,
                media_type_name,
                stage_index,
                stage_total,
                target_context,
            )
            .await?;
            sync_cross_engine_archives(&final_dest);
            if virtual_export && !yt_records.is_empty() {
                export_virtual_stage_records(output_dir, &yt_records).await;
            }
            return Ok(yt_result);
        }
    }

    Ok(gdl_result)
}

struct StreamTracker {
    rt: Arc<CoreRuntime>,
    download_id: String,
    numeric_queue_id: Option<u64>,
    base_count: u32,
    stage_label: String,
    stage_index: u32,
    stage_total: u32,
    target_context: Option<(PathBuf, String, String, String)>,
    files_downloaded: AtomicU32,
    stderr_tail: Mutex<VecDeque<String>>,
    recorded_files: Mutex<Vec<(NamiMediaRecord, PathBuf)>>,
}

impl StreamTracker {
    fn emit_log(&self, line: &str) {
        crate::core::flight_recorder::record(line);
        if let Some(qid) = self.numeric_queue_id {
            let should_emit = crate::core::download_log::push_line(qid, line);
            if should_emit {
                self.rt.emit(
                    "download-log-update",
                    &serde_json::json!({ "id": qid, "line": line }),
                );
            }
        }
    }

    fn record_downloaded_path(&self, raw_target: &str, resolve_relative_to_dest: bool) {
        if let Some((ref dest, ref plat, ref author, ref page_url)) = self.target_context {
            let candidate = PathBuf::from(raw_target);
            let full_path = if !resolve_relative_to_dest || candidate.is_absolute() {
                candidate
            } else {
                dest.join(&candidate)
            };
            let file_name = full_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(raw_target);
            let size = fs::metadata(&full_path).ok().map(|m| m.len());
            let stem = Path::new(file_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(file_name);
            let post_id = stem
                .split(['_', '-', ' '])
                .next_back()
                .unwrap_or(stem)
                .to_string();
            let record = NamiMediaRecord {
                id: format!("{}_{}", plat.to_lowercase(), stem),
                platform: plat.to_lowercase(),
                post_id,
                author: Some(author.clone()),
                url: page_url.clone(),
                file_path: full_path.to_string_lossy().to_string(),
                file_size: size,
                sha256: None,
                downloaded_at: chrono::Utc::now().timestamp(),
            };
            let _ = ledger::record_media(&record);
            if let Ok(mut list) = self.recorded_files.lock() {
                list.push((record, full_path));
            }
        }
    }

    fn handle_stdout_line(&self, line: &str) {
        let trimmed_line = line.trim();
        if !trimmed_line.is_empty() {
            self.emit_log(trimmed_line);
        }

        if let Some(pos) = line.find("FILE_OK:") {
            let raw_target = line[pos + "FILE_OK:".len()..].trim();
            let count = self.files_downloaded.fetch_add(1, Ordering::SeqCst) + 1;
            self.record_downloaded_path(raw_target, true);
            let short_name = Path::new(raw_target)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(raw_target);
            self.rt.emit(
                &format!("download_{}", self.download_id),
                &DownloadProgress {
                    message: format!("Downloaded: {}", short_name),
                    files_downloaded: self.base_count + count,
                    stage: Some(self.stage_label.clone()),
                    stage_index: Some(self.stage_index),
                    stage_total: Some(self.stage_total),
                },
            );
        } else if line.contains("[download]") && line.contains("Destination:") {
            let count = self.files_downloaded.fetch_add(1, Ordering::SeqCst) + 1;
            if let Some(dest_pos) = line.find("Destination:") {
                let raw_dest = line[dest_pos + "Destination:".len()..].trim();
                self.record_downloaded_path(raw_dest, false);
            }
            self.rt.emit(
                &format!("download_{}", self.download_id),
                &DownloadProgress {
                    message: trimmed_line.to_string(),
                    files_downloaded: self.base_count + count,
                    stage: Some(self.stage_label.clone()),
                    stage_index: Some(self.stage_index),
                    stage_total: Some(self.stage_total),
                },
            );
        }
    }

    fn handle_stderr_line(&self, line: &str) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        self.emit_log(trimmed);
        {
            let mut tail = self.stderr_tail.lock().unwrap_or_else(|p| p.into_inner());
            if tail.len() >= 30 {
                tail.pop_front();
            }
            tail.push_back(line.to_string());
        }

        let lower = trimmed.to_lowercase();
        if !lower.starts_with("[debug]") && !lower.contains("sleeping") {
            let count = self.files_downloaded.load(Ordering::SeqCst);
            self.rt.emit(
                &format!("download_{}", self.download_id),
                &DownloadProgress {
                    message: trimmed.to_string(),
                    files_downloaded: self.base_count + count,
                    stage: Some(self.stage_label.clone()),
                    stage_index: Some(self.stage_index),
                    stage_total: Some(self.stage_total),
                },
            );
        }
    }
}

async fn run_process_stream(
    rt: &Arc<CoreRuntime>,
    tool_name: &str,
    executable: &Path,
    args: &[String],
    reg: &DownloadRegistration,
    base_count: u32,
    stage_label: &str,
    stage_index: u32,
    stage_total: u32,
    target_context: Option<(PathBuf, String, String, String)>,
) -> Result<(DownloadResult, Vec<(NamiMediaRecord, PathBuf)>), String> {
    let numeric_queue_id: Option<u64> = reg
        .id
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse::<u64>()
        .ok();

    let tracker = Arc::new(StreamTracker {
        rt: rt.clone(),
        download_id: reg.id.clone(),
        numeric_queue_id,
        base_count,
        stage_label: stage_label.to_string(),
        stage_index,
        stage_total,
        target_context,
        files_downloaded: AtomicU32::new(0),
        stderr_tail: Mutex::new(VecDeque::with_capacity(30)),
        recorded_files: Mutex::new(Vec::new()),
    });

    let (status_ok, status_code) =
        if let Some(runner) = libreget_core::core::external_runner::external_runner() {
            let t_out = tracker.clone();
            let on_stdout: libreget_core::core::external_runner::LineCallback =
                Box::new(move |line: &str| t_out.handle_stdout_line(line));
            let t_err = tracker.clone();
            let on_stderr: libreget_core::core::external_runner::LineCallback =
                Box::new(move |line: &str| t_err.handle_stderr_line(line));
            let out = runner
                .run_streaming(
                    tool_name,
                    args,
                    reg.cancel_token.clone(),
                    on_stdout,
                    on_stderr,
                )
                .await
                .map_err(|e| format!("Failed to start {} on external runner: {}", tool_name, e))?;
            (out.success, out.exit_code)
        } else {
            run_native_process_stream(executable, args, reg, tracker.clone()).await?
        };

    let final_count = tracker.files_downloaded.load(Ordering::SeqCst);
    let recorded = tracker
        .recorded_files
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    if reg.is_cancelled() {
        return Ok((
            DownloadResult {
                success: false,
                message: "Download cancelled".to_string(),
                files_count: final_count,
                cancelled: true,
            },
            recorded,
        ));
    }

    let is_up_to_date = status_code == Some(4);

    let result = if status_ok || final_count > 0 || is_up_to_date {
        DownloadResult {
            success: true,
            message: if is_up_to_date && final_count == 0 {
                "Already up to date (no new files)".to_string()
            } else {
                format!("Successfully downloaded {} files", final_count)
            },
            files_count: final_count,
            cancelled: false,
        }
    } else {
        let err_tail = tracker
            .stderr_tail
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        let err_msg = err_tail.iter().cloned().collect::<Vec<_>>().join("\n");
        DownloadResult {
            success: false,
            message: if !err_msg.is_empty() {
                err_msg
            } else {
                "Download engine exited with error".to_string()
            },
            files_count: final_count,
            cancelled: false,
        }
    };

    Ok((result, recorded))
}

async fn run_native_process_stream(
    executable: &Path,
    args: &[String],
    reg: &DownloadRegistration,
    tracker: Arc<StreamTracker>,
) -> Result<(bool, Option<i32>), String> {
    let exe = executable.to_path_buf();
    let args = args.to_vec();
    let download_id = reg.id.clone();
    let cancelled = reg.cancelled.clone();
    let cancel_token = reg.cancel_token.clone();

    tokio::task::spawn_blocking(move || {
        use std::process::{Command, Stdio};

        let mut cmd = Command::new(&exe);
        cmd.args(&args);
        cmd.stdin(Stdio::null());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Failed to start engine {}: {}", exe.display(), e))?;

        let pid = child.id();
        {
            let mut map = get_running_downloads();
            if let Some(rd) = map.get_mut(&download_id) {
                rd.pid = Some(pid);
            }
        }

        if cancelled.load(Ordering::SeqCst) || cancel_token.is_cancelled() {
            kill_process_tree(pid);
        }

        let stdout = child.stdout.take().ok_or("Failed to capture stdout")?;
        let stderr = child.stderr.take().ok_or("Failed to capture stderr")?;

        let t_out = tracker.clone();
        let stdout_handle = std::thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                t_out.handle_stdout_line(&line);
            }
        });

        let t_err = tracker;
        let stderr_handle = std::thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                t_err.handle_stderr_line(&line);
            }
        });

        let status = child
            .wait()
            .map_err(|e| format!("Engine process failed: {}", e))?;

        {
            let mut map = get_running_downloads();
            if let Some(rd) = map.get_mut(&download_id) {
                rd.pid = None;
            }
        }
        let _ = stdout_handle.join();
        let _ = stderr_handle.join();

        Ok((status.success(), status.code()))
    })
    .await
    .map_err(|e| format!("Process task failed: {}", e))?
}
