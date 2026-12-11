use crate::{
    CancelToken, MobileCore, MobileError, NamiCreatorProbe, NamiDownloadResult, NamiFilterOptions,
    NamiProfile, NamiProgress, NamiPullAllSummary,
};
use libreget_mobile_core::nami;
use std::sync::Arc;

#[uniffi::export(with_foreign)]
pub trait NamiListener: Send + Sync {
    fn on_progress(&self, progress: NamiProgress);
    fn on_file_imported(&self, asset_id: i64, thumb: Option<String>);
}

#[uniffi::export]
impl MobileCore {
    pub fn nami_set_listener(&self, listener: Option<Arc<dyn NamiListener>>) {
        *self.nami_listener.lock().unwrap_or_else(|p| p.into_inner()) = listener;
    }

    pub fn nami_profiles(&self, platform: Option<String>) -> Result<Vec<NamiProfile>, MobileError> {
        let profiles = nami::load_profiles(&self.core.paths.data, platform.as_deref())
            .map_err(|e| MobileError::from(e))?;
        Ok(profiles.into_iter().map(Into::into).collect())
    }

    pub fn nami_save_profile(
        &self,
        platform: Option<String>,
        url_or_handle: String,
    ) -> Result<NamiProfile, MobileError> {
        let p = nami::save_profile(&self.core.paths.data, platform.as_deref(), &url_or_handle)?;
        Ok(p.into())
    }

    pub fn nami_delete_profile(&self, platform: String, url: String) -> Result<bool, MobileError> {
        Ok(nami::delete_profile_and_cleanup(
            &self.core.paths,
            &platform,
            &url,
        )?)
    }

    pub async fn nami_probe_creator(
        &self,
        platform: Option<String>,
        url_or_handle: String,
    ) -> Result<NamiCreatorProbe, MobileError> {
        let http = self.core.http();
        let store = self.login_store.clone();
        let task = self.rt.spawn(async move {
            nami::probe_creator(
                &http,
                Some(store.as_ref()),
                platform.as_deref(),
                &url_or_handle,
            )
            .await
        });
        let probe = task
            .await
            .map_err(|e| MobileError::from(anyhow::anyhow!("nami probe task: {e}")))??;
        Ok(probe.into())
    }

    pub async fn nami_run(
        &self,
        download_id: String,
        url: String,
        platform: Option<String>,
        content_type: String,
        skip_replies: bool,
        early_exit_threshold: Option<u32>,
        cancel: Arc<CancelToken>,
    ) -> Result<NamiDownloadResult, MobileError> {
        self.nami_run_with_options(
            download_id,
            url,
            platform,
            content_type,
            skip_replies,
            early_exit_threshold,
            NamiFilterOptions {
                since: None,
                until: None,
                limit: None,
                resume: true,
                write_metadata: false,
            },
            cancel,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn nami_run_with_options(
        &self,
        download_id: String,
        url: String,
        platform: Option<String>,
        content_type: String,
        skip_replies: bool,
        early_exit_threshold: Option<u32>,
        options: NamiFilterOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<NamiDownloadResult, MobileError> {
        let core = self.core.clone();
        let store = self.login_store.clone();
        let listener = self
            .nami_listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let on_progress: Arc<dyn Fn(nami::DownloadProgress) + Send + Sync> = {
            let listener = listener.clone();
            Arc::new(move |p| {
                if let Some(l) = &listener {
                    l.on_progress(p.into());
                }
            })
        };
        let on_file: Arc<dyn Fn(i64, Option<String>) + Send + Sync> = {
            let listener = listener;
            Arc::new(move |id, thumb| {
                if let Some(l) = &listener {
                    l.on_file_imported(id, thumb);
                }
            })
        };
        let run_opts: nami::NamiRunOptions = options.into();
        let token = cancel.token.clone();
        let mut task = crate::AbortOnDrop(self.rt.spawn(async move {
            nami::run_download_with_options(
                &core,
                Some(store.as_ref()),
                &download_id,
                &url,
                platform.as_deref(),
                &content_type,
                skip_replies,
                early_exit_threshold,
                &run_opts,
                token,
                on_progress,
                on_file,
            )
            .await
        }));
        let res = (&mut task.0)
            .await
            .map_err(|e| MobileError::from(anyhow::anyhow!("nami download task: {e}")))??;
        Ok(res.into())
    }

    pub async fn nami_pull_all(
        &self,
        platform: Option<String>,
        early_exit_threshold: u32,
        cancel: Arc<CancelToken>,
    ) -> Result<NamiPullAllSummary, MobileError> {
        self.nami_pull_all_with_options(
            platform,
            early_exit_threshold,
            NamiFilterOptions {
                since: None,
                until: None,
                limit: None,
                resume: true,
                write_metadata: false,
            },
            cancel,
        )
        .await
    }

    pub async fn nami_pull_all_with_options(
        &self,
        platform: Option<String>,
        early_exit_threshold: u32,
        options: NamiFilterOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<NamiPullAllSummary, MobileError> {
        let core = self.core.clone();
        let store = self.login_store.clone();
        let listener = self
            .nami_listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let on_progress: Arc<dyn Fn(nami::DownloadProgress) + Send + Sync> = {
            let listener = listener.clone();
            Arc::new(move |p| {
                if let Some(l) = &listener {
                    l.on_progress(p.into());
                }
            })
        };
        let on_file: Arc<dyn Fn(i64, Option<String>) + Send + Sync> = {
            let listener = listener;
            Arc::new(move |id, thumb| {
                if let Some(l) = &listener {
                    l.on_file_imported(id, thumb);
                }
            })
        };
        let run_opts: nami::NamiRunOptions = options.into();
        let token = cancel.token.clone();
        let mut task = crate::AbortOnDrop(self.rt.spawn(async move {
            nami::pull_all_with_options(
                &core,
                Some(store.as_ref()),
                platform.as_deref(),
                early_exit_threshold,
                &run_opts,
                token,
                on_progress,
                on_file,
            )
            .await
        }));
        let summary = (&mut task.0)
            .await
            .map_err(|e| MobileError::from(anyhow::anyhow!("nami pull task: {e}")))??;
        Ok(summary.into())
    }
}
