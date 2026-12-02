use libreget_core::models::settings::AppSettings;

use crate::runtime::CoreRuntime;
#[cfg(feature = "tauri-runtime")]
use crate::storage::config;

pub fn core_get_settings(rt: &CoreRuntime) -> AppSettings {
    rt.load_settings()
}

pub fn core_update_settings(rt: &CoreRuntime, partial: &str) -> Result<AppSettings, String> {
    let mut current = rt.load_settings();
    let previous = current.clone();

    let patch: serde_json::Value =
        serde_json::from_str(partial).map_err(|e| format!("Invalid JSON: {}", e))?;
    let mut current_val =
        serde_json::to_value(&current).map_err(|e| format!("Serialize: {}", e))?;
    merge_json(&mut current_val, &patch);
    current = serde_json::from_value(current_val).map_err(|e| format!("Deserialize: {}", e))?;
    rt.save_settings(&current)
        .map_err(|e| format!("Save: {}", e))?;

    libreget_core::core::http_client::init_proxy(current.proxy.clone());
    libreget_core::core::http_fetcher::set_global_max_concurrent_segments(
        current.advanced.max_concurrent_segments as usize,
    );

    crate::providers::app_hooks().on_settings_updated(&previous, &current)?;

    Ok(current)
}

pub fn core_reset_settings(rt: &CoreRuntime) -> Result<AppSettings, String> {
    let defaults = AppSettings::default();
    rt.save_settings(&defaults)
        .map_err(|e| format!("Save: {}", e))?;
    libreget_core::core::http_client::init_proxy(defaults.proxy.clone());
    libreget_core::core::http_fetcher::set_global_max_concurrent_segments(
        defaults.advanced.max_concurrent_segments as usize,
    );
    crate::providers::app_hooks().on_settings_reset(&defaults);
    Ok(defaults)
}

pub fn core_mark_onboarding_complete(rt: &CoreRuntime) -> Result<(), String> {
    let mut current = rt.load_settings();
    current.onboarding_completed = true;
    rt.save_settings(&current)
        .map_err(|e| format!("Save: {}", e))?;
    Ok(())
}

pub fn core_mark_legal_acknowledged(rt: &CoreRuntime) -> Result<(), String> {
    let mut current = rt.load_settings();
    current.legal_acknowledged = true;
    rt.save_settings(&current)
        .map_err(|e| format!("Save: {}", e))?;
    Ok(())
}

#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> Result<AppSettings, String> {
    Ok(core_get_settings(&CoreRuntime::from_tauri(&app)))
}

#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn update_settings(app: tauri::AppHandle, partial: String) -> Result<AppSettings, String> {
    core_update_settings(&CoreRuntime::from_tauri(&app), &partial)
}

#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn reset_settings(app: tauri::AppHandle) -> Result<AppSettings, String> {
    core_reset_settings(&CoreRuntime::from_tauri(&app))
}

#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn mark_onboarding_complete(app: tauri::AppHandle) -> Result<(), String> {
    core_mark_onboarding_complete(&CoreRuntime::from_tauri(&app))
}

#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn mark_legal_acknowledged(app: tauri::AppHandle) -> Result<(), String> {
    core_mark_legal_acknowledged(&CoreRuntime::from_tauri(&app))
}

#[cfg(feature = "tauri-runtime")]
#[derive(serde::Serialize)]
pub struct BridgeInfo {
    pub enabled: bool,
    pub port: u16,
    pub token: String,
    pub url: String,
}

/// Returns the localhost bridge connection info for the Settings UI.
///
/// `port == 0` means the bridge has not finished binding yet (the user can
/// retry shortly). `token` may be empty until the first run completes.
#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn get_bridge_info(app: tauri::AppHandle) -> Result<BridgeInfo, String> {
    let settings = config::load_settings(&app);
    let url = if settings.bridge.port == 0 {
        String::new()
    } else {
        crate::local_bridge::build_pairing_url(settings.bridge.port)
    };
    Ok(BridgeInfo {
        enabled: settings.bridge.enabled,
        port: settings.bridge.port,
        token: settings.bridge.token,
        url,
    })
}

/// Forces a fresh token to be generated. Used by the Settings UI when the
/// user wants to revoke a previously-paired browser.
#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn rotate_bridge_token(app: tauri::AppHandle) -> Result<BridgeInfo, String> {
    let mut current = config::load_settings(&app);
    let new_token = crate::local_bridge::generate_token();
    current.bridge.token = new_token.clone();
    config::save_settings(&app, &current).map_err(|e| format!("Save: {}", e))?;
    crate::local_bridge::update_token(&new_token);
    get_bridge_info(app)
}

#[cfg(feature = "tauri-runtime")]
#[derive(serde::Serialize)]
pub struct BridgePairStatus {
    pub ok: bool,
    pub window_secs: i64,
    pub port: u16,
    pub enabled: bool,
}

/// Opens a short, single-use, user-consented pairing window so an installed
/// browser extension can fetch the bearer token from `GET /v1/pair` without
/// the user copy-pasting it.
#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn bridge_open_pairing(app: tauri::AppHandle) -> Result<BridgePairStatus, String> {
    let settings = config::load_settings(&app);
    if !settings.bridge.enabled {
        return Ok(BridgePairStatus {
            ok: false,
            window_secs: 0,
            port: settings.bridge.port,
            enabled: false,
        });
    }
    let window_secs = crate::local_bridge::open_pairing_window();
    Ok(BridgePairStatus {
        ok: true,
        window_secs,
        port: settings.bridge.port,
        enabled: true,
    })
}

fn merge_json(base: &mut serde_json::Value, patch: &serde_json::Value) {
    if let (Some(base_obj), Some(patch_obj)) = (base.as_object_mut(), patch.as_object()) {
        for (key, value) in patch_obj {
            if value.is_object() && base_obj.get(key).is_some_and(|v| v.is_object()) {
                merge_json(base_obj.get_mut(key).unwrap(), value);
            } else {
                base_obj.insert(key.clone(), value.clone());
            }
        }
    }
}
