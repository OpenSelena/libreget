use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use libreget_app_core::commands::{dependencies, downloads, nami, settings};
use libreget_app_core::cookies::commands as cookie_commands;
use libreget_app_core::core::queue::{
    emit_queue_state_from_state, set_queue_observer, start_scheduler, DownloadQueue, QueueItemInfo,
    QueueObserver, QueueStatus,
};
use libreget_app_core::providers::{
    install_default_core_providers, set_app_hooks, AppHooks,
};
use libreget_app_core::storage::config::{load_settings_standalone, save_settings_standalone};
use libreget_app_core::{AppState, CoreRuntime, EventSink};
use libreget_core::core::external_runner::{
    set_external_runner, ExternalRunner, LineCallback, RunnerOutput,
};
use libreget_core::core::registry::PlatformRegistry;
use libreget_core::fs_paths::{
    has_custom_paths, is_virtual_output_uri, set_app_paths, AndroidPaths,
    ANDROID_MEDIA_DEFAULT_URI,
};
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;
use tokio_util::sync::CancellationToken;

uniffi::setup_scaffolding!();

static SHARED_RUNTIME: OnceLock<Arc<Runtime>> = OnceLock::new();
static RUN_ID_SEQ: AtomicU64 = AtomicU64::new(1);
static FG_GENERATION: AtomicU64 = AtomicU64::new(0);
static LAST_FG_ACTIVE: AtomicU64 = AtomicU64::new(0);
static LAST_FG_UPDATE_MS: AtomicU64 = AtomicU64::new(0);

fn shared_runtime() -> Result<Arc<Runtime>, FfiError> {
    if let Some(rt) = SHARED_RUNTIME.get() {
        return Ok(Arc::clone(rt));
    }
    let created = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("libreget-ffi")
            .build()
            .map_err(ffi_err)?,
    );
    let _ = SHARED_RUNTIME.set(Arc::clone(&created));
    Ok(SHARED_RUNTIME.get().map(Arc::clone).unwrap_or(created))
}

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum FfiError {
    #[error("{msg}")]
    Message { msg: String },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for FfiError {
    fn from(err: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Message { msg: err.reason }
    }
}

fn ffi_err(err: impl std::fmt::Display) -> FfiError {
    FfiError::Message {
        msg: err.to_string(),
    }
}

fn to_json<T: Serialize + ?Sized>(value: &T) -> Result<String, FfiError> {
    serde_json::to_string(value).map_err(ffi_err)
}

#[derive(Debug, Clone, Default, Serialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct NativeProcessCapabilities {
    pub ytdlp_ready: bool,
    pub ffmpeg_ready: bool,
    pub ffprobe_ready: bool,
    pub quickjs_ready: bool,
    pub gallerydl_ready: bool,
    pub ytdlp_error: Option<String>,
    pub ffmpeg_error: Option<String>,
    pub gallerydl_error: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NativeProcessResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NativeUpdateResult {
    pub status: String,
    pub version: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct NativeContentStat {
    pub size_bytes: u64,
    pub mime_type: String,
}

#[derive(uniffi::Object)]
pub struct ProcessLineCallback {
    on_stdout: Mutex<LineCallback>,
    on_stderr: Mutex<LineCallback>,
}

#[uniffi::export]
impl ProcessLineCallback {
    pub fn emit_stdout(&self, line: String) {
        if let Ok(mut cb) = self.on_stdout.lock() {
            cb(&line);
        }
    }

    pub fn emit_stderr(&self, line: String) {
        if let Ok(mut cb) = self.on_stderr.lock() {
            cb(&line);
        }
    }
}

#[uniffi::export(with_foreign)]
pub trait NativeProcessBridge: Send + Sync {
    fn capabilities(&self) -> Result<NativeProcessCapabilities, FfiError>;
    fn is_available(&self, tool: String) -> Result<bool, FfiError>;
    fn tool_version(&self, tool: String) -> Result<Option<String>, FfiError>;
    fn execute(
        &self,
        run_id: String,
        tool: String,
        args: Vec<String>,
        stream_lines: bool,
        line_cb: Option<Arc<ProcessLineCallback>>,
    ) -> Result<NativeProcessResult, FfiError>;
    fn cancel(&self, run_id: String) -> Result<(), FfiError>;
    fn update_ytdlp(&self, channel: Option<String>) -> Result<NativeUpdateResult, FfiError>;
    fn update_gallery_dl(&self) -> Result<NativeUpdateResult, FfiError>;
}

#[uniffi::export(with_foreign)]
pub trait NativeStorageBridge: Send + Sync {
    fn export_to_media_store(
        &self,
        source_path: String,
        title: String,
        platform: String,
        dest_uri: String,
        organize_by_platform: bool,
    ) -> Result<Option<String>, FfiError>;
    fn write_content_uri(&self, uri: String, data: Vec<u8>) -> Result<(), FfiError>;
    fn stat_content_uri(&self, uri: String) -> Result<Option<NativeContentStat>, FfiError>;
    fn read_content_uri_chunk(
        &self,
        uri: String,
        offset: u64,
        len: u32,
    ) -> Result<Option<Vec<u8>>, FfiError>;
    fn reveal_file(&self, path: String) -> Result<(), FfiError>;
    fn open_path_default(&self, path: String) -> Result<(), FfiError>;
}

#[uniffi::export(with_foreign)]
pub trait NativeAuthBridge: Send + Sync {
    fn open_auth_webview(&self, request_json: String) -> Result<String, FfiError>;
}

#[uniffi::export(with_foreign)]
pub trait NativeServiceBridge: Send + Sync {
    fn sync_foreground(
        &self,
        active_count: u32,
        avg_percent: f64,
        speed_bps: f64,
        active_title: Option<String>,
        prevent_sleep: bool,
    ) -> Result<(), FfiError>;
}

#[uniffi::export(with_foreign)]
pub trait EngineEventListener: Send + Sync {
    fn on_event(&self, event_name: String, payload_json: String) -> Result<(), FfiError>;
}

struct ForeignEventSink {
    listener: Arc<dyn EngineEventListener>,
}

impl EventSink for ForeignEventSink {
    fn emit_value(&self, event: &str, payload: serde_json::Value) {
        if let Ok(json) = serde_json::to_string(&payload) {
            let _ = self.listener.on_event(event.to_string(), json);
        }
    }
}

struct NativeExternalRunner {
    bridge: Arc<dyn NativeProcessBridge>,
}

impl NativeExternalRunner {
    async fn run_impl(
        &self,
        tool: &str,
        args: &[String],
        stream_lines: bool,
        line_cb: Option<Arc<ProcessLineCallback>>,
        cancel: Option<CancellationToken>,
    ) -> anyhow::Result<RunnerOutput> {
        let run_id = format!("run_{}", RUN_ID_SEQ.fetch_add(1, Ordering::Relaxed));
        let cancel_task = cancel.as_ref().map(|token| {
            let token = token.clone();
            let bridge = Arc::clone(&self.bridge);
            let cancel_id = run_id.clone();
            tokio::spawn(async move {
                token.cancelled().await;
                let _ = tokio::task::spawn_blocking(move || bridge.cancel(cancel_id)).await;
            })
        });

        let bridge = Arc::clone(&self.bridge);
        let tool_owned = tool.to_string();
        let args_owned = args.to_vec();
        let result = tokio::task::spawn_blocking(move || {
            bridge.execute(run_id, tool_owned, args_owned, stream_lines, line_cb)
        })
        .await
        .map_err(|e| anyhow::anyhow!("Process task panicked: {}", e))?
        .map_err(|e| anyhow::anyhow!("{}", e))?;

        if let Some(handle) = cancel_task {
            handle.abort();
        }

        Ok(RunnerOutput {
            success: result.success,
            exit_code: result.exit_code,
            stdout: result.stdout,
            stderr: result.stderr,
        })
    }
}

#[async_trait]
impl ExternalRunner for NativeExternalRunner {
    async fn is_available(&self, tool: &str) -> bool {
        let bridge = Arc::clone(&self.bridge);
        let tool_owned = tool.to_string();
        tokio::task::spawn_blocking(move || bridge.is_available(tool_owned))
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(false)
    }

    fn is_available_sync(&self, tool: &str) -> bool {
        self.bridge
            .is_available(tool.to_string())
            .unwrap_or(false)
    }

    async fn version(&self, tool: &str) -> Option<String> {
        let bridge = Arc::clone(&self.bridge);
        let tool_owned = tool.to_string();
        tokio::task::spawn_blocking(move || bridge.tool_version(tool_owned))
            .await
            .ok()
            .and_then(Result::ok)
            .flatten()
    }

    async fn update_tool(
        &self,
        tool: &str,
        channel: Option<&str>,
    ) -> anyhow::Result<Option<String>> {
        let bridge = Arc::clone(&self.bridge);
        let channel_owned = channel.map(str::to_string);
        let res = match tool {
            "yt-dlp" => {
                tokio::task::spawn_blocking(move || bridge.update_ytdlp(channel_owned)).await
            }
            "gallery-dl" => {
                tokio::task::spawn_blocking(move || bridge.update_gallery_dl()).await
            }
            _ => anyhow::bail!("Updating '{}' is not supported on mobile", tool),
        }
        .map_err(|e| anyhow::anyhow!("Update task panicked: {}", e))?
        .map_err(|e| anyhow::anyhow!("{}", e))?;

        if res.status == "ERROR" {
            let msg = res
                .error
                .unwrap_or_else(|| format!("{} update failed", tool));
            anyhow::bail!("{}", msg);
        }
        Ok(res.version)
    }

    async fn run(
        &self,
        tool: &str,
        args: &[String],
        cancel: Option<CancellationToken>,
    ) -> anyhow::Result<RunnerOutput> {
        self.run_impl(tool, args, false, None, cancel).await
    }

    async fn run_streaming(
        &self,
        tool: &str,
        args: &[String],
        cancel: CancellationToken,
        on_stdout: LineCallback,
        on_stderr: LineCallback,
    ) -> anyhow::Result<RunnerOutput> {
        let line_cb = Arc::new(ProcessLineCallback {
            on_stdout: Mutex::new(on_stdout),
            on_stderr: Mutex::new(on_stderr),
        });
        self.run_impl(tool, args, true, Some(line_cb), Some(cancel))
            .await
    }
}

#[derive(Debug, Deserialize)]
struct AuthCookiePayload {
    name: String,
    value: String,
}

#[derive(Debug, Deserialize)]
struct AuthWebViewResultPayload {
    #[serde(default)]
    cookies: Vec<AuthCookiePayload>,
}

struct NativeAndroidHooks {
    storage: Arc<dyn NativeStorageBridge>,
    auth: Arc<dyn NativeAuthBridge>,
}

#[async_trait]
impl AppHooks for NativeAndroidHooks {
    fn cancel_fallback_download(&self, download_id: u64) -> bool {
        nami::dispatcher::cancel_running_download(&download_id.to_string()).is_ok()
    }

    async fn bilibili_webview_auth(&self) -> Result<Vec<(String, String)>, String> {
        let request = serde_json::json!({
            "url": "https://passport.bilibili.com/login",
            "title": "Sign in to Bilibili",
            "cookieDomains": [
                ".bilibili.com",
                "passport.bilibili.com",
                "www.bilibili.com"
            ],
            "waitForCookie": "SESSDATA",
            "timeoutSecs": 180,
            "incognito": false
        });
        let req_json = request.to_string();
        let auth = Arc::clone(&self.auth);
        let raw_result = tokio::task::spawn_blocking(move || auth.open_auth_webview(req_json))
            .await
            .map_err(|e| format!("Auth task failed: {}", e))?
            .map_err(|e| format!("errors.bilibili.network_failed: {}", e))?;

        let parsed: AuthWebViewResultPayload = serde_json::from_str(&raw_result)
            .map_err(|e| format!("errors.bilibili.network_failed: {}", e))?;

        Ok(parsed
            .cookies
            .into_iter()
            .filter(|c| {
                matches!(
                    c.name.as_str(),
                    "SESSDATA" | "bili_jct" | "DedeUserID" | "DedeUserID__ckMd5" | "sid"
                )
            })
            .map(|c| (c.name, c.value))
            .collect())
    }

    async fn post_download_export(
        &self,
        file_path: &Path,
        title: &str,
        platform: &str,
        destination_uri: &str,
        organize_by_platform: bool,
    ) -> Option<PathBuf> {
        let trimmed = destination_uri.trim();
        if !trimmed.is_empty() && !is_virtual_output_uri(trimmed) {
            return None;
        }
        let storage = Arc::clone(&self.storage);
        let source_path = file_path.to_string_lossy().to_string();
        let title_owned = title.to_string();
        let platform_owned = platform.to_string();
        let dest_owned = destination_uri.to_string();
        let exported = tokio::task::spawn_blocking(move || {
            storage.export_to_media_store(
                source_path,
                title_owned,
                platform_owned,
                dest_owned,
                organize_by_platform,
            )
        })
        .await
        .ok()
        .and_then(Result::ok)
        .flatten();

        exported.map(PathBuf::from)
    }

    async fn reveal_file(&self, path: &str) -> Result<(), String> {
        let storage = Arc::clone(&self.storage);
        let path_owned = path.to_string();
        tokio::task::spawn_blocking(move || storage.reveal_file(path_owned))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())
    }

    async fn open_path_default(&self, path: &str) -> Result<(), String> {
        let storage = Arc::clone(&self.storage);
        let path_owned = path.to_string();
        tokio::task::spawn_blocking(move || storage.open_path_default(path_owned))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())
    }

    async fn write_content_uri(&self, uri: &str, data: &[u8]) -> Result<(), String> {
        let storage = Arc::clone(&self.storage);
        let uri_owned = uri.to_string();
        let bytes = data.to_vec();
        tokio::task::spawn_blocking(move || storage.write_content_uri(uri_owned, bytes))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())
    }

    fn content_uri_stat(&self, uri: &str) -> Option<(u64, String)> {
        self.storage
            .stat_content_uri(uri.to_string())
            .ok()
            .flatten()
            .map(|s| (s.size_bytes, s.mime_type))
    }

    fn content_uri_read_chunk(&self, uri: &str, offset: u64, len: usize) -> Option<Vec<u8>> {
        let clamped_len = u32::try_from(len).unwrap_or(u32::MAX);
        self.storage
            .read_content_uri_chunk(uri.to_string(), offset, clamped_len)
            .ok()
            .flatten()
    }
}

struct NativeQueueObserver {
    rt: Arc<CoreRuntime>,
    service: Arc<dyn NativeServiceBridge>,
}

impl QueueObserver for NativeQueueObserver {
    fn on_queue_state_updated(&self, state: &[QueueItemInfo]) {
        let active_items: Vec<&QueueItemInfo> = state
            .iter()
            .filter(|i| i.status == QueueStatus::Active)
            .collect();
        let active_count = active_items.len() as u32;
        let prev_active = LAST_FG_ACTIVE.swap(active_count as u64, Ordering::Relaxed) as u32;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let last_ms = LAST_FG_UPDATE_MS.load(Ordering::Relaxed);

        if active_count == 0 && prev_active == 0 {
            return;
        }
        if active_count > 0 && active_count == prev_active && now_ms.saturating_sub(last_ms) < 500
        {
            return;
        }
        LAST_FG_UPDATE_MS.store(now_ms, Ordering::Relaxed);

        let avg_percent = if !active_items.is_empty() {
            active_items.iter().map(|i| i.percent).sum::<f64>() / active_items.len() as f64
        } else {
            0.0
        };
        let total_speed: f64 = active_items.iter().map(|i| i.speed_bytes_per_sec).sum();
        let active_title = active_items.first().map(|i| i.title.clone());
        let prevent_sleep = self.rt.load_settings().advanced.prevent_sleep;

        let gen_id = FG_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let service = Arc::clone(&self.service);
        self.rt.spawn(async move {
            if FG_GENERATION.load(Ordering::SeqCst) != gen_id {
                return;
            }
            let _ = tokio::task::spawn_blocking(move || {
                service.sync_foreground(
                    active_count,
                    avg_percent,
                    total_speed,
                    active_title,
                    prevent_sleep,
                )
            })
            .await;
        });
    }
}

fn build_mobile_registry(
    torrent_session: Arc<tokio::sync::Mutex<Option<Arc<librqbit::Session>>>>,
) -> PlatformRegistry {
    let mut registry = PlatformRegistry::new();
    // gallery-dl first: it claims bulk-listing URLs (profiles, subreddits)
    // that the single-post Twitter/Reddit downloaders would otherwise match
    registry.register(Arc::new(
        libreget_core::platforms::GalleryDlDownloader::new(),
    ));
    registry.register(Arc::new(
        libreget_core::platforms::InstagramDownloader::new(),
    ));
    registry.register(Arc::new(libreget_core::platforms::ThreadsDownloader::new()));
    registry.register(Arc::new(
        libreget_core::platforms::PinterestDownloader::new(),
    ));
    registry.register(Arc::new(libreget_core::platforms::TikTokDownloader::new()));
    registry.register(Arc::new(libreget_core::platforms::TwitterDownloader::new()));
    registry.register(Arc::new(
        libreget_core::platforms::TwitchClipsDownloader::new(),
    ));
    registry.register(Arc::new(libreget_core::platforms::BlueskyDownloader::new()));
    registry.register(Arc::new(libreget_core::platforms::RedditDownloader::new()));
    registry.register(Arc::new(libreget_core::platforms::YouTubeDownloader::new()));
    registry.register(Arc::new(libreget_core::platforms::VimeoDownloader::new()));
    registry.register(Arc::new(libreget_core::platforms::BilibiliDownloader::new()));
    registry.register(Arc::new(libreget_core::platforms::DouyinDownloader::new()));
    registry.register(Arc::new(
        libreget_app_core::platforms::MagnetDownloader::new(torrent_session),
    ));
    registry.register(Arc::new(libreget_core::platforms::P2pDownloader::new()));
    registry.register(Arc::new(libreget_core::platforms::GdocsDownloader::new()));
    registry.register(Arc::new(
        libreget_core::platforms::DirectFileDownloader::new(),
    ));
    registry.register(Arc::new(
        libreget_core::platforms::GenericYtdlpDownloader::new(),
    ));
    registry
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EnqueueDownloadRequest {
    url: String,
    #[serde(default)]
    output_dir: Option<String>,
    #[serde(default)]
    download_mode: Option<String>,
    #[serde(default)]
    quality: Option<String>,
    #[serde(default)]
    format_id: Option<String>,
    #[serde(default)]
    referer: Option<String>,
    #[serde(default)]
    cookie_slug: Option<String>,
    #[serde(default)]
    time_range: Option<String>,
    #[serde(default)]
    playlist_items: Option<Vec<u32>>,
    #[serde(default)]
    torrent_files: Option<Vec<usize>>,
    #[serde(default)]
    scheduled_at: Option<u64>,
    #[serde(default)]
    stop_at: Option<u64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RuntimeStatusSnapshot {
    platform: &'static str,
    version: &'static str,
    paths_initialized: bool,
    capabilities: NativeProcessCapabilities,
    registered_platforms: Vec<String>,
}

#[derive(uniffi::Object)]
pub struct LibreGetEngine {
    tokio_rt: Arc<Runtime>,
    core_rt: Arc<CoreRuntime>,
    state: Arc<AppState>,
    process_bridge: Arc<dyn NativeProcessBridge>,
}

impl LibreGetEngine {
    async fn on_tokio<F, T>(&self, fut: F) -> Result<T, FfiError>
    where
        F: std::future::Future<Output = Result<T, String>> + Send + 'static,
        T: Send + 'static,
    {
        self.tokio_rt
            .spawn(fut)
            .await
            .map_err(ffi_err)?
            .map_err(ffi_err)
    }

    fn resolve_output_dir(&self, requested: Option<String>) -> String {
        if let Some(dir) = requested.filter(|s| !s.trim().is_empty()) {
            return dir;
        }
        let configured = self
            .core_rt
            .load_settings()
            .download
            .default_output_dir
            .to_string_lossy()
            .trim()
            .to_string();
        if configured.is_empty() {
            ANDROID_MEDIA_DEFAULT_URI.to_string()
        } else {
            configured
        }
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl LibreGetEngine {
    #[uniffi::constructor]
    #[allow(clippy::too_many_arguments)]
    pub fn init(
        data_dir: String,
        cache_dir: String,
        staging_dir: String,
        process_bridge: Arc<dyn NativeProcessBridge>,
        storage_bridge: Arc<dyn NativeStorageBridge>,
        auth_bridge: Arc<dyn NativeAuthBridge>,
        service_bridge: Arc<dyn NativeServiceBridge>,
        events: Arc<dyn EngineEventListener>,
    ) -> Result<Self, FfiError> {
        let _ = tracing_subscriber::fmt().try_init();
        let tokio_rt = shared_runtime()?;

        let data_path = PathBuf::from(&data_dir);
        let cache_path = PathBuf::from(&cache_dir);
        let staging_path = PathBuf::from(&staging_dir);

        let _ = set_app_paths(Arc::new(AndroidPaths::new(
            data_path.clone(),
            cache_path,
            staging_path.clone(),
        )));

        let event_sink: Arc<dyn EventSink> = Arc::new(ForeignEventSink {
            listener: Arc::clone(&events),
        });
        let core_rt = Arc::new(CoreRuntime::standalone(
            Arc::clone(&event_sink),
            tokio_rt.handle().clone(),
        ));

        install_default_core_providers();
        set_app_hooks(Arc::new(NativeAndroidHooks {
            storage: storage_bridge,
            auth: auth_bridge,
        }));
        let _ = set_external_runner(Arc::new(NativeExternalRunner {
            bridge: Arc::clone(&process_bridge),
        }));
        set_queue_observer(Arc::new(NativeQueueObserver {
            rt: Arc::clone(&core_rt),
            service: service_bridge,
        }));

        {
            let sink = Arc::clone(&event_sink);
            libreget_core::platforms::bilibili::notify::set_emitter(Box::new(
                move |event: &str, payload: serde_json::Value| {
                    sink.emit_value(event, payload);
                },
            ));
        }

        {
            let sink = Arc::clone(&event_sink);
            libreget_core::core::log_hook::set_log_sink(Arc::new(move |id, line| {
                libreget_app_core::core::flight_recorder::record(line);
                if libreget_app_core::core::download_log::push_line(id, line) {
                    sink.emit_value(
                        "download-log-update",
                        serde_json::json!({ "id": id, "line": line }),
                    );
                }
            }));
        }

        let mut current_settings = load_settings_standalone();
        let should_reset_default = {
            let raw_out_cow = current_settings.download.default_output_dir.to_string_lossy();
            let raw_out = raw_out_cow.trim();
            raw_out.is_empty()
                || raw_out == "/storage/emulated/0/Download"
                || raw_out == "/storage/emulated/0/Downloads"
                || raw_out == "/sdcard/Download"
                || Path::new(raw_out) == data_path.join("downloads")
                || Path::new(raw_out) == staging_path
        };
        if should_reset_default {
            current_settings.download.default_output_dir =
                PathBuf::from(ANDROID_MEDIA_DEFAULT_URI);
            if let Err(err) = save_settings_standalone(&current_settings) {
                tracing::warn!("Failed to normalize Android default_output_dir: {}", err);
            }
        }

        libreget_core::core::http_client::init_proxy(current_settings.proxy.clone());
        libreget_core::core::http_fetcher::set_global_max_concurrent_segments(
            current_settings.advanced.max_concurrent_segments as usize,
        );
        libreget_app_core::core::recovery::init_from_disk();
        libreget_app_core::core::queue_history::init_from_disk();

        let torrent_session = Arc::new(tokio::sync::Mutex::new(None));
        let registry = build_mobile_registry(Arc::clone(&torrent_session));
        let download_queue = Arc::new(tokio::sync::Mutex::new(DownloadQueue::new(
            current_settings.advanced.max_concurrent_downloads.max(1),
        )));
        if let Ok(mut q) = download_queue.try_lock() {
            q.stagger_delay_ms = current_settings.advanced.stagger_delay_ms;
            q.default_max_retries = current_settings.advanced.max_retries;
        }

        let state = Arc::new(AppState {
            active_downloads: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            active_generic_downloads: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            registry,
            download_queue: Arc::clone(&download_queue),
            torrent_session,
            active_p2p_sends: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            frontend_ready: Arc::new(tokio::sync::Mutex::new(true)),
            pending_external_events: Arc::new(tokio::sync::Mutex::new(Vec::new())),
        });

        start_scheduler(Arc::clone(&core_rt), Arc::clone(&download_queue));

        {
            let rt_init = Arc::clone(&core_rt);
            let q_init = Arc::clone(&download_queue);
            core_rt.spawn(async move {
                let snapshot = {
                    let mut q = q_init.lock().await;
                    q.hydrate_from_history();
                    q.get_state()
                };
                if !snapshot.is_empty() {
                    emit_queue_state_from_state(&rt_init, snapshot);
                }
            });
        }

        Ok(Self {
            tokio_rt,
            core_rt,
            state,
            process_bridge,
        })
    }

    pub async fn runtime_status(&self) -> Result<String, FfiError> {
        let bridge = Arc::clone(&self.process_bridge);
        let capabilities = tokio::task::spawn_blocking(move || bridge.capabilities())
            .await
            .map_err(ffi_err)?
            .unwrap_or_default();
        let registered_platforms = self
            .state
            .registry
            .names()
            .into_iter()
            .map(str::to_string)
            .collect();
        let snapshot = RuntimeStatusSnapshot {
            platform: "android",
            version: env!("CARGO_PKG_VERSION"),
            paths_initialized: has_custom_paths(),
            capabilities,
            registered_platforms,
        };
        to_json(&snapshot)
    }

    pub async fn detect_url(&self, url: String) -> Result<String, FfiError> {
        let info = self
            .on_tokio(async move { downloads::detect_platform(url).await })
            .await?;
        to_json(&info)
    }

    pub async fn get_media_formats(
        &self,
        url: String,
        cookie_slug: Option<String>,
    ) -> Result<String, FfiError> {
        let formats = self
            .on_tokio(async move {
                libreget_core::core::log_hook::CURRENT_COOKIE_SLUG
                    .scope(cookie_slug, downloads::get_media_formats(url))
                    .await
            })
            .await?;
        to_json(&formats)
    }

    pub async fn prefetch_media_info(
        &self,
        url: String,
        cookie_slug: Option<String>,
    ) -> Result<(), FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            libreget_core::core::log_hook::CURRENT_COOKIE_SLUG
                .scope(
                    cookie_slug,
                    downloads::core_prefetch_media_info(rt, &state, url),
                )
                .await
        })
        .await
    }

    pub async fn playlist_entries(
        &self,
        url: String,
        cookie_slug: Option<String>,
    ) -> Result<String, FfiError> {
        let entries = self
            .on_tokio(async move {
                libreget_core::core::log_hook::CURRENT_COOKIE_SLUG
                    .scope(cookie_slug, downloads::playlist_entries(url))
                    .await
            })
            .await?;
        to_json(&entries)
    }

    pub async fn torrent_contents(&self, url: String) -> Result<String, FfiError> {
        let entries = self
            .on_tokio(async move { downloads::torrent_contents(url).await })
            .await?;
        to_json(&entries)
    }

    pub async fn enqueue_download(&self, request_json: String) -> Result<u64, FfiError> {
        let req: EnqueueDownloadRequest = serde_json::from_str(&request_json).map_err(ffi_err)?;
        let output_dir = self.resolve_output_dir(req.output_dir);
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        let started = self
            .on_tokio(async move {
                downloads::core_download_from_url(
                    rt,
                    &state,
                    req.url,
                    output_dir,
                    req.download_mode,
                    req.quality,
                    req.format_id,
                    req.referer,
                    req.cookie_slug,
                    req.time_range,
                    req.playlist_items,
                    req.torrent_files,
                    req.scheduled_at,
                    req.stop_at,
                )
                .await
            })
            .await?;
        Ok(started.id)
    }

    pub async fn enqueue_custom_args(
        &self,
        url: String,
        output_dir: Option<String>,
        custom_args: Vec<String>,
        cookie_slug: Option<String>,
    ) -> Result<u64, FfiError> {
        let resolved_dir = self.resolve_output_dir(output_dir);
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        let started = self
            .on_tokio(async move {
                downloads::core_download_with_custom_args(
                    rt,
                    &state,
                    url,
                    resolved_dir,
                    custom_args,
                    cookie_slug,
                )
                .await
            })
            .await?;
        Ok(started.id)
    }

    pub async fn enqueue_batch(
        &self,
        urls: Vec<String>,
        mode: Option<String>,
        quality: Option<String>,
        output_dir: Option<String>,
    ) -> Result<Vec<u64>, FfiError> {
        let resolved_dir = self.resolve_output_dir(output_dir);
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            let mut ids = Vec::new();
            let mut last_err = None;
            for url in urls {
                let trimmed = url.trim().to_string();
                if trimmed.is_empty() {
                    continue;
                }
                match downloads::core_download_from_url(
                    Arc::clone(&rt),
                    &state,
                    trimmed,
                    resolved_dir.clone(),
                    mode.clone(),
                    quality.clone(),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                )
                .await
                {
                    Ok(started) => ids.push(started.id),
                    Err(e) => last_err = Some(e),
                }
            }
            if ids.is_empty() {
                if let Some(err) = last_err {
                    return Err(err);
                }
            }
            Ok(ids)
        })
        .await
    }

    pub async fn pause(&self, id: u64) -> Result<(), FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            downloads::core_pause_download(rt, &state, id)
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn resume(&self, id: u64) -> Result<(), FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            downloads::core_resume_download(rt, &state, id)
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn cancel(&self, id: u64) -> Result<(), FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            downloads::core_cancel_generic_download(rt, &state, id)
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn retry(&self, id: u64) -> Result<(), FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            downloads::core_retry_download(rt, &state, id)
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn retry_with_command(&self, id: u64, command: String) -> Result<(), FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            downloads::core_retry_download_with_command(rt, &state, id, command)
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn remove(
        &self,
        id: u64,
        delete_file: bool,
        delete_partials: bool,
    ) -> Result<(), FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            downloads::core_remove_download(
                rt,
                &state,
                id,
                Some(delete_file),
                Some(delete_partials),
            )
            .await
            .map(|_| ())
        })
        .await
    }

    pub async fn pause_all(&self) -> Result<u32, FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move { downloads::core_pause_all_downloads(&rt, &state).await })
            .await
    }

    pub async fn resume_all(&self) -> Result<u32, FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move { downloads::core_resume_all_downloads(rt, &state).await })
            .await
    }

    pub async fn cancel_all(&self) -> Result<u32, FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move { downloads::core_cancel_all_downloads(&rt, &state).await })
            .await
    }

    pub async fn clear_finished(&self) -> Result<(), FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move {
            downloads::core_clear_finished_downloads(&rt, &state)
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn reorder_queue(&self, ids: Vec<u64>) -> Result<bool, FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let state = Arc::clone(&self.state);
        self.on_tokio(async move { downloads::core_reorder_queue(&rt, &state, ids).await })
            .await
    }

    pub async fn get_queue_state(&self) -> Result<String, FfiError> {
        let state = Arc::clone(&self.state);
        let items = self
            .on_tokio(async move {
                let q = state.download_queue.lock().await;
                Ok(q.get_state())
            })
            .await?;
        to_json(&items)
    }

    pub fn get_history(&self) -> Result<String, FfiError> {
        to_json(&downloads::get_download_history())
    }

    pub fn clear_history(&self) {
        downloads::clear_download_history();
    }

    pub fn get_download_log(&self, id: u64) -> Vec<String> {
        downloads::get_download_log(id)
    }

    pub fn get_download_command(&self, id: u64) -> Result<Option<String>, FfiError> {
        match downloads::get_download_command(id) {
            Some(cmd) => to_json(&cmd).map(Some),
            None => Ok(None),
        }
    }

    pub fn get_settings(&self) -> Result<String, FfiError> {
        to_json(&settings::core_get_settings(&self.core_rt))
    }

    pub fn update_settings(&self, patch_json: String) -> Result<String, FfiError> {
        let updated = settings::core_update_settings(&self.core_rt, &patch_json).map_err(ffi_err)?;
        to_json(&updated)
    }

    pub fn reset_settings(&self) -> Result<String, FfiError> {
        let defaults = settings::core_reset_settings(&self.core_rt).map_err(ffi_err)?;
        to_json(&defaults)
    }

    pub fn mark_onboarding_complete(&self) -> Result<(), FfiError> {
        settings::core_mark_onboarding_complete(&self.core_rt).map_err(ffi_err)
    }

    pub fn mark_legal_acknowledged(&self) -> Result<(), FfiError> {
        settings::core_mark_legal_acknowledged(&self.core_rt).map_err(ffi_err)
    }

    pub async fn cookie_buckets(&self) -> Result<String, FfiError> {
        let list = self
            .on_tokio(async move { cookie_commands::cookies_list().await })
            .await?;
        to_json(&list)
    }

    pub async fn cookies_for_url(&self, url: String) -> Result<String, FfiError> {
        let list = self
            .on_tokio(async move { cookie_commands::cookies_accounts_for_url(url).await })
            .await?;
        to_json(&list)
    }

    pub async fn save_cookies(
        &self,
        domain: String,
        alias: String,
        cookies_json: String,
        source_url: Option<String>,
    ) -> Result<String, FfiError> {
        let res = self
            .on_tokio(async move {
                cookie_commands::cookies_add_account(cookie_commands::AddAccountRequest {
                    domain,
                    alias,
                    content: cookies_json,
                    source_url,
                })
                .await
            })
            .await?;
        to_json(&res)
    }

    pub async fn import_cookies(
        &self,
        content: String,
        source_url: Option<String>,
        source_label: Option<String>,
        alias: Option<String>,
    ) -> Result<String, FfiError> {
        let res = self
            .on_tokio(async move {
                cookie_commands::cookies_import(cookie_commands::ImportRequest {
                    content,
                    source_url,
                    source_label,
                    alias,
                })
                .await
            })
            .await?;
        to_json(&res)
    }

    pub async fn delete_cookie_account(
        &self,
        domain: String,
        slug: Option<String>,
    ) -> Result<(), FfiError> {
        self.on_tokio(async move {
            cookie_commands::cookies_clear(cookie_commands::ClearRequest { domain, slug })
                .await
                .map(|_| ())
        })
        .await
    }

    pub async fn cookies_health(&self) -> Result<String, FfiError> {
        let res = self
            .on_tokio(async move { cookie_commands::cookies_health().await })
            .await?;
        to_json(&res)
    }

    pub async fn test_cookie_account(
        &self,
        url: String,
        slug: Option<String>,
    ) -> Result<String, FfiError> {
        let res = self
            .on_tokio(async move {
                cookie_commands::cookies_test(cookie_commands::CookieTestRequest { url, slug })
                    .await
            })
            .await?;
        to_json(&res)
    }

    pub async fn check_dependencies(&self) -> Result<String, FfiError> {
        let list = self
            .on_tokio(async move { dependencies::check_dependencies().await })
            .await?;
        to_json(&list)
    }

    pub fn nami_load_profiles(&self, platform: String) -> Result<String, FfiError> {
        let profiles = nami::nami_load_profiles(platform).map_err(ffi_err)?;
        to_json(&profiles)
    }

    pub fn nami_save_profile(&self, platform: String, url: String) -> Result<String, FfiError> {
        nami::nami_save_profile(platform, url).map_err(ffi_err)
    }

    pub fn nami_delete_profile(
        &self,
        platform: String,
        profile_url: String,
    ) -> Result<String, FfiError> {
        nami::nami_delete_profile(platform, profile_url).map_err(ffi_err)
    }

    pub async fn nami_pull_creator(
        &self,
        profile_url: String,
        platform: String,
        content_type: Option<String>,
        early_exit_threshold: Option<u32>,
        download_id: Option<String>,
    ) -> Result<String, FfiError> {
        let rt = Arc::clone(&self.core_rt);
        let res = self
            .on_tokio(async move {
                nami::core_nami_pull_creator(
                    rt,
                    profile_url,
                    platform,
                    content_type,
                    early_exit_threshold,
                    download_id,
                )
                .await
            })
            .await?;
        to_json(&res)
    }

    pub fn refresh_tool_caches(&self) {
        libreget_core::core::ytdlp::reset_ytdlp_cache();
        libreget_core::core::ytdlp::reset_ffmpeg_location_cache();
        libreget_core::core::ffmpeg::reset_ffmpeg_available_cache();
    }

    pub fn shutdown(&self) {
        let state = Arc::clone(&self.state);
        self.tokio_rt.block_on(async move {
            let session = {
                let guard = state.torrent_session.lock().await;
                guard.as_ref().cloned()
            };
            if let Some(session) = session {
                let _ = tokio::time::timeout(std::time::Duration::from_secs(5), session.stop())
                    .await;
            }
        });
    }
}
