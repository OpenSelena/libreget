use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod updater;

use libreget_app_core::plugin_host::PluginHostImpl;
use libreget_app_core::plugin_loader::PluginManager;
use libreget_app_core::AppState;
use libreget_core::core::registry::PlatformRegistry;
use libreget_plugin_sdk::PluginHost;
use serde::Serialize;
use tauri::{Emitter, Manager};
use tauri_plugin_deep_link::DeepLinkExt;
use tauri_plugin_libreget_android::{
    AndroidAuthProvider, AndroidExternalRunner, AndroidQueueObserver, AuthWebViewResult,
    DesktopAuthWebviewInput, LibreGetAndroidExt,
};

struct AndroidAppHooks {
    app: tauri::AppHandle,
}

#[async_trait::async_trait]
impl libreget_app_core::providers::AppHooks for AndroidAppHooks {
    async fn bilibili_webview_auth(&self) -> Result<Vec<(String, String)>, String> {
        tauri_plugin_libreget_android::bilibili_webview_auth(&self.app).await
    }

    fn cancel_fallback_download(&self, download_id: u64) -> bool {
        libreget_app_core::commands::nami::dispatcher::cancel_running_download(
            &download_id.to_string(),
        )
        .is_ok()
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
        if !trimmed.is_empty() && !libreget_core::fs_paths::is_virtual_output_uri(trimmed) {
            return None;
        }
        tauri_plugin_libreget_android::export_download_to_media_store(
            &self.app,
            file_path,
            title,
            platform,
            destination_uri,
            organize_by_platform,
        )
        .await
    }

    async fn reveal_file(&self, path: &str) -> Result<(), String> {
        self.app.libreget_android().reveal_file(path).await
    }

    async fn open_path_default(&self, path: &str) -> Result<(), String> {
        self.app.libreget_android().open_path_default(path).await
    }

    async fn write_content_uri(&self, uri: &str, data: &[u8]) -> Result<(), String> {
        self.app
            .libreget_android()
            .write_content_uri(uri, data)
            .await
    }

    fn content_uri_stat(&self, uri: &str) -> Option<(u64, String)> {
        self.app.libreget_android().stat_content_uri(uri)
    }

    fn content_uri_read_chunk(&self, uri: &str, offset: u64, len: usize) -> Option<Vec<u8>> {
        self.app
            .libreget_android()
            .read_content_uri_chunk(uri, offset, len)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AndroidRuntimeStatus {
    pub platform: &'static str,
    pub version: &'static str,
    pub phase: u8,
    pub paths_initialized: bool,
    pub ytdlp_ready: bool,
    pub ffmpeg_ready: bool,
    pub ffprobe_ready: bool,
    pub quickjs_ready: bool,
    pub gallerydl_ready: bool,
    pub ytdlp_error: Option<String>,
    pub ffmpeg_error: Option<String>,
    pub gallerydl_error: Option<String>,
    pub registered_platforms: Vec<String>,
    pub embedded_plugins: Vec<String>,
}

#[tauri::command]
async fn android_runtime_status(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    plugins: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
) -> Result<AndroidRuntimeStatus, String> {
    let mut embedded_plugins: Vec<String> = {
        let manager = plugins.read().await;
        manager
            .loaded_manifests()
            .into_iter()
            .map(|m| m.id.clone())
            .collect()
    };
    embedded_plugins.sort();
    let names = state.registry.names();
    let registered_platforms: Vec<String> = names.into_iter().map(str::to_string).collect();
    let caps = app
        .libreget_android()
        .get_runtime_capabilities()
        .await
        .unwrap_or_default();
    Ok(AndroidRuntimeStatus {
        platform: "android",
        version: env!("CARGO_PKG_VERSION"),
        phase: 6,
        paths_initialized: libreget_core::fs_paths::has_custom_paths(),
        ytdlp_ready: caps.ytdlp_ready,
        ffmpeg_ready: caps.ffmpeg_ready,
        ffprobe_ready: caps.ffprobe_ready,
        quickjs_ready: caps.quickjs_ready,
        gallerydl_ready: caps.gallerydl_ready,
        ytdlp_error: caps.ytdlp_error,
        ffmpeg_error: caps.ffmpeg_error,
        gallerydl_error: caps.gallerydl_error,
        registered_platforms,
        embedded_plugins,
    })
}

#[tauri::command]
async fn open_auth_webview(
    app: tauri::AppHandle,
    request: DesktopAuthWebviewInput,
) -> Result<AuthWebViewResult, String> {
    app.libreget_android()
        .open_auth_webview(request.into())
        .await
}

#[tauri::command]
async fn invoke_embedded_plugin(
    plugins: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
    plugin_id: String,
    command: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let manager = plugins.read().await;
    manager.handle_command(&plugin_id, &command, args).await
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

fn register_embedded_plugins(
    manager: &mut PluginManager,
    app_handle: &tauri::AppHandle,
    host: &Arc<dyn PluginHost>,
) -> anyhow::Result<()> {
    let convert = libreget_plugin_convert::ConvertPlugin::new();
    manager
        .register_builtin(
            libreget_plugin_convert::manifest(),
            Box::new(convert),
            Arc::clone(host),
        )
        .map_err(|e| anyhow::anyhow!("Failed to register convert plugin: {}", e.message))?;

    let telegram = libreget_plugin_telegram::TelegramPlugin::new();
    manager
        .register_builtin(
            libreget_plugin_telegram::manifest(),
            Box::new(telegram),
            Arc::clone(host),
        )
        .map_err(|e| anyhow::anyhow!("Failed to register telegram plugin: {}", e.message))?;

    let courses = libreget_plugin_courses::CoursesPlugin::new().with_app(app_handle.clone());
    manager
        .register_builtin(
            libreget_plugin_courses::manifest(),
            Box::new(courses),
            Arc::clone(host),
        )
        .map_err(|e| anyhow::anyhow!("Failed to register courses plugin: {}", e.message))?;

    Ok(())
}

fn dispatch_deep_link(app_handle: &tauri::AppHandle, raw: String) {
    let handle = app_handle.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) =
            libreget_app_core::external_url::handle_external_url(&handle, raw, "deep-link").await
        {
            tracing::warn!("Failed to handle mobile deep link URL: {}", error);
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt().try_init();

    let torrent_session: Arc<tokio::sync::Mutex<Option<Arc<librqbit::Session>>>> =
        Arc::new(tokio::sync::Mutex::new(None));
    let registry = build_mobile_registry(Arc::clone(&torrent_session));
    let download_queue = Arc::new(tokio::sync::Mutex::new(
        libreget_app_core::core::queue::DownloadQueue::new(2),
    ));

    let state = AppState {
        active_downloads: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        active_generic_downloads: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        registry,
        download_queue,
        torrent_session,
        active_p2p_sends: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        frontend_ready: Arc::new(tokio::sync::Mutex::new(false)),
        pending_external_events: Arc::new(tokio::sync::Mutex::new(Vec::new())),
    };

    tauri::Builder::default()
        .manage(state)
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_libreget_android::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let cache_dir = app.path().app_cache_dir()?;
            let staging_dir = data_dir.join("downloads_staging");

            let _ = libreget_core::fs_paths::set_app_paths(Arc::new(
                libreget_core::fs_paths::AndroidPaths::new(
                    data_dir.clone(),
                    cache_dir,
                    staging_dir.clone(),
                ),
            ));

            libreget_app_core::providers::install_default_core_providers();
            libreget_app_core::providers::set_app_hooks(Arc::new(AndroidAppHooks {
                app: app.handle().clone(),
            }));
            let _ = libreget_core::core::external_runner::set_external_runner(Arc::new(
                AndroidExternalRunner::new(app.handle().clone()),
            ));
            let _ = libreget_plugin_courses::auth_bridge::set_auth_webview_provider(Arc::new(
                AndroidAuthProvider::new(app.handle().clone()),
            ));
            libreget_app_core::core::queue::set_queue_observer(Arc::new(
                AndroidQueueObserver::new(app.handle().clone()),
            ));

            {
                let handle = app.handle().clone();
                libreget_core::platforms::bilibili::notify::set_emitter(Box::new(
                    move |event: &str, payload: serde_json::Value| {
                        let _ = handle.emit(event, payload);
                    },
                ));
            }

            {
                let app_handle = app.handle().clone();
                libreget_core::core::log_hook::set_log_sink(Arc::new(move |id, line| {
                    libreget_app_core::core::flight_recorder::record(line);
                    if libreget_app_core::core::download_log::push_line(id, line) {
                        let _ = app_handle.emit(
                            "download-log-update",
                            serde_json::json!({ "id": id, "line": line }),
                        );
                    }
                }));
            }

            let mut settings = libreget_app_core::storage::config::load_settings(app.handle());
            let legacy_download_dir = app.path().download_dir().ok();
            let should_reset_default = {
                let raw_out_cow = settings.download.default_output_dir.to_string_lossy();
                let raw_out = raw_out_cow.trim();
                raw_out.is_empty()
                    || raw_out == "/storage/emulated/0/Download"
                    || raw_out == "/storage/emulated/0/Downloads"
                    || raw_out == "/sdcard/Download"
                    || Path::new(raw_out) == data_dir.join("downloads")
                    || Path::new(raw_out) == staging_dir
                    || legacy_download_dir
                        .as_ref()
                        .is_some_and(|d| Path::new(raw_out) == d.as_path())
            };
            if should_reset_default {
                settings.download.default_output_dir =
                    PathBuf::from(libreget_core::fs_paths::ANDROID_MEDIA_DEFAULT_URI);
                if let Err(err) =
                    libreget_app_core::storage::config::save_settings(app.handle(), &settings)
                {
                    tracing::warn!("Failed to normalize Android default_output_dir: {}", err);
                }
            }
            libreget_core::core::http_client::init_proxy(settings.proxy.clone());
            libreget_core::core::http_fetcher::set_global_max_concurrent_segments(
                settings.advanced.max_concurrent_segments as usize,
            );

            libreget_app_core::core::recovery::init_from_disk();
            libreget_app_core::core::queue_history::init_from_disk();

            let state = app.state::<AppState>();
            let queue = Arc::clone(&state.download_queue);
            if let Ok(mut q) = queue.try_lock() {
                q.max_concurrent = settings.advanced.max_concurrent_downloads.max(1);
                q.stagger_delay_ms = settings.advanced.stagger_delay_ms;
                q.default_max_retries = settings.advanced.max_retries;
            }

            libreget_app_core::core::queue::start_scheduler(
                Arc::new(libreget_app_core::CoreRuntime::from_tauri(app.handle())),
                Arc::clone(&queue),
            );

            {
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let snapshot = {
                        let mut q = queue.lock().await;
                        q.hydrate_from_history();
                        q.get_state()
                    };
                    if !snapshot.is_empty() {
                        libreget_app_core::core::queue::emit_queue_state_from_state(
                            &libreget_app_core::CoreRuntime::from_tauri(&app_handle),
                            snapshot,
                        );
                    }
                });
            }

            {
                let bridge_app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    libreget_app_core::local_bridge::spawn_media_server(bridge_app).await;
                });
            }

            let plugins_dir = data_dir.join("plugins");
            let host: Arc<dyn PluginHost> = Arc::new(PluginHostImpl::new(
                app.handle().clone(),
                plugins_dir.clone(),
            ));
            let mut manager = PluginManager::new(plugins_dir);
            register_embedded_plugins(&mut manager, app.handle(), &host)
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            app.manage(Arc::new(tokio::sync::RwLock::new(manager)));

            if let Ok(Some(urls)) = app.deep_link().get_current() {
                for url in urls {
                    dispatch_deep_link(app.handle(), url.to_string());
                }
            }
            {
                let handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    for url in event.urls() {
                        dispatch_deep_link(&handle, url.to_string());
                    }
                });
            }

            {
                let android_app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    tauri_plugin_libreget_android::warm_runtime_and_register_shares(android_app)
                        .await;
                });
            }

            Ok(())
        })
        .invoke_handler(move |invoke| {
            if libreget_app_core::commands::is_shared_command(invoke.message.command()) {
                libreget_app_core::commands::handle_shared_invoke(invoke)
            } else {
                handle_mobile_invoke(invoke)
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building LibreGet Android application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::Exit = &event {
                let state = app_handle.state::<AppState>();
                let session_mutex = state.torrent_session.clone();
                tauri::async_runtime::block_on(async move {
                    let session = {
                        let guard = session_mutex.lock().await;
                        guard.as_ref().cloned()
                    };
                    if let Some(session) = session {
                        let _ =
                            tokio::time::timeout(std::time::Duration::from_secs(5), session.stop())
                                .await;
                    }
                });
            }
        });
}

fn handle_mobile_invoke(invoke: tauri::ipc::Invoke<tauri::Wry>) -> bool {
    libreget_app_core::commands::dispatch_invoke(
        invoke,
        tauri::generate_handler![
            android_runtime_status,
            invoke_embedded_plugin,
            open_auth_webview,
            updater::check_android_update,
            updater::install_android_update,
        ],
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use tokio::sync::Mutex;

    #[test]
    fn mobile_registry_falls_back_to_generic_ytdlp_downloader() {
        let torrent_session = Arc::new(Mutex::new(None));
        let registry = super::build_mobile_registry(torrent_session);

        let yt_url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
        assert!(registry.find_platform(yt_url).is_some());
        let generic = registry
            .find_platform("https://www.twitch.tv/videos/123456789")
            .expect("generic yt-dlp fallback must handle non-explicit video sites");
        assert_eq!(generic.name(), "generic");
    }

    #[test]
    fn mobile_registry_matches_gallery_and_bulk_urls() {
        let torrent_session = Arc::new(Mutex::new(None));
        let registry = super::build_mobile_registry(torrent_session);

        let pixiv = registry
            .find_platform("https://www.pixiv.net/en/users/12345")
            .expect("gallery-dl should handle pixiv galleries");
        assert_eq!(pixiv.name(), "gallery");

        let subreddit = registry
            .find_platform("https://www.reddit.com/r/pics")
            .expect("gallery-dl should claim bulk subreddit URLs before reddit");
        assert_eq!(subreddit.name(), "gallery");

        let x_profile = registry
            .find_platform("https://x.com/nasa/media")
            .expect("gallery-dl should claim X profile media before twitter");
        assert_eq!(x_profile.name(), "gallery");

        let x_post = registry
            .find_platform("https://x.com/nasa/status/123456")
            .expect("single post should fall through to twitter");
        assert_eq!(x_post.name(), "twitter");
    }
}
