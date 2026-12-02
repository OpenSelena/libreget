use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use libreget_core::models::settings::AppSettings;
use libreget_core::platforms::bilibili::{BilibiliAuthCookie, BilibiliRuntimeProvider};
use libreget_core::platforms::cookie_provider::CookieProvider;

pub struct SharedCookieProvider;

impl CookieProvider for SharedCookieProvider {
    fn cookie_path_for(&self, domain: &str) -> Option<std::path::PathBuf> {
        let root = crate::cookies::root_domain_of(domain);
        if root.is_empty() {
            return None;
        }

        let slug = libreget_core::core::log_hook::current_cookie_slug();
        let path = crate::cookies::account_path_for_consumer(&root, slug.as_deref())
            .or_else(|| crate::cookies::account_path_for_consumer(&root, None))?;
        crate::cookies::touch_last_used(&root, slug.as_deref().unwrap_or("_default"));
        Some(path)
    }

    fn cookie_path_for_account(&self, domain: &str, slug: &str) -> Option<std::path::PathBuf> {
        let root = crate::cookies::root_domain_of(domain);
        if root.is_empty() {
            return None;
        }
        let path = crate::cookies::account_path_for_consumer(&root, Some(slug))?;
        crate::cookies::touch_last_used(&root, slug);
        Some(path)
    }

    fn manual_cookie_header(&self, domain: &str) -> Option<String> {
        let root = crate::cookies::root_domain_of(domain);
        if root != "x.com" && root != "twitter.com" {
            return None;
        }

        let raw = crate::storage::config::load_settings_standalone()
            .advanced
            .twitter_manual_cookie;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }

        let parsed = libreget_core::core::cookie_parser::parse_cookie_input(trimmed, "");
        if !parsed.cookie_string.trim().is_empty() {
            Some(parsed.cookie_string)
        } else {
            Some(trimmed.to_string())
        }
    }
}

pub struct SharedBilibiliRuntimeProvider;

impl BilibiliRuntimeProvider for SharedBilibiliRuntimeProvider {
    fn active_account_slug(&self) -> Option<String> {
        let registry = crate::cookies::load_registry();
        let bucket = registry.buckets.get("bilibili.com")?;

        if let Some(selected) = libreget_core::core::log_hook::current_cookie_slug() {
            if bucket
                .accounts
                .iter()
                .any(|a| a.slug == selected && a.slug != "_anonymous" && a.cookie_count > 0)
            {
                return Some(selected);
            }
        }

        let native = bucket
            .accounts
            .iter()
            .filter(|a| a.slug != "_anonymous" && a.slug != "_default" && a.cookie_count > 0)
            .max_by_key(|a| a.last_used_at_ms.unwrap_or(a.captured_at_ms))
            .map(|a| a.slug.clone());
        if native.is_some() {
            return native;
        }

        bucket
            .accounts
            .iter()
            .filter(|a| a.slug == "_default" && a.cookie_count > 0)
            .find(|a| bilibili_slug_has_session_cookie(&a.slug))
            .map(|a| a.slug.clone())
    }

    fn settings(&self) -> libreget_core::models::settings::AppSettings {
        crate::storage::config::load_settings_standalone()
    }

    fn persist_account(
        &self,
        cookies: &[BilibiliAuthCookie],
        uname: &str,
        source_label: &str,
    ) -> Result<String, String> {
        let slug = libreget_core::platforms::bilibili::auth::slug_from_uname(uname);
        let entries: Vec<crate::extension_storage::ExtensionCookie> = cookies
            .iter()
            .map(|cookie| crate::extension_storage::ExtensionCookie {
                domain: cookie.domain.clone(),
                http_only: cookie.http_only,
                path: cookie.path.clone(),
                secure: cookie.secure,
                expires: cookie.expires,
                name: cookie.name.clone(),
                value: cookie.value.clone(),
                host_only: cookie.host_only,
                same_site: cookie.same_site.clone(),
            })
            .collect();

        crate::cookies::storage::write_account_file("bilibili.com", &slug, &entries)
            .map_err(|e| e.to_string())?;

        let mut registry = crate::cookies::storage::load_registry();
        let now_ms = crate::cookies::storage::current_unix_ms();
        let bucket = registry
            .buckets
            .entry("bilibili.com".to_string())
            .or_insert_with(|| crate::cookies::storage::BucketEntry {
                platform_kind: "bilibili".to_string(),
                enabled: true,
                accounts: Vec::new(),
            });
        bucket.platform_kind = "bilibili".to_string();

        let alias = format!("{} · {}", uname, source_label);
        if let Some(existing) = bucket.accounts.iter_mut().find(|a| a.slug == slug) {
            existing.captured_at_ms = now_ms;
            existing.cookie_count = entries.len();
            existing.source_label = Some(source_label.to_string());
            existing.alias = alias;
        } else {
            bucket.accounts.push(crate::cookies::storage::AccountEntry {
                slug: slug.clone(),
                alias,
                source_url: Some("https://www.bilibili.com".to_string()),
                source_label: Some(source_label.to_string()),
                captured_at_ms: now_ms,
                cookie_count: entries.len(),
                last_used_at_ms: Some(now_ms),
            });
        }

        crate::cookies::storage::save_registry(&registry).map_err(|e| e.to_string())?;
        Ok(slug)
    }
}

fn bilibili_slug_has_session_cookie(slug: &str) -> bool {
    let path = match crate::cookies::account_path_for_consumer("bilibili.com", Some(slug)) {
        Some(p) => p,
        None => return false,
    };
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return false,
    };
    content.lines().any(|line| {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return false;
        }
        line.split('\t').nth(5) == Some("SESSDATA")
    })
}

pub fn install_shared_ytdlp_hooks() {
    use libreget_core::core::ytdlp;

    ytdlp::set_ext_cookie_path_fn(crate::extension_storage::extension_cookie_file_path);
    ytdlp::set_per_domain_cookie_fn(|url| {
        let parsed = url::Url::parse(url).ok()?;
        let host = parsed.host_str()?;
        let root = crate::cookies::root_domain_of(host);
        if root.is_empty() {
            return None;
        }
        let slug = libreget_core::core::log_hook::current_cookie_slug();
        let path = crate::cookies::account_path_for_consumer(&root, slug.as_deref())?;
        crate::cookies::touch_last_used(&root, slug.as_deref().unwrap_or("_default"));
        Some(path)
    });
    ytdlp::set_managed_cookies_only_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .always_use_managed_cookies
    });
    ytdlp::set_global_cookie_file_fn(|| {
        let s = crate::storage::config::load_settings_standalone();
        let cf = s.download.cookie_file.clone();
        if !cf.is_empty() && std::path::Path::new(&cf).exists() {
            Some(cf)
        } else {
            None
        }
    });
    ytdlp::set_cookies_from_browser_fn(|| {
        if cfg!(target_os = "android") {
            String::new()
        } else {
            crate::storage::config::load_settings_standalone()
                .advanced
                .cookies_from_browser
        }
    });
    ytdlp::set_manual_cookie_header_fn(|| {
        crate::storage::config::load_settings_standalone()
            .advanced
            .twitter_manual_cookie
    });
    ytdlp::set_ext_referer_fn(|url| {
        crate::extension_storage::read_extension_metadata(url).and_then(|m| m.referer)
    });
    ytdlp::set_include_auto_subs_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .include_auto_subtitles
    });
    ytdlp::set_caption_locale_fn(|| {
        let s = crate::storage::config::load_settings_standalone();
        let locale = s.download.caption_locale.trim().to_string();
        if locale.is_empty() || locale.eq_ignore_ascii_case("auto") {
            let lang = s.appearance.language.trim().to_string();
            if lang.is_empty() {
                "en".to_string()
            } else {
                lang
            }
        } else {
            locale
        }
    });
    ytdlp::set_keep_vtt_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .keep_vtt
    });
    ytdlp::set_translate_metadata_fn(|| {
        let s = crate::storage::config::load_settings_standalone();
        if s.download.translate_metadata {
            let lang = s.appearance.language.trim();
            if lang.is_empty() {
                None
            } else {
                Some(lang.to_string())
            }
        } else {
            None
        }
    });
    ytdlp::set_sponsorblock_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .youtube_sponsorblock
    });
    ytdlp::set_sponsorblock_mode_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .sponsorblock_mode
    });
    ytdlp::set_sponsorblock_categories_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .sponsorblock_categories
    });
    ytdlp::set_split_chapters_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .split_by_chapters
    });
    ytdlp::set_embed_metadata_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .embed_metadata
    });
    ytdlp::set_embed_thumbnail_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .embed_thumbnail
    });
    ytdlp::set_speed_limit_fn(|| {
        let v = crate::storage::config::load_settings_standalone()
            .download
            .speed_limit;
        let t = v.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        }
    });
    ytdlp::set_live_from_start_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .live_from_start
    });
    ytdlp::set_insecure_tls_fn(|| {
        crate::storage::config::load_settings_standalone()
            .advanced
            .insecure_tls
    });
    ytdlp::set_concurrent_fragments_fn(|| {
        crate::storage::config::load_settings_standalone()
            .advanced
            .concurrent_fragments
    });
    ytdlp::set_user_agent_fn(|| {
        let v = crate::storage::config::load_settings_standalone()
            .advanced
            .user_agent;
        let t = v.trim();
        if t.is_empty() {
            None
        } else {
            Some(t.to_string())
        }
    });
    ytdlp::set_extra_ytdlp_flags_fn(|| {
        crate::storage::config::load_settings_standalone()
            .download
            .extra_ytdlp_flags
    });
}

pub fn install_default_core_providers() {
    libreget_core::platforms::cookie_provider::set_cookie_provider(Arc::new(SharedCookieProvider));
    libreget_core::platforms::bilibili::set_runtime_provider(Arc::new(
        SharedBilibiliRuntimeProvider,
    ));
    install_shared_ytdlp_hooks();
}

#[async_trait]
pub trait AppHooks: Send + Sync {
    fn show_window(&self) {}

    fn on_settings_updated(
        &self,
        _previous: &AppSettings,
        _current: &AppSettings,
    ) -> Result<(), String> {
        Ok(())
    }

    fn on_settings_reset(&self, _defaults: &AppSettings) {}

    fn cancel_fallback_download(&self, _download_id: u64) -> bool {
        false
    }

    fn mcp_enabled(&self) -> bool {
        false
    }

    async fn mcp_handle_body(&self, _body: &serde_json::Value) -> Option<serde_json::Value> {
        None
    }

    async fn bilibili_webview_auth(&self) -> Result<Vec<(String, String)>, String> {
        Err("errors.bilibili.webview_unsupported".to_string())
    }

    async fn post_download_export(
        &self,
        _file_path: &std::path::Path,
        _title: &str,
        _platform: &str,
        _destination_uri: &str,
        _organize_by_platform: bool,
    ) -> Option<std::path::PathBuf> {
        None
    }

    async fn reveal_file(&self, _path: &str) -> Result<(), String> {
        Err("reveal_file is not supported on mobile".to_string())
    }

    async fn open_path_default(&self, _path: &str) -> Result<(), String> {
        Err("open_path_default is not supported on mobile".to_string())
    }

    async fn write_content_uri(&self, _uri: &str, _data: &[u8]) -> Result<(), String> {
        Err("Writing content URIs is not supported on this platform".to_string())
    }

    fn content_uri_stat(&self, _uri: &str) -> Option<(u64, String)> {
        None
    }

    fn content_uri_read_chunk(&self, _uri: &str, _offset: u64, _len: usize) -> Option<Vec<u8>> {
        None
    }
}

struct NoopAppHooks;

#[async_trait]
impl AppHooks for NoopAppHooks {}

static APP_HOOKS: OnceLock<Arc<dyn AppHooks>> = OnceLock::new();
static NOOP_APP_HOOKS: NoopAppHooks = NoopAppHooks;

pub fn set_app_hooks(hooks: Arc<dyn AppHooks>) {
    let _ = APP_HOOKS.set(hooks);
}

pub fn app_hooks() -> &'static dyn AppHooks {
    match APP_HOOKS.get() {
        Some(hooks) => hooks.as_ref(),
        None => &NOOP_APP_HOOKS,
    }
}
