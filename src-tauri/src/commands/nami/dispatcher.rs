#![allow(clippy::all)]
#![allow(warnings)]

use super::args::{
    build_gallery_dl_args, build_yt_dlp_args, GalleryDlArgsOptions, YtDlpArgsOptions,
};
use super::cookies::{resolve_active_cookies, SafeCookieSandbox};
use super::fetcher::{ensure_latest_gallery_dl, resolve_gallery_dl, resolve_yt_dlp};
use super::NamiDownloadOptions;
use libreget_nami::downloader::{run_tier1, Tier1Hooks};
use libreget_nami::filters::{parse_date_boundary, Boundary};
use libreget_nami::{
    MediaItem as Tier1MediaItem, ParsedProfile as Tier1Profile, Platform as Tier1Platform,
    SubDir as Tier1SubDir, Tier1RunRequest,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};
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
        self.cancelled.load(Ordering::SeqCst)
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
        let pid = get_running_downloads()
            .remove(&self.id)
            .and_then(|rd| rd.pid);
        if let (Some(pid), true) = (pid, thread::panicking()) {
            kill_process_tree(pid);
        }
    }
}

pub fn kill_process_tree(pid: u32) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut kill_cmd = Command::new("taskkill");
        kill_cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
        kill_cmd.creation_flags(0x08000000);
        let _ = kill_cmd.output();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("kill")
            .args(["-9", &format!("-{}", pid)])
            .output();
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).output();
    }
}

pub fn cancel_running_download(download_id: &str) -> Result<String, String> {
    let pid = {
        let mut map = get_running_downloads();
        let rd = map
            .get_mut(download_id)
            .ok_or("No running download found for that ID")?;
        rd.cancelled.store(true, Ordering::SeqCst);
        rd.cancel_token.cancel();
        rd.pid
    };
    if let Some(pid) = pid {
        kill_process_tree(pid);
    }
    Ok("Download cancelled".to_string())
}

pub fn detect_platform_name(url: &str) -> &'static str {
    let trimmed = url.trim();
    if !trimmed.contains("://") && !trimmed.contains('/') {
        if let Some((prefix, _)) = trimmed.split_once(':') {
            match prefix.trim().to_ascii_lowercase().as_str() {
                "ig" | "instagram" => return "Instagram",
                "tt" | "tiktok" => return "TikTok",
                "fb" | "facebook" => return "Facebook",
                "x" | "twitter" => return "X",
                _ => {}
            }
        }
    }

    let low = trimmed.to_lowercase();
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
    } else if host == "facebook.com"
        || host.ends_with(".facebook.com")
        || host == "fb.com"
        || host == "fb.watch"
    {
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

pub fn sync_cross_engine_archives(dest_dir: &Path, platform: &str) {
    let ytdlp_path = dest_dir.join(super::args::YTDLP_ARCHIVE);
    let text_path = dest_dir.join("archive.txt");
    let extractor = match platform.trim().to_ascii_lowercase().as_str() {
        "x" | "twitter" => "twitter",
        "instagram" => "instagram",
        "tiktok" => "tiktok",
        "facebook" => "facebook",
        _ => "generic",
    };

    let mut existing_lines = Vec::new();
    let mut ids = BTreeSet::new();

    if let Ok(content) = fs::read_to_string(&ytdlp_path) {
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

    if let Ok(content) = fs::read_to_string(&text_path) {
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
        let ytdlp_out = existing_lines.join("\n") + "\n";
        let synced = ids
            .into_iter()
            .map(|id| format!("{}\n", id))
            .collect::<String>();
        let _ = fs::write(&ytdlp_path, &ytdlp_out);
        let _ = fs::write(&text_path, &synced);
    }
}

pub fn extract_username_generic(url: &str) -> Option<String> {
    let mut trimmed = url.trim().trim_end_matches('/');
    if !trimmed.contains("://") && !trimmed.contains('/') {
        if let Some((prefix, rest)) = trimmed.split_once(':') {
            if matches!(
                prefix.trim().to_ascii_lowercase().as_str(),
                "ig" | "instagram" | "tt" | "tiktok" | "fb" | "facebook" | "x" | "twitter"
            ) {
                trimmed = rest.trim();
            }
        }
    }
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

struct DesktopTier1Hooks {
    app: AppHandle,
    download_id: String,
    numeric_queue_id: Option<u64>,
    page_url: String,
    platform_lower: String,
    username: String,
    base_count: u32,
    stage_index: u32,
    stage_total: u32,
    stage_label: String,
    cancel: CancellationToken,
}

impl Tier1Hooks for DesktopTier1Hooks {
    fn on_progress(&self, ev: libreget_nami::ProgressEvent) {
        if self.cancel.is_cancelled() {
            return;
        }
        if let Some(qid) = self.numeric_queue_id {
            if crate::core::download_log::push_line(qid, &ev.message) {
                let _ = tauri::Emitter::emit(
                    &self.app,
                    "download-log-update",
                    serde_json::json!({ "id": qid, "line": ev.message }),
                );
            }
        }
        let _ = self.app.emit(
            &format!("download_{}", self.download_id),
            DownloadProgress {
                message: ev.message,
                files_downloaded: self.base_count + ev.downloaded,
                stage: Some(self.stage_label.clone()),
                stage_index: Some(self.stage_index),
                stage_total: Some(self.stage_total),
            },
        );
    }

    fn is_duplicate(&self, item: &Tier1MediaItem) -> bool {
        crate::commands::nami::ledger::has_media(&self.platform_lower, &item.id)
    }

    fn on_file_saved(
        &self,
        item: &Tier1MediaItem,
        path: &Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + '_>> {
        let full_path = path.to_path_buf();
        let item_id = item.id.clone();
        Box::pin(async move {
            if self.cancel.is_cancelled() {
                return;
            }
            let size = fs::metadata(&full_path).ok().map(|m| m.len());
            let record = crate::commands::nami::ledger::NamiMediaRecord {
                id: format!("{}_{}", self.platform_lower, item_id),
                platform: self.platform_lower.clone(),
                post_id: item_id,
                author: Some(self.username.clone()),
                url: self.page_url.clone(),
                file_path: full_path.to_string_lossy().to_string(),
                file_size: size,
                sha256: None,
                downloaded_at: chrono::Utc::now().timestamp(),
            };
            let _ = crate::commands::nami::ledger::record_media(&record);
        })
    }
}

pub fn summarize_desktop_outcome(total_files: u32, failures: &[String]) -> DownloadResult {
    if !failures.is_empty() {
        let msg = if total_files > 0 {
            format!(
                "Downloaded {} files, failed stages: {}",
                total_files,
                failures.join("; ")
            )
        } else {
            failures.join("\n")
        };
        DownloadResult {
            success: false,
            message: msg,
            files_count: total_files,
            cancelled: false,
        }
    } else {
        DownloadResult {
            success: true,
            message: if total_files == 0 {
                "Already up to date (no new files)".to_string()
            } else {
                format!(
                    "Download completed successfully. {} files downloaded.",
                    total_files
                )
            },
            files_count: total_files,
            cancelled: false,
        }
    }
}

pub async fn execute_download_workflow(
    app: AppHandle,
    url: String,
    output_dir: String,
    cookies_file: Option<String>,
    content_type: String,
    download_id: String,
    app_data_dir: PathBuf,
    skip_replies: Option<bool>,
    early_exit_threshold: Option<u32>,
) -> Result<DownloadResult, String> {
    execute_download_workflow_with_options(
        app,
        url,
        output_dir,
        cookies_file,
        content_type,
        download_id,
        app_data_dir,
        skip_replies,
        early_exit_threshold,
        NamiDownloadOptions::default(),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn execute_download_workflow_with_options(
    app: AppHandle,
    url: String,
    output_dir: String,
    cookies_file: Option<String>,
    content_type: String,
    download_id: String,
    app_data_dir: PathBuf,
    skip_replies: Option<bool>,
    early_exit_threshold: Option<u32>,
    options: NamiDownloadOptions,
) -> Result<DownloadResult, String> {
    let reg = DownloadRegistration::new(&download_id)?;

    let platform_name = detect_platform_name(&url);
    let plat_lower = platform_name.to_ascii_lowercase();
    let username = extract_username_generic(&url).unwrap_or_else(|| "unknown_user".to_string());
    let numeric_queue_id: Option<u64> = download_id
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse::<u64>()
        .ok();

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

    let since_ts = parse_date_boundary(options.since.as_deref(), Boundary::Since);
    let until_ts = parse_date_boundary(options.until.as_deref(), Boundary::Until);
    let limit = options.limit.filter(|&l| l > 0);
    let resume = options.resume.unwrap_or(true);
    let write_metadata = options.write_metadata.unwrap_or(false);

    let mut total_files = 0u32;
    let mut failures: Vec<String> = Vec::new();
    let mut tier1_handled = false;
    let mut tier1_explicit_auth = false;

    let browser_only_auth_stage = active_cookie_str.is_none()
        && active_browser_arg.is_some()
        && matches!(
            content_type.to_ascii_lowercase().as_str(),
            "stories" | "highlights"
        );

    if !browser_only_auth_stage {
        if let Some(t1_plat) = Tier1Platform::parse(&plat_lower) {
            let mut t1_stages = match content_type.to_ascii_lowercase().as_str() {
                "photos" => vec![Tier1SubDir::Photos],
                "videos" => vec![Tier1SubDir::Videos],
                "stories" => vec![Tier1SubDir::Stories],
                "highlights" => vec![Tier1SubDir::Highlights],
                _ => vec![Tier1SubDir::All],
            };
            if platform_name == "Instagram"
                && active_cookie_str.is_some()
                && content_type.eq_ignore_ascii_case("all")
            {
                t1_stages.push(Tier1SubDir::Stories);
                t1_stages.push(Tier1SubDir::Highlights);
            }

            let base_user_dir = PathBuf::from(&output_dir)
                .join("Nami")
                .join(sanitize_path_component(platform_name))
                .join(sanitize_path_component(&username));
            let state_base = app_data_dir
                .join("state")
                .join(&plat_lower)
                .join(sanitize_path_component(&username));
            let _ = fs::create_dir_all(&state_base);

            let http_client = reqwest::Client::builder()
                .user_agent(super::args::UA)
                .build()
                .unwrap_or_else(|_| reqwest::Client::new());

            let stage_total = t1_stages.len() as u32;
            let mut t1_all_clean = true;

            for (idx, sub_dir) in t1_stages.iter().enumerate() {
                if reg.is_cancelled() || reg.cancel_token.is_cancelled() {
                    return Ok(DownloadResult {
                        success: false,
                        message: "Download cancelled".to_string(),
                        files_count: total_files,
                        cancelled: true,
                    });
                }
                let remaining_limit = limit.map(|l| l.saturating_sub(total_files));
                if remaining_limit == Some(0) {
                    break;
                }

                let stage_key = match sub_dir {
                    Tier1SubDir::All => "all",
                    Tier1SubDir::Photos => "photos",
                    Tier1SubDir::Videos => "videos",
                    Tier1SubDir::Stories => "stories",
                    Tier1SubDir::Highlights => "highlights",
                };
                let (p_dir, v_dir, archive_dir) = if *sub_dir == Tier1SubDir::All {
                    (
                        base_user_dir.join("photos"),
                        base_user_dir.join("videos"),
                        state_base.join("all"),
                    )
                } else {
                    let single = base_user_dir.join(stage_key);
                    (single.clone(), single.clone(), single)
                };
                let checkpoint_dir = state_base.join(stage_key);

                let hooks = Arc::new(DesktopTier1Hooks {
                    app: app.clone(),
                    download_id: download_id.clone(),
                    numeric_queue_id,
                    page_url: url.clone(),
                    platform_lower: plat_lower.clone(),
                    username: username.clone(),
                    base_count: total_files,
                    stage_index: (idx + 1) as u32,
                    stage_total,
                    stage_label: sub_dir.stage_label().to_string(),
                    cancel: reg.cancel_token.clone(),
                });

                let req = Tier1RunRequest {
                    profile: Tier1Profile {
                        platform: t1_plat,
                        username: username.clone(),
                        clean_url: url.clone(),
                    },
                    sub_dir: *sub_dir,
                    photo_dest_dir: p_dir,
                    video_dest_dir: v_dir,
                    archive_dir,
                    checkpoint_dir,
                    cookie_path: active_cookie_str.as_ref().map(PathBuf::from),
                    since: since_ts,
                    until: until_ts,
                    limit: remaining_limit,
                    early_exit_threshold,
                    skip_replies: skip_replies.unwrap_or(true),
                    resume,
                    write_metadata,
                    skip_sleep: false,
                    user_agent: None,
                };

                let t1_res = run_tier1(http_client.clone(), &req, hooks, &reg.cancel_token).await;
                total_files += t1_res.downloaded;
                if t1_res.cancelled {
                    return Ok(DownloadResult {
                        success: false,
                        message: "Download cancelled".to_string(),
                        files_count: total_files,
                        cancelled: true,
                    });
                }
                if let Some(auth_err) = t1_res.auth_error {
                    tier1_explicit_auth = true;
                    t1_all_clean = false;
                    failures.push(format!("{}: {auth_err}", sub_dir.stage_label()));
                    continue;
                }
                if !t1_res.completed_cleanly && t1_res.downloaded == 0 && t1_res.skipped == 0 {
                    t1_all_clean = false;
                    if let Some(err) = t1_res.error {
                        failures.push(format!("Tier 1 ({}): {err}", sub_dir.stage_label()));
                    }
                }
            }

            if t1_all_clean && failures.is_empty() {
                tier1_handled = true;
            }
        }
    }

    let need_instagram_browser_extras = platform_name == "Instagram"
        && active_cookie_str.is_none()
        && active_browser_arg.is_some()
        && content_type.eq_ignore_ascii_case("all");

    if tier1_handled && !need_instagram_browser_extras {
        return Ok(summarize_desktop_outcome(total_files, &failures));
    }
    if tier1_explicit_auth && active_browser_arg.is_none() {
        return Ok(summarize_desktop_outcome(total_files, &failures));
    }

    failures.clear();

    // Tier 2 external engine failover (or browser-only Stories/Highlights)
    let gallery_bin = match resolve_gallery_dl(&app_data_dir) {
        Some(p) => p,
        None => {
            let _ = app.emit(
                &format!("download_{}", download_id),
                DownloadProgress {
                    message: "Provisioning download engine binary...".to_string(),
                    files_downloaded: total_files,
                    stage: Some("Setup".to_string()),
                    stage_index: Some(0),
                    stage_total: Some(1),
                },
            );
            ensure_latest_gallery_dl(&app_data_dir).await?
        }
    };

    let yt_bin = resolve_yt_dlp(&app_data_dir);

    let mut sub_types: Vec<&str> = if tier1_handled && need_instagram_browser_extras {
        vec!["stories", "highlights"]
    } else {
        let mut s: Vec<&str> = match content_type.as_str() {
            "photos" => vec!["photos"],
            "videos" => vec!["videos"],
            "stories" => vec!["stories"],
            "highlights" => vec!["highlights"],
            _ => vec!["photos", "videos"],
        };
        if platform_name == "Instagram" && resolved_cookies.has_cookies() && content_type == "all" {
            s.push("stories");
            s.push("highlights");
        }
        s
    };

    let stage_total = sub_types.len() as u32;

    for (idx, sub_type) in sub_types.drain(..).enumerate() {
        if reg.is_cancelled() {
            return Ok(DownloadResult {
                success: false,
                message: "Download cancelled".to_string(),
                files_count: total_files,
                cancelled: true,
            });
        }
        let remaining_limit = limit.map(|l| l.saturating_sub(total_files));
        if remaining_limit == Some(0) {
            break;
        }

        let stage_index = idx as u32 + 1;
        let stage_label = match sub_type {
            "photos" => "Photos",
            "videos" => "Videos",
            "stories" => "Stories",
            "highlights" => "Highlights",
            _ => "Media",
        };

        let _ = app.emit(
            &format!("download_{}", download_id),
            DownloadProgress {
                message: format!("Starting {}", stage_label),
                files_downloaded: total_files,
                stage: Some(stage_label.to_string()),
                stage_index: Some(stage_index),
                stage_total: Some(stage_total),
            },
        );

        match run_single_stage(
            &app,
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
            options.since.as_deref(),
            options.until.as_deref(),
            remaining_limit,
            write_metadata,
        ) {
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

    Ok(summarize_desktop_outcome(total_files, &failures))
}

#[allow(clippy::too_many_arguments)]
fn run_single_stage(
    app: &AppHandle,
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
    since: Option<&str>,
    until: Option<&str>,
    limit: Option<u32>,
    write_metadata: bool,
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

    let final_dest = PathBuf::from(output_dir)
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
        since,
        until,
        limit,
        write_metadata,
    };
    let gdl_args = build_gallery_dl_args(&gdl_opts);

    let target_context = Some((
        final_dest.clone(),
        platform_name.to_string(),
        username.clone(),
        url.to_string(),
    ));

    let gdl_result = run_process_stream(
        app,
        gallery_bin,
        &gdl_args,
        reg,
        base_count,
        media_type_name,
        stage_index,
        stage_total,
        target_context.clone(),
    )?;

    sync_cross_engine_archives(&final_dest, platform_name);

    if content_type == "videos" && gdl_result.files_count == 0 && !reg.is_cancelled() {
        if let Some(yt_executable) = yt_bin {
            let _ = app.emit(
                &format!("download_{}", reg.id),
                DownloadProgress {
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
                since,
                until,
                limit,
                write_metadata,
            };
            let yt_args = build_yt_dlp_args(&yt_opts);

            let yt_result = run_process_stream(
                app,
                yt_executable,
                &yt_args,
                reg,
                base_count,
                media_type_name,
                stage_index,
                stage_total,
                target_context,
            )?;
            sync_cross_engine_archives(&final_dest, platform_name);
            return Ok(yt_result);
        }
    }

    Ok(gdl_result)
}

fn run_process_stream(
    app: &AppHandle,
    executable: &Path,
    args: &[String],
    reg: &DownloadRegistration,
    base_count: u32,
    stage_label: &str,
    stage_index: u32,
    stage_total: u32,
    target_context: Option<(PathBuf, String, String, String)>,
) -> Result<DownloadResult, String> {
    let mut cmd = Command::new(executable);
    cmd.args(args);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start engine {}: {}", executable.display(), e))?;

    let pid = child.id();
    reg.set_pid(Some(pid));

    if reg.is_cancelled() {
        kill_process_tree(pid);
    }

    let stdout = child.stdout.take().ok_or("Failed to capture stdout")?;
    let stderr = child.stderr.take().ok_or("Failed to capture stderr")?;
    let files_downloaded = Arc::new(AtomicU32::new(0));

    let stdout_handle = {
        let app = app.clone();
        let download_id = reg.id.clone();
        let files_downloaded = files_downloaded.clone();
        let stage_label = stage_label.to_string();
        let numeric_queue_id: Option<u64> = download_id
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .ok();
        thread::spawn(move || {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let trimmed_line = line.trim();
                if !trimmed_line.is_empty() {
                    crate::core::flight_recorder::record(trimmed_line);
                    if let Some(qid) = numeric_queue_id {
                        let should_emit = crate::core::download_log::push_line(qid, trimmed_line);
                        if should_emit {
                            let _ = tauri::Emitter::emit(
                                &app,
                                "download-log-update",
                                serde_json::json!({ "id": qid, "line": trimmed_line }),
                            );
                        }
                    }
                }

                if let Some(pos) = line.find("FILE_OK:") {
                    let raw_target = line[pos + "FILE_OK:".len()..].trim();
                    let count = files_downloaded.fetch_add(1, Ordering::SeqCst) + 1;
                    if let Some((ref dest, ref plat, ref author, ref page_url)) = target_context {
                        let candidate = PathBuf::from(raw_target);
                        let full_path = if candidate.is_absolute() {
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
                            .last()
                            .unwrap_or(stem)
                            .to_string();
                        let record = crate::commands::nami::ledger::NamiMediaRecord {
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
                        let _ = crate::commands::nami::ledger::record_media(&record);
                    }
                    let short_name = Path::new(raw_target)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(raw_target);
                    let _ = app.emit(
                        &format!("download_{}", download_id),
                        DownloadProgress {
                            message: format!("Downloaded: {}", short_name),
                            files_downloaded: base_count + count,
                            stage: Some(stage_label.clone()),
                            stage_index: Some(stage_index),
                            stage_total: Some(stage_total),
                        },
                    );
                } else if line.contains("[download]") && line.contains("Destination:") {
                    let count = files_downloaded.fetch_add(1, Ordering::SeqCst) + 1;
                    if let Some(dest_pos) = line.find("Destination:") {
                        let raw_dest = line[dest_pos + "Destination:".len()..].trim();
                        let full_path = PathBuf::from(raw_dest);
                        let filename = full_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(raw_dest);
                        let size = fs::metadata(&full_path).ok().map(|m| m.len());
                        let stem = Path::new(filename)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or(filename);
                        let post_id = stem
                            .split(['_', '-', ' '])
                            .last()
                            .unwrap_or(stem)
                            .to_string();
                        if let Some((_, ref plat, ref author, ref page_url)) = target_context {
                            let record = crate::commands::nami::ledger::NamiMediaRecord {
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
                            let _ = crate::commands::nami::ledger::record_media(&record);
                        }
                    }
                    let _ = app.emit(
                        &format!("download_{}", download_id),
                        DownloadProgress {
                            message: line.trim().to_string(),
                            files_downloaded: base_count + count,
                            stage: Some(stage_label.clone()),
                            stage_index: Some(stage_index),
                            stage_total: Some(stage_total),
                        },
                    );
                }
            }
        })
    };

    let stderr_tail = Arc::new(Mutex::new(VecDeque::<String>::with_capacity(30)));
    let stderr_handle = {
        let app = app.clone();
        let download_id = reg.id.clone();
        let files_downloaded = files_downloaded.clone();
        let stderr_tail = stderr_tail.clone();
        let stage_label = stage_label.to_string();
        let numeric_queue_id: Option<u64> = download_id
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect::<String>()
            .parse::<u64>()
            .ok();
        thread::spawn(move || {
            let reader = BufReader::new(stderr);
            for line in reader.lines().map_while(Result::ok) {
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                crate::core::flight_recorder::record(trimmed);
                if let Some(qid) = numeric_queue_id {
                    let should_emit = crate::core::download_log::push_line(qid, trimmed);
                    if should_emit {
                        let _ = tauri::Emitter::emit(
                            &app,
                            "download-log-update",
                            serde_json::json!({ "id": qid, "line": trimmed }),
                        );
                    }
                }
                {
                    let mut tail = stderr_tail.lock().unwrap_or_else(|p| p.into_inner());
                    if tail.len() >= 30 {
                        tail.pop_front();
                    }
                    tail.push_back(line.clone());
                }

                let lower = trimmed.to_lowercase();
                if !lower.starts_with("[debug]") && !lower.contains("sleeping") {
                    let count = files_downloaded.load(Ordering::SeqCst);
                    let _ = app.emit(
                        &format!("download_{}", download_id),
                        DownloadProgress {
                            message: trimmed.to_string(),
                            files_downloaded: base_count + count,
                            stage: Some(stage_label.clone()),
                            stage_index: Some(stage_index),
                            stage_total: Some(stage_total),
                        },
                    );
                }
            }
        })
    };

    let status = child
        .wait()
        .map_err(|e| format!("Engine process failed: {}", e))?;

    reg.set_pid(None);
    let _ = stdout_handle.join();
    let _ = stderr_handle.join();

    let final_count = files_downloaded.load(Ordering::SeqCst);

    if reg.is_cancelled() {
        return Ok(DownloadResult {
            success: false,
            message: "Download cancelled".to_string(),
            files_count: final_count,
            cancelled: true,
        });
    }

    let is_up_to_date = status.code() == Some(4);

    if status.success() || final_count > 0 || is_up_to_date {
        Ok(DownloadResult {
            success: true,
            message: if is_up_to_date && final_count == 0 {
                "Already up to date (no new files)".to_string()
            } else {
                format!("Successfully downloaded {} files", final_count)
            },
            files_count: final_count,
            cancelled: false,
        })
    } else {
        let err_tail = stderr_tail.lock().unwrap_or_else(|p| p.into_inner());
        let err_msg = err_tail.iter().cloned().collect::<Vec<_>>().join("\n");
        Ok(DownloadResult {
            success: false,
            message: if !err_msg.is_empty() {
                err_msg
            } else {
                "Download engine exited with error".to_string()
            },
            files_count: final_count,
            cancelled: false,
        })
    }
}
