use crate::checkpoint::{save_checkpoint, ExtractorCheckpoint};
use crate::filters::format_iso_utc;
use crate::http::NamiHttpClient;
use crate::{MediaItem, ParsedProfile, ProgressEvent, SubDir};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};
use tokio_util::sync::CancellationToken;

pub mod facebook;
pub mod instagram;
pub mod tiktok;
pub mod x;

#[derive(Debug, Clone, Default)]
pub struct ExtractReport {
    pub items_emitted: u32,
    pub completed_cleanly: bool,
    pub auth_error: Option<String>,
}

pub struct ExtractContext<'a> {
    pub profile: &'a ParsedProfile,
    pub sub_dir: SubDir,
    pub cookie_path: Option<&'a Path>,
    pub since: Option<i64>,
    pub until: Option<i64>,
    pub limit: Option<u32>,
    pub initial_cursors: BTreeMap<String, String>,
    pub checkpoint_dir: PathBuf,
    pub resume: bool,
    pub skip_replies: bool,
    pub skip_sleep: bool,
    pub user_agent: Option<&'a str>,
    pub cancel: &'a CancellationToken,
    pub tx: mpsc::Sender<MediaItem>,
    pub on_progress: Arc<dyn Fn(ProgressEvent) + Send + Sync>,
    cursors_state: Arc<Mutex<BTreeMap<String, String>>>,
}

impl<'a> ExtractContext<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        profile: &'a ParsedProfile,
        sub_dir: SubDir,
        cookie_path: Option<&'a Path>,
        since: Option<i64>,
        until: Option<i64>,
        limit: Option<u32>,
        initial_cursors: BTreeMap<String, String>,
        checkpoint_dir: PathBuf,
        resume: bool,
        skip_replies: bool,
        skip_sleep: bool,
        user_agent: Option<&'a str>,
        cancel: &'a CancellationToken,
        tx: mpsc::Sender<MediaItem>,
        on_progress: Arc<dyn Fn(ProgressEvent) + Send + Sync>,
    ) -> Self {
        let state = Arc::new(Mutex::new(initial_cursors.clone()));
        Self {
            profile,
            sub_dir,
            cookie_path,
            since,
            until,
            limit,
            initial_cursors,
            checkpoint_dir,
            resume,
            skip_replies,
            skip_sleep,
            user_agent,
            cancel,
            tx,
            on_progress,
            cursors_state: state,
        }
    }

    pub fn progress(&self, stage: &str, found: u32, message: impl Into<String>) {
        (self.on_progress)(ProgressEvent {
            stage: stage.to_string(),
            found,
            downloaded: 0,
            skipped: 0,
            message: message.into(),
            current_file: None,
            file_path: None,
        });
    }

    /// Sends one extracted item; returns `false` when the consumer stopped early (limit/cancel/early-exit).
    pub async fn emit(&self, item: MediaItem) -> bool {
        if self.cancel.is_cancelled() {
            return false;
        }
        tokio::select! {
            biased;
            _ = self.cancel.cancelled() => false,
            res = self.tx.send(item) => res.is_ok(),
        }
    }

    pub async fn set_checkpoint(&self, key: &str, cursor: Option<&str>) {
        let mut guard = self.cursors_state.lock().await;
        match cursor.map(str::trim).filter(|c| !c.is_empty()) {
            Some(c) => {
                guard.insert(key.to_string(), c.to_string());
            }
            None => {
                guard.remove(key);
            }
        }
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let cp = ExtractorCheckpoint {
            version: 1,
            platform: self.profile.platform.as_str().to_string(),
            username: self.profile.username.clone(),
            updated_at: format_iso_utc(now_secs),
            cursors: guard.clone(),
            completed: guard.is_empty(),
        };
        drop(guard);
        save_checkpoint(&self.checkpoint_dir, &cp).await;
    }

    pub fn initial_cursor(&self, key: &str) -> Option<&str> {
        self.initial_cursors.get(key).map(String::as_str)
    }
}

pub async fn run_extractor(
    client: reqwest::Client,
    ctx: &ExtractContext<'_>,
) -> Result<ExtractReport> {
    match ctx.profile.platform {
        crate::Platform::Tiktok => tiktok::extract(client, ctx).await,
        crate::Platform::Instagram => instagram::extract(client, ctx).await,
        crate::Platform::Facebook => facebook::extract(client, ctx).await,
        crate::Platform::X => x::extract(client, ctx).await,
    }
}

pub fn make_http_client(client: reqwest::Client, platform: crate::Platform) -> NamiHttpClient {
    NamiHttpClient::new(client, vec![("Referer", platform.referer())])
}
