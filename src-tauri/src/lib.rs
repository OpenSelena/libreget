use std::collections::HashMap;
use std::sync::Arc;
use tauri::Manager;
use tauri_plugin_deep_link::DeepLinkExt;

pub use libreget_app_core::extension_storage;
pub use libreget_app_core::external_url;
pub use libreget_app_core::local_bridge;
pub use libreget_app_core::plugin_host;
pub use libreget_app_core::plugin_loader;
pub use libreget_app_core::{ActiveP2pSends, AppState, P2pSendHandle};

pub mod commands;
pub mod cookies;
pub mod core;
pub mod hotkey;
pub mod mcp;
pub mod models;
pub mod platforms;
pub mod storage;
pub mod tray;

struct DesktopAppHooks {
    app: tauri::AppHandle,
}

#[async_trait::async_trait]
impl libreget_app_core::providers::AppHooks for DesktopAppHooks {
    fn show_window(&self) {
        tray::show_window(&self.app);
    }

    fn on_settings_updated(
        &self,
        previous: &models::settings::AppSettings,
        current: &models::settings::AppSettings,
    ) -> Result<(), String> {
        if previous.download.hotkey_enabled != current.download.hotkey_enabled
            || previous.download.hotkey_binding != current.download.hotkey_binding
            || previous.download.clip_hotkey_enabled != current.download.clip_hotkey_enabled
            || previous.download.clip_hotkey_binding != current.download.clip_hotkey_binding
            || previous.download.music_hotkey_enabled != current.download.music_hotkey_enabled
            || previous.download.music_hotkey_binding != current.download.music_hotkey_binding
        {
            hotkey::reregister(&self.app);
        }

        if previous.start_with_system != current.start_with_system {
            commands::autostart::apply_autostart(&self.app, current.start_with_system)?;
        }

        if previous.rpc.enabled != current.rpc.enabled
            || previous.rpc.app_id != current.rpc.app_id
            || previous.rpc.large_image_key != current.rpc.large_image_key
        {
            let new_rpc = current.rpc.clone();
            let prev_app_id = previous.rpc.app_id.clone();
            tauri::async_runtime::spawn(async move {
                core::rpc::handle_settings_changed(new_rpc, prev_app_id).await;
            });
        }

        Ok(())
    }

    fn on_settings_reset(&self, defaults: &models::settings::AppSettings) {
        hotkey::reregister(&self.app);
        let _ = commands::autostart::apply_autostart(&self.app, defaults.start_with_system);
    }

    fn cancel_fallback_download(&self, download_id: u64) -> bool {
        commands::nami::dispatcher::cancel_running_download(&download_id.to_string()).is_ok()
    }

    fn mcp_enabled(&self) -> bool {
        mcp::enabled()
    }

    async fn mcp_handle_body(&self, body: &serde_json::Value) -> Option<serde_json::Value> {
        mcp::handle_body(&self.app, body).await
    }

    async fn bilibili_webview_auth(&self) -> Result<Vec<(String, String)>, String> {
        use commands::auth_webview::{open_auth_webview, AuthWebviewRequest};

        let request = AuthWebviewRequest {
            url: "https://passport.bilibili.com/login".to_string(),
            title: "Sign in to Bilibili".to_string(),
            cookie_domains: vec![
                ".bilibili.com".to_string(),
                "passport.bilibili.com".to_string(),
                "www.bilibili.com".to_string(),
            ],
            success_url_contains: None,
            wait_for_cookie: Some("SESSDATA".to_string()),
            initialization_script: None,
            width: Some(480.0),
            height: Some(720.0),
        };

        let result = open_auth_webview(self.app.clone(), request)
            .await
            .map_err(|e| format!("errors.bilibili.network_failed: {}", e))?;

        let cookies = result
            .cookies
            .into_iter()
            .filter(|c| {
                matches!(
                    c.name.as_str(),
                    "SESSDATA" | "bili_jct" | "DedeUserID" | "DedeUserID__ckMd5" | "sid"
                )
            })
            .map(|c| (c.name, c.value))
            .collect();

        Ok(cookies)
    }
}

struct DesktopQueueObserver {
    app: tauri::AppHandle,
}

impl core::queue::QueueObserver for DesktopQueueObserver {
    fn on_queue_state_updated(&self, state: &[core::queue::QueueItemInfo]) {
        let total = tray::compute_total_active(&self.app);
        tray::update_active_count(&self.app, total);
        core::awake::sync(total > 0);

        let active_items: Vec<_> = state
            .iter()
            .filter(|i| i.status == core::queue::QueueStatus::Active)
            .collect();
        let avg_percent = if !active_items.is_empty() {
            let sum: f64 = active_items.iter().map(|i| i.percent).sum();
            sum / active_items.len() as f64 / 100.0
        } else {
            0.0
        };
        let total_speed: f64 = active_items.iter().map(|i| i.speed_bytes_per_sec).sum();
        tray::update_speed_tooltip(&self.app, total, total_speed);
        tray::update_taskbar_badge(&self.app, total, avg_percent);

        if let Some(window) = self.app.get_webview_window("main") {
            let title = if total > 0 {
                format!("({}) LibreGet", total)
            } else {
                "LibreGet".into()
            };
            let _ = window.set_title(&title);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt::init();

    // Emitido antes do single-instance poder sair em silencio: ver
    // core::portable::startup_banner.
    tracing::info!(
        "{}",
        core::portable::startup_banner(
            env!("CARGO_PKG_VERSION"),
            std::process::id(),
            std::env::var("LIBREGET_PORTABLE").ok().as_deref() == Some("1"),
            core::paths::app_data_dir().as_deref(),
        )
    );

    let mut registry = core::registry::PlatformRegistry::new();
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
    let torrent_session: Arc<tokio::sync::Mutex<Option<Arc<librqbit::Session>>>> =
        Arc::new(tokio::sync::Mutex::new(None));
    registry.register(Arc::new(platforms::magnet::MagnetDownloader::new(
        torrent_session.clone(),
    )));
    registry.register(Arc::new(libreget_core::platforms::P2pDownloader::new()));
    registry.register(Arc::new(libreget_core::platforms::GdocsDownloader::new()));
    registry.register(Arc::new(
        libreget_core::platforms::DirectFileDownloader::new(),
    ));
    registry.register(Arc::new(
        platforms::generic_ytdlp::GenericYtdlpDownloader::new(),
    ));

    let state = AppState {
        active_downloads: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        active_generic_downloads: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        registry,
        download_queue: Arc::new(tokio::sync::Mutex::new(core::queue::DownloadQueue::new(2))),
        torrent_session,
        active_p2p_sends: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        frontend_ready: Arc::new(tokio::sync::Mutex::new(false)),
        pending_external_events: Arc::new(tokio::sync::Mutex::new(Vec::new())),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            if let Some(url) =
                external_url::find_external_url_arg(argv.iter().skip(1).map(|arg| arg.as_str()))
            {
                let app_handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) =
                        external_url::handle_external_url(&app_handle, url, "command-line").await
                    {
                        tracing::warn!(
                            "Failed to handle external URL from second instance: {}",
                            error
                        );
                    }
                });
            } else {
                tray::show_window(app);
            }
        }))
        .manage(state)
        .manage(Arc::new(tokio::sync::RwLock::new(
            plugin_loader::PluginManager::new(
                core::paths::app_data_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("."))
                    .join("plugins"),
            ),
        )))
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        hotkey::on_hotkey_pressed(app, shortcut);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            // A janela principal e criada aqui, e nao pelo `tauri.conf.json`
            // (`"create": false`), porque so daqui da para passar
            // `.data_directory(...)` ao WebView2. O Tauri resolve esse caminho
            // para `LocalData/{identifier}` e cria o diretorio *antes* do setup
            // rodar, entao a variavel de ambiente que o `main.rs` define nunca
            // chega a ser lida — que e a causa da issue #195, o modo portatil
            // deixando uma pasta fora do diretorio do app.
            {
                // `mut` so e usado no ramo Windows abaixo; sem o cfg_attr isto
                // vira warning novo em macOS e Linux e reprova o portao de clippy.
                #[cfg_attr(not(any(windows, target_os = "linux")), allow(unused_mut))]
                let mut builder = tauri::WebviewWindowBuilder::from_config(
                    app.handle(),
                    &app.config().app.windows[0],
                )?;

                // Nao e so Windows. No Linux o wry usa este caminho para
                // `base_data_directory`, `base_cache_directory` e os cookies do
                // WebKitGTK; sem ele o modo portatil deixa
                // `XDG_DATA_HOME/com.openselena.libreget` no perfil do usuario — a
                // mesma #209, fora do Windows. Foi o smoke test do B55 que
                // pegou isso, na primeira vez que rodou.
                //
                // macOS fica de fora porque o wry nao le `data_directory` no
                // WKWebView: incluir daria a impressao de cobrir um caso que
                // nao esta coberto.
                #[cfg(any(windows, target_os = "linux"))]
                if let Some(webview_dir) = core::portable::portable_webview_dir_from_env() {
                    if let Err(e) = std::fs::create_dir_all(&webview_dir) {
                        tracing::warn!(
                            "[portable] nao foi possivel criar {}: {} — o WebView2 vai usar o diretorio padrao",
                            webview_dir.display(),
                            e
                        );
                    } else {
                        tracing::info!(
                            "[portable] WebView2 apontado para {}",
                            webview_dir.display()
                        );
                        builder = builder.data_directory(webview_dir);
                    }
                }

                // macOS nao tem para onde apontar: o wry nao le `data_directory`
                // no WKWebView (nenhuma referencia em `src/wkwebview/`), ao
                // contrario do webkitgtk, que a usa para base_data_directory,
                // base_cache_directory e cookies.
                //
                // Entao o modo portatil nao cumpre o que promete aqui, e dizer
                // isso e melhor do que deixar o usuario achar que o pendrive nao
                // deixou rastro. Issue #227.
                #[cfg(target_os = "macos")]
                if core::portable::portable_webview_dir_from_env().is_some() {
                    tracing::warn!(
                        "[portable] no macOS o WebView guarda dados em ~/Library mesmo em modo \
                         portatil — o wry nao permite redirecionar. Ver github.com/OpenSelena/libreget/issues/227"
                    );
                }

                builder.build()?;

                // A unica prova de que a janela subiu. O CI compila em todas as
                // plataformas mas nunca abriu o app: foi assim que a #209 passou
                // batido. O smoke test do CI casa exatamente esta linha.
                tracing::info!("[startup] main window created");
            }

            // Modo smoke: sobe, prova que a janela existe, e sai sozinho com 0.
            // So existe para o CI conseguir responder "abre?", que e a pergunta
            // que compilar nunca responde.
            if let Ok(raw) = std::env::var("LIBREGET_SMOKE_EXIT_MS") {
                if let Ok(ms) = raw.trim().parse::<u64>() {
                    let handle = app.handle().clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(ms));
                        tracing::info!("[startup] smoke mode: exiting cleanly");
                        handle.exit(0);
                    });
                }
            }

            commands::host_queue::register_event_listeners(app.handle());
            {
                let handle = app.handle().clone();
                platforms::bilibili::notify::set_emitter(Box::new(
                    move |event: &str, payload: serde_json::Value| {
                        use tauri::Emitter;
                        let _ = handle.emit(event, payload);
                    },
                ));
            }
            {
                let handle = app.handle().clone();
                libreget_core::platforms::bilibili::notify::set_emitter(Box::new(
                    move |event: &str, payload: serde_json::Value| {
                        use tauri::Emitter;
                        let _ = handle.emit(event, payload);
                    },
                ));
            }
            let settings = storage::config::load_settings(app.handle());
            core::http_client::init_proxy(settings.proxy.clone());
            core::http_fetcher::set_global_max_concurrent_segments(
                settings.advanced.max_concurrent_segments as usize,
            );
            libreget_app_core::providers::install_default_core_providers();
            libreget_app_core::providers::set_app_hooks(Arc::new(DesktopAppHooks {
                app: app.handle().clone(),
            }));
            core::queue::set_queue_observer(Arc::new(DesktopQueueObserver {
                app: app.handle().clone(),
            }));
            {
                let app_handle = app.handle().clone();
                libreget_core::core::log_hook::set_log_sink(std::sync::Arc::new(move |id, line| {
                    // B33: caixa-preta. Toda linha de log de download passa por
                    // aqui, e o `record` redige antes de guardar — e o unico
                    // ponto onde da para capturar o historico sem instrumentar
                    // cada chamada uma por uma.
                    core::flight_recorder::record(line);
                    let should_emit = core::download_log::push_line(id, line);
                    if should_emit {
                        // A linha vai junto para o card mostrar "a última
                        // coisa que o yt-dlp disse" sem pedir o log inteiro
                        // a cada evento.
                        let _ = tauri::Emitter::emit(
                            &app_handle,
                            "download-log-update",
                            serde_json::json!({ "id": id, "line": line }),
                        );
                    }
                }));
            }
            core::recovery::init_from_disk();
            core::queue_history::init_from_disk();
            core::channels::init_from_disk();
            core::channel_poller::start(app.handle().clone());
            core::queue::start_scheduler(
                Arc::new(libreget_app_core::CoreRuntime::from_tauri(app.handle())),
                app.state::<AppState>().download_queue.clone(),
            );
            {
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let state = app_handle.state::<AppState>();
                    let snapshot = {
                        let mut q = state.download_queue.lock().await;
                        q.hydrate_from_history();
                        q.get_state()
                    };
                    if !snapshot.is_empty() {
                        core::queue::emit_queue_state_from_state(
                            &libreget_app_core::CoreRuntime::from_tauri(&app_handle),
                            snapshot,
                        );
                    }
                });
            }
            {
                let pending = core::recovery::list();
                if !pending.is_empty() {
                    let app_handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
                        let _ = tauri::Emitter::emit(
                            &app_handle,
                            "recovery-available",
                            serde_json::json!({ "count": pending.len() }),
                        );
                    });
                }
            }
            {
                let app_handle = app.handle().clone();
                app.deep_link().on_open_url(move |event| {
                    for url in event.urls() {
                        let raw = url.to_string();
                        let handle = app_handle.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Err(error) =
                                external_url::handle_external_url(&handle, raw, "deep-link").await
                            {
                                tracing::warn!("Failed to handle deep-link URL: {}", error);
                            }
                        });
                    }
                });
            }
            // Make sure the OS routes `libreget://` to this binary even when the
            // package didn't ship a desktop file with `MimeType=x-scheme-handler/libreget;`
            // or when the user is running from an AppImage / unpacked build.
            // No-op on macOS (which uses Info.plist registered by the bundler).
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            {
                if let Err(error) = app.deep_link().register_all() {
                    tracing::warn!("Failed to register libreget:// scheme: {}", error);
                }
            }
            tray::setup(app.handle())?;
            hotkey::register_from_settings(app.handle());

            // Migration: drop the manifests / binary copies the previous
            // native-messaging code left under `~/.config/...` so Chrome and
            // Firefox stop trying to start the legacy host process.
            extension_storage::cleanup_legacy_native_messaging();
            terminate_legacy_omniget_process();
            migrate_legacy_omniget_data();
            cleanup_legacy_omniget_artifacts();

            // Cookie Manager: reparticiona `chrome-extension-cookies.txt` legacy em
            // `cookies/<domain>/_default.txt` (CK-1). Quando o registry já tem
            // buckets, a migration vira no-op. Após migration bem-sucedida, o
            // arquivo legacy é deletado — a partir de CK-7b o multi-file é a
            // única fonte de verdade.
            if !cookies::storage::has_been_migrated() {
                match cookies::migrate_legacy_if_needed() {
                    Ok(_) => {
                        let legacy = extension_storage::extension_cookie_file_path();
                        if legacy.exists() {
                            if let Err(err) = std::fs::remove_file(&legacy) {
                                tracing::warn!(
                                    "cookies: failed to remove legacy file {}: {}",
                                    legacy.display(),
                                    err
                                );
                            }
                        }
                    }
                    Err(err) => tracing::warn!("cookies: legacy migration skipped: {err}"),
                }
            } else {
                // Registry já populado — significa migration anterior já rolou; se
                // o legacy ainda existe (instalação intermediária), remove agora.
                let legacy = extension_storage::extension_cookie_file_path();
                if legacy.exists() {
                    if let Err(err) = std::fs::remove_file(&legacy) {
                        tracing::warn!(
                            "cookies: failed to remove stale legacy file {}: {}",
                            legacy.display(),
                            err
                        );
                    }
                }
            }

            // Start the localhost HTTP bridge for the browser extension. This
            // replaces the previous Chrome native-messaging path, which forced
            // us to maintain a hard-coded extension-ID allowlist. Bridge auth
            // is via a per-installation token shown in the Settings UI.
            {
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    local_bridge::spawn(app_handle).await;
                });
            }
            {
                let plugins_dir = core::paths::app_data_dir()
                    .unwrap_or_else(|| std::path::PathBuf::from("."))
                    .join("plugins");
                let host: std::sync::Arc<dyn libreget_plugin_sdk::PluginHost> = std::sync::Arc::new(
                    plugin_host::PluginHostImpl::new(app.handle().clone(), plugins_dir),
                );
                let plugin_mgr = app
                    .handle()
                    .state::<std::sync::Arc<tokio::sync::RwLock<plugin_loader::PluginManager>>>();
                let mgr_for_plugins = std::sync::Arc::clone(&*plugin_mgr);
                let app_emit = app.handle().clone();
                std::thread::Builder::new()
                    .name("plugins-bootstrap".into())
                    .spawn(move || {
                        use tauri::Emitter;

                        // Load already-installed plugins first so they are
                        // usable immediately (and offline), without waiting
                        // on any of the network calls below.
                        {
                            let mut mgr = mgr_for_plugins.blocking_write();
                            let _ = mgr.register_builtin(
                                libreget_plugin_convert::manifest(),
                                Box::new(libreget_plugin_convert::ConvertPlugin::new()),
                                std::sync::Arc::clone(&host),
                            );
                            let _ = mgr.register_builtin(
                                libreget_plugin_telegram::manifest(),
                                Box::new(libreget_plugin_telegram::TelegramPlugin::new()),
                                std::sync::Arc::clone(&host),
                            );
                            let _ = mgr.register_builtin(
                                libreget_plugin_courses::manifest(),
                                Box::new(
                                    libreget_plugin_courses::CoursesPlugin::new()
                                        .with_app(app_emit.clone()),
                                ),
                                std::sync::Arc::clone(&host),
                            );
                            mgr.load_all(std::sync::Arc::clone(&host));
                        }
                        let _ = app_emit.emit("plugins-changed", ());

                        let rt = match tokio::runtime::Runtime::new() {
                            Ok(rt) => rt,
                            Err(e) => {
                                tracing::warn!("plugins-bootstrap runtime failed: {}", e);
                                return;
                            }
                        };
                        rt.block_on(commands::plugins::ensure_default_plugins(
                            std::sync::Arc::clone(&mgr_for_plugins),
                        ));
                        rt.block_on(commands::plugins::auto_update_plugins(
                            std::sync::Arc::clone(&mgr_for_plugins),
                        ));

                        // Load anything newly installed above. load_all is
                        // not idempotent (re-inserting drops the previously
                        // loaded plugin and its dylib), so only load entries
                        // that are not loaded yet.
                        {
                            let mut mgr = mgr_for_plugins.blocking_write();
                            let to_load: Vec<String> = mgr
                                .installed_plugins()
                                .iter()
                                .filter(|p| p.enabled && !mgr.is_loaded(&p.id))
                                .map(|p| p.id.clone())
                                .collect();
                            for id in &to_load {
                                let _ = mgr.load_one(id, std::sync::Arc::clone(&host));
                            }
                        }
                        let _ = app_emit.emit("plugins-changed", ());
                    })
                    .ok();
            }

            std::thread::Builder::new()
                .name("startup-checks".into())
                .spawn(|| {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .expect("startup runtime");
                    rt.block_on(async {
                        // Garante o yt-dlp (zipapp quando há Python, senão o
                        // onefile) antes do primeiro download pedir por ele.
                        if let Err(e) = core::ytdlp::ensure_ytdlp().await {
                            tracing::warn!("yt-dlp not available at startup: {}", e);
                        }
                        core::dependencies::ensure_js_runtime().await;
                        let _ = tokio::task::spawn_blocking(
                            core::ytdlp::cleanup_stale_pyinstaller_dirs,
                        )
                        .await;
                        // O `--update-to` é um bootstrap inteiro do yt-dlp
                        // mais rede, e trocar o binário com download ativo
                        // quebra o processo (B2). Espera o app assentar e só
                        // roda sem yt-dlp em andamento; se a fila está cheia,
                        // tenta de novo a cada 5 min por até uma hora.
                        tokio::time::sleep(std::time::Duration::from_secs(45)).await;
                        for _ in 0..12 {
                            let Some(ytdlp) = core::ytdlp::find_ytdlp_cached().await else {
                                break;
                            };
                            match core::ytdlp::check_ytdlp_update_detailed(&ytdlp).await {
                                Ok(core::ytdlp::UpdateCheck::Updated) => {
                                    tracing::info!("yt-dlp updated successfully");
                                    break;
                                }
                                Ok(core::ytdlp::UpdateCheck::UpToDate)
                                | Ok(core::ytdlp::UpdateCheck::AlreadyChecked) => {
                                    tracing::debug!("yt-dlp already up to date");
                                    break;
                                }
                                Ok(core::ytdlp::UpdateCheck::Busy) => {
                                    tracing::debug!(
                                        "yt-dlp update check deferred: downloads running"
                                    );
                                    tokio::time::sleep(std::time::Duration::from_secs(300))
                                        .await;
                                }
                                Err(e) => {
                                    tracing::warn!("yt-dlp update check failed: {}", e);
                                    break;
                                }
                            }
                        }
                    });
                })
                .ok();

            if let Some(url) = external_url::find_external_url_arg(std::env::args().skip(1)) {
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) =
                        external_url::handle_external_url(&app_handle, url, "command-line").await
                    {
                        tracing::warn!("Failed to handle startup external URL: {}", error);
                    }
                });
            }

            if settings.start_minimized {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                api.prevent_close();
                let _ = window.hide();
            }
            _ => {}
        })
        .invoke_handler(move |invoke| {
            if libreget_app_core::commands::is_shared_command(invoke.message.command()) {
                libreget_app_core::commands::handle_shared_invoke(invoke)
            } else {
                handle_desktop_invoke(invoke)
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let tauri::RunEvent::ExitRequested { .. } = &event {
                let state = app_handle.state::<AppState>();
                let session_mutex = state.torrent_session.clone();
                tauri::async_runtime::block_on(async move {
                    let session_guard = session_mutex.lock().await;
                    let session = session_guard.as_ref().cloned();
                    drop(session_guard);
                    if let Some(session) = session {
                        match tokio::time::timeout(
                            std::time::Duration::from_secs(5),
                            session.stop(),
                        )
                        .await
                        {
                            Ok(()) => tracing::info!("torrent session stopped cleanly"),
                            Err(_) => tracing::warn!(
                                "torrent session stop timed out after 5s; exiting anyway"
                            ),
                        }
                    }
                });
            }
        });
}

fn handle_desktop_invoke(invoke: tauri::ipc::Invoke<tauri::Wry>) -> bool {
    libreget_app_core::commands::dispatch_invoke(
        invoke,
        tauri::generate_handler![
            commands::auth_webview::open_auth_webview,
            commands::browser_extension::browser_extension_status,
            commands::browser_extension::browser_extension_export,
            commands::browser_extension::browser_extension_open_folder,
            commands::clip::clip_video,
            commands::reencode::reencode_video,
            commands::channels::channels_list,
            commands::channels::channel_add,
            commands::channels::channel_remove,
            commands::channels::channel_update,
            commands::channels::channel_check_now,
            commands::channels::sync_channels_tray,
            commands::tray::sync_tray_labels,
            commands::ai::ai_get_config,
            commands::ai::ai_set_config,
            commands::ai::ai_test,
            commands::ai::ai_summarize_url,
            commands::ai::whisper_generate,
            commands::ai::ai_history_list,
            commands::ai::ai_history_clear,
            commands::video_ops::video_op_silence_estimate,
            commands::video_ops::video_op_preset,
            commands::video_ops::video_op_propose,
            commands::video_ops::video_op_run,
            commands::video_ops::detect_shot_changes,
            commands::video_ops::waveform_peaks,
            commands::subtitle_ws::subtitle_load,
            commands::subtitle_ws::subtitle_save,
            commands::subtitle_ws::subtitle_translate,
            commands::subtitle_ws::subtitle_grammar_fix,
            commands::host_queue::host_queue_enqueue_external,
            commands::host_queue::host_queue_report_progress,
            commands::host_queue::host_queue_report_complete,
            commands::rpc::rpc_test_connection,
            commands::rpc::rpc_set_source,
            commands::rpc::rpc_clear_source,
            commands::rpc::rpc_set_idle_stats,
            commands::spicetify::spicetify_status,
            commands::spicetify::spicetify_install,
            commands::spicetify::spicetify_action,
            commands::spicetify::spicetify_set_theme,
            commands::spicetify::spicetify_remove_addon,
            commands::spicetify::spicetify_install_marketplace,
            commands::tools::downloads::tool_aria2_status,
            commands::tools::downloads::tool_aria2_download,
            commands::tools::files::tool_dupes_scan,
            commands::tools::files::tool_shred,
            commands::tools::files::tool_dupes_delete,
            commands::tools::files::tool_rename_plan,
            commands::tools::files::tool_rename_apply,
            commands::tools::files::tool_file_search_backend,
            commands::tools::files::tool_file_search,
            commands::tools::files::tool_awake_set,
            commands::tools::files::tool_awake_get,
            commands::tools::images::tool_upscale_status,
            commands::tools::images::tool_upscale_install,
            commands::tools::images::tool_upscale_run,
            commands::tools::images::tool_ocr_status,
            commands::tools::images::tool_ocr_run,
            commands::tools::images::tool_img_dupes,
            commands::tools::phone::tool_kde_status,
            commands::tools::phone::tool_kde_share,
            commands::tools::phone::tool_kde_ping,
            commands::tools::phone::tool_kde_refresh,
            commands::tools::speech::tool_whisper_status,
            commands::tools::speech::tool_whisper_install,
            commands::tools::speech::tool_whisper_model_download,
            commands::tools::speech::tool_whisper_model_remove,
            commands::tools::speech::tool_whisper_transcribe,
            commands::tools::ai::tool_mcp_status,
            commands::tools::ai::tool_mcp_set_enabled,
            commands::tools::ai::tool_mcp_selftest,
            commands::tools::desktop::tool_hotkeys_get,
            commands::tools::desktop::tool_hotkey_set,
            commands::tools::desktop::tool_autoclick_start,
            commands::tools::desktop::tool_autoclick_stop,
            commands::tools::desktop::tool_autoclick_state,
            commands::tools::desktop::tool_autoclick_mouse,
            commands::tools::desktop::tool_dictation_devices,
            commands::tools::desktop::tool_dictation_options,
            commands::tools::desktop::tool_dictation_set_options,
            commands::tools::desktop::tool_dictation_state,
            commands::tools::desktop::tool_dictation_start,
            commands::tools::desktop::tool_dictation_stop,
            commands::tools::desktop::tool_record_sources,
            commands::tools::desktop::tool_record_state,
            commands::tools::desktop::tool_record_start,
            commands::tools::desktop::tool_record_stop,
            commands::tools::desktop::tool_record_save_replay,
            commands::tools::desktop::tool_vs_status,
            commands::tools::desktop::tool_vs_launch,
            commands::tools::desktop::tool_vs_clone,
            commands::tools::desktop::tool_vs_design,
            commands::tools::desktop::tool_vs_isolate,
            commands::tools::pdf::tool_pdf_status,
            commands::tools::pdf::tool_pdf_info,
            commands::tools::pdf::tool_pdf_merge,
            commands::tools::pdf::tool_pdf_split,
            commands::tools::pdf::tool_pdf_render,
            commands::tools::pdf::tool_pdf_text,
            commands::tools::pdf::tool_pdf_from_images,
            commands::tools::pdf::tool_pdf_compress,
            commands::tools::pdf::tool_pdf_sanitize,
            commands::tools::pdf::tool_pdf_ocr,
            commands::tools::pdf::tool_pdf_office,
            commands::tools::pdf::tool_pdf_repair,
            commands::tools::pdf::tool_pdf_redaction_check,
            commands::tools::system::tool_win_tweaks_status,
            commands::tools::system::tool_win_tweak_apply,
            commands::tools::system::tool_clean_scan,
            commands::tools::system::tool_clean_run,
            commands::tools::system::tool_disk_volumes,
            commands::tools::system::tool_disk_scan,
            commands::tools::system::tool_disk_trash,
            commands::tools::system::tool_startup_list,
            commands::tools::system::tool_startup_set,
            commands::tools::system::tool_uninstall_list,
            commands::tools::system::tool_uninstall_leftovers,
            commands::tools::system::tool_uninstall_run,
            commands::tools::system::tool_debloat_list,
            commands::tools::system::tool_debloat_remove,
            commands::tools::system::tool_debloat_restore,
            commands::tools::system::tool_registry_scan,
            commands::tools::system::tool_registry_fix,
            commands::tools::system::tool_registry_backups_dir,
            commands::tools::system::tool_updater_status,
            commands::tools::system::tool_updater_upgrade,
            commands::dedupe::deduplicate_files,
            commands::dedupe::content_store_stats,
            commands::search::search_videos,
            commands::tools::games::tool_switch_album,
            commands::tools::games::tool_clip_organizer,
            commands::tools::games::tool_protondb,
            commands::tools::system::tool_hosts_read,
            commands::tools::system::tool_hosts_apply,
            commands::tools::system::tool_hosts_restore,
            commands::tools::pdf::tool_pdf_markdown,
        ],
    )
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let path = entry.path();
        let dest_path = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_recursive(&path, &dest_path)?;
        } else if !dest_path.exists() {
            let _ = std::fs::copy(&path, &dest_path);
        }
    }
    Ok(())
}

fn migrate_legacy_omniget_data() {
    let Some(data_dir) = dirs::data_dir() else {
        return;
    };
    let legacy_dir = data_dir.join("com.openselena.omniget");
    let target_dir = data_dir.join("com.openselena.libreget");

    if !legacy_dir.exists() || !legacy_dir.is_dir() {
        return;
    }

    let _ = std::fs::create_dir_all(&target_dir);

    // If libreget.db does not exist or is empty (<= 4096 bytes), adopt omniget.db
    let target_db = target_dir.join("libreget.db");
    let legacy_db = legacy_dir.join("omniget.db");
    let should_migrate_db = !target_db.exists()
        || std::fs::metadata(&target_db)
            .map(|m| m.len() <= 4096)
            .unwrap_or(false);

    if should_migrate_db && legacy_db.exists() {
        tracing::info!("Migrating legacy omniget database to libreget.db");
        let _ = std::fs::copy(&legacy_db, &target_db);
        let legacy_wal = legacy_dir.join("omniget.db-wal");
        let target_wal = target_dir.join("libreget.db-wal");
        if legacy_wal.exists() {
            let _ = std::fs::copy(&legacy_wal, &target_wal);
        }
        let legacy_shm = legacy_dir.join("omniget.db-shm");
        let target_shm = target_dir.join("libreget.db-shm");
        if legacy_shm.exists() {
            let _ = std::fs::copy(&legacy_shm, &target_shm);
        }
    }

    // Migrate settings, state files, and sessions
    let files = [
        "settings.json",
        "media-snapshots.json",
        "queue.wal",
        "telegram_plugin_state.json",
        "telegram.session",
        "study.db",
    ];
    for f in files {
        let src = legacy_dir.join(f);
        let dst = target_dir.join(f);
        if src.exists() && !dst.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }

    // Migrate cookies
    let src_cookies = legacy_dir.join("cookies");
    let dst_cookies = target_dir.join("cookies");
    if src_cookies.exists() && !dst_cookies.exists() {
        let _ = copy_dir_recursive(&src_cookies, &dst_cookies);
    }
}

fn terminate_legacy_omniget_process() {
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("pkill")
            .arg("-x")
            .arg("OmniGet")
            .output();
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/F", "/IM", "OmniGet.exe", "/T"])
            .output();
    }
}

fn cleanup_legacy_omniget_artifacts() {
    #[cfg(target_os = "linux")]
    {
        if let Some(data_dir) = dirs::data_dir() {
            let target = data_dir.join("applications/omniget-handler.desktop");
            if target.exists() {
                let _ = std::fs::remove_file(&target);
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("pkill")
            .arg("-x")
            .arg("OmniGet")
            .output();

        let mut candidates = vec![std::path::PathBuf::from("/Applications/OmniGet.app")];
        if let Some(home) = dirs::home_dir() {
            candidates.push(home.join("Applications/OmniGet.app"));
        }

        for app_path in candidates {
            if app_path.exists() {
                if let Err(err) = std::fs::remove_dir_all(&app_path) {
                    tracing::warn!(
                        "Direct removal of {} failed: {}, attempting chflags unlock",
                        app_path.display(),
                        err
                    );
                    let _ = std::process::Command::new("chflags")
                        .args(["-R", "nouchg", &app_path.to_string_lossy()])
                        .output();
                    let _ = std::fs::remove_dir_all(&app_path);
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(desktop) = dirs::desktop_dir() {
            let lnk = desktop.join("OmniGet.lnk");
            if lnk.exists() {
                let _ = std::fs::remove_file(&lnk);
            }
        }

        if let Some(roaming) = dirs::data_dir() {
            let start_menu = roaming.join(r"Microsoft\Windows\Start Menu\Programs");
            let lnk = start_menu.join("OmniGet.lnk");
            if lnk.exists() {
                let _ = std::fs::remove_file(&lnk);
            }
            let dir = start_menu.join("OmniGet");
            if dir.exists() {
                let _ = std::fs::remove_dir_all(&dir);
            }
        }

        if let Some(local_appdata) = dirs::data_local_dir() {
            let legacy_install = local_appdata.join("OmniGet");
            if legacy_install.exists() {
                let uninst = legacy_install.join("uninstall.exe");
                if uninst.exists() {
                    let _ = std::process::Command::new(&uninst).arg("/S").output();
                }
                let _ = std::fs::remove_dir_all(&legacy_install);
            }
        }
    }
}
