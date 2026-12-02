use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use libreget_core::models::settings::AppSettings;
use serde::Serialize;

pub trait EventSink: Send + Sync {
    fn emit_value(&self, event: &str, payload: serde_json::Value);
}

pub trait TaskSpawner: Send + Sync {
    fn spawn_boxed(&self, fut: Pin<Box<dyn Future<Output = ()> + Send>>);
}

pub trait SettingsStore: Send + Sync {
    fn load(&self) -> AppSettings;
    fn save(&self, settings: &AppSettings) -> anyhow::Result<()>;
}

struct TokioTaskSpawner {
    handle: tokio::runtime::Handle,
}

impl TaskSpawner for TokioTaskSpawner {
    fn spawn_boxed(&self, fut: Pin<Box<dyn Future<Output = ()> + Send>>) {
        let _ = self.handle.spawn(fut);
    }
}

struct StandaloneSettingsStore;

impl SettingsStore for StandaloneSettingsStore {
    fn load(&self) -> AppSettings {
        crate::storage::config::load_settings_standalone()
    }

    fn save(&self, settings: &AppSettings) -> anyhow::Result<()> {
        crate::storage::config::save_settings_standalone(settings)
    }
}

#[cfg(feature = "tauri-runtime")]
struct TauriEventSink {
    app: tauri::AppHandle,
}

#[cfg(feature = "tauri-runtime")]
impl EventSink for TauriEventSink {
    fn emit_value(&self, event: &str, payload: serde_json::Value) {
        use tauri::Emitter;
        let _ = self.app.emit(event, payload);
    }
}

#[cfg(feature = "tauri-runtime")]
struct TauriTaskSpawner;

#[cfg(feature = "tauri-runtime")]
impl TaskSpawner for TauriTaskSpawner {
    fn spawn_boxed(&self, fut: Pin<Box<dyn Future<Output = ()> + Send>>) {
        tauri::async_runtime::spawn(fut);
    }
}

#[cfg(feature = "tauri-runtime")]
struct TauriSettingsStore {
    app: tauri::AppHandle,
}

#[cfg(feature = "tauri-runtime")]
impl SettingsStore for TauriSettingsStore {
    fn load(&self) -> AppSettings {
        crate::storage::config::load_settings(&self.app)
    }

    fn save(&self, settings: &AppSettings) -> anyhow::Result<()> {
        crate::storage::config::save_settings(&self.app, settings)
    }
}

#[derive(Clone)]
pub struct CoreRuntime {
    events: Arc<dyn EventSink>,
    spawner: Arc<dyn TaskSpawner>,
    settings: Arc<dyn SettingsStore>,
}

impl CoreRuntime {
    pub fn new(
        events: Arc<dyn EventSink>,
        spawner: Arc<dyn TaskSpawner>,
        settings: Arc<dyn SettingsStore>,
    ) -> Self {
        Self {
            events,
            spawner,
            settings,
        }
    }

    pub fn standalone(events: Arc<dyn EventSink>, handle: tokio::runtime::Handle) -> Self {
        Self {
            events,
            spawner: Arc::new(TokioTaskSpawner { handle }),
            settings: Arc::new(StandaloneSettingsStore),
        }
    }

    #[cfg(feature = "tauri-runtime")]
    pub fn from_tauri(app: &tauri::AppHandle) -> Self {
        Self {
            events: Arc::new(TauriEventSink { app: app.clone() }),
            spawner: Arc::new(TauriTaskSpawner),
            settings: Arc::new(TauriSettingsStore { app: app.clone() }),
        }
    }

    pub fn emit<T: Serialize + ?Sized>(&self, event: &str, payload: &T) {
        if let Ok(value) = serde_json::to_value(payload) {
            self.events.emit_value(event, value);
        }
    }

    pub fn emit_value(&self, event: &str, payload: serde_json::Value) {
        self.events.emit_value(event, payload);
    }

    pub fn spawn<F>(&self, fut: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        self.spawner.spawn_boxed(Box::pin(fut));
    }

    pub fn load_settings(&self) -> AppSettings {
        self.settings.load()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> anyhow::Result<()> {
        self.settings.save(settings)
    }
}
