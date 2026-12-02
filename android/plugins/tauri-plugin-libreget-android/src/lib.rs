use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use async_trait::async_trait;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use tauri::{
    plugin::{Builder, TauriPlugin},
    AppHandle, Emitter, Manager, Runtime,
};
use tokio_util::sync::CancellationToken;

pub mod models;

#[cfg(not(target_os = "android"))]
mod desktop;
#[cfg(target_os = "android")]
mod mobile;

#[cfg(not(target_os = "android"))]
pub use desktop::LibreGetAndroid;
#[cfg(target_os = "android")]
pub use mobile::LibreGetAndroid;

use libreget_app_core::core::queue::{QueueItemInfo, QueueObserver, QueueStatus};
use libreget_core::core::external_runner::{ExternalRunner, LineCallback, RunnerOutput};
use libreget_plugin_courses::auth_bridge::AuthWebviewProvider;
pub use models::{
    AndroidPermissionsStatus, AuthCookieEntry, AuthWebViewRequest, AuthWebViewResult,
    DynamicThemePalette, ImportPickedFileRequest, ImportPickedFileResult, ImportedFileEntry,
    InstallApkResult, QuickShareStatus, RuntimeCapabilities, SafDirectoryResult,
    SaveDocumentRequest, SaveDocumentResult, ViewportInsets,
};

#[tauri::command]
async fn get_runtime_capabilities<R: Runtime>(
    app: AppHandle<R>,
) -> Result<RuntimeCapabilities, String> {
    app.libreget_android().get_runtime_capabilities().await
}

#[tauri::command]
async fn check_permissions<R: Runtime>(
    app: AppHandle<R>,
) -> Result<AndroidPermissionsStatus, String> {
    app.libreget_android().check_permissions().await
}

#[tauri::command]
async fn request_notification_permission<R: Runtime>(
    app: AppHandle<R>,
) -> Result<AndroidPermissionsStatus, String> {
    app.libreget_android()
        .request_notification_permission()
        .await
}

#[tauri::command]
async fn request_storage_permission<R: Runtime>(
    app: AppHandle<R>,
) -> Result<AndroidPermissionsStatus, String> {
    app.libreget_android().request_storage_permission().await
}

#[tauri::command]
async fn open_app_settings<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    app.libreget_android().open_app_settings().await
}

#[tauri::command]
async fn pick_saf_directory<R: Runtime>(app: AppHandle<R>) -> Result<SafDirectoryResult, String> {
    app.libreget_android().pick_saf_directory().await
}

#[tauri::command]
async fn import_picked_file<R: Runtime>(
    app: AppHandle<R>,
    request: Option<ImportPickedFileRequest>,
) -> Result<ImportPickedFileResult, String> {
    app.libreget_android()
        .import_picked_file(request.unwrap_or_default())
        .await
}

#[tauri::command]
async fn save_document<R: Runtime>(
    app: AppHandle<R>,
    request: SaveDocumentRequest,
) -> Result<SaveDocumentResult, String> {
    app.libreget_android().save_document(request).await
}

#[tauri::command]
async fn open_path_default<R: Runtime>(app: AppHandle<R>, path: String) -> Result<(), String> {
    app.libreget_android().open_path_default(&path).await
}

#[tauri::command]
async fn reveal_file<R: Runtime>(app: AppHandle<R>, path: String) -> Result<(), String> {
    app.libreget_android().reveal_file(&path).await
}

#[tauri::command]
async fn write_content_uri<R: Runtime>(
    app: AppHandle<R>,
    uri: String,
    text: Option<String>,
    data_base64: Option<String>,
) -> Result<(), String> {
    let bytes = if let Some(b64) = data_base64 {
        STANDARD
            .decode(b64.as_bytes())
            .map_err(|e| format!("Invalid base64 payload: {}", e))?
    } else if let Some(raw_text) = text {
        raw_text.into_bytes()
    } else {
        return Err("Missing text or dataBase64 payload".to_string());
    };
    app.libreget_android().write_content_uri(&uri, &bytes).await
}

#[tauri::command]
async fn get_viewport_insets<R: Runtime>(app: AppHandle<R>) -> Result<ViewportInsets, String> {
    app.libreget_android().get_viewport_insets().await
}

#[tauri::command]
async fn get_dynamic_theme_palette<R: Runtime>(
    app: AppHandle<R>,
    dark: Option<bool>,
) -> Result<DynamicThemePalette, String> {
    app.libreget_android().get_dynamic_theme_palette(dark).await
}

#[tauri::command]
async fn get_quick_share_enabled<R: Runtime>(
    app: AppHandle<R>,
) -> Result<QuickShareStatus, String> {
    app.libreget_android().get_quick_share_enabled().await
}

#[tauri::command]
async fn set_quick_share_enabled<R: Runtime>(
    app: AppHandle<R>,
    enabled: bool,
) -> Result<QuickShareStatus, String> {
    app.libreget_android()
        .set_quick_share_enabled(enabled)
        .await
}

pub trait LibreGetAndroidExt<R: Runtime> {
    fn libreget_android(&self) -> &LibreGetAndroid<R>;
}

impl<R: Runtime, T: Manager<R>> LibreGetAndroidExt<R> for T {
    fn libreget_android(&self) -> &LibreGetAndroid<R> {
        self.state::<LibreGetAndroid<R>>().inner()
    }
}

pub struct AndroidExternalRunner<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> AndroidExternalRunner<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }
}

#[async_trait]
impl<R: Runtime> ExternalRunner for AndroidExternalRunner<R> {
    async fn is_available(&self, tool: &str) -> bool {
        self.app.libreget_android().is_tool_available(tool).await
    }

    fn is_available_sync(&self, tool: &str) -> bool {
        self.app.libreget_android().is_tool_available_sync(tool)
    }

    async fn version(&self, tool: &str) -> Option<String> {
        self.app.libreget_android().tool_version(tool).await
    }

    async fn update_tool(
        &self,
        tool: &str,
        channel: Option<&str>,
    ) -> anyhow::Result<Option<String>> {
        let res = match tool {
            "yt-dlp" => self
                .app
                .libreget_android()
                .update_ytdlp(channel)
                .await
                .map_err(|e| anyhow::anyhow!("{}", e))?,
            "gallery-dl" => self
                .app
                .libreget_android()
                .update_gallery_dl()
                .await
                .map_err(|e| anyhow::anyhow!("{}", e))?,
            _ => anyhow::bail!("Updating '{}' is not supported on mobile", tool),
        };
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
        let (success, exit_code, stdout, stderr) = self
            .app
            .libreget_android()
            .execute_process(tool, args, false, None, None, cancel)
            .await?;
        Ok(RunnerOutput {
            success,
            exit_code,
            stdout,
            stderr,
        })
    }

    async fn run_streaming(
        &self,
        tool: &str,
        args: &[String],
        cancel: CancellationToken,
        on_stdout: LineCallback,
        on_stderr: LineCallback,
    ) -> anyhow::Result<RunnerOutput> {
        let (success, exit_code, stdout, stderr) = self
            .app
            .libreget_android()
            .execute_process(
                tool,
                args,
                true,
                Some(on_stdout),
                Some(on_stderr),
                Some(cancel),
            )
            .await?;
        Ok(RunnerOutput {
            success,
            exit_code,
            stdout,
            stderr,
        })
    }
}

pub struct AndroidAuthProvider<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> AndroidAuthProvider<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self { app }
    }
}

#[async_trait]
impl<R: Runtime> AuthWebviewProvider for AndroidAuthProvider<R> {
    async fn authenticate_hotmart(
        &self,
        email: &str,
        password: &str,
    ) -> anyhow::Result<Vec<(String, String)>> {
        let email_json = serde_json::to_string(email)?;
        let password_json = serde_json::to_string(password)?;
        let init_script = format!(
            r#"(function() {{
                if (window.location.hostname !== 'sso.hotmart.com') return;
                var filled = false;
                function dismissCookies() {{
                    try {{
                        var el = document.querySelector('#hotmart-cookie-policy');
                        if (el && el.shadowRoot) {{
                            var btn = el.shadowRoot.querySelector('button.cookie-policy-accept-all');
                            if (btn) btn.click();
                        }}
                    }} catch(e) {{}}
                }}
                function fillForm() {{
                    if (filled) return;
                    var u = document.querySelector('#username');
                    var p = document.querySelector('#password');
                    if (!u || !p) return;
                    filled = true;
                    var s = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
                    s.call(u, {email_json});
                    u.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    u.dispatchEvent(new Event('change', {{ bubbles: true }}));
                    s.call(p, {password_json});
                    p.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    p.dispatchEvent(new Event('change', {{ bubbles: true }}));
                    setTimeout(function() {{
                        var btn = document.querySelector('[name=submit]');
                        if (btn) btn.click();
                    }}, 500);
                }}
                dismissCookies();
                setTimeout(dismissCookies, 1000);
                setTimeout(fillForm, 1200);
                setInterval(fillForm, 500);
            }})()"#
        );

        let result = self
            .app
            .libreget_android()
            .open_auth_webview(AuthWebViewRequest {
                url: "https://sso.hotmart.com/login?redirect=https%3A%2F%2Fconsumer.hotmart.com"
                    .to_string(),
                title: "Hotmart Login".to_string(),
                cookie_domains: vec![
                    ".hotmart.com".to_string(),
                    "sso.hotmart.com".to_string(),
                    "consumer.hotmart.com".to_string(),
                    "hotmart.com".to_string(),
                ],
                success_url_contains: Some("consumer.hotmart.com".to_string()),
                wait_for_cookie: Some("hmVlcIntegration".to_string()),
                initialization_script: Some(init_script),
                user_agent: None,
                timeout_secs: Some(180),
                incognito: false,
            })
            .await
            .map_err(|e| anyhow::anyhow!("{}", e))?;

        Ok(result
            .cookies
            .into_iter()
            .map(|c| (c.name, c.value))
            .collect())
    }

    async fn authenticate_udemy(&self, email: &str) -> anyhow::Result<Vec<(String, String)>> {
        let email_json = serde_json::to_string(email)?;
        let init_script = format!(
            r#"(function() {{
                if (window.location.hostname !== 'www.udemy.com') return;
                var filled = false;
                function fillEmail() {{
                    if (filled) return;
                    var input = document.querySelector('input[name="email"], input[name="Email"], input[type="email"]');
                    if (!input) return;
                    filled = true;
                    var s = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set;
                    s.call(input, {email_json});
                    input.dispatchEvent(new Event('input', {{ bubbles: true }}));
                    input.dispatchEvent(new Event('change', {{ bubbles: true }}));
                    setTimeout(function() {{
                        var btn = document.querySelector('button[type="submit"], form button');
                        if (btn) btn.click();
                    }}, 500);
                }}
                setTimeout(fillEmail, 1200);
                setInterval(fillEmail, 500);
            }})()"#
        );

        let result = self
            .app
            .libreget_android()
            .open_auth_webview(AuthWebViewRequest {
                url: "https://www.udemy.com/join/passwordless-auth/?locale=en_US&next=https%3A%2F%2Fwww.udemy.com%2F&response_type=html&action=login".to_string(),
                title: "Udemy Login".to_string(),
                cookie_domains: vec![
                    ".udemy.com".to_string(),
                    "www.udemy.com".to_string(),
                    "udemy.com".to_string(),
                ],
                success_url_contains: None,
                wait_for_cookie: Some("access_token,ud_cache_logged_in".to_string()),
                initialization_script: Some(init_script),
                user_agent: None,
                timeout_secs: Some(180),
                incognito: false,
            })
            .await
            .map_err(|e| anyhow::anyhow!("{}", e))?;

        Ok(result
            .cookies
            .into_iter()
            .map(|c| (c.name, c.value))
            .collect())
    }

    async fn udemy_api_get(&self, portal_name: &str, url: &str) -> anyhow::Result<String> {
        self.app
            .libreget_android()
            .udemy_api_get(portal_name, url)
            .await
    }
}

static FG_GENERATION: AtomicU64 = AtomicU64::new(0);
static LAST_FG_ACTIVE: AtomicU64 = AtomicU64::new(0);
static LAST_FG_UPDATE_MS: AtomicU64 = AtomicU64::new(0);

pub struct AndroidQueueObserver {
    app: AppHandle,
}

impl AndroidQueueObserver {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl QueueObserver for AndroidQueueObserver {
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
        if active_count > 0 && active_count == prev_active && now_ms.saturating_sub(last_ms) < 500 {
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
        let prevent_sleep = libreget_app_core::storage::config::load_settings(&self.app)
            .advanced
            .prevent_sleep;

        let gen_id = FG_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let handle = self.app.clone();
        tauri::async_runtime::spawn(async move {
            if FG_GENERATION.load(Ordering::SeqCst) != gen_id {
                return;
            }
            if let Err(err) = handle
                .libreget_android()
                .update_foreground_service(
                    active_count,
                    avg_percent,
                    total_speed,
                    active_title,
                    prevent_sleep,
                )
                .await
            {
                tracing::debug!("Foreground service update skipped: {}", err);
            }
        });
    }
}

pub async fn bilibili_webview_auth<R: Runtime>(
    app: &AppHandle<R>,
) -> Result<Vec<(String, String)>, String> {
    let result = app
        .libreget_android()
        .open_auth_webview(AuthWebViewRequest {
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
            user_agent: None,
            timeout_secs: Some(600),
            incognito: false,
        })
        .await
        .map_err(|e| format!("errors.bilibili.network_failed: {}", e))?;

    Ok(result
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

pub async fn export_download_to_media_store<R: Runtime>(
    app: &AppHandle<R>,
    file_path: &Path,
    title: &str,
    platform: &str,
    destination_uri: &str,
    organize_by_platform: bool,
) -> Option<PathBuf> {
    let source = file_path.to_string_lossy().to_string();
    let trimmed_dest = destination_uri.trim();
    let dest_opt = (!trimmed_dest.is_empty()).then_some(trimmed_dest);
    match app
        .libreget_android()
        .export_to_media_store(&source, title, platform, dest_opt, organize_by_platform)
        .await
    {
        Ok(res) => res.exported_path.filter(|p| !p.is_empty()).and_then(|p| {
            if p.starts_with("content://") {
                Some(PathBuf::from(p))
            } else {
                let pb = PathBuf::from(p);
                pb.exists().then_some(pb)
            }
        }),
        Err(err) => {
            tracing::warn!("MediaStore export failed for '{}': {}", source, err);
            None
        }
    }
}

pub async fn warm_runtime_and_register_shares(app: AppHandle) {
    let warm_app = app.clone();
    tauri::async_runtime::spawn(async move {
        match warm_app.libreget_android().get_runtime_capabilities().await {
            Ok(caps) => {
                if let Some(err) = caps.ytdlp_error.as_deref() {
                    tracing::warn!("Android yt-dlp warm check error: {}", err);
                }
                if let Some(err) = caps.ffmpeg_error.as_deref() {
                    tracing::warn!("Android FFmpeg warm check error: {}", err);
                }
                libreget_core::core::ytdlp::reset_ytdlp_cache();
                libreget_core::core::ytdlp::reset_ffmpeg_location_cache();
                libreget_core::core::ffmpeg::reset_ffmpeg_available_cache();
                let _ = tauri::Emitter::emit(&warm_app, "deps-status-changed", caps);
            }
            Err(err) => {
                tracing::warn!("Failed to pre-warm Android yt-dlp/FFmpeg runtime: {}", err);
            }
        }
    });

    let action_app = app.clone();
    app.libreget_android()
        .activate_service_action_handler(move |action| {
            let handle = action_app.clone();
            tauri::async_runtime::spawn(async move {
                let state = handle.state::<libreget_app_core::AppState>();
                match action.as_str() {
                    "pauseAll" | "timeout" => {
                        let _ = libreget_app_core::commands::downloads::pause_all_downloads(
                            handle.clone(),
                            state,
                        )
                        .await;
                        let _ = handle.emit(
                            "android-service-action",
                            serde_json::json!({ "action": action }),
                        );
                    }
                    "cancelAll" => {
                        let _ = libreget_app_core::commands::downloads::cancel_all_downloads(
                            handle.clone(),
                            state,
                        )
                        .await;
                        let _ = handle
                            .libreget_android()
                            .update_foreground_service(0, 0.0, 0.0, None, false)
                            .await;
                        let _ = handle.emit(
                            "android-service-action",
                            serde_json::json!({ "action": "cancelAll" }),
                        );
                    }
                    _ => {}
                }
            });
        });

    let share_app = app.clone();
    app.libreget_android()
        .activate_share_handler(move |shared_url, mode| {
            let handle = share_app.clone();
            tauri::async_runtime::spawn(async move {
                let source = if mode.as_deref() == Some("prefill") {
                    "share-prefill"
                } else {
                    "share-intent"
                };
                if let Err(err) = libreget_app_core::external_url::handle_external_url(
                    &handle, shared_url, source,
                )
                .await
                {
                    tracing::warn!("Failed to handle Android shared URL: {}", err);
                }
            });
        })
        .await;
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("libreget-android")
        .invoke_handler(tauri::generate_handler![
            get_runtime_capabilities,
            check_permissions,
            request_notification_permission,
            request_storage_permission,
            open_app_settings,
            pick_saf_directory,
            import_picked_file,
            save_document,
            open_path_default,
            reveal_file,
            write_content_uri,
            get_viewport_insets,
            get_dynamic_theme_palette,
            get_quick_share_enabled,
            set_quick_share_enabled,
        ])
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let bridge = mobile::init(app, api)?;
            #[cfg(not(target_os = "android"))]
            let bridge = desktop::init(app, api)?;

            app.manage(bridge);
            Ok(())
        })
        .build()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopAuthWebviewInput {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub cookie_domains: Vec<String>,
    pub success_url_contains: Option<String>,
    pub wait_for_cookie: Option<String>,
    pub initialization_script: Option<String>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    #[serde(default)]
    pub incognito: Option<bool>,
}

impl From<DesktopAuthWebviewInput> for AuthWebViewRequest {
    fn from(input: DesktopAuthWebviewInput) -> Self {
        Self {
            url: input.url,
            title: input.title,
            cookie_domains: input.cookie_domains,
            success_url_contains: input.success_url_contains,
            wait_for_cookie: input.wait_for_cookie,
            initialization_script: input.initialization_script,
            user_agent: None,
            timeout_secs: Some(600),
            incognito: input.incognito.unwrap_or(false),
        }
    }
}

pub fn extract_url_from_share_text(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("magnet:") || trimmed.starts_with("p2p:") {
        return Some(trimmed.to_string());
    }
    for token in trimmed.split_whitespace() {
        let candidate = token
            .trim_matches(|c: char| matches!(c, '<' | '>' | '"' | '\'' | '(' | ')' | ',' | ';'));
        if candidate.starts_with("https://")
            || candidate.starts_with("http://")
            || candidate.starts_with("libreget://")
            || candidate.starts_with("magnet:")
        {
            return Some(candidate.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::extract_url_from_share_text;

    #[test]
    fn extracts_url_after_title_prefix() {
        assert_eq!(
            extract_url_from_share_text("Cool Video Title https://youtu.be/dQw4w9WgXcQ?si=abc"),
            Some("https://youtu.be/dQw4w9WgXcQ?si=abc".to_string())
        );
    }

    #[test]
    fn extracts_wrapped_url_and_magnet() {
        assert_eq!(
            extract_url_from_share_text("<https://x.com/user/status/123456>"),
            Some("https://x.com/user/status/123456".to_string())
        );
        assert_eq!(
            extract_url_from_share_text("magnet:?xt=urn:btih:0123456789abcdef"),
            Some("magnet:?xt=urn:btih:0123456789abcdef".to_string())
        );
        assert_eq!(extract_url_from_share_text("just plain notes"), None);
    }
}
