use serde::Serialize;
#[cfg(feature = "tauri-runtime")]
use tauri::AppHandle;

use crate::runtime::CoreRuntime;

#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn force_exit_app(app: AppHandle) {
    app.exit(0);
}

#[derive(Debug, Serialize)]
pub struct DebugInfo {
    pub os: String,
    pub arch: String,
    pub os_family: String,
    pub proxy_enabled: bool,
}

pub fn core_get_debug_info(rt: &CoreRuntime) -> DebugInfo {
    let settings = rt.load_settings();
    DebugInfo {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        os_family: std::env::consts::FAMILY.to_string(),
        proxy_enabled: settings.proxy.enabled,
    }
}

#[cfg(feature = "tauri-runtime")]
#[tauri::command]
pub fn get_debug_info(app: AppHandle) -> DebugInfo {
    core_get_debug_info(&CoreRuntime::from_tauri(&app))
}

#[derive(Debug, Serialize)]
pub struct PortableInfo {
    pub is_portable: bool,
    pub data_dir: Option<String>,
    /// Whether the UI should warn that the WebView is not portable here.
    ///
    /// Only macOS: wry does not read `data_directory` on WKWebView, so the
    /// session data stays under `~/Library` no matter where the app runs from.
    /// Windows and Linux redirect it in `lib.rs`, so there is nothing to warn
    /// about there. See issue #227.
    pub macos_webview_notice: bool,
}

/// Reports what portable mode actually covers on this platform.
///
/// Reads the same environment `main.rs` publishes rather than re-detecting
/// `portable.txt`, so there is a single source of truth for the mode.
#[cfg_attr(feature = "tauri-runtime", tauri::command)]
pub fn get_portable_info() -> PortableInfo {
    let is_portable = std::env::var("LIBREGET_PORTABLE").ok().as_deref() == Some("1");

    PortableInfo {
        is_portable,
        data_dir: std::env::var("LIBREGET_DATA_DIR").ok(),
        macos_webview_notice: cfg!(target_os = "macos") && is_portable,
    }
}

/// Feature capabilities supported by the current runtime target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppCapabilities {
    pub is_mobile: bool,
    pub ai: bool,
    pub channels: bool,
    pub rpc: bool,
    pub browser_extension: bool,
    pub dedupe: bool,
    pub video_ops: bool,
    pub reencode: bool,
    pub subtitle_workshop: bool,
    pub search_videos: bool,
    pub spicetify: bool,
    pub cookies_from_browser: bool,
    pub system_tray: bool,
    pub hotkeys: bool,
    pub autostart: bool,
    pub nami_ready: bool,
    pub tools_page: bool,
    pub tools_ready: Vec<String>,
}

const MOBILE_TOOLS_READY: &[&str] = &[
    "yt-download",
    "yt-metadata",
    "yt-thumbnails",
    "yt-subtitles",
    "yt-comments",
    "yt-livechat",
    "yt-sponsorblock",
    "yt-dislikes",
    "yt-frames",
    "video-convert",
    "video-compress",
    "video-gif",
    "video-silence",
    "video-subconvert",
    "video-subresync",
    "video-restore",
    "video-stabilize",
    "video-tts",
    "wa-sticker",
    "x-download",
    "x-thread",
    "x-card",
    "x-profile",
    "x-media",
    "x-search",
    "x-bookmarks",
    "x-unfollow",
    "x-archive",
    "x-grok",
    "ig-download",
    "ig-bulk",
    "ig-audio",
    "ig-stories",
    "ig-highlights",
    "ig-story-viewers",
    "ig-viewer",
    "ig-avatar",
    "ig-profile-media",
    "ig-unfollowers",
    "ig-fans",
    "ig-mutuals",
    "ig-unfollowed",
    "ig-ghosts",
    "ig-whitelist",
    "ig-export",
    "ig-analytics",
    "ig-benchmark",
    "ig-hashtag",
    "ig-comments",
    "ig-likers",
    "ig-giveaway",
    "ig-publish",
    "ig-schedule",
    "pin-download",
    "pin-board",
    "pin-profile",
    "pin-search",
    "pin-related",
    "pin-source",
    "pin-dupes",
    "pin-palette",
    "pin-export",
    "pin-keywords",
    "speech-tts",
    "speech-translate",
    "speech-dub",
    "audio-loudness",
    "audio-denoise",
    "pdf-password",
    "pdf-watermark",
    "pdf-crop",
    "pdf-outline",
    "ctf-hash",
    "ctf-magic",
    "ctf-cipher",
    "ctf-xor",
    "ctf-encode",
    "ctf-freq",
    "doc-slideshare",
    "doc-google",
    "doc-calameo",
    "doc-gallery",
    "img-resize",
    "img-exif",
    "img-icon",
    "img-compress",
    "img-stitch",
    "img-sprite",
    "dl-manifest",
    "ai-keys",
    "ai-prices",
    "ai-usage",
    "ai-ollama",
    "ai-humanize",
    "tw-emotes",
    "tw-chat",
    "music-lyrics",
    "music-history",
    "rd-download",
    "rd-thread",
    "rd-gdpr",
    "bili-danmaku",
    "bili-danmaku-burn",
    "li-overview",
    "li-connections",
    "li-messages",
    "li-checklist",
];

pub fn app_capabilities_for(is_mobile: bool) -> AppCapabilities {
    let desktop = !is_mobile;
    AppCapabilities {
        is_mobile,
        ai: desktop,
        channels: desktop,
        rpc: desktop,
        browser_extension: desktop,
        dedupe: desktop,
        video_ops: desktop,
        reencode: desktop,
        subtitle_workshop: desktop,
        search_videos: desktop,
        spicetify: desktop,
        cookies_from_browser: desktop,
        system_tray: desktop,
        hotkeys: desktop,
        autostart: desktop,
        nami_ready: true,
        tools_page: desktop,
        tools_ready: if is_mobile {
            MOBILE_TOOLS_READY
                .iter()
                .map(|s| (*s).to_string())
                .collect()
        } else {
            Vec::new()
        },
    }
}

/// Reports which desktop and media capabilities are available in this build.
#[cfg_attr(feature = "tauri-runtime", tauri::command)]
pub fn get_app_capabilities() -> AppCapabilities {
    app_capabilities_for(cfg!(any(feature = "mobile", target_os = "android")))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{app_capabilities_for, MOBILE_TOOLS_READY};

    #[test]
    fn mobile_disables_unported_desktop_capabilities() {
        let caps = app_capabilities_for(true);
        assert!(caps.is_mobile);
        assert!(!caps.ai);
        assert!(!caps.channels);
        assert!(!caps.rpc);
        assert!(!caps.browser_extension);
        assert!(!caps.dedupe);
        assert!(!caps.video_ops);
        assert!(!caps.reencode);
        assert!(!caps.subtitle_workshop);
        assert!(!caps.search_videos);
        assert!(!caps.spicetify);
        assert!(!caps.cookies_from_browser);
        assert!(!caps.system_tray);
        assert!(!caps.hotkeys);
        assert!(!caps.autostart);
        assert!(caps.nami_ready);
        assert!(!caps.tools_page);
        assert_eq!(caps.tools_ready.len(), MOBILE_TOOLS_READY.len());
        let unique: HashSet<&str> = caps.tools_ready.iter().map(String::as_str).collect();
        assert_eq!(unique.len(), caps.tools_ready.len());
    }

    #[test]
    fn desktop_enables_desktop_capabilities() {
        let caps = app_capabilities_for(false);
        assert!(!caps.is_mobile);
        assert!(caps.ai);
        assert!(caps.channels);
        assert!(caps.rpc);
        assert!(caps.browser_extension);
        assert!(caps.dedupe);
        assert!(caps.video_ops);
        assert!(caps.reencode);
        assert!(caps.subtitle_workshop);
        assert!(caps.search_videos);
        assert!(caps.spicetify);
        assert!(caps.cookies_from_browser);
        assert!(caps.system_tray);
        assert!(caps.hotkeys);
        assert!(caps.autostart);
        assert!(caps.nami_ready);
        assert!(caps.tools_page);
    }
}
