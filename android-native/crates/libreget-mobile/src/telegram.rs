use crate::{AbortOnDrop, MobileCore, MobileError};
use libreget_mobile_core::ffmpeg;
use libreget_mobile_core::library::NewAsset;
use libreget_mobile_core::queue::Core;
use libreget_mobile_core::tools::Tool;
use libreget_mobile_core::util::now_ms;
use libreget_mobile_telegram::TelegramPlugin;
use libreget_plugin_sdk::{LibregetPlugin, PluginHost, ProxyConfig};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::runtime::Handle;

#[uniffi::export(with_foreign)]
pub trait TelegramListener: Send + Sync {
    fn on_event(&self, name: String, payload_json: String);
    fn on_file_imported(&self, asset_id: i64, thumb: Option<String>);
}

pub(crate) struct MobilePluginHost {
    core: Core,
    rt: Handle,
    listener: Mutex<Option<Arc<dyn TelegramListener>>>,
    imported_paths: Arc<Mutex<HashSet<PathBuf>>>,
}

impl MobilePluginHost {
    pub(crate) fn new(core: Core, rt: Handle) -> Arc<Self> {
        Arc::new(Self {
            core,
            rt,
            listener: Mutex::new(None),
            imported_paths: Arc::new(Mutex::new(HashSet::new())),
        })
    }

    pub(crate) fn set_listener(&self, listener: Option<Arc<dyn TelegramListener>>) {
        *self.listener.lock().unwrap_or_else(|p| p.into_inner()) = listener;
    }

    fn settings_file(&self, plugin_id: &str) -> PathBuf {
        self.plugin_data_dir(plugin_id).join("settings.json")
    }

    fn schedule_download_import(&self, raw_path: String, title: String) {
        let core = self.core.clone();
        let listener = self
            .listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let imported = self.imported_paths.clone();
        self.rt.spawn(async move {
            let path = PathBuf::from(&raw_path);
            let targets: Vec<PathBuf> = if path.is_file() {
                vec![path]
            } else if path.is_dir() {
                let mut out = Vec::new();
                if let Ok(entries) = std::fs::read_dir(&path) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                            if !name.starts_with('.') && !name.ends_with(".part") {
                                out.push(p);
                            }
                        }
                    }
                }
                out
            } else {
                return;
            };

            for file in targets {
                {
                    let mut guard = imported.lock().unwrap_or_else(|p| p.into_inner());
                    if !guard.insert(file.clone()) {
                        continue;
                    }
                }
                let item_title = if targets_single_title(&file, &raw_path, &title) {
                    title.clone()
                } else {
                    file.file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                };
                match import_telegram_file(&core, &file, &item_title).await {
                    Ok((asset_id, thumb)) => {
                        if let Some(l) = &listener {
                            l.on_file_imported(asset_id, thumb);
                        }
                    }
                    Err(e) => {
                        tracing::warn!(
                            "Telegram library import failed for {}: {e}",
                            file.display()
                        );
                        if let Some(l) = &listener {
                            l.on_event(
                                "telegram-toast".to_string(),
                                json!({
                                    "type": "error",
                                    "message": format!("Import failed: {e}")
                                })
                                .to_string(),
                            );
                        }
                    }
                }
            }
        });
    }
}

fn targets_single_title(file: &Path, raw_path: &str, title: &str) -> bool {
    !title.trim().is_empty() && file == Path::new(raw_path)
}

async fn import_telegram_file(
    core: &Core,
    path: &Path,
    title: &str,
) -> anyhow::Result<(i64, Option<String>)> {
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
        .unwrap_or_else(|| libreget_mobile_core::detect::media_kind_of_ext(&ext).to_string());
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
        let target = core.paths.thumbs.join(format!("tg-{}.jpg", now_ms()));
        ffmpeg::thumbnail(&tools, path, &kind, duration, &target)
            .await
            .ok()
            .map(|_| target)
    } else {
        None
    };
    let thumb_str = thumb.as_ref().map(|p| p.to_string_lossy().to_string());

    let asset = NewAsset {
        kind,
        title: if title.trim().is_empty() {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        } else {
            title.to_string()
        },
        description: String::new(),
        source_url: String::new(),
        page_url: "https://t.me".to_string(),
        site: "Telegram".to_string(),
        uploader: String::new(),
        path: path.to_path_buf(),
        format,
        width,
        height,
        duration,
        size,
        thumb,
        tags: vec!["telegram".to_string()],
        parent_id: None,
        live: false,
        clip: false,
    };
    let id = core.lib.add(&asset)?;
    core.emit_library();
    Ok((id, thumb_str))
}

impl PluginHost for MobilePluginHost {
    fn emit_event(&self, name: &str, payload: Value) -> anyhow::Result<()> {
        if let Some(l) = self
            .listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
        {
            l.on_event(name.to_string(), payload.to_string());
        }
        if name == "generic-download-complete"
            && payload.get("success").and_then(Value::as_bool) == Some(true)
        {
            if let Some(path) = payload.get("file_path").and_then(Value::as_str) {
                let title = payload
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                self.schedule_download_import(path.to_string(), title);
            }
        }
        Ok(())
    }

    fn show_toast(&self, toast_type: &str, message: &str) -> anyhow::Result<()> {
        if let Some(l) = self
            .listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
        {
            l.on_event(
                "telegram-toast".to_string(),
                json!({ "type": toast_type, "message": message }).to_string(),
            );
        }
        Ok(())
    }

    fn plugin_data_dir(&self, plugin_id: &str) -> PathBuf {
        let dir = self.core.paths.data.join("plugins").join(plugin_id);
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::warn!("Failed creating plugin data dir {}: {e}", dir.display());
        }
        dir
    }

    fn plugin_frontend_dir(&self, plugin_id: &str) -> PathBuf {
        self.plugin_data_dir(plugin_id).join("frontend")
    }

    fn get_settings(&self, plugin_id: &str) -> Value {
        std::fs::read_to_string(self.settings_file(plugin_id))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null)
    }

    fn save_settings(&self, plugin_id: &str, settings: Value) -> anyhow::Result<()> {
        let path = self.settings_file(plugin_id);
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(&path, serde_json::to_vec_pretty(&settings)?)?;
        Ok(())
    }

    fn proxy_config(&self) -> Option<ProxyConfig> {
        let settings = self.core.settings();
        if settings.proxy_mode != "manual" {
            return None;
        }
        let raw = settings.proxy_url.trim();
        if raw.is_empty() {
            return None;
        }
        let normalized = if raw.contains("://") {
            raw.to_string()
        } else {
            format!("http://{raw}")
        };
        let parsed = url::Url::parse(&normalized).ok()?;
        let host = parsed.host_str()?.to_string();
        let port = parsed.port_or_known_default()?;
        let scheme = parsed.scheme().to_ascii_lowercase();
        let proxy_type = if scheme.starts_with("socks") {
            "socks5".to_string()
        } else {
            "http".to_string()
        };
        let username = (!parsed.username().is_empty()).then(|| parsed.username().to_string());
        let password = parsed.password().map(str::to_string);
        Some(ProxyConfig {
            proxy_type,
            host,
            port,
            username,
            password,
        })
    }

    fn tool_path(&self, tool: &str) -> Option<PathBuf> {
        let t = match tool {
            "yt-dlp" => Tool::YtDlp,
            "ffmpeg" => Tool::Ffmpeg,
            "ffprobe" => Tool::Ffprobe,
            "aria2c" => Tool::Aria2,
            _ => return None,
        };
        self.core.toolbox().path(t).ok()
    }

    fn default_output_dir(&self) -> PathBuf {
        let dir = self.core.paths.movies.join("Telegram");
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::warn!("Failed creating Telegram output dir {}: {e}", dir.display());
        }
        dir
    }

    fn external_data_cache(&self, plugin_id: &str, namespace: &str) -> anyhow::Result<PathBuf> {
        let dir = self
            .core
            .paths
            .work
            .join("plugin-cache")
            .join(plugin_id)
            .join(namespace);
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
}

pub(crate) fn init_telegram(
    core: &Core,
    rt: &Handle,
) -> (Arc<TelegramPlugin>, Arc<MobilePluginHost>) {
    libreget_mobile_telegram::set_data_dir(core.paths.data.clone());
    let host = MobilePluginHost::new(core.clone(), rt.clone());
    let mut plugin = TelegramPlugin::new();
    if let Err(e) = plugin.initialize(host.clone()) {
        tracing::error!("Telegram plugin initialization failed: {e}");
    }
    (Arc::new(plugin), host)
}

#[uniffi::export]
impl MobileCore {
    pub fn telegram_set_listener(&self, listener: Option<Arc<dyn TelegramListener>>) {
        self.telegram_host.set_listener(listener);
    }

    pub fn telegram_commands(&self) -> Vec<String> {
        self.telegram.commands()
    }

    pub async fn telegram_invoke(
        &self,
        command: String,
        args_json: String,
    ) -> Result<String, MobileError> {
        let args: Value = if args_json.trim().is_empty() {
            json!({})
        } else {
            serde_json::from_str(&args_json).map_err(|e| {
                MobileError::from(anyhow::anyhow!("invalid telegram args JSON: {e}"))
            })?
        };
        let plugin = self.telegram.clone();
        let mut task = AbortOnDrop(self.rt.spawn(async move {
            plugin
                .handle_command(command, args)
                .await
                .map_err(|msg| anyhow::anyhow!(msg))
        }));
        let val = (&mut task.0)
            .await
            .map_err(|e| MobileError::from(anyhow::anyhow!("telegram task: {e}")))??;
        serde_json::to_string(&val)
            .map_err(|e| MobileError::from(anyhow::anyhow!("telegram serialize: {e}")))
    }
}
