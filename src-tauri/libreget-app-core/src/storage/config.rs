use std::sync::Mutex;

#[cfg(feature = "tauri-runtime")]
use tauri::AppHandle;
#[cfg(feature = "tauri-runtime")]
use tauri_plugin_store::StoreExt;

use libreget_core::models::settings::AppSettings;

const STORE_PATH: &str = "settings.json";
const STORE_KEY: &str = "app_settings";

static STANDALONE_SETTINGS_LOCK: Mutex<()> = Mutex::new(());

/// Absolute path of the settings store, anchored to the app data dir that
/// honors LIBREGET_DATA_DIR. A relative store path resolves against Tauri's
/// own AppData dir, which ignores the portable-mode override — the store
/// writers and the standalone readers below would then use different files.
fn store_path() -> std::path::PathBuf {
    match libreget_core::core::paths::app_data_dir() {
        Some(dir) => dir.join(STORE_PATH),
        None => std::path::PathBuf::from(STORE_PATH),
    }
}

#[cfg(feature = "tauri-runtime")]
pub fn load_settings(app: &AppHandle) -> AppSettings {
    let store = match app.store(store_path()) {
        Ok(s) => s,
        Err(_) => return AppSettings::default(),
    };

    match store.get(STORE_KEY) {
        Some(val) => serde_json::from_value::<AppSettings>(val.clone()).unwrap_or_default(),
        None => AppSettings::default(),
    }
}

pub fn load_settings_standalone() -> AppSettings {
    let store_path = store_path();
    let content = match std::fs::read_to_string(&store_path) {
        Ok(c) => c,
        Err(_) => return AppSettings::default(),
    };

    let json: serde_json::Value = match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(_) => return AppSettings::default(),
    };

    match json.get(STORE_KEY) {
        Some(val) => serde_json::from_value::<AppSettings>(val.clone()).unwrap_or_default(),
        None => AppSettings::default(),
    }
}

pub fn save_settings_standalone(settings: &AppSettings) -> anyhow::Result<()> {
    let _guard = STANDALONE_SETTINGS_LOCK
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let path = store_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let mut root = match std::fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str::<serde_json::Value>(&content)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default(),
        Err(_) => serde_json::Map::new(),
    };
    root.insert(STORE_KEY.to_string(), serde_json::to_value(settings)?);

    let json_bytes = serde_json::to_vec_pretty(&serde_json::Value::Object(root))?;
    let tmp_path = path.with_extension("json.tmp");
    std::fs::write(&tmp_path, json_bytes)?;
    if let Err(err) = std::fs::rename(&tmp_path, &path) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err.into());
    }
    Ok(())
}

#[cfg(feature = "tauri-runtime")]
pub fn save_settings(app: &AppHandle, settings: &AppSettings) -> anyhow::Result<()> {
    let store = app.store(store_path())?;
    let val = serde_json::to_value(settings)?;
    store.set(STORE_KEY, val);
    store.save()?;
    Ok(())
}
