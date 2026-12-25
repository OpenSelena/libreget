//! LibreGet 手机端的 Rust 层：用 UniFFI 把 libreget-mobile-core 交给 Swift（iOS）和 Kotlin（Android）。
//!
//! 一个 `MobileCore` 对象管一个数据目录，App 启动时建一个、一直用着：
//! - 初始化：`MobileCore::new(InitOptions)`：数据目录、下载目录、平台（iOS 上架版 / iOS 完整版 / Android）、语言、Android 的原生库目录
//! - 任务：`add`、`jobs`、`job`、`job_log`、`action`（`JobAction` 全部动作）、`set_variant`（M3U8 选清晰度）、`choose_entries`（播放列表选条目）、
//!   `pause_all`、`resume_all`
//! - 读取信息：`probe(链接, CancelToken)`（async；UniFFI 的 async 不能从 Swift / Kotlin 那边取消，所以另给一个 `CancelToken`，取消时调它的 `cancel()`）
//! - 事件：`set_listener(CoreListener)`：任务变化、移除、完成、素材库变化、只提示一次的事
//! - 素材库：`library`（类型、搜索、分页）、`asset`、`delete_asset`、`thumbnail_path`
//! - 设置：`settings`、`set_settings`、`set_language`；`info`（版本、语言、证书校验、外部程序）
//! - 失败：`MobileError.Failed(detail)`，`detail` 是和桌面端同一套的错误码、说法、按钮、网站名
//!
//! 外部程序（yt-dlp、ffmpeg……）按平台找：Android 在原生库目录里找 `lib*.so`，iOS 一个都没有（`tools::Runner`）。
//! 没有 aria2c 时直链用 Rust 自己下（engine/direct.rs），没有 ffmpeg 时 M3U8 用 Rust 封装成 MP4（engine/remux.rs）。
//! tokio 的 Runtime 由这里持有。回调在 Rust 的后台线程上调，界面那边自己切回主线程。

uniffi::setup_scaffolding!();

#[cfg(target_os = "android")]
mod android;
mod engine;
mod import;
mod nami;
mod page;
mod remote;
mod telegram;
mod types;

pub use engine::*;
pub use import::*;
pub use nami::*;
pub use remote::*;
pub use telegram::*;
pub use types::*;

use libreget_mobile_core::detect::{self, Kind};
use libreget_mobile_core::errors;
use libreget_mobile_core::tools::{AndroidRunner, InProcessRunner, Runner};
use libreget_mobile_core::{i18n, tr, AddRequest, Core, Event, Options, Paths, Settings};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio_util::sync::CancellationToken;

/// 设置里只有手机端用的几项（核心库的 settings.json 没有这些），存在数据目录的 mobile.json
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Prefs {
    default_quality: String,
    default_format: String,
}

impl Default for Prefs {
    fn default() -> Self {
        // 协议值，不翻译（docs/I18N.md 2.4）
        Prefs {
            default_quality: "最高可用".into(),
            default_format: "MP4".into(),
        }
    }
}

/// 读取信息这类长调用的取消开关：Swift / Kotlin 建一个传进去，要取消时调 `cancel()`
#[derive(Debug, Default, uniffi::Object)]
pub struct CancelToken {
    token: CancellationToken,
}

#[uniffi::export]
impl CancelToken {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(CancelToken::default())
    }
    pub fn cancel(&self) {
        self.token.cancel();
    }
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }
}

/// 事件回调，Swift / Kotlin 实现它。在 Rust 的后台线程上调，不要在里面做耗时的事
#[uniffi::export(with_foreign)]
pub trait CoreListener: Send + Sync {
    /// 某个任务变了（进度、状态）。进度最多每 250 毫秒一次
    fn on_job(&self, job: MobileJob);
    /// 任务被取消 / 移除了
    fn on_removed(&self, id: u64);
    /// 下完、进了素材库
    fn on_finished(&self, id: u64, title: String, path: String, asset_id: Option<i64>);
    /// 素材库变了（新素材、删了素材），重新查一次
    fn on_library(&self);
    /// 只提示一次的事（比如上次退出时还在录的直播已经保存好了）
    fn on_notice(&self, key: String, title: String, text: String);
    /// 回调太慢、中间的事件被挤掉了：重新调 `jobs()` 对齐
    fn on_resync(&self);
}

#[derive(uniffi::Object)]
pub struct MobileCore {
    // 先丢 core 再丢 rt（字段按声明顺序丢）
    core: Core,
    login_store: Arc<libreget_mobile_core::login::FileStore>,
    platform: Platform,
    listener: Mutex<Option<tokio::task::JoinHandle<()>>>,
    nami_listener: Mutex<Option<Arc<dyn NamiListener>>>,
    telegram: Arc<libreget_mobile_telegram::TelegramPlugin>,
    telegram_host: Arc<telegram::MobilePluginHost>,
    rt: Rt,
}

/// 持有 tokio 的 Runtime。遥控电脑的后台任务（remote/）也拿着 `MobileCore`，最后一个引用可能在 Runtime 自己的线程上放掉：
/// 那时不能照常丢 Runtime（tokio 会 panic），改成 `shutdown_background`
struct Rt(Option<tokio::runtime::Runtime>);

impl std::ops::Deref for Rt {
    type Target = tokio::runtime::Runtime;
    fn deref(&self) -> &tokio::runtime::Runtime {
        self.0.as_ref().expect("Runtime 只在丢掉时取走")
    }
}

impl Drop for Rt {
    fn drop(&mut self) {
        if let Some(rt) = self.0.take() {
            if tokio::runtime::Handle::try_current().is_ok() {
                rt.shutdown_background();
            } else {
                drop(rt);
            }
        }
    }
}

/// 被丢掉时结束后台任务（Swift / Kotlin 那边放弃了 await 时，读取信息也停下）
struct AbortOnDrop<T>(tokio::task::JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn cancelled() -> MobileError {
    MobileError::Failed {
        detail: MobileFailure::coded("cancelled", tr!("读取信息已取消"), None),
    }
}

fn fail(e: anyhow::Error, url: &str) -> MobileError {
    types::to_mobile(&e, url)
}

impl MobileCore {
    fn prefs_path(&self) -> PathBuf {
        self.core.paths.data.join("mobile.json")
    }
    fn prefs(&self) -> Prefs {
        std::fs::read(self.prefs_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// 上架版的规矩：YouTube 这类要 yt-dlp 的网站在电脑上下；别的网页要先读取信息、找到里面的媒体地址
    fn store_rule(&self, url: &str) -> Result<(), MobileError> {
        if self.platform != Platform::IosStore
            || detect::detect(url).is_none_or(|d| d.kind != Kind::Page)
        {
            return Ok(());
        }
        if let Some(name) = detect::known_site(url) {
            let site = i18n::dynamic(name);
            return Err(fail(
                errors::coded("unsupported_here", tr!("{site}要在电脑上下载", site = site)),
                url,
            ));
        }
        Err(fail(
            errors::coded(
                "probe_first",
                tr!("这个网页要先读取信息，找到里面的视频地址再下载"),
            ),
            url,
        ))
    }
}

/// 读取信息（在 Runtime 里跑）
async fn probe_inner(
    core: Core,
    platform: Platform,
    url: String,
) -> Result<MobileProbe, MobileError> {
    let url = detect::canonical(&url);
    let d = detect::detect(&url).ok_or_else(|| {
        fail(
            anyhow::anyhow!(tr!("链接好像不完整，检查一下是不是少复制了开头的 https://")),
            &url,
        )
    })?;
    let tools = core.toolbox();
    let (http, no_redirect_http) = core.http_pair();
    let headers = Default::default();
    if platform != Platform::IosStore || d.kind != Kind::Page {
        let auth = core.auth_for_url(&url).await;
        let p = libreget_mobile_core::probe::probe_with_auth_and_no_redirect(
            &tools,
            &http,
            libreget_mobile_core::net::NoRedirectClient::from_slot(&no_redirect_http),
            &url,
            &headers,
            &auth,
        )
        .await
        .map_err(|e| fail(e, &url))?;
        return Ok(p.into());
    }
    // 上架版读网页：认得的 yt-dlp 网站直接说「在电脑上下」，别的找网页里直接写着的媒体地址
    if let Some(name) = detect::known_site(&url) {
        let site = i18n::dynamic(name);
        return Err(fail(
            errors::coded("unsupported_here", tr!("{site}要在电脑上下载", site = site)),
            &url,
        ));
    }
    let found = page::scan(&http, &url).await.map_err(|e| fail(e, &url))?;
    let Some(first) = found.media.first().cloned() else {
        return Err(fail(
            errors::coded(
                "unsupported_here",
                tr!("这个网页里没有直接写着的视频地址，要在电脑上下载"),
            ),
            &url,
        ));
    };
    let mut h = std::collections::BTreeMap::new();
    h.insert("Referer".to_string(), url.clone());
    let p = libreget_mobile_core::probe::probe_with_no_redirect(
        &tools,
        &http,
        libreget_mobile_core::net::NoRedirectClient::from_slot(&no_redirect_http),
        &first,
        &h,
    )
    .await
    .map_err(|e| fail(e, &first))?;
    let mut p: MobileProbe = p.into();
    if found.title.is_some() {
        p.title = found.title;
    }
    p.kind = "page".into();
    p.resolved_url = Some(first);
    p.media_urls = found.media;
    Ok(p)
}

#[uniffi::export]
impl MobileCore {
    /// 打开数据目录（没有就建）。恢复上次没下完的任务（App 被系统结束后再打开，接着下）
    #[uniffi::constructor]
    pub fn new(o: InitOptions) -> Result<Arc<Self>, MobileError> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("libreget")
            .enable_all()
            .build()
            .map_err(anyhow::Error::from)?;
        let data = PathBuf::from(&o.data_dir);
        let dl = PathBuf::from(&o.downloads_dir);
        // 手机上视频、声音、图片先放同一个下载目录（存相册 / 「文件」是 App 那边的事，见 PLAN 5.4「保存」）
        let paths = Paths {
            work: data.join("work"),
            thumbs: data.join("thumbs"),
            shares: data.join("shares"),
            data,
            movies: dl.clone(),
            music: dl.clone(),
            pictures: dl.clone(),
            documents: dl,
        };
        paths.ensure()?;
        // 语言写进设置（核心库打开时、改设置时都按设置里的语言来）；iOS 不许在 App 里更新代码，自动更新恒为关
        let sp = paths.settings();
        let mut s = Settings::load(&sp);
        let fresh = !sp.exists();
        let mut changed = fresh || s.language != o.language;
        s.language = o.language.clone();
        if o.platform.ios() && s.auto_update {
            s.auto_update = false;
            changed = true;
        }
        if fresh {
            // 手机上读不到系统代理（scutil 只在 macOS 上有），默认不用代理；Android 的自动更新 M3 才接上，先关着
            s.proxy_mode = "none".into();
            s.auto_update = false;
        }
        if changed {
            s.save(&sp)?;
        }
        let runner: Arc<dyn Runner> = match o.platform {
            Platform::Android => Arc::new(AndroidRunner::new(
                o.native_lib_dir.clone().unwrap_or_default(),
            )),
            Platform::IosStore | Platform::IosFull => Arc::new(InProcessRunner),
        };
        let core = rt.block_on(Core::open_with(
            Options {
                paths,
                sidecar_dir: None,
                restore: true,
            },
            runner,
        ))?;
        let login_store =
            libreget_mobile_core::login::FileStore::open(core.paths.data.join("cookies.json"));
        if let Some(ua) = login_store.stored_user_agent() {
            libreget_mobile_core::login::set_login_user_agent(ua);
        }
        core.set_login_store(login_store.clone());
        let (telegram, telegram_host) = telegram::init_telegram(&core, rt.handle());
        Ok(Arc::new(MobileCore {
            core,
            login_store,
            platform: o.platform,
            listener: Mutex::new(None),
            nami_listener: Mutex::new(None),
            telegram,
            telegram_host,
            rt: Rt(Some(rt)),
        }))
    }

    // ------------------------------------------------------------------ 任务

    /// 加一个下载任务。上架版不收要 yt-dlp 的网页（`unsupported_here`），别的网页要先 `probe` 拿到 `resolved_url` 再加（`probe_first`）
    pub fn add(&self, o: AddOptions) -> Result<MobileJob, MobileError> {
        let _g = self.rt.enter();
        let url = detect::canonical(o.url.trim());
        self.store_rule(&url)?;
        let prefs = self.prefs();
        let page_link = detect::detect(&url).is_some_and(|d| d.kind == Kind::Page);
        let mut headers = std::collections::BTreeMap::new();
        if let Some(p) = o.page_url.as_ref().filter(|p| !p.is_empty()) {
            headers.insert("Referer".to_string(), p.clone());
        }
        let req = AddRequest {
            url: url.clone(),
            quality: if page_link {
                o.quality.or_else(|| Some(prefs.default_quality.clone()))
            } else {
                None
            },
            format: if o.audio_only {
                o.format
            } else if page_link {
                o.format.or_else(|| Some(prefs.default_format.clone()))
            } else {
                None
            },
            audio_only: o.audio_only,
            page_url: o.page_url,
            page_title: o.page_title,
            headers,
            // 用户在 App 里亲手点的下载：和桌面端界面上粘贴链接一样，不排队
            origin: Some("ui".into()),
            ..Default::default()
        };
        let j = self.core.add(req).map_err(|e| fail(e, &url))?;
        Ok(MobileJob::from(&j))
    }

    /// 全部任务（按 id 排）
    pub fn jobs(&self) -> Vec<MobileJob> {
        let mut v: Vec<MobileJob> = self.core.jobs().iter().map(MobileJob::from).collect();
        v.sort_by_key(|j| j.id);
        v
    }

    pub fn job(&self, id: u64) -> Option<MobileJob> {
        self.core.job(id).as_ref().map(MobileJob::from)
    }

    /// 任务记录（任务详情里的「下载记录」）
    pub fn job_log(&self, id: u64) -> Vec<MobileLogLine> {
        self.core
            .job(id)
            .map(|j| {
                j.log
                    .iter()
                    .map(|l| MobileLogLine {
                        at: l.0,
                        text: l.1.clone(),
                        level: l.2.to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn action(&self, id: u64, action: MobileAction) -> Result<(), MobileError> {
        let _g = self.rt.enter();
        self.core.act(id, action.core()).map_err(|e| fail(e, ""))
    }

    /// M3U8 等选清晰度时选第几个（`MobileJob.variants` 的下标）。倒计时照走，要马上开始再调 `action(PickGo)`
    pub fn set_variant(&self, id: u64, index: u32) -> Result<(), MobileError> {
        let _g = self.rt.enter();
        self.core
            .set_variant(id, index as usize)
            .map_err(|e| fail(e, ""))
    }

    /// 播放列表选好条目（`MobileEntry.id`）：每个条目一个新任务，返回新任务
    pub fn choose_entries(&self, id: u64, ids: Vec<String>) -> Result<Vec<MobileJob>, MobileError> {
        let _g = self.rt.enter();
        Ok(self
            .core
            .choose(id, &ids)
            .map_err(|e| fail(e, ""))?
            .iter()
            .map(MobileJob::from)
            .collect())
    }

    pub fn pause_all(&self) {
        let _g = self.rt.enter();
        self.core.pause_all();
    }

    pub fn resume_all(&self) {
        let _g = self.rt.enter();
        self.core.resume_all();
    }

    pub fn clear_done(&self) -> u32 {
        let _g = self.rt.enter();
        self.core.clear_done() as u32
    }

    /// 读取信息（标题、时长、封面、清晰度和大小）。`cancel` 取消时马上返回 `cancelled`，正在跑的读取一起停下。
    /// 上架版读网页时只找网页里直接写着的媒体地址（结果里的 `resolved_url`）
    pub async fn probe(
        &self,
        url: String,
        cancel: Option<Arc<CancelToken>>,
    ) -> Result<MobileProbe, MobileError> {
        let token = cancel.map(|c| c.token.clone()).unwrap_or_default();
        let (core, platform) = (self.core.clone(), self.platform);
        let mut task = AbortOnDrop(self.rt.spawn(async move {
            tokio::select! {
                biased;
                _ = token.cancelled() => Err(cancelled()),
                r = probe_inner(core, platform, url) => r,
            }
        }));
        match (&mut task.0).await {
            Ok(r) => r,
            Err(e) => Err(fail(anyhow::anyhow!("probe task: {e}"), "")),
        }
    }

    pub async fn search_videos(
        &self,
        query: String,
        platform: String,
        max_results: u32,
        cancel: Option<Arc<CancelToken>>,
    ) -> Result<Vec<MobileSearchHit>, MobileError> {
        let trimmed = query.trim().to_string();
        if trimmed.is_empty() {
            return Ok(vec![]);
        }
        let token = cancel.map(|c| c.token.clone()).unwrap_or_default();
        let tools = self.core.toolbox();
        let opts = libreget_mobile_core::yt_search::SearchOptions {
            query: trimmed,
            platform,
            max_results: max_results.max(1),
        };
        let mut task = AbortOnDrop(self.rt.spawn(async move {
            tokio::select! {
                biased;
                _ = token.cancelled() => Err(cancelled()),
                r = libreget_mobile_core::yt_search::search(&tools, &opts) => {
                    r.map(|hits| hits.into_iter().map(MobileSearchHit::from).collect())
                        .map_err(|e| fail(e, &opts.query))
                }
            }
        }));
        match (&mut task.0).await {
            Ok(r) => r,
            Err(e) => Err(fail(anyhow::anyhow!("search task: {e}"), "")),
        }
    }

    // ------------------------------------------------------------------ 事件

    /// 设置回调（再设一次会换掉上一个）
    pub fn set_listener(&self, listener: Arc<dyn CoreListener>) {
        let mut rx = self.core.subscribe();
        let task = self.rt.spawn(async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                match rx.recv().await {
                    Ok(Event::Job { job }) => listener.on_job(MobileJob::from(job.as_ref())),
                    Ok(Event::JobRemoved { id }) => listener.on_removed(id),
                    Ok(Event::Finished {
                        id,
                        title,
                        path,
                        asset_id,
                    }) => listener.on_finished(id, title, path.display().to_string(), asset_id),
                    Ok(Event::Library) => listener.on_library(),
                    Ok(Event::Notice { key, title, text }) => listener.on_notice(key, title, text),
                    Ok(_) => {}
                    Err(RecvError::Lagged(missed)) => {
                        tracing::warn!(
                            "Mobile listener lagged by {missed} events; triggering resync"
                        );
                        listener.on_resync();
                    }
                    Err(RecvError::Closed) => {
                        tracing::warn!("Mobile listener event stream closed");
                        break;
                    }
                }
            }
        });
        if let Some(old) = self
            .listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .replace(task)
        {
            old.abort();
        }
    }

    // ------------------------------------------------------------------ 素材库

    /// 查素材库（按下载时间从新到旧）
    pub fn library(&self, q: LibraryQuery) -> Result<LibraryPage, MobileError> {
        let query = libreget_mobile_core::library::Query {
            kind: q.kind.filter(|k| !k.is_empty() && k != "all"),
            q: q.search.filter(|s| !s.trim().is_empty()),
            limit: (q.limit > 0).then_some(q.limit),
            offset: (q.offset > 0).then_some(q.offset),
            ..Default::default()
        };
        let (items, total) = self.core.lib.query(&query)?;
        Ok(LibraryPage {
            items: items.iter().map(MobileAsset::from).collect(),
            total,
        })
    }

    pub fn asset(&self, id: i64) -> Result<Option<MobileAsset>, MobileError> {
        Ok(self.core.lib.get(id)?.as_ref().map(MobileAsset::from))
    }

    /// 从素材库里去掉。`delete_file`：同时删掉文件和缩略图（已经存进相册的不受影响）
    pub fn delete_asset(&self, id: i64, delete_file: bool) -> Result<(), MobileError> {
        let a = self.core.lib.get(id)?;
        self.core.lib.remove(id)?;
        self.core.unlink_asset(id);
        if let Some(a) = a {
            if let Some(t) = &a.thumb {
                let _ = std::fs::remove_file(t);
            }
            if delete_file {
                if let Err(e) = std::fs::remove_file(&a.path) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        return Err(fail(e.into(), ""));
                    }
                }
            }
        }
        self.core.emit_library();
        Ok(())
    }

    /// 缩略图文件（还在的话）
    pub fn thumbnail_path(&self, id: i64) -> Option<String> {
        let a = self.core.lib.get(id).ok().flatten()?;
        a.thumb
            .filter(|t| t.is_file())
            .map(|t| t.display().to_string())
    }

    // ------------------------------------------------------------------ 设置

    pub fn settings(&self) -> MobileSettings {
        let s = self.core.settings();
        let p = self.prefs();
        MobileSettings {
            concurrency: s.concurrency,
            pick_seconds: s.pick_seconds,
            proxy_mode: s.proxy_mode,
            proxy_url: s.proxy_url,
            auto_update: s.auto_update && !self.platform.ios(),
            default_quality: p.default_quality,
            default_format: p.default_format,
            language: s.language,
        }
    }

    /// 改设置（全部几项一起给，`settings()` 拿到的改完再传回来）。超出范围的值收到范围里，iOS 上 `auto_update` 恒为 false
    pub fn set_settings(&self, s: MobileSettings) -> Result<MobileSettings, MobileError> {
        let _g = self.rt.enter();
        let mode = if matches!(s.proxy_mode.as_str(), "system" | "none" | "manual") {
            s.proxy_mode.clone()
        } else {
            "none".into()
        };
        let patch = serde_json::json!({
            "concurrency": s.concurrency.clamp(1, 10),
            "pickSeconds": s.pick_seconds.clamp(1, 60),
            "proxyMode": mode,
            "proxyUrl": s.proxy_url.trim(),
            "autoUpdate": s.auto_update && !self.platform.ios(),
            "language": s.language,
        });
        self.core.patch_settings(&patch)?;
        let p = Prefs {
            default_quality: s.default_quality,
            default_format: s.default_format,
        };
        std::fs::write(
            self.prefs_path(),
            serde_json::to_vec_pretty(&p).map_err(anyhow::Error::from)?,
        )
        .map_err(|e| fail(e.into(), ""))?;
        Ok(self.settings())
    }

    /// 换界面语言（空 = 跟随系统），返回实际用的语言代码。之后生成的说法、任务记录用新语言，已经生成的不变
    pub fn set_language(&self, language: String) -> Result<String, MobileError> {
        let _g = self.rt.enter();
        self.core
            .patch_settings(&serde_json::json!({ "language": language }))?;
        Ok(i18n::current().code().to_string())
    }

    pub fn info(&self) -> MobileInfo {
        MobileInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
            platform: self.platform.code().to_string(),
            language: i18n::current().code().to_string(),
            tls: libreget_mobile_core::net::tls_kind().to_string(),
            runner: self.core.toolbox().runner.kind().to_string(),
        }
    }

    pub fn login_sites(&self) -> Vec<LoginSiteInfo> {
        libreget_mobile_core::login::SITES
            .iter()
            .map(|s| LoginSiteInfo {
                id: s.id.to_string(),
                name: i18n::dynamic(s.name),
                login_url: s.login_url.to_string(),
                domains: s.domains.iter().map(|d| d.to_string()).collect(),
                login_cookies: s.login_cookies.iter().map(|c| c.to_string()).collect(),
                gain: i18n::dynamic(s.gain),
                featured: s.featured,
            })
            .collect()
    }

    pub fn login_accounts(&self) -> Vec<LoginAccountInfo> {
        let logins = self.core.logins();
        logins
            .sites
            .into_iter()
            .map(|r| {
                let count = self.login_store.site_cookie_count(&r.site) as u32;
                let how = match r.how {
                    libreget_mobile_core::login::How::Login => "login",
                    libreget_mobile_core::login::How::Verify => "verify",
                };
                LoginAccountInfo {
                    name: i18n::dynamic(&libreget_mobile_core::login::key_name(&r.site)),
                    site_key: r.site,
                    how: how.to_string(),
                    signed_in_at: r.at,
                    cookie_count: count,
                }
            })
            .collect()
    }

    pub fn login_target_for(&self, key_or_url: String) -> Option<LoginTarget> {
        let trimmed = key_or_url.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(s) = libreget_mobile_core::login::site_by_id(trimmed) {
            return Some(LoginTarget {
                site_key: s.id.to_string(),
                name: i18n::dynamic(s.name),
                login_url: s.login_url.to_string(),
                domains: libreget_mobile_core::login::handoff_domains(s.id),
                login_cookies: s.login_cookies.iter().map(|c| c.to_string()).collect(),
            });
        }
        let normalized = if trimmed.contains("://") {
            trimmed.to_string()
        } else {
            format!("https://{trimmed}")
        };
        let key = libreget_mobile_core::login::site_key(&normalized)?;
        if let Some(s) = libreget_mobile_core::login::site_by_id(&key) {
            return Some(LoginTarget {
                site_key: s.id.to_string(),
                name: i18n::dynamic(s.name),
                login_url: s.login_url.to_string(),
                domains: libreget_mobile_core::login::handoff_domains(s.id),
                login_cookies: s.login_cookies.iter().map(|c| c.to_string()).collect(),
            });
        }
        Some(LoginTarget {
            name: i18n::dynamic(&libreget_mobile_core::login::key_name(&key)),
            domains: libreget_mobile_core::login::handoff_domains(&key),
            login_url: normalized,
            site_key: key,
            login_cookies: vec![],
        })
    }

    pub fn login_save_cookies(
        &self,
        site_key: String,
        payload_json: String,
        user_agent: String,
        verify: bool,
        retry_waiting: bool,
    ) -> Result<u32, MobileError> {
        let cookies = libreget_mobile_core::login::parse_import_cookies(&payload_json)?;
        let ua = (!user_agent.trim().is_empty()).then_some(user_agent);
        if let Some(ref ua_str) = ua {
            libreget_mobile_core::login::set_login_user_agent(ua_str.clone());
        }
        let saved = self.login_store.save_site(&site_key, ua, cookies)?;
        let now_ms = libreget_mobile_core::util::now_ms() as i64;
        let has_login = libreget_mobile_core::login::logged_in(
            &site_key,
            &self.login_store.site_cookies(&site_key),
            now_ms / 1000,
        );
        let how = if !verify || has_login {
            libreget_mobile_core::login::How::Login
        } else {
            libreget_mobile_core::login::How::Verify
        };
        if saved > 0 || how == libreget_mobile_core::login::How::Verify {
            self.core.login_mark(&site_key, how, Some(now_ms));
        }
        let retried = if retry_waiting {
            let waiting = self.core.login_waiting(&site_key);
            self.core.login_retry(&waiting)
        } else {
            0
        };
        Ok(retried as u32)
    }

    pub fn login_import_cookies(
        &self,
        site_key_or_url: String,
        raw_text: String,
    ) -> Result<LoginAccountInfo, MobileError> {
        let cookies = libreget_mobile_core::login::parse_import_cookies(&raw_text)?;
        if cookies.is_empty() {
            return Err(anyhow::anyhow!("No valid cookies found in input").into());
        }
        let key = if let Some(target) = self.login_target_for(site_key_or_url) {
            target.site_key
        } else {
            let domain = cookies[0].bare_domain();
            libreget_mobile_core::login::site_key(&format!("https://{domain}/"))
                .ok_or_else(|| anyhow::anyhow!("Cannot determine site from cookie domain"))?
        };
        let count = self.login_store.save_site(&key, None, cookies)? as u32;
        if count == 0 {
            return Err(anyhow::anyhow!("No cookies matched the selected site domains").into());
        }
        let now_ms = libreget_mobile_core::util::now_ms() as i64;
        self.core
            .login_mark(&key, libreget_mobile_core::login::How::Login, Some(now_ms));
        Ok(LoginAccountInfo {
            name: i18n::dynamic(&libreget_mobile_core::login::key_name(&key)),
            site_key: key,
            how: "login".into(),
            signed_in_at: Some(now_ms),
            cookie_count: count,
        })
    }

    pub fn login_remove(&self, site_key: String) -> bool {
        let store_removed = self.login_store.remove_site(&site_key).unwrap_or(false);
        let forgot = self.core.login_forget(&site_key);
        store_removed || forgot
    }

    pub fn login_cookies_json(&self, site_key: String) -> String {
        let cookies = self.login_store.site_cookies(&site_key);
        serde_json::to_string_pretty(&cookies).unwrap_or_else(|_| "[]".into())
    }
}

impl MobileCore {
    /// 数据目录（测试、冒烟程序用）
    pub fn data_dir(&self) -> &Path {
        &self.core.paths.data
    }
}

impl Drop for MobileCore {
    fn drop(&mut self) {
        use libreget_plugin_sdk::LibregetPlugin;
        self.telegram.shutdown();
        if let Some(t) = self
            .listener
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
        {
            t.abort();
        }
    }
}

#[cfg(test)]
mod tests;
