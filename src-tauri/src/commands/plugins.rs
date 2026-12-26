use std::sync::Arc;

use libreget_plugin_sdk::{PluginHost, PluginManifest, RegistryEntry};
use serde::{Deserialize, Serialize};
use tauri::Emitter;

use crate::plugin_host::PluginHostImpl;
use crate::plugin_loader::{
    PluginLoadError, PluginManager, REMOTE_PLUGINS_DISABLED_MSG, REMOTE_PLUGINS_ENABLED,
};

fn emit_plugins_changed(app: &tauri::AppHandle) {
    let _ = app.emit("plugins-changed", ());
}

fn build_plugin_host(
    app: &tauri::AppHandle,
    plugins_dir: std::path::PathBuf,
) -> Arc<dyn PluginHost> {
    Arc::new(PluginHostImpl::new(app.clone(), plugins_dir))
}

/// Central rejection for every remote-install path while
/// `REMOTE_PLUGINS_ENABLED` is off. Callers invoke it before any network
/// request or disk write, so a disabled build fails closed.
fn remote_plugins_rejection() -> Result<(), String> {
    if REMOTE_PLUGINS_ENABLED {
        Ok(())
    } else {
        Err(REMOTE_PLUGINS_DISABLED_MSG.to_string())
    }
}

#[derive(Debug, Serialize)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub enabled: bool,
    pub loaded: bool,
    pub icon: Option<String>,
    pub nav: Vec<PluginNavInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub load_error: Option<PluginLoadError>,
}

#[derive(Debug, Serialize)]
pub struct PluginNavInfo {
    pub route: String,
    pub label: std::collections::HashMap<String, String>,
    pub icon_svg: Option<String>,
    pub group: String,
    pub order: u32,
}

#[tauri::command]
pub fn list_plugins(
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
) -> Result<Vec<PluginInfo>, String> {
    let manager = state.blocking_read();
    let installed = manager.installed_plugins();

    let infos: Vec<PluginInfo> = installed
        .iter()
        .map(|entry| {
            let loaded = manager.get(&entry.id);
            match loaded {
                Some(lp) => PluginInfo {
                    id: entry.id.clone(),
                    name: lp.manifest.name.clone(),
                    version: lp.manifest.version.clone(),
                    description: lp.manifest.description.clone(),
                    author: lp.manifest.author.clone(),
                    enabled: entry.enabled,
                    loaded: true,
                    icon: lp.manifest.icon.clone(),
                    nav: lp
                        .manifest
                        .nav
                        .iter()
                        .map(|n| PluginNavInfo {
                            route: n.route.clone(),
                            label: n.label.clone(),
                            icon_svg: n.icon_svg.clone(),
                            group: match n.group {
                                libreget_plugin_sdk::NavGroup::Primary => "primary".into(),
                                libreget_plugin_sdk::NavGroup::Secondary => "secondary".into(),
                            },
                            order: n.order,
                        })
                        .collect(),
                    load_error: None,
                },
                None => {
                    let load_error = manager.load_error(&entry.id).cloned();
                    let manifest_path = manager.plugins_dir().join(&entry.id).join("plugin.json");
                    let manifest: Option<libreget_plugin_sdk::PluginManifest> =
                        std::fs::read_to_string(&manifest_path)
                            .ok()
                            .and_then(|s| serde_json::from_str(&s).ok());
                    match manifest {
                        Some(m) => PluginInfo {
                            id: entry.id.clone(),
                            name: m.name,
                            version: m.version,
                            description: m.description,
                            author: m.author,
                            enabled: entry.enabled,
                            loaded: false,
                            icon: m.icon,
                            nav: m
                                .nav
                                .iter()
                                .map(|n| PluginNavInfo {
                                    route: n.route.clone(),
                                    label: n.label.clone(),
                                    icon_svg: n.icon_svg.clone(),
                                    group: match n.group {
                                        libreget_plugin_sdk::NavGroup::Primary => "primary".into(),
                                        libreget_plugin_sdk::NavGroup::Secondary => {
                                            "secondary".into()
                                        }
                                    },
                                    order: n.order,
                                })
                                .collect(),
                            load_error,
                        },
                        None => PluginInfo {
                            id: entry.id.clone(),
                            name: entry.id.clone(),
                            version: entry.version.clone(),
                            description: String::new(),
                            author: String::new(),
                            enabled: entry.enabled,
                            loaded: false,
                            icon: None,
                            nav: Vec::new(),
                            load_error,
                        },
                    }
                }
            }
        })
        .collect();

    Ok(infos)
}

#[tauri::command]
pub fn get_plugin_frontend_path(
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
    plugin_id: String,
) -> Result<String, String> {
    let manager = state.blocking_read();
    let frontend_dir = manager
        .plugin_dir(&plugin_id)
        .map_err(|e| e.to_string())?
        .join("frontend");
    if !frontend_dir.exists() {
        return Err(format!("Plugin '{}' has no frontend", plugin_id));
    }
    Ok(frontend_dir.to_string_lossy().to_string())
}

#[tauri::command]
pub fn set_plugin_enabled(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
    plugin_id: String,
    enabled: bool,
) -> Result<(), String> {
    {
        let mut manager = state.blocking_write();
        manager
            .set_enabled(&plugin_id, enabled)
            .map_err(|e| e.to_string())?;
        if enabled && !manager.is_loaded(&plugin_id) {
            let plugins_dir = manager.plugins_dir().to_path_buf();
            let host = build_plugin_host(&app, plugins_dir);
            let _ = manager.load_one(&plugin_id, host);
        }
    }
    emit_plugins_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn uninstall_plugin(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
    plugin_id: String,
) -> Result<(), String> {
    {
        let mut manager = state.blocking_write();
        manager.unregister(&plugin_id).map_err(|e| e.to_string())?;
    }
    emit_plugins_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn get_loaded_plugin_manifests(
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
) -> Result<Vec<PluginManifest>, String> {
    let manager = state.blocking_read();
    Ok(manager.loaded_manifests().into_iter().cloned().collect())
}

#[tauri::command]
pub fn get_plugin_i18n(
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
    plugin_id: String,
    locale: String,
) -> Result<serde_json::Value, String> {
    let manager = state.blocking_read();
    let i18n_dir = manager
        .plugin_dir(&plugin_id)
        .map_err(|e| e.to_string())?
        .join("i18n");
    let locale_file = i18n_dir.join(format!("{}.json", locale));
    if !locale_file.exists() {
        let fallback = i18n_dir.join("en.json");
        if !fallback.exists() {
            return Ok(serde_json::json!({}));
        }
        let content = std::fs::read_to_string(&fallback).map_err(|e| e.to_string())?;
        return serde_json::from_str(&content).map_err(|e| e.to_string());
    }
    let content = std::fs::read_to_string(&locale_file).map_err(|e| e.to_string())?;
    serde_json::from_str(&content).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn plugin_command(
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
    plugin_id: String,
    command: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let manager = state.read().await;
    let is_builtin = manager.is_builtin(&plugin_id);
    manager
        .handle_command(&plugin_id, &command, args)
        .await
        .map_err(|e| {
            let lower = e.to_lowercase();
            let unknown_command = lower.contains("unknown command")
                || (lower.contains("command") && lower.contains("not found"));
            if unknown_command && !lower.contains("not loaded") && !is_builtin {
                format!(
                    "ERR_PLUGIN_OUTDATED: The installed '{}' plugin is outdated and doesn't support '{}'. Update it in the Marketplace, then restart LibreGet. ({})",
                    plugin_id, command, e
                )
            } else {
                e
            }
        })
}

const REGISTRY_URLS: &[&str] = &[
    "https://raw.githubusercontent.com/OpenSelena/libreget-plugins/main/plugins.json",
    "https://cdn.jsdelivr.net/gh/OpenSelena/libreget-plugins@main/plugins.json",
];

#[derive(Debug, Serialize)]
pub struct MarketplaceEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub repo: String,
    pub homepage: Option<String>,
    pub tags: Vec<String>,
    pub official: bool,
    pub capabilities: Vec<String>,
    pub installed: bool,
    pub installed_version: Option<String>,
}

/// Read-only marketplace listing. Installing from the registry is disabled
/// (see `remote_plugins_rejection`); the browse page renders this list and
/// the install command surfaces the disabled message to the user.
#[tauri::command]
pub async fn fetch_marketplace_registry(
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
) -> Result<Vec<MarketplaceEntry>, String> {
    let client = crate::core::http_client::apply_global_proxy(
        reqwest::Client::builder()
            .user_agent("LibreGet")
            .timeout(std::time::Duration::from_secs(15)),
    )
    .build()
    .map_err(|e| e.to_string())?;

    #[derive(Deserialize)]
    struct RegistryFile {
        plugins: Vec<RegistryEntry>,
    }

    let mut registry: Option<RegistryFile> = None;
    let mut last_err = String::from("Failed to fetch registry");

    for url in REGISTRY_URLS {
        let body = match client.get(*url).send().await {
            Ok(resp) => match resp.error_for_status() {
                Ok(resp) => match resp.text().await {
                    Ok(body) => body,
                    Err(e) => {
                        last_err = format!("Failed to read registry: {}", e);
                        tracing::warn!("registry fetch via {} failed: {}", url, last_err);
                        continue;
                    }
                },
                Err(e) => {
                    last_err = format!("Registry request failed: {}", e);
                    tracing::warn!("registry fetch via {} failed: {}", url, last_err);
                    continue;
                }
            },
            Err(e) => {
                last_err = format!("Failed to fetch registry: {}", e);
                tracing::warn!("registry fetch via {} failed: {}", url, last_err);
                continue;
            }
        };

        match serde_json::from_str::<RegistryFile>(&body) {
            Ok(parsed) => {
                registry = Some(parsed);
                break;
            }
            Err(e) => {
                last_err = format!("Invalid registry: {}", e);
                tracing::warn!("registry fetch via {} failed: {}", url, last_err);
            }
        }
    }

    let registry = registry.ok_or(last_err)?;

    let installed = {
        let manager = state.read().await;
        manager.installed_plugins().to_vec()
    };

    let entries = registry
        .plugins
        .into_iter()
        .map(|entry| {
            let inst = installed.iter().find(|i| i.id == entry.id);
            MarketplaceEntry {
                id: entry.id,
                name: entry.name,
                description: entry.description,
                author: entry.author,
                repo: entry.repo,
                homepage: entry.homepage,
                tags: entry.tags,
                official: entry.official,
                capabilities: entry.capabilities,
                installed: inst.is_some(),
                installed_version: inst.map(|i| i.version.clone()),
            }
        })
        .collect();

    Ok(entries)
}

fn platform_artifact_suffix() -> &'static str {
    if cfg!(target_os = "windows") && cfg!(target_arch = "x86_64") {
        "windows-x86_64"
    } else if cfg!(target_os = "linux") && cfg!(target_arch = "x86_64") {
        "linux-x86_64"
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        "macos-aarch64"
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "x86_64") {
        "macos-x86_64"
    } else {
        "unknown"
    }
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

const MAX_PLUGIN_ZIP_ENTRIES: usize = 256;
const MAX_PLUGIN_FILE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_PLUGIN_TOTAL_BYTES: u64 = 128 * 1024 * 1024;

/// Strict `owner/repo` slug check for every URL built from a repo string.
fn validate_github_repo(repo: &str) -> Result<(), String> {
    let invalid = || format!("Invalid GitHub repository slug: {repo:?} (expected 'owner/repo')");
    let segments: Vec<&str> = repo.split('/').collect();
    if segments.len() != 2 {
        return Err(invalid());
    }
    for segment in segments {
        if segment.is_empty()
            || segment == "."
            || segment.contains("..")
            || !segment
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(invalid());
        }
    }
    Ok(())
}

fn validate_browser_download_url(url: &str, repo: &str) -> Result<(), String> {
    let prefix = format!("https://github.com/{repo}/releases/download/");
    if url.starts_with(&prefix) {
        Ok(())
    } else {
        Err(format!(
            "Refusing plugin asset from unexpected download URL: {url:?}"
        ))
    }
}

fn is_zip_symlink(mode: Option<u32>) -> bool {
    mode.map(|m| m & 0o170000 == 0o120000).unwrap_or(false)
}

fn is_zip_special_entry(mode: Option<u32>) -> bool {
    mode.map(|m| {
        let kind = m & 0o170000;
        kind != 0 && kind != 0o100000 && kind != 0o040000
    })
    .unwrap_or(false)
}

fn extract_plugin_zip<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    plugin_dir: &std::path::Path,
) -> Result<(), String> {
    extract_plugin_zip_with_limits(
        archive,
        plugin_dir,
        MAX_PLUGIN_ZIP_ENTRIES,
        MAX_PLUGIN_FILE_BYTES,
        MAX_PLUGIN_TOTAL_BYTES,
    )
}

fn extract_plugin_zip_with_limits<R: std::io::Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    plugin_dir: &std::path::Path,
    max_entries: usize,
    max_file_bytes: u64,
    max_total_bytes: u64,
) -> Result<(), String> {
    use std::io::Read as _;
    if archive.len() > max_entries {
        return Err(format!(
            "Plugin zip has too many entries ({} > {})",
            archive.len(),
            max_entries
        ));
    }
    std::fs::create_dir_all(plugin_dir).map_err(|e| e.to_string())?;
    let canonical_dir = plugin_dir.canonicalize().map_err(|e| e.to_string())?;
    let mut total_bytes: u64 = 0;

    for i in 0..archive.len() {
        let file = archive.by_index(i).map_err(|e| e.to_string())?;
        let entry_name = file.name().to_string();
        if is_zip_symlink(file.unix_mode()) || is_zip_special_entry(file.unix_mode()) {
            return Err(format!(
                "Plugin zip contains a non-regular entry: {entry_name:?}"
            ));
        }
        let Some(rel) = file.enclosed_name() else {
            return Err(format!(
                "Plugin zip entry escapes the plugin directory: {entry_name:?}"
            ));
        };
        if rel.as_os_str().is_empty() {
            continue;
        }
        let outpath = plugin_dir.join(&rel);
        if !outpath.starts_with(plugin_dir) {
            return Err(format!(
                "Plugin zip entry escapes the plugin directory: {entry_name:?}"
            ));
        }
        if file.is_dir() {
            std::fs::create_dir_all(&outpath).map_err(|e| e.to_string())?;
            let canonical = outpath.canonicalize().map_err(|e| e.to_string())?;
            if !canonical.starts_with(&canonical_dir) {
                return Err(format!(
                    "Plugin zip entry escapes the plugin directory: {entry_name:?}"
                ));
            }
            continue;
        }
        if let Some(parent) = outpath.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            let canonical_parent = parent.canonicalize().map_err(|e| e.to_string())?;
            if !canonical_parent.starts_with(&canonical_dir) {
                return Err(format!(
                    "Plugin zip entry escapes the plugin directory: {entry_name:?}"
                ));
            }
        }
        if file.size() > max_file_bytes {
            return Err(format!(
                "Plugin zip entry {entry_name:?} exceeds the per-file size limit ({max_file_bytes} bytes)"
            ));
        }
        if file.size() > max_total_bytes.saturating_sub(total_bytes) {
            return Err(format!(
                "Plugin zip exceeds the total size limit ({max_total_bytes} bytes)"
            ));
        }
        // Never write through a pre-existing symlink at the destination.
        if let Ok(metadata) = std::fs::symlink_metadata(&outpath) {
            if metadata.file_type().is_symlink() {
                std::fs::remove_file(&outpath).map_err(|e| e.to_string())?;
            }
        }
        let mut outfile = std::fs::File::create(&outpath).map_err(|e| e.to_string())?;
        let limit = max_file_bytes.min(max_total_bytes.saturating_sub(total_bytes));
        let copied = std::io::copy(&mut file.take(limit.saturating_add(1)), &mut outfile)
            .map_err(|e| e.to_string());
        drop(outfile);
        let copied = match copied {
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_file(&outpath);
                return Err(e);
            }
        };
        if copied > limit {
            let _ = std::fs::remove_file(&outpath);
            return Err(format!(
                "Plugin zip entry {entry_name:?} exceeds the size limit ({limit} bytes)"
            ));
        }
        total_bytes += copied;
    }
    Ok(())
}

pub async fn install_plugin_zip_from_repo(
    state: &Arc<tokio::sync::RwLock<PluginManager>>,
    plugin_id: String,
    repo: String,
) -> Result<String, String> {
    // Fail-closed before any network call or disk write while disabled.
    remote_plugins_rejection()?;
    validate_github_repo(&repo)?;
    {
        let manager = state.read().await;
        if let Some(lp) = manager.get(&plugin_id) {
            if manager.is_builtin(&plugin_id) {
                return Ok(lp.manifest.version.clone());
            }
        }
    }
    let suffix = platform_artifact_suffix();
    if suffix == "unknown" {
        return Err("Unsupported platform".to_string());
    }

    let client = crate::core::http_client::apply_global_proxy(
        reqwest::Client::builder()
            .user_agent("LibreGet")
            .timeout(std::time::Duration::from_secs(60))
            .connect_timeout(std::time::Duration::from_secs(15)),
    )
    .build()
    .map_err(|e| e.to_string())?;

    let api_url = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let release: GitHubRelease = client
        .get(&api_url)
        .send()
        .await
        .map_err(|e| format!("NetworkUnreachable|Failed to fetch release: {}", e))?
        .json()
        .await
        .map_err(|e| format!("Invalid release response: {}", e))?;

    let asset = release
        .assets
        .iter()
        .find(|a| a.name.contains(suffix) && a.name.ends_with(".zip"))
        .ok_or_else(|| format!("No artifact found for {}", suffix))?;
    validate_browser_download_url(&asset.browser_download_url, &repo)?;

    let zip_bytes = client
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(|e| format!("NetworkUnreachable|Failed to download: {}", e))?
        .bytes()
        .await
        .map_err(|e| format!("NetworkUnreachable|Failed to read download: {}", e))?;

    let plugin_dir = {
        let manager = state.read().await;
        manager.plugin_dir(&plugin_id).map_err(|e| e.to_string())?
    };
    std::fs::create_dir_all(&plugin_dir).map_err(|e| e.to_string())?;

    let cursor = std::io::Cursor::new(zip_bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| format!("Invalid ZIP: {}", e))?;
    extract_plugin_zip(&mut archive, &plugin_dir)?;

    let version = release.tag_name.trim_start_matches('v').to_string();

    let mut manager = state.write().await;
    manager
        .register_installed(libreget_plugin_sdk::InstalledPlugin {
            id: plugin_id.clone(),
            version: version.clone(),
            installed_at: chrono::Utc::now().to_rfc3339(),
            updated_at: chrono::Utc::now().to_rfc3339(),
            enabled: true,
            repo: Some(repo),
            source_release: Some(release.tag_name),
        })
        .map_err(|e| e.to_string())?;

    Ok(version)
}

#[tauri::command]
pub async fn install_plugin_from_registry(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
    plugin_id: String,
    repo: String,
) -> Result<String, String> {
    remote_plugins_rejection()?;
    let version =
        install_plugin_zip_from_repo(&state.inner().clone(), plugin_id.clone(), repo).await?;
    {
        let mut manager = state.write().await;
        if !manager.is_loaded(&plugin_id) {
            let plugins_dir = manager.plugins_dir().to_path_buf();
            let host = build_plugin_host(&app, plugins_dir);
            let _ = manager.load_one(&plugin_id, host);
        }
    }
    emit_plugins_changed(&app);
    Ok(version)
}

async fn fetch_registry_entries() -> Result<Vec<RegistryEntry>, String> {
    let client = crate::core::http_client::apply_global_proxy(
        reqwest::Client::builder()
            .user_agent("LibreGet")
            .timeout(std::time::Duration::from_secs(15)),
    )
    .build()
    .map_err(|e| e.to_string())?;

    #[derive(Deserialize)]
    struct RegistryFile {
        plugins: Vec<RegistryEntry>,
    }

    let mut last_err = String::from("Failed to fetch registry");
    for url in REGISTRY_URLS {
        match client.get(*url).send().await {
            Ok(resp) => match resp.error_for_status() {
                Ok(resp) => match resp.text().await {
                    Ok(body) => match serde_json::from_str::<RegistryFile>(&body) {
                        Ok(parsed) => return Ok(parsed.plugins),
                        Err(e) => last_err = format!("Invalid registry: {}", e),
                    },
                    Err(e) => last_err = format!("Failed to read registry: {}", e),
                },
                Err(e) => last_err = format!("Registry request failed: {}", e),
            },
            Err(e) => last_err = format!("Failed to fetch registry: {}", e),
        }
    }
    Err(last_err)
}

pub async fn ensure_default_plugins(state: Arc<tokio::sync::RwLock<PluginManager>>) {
    if let Err(e) = remote_plugins_rejection() {
        tracing::info!("ensure_default_plugins: {}", e);
        return;
    }
    let entries = match fetch_registry_entries().await {
        Ok(e) => e,
        Err(e) => {
            tracing::warn!("ensure_default_plugins: registry unavailable: {}", e);
            return;
        }
    };

    for entry in entries {
        let skip = {
            let manager = state.read().await;
            manager.installed_plugins().iter().any(|p| p.id == entry.id)
                || manager.is_user_removed(&entry.id)
        };
        if skip {
            continue;
        }
        tracing::info!(
            "installing default plugin '{}' from {}",
            entry.id,
            entry.repo
        );
        match install_plugin_zip_from_repo(&state, entry.id.clone(), entry.repo.clone()).await {
            Ok(v) => tracing::info!("default plugin '{}' installed ({})", entry.id, v),
            Err(e) => tracing::warn!("failed to install default plugin '{}': {}", entry.id, e),
        }
    }
}

pub async fn auto_update_plugins(state: Arc<tokio::sync::RwLock<PluginManager>>) {
    if let Err(e) = remote_plugins_rejection() {
        tracing::info!("auto_update_plugins: {}", e);
        return;
    }
    let installed = {
        let manager = state.read().await;
        manager.installed_plugins().to_vec()
    };

    let client = match crate::core::http_client::apply_global_proxy(
        reqwest::Client::builder()
            .user_agent("LibreGet")
            .timeout(std::time::Duration::from_secs(15)),
    )
    .build()
    {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("auto_update_plugins: client build failed: {}", e);
            return;
        }
    };

    for plugin in installed {
        let repo = match plugin.repo {
            Some(r) => r,
            None => continue,
        };
        let api_url = format!("https://api.github.com/repos/{}/releases/latest", repo);
        let latest = match client.get(&api_url).send().await {
            Ok(resp) => match resp.json::<GitHubRelease>().await {
                Ok(r) => r.tag_name.trim_start_matches('v').to_string(),
                Err(_) => continue,
            },
            Err(_) => continue,
        };
        if latest.is_empty() || latest == plugin.version {
            continue;
        }
        tracing::info!(
            "plugin update available for '{}': {} -> {} (silent auto-execution disabled for security)",
            plugin.id,
            plugin.version,
            latest
        );
    }
}

#[derive(Debug, Serialize)]
pub struct PluginUpdateInfo {
    pub id: String,
    pub installed_version: String,
    pub latest_version: String,
    pub repo: String,
    pub has_update: bool,
}

#[tauri::command]
pub async fn check_plugin_updates(
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
) -> Result<Vec<PluginUpdateInfo>, String> {
    let installed = {
        let manager = state.read().await;
        manager.installed_plugins().to_vec()
    };

    let client = crate::core::http_client::apply_global_proxy(
        reqwest::Client::builder()
            .user_agent("LibreGet")
            .timeout(std::time::Duration::from_secs(15)),
    )
    .build()
    .map_err(|e| e.to_string())?;

    let mut updates = Vec::new();

    for plugin in &installed {
        let repo = match &plugin.repo {
            Some(r) => r.clone(),
            None => continue,
        };
        if validate_github_repo(&repo).is_err() {
            continue;
        }

        let api_url = format!("https://api.github.com/repos/{}/releases/latest", repo);
        let release: GitHubRelease = match client.get(&api_url).send().await {
            Ok(resp) => match resp.json().await {
                Ok(r) => r,
                Err(_) => continue,
            },
            Err(_) => continue,
        };

        let latest = release.tag_name.trim_start_matches('v').to_string();
        let has_update = latest != plugin.version;

        updates.push(PluginUpdateInfo {
            id: plugin.id.clone(),
            installed_version: plugin.version.clone(),
            latest_version: latest,
            repo,
            has_update,
        });
    }

    Ok(updates)
}

#[tauri::command]
pub async fn update_plugin(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<tokio::sync::RwLock<PluginManager>>>,
    plugin_id: String,
    repo: String,
) -> Result<String, String> {
    remote_plugins_rejection()?;
    install_plugin_from_registry(app, state, plugin_id, repo).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "libreget-plugins-cmd-test-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            let options = zip::write::SimpleFileOptions::default();
            for (name, data) in entries {
                writer.start_file(*name, options).unwrap();
                writer.write_all(data).unwrap();
            }
            writer.finish().unwrap();
        }
        cursor.into_inner()
    }

    fn archive(bytes: Vec<u8>) -> zip::ZipArchive<std::io::Cursor<Vec<u8>>> {
        zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap()
    }

    #[test]
    fn validate_github_repo_accepts_owner_slash_repo() {
        for repo in [
            "OpenSelena/libreget-plugins",
            "owner/my-plugin_2",
            "a.b-c_d/repo.js",
            "123/456",
        ] {
            assert!(
                validate_github_repo(repo).is_ok(),
                "rejected valid repo {repo:?}"
            );
        }
    }

    #[test]
    fn validate_github_repo_rejects_bad_slugs() {
        for repo in [
            "",
            "owner",
            "owner/repo/extra",
            "/repo",
            "owner/",
            "owner//repo",
            "..",
            "../repo",
            "owner/..",
            "owner/re..po",
            "./repo",
            "owner/repo?query",
            "owner/repo#fragment",
            "owner /repo",
            "owner/repo name",
            "ow ner/repo",
            "owner\\repo",
            "owner/repo\\name",
            "owner/repo\n",
        ] {
            assert!(
                validate_github_repo(repo).is_err(),
                "accepted bad repo {repo:?}"
            );
        }
    }

    #[test]
    fn browser_download_url_must_be_github_release_for_repo() {
        assert!(validate_browser_download_url(
            "https://github.com/owner/repo/releases/download/v1/x.zip",
            "owner/repo"
        )
        .is_ok());
        for url in [
            "https://evil.example/owner/repo/releases/download/v1/x.zip",
            "http://github.com/owner/repo/releases/download/v1/x.zip",
            "https://github.com/other/repo/releases/download/v1/x.zip",
            "https://github.com/owner/repo/releases/latest",
        ] {
            assert!(
                validate_browser_download_url(url, "owner/repo").is_err(),
                "accepted bad url {url:?}"
            );
        }
    }

    #[test]
    fn remote_plugins_are_disabled_by_default() {
        const {
            assert!(!REMOTE_PLUGINS_ENABLED);
        }
        assert_eq!(
            remote_plugins_rejection().unwrap_err(),
            REMOTE_PLUGINS_DISABLED_MSG
        );
    }

    #[tokio::test]
    async fn remote_install_is_rejected_without_disk_write() {
        let dir = temp_dir("remote-install");
        let state = Arc::new(tokio::sync::RwLock::new(PluginManager::new(dir.clone())));
        let result =
            install_plugin_zip_from_repo(&state, "evil-plugin".into(), "owner/repo".into()).await;
        assert_eq!(result.unwrap_err(), REMOTE_PLUGINS_DISABLED_MSG);
        assert!(
            !dir.exists(),
            "disabled install must not create the plugin dir"
        );
    }

    #[tokio::test]
    async fn ensure_default_plugins_is_noop_when_disabled() {
        let dir = temp_dir("ensure-default");
        let state = Arc::new(tokio::sync::RwLock::new(PluginManager::new(dir.clone())));
        ensure_default_plugins(state).await;
        assert!(
            !dir.exists(),
            "disabled ensure_default_plugins must not fetch or write"
        );
    }

    #[test]
    fn zip_valid_file_extracts() {
        let root = temp_dir("zip-valid");
        let out = root.join("plugin");
        let mut archive = archive(make_zip(&[
            ("plugin.json", br#"{"id":"x"}"#),
            ("frontend/index.html", b"<p>hi</p>"),
        ]));
        extract_plugin_zip(&mut archive, &out).unwrap();
        assert_eq!(
            std::fs::read(out.join("plugin.json")).unwrap(),
            br#"{"id":"x"}"#
        );
        assert_eq!(
            std::fs::read(out.join("frontend/index.html")).unwrap(),
            b"<p>hi</p>"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn zip_traversal_is_rejected() {
        let root = temp_dir("zip-traversal");
        let out = root.join("plugin");
        let mut archive = archive(make_zip(&[("../evil.txt", b"x")]));
        let result = extract_plugin_zip(&mut archive, &out);
        assert!(
            result.is_err(),
            "expected traversal rejection, got {result:?}"
        );
        assert!(!root.join("evil.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn zip_symlink_entry_is_rejected() {
        let root = temp_dir("zip-symlink");
        let out = root.join("plugin");
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut writer = zip::ZipWriter::new(&mut cursor);
            writer
                .add_symlink(
                    "link",
                    "../../etc/passwd",
                    zip::write::SimpleFileOptions::default(),
                )
                .unwrap();
            writer.finish().unwrap();
        }
        let mut archive = archive(cursor.into_inner());
        let result = extract_plugin_zip(&mut archive, &out);
        assert!(
            result.is_err(),
            "expected symlink rejection, got {result:?}"
        );
        assert!(!out.join("link").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn zip_entry_count_cap_is_enforced() {
        let root = temp_dir("zip-count");
        let out = root.join("plugin");
        let mut archive = archive(make_zip(&[
            ("a.txt", b"a"),
            ("b.txt", b"b"),
            ("c.txt", b"c"),
        ]));
        let result = extract_plugin_zip_with_limits(&mut archive, &out, 2, 1024, 1024);
        assert!(
            result.is_err(),
            "expected entry-count rejection, got {result:?}"
        );
        assert!(!out.join("a.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn zip_size_caps_are_enforced() {
        let root = temp_dir("zip-size");
        let out = root.join("plugin");
        let big = vec![b'x'; 64];

        let mut first = archive(make_zip(&[("big.bin", &big)]));
        let result = extract_plugin_zip_with_limits(&mut first, &out, 256, 8, 1024);
        assert!(
            result.is_err(),
            "expected per-file rejection, got {result:?}"
        );
        assert!(!out.join("big.bin").exists());

        let mut second = archive(make_zip(&[("a.bin", &big[..8]), ("b.bin", &big[..8])]));
        let result = extract_plugin_zip_with_limits(&mut second, &out, 256, 16, 10);
        assert!(result.is_err(), "expected total rejection, got {result:?}");
        assert!(!out.join("b.bin").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
