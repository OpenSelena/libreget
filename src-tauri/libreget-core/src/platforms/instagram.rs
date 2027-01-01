use crate::models::progress::ProgressUpdate;
use anyhow::anyhow;
use async_trait::async_trait;
use rand::RngExt;
use regex::Regex;
use tokio::sync::mpsc;

use crate::core::direct_downloader::download_direct_with_headers;
use crate::models::media::{DownloadOptions, DownloadResult, MediaInfo, MediaType, VideoQuality};
use crate::platforms::traits::PlatformDownloader;

const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const IG_APP_ID: &str = "936619743392459";
const GQL_DOC_ID: &str = "8845758582119845";

pub struct InstagramDownloader {
    client: reqwest::Client,
    redirect_client: reqwest::Client,
}

enum InstagramMedia {
    Single { url: String, is_video: bool },
    Carousel { items: Vec<CarouselItem> },
}

struct CarouselItem {
    url: String,
    is_video: bool,
}

/// A video-only fallback would silently omit the photos in this post.
#[derive(Debug, thiserror::Error)]
#[error("Instagram did not return every item in the carousel")]
pub struct IncompleteCarousel;

struct GqlParams {
    csrf_token: String,
    device_id: String,
    machine_id: String,
    lsd_token: String,
    app_id: String,
    haste_session: String,
    hsi: String,
    rollout_hash: String,
    spin_r: String,
    spin_b: String,
    spin_t: String,
    comet_req: String,
    jazoest: String,
    bloks_version_id: String,
}

impl Default for InstagramDownloader {
    fn default() -> Self {
        Self::new()
    }
}

impl InstagramDownloader {
    pub fn new() -> Self {
        let mut builder = crate::core::http_client::apply_global_proxy(reqwest::Client::builder())
            .user_agent(USER_AGENT)
            .timeout(std::time::Duration::from_secs(120))
            .connect_timeout(std::time::Duration::from_secs(15));

        if let Some(jar) =
            crate::core::cookie_parser::load_extension_cookies_for_domain("instagram.com")
        {
            builder = builder.cookie_provider(jar);
        }

        let client = builder.build().unwrap_or_default();

        let redirect_client =
            crate::core::http_client::apply_global_proxy(reqwest::Client::builder())
                .user_agent("curl/7.88.1")
                .timeout(std::time::Duration::from_secs(120))
                .connect_timeout(std::time::Duration::from_secs(15))
                .build()
                .unwrap_or_default();

        Self {
            client,
            redirect_client,
        }
    }

    fn extract_post_id(url: &str) -> Option<String> {
        let parsed = url::Url::parse(url).ok()?;
        let segments: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();

        match segments.as_slice() {
            ["p" | "reel" | "reels" | "tv", code, ..] | [_, "p", code, ..]
                if code
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')) =>
            {
                Some(code.to_string())
            }
            _ => None,
        }
    }

    fn extract_share_id(url: &str) -> Option<String> {
        let parsed = url::Url::parse(url).ok()?;
        let segments: Vec<&str> = parsed.path().split('/').filter(|s| !s.is_empty()).collect();

        if segments.first() == Some(&"share") {
            return segments.get(1).map(|s| s.to_string());
        }

        None
    }

    fn is_story_url(url: &str) -> bool {
        if let Ok(parsed) = url::Url::parse(url) {
            let path = parsed.path().to_lowercase();
            return path == "/stories" || path.starts_with("/stories/");
        }
        false
    }

    /// Once the URL identifies a Story, never let an invalid or missing ID
    /// turn into an account-wide request through a generic downloader.
    pub fn story_target(url: &str) -> anyhow::Result<Option<(String, String)>> {
        if !Self::is_story_url(url) {
            return Ok(None);
        }
        let parsed = url::Url::parse(url)?;
        let path = parsed.path().strip_suffix('/').unwrap_or(parsed.path());
        let parts: Vec<_> = path.split('/').collect();
        if let ["", "stories", user, id] = parts.as_slice() {
            if matches!(
                parsed.host_str(),
                Some("instagram.com" | "www.instagram.com" | "m.instagram.com")
            ) && !user.eq_ignore_ascii_case("highlights")
                && !user.is_empty()
                && user
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.'))
                && id.bytes().all(|c| c.is_ascii_digit())
                && id
                    .parse::<u64>()
                    .is_ok_and(|n| n > 0 && n.to_string() == *id)
            {
                return Ok(Some((user.to_ascii_lowercase(), id.to_string())));
            }
        }
        anyhow::bail!("Expected an individual Instagram Story URL /stories/USERNAME/NUMERIC_ID/")
    }

    fn is_reel_url(url: &str) -> bool {
        if let Ok(parsed) = url::Url::parse(url) {
            let path = parsed.path().to_lowercase();
            return path.starts_with("/reel/") || path.starts_with("/reels/");
        }
        false
    }

    async fn resolve_share_link(&self, share_id: &str) -> anyhow::Result<String> {
        let url = format!("https://www.instagram.com/share/{}/", share_id);

        let response = self.redirect_client.get(&url).send().await?;
        let final_url = response.url().to_string();

        if final_url.contains("/share/") || final_url == url {
            return Err(anyhow!("Could not resolve share link"));
        }

        Ok(final_url)
    }

    fn regex_extract(pattern: &str, text: &str) -> Option<String> {
        let re = Regex::new(pattern).ok()?;
        re.captures(text)?.get(1).map(|m| m.as_str().to_string())
    }

    fn extract_object_entry(name: &str, html: &str) -> Option<serde_json::Value> {
        let pattern = format!(r#"\["{}",.*?,(\{{.*?\}}),\d+\]"#, regex::escape(name));
        let re = Regex::new(&pattern).ok()?;
        let json_str = re.captures(html)?.get(1)?.as_str();
        serde_json::from_str(json_str).ok()
    }

    fn extract_number_from_query(name: &str, html: &str) -> Option<String> {
        let pattern = format!(r"{}=(\d+)", regex::escape(name));
        let re = Regex::new(&pattern).ok()?;
        re.captures(html)?.get(1).map(|m| m.as_str().to_string())
    }

    fn random_base64url(len: usize) -> String {
        let bytes: Vec<u8> = (0..len).map(|_| rand::rng().random::<u8>()).collect();
        base64_url_encode(&bytes)
    }

    fn random_alpha_string(len: usize) -> String {
        let chars: Vec<char> = "abcdefghijklmnopqrstuvwxyz".chars().collect();
        (0..len)
            .map(|_| chars[rand::rng().random_range(0..chars.len())])
            .collect()
    }

    fn is_login_redirect(html: &str) -> bool {
        let lower = html.to_lowercase();
        lower.contains("/accounts/login")
            || lower.contains("\"loginpage\"")
            || (lower.contains("\"require_login\"") && lower.contains("true"))
    }

    async fn get_gql_params(&self, post_id: &str) -> anyhow::Result<GqlParams> {
        let url = format!("https://www.instagram.com/p/{}/", post_id);

        let response = self
            .client
            .get(&url)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .header("Accept-Language", "en-GB,en;q=0.9")
            .header("Sec-Fetch-Dest", "document")
            .header("Sec-Fetch-Mode", "navigate")
            .header("Sec-Fetch-Site", "none")
            .header("Sec-Fetch-User", "?1")
            .send()
            .await?;

        let html = response.text().await?;

        if Self::is_login_redirect(&html) {
            return Err(anyhow!(
                "Instagram redirecionou para login — post pode ser privado"
            ));
        }

        let csrf = Self::extract_object_entry("InstagramSecurityConfig", &html)
            .and_then(|v| {
                v.get("csrf_token")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();

        let polaris = Self::extract_object_entry("PolarisSiteData", &html);
        let device_id = polaris
            .as_ref()
            .and_then(|v| {
                v.get("device_id")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();
        let machine_id = polaris
            .as_ref()
            .and_then(|v| {
                v.get("machine_id")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();

        let site_data = Self::extract_object_entry("SiteData", &html);
        let haste_session = site_data
            .as_ref()
            .and_then(|v| {
                v.get("haste_session")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "20126.HYP:instagram_web_pkg.2.1...0".to_string());
        let hsi = site_data
            .as_ref()
            .and_then(|v| v.get("hsi").and_then(|t| t.as_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| "7436540909012459023".to_string());
        let spin_r = site_data
            .as_ref()
            .and_then(|v| {
                v.get("__spin_r")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "1019933358".to_string());
        let spin_b = site_data
            .as_ref()
            .and_then(|v| {
                v.get("__spin_b")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "trunk".to_string());
        let spin_t = site_data
            .as_ref()
            .and_then(|v| {
                v.get("__spin_t")
                    .and_then(|t| t.as_str().or_else(|| t.as_u64().map(|_| "")).map(|_| ()))
            })
            .map(|_| {
                site_data
                    .as_ref()
                    .and_then(|v| {
                        v.get("__spin_t").and_then(|t| {
                            t.as_str()
                                .map(|s| s.to_string())
                                .or_else(|| t.as_u64().map(|n| n.to_string()))
                        })
                    })
                    .unwrap_or_default()
            })
            .unwrap_or_else(|| {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                now.to_string()
            });

        let web_config = Self::extract_object_entry("DGWWebConfig", &html);
        let app_id = web_config
            .as_ref()
            .and_then(|v| {
                v.get("appId").and_then(|t| {
                    t.as_str()
                        .map(|s| s.to_string())
                        .or_else(|| t.as_u64().map(|n| n.to_string()))
                })
            })
            .unwrap_or_else(|| IG_APP_ID.to_string());

        let lsd = Self::extract_object_entry("LSD", &html)
            .and_then(|v| {
                v.get("token")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| Self::random_base64url(8));

        let bloks_version_id = Self::extract_object_entry("WebBloksVersioningID", &html)
            .and_then(|v| {
                v.get("versioningID")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();

        let push_info = Self::extract_object_entry("InstagramWebPushInfo", &html);
        let rollout_hash = push_info
            .as_ref()
            .and_then(|v| {
                v.get("rollout_hash")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "1019933358".to_string());

        let comet_req = Self::extract_number_from_query("__comet_req", &html)
            .unwrap_or_else(|| "7".to_string());

        let jazoest = Self::extract_number_from_query("jazoest", &html).unwrap_or_else(|| {
            let val: u32 = rand::rng().random_range(1000..10000);
            val.to_string()
        });

        Ok(GqlParams {
            csrf_token: csrf,
            device_id,
            machine_id,
            lsd_token: lsd,
            app_id,
            haste_session,
            hsi,
            rollout_hash,
            spin_r,
            spin_b,
            spin_t,
            comet_req,
            jazoest,
            bloks_version_id,
        })
    }

    async fn request_gql(&self, post_id: &str) -> anyhow::Result<serde_json::Value> {
        let params = self.get_gql_params(post_id).await?;

        let anon_cookie = [
            if !params.csrf_token.is_empty() {
                Some(format!("csrftoken={}", params.csrf_token))
            } else {
                None
            },
            if !params.device_id.is_empty() {
                Some(format!("ig_did={}", params.device_id))
            } else {
                None
            },
            Some("wd=1280x720".to_string()),
            Some("dpr=2".to_string()),
            if !params.machine_id.is_empty() {
                Some(format!("mid={}", params.machine_id))
            } else {
                None
            },
            Some("ig_nrcb=1".to_string()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("; ");

        let s_val = format!("::{}", Self::random_alpha_string(6));
        let dyn_val = Self::random_base64url(154);
        let csr_val = Self::random_base64url(154);

        let variables = serde_json::json!({
            "shortcode": post_id,
            "fetch_tagged_user_count": null,
            "hoisted_comment_id": null,
            "hoisted_reply_id": null
        });

        let body = format!(
            "__d=www&__a=1&__s={}&__hs={}&__req=b&__ccg=EXCELLENT&__rev={}&__hsi={}&__dyn={}&__csr={}&__user=0&__comet_req={}&av=0&dpr=2&lsd={}&jazoest={}&__spin_r={}&__spin_b={}&__spin_t={}&fb_api_caller_class=RelayModern&fb_api_req_friendly_name=PolarisPostActionLoadPostQueryQuery&variables={}&server_timestamps=true&doc_id={}",
            urlencoding::encode(&s_val),
            urlencoding::encode(&params.haste_session),
            urlencoding::encode(&params.rollout_hash),
            urlencoding::encode(&params.hsi),
            urlencoding::encode(&dyn_val),
            urlencoding::encode(&csr_val),
            urlencoding::encode(&params.comet_req),
            urlencoding::encode(&params.lsd_token),
            urlencoding::encode(&params.jazoest),
            urlencoding::encode(&params.spin_r),
            urlencoding::encode(&params.spin_b),
            urlencoding::encode(&params.spin_t),
            urlencoding::encode(&variables.to_string()),
            GQL_DOC_ID,
        );

        let response = self
            .client
            .post("https://www.instagram.com/graphql/query")
            .header("Accept", "*/*")
            .header("Accept-Language", "en-GB,en;q=0.9")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("Sec-Fetch-Dest", "empty")
            .header("Sec-Fetch-Mode", "cors")
            .header("Sec-Fetch-Site", "same-origin")
            .header("X-Requested-With", "XMLHttpRequest")
            .header("x-ig-app-id", &params.app_id)
            .header("X-FB-LSD", &params.lsd_token)
            .header("X-CSRFToken", &params.csrf_token)
            .header("X-FB-Friendly-Name", "PolarisPostActionLoadPostQueryQuery")
            .header("x-asbd-id", "129477")
            .header("X-Bloks-Version-Id", &params.bloks_version_id)
            .header("Referer", "https://www.instagram.com/")
            .header("Cookie", &anon_cookie)
            .body(body)
            .send()
            .await?;

        if !response.status().is_success() {
            return Err(anyhow!("Instagram GQL retornou HTTP {}", response.status()));
        }

        let json: serde_json::Value = response.json().await?;

        let data = json
            .get("data")
            .ok_or_else(|| anyhow!("Resposta GQL sem data"))?;

        let media = data
            .get("xdt_shortcode_media")
            .or_else(|| data.get("shortcode_media"));

        match media {
            Some(m) if !m.is_null() => Ok(m.clone()),
            _ => Err(anyhow!("Post not found via GQL")),
        }
    }

    async fn request_embed(&self, post_id: &str) -> anyhow::Result<serde_json::Value> {
        let url = format!("https://www.instagram.com/p/{}/embed/captioned/", post_id);

        let response = self
            .client
            .get(&url)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .header("Accept-Language", "en-GB,en;q=0.9")
            .header("Sec-Fetch-Dest", "iframe")
            .header("Sec-Fetch-Mode", "navigate")
            .header("Sec-Fetch-Site", "cross-site")
            .header("Referer", "https://www.instagram.com/")
            .send()
            .await?;

        let html = response.error_for_status()?.text().await?;
        Self::parse_embed(&html, post_id)
    }

    fn embed_photo(html: &str, post_id: &str) -> Option<String> {
        // A simple photo embed has null contextJSON. Only accept the post image
        // when the page explicitly identifies this shortcode as a GraphImage.
        // The same image class is also used for video and carousel covers.
        let marker = html.find(r#"data-media-type=""#)?;
        let start = html[..marker].rfind('<')?;
        let (tag, body) = html[start..].split_once('>')?;
        if !tag.contains(r#"data-media-type="GraphImage""#) {
            return None;
        }
        let id = Self::regex_extract(r#"data-media-id="(\d+)""#, tag)?
            .parse()
            .ok()?;
        if crate::core::tools::instagram::pk_to_shortcode(id) != post_id {
            return None;
        }
        let image =
            Self::regex_extract(r#"(<img\b[^>]*\sclass="EmbeddedMediaImage"[^>]*>)"#, body)?;
        let src = Self::regex_extract(r#"\ssrc="([^"]+)""#, &image)?.replace("&amp;", "&");
        let url = url::Url::parse(&src).ok()?;
        let host = url.host_str()?;
        (url.scheme() == "https"
            && (host.ends_with(".cdninstagram.com") || host.ends_with(".fbcdn.net")))
        .then_some(src)
    }

    fn parse_embed(html: &str, post_id: &str) -> anyhow::Result<serde_json::Value> {
        if let Some(src) = Self::embed_photo(html, post_id) {
            return Ok(serde_json::json!({"display_url": src}));
        }

        // Read one JSON value, independent of the surrounding script's
        // array nesting or the modules that follow the embed.
        for tail in html.split(r#""contextJSON""#).skip(1) {
            let Some(value) = tail.trim_start().strip_prefix(':') else {
                continue;
            };
            let mut parser = serde_json::Deserializer::from_str(value).into_iter::<String>();
            if let Some(Ok(raw)) = parser.next() {
                let context: serde_json::Value = serde_json::from_str(&raw)?;
                if [
                    "/context/shortcode",
                    "/gql_data/shortcode_media/shortcode",
                    "/gql_data/xdt_shortcode_media/shortcode",
                ]
                .iter()
                .all(|key| {
                    context
                        .pointer(key)
                        .and_then(|v| v.as_str())
                        .is_none_or(|s| s == post_id)
                }) {
                    return Ok(context);
                }
            }
        }

        if let Some(json_str) = Self::regex_extract(
            r#"window\.__additionalDataLoaded\('extra',\s*(\{.*?\})\s*\)"#,
            html,
        ) {
            let data: serde_json::Value = serde_json::from_str(&json_str)?;
            return Ok(data);
        }

        Err(anyhow!("Could not extract data from embed"))
    }

    pub fn parse_ytdlp_media_info(
        json: &serde_json::Value,
        post_id: &str,
    ) -> anyhow::Result<MediaInfo> {
        let mut info =
            crate::platforms::generic_ytdlp::GenericYtdlpDownloader::parse_video_info(json)?;

        if info.title.trim().is_empty() || info.title == "unknown" {
            info.title = format!("instagram_{}", post_id);
        }
        info.platform = "instagram".to_string();

        let post_url = format!("https://www.instagram.com/p/{}/", post_id);
        for q in &mut info.available_qualities {
            q.format = "ytdlp".to_string();
            q.url = post_url.clone();
        }

        Ok(info)
    }

    async fn fallback_ytdlp(&self, url: &str, post_id: &str) -> anyhow::Result<MediaInfo> {
        let ytdlp_path = crate::core::ytdlp::ensure_ytdlp().await?;
        let extra_flags = vec![
            "--referer".to_string(),
            "https://www.instagram.com/".to_string(),
        ];
        let json = crate::core::ytdlp::get_video_info(&ytdlp_path, url, &extra_flags).await?;
        Self::parse_ytdlp_media_info(&json, post_id)
    }

    fn extract_media_from_gql(data: &serde_json::Value) -> anyhow::Result<InstagramMedia> {
        let sidecar = data.get("edge_sidecar_to_children");

        if let Some(sidecar) = sidecar {
            if let Some(edges) = sidecar.get("edges").and_then(|v| v.as_array()) {
                let items: Vec<CarouselItem> = edges
                    .iter()
                    .map(|edge| {
                        let node = edge.get("node")?;
                        let is_video = node["is_video"] == true
                            || node["__typename"] == "GraphVideo"
                            || node["video_url"].is_string();

                        let url = if is_video {
                            node.get("video_url").and_then(|v| v.as_str())
                        } else {
                            node.get("display_url").and_then(|v| v.as_str())
                        }?;

                        if url.is_empty() {
                            return None;
                        }
                        Some(CarouselItem {
                            url: url.to_string(),
                            is_video,
                        })
                    })
                    .collect::<Option<_>>()
                    .ok_or(IncompleteCarousel)?;

                if !items.is_empty()
                    && sidecar["count"]
                        .as_u64()
                        .is_none_or(|n| n == items.len() as u64)
                {
                    return Ok(InstagramMedia::Carousel { items });
                }
            }
            return Err(IncompleteCarousel.into());
        }
        if data["__typename"] == "GraphSidecar" {
            return Err(IncompleteCarousel.into());
        }

        if let Some(video_url) = data.get("video_url").and_then(|v| v.as_str()) {
            return Ok(InstagramMedia::Single {
                url: video_url.to_string(),
                is_video: true,
            });
        }

        if data["is_video"] == true || data["__typename"] == "GraphVideo" {
            return Err(anyhow!("No media found in post"));
        }
        if let Some(display_url) = data.get("display_url").and_then(|v| v.as_str()) {
            return Ok(InstagramMedia::Single {
                url: display_url.to_string(),
                is_video: false,
            });
        }

        Err(anyhow!("No media found in post"))
    }

    /// Ordered paths used for both the actual downloads and CLI JSON.
    pub fn carousel_paths(info: &MediaInfo, opts: &DownloadOptions) -> Vec<std::path::PathBuf> {
        let stem = sanitize_filename::sanitize(&info.title);
        info.available_qualities
            .iter()
            .enumerate()
            .map(|(i, quality)| {
                opts.output_dir
                    .join(format!("{}_{}.{}", stem, i + 1, quality.format))
            })
            .collect()
    }

    fn instagram_headers() -> reqwest::header::HeaderMap {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::REFERER,
            "https://www.instagram.com/".parse().unwrap(),
        );
        headers.insert(
            reqwest::header::ORIGIN,
            "https://www.instagram.com".parse().unwrap(),
        );
        headers
    }

    fn post_url_from_title(title: &str) -> Option<String> {
        let post_id = title.strip_prefix("instagram_")?;
        if post_id.is_empty() {
            return None;
        }
        Some(format!("https://www.instagram.com/p/{}/", post_id))
    }

    fn resolve_fallback_post_url(info: &MediaInfo, opts: &DownloadOptions) -> Option<String> {
        if let Some(url) = Self::post_url_from_title(&info.title) {
            return Some(url);
        }
        if let Some(page_url) = opts.page_url.as_deref() {
            if Self::extract_post_id(page_url).is_some() {
                return Some(page_url.to_string());
            }
            if let Some(share_id) = Self::extract_share_id(page_url) {
                return Some(format!("https://www.instagram.com/share/{}/", share_id));
            }
        }
        None
    }

    fn is_html_block_error(err: &anyhow::Error) -> bool {
        let msg = err.to_string();
        msg.contains("HTML instead of media")
    }

    fn instagram_filename_template(template: Option<&str>) -> String {
        let default = crate::models::settings::default_filename_template();
        match template.map(str::trim) {
            None | Some("") => {
                crate::models::settings::LEGACY_DEFAULT_FILENAME_TEMPLATE.to_string()
            }
            Some(t) if t == default => {
                crate::models::settings::LEGACY_DEFAULT_FILENAME_TEMPLATE.to_string()
            }
            Some(t) => t.to_string(),
        }
    }

    async fn ytdlp_download_post(
        post_url: &str,
        opts: &DownloadOptions,
        progress: mpsc::Sender<ProgressUpdate>,
    ) -> anyhow::Result<DownloadResult> {
        let ytdlp_path = crate::core::ytdlp::ensure_ytdlp().await?;
        let template = Self::instagram_filename_template(opts.filename_template.as_deref());
        crate::core::ytdlp::download_video(
            &ytdlp_path,
            post_url,
            &opts.output_dir,
            None,
            progress,
            opts.download_mode.as_deref(),
            opts.format_id.as_deref(),
            Some(template.as_str()),
            opts.referer
                .as_deref()
                .or(Some("https://www.instagram.com/")),
            opts.cancel_token.clone(),
            None,
            opts.concurrent_fragments,
            false,
            &[],
            opts.audio_format.as_deref(),
        )
        .await
    }

    fn extract_media_from_embed(data: &serde_json::Value) -> anyhow::Result<InstagramMedia> {
        let media = data.get("gql_data").and_then(|g| {
            g.get("shortcode_media")
                .or_else(|| g.get("xdt_shortcode_media"))
        });
        // The embed can identify a cover even when the inner media has no type.
        match data.pointer("/context/type").and_then(|v| v.as_str()) {
            Some("GraphSidecar")
                if media.is_none_or(|m| m.get("edge_sidecar_to_children").is_none()) =>
            {
                return Err(IncompleteCarousel.into());
            }
            Some("GraphVideo")
                if media.unwrap_or(data)["video_url"]
                    .as_str()
                    .is_none_or(str::is_empty) =>
            {
                return Err(anyhow!("No video found in embed"));
            }
            _ => {}
        }
        if let Some(media) = media {
            return Self::extract_media_from_gql(media);
        }

        if let Some(video_url) = data.get("video_url").and_then(|v| v.as_str()) {
            return Ok(InstagramMedia::Single {
                url: video_url.to_string(),
                is_video: true,
            });
        }

        if let Some(display_url) = data
            .get("media")
            .and_then(|m| m.get("display_url"))
            .or_else(|| data.get("display_url"))
            .and_then(|v| v.as_str())
        {
            return Ok(InstagramMedia::Single {
                url: display_url.to_string(),
                is_video: false,
            });
        }

        Err(anyhow!("No media found in embed"))
    }
}

fn base64_url_encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

#[async_trait]
impl PlatformDownloader for InstagramDownloader {
    fn name(&self) -> &str {
        "instagram"
    }

    fn can_handle(&self, url: &str) -> bool {
        if let Ok(parsed) = url::Url::parse(url) {
            if let Some(host) = parsed.host_str() {
                let host = host.to_lowercase();
                return host == "instagram.com"
                    || host.ends_with(".instagram.com")
                    || host == "ddinstagram.com"
                    || host.ends_with(".ddinstagram.com");
            }
        }
        false
    }

    async fn get_media_info(&self, url: &str) -> anyhow::Result<MediaInfo> {
        if Self::is_story_url(url) {
            return Err(anyhow!(
                "Instagram Stories are not supported. Only public posts, reels and carousels."
            ));
        }

        let post_id = if let Some(share_id) = Self::extract_share_id(url) {
            let resolved = self.resolve_share_link(&share_id).await?;
            Self::extract_post_id(&resolved).ok_or_else(|| anyhow!("Could not extract post ID"))?
        } else {
            Self::extract_post_id(url).ok_or_else(|| anyhow!("Could not extract post ID"))?
        };

        let filename_base = format!("instagram_{}", post_id);

        // yt-dlp can return only the video entries in a mixed carousel.
        // Prefer a complete native post, but keep video format selection.
        let reel = Self::is_reel_url(url);
        let mut video_error = None;
        if reel {
            match self.fallback_ytdlp(url, &post_id).await {
                Ok(info) => return Ok(info),
                Err(error) => video_error = Some(error),
            }
        }
        let embed_result = self.request_embed(&post_id).await;
        let embedded = embed_result
            .as_ref()
            .ok()
            .map(Self::extract_media_from_embed);
        let media = match embedded {
            Some(Ok(media)) => media,
            Some(Err(error)) if error.is::<IncompleteCarousel>() => return Err(error),
            _ => match self
                .request_gql(&post_id)
                .await
                .and_then(|data| Self::extract_media_from_gql(&data))
            {
                Ok(media) => media,
                Err(error) if error.is::<IncompleteCarousel>() => return Err(error),
                Err(_) => {
                    return match video_error {
                        Some(error) => Err(error),
                        None => self.fallback_ytdlp(url, &post_id).await,
                    }
                }
            },
        };
        if !reel && matches!(media, InstagramMedia::Single { is_video: true, .. }) {
            if let Ok(info) = self.fallback_ytdlp(url, &post_id).await {
                return Ok(info);
            }
        }

        // A Reel's display_url alone is a cover. Preserve the video error.
        if let Some(error) = video_error {
            if matches!(
                media,
                InstagramMedia::Single {
                    is_video: false,
                    ..
                }
            ) {
                return Err(error);
            }
        }

        let author = embed_result
            .as_ref()
            .ok()
            .and_then(|d| {
                d.pointer("/owner/username")
                    .or_else(|| d.pointer("/user/username"))
                    .or_else(|| d.get("author_name"))
                    .and_then(|v| v.as_str())
            })
            .unwrap_or("")
            .to_string();

        match media {
            InstagramMedia::Single { url, is_video } => {
                let (media_type, format) = if is_video {
                    (MediaType::Video, "mp4")
                } else {
                    (MediaType::Photo, "jpg")
                };

                let thumbnail_url = Some(url.clone());

                Ok(MediaInfo {
                    title: filename_base,
                    author,
                    platform: "instagram".to_string(),
                    duration_seconds: None,
                    thumbnail_url,
                    available_qualities: vec![VideoQuality {
                        label: "original".to_string(),
                        width: 0,
                        height: 0,
                        url,
                        format: format.to_string(),
                    }],
                    media_type,
                    file_size_bytes: None,
                })
            }
            InstagramMedia::Carousel { items } => {
                let thumbnail_url = items.first().map(|it| it.url.clone());
                let qualities: Vec<VideoQuality> = items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| {
                        let format = if item.is_video { "mp4" } else { "jpg" };
                        VideoQuality {
                            label: format!("media_{}", i + 1),
                            width: 0,
                            height: 0,
                            url: item.url.clone(),
                            format: format.to_string(),
                        }
                    })
                    .collect();

                Ok(MediaInfo {
                    title: filename_base,
                    author,
                    platform: "instagram".to_string(),
                    duration_seconds: None,
                    thumbnail_url,
                    available_qualities: qualities,
                    media_type: MediaType::Carousel,
                    file_size_bytes: None,
                })
            }
        }
    }

    async fn download(
        &self,
        info: &MediaInfo,
        opts: &DownloadOptions,
        progress: mpsc::Sender<ProgressUpdate>,
    ) -> anyhow::Result<DownloadResult> {
        if info.available_qualities.iter().any(|q| q.format == "ytdlp") {
            let target_url = info
                .available_qualities
                .iter()
                .find(|q| q.format == "ytdlp")
                .map(|q| q.url.as_str())
                .or(opts.page_url.as_deref())
                .unwrap_or("");
            return Self::ytdlp_download_post(target_url, opts, progress).await;
        }

        let count = info.available_qualities.len();

        if count == 1 && info.media_type != MediaType::Carousel {
            let quality = info.available_qualities.first().unwrap();

            let filename = format!(
                "{}.{}",
                sanitize_filename::sanitize(&info.title),
                quality.format
            );
            let output = opts.output_dir.join(&filename);

            let mut hdr_map = Self::instagram_headers();
            crate::core::http_client::inject_ua_header(&mut hdr_map, opts.user_agent.as_deref());
            let headers = Some(hdr_map);

            match download_direct_with_headers(
                &self.client,
                &quality.url,
                &output,
                progress.clone(),
                headers,
                Some(&opts.cancel_token),
            )
            .await
            {
                Ok(bytes) => {
                    return Ok(DownloadResult {
                        file_path: output,
                        file_size_bytes: bytes,
                        duration_seconds: 0.0,
                        torrent_id: None,
                    });
                }
                Err(e) => {
                    if info.media_type == MediaType::Video && Self::is_html_block_error(&e) {
                        if let Some(post_url) = Self::resolve_fallback_post_url(info, opts) {
                            tracing::warn!(
                                "[instagram] direct CDN fetch returned HTML for {}; falling back to yt-dlp",
                                post_url
                            );
                            return Self::ytdlp_download_post(&post_url, opts, progress).await;
                        }
                    }
                    return Err(e);
                }
            }
        }

        let mut total_bytes = 0u64;
        let mut last_path = opts.output_dir.clone();

        let paths = Self::carousel_paths(info, opts);
        for (i, (quality, output)) in info.available_qualities.iter().zip(paths).enumerate() {
            // Report overall progress below. An undrained receiver would
            // block large files once the per-file progress channel fills.
            let (tx, rx) = mpsc::channel(1);
            drop(rx);

            let mut hdr_map = Self::instagram_headers();
            crate::core::http_client::inject_ua_header(&mut hdr_map, opts.user_agent.as_deref());
            let headers = Some(hdr_map);

            let bytes = download_direct_with_headers(
                &self.client,
                &quality.url,
                &output,
                tx,
                headers,
                Some(&opts.cancel_token),
            )
            .await?;
            total_bytes += bytes;
            last_path = output;
            let percent = ((i + 1) as f64 / count as f64) * 100.0;
            let _ = progress.send(ProgressUpdate::percent(percent)).await;
        }

        Ok(DownloadResult {
            file_path: last_path,
            file_size_bytes: total_bytes,
            duration_seconds: 0.0,
            torrent_id: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use tokio_util::sync::CancellationToken;

    #[test]
    fn story_requires_a_single_numeric_media_id() {
        let target = InstagramDownloader::story_target;
        assert_eq!(
            target("https://www.instagram.com/stories/00123/456/").unwrap(),
            Some(("00123".into(), "456".into()))
        );
        assert_eq!(
            target("https://www.instagram.com/stories/Alice.a/3811480328699137079/?x=1").unwrap(),
            Some(("alice.a".into(), "3811480328699137079".into()))
        );
        for path in [
            "stories",
            "stories/alice/",
            "stories/alice/0",
            "stories/alice/bad",
            "stories/alice/1/2",
            "stories/highlights/7",
            "stories//7",
        ] {
            assert!(target(&format!("https://www.instagram.com/{path}")).is_err());
        }
        let url = "https://www.instagram.com/alice/p/ABc_1-/";
        assert!(target(url).unwrap().is_none());
        assert_eq!(
            InstagramDownloader::extract_post_id(url).as_deref(),
            Some("ABc_1-")
        );
    }

    #[test]
    fn simple_photo_matches_post_id_and_skips_avatar_and_video_covers() {
        let html = r#"<div data-media-type="GraphImage" data-media-id="123">
          <img src="https://example.org/avatar.jpg">
          <img class="EmbeddedMediaImage" alt="Photo" src="https://scontent.cdninstagram.com/photo.jpg?a=1&amp;b=2">
          </div><script>["init",[],[{"contextJSON":null}]],[]</script>"#;
        let data = InstagramDownloader::parse_embed(html, "B7").unwrap();
        let media = InstagramDownloader::extract_media_from_embed(&data).unwrap();
        assert!(
            matches!(media, InstagramMedia::Single { url, is_video: false }
            if url == "https://scontent.cdninstagram.com/photo.jpg?a=1&b=2")
        );
        assert!(InstagramDownloader::parse_embed(html, "B8").is_err());
        for other in ["GraphVideo", "GraphSidecar"] {
            assert!(
                InstagramDownloader::parse_embed(&html.replace("GraphImage", other), "B7").is_err()
            );
        }
        assert!(InstagramDownloader::parse_embed(
            &html.replace("cdninstagram.com", "example.org"),
            "B7"
        )
        .is_err());
    }

    #[test]
    fn embed_context_rejects_video_and_sidecar_covers_without_inner_type() {
        for kind in ["GraphVideo", "GraphSidecar"] {
            let mut data = serde_json::json!({
                "context": {"type": kind},
                "display_url": "cover.jpg"
            });
            for key in [None, Some("shortcode_media"), Some("xdt_shortcode_media")] {
                if let Some(key) = key {
                    data["gql_data"] = serde_json::json!({(key): {"display_url": "cover.jpg"}});
                }
                let result = InstagramDownloader::extract_media_from_embed(&data);
                assert!(
                    matches!(result, Err(e) if e.is::<IncompleteCarousel>() == (kind == "GraphSidecar"))
                );
            }
        }
    }

    #[test]
    fn rich_embed_preserves_mixed_carousel_order_and_ignores_cover() {
        let context = serde_json::json!({
            "context": {"type": "GraphSidecar", "shortcode": "B7"},
            "gql_data": {"shortcode_media": {
                "display_url": "cover.jpg",
                "edge_sidecar_to_children": {"edges": [
                    {"node":{"is_video":false,"display_url":"1.jpg"}},
                    {"node":{"is_video":true,"display_url":"poster.jpg","video_url":"2.mp4"}},
                    {"node":{"is_video":false,"display_url":"3.jpg"}}
                ]}
            }}
        });
        let init = serde_json::json!({"contextJSON":context.to_string()});
        let html = format!(r#"[["PolarisEmbedSimple","init",[],[{init}]],["other"]]"#);
        let data = InstagramDownloader::parse_embed(&html, "B7").unwrap();
        let InstagramMedia::Carousel { items } =
            InstagramDownloader::extract_media_from_embed(&data).unwrap()
        else {
            panic!("expected a carousel")
        };
        assert_eq!(
            items
                .iter()
                .map(|i| (i.url.as_str(), i.is_video))
                .collect::<Vec<_>>(),
            [("1.jpg", false), ("2.mp4", true), ("3.jpg", false)]
        );
        assert!(InstagramDownloader::parse_embed(&html, "other").is_err());
    }

    #[test]
    fn incomplete_sidecar_does_not_return_a_cover_or_partial_album() {
        let invalid = serde_json::json!({
            "display_url": "cover.jpg",
            "edge_sidecar_to_children": {"edges": [
                {"node":{"display_url":"1.jpg"}},
                {"node":{"is_video":true,"display_url":"poster.jpg"}}
            ]}
        });
        let truncated = serde_json::json!({"edge_sidecar_to_children": {
            "count":2, "edges":[{"node":{"display_url":"1.jpg"}}]
        }});
        for data in [invalid, truncated] {
            let result = InstagramDownloader::extract_media_from_gql(&data);
            assert!(matches!(result, Err(e) if e.is::<IncompleteCarousel>()));
        }
    }

    fn make_opts(page_url: Option<&str>) -> DownloadOptions {
        DownloadOptions {
            quality: None,
            output_dir: PathBuf::from("."),
            filename_template: None,
            download_subtitles: false,
            include_auto_subtitles: false,
            download_mode: None,
            audio_format: None,
            format_id: None,
            referer: None,
            extra_headers: None,
            page_url: page_url.map(String::from),
            user_agent: None,
            cancel_token: CancellationToken::new(),
            concurrent_fragments: 1,
            ytdlp_path: None,
            torrent_listen_port: None,
            torrent_id_slot: None,
            custom_ytdlp_args: None,
            torrent_files: None,
            torrent_auto_trackers: false,
            torrent_upnp: false,
        }
    }

    fn make_info(title: &str) -> MediaInfo {
        MediaInfo {
            title: title.to_string(),
            author: String::new(),
            platform: "instagram".to_string(),
            duration_seconds: None,
            thumbnail_url: None,
            available_qualities: vec![],
            media_type: MediaType::Video,
            file_size_bytes: None,
        }
    }

    #[test]
    fn instagram_filename_template_includes_id_for_default() {
        let expected = crate::models::settings::LEGACY_DEFAULT_FILENAME_TEMPLATE;
        assert_eq!(
            InstagramDownloader::instagram_filename_template(None),
            expected
        );
        assert_eq!(
            InstagramDownloader::instagram_filename_template(Some(
                &crate::models::settings::default_filename_template()
            )),
            expected
        );
        assert_eq!(
            InstagramDownloader::instagram_filename_template(Some("%(uploader)s-%(id)s.%(ext)s")),
            "%(uploader)s-%(id)s.%(ext)s"
        );
    }

    #[test]
    fn is_reel_url_accepts_reel_paths() {
        assert!(InstagramDownloader::is_reel_url(
            "https://www.instagram.com/reel/Dbi_MeVOphM/"
        ));
        assert!(InstagramDownloader::is_reel_url(
            "https://www.instagram.com/reels/Dbi_MeVOphM/"
        ));
    }

    #[test]
    fn is_reel_url_rejects_regular_posts() {
        assert!(!InstagramDownloader::is_reel_url(
            "https://www.instagram.com/p/Dbi_MeVOphM/"
        ));
    }

    #[test]
    fn is_reel_url_handles_case_insensitive_paths() {
        assert!(InstagramDownloader::is_reel_url(
            "https://www.instagram.com/REEL/Dbi_MeVOphM/"
        ));
    }

    #[test]
    fn post_url_from_title_accepts_prefixed_title() {
        assert_eq!(
            InstagramDownloader::post_url_from_title("instagram_ABC123"),
            Some("https://www.instagram.com/p/ABC123/".to_string())
        );
    }

    #[test]
    fn post_url_from_title_rejects_yt_dlp_default_title() {
        assert_eq!(
            InstagramDownloader::post_url_from_title("Video by savadgee"),
            None
        );
    }

    #[test]
    fn post_url_from_title_rejects_empty_post_id() {
        assert_eq!(InstagramDownloader::post_url_from_title("instagram_"), None);
    }

    #[test]
    fn resolve_fallback_prefers_title_prefix() {
        let info = make_info("instagram_ABC123");
        let opts = make_opts(Some("https://www.instagram.com/p/XYZ999/"));
        assert_eq!(
            InstagramDownloader::resolve_fallback_post_url(&info, &opts),
            Some("https://www.instagram.com/p/ABC123/".to_string())
        );
    }

    #[test]
    fn resolve_fallback_uses_page_url_for_yt_dlp_titles() {
        let info = make_info("Video by savadgee");
        let opts = make_opts(Some("https://www.instagram.com/reel/XYZ999/"));
        assert_eq!(
            InstagramDownloader::resolve_fallback_post_url(&info, &opts),
            Some("https://www.instagram.com/reel/XYZ999/".to_string())
        );
    }

    #[test]
    fn resolve_fallback_uses_page_url_share_link() {
        let info = make_info("Video by savadgee");
        let opts = make_opts(Some("https://www.instagram.com/share/ABCxyz/"));
        assert_eq!(
            InstagramDownloader::resolve_fallback_post_url(&info, &opts),
            Some("https://www.instagram.com/share/ABCxyz/".to_string())
        );
    }

    #[test]
    fn resolve_fallback_returns_none_when_page_url_not_instagram() {
        let info = make_info("Video by savadgee");
        let opts = make_opts(Some("https://example.com/foo"));
        assert_eq!(
            InstagramDownloader::resolve_fallback_post_url(&info, &opts),
            None
        );
    }

    #[test]
    fn resolve_fallback_returns_none_when_no_sources_available() {
        let info = make_info("Video by savadgee");
        let opts = make_opts(None);
        assert_eq!(
            InstagramDownloader::resolve_fallback_post_url(&info, &opts),
            None
        );
    }

    #[test]
    fn is_html_block_error_matches_direct_downloader_message() {
        let err = anyhow!("Server returned HTML instead of media — URL may have expired");
        assert!(InstagramDownloader::is_html_block_error(&err));
    }

    #[test]
    fn is_html_block_error_rejects_unrelated_error() {
        let err = anyhow!("HTTP 404 downloading url");
        assert!(!InstagramDownloader::is_html_block_error(&err));
    }

    #[test]
    fn parse_ytdlp_media_info_preserves_rich_title_and_thumbnail() {
        let json = serde_json::json!({
            "title": "Lisa performing Swalla live in concert",
            "uploader": "lalalalisa_m",
            "thumbnail": "https://scontent.cdninstagram.com/swalla.jpg",
            "duration": 45.0,
            "webpage_url": "https://www.instagram.com/reel/Dfjdjncqs9Z/",
            "extractor_key": "Instagram",
            "formats": [
                {
                    "format_id": "0",
                    "height": 1080,
                    "width": 1080,
                    "vcodec": "h264"
                }
            ]
        });

        let info = InstagramDownloader::parse_ytdlp_media_info(&json, "Dfjdjncqs9Z")
            .expect("parse should succeed");
        assert_eq!(info.title, "Lisa performing Swalla live in concert");
        assert_eq!(info.author, "lalalalisa_m");
        assert_eq!(info.platform, "instagram");
        assert_eq!(
            info.thumbnail_url.as_deref(),
            Some("https://scontent.cdninstagram.com/swalla.jpg")
        );
        assert_eq!(info.available_qualities[0].format, "ytdlp");
        assert_eq!(
            info.available_qualities[0].url,
            "https://www.instagram.com/p/Dfjdjncqs9Z/"
        );
    }

    #[test]
    fn parse_ytdlp_media_info_falls_back_to_post_id_when_title_unknown() {
        let json = serde_json::json!({
            "title": "unknown",
            "uploader": "lalalalisa_m",
            "thumbnail": "https://scontent.cdninstagram.com/swalla.jpg",
            "extractor_key": "Instagram"
        });

        let info = InstagramDownloader::parse_ytdlp_media_info(&json, "Dfjdjncqs9Z")
            .expect("parse should succeed");
        assert_eq!(info.title, "instagram_Dfjdjncqs9Z");
    }
}
