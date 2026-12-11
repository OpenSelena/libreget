use super::{ExtractContext, ExtractReport};
use crate::http::{load_cookies_from_path, sleep_jitter, NamiHttpClient, RequestConfig};
use crate::{next_random_u64, MediaItem, MediaType, Platform, SubDir};
use anyhow::{anyhow, Result};
use regex::Regex;
use reqwest::Method;
use std::collections::HashSet;
use std::sync::OnceLock;
use url::{form_urlencoded, Url};

pub const IG_APP_ID: &str = "936619743392459";
pub const IG_TIMELINE_QUERY_HASH: &str = "69cba40317214236af40e7efa697781d";

pub const DOC_POSTS_TAB: &str = "39229011733413759";
pub const DOC_REELS_TAB: &str = "28989741540630190";
pub const DOC_HIGHLIGHTS_TRAY: &str = "38168009559465141";
pub const DOC_STORIES_GALLERY: &str = "28262315486766731";

#[derive(Debug, Clone, Default)]
struct WebTokens {
    lsd: Option<String>,
    fb_dtsg: Option<String>,
    csrf_token: Option<String>,
    user_id: Option<String>,
}

fn is_explicit_auth_error(msg: &str) -> bool {
    msg.contains("401")
        || msg.contains("403")
        || msg.contains("login_required")
        || msg.contains("checkpoint_required")
        || msg.contains("not-logged-in")
}

fn ig_auth_error_msg(kind: &str) -> String {
    format!("Instagram {kind} require an active authenticated session.")
}

fn json_i64(val: Option<&serde_json::Value>) -> Option<i64> {
    let v = val?;
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|u| i64::try_from(u).ok()))
}

fn json_u32(val: Option<&serde_json::Value>) -> Option<u32> {
    val?.as_u64().and_then(|u| u32::try_from(u).ok())
}

fn str_field<'a>(node: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    node.get(key)
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
}

fn any_id_string(node: &serde_json::Value) -> String {
    for key in ["shortcode", "id", "pk"] {
        if let Some(v) = node.get(key) {
            if let Some(s) = v.as_str().filter(|s| !s.is_empty()) {
                return s.to_string();
            }
            if let Some(n) = v.as_i64() {
                return n.to_string();
            }
        }
    }
    "0".to_string()
}

fn extract_caption(node: &serde_json::Value) -> Option<String> {
    node.get("edge_media_to_caption")
        .and_then(|c| c.get("edges"))
        .and_then(|e| e.as_array())
        .and_then(|e| e.first())
        .and_then(|e| e.get("node"))
        .and_then(|n| n.get("text"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .or_else(|| {
            node.get("caption")
                .and_then(|c| c.get("text").or(Some(c)))
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
        })
}

pub fn parse_ig_node_to_media_items(node: &serde_json::Value, username: &str) -> Vec<MediaItem> {
    let base_id = any_id_string(node);
    let date = json_i64(
        node.get("taken_at_timestamp")
            .or_else(|| node.get("taken_at")),
    );
    let date_prefix = date.map(|d| format!("{d}_")).unwrap_or_default();
    let caption = extract_caption(node);

    let children: Vec<&serde_json::Value> = node
        .get("edge_sidecar_to_children")
        .and_then(|s| s.get("edges"))
        .and_then(|e| e.as_array())
        .map(|arr| arr.iter().filter_map(|e| e.get("node")).collect())
        .or_else(|| {
            node.get("carousel_media")
                .and_then(|c| c.as_array())
                .map(|arr| arr.iter().collect())
        })
        .unwrap_or_default();

    if !children.is_empty() {
        let total = children.len() as u32;
        let mut out = Vec::new();
        for (idx, child) in children.into_iter().enumerate() {
            let sub_idx = (idx + 1) as u32;
            for mut item in parse_ig_node_to_media_items(child, username) {
                item.id = format!("{base_id}_{sub_idx}");
                item.filename = format!("{username}_{date_prefix}{base_id}_{sub_idx}");
                item.author = Some(username.to_string());
                item.platform = Some(Platform::Instagram);
                if item.caption.is_none() {
                    item.caption = caption.clone();
                }
                item.carousel_id = Some(base_id.clone());
                item.carousel_index = Some(sub_idx);
                item.carousel_total = Some(total);
                out.push(item);
            }
        }
        return out;
    }

    let video_versions = node.get("video_versions").and_then(|v| v.as_array());
    let is_video = node
        .get("is_video")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || str_field(node, "video_url").is_some()
        || video_versions.is_some_and(|v| !v.is_empty());

    let dims = node.get("dimensions");
    if is_video {
        let first_ver = video_versions.and_then(|v| v.first());
        let video_url =
            str_field(node, "video_url").or_else(|| first_ver.and_then(|v| str_field(v, "url")));
        if let Some(url) = video_url {
            return vec![MediaItem {
                id: base_id.clone(),
                url: url.to_string(),
                filename: format!("{username}_{date_prefix}{base_id}"),
                extension: "mp4".to_string(),
                media_type: MediaType::Video,
                caption,
                date,
                width: json_u32(
                    first_ver
                        .and_then(|v| v.get("width"))
                        .or_else(|| dims.and_then(|d| d.get("width"))),
                ),
                height: json_u32(
                    first_ver
                        .and_then(|v| v.get("height"))
                        .or_else(|| dims.and_then(|d| d.get("height"))),
                ),
                thumbnail_url: str_field(node, "display_url").map(ToString::to_string),
                author: Some(username.to_string()),
                platform: Some(Platform::Instagram),
                carousel_id: None,
                carousel_index: None,
                carousel_total: None,
                metadata: None,
            }];
        }
    }

    let cand = node
        .get("image_versions2")
        .and_then(|i| i.get("candidates"))
        .and_then(|c| c.as_array())
        .and_then(|c| c.first());
    let photo_url = cand
        .and_then(|c| str_field(c, "url"))
        .or_else(|| str_field(node, "display_url"));
    let Some(url) = photo_url else {
        return Vec::new();
    };
    vec![MediaItem {
        id: base_id.clone(),
        url: url.to_string(),
        filename: format!("{username}_{date_prefix}{base_id}"),
        extension: "jpg".to_string(),
        media_type: MediaType::Photo,
        caption,
        date,
        width: json_u32(
            cand.and_then(|c| c.get("width"))
                .or_else(|| dims.and_then(|d| d.get("width"))),
        ),
        height: json_u32(
            cand.and_then(|c| c.get("height"))
                .or_else(|| dims.and_then(|d| d.get("height"))),
        ),
        thumbnail_url: None,
        author: Some(username.to_string()),
        platform: Some(Platform::Instagram),
        carousel_id: None,
        carousel_index: None,
        carousel_total: None,
        metadata: None,
    }]
}

pub fn parse_reel_item_to_media_item(
    item: &serde_json::Value,
    username: &str,
) -> Option<MediaItem> {
    let id = any_id_string(item);
    let date = json_i64(item.get("taken_at").or_else(|| item.get("created_at")));
    let date_prefix = date.map(|d| format!("{d}_")).unwrap_or_default();
    let caption = extract_caption(item);
    let video_versions = item.get("video_versions").and_then(|v| v.as_array());
    let is_video = item.get("media_type").and_then(|v| v.as_i64()) == Some(2)
        || video_versions.is_some_and(|v| !v.is_empty());

    if is_video {
        let first_ver = video_versions.and_then(|v| v.first())?;
        let video_url = str_field(first_ver, "url")?;
        return Some(MediaItem {
            id: id.clone(),
            url: video_url.to_string(),
            filename: format!("{username}_{date_prefix}{id}"),
            extension: "mp4".to_string(),
            media_type: MediaType::Video,
            caption,
            date,
            width: json_u32(
                first_ver
                    .get("width")
                    .or_else(|| item.get("original_width")),
            ),
            height: json_u32(
                first_ver
                    .get("height")
                    .or_else(|| item.get("original_height")),
            ),
            thumbnail_url: item
                .get("image_versions2")
                .and_then(|i| i.get("candidates"))
                .and_then(|c| c.as_array())
                .and_then(|c| c.first())
                .and_then(|c| str_field(c, "url"))
                .map(ToString::to_string),
            author: Some(username.to_string()),
            platform: Some(Platform::Instagram),
            carousel_id: None,
            carousel_index: None,
            carousel_total: None,
            metadata: None,
        });
    }

    let cand = item
        .get("image_versions2")
        .and_then(|i| i.get("candidates"))
        .and_then(|c| c.as_array())
        .and_then(|c| c.first())?;
    let photo_url = str_field(cand, "url")?;
    Some(MediaItem {
        id: id.clone(),
        url: photo_url.to_string(),
        filename: format!("{username}_{date_prefix}{id}"),
        extension: "jpg".to_string(),
        media_type: MediaType::Photo,
        caption,
        date,
        width: json_u32(cand.get("width").or_else(|| item.get("original_width"))),
        height: json_u32(cand.get("height").or_else(|| item.get("original_height"))),
        thumbnail_url: None,
        author: Some(username.to_string()),
        platform: Some(Platform::Instagram),
        carousel_id: None,
        carousel_index: None,
        carousel_total: None,
        metadata: None,
    })
}

fn relay_graphql_body_and_headers(
    friendly_name: &str,
    doc_id: &str,
    variables: &str,
    referer: &str,
    tokens: &WebTokens,
) -> (String, Vec<(String, String)>) {
    let mut ser = form_urlencoded::Serializer::new(String::new());
    ser.append_pair("av", "17841415137994167");
    ser.append_pair("__d", "www");
    ser.append_pair("__user", "0");
    ser.append_pair("__a", "1");
    ser.append_pair("__req", "0");
    ser.append_pair("__hs", "20731.HYP:instagram_web_pkg.2.1...0");
    ser.append_pair("dpr", "1");
    ser.append_pair("__ccg", "EXCELLENT");
    ser.append_pair("__rev", "1049285836");
    ser.append_pair("__hsi", "7693193318680449885");
    ser.append_pair("__comet_req", "7");
    ser.append_pair("jazoest", "26461");
    ser.append_pair("fb_api_caller_class", "RelayModern");
    ser.append_pair("fb_api_req_friendly_name", friendly_name);
    ser.append_pair("server_timestamps", "true");
    ser.append_pair("variables", variables);
    ser.append_pair("doc_id", doc_id);
    if let Some(ref fb_dtsg) = tokens.fb_dtsg {
        ser.append_pair("fb_dtsg", fb_dtsg);
    }
    if let Some(ref lsd) = tokens.lsd {
        ser.append_pair("lsd", lsd);
    }
    let body = ser.finish();

    let mut headers = vec![
        ("Accept".into(), "*/*".into()),
        (
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        ),
        ("X-IG-App-ID".into(), IG_APP_ID.into()),
        ("X-IG-Max-Touch-Points".into(), "0".into()),
        ("X-FB-Friendly-Name".into(), friendly_name.into()),
        ("Referer".into(), referer.into()),
        ("Origin".into(), "https://www.instagram.com".into()),
        ("X-ASBD-ID".into(), "359341".into()),
        ("Sec-Fetch-Dest".into(), "empty".into()),
        ("Sec-Fetch-Mode".into(), "cors".into()),
        ("Sec-Fetch-Site".into(), "same-origin".into()),
    ];
    if let Some(ref csrf) = tokens.csrf_token {
        headers.push(("X-CSRFToken".into(), csrf.clone()));
    }
    if let Some(ref lsd) = tokens.lsd {
        headers.push(("X-FB-LSD".into(), lsd.clone()));
    }
    (body, headers)
}

fn eqmc_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"id="__eqmc"[^>]*>([^<]+)</script>"#).unwrap())
}

fn lsd_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""lsd":"([^"]+)""#).unwrap())
}

fn lsd_alt_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""LSD",\[\],\{"token":"([^"]+)""#).unwrap())
}

fn dtsg_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""dtsg":\{"token":"([^"]+)""#).unwrap())
}

fn user_id_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""(?:profile_id|user_id)":"([^"]+)""#).unwrap())
}

fn is_mobile_ua(ua: &str) -> bool {
    let lower = ua.to_ascii_lowercase();
    lower.contains("android")
        || lower.contains("iphone")
        || lower.contains("ipad")
        || lower.contains("; wv")
        || lower.contains("mobile")
}

fn effective_ig_web_user_agent(ua: Option<&str>) -> Option<&str> {
    ua.map(str::trim)
        .filter(|u| !u.is_empty() && !is_mobile_ua(u))
}

struct LazyWebTokens<'a> {
    http: &'a NamiHttpClient,
    username: &'a str,
    ctx: &'a ExtractContext<'a>,
    loaded: Option<WebTokens>,
}

impl<'a> LazyWebTokens<'a> {
    fn new(http: &'a NamiHttpClient, username: &'a str, ctx: &'a ExtractContext<'a>) -> Self {
        Self {
            http,
            username,
            ctx,
            loaded: None,
        }
    }

    async fn get(&mut self) -> &WebTokens {
        if self.loaded.is_none() {
            self.loaded = Some(fetch_web_tokens(self.http, self.username, self.ctx).await);
        }
        self.loaded.as_ref().expect("web tokens initialized")
    }
}

async fn fetch_web_tokens(
    http: &NamiHttpClient,
    username: &str,
    ctx: &ExtractContext<'_>,
) -> WebTokens {
    let mut tokens = WebTokens::default();
    if let Some(cp) = ctx.cookie_path {
        let cookies = load_cookies_from_path(cp, Some("instagram.com")).await;
        tokens.csrf_token = cookies.get("csrftoken").cloned();
    }
    if tokens.csrf_token.is_none() {
        tokens.csrf_token = Some(format!(
            "{:016x}{:016x}",
            next_random_u64(),
            next_random_u64()
        ));
    }

    let url = format!("https://www.instagram.com/{username}/");
    let Ok(html) = http
        .fetch_text(
            &url,
            RequestConfig {
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("instagram.com"),
                retries: 0,
                timeout_ms: 4500,
                headers: vec![(
                    "Accept",
                    "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
                )],
                ..Default::default()
            },
            ctx.cancel,
        )
        .await
    else {
        return tokens;
    };
    if ctx.cancel.is_cancelled() {
        return tokens;
    }

    if let Some(caps) = eqmc_re().captures(&html) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(caps.get(1).unwrap().as_str()) {
            tokens.lsd = v.get("l").and_then(|s| s.as_str()).map(ToString::to_string);
            tokens.fb_dtsg = v.get("f").and_then(|s| s.as_str()).map(ToString::to_string);
        }
    }
    if tokens.lsd.is_none() {
        tokens.lsd = lsd_re()
            .captures(&html)
            .or_else(|| lsd_alt_re().captures(&html))
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string());
    }
    if tokens.fb_dtsg.is_none() {
        tokens.fb_dtsg = dtsg_re()
            .captures(&html)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string());
    }
    tokens.user_id = user_id_re()
        .captures(&html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string());
    tokens
}

async fn fetch_user_profile(
    http: &NamiHttpClient,
    username: &str,
    ctx: &ExtractContext<'_>,
) -> Result<serde_json::Value> {
    let url = Url::parse_with_params(
        "https://www.instagram.com/api/v1/users/web_profile_info/",
        &[("username", username)],
    )?;
    let referer = format!("https://www.instagram.com/{username}/");
    let res = http
        .fetch_json(
            url.as_str(),
            RequestConfig {
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("instagram.com"),
                retries: 0,
                timeout_ms: 3500,
                dyn_headers: vec![
                    ("X-IG-App-ID".into(), IG_APP_ID.into()),
                    ("Referer".into(), referer),
                ],
                ..Default::default()
            },
            ctx.cancel,
        )
        .await?;

    let Some(user) = res.get("data").and_then(|d| d.get("user")).cloned() else {
        return Err(anyhow!(
            "Instagram user not found or private profile: {username}"
        ));
    };

    if user
        .get("is_private")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
    {
        let is_following = user
            .get("friendship_status")
            .and_then(|f| f.get("following"))
            .and_then(|v| v.as_bool())
            .or_else(|| user.get("followed_by_viewer").and_then(|v| v.as_bool()))
            .unwrap_or(false);
        if !is_following {
            return Err(anyhow!(
                "Instagram profile @{username} is private. Sign in to Instagram in Accounts to download."
            ));
        }
    }
    Ok(user)
}

#[derive(Default)]
struct PageResult {
    edges: Vec<serde_json::Value>,
    has_next_page: bool,
    next_cursor: Option<String>,
    user_id: Option<String>,
}

fn resolve_owner_id_from_edges(edges: &[serde_json::Value]) -> Option<String> {
    for edge in edges {
        let Some(node) = edge.get("node") else {
            continue;
        };
        if let Some(owner) = node.get("owner_id") {
            let candidate = if let Some(obj) = owner.as_object() {
                obj.get("pk").or_else(|| obj.get("id")).and_then(|v| {
                    v.as_str()
                        .map(ToString::to_string)
                        .or_else(|| v.as_i64().map(|n| n.to_string()))
                })
            } else {
                owner
                    .as_str()
                    .map(ToString::to_string)
                    .or_else(|| owner.as_i64().map(|n| n.to_string()))
            };
            if let Some(c) = candidate.filter(|s| !s.is_empty() && s != "[object Object]") {
                return Some(c);
            }
        }
        if let Some(id_str) = node.get("id").and_then(|v| v.as_str()) {
            if let Some((_, suffix)) = id_str.split_once('_') {
                if !suffix.is_empty() && suffix != "[object Object]" {
                    return Some(suffix.to_string());
                }
            }
        }
    }
    None
}

async fn fetch_posts_tab_graphql(
    http: &NamiHttpClient,
    username: &str,
    cursor: Option<&str>,
    tokens: &WebTokens,
    ctx: &ExtractContext<'_>,
) -> Result<PageResult> {
    let vars = serde_json::json!({
        "after": cursor,
        "before": serde_json::Value::Null,
        "data": {
            "count": 12,
            "include_reel_media_seen_timestamp": true,
            "include_relationship_info": true,
            "latest_besties_reel_media": true,
            "latest_reel_media": true,
        },
        "first": 12,
        "include_multi_captions": true,
        "last": serde_json::Value::Null,
        "username": username,
        "__relay_internal__pv__PolarisMultiCaptionCarouselEnabledrelayprovider": true,
        "__relay_internal__pv__PolarisShortDramaEnabledrelayprovider": true,
        "__relay_internal__pv__PolarisThreadsStyleCommentsEnabledrelayprovider": false,
        "__relay_internal__pv__PolarisReelsRecoDebugOverlayEnabledrelayprovider": false,
    })
    .to_string();

    let referer = format!("https://www.instagram.com/{username}/");
    let (body, headers) = relay_graphql_body_and_headers(
        "PolarisProfilePostsTabContentQuery_connection",
        DOC_POSTS_TAB,
        &vars,
        &referer,
        tokens,
    );

    let res = http
        .fetch_json(
            "https://www.instagram.com/graphql/query",
            RequestConfig {
                method: Method::POST,
                body: Some(body),
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("instagram.com"),
                retries: 0,
                timeout_ms: 5000,
                dyn_headers: headers,
                ..Default::default()
            },
            ctx.cancel,
        )
        .await?;

    let conn = res.get("data").and_then(|d| {
        d.get("xdt_api__v1__feed__user_timeline_graphql_connection")
            .or_else(|| {
                d.get("user")
                    .and_then(|u| u.get("edge_owner_to_timeline_media"))
            })
    });

    if let Some(c) = conn {
        if let Some(edges) = c.get("edges").and_then(|e| e.as_array()) {
            if !edges.is_empty() {
                let page_info = c.get("page_info");
                return Ok(PageResult {
                    user_id: resolve_owner_id_from_edges(edges),
                    edges: edges.clone(),
                    has_next_page: page_info
                        .and_then(|p| p.get("has_next_page"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    next_cursor: page_info
                        .and_then(|p| p.get("end_cursor"))
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string),
                });
            }
        }
    }

    if let Some(errors) = res.get("errors").and_then(|e| e.as_array()) {
        if !errors.is_empty() {
            return Err(anyhow!("Instagram GraphQL query error"));
        }
    }
    Ok(PageResult::default())
}

async fn fetch_next_posts_page(
    http: &NamiHttpClient,
    user_id: &str,
    username: &str,
    cursor: &str,
    tokens: &WebTokens,
    ctx: &ExtractContext<'_>,
) -> PageResult {
    if let Ok(page) = fetch_posts_tab_graphql(http, username, Some(cursor), tokens, ctx).await {
        if !page.edges.is_empty() {
            return page;
        }
    }
    if ctx.cancel.is_cancelled() {
        return PageResult::default();
    }

    if !user_id.is_empty() {
        let vars = serde_json::json!({ "id": user_id, "first": 12, "after": cursor }).to_string();
        if let Ok(url) = Url::parse_with_params(
            "https://www.instagram.com/graphql/query/",
            &[("query_hash", IG_TIMELINE_QUERY_HASH), ("variables", &vars)],
        ) {
            let mut hdrs = vec![
                ("X-IG-App-ID".into(), IG_APP_ID.into()),
                (
                    "Referer".into(),
                    format!("https://www.instagram.com/{username}/"),
                ),
            ];
            if let Some(ref csrf) = tokens.csrf_token {
                hdrs.push(("X-CSRFToken".into(), csrf.clone()));
            }
            if let Ok(res) = http
                .fetch_json(
                    url.as_str(),
                    RequestConfig {
                        cookie_path: ctx.cookie_path,
                        cookie_domain: Some("instagram.com"),
                        retries: 0,
                        timeout_ms: 5000,
                        dyn_headers: hdrs,
                        ..Default::default()
                    },
                    ctx.cancel,
                )
                .await
            {
                if let Some(data) = res
                    .get("data")
                    .and_then(|d| d.get("user"))
                    .and_then(|u| u.get("edge_owner_to_timeline_media"))
                {
                    if let Some(edges) = data.get("edges").and_then(|e| e.as_array()) {
                        if !edges.is_empty() {
                            return PageResult {
                                edges: edges.clone(),
                                has_next_page: data
                                    .get("page_info")
                                    .and_then(|p| p.get("has_next_page"))
                                    .and_then(|v| v.as_bool())
                                    .unwrap_or(false),
                                next_cursor: data
                                    .get("page_info")
                                    .and_then(|p| p.get("end_cursor"))
                                    .and_then(|v| v.as_str())
                                    .map(ToString::to_string),
                                user_id: None,
                            };
                        }
                    }
                }
            }
        }
        if ctx.cancel.is_cancelled() {
            return PageResult::default();
        }

        if let Ok(rest_url) = Url::parse_with_params(
            &format!("https://www.instagram.com/api/v1/feed/user/{user_id}/"),
            &[("count", "12"), ("max_id", cursor)],
        ) {
            let mut hdrs = vec![
                ("X-IG-App-ID".into(), IG_APP_ID.into()),
                (
                    "Referer".into(),
                    format!("https://www.instagram.com/{username}/"),
                ),
            ];
            if let Some(ref csrf) = tokens.csrf_token {
                hdrs.push(("X-CSRFToken".into(), csrf.clone()));
            }
            if let Ok(res) = http
                .fetch_json(
                    rest_url.as_str(),
                    RequestConfig {
                        cookie_path: ctx.cookie_path,
                        cookie_domain: Some("instagram.com"),
                        retries: 0,
                        timeout_ms: 5000,
                        dyn_headers: hdrs,
                        ..Default::default()
                    },
                    ctx.cancel,
                )
                .await
            {
                if let Some(items) = res.get("items").and_then(|i| i.as_array()) {
                    if !items.is_empty() {
                        let edges = items
                            .iter()
                            .map(|item| serde_json::json!({ "node": item }))
                            .collect();
                        return PageResult {
                            edges,
                            has_next_page: res
                                .get("more_available")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false),
                            next_cursor: res.get("next_max_id").and_then(|v| {
                                v.as_str()
                                    .map(ToString::to_string)
                                    .or_else(|| v.as_i64().map(|n| n.to_string()))
                            }),
                            user_id: None,
                        };
                    }
                }
            }
        }
    }

    PageResult::default()
}

async fn fetch_next_reels_page(
    http: &NamiHttpClient,
    user_id: &str,
    cursor: &str,
    ctx: &ExtractContext<'_>,
) -> PageResult {
    let vars = serde_json::json!({
        "after": cursor,
        "first": 12,
        "id": user_id,
        "data": {
            "include_feed_video": true,
            "page_size": 12,
            "target_user_id": user_id,
        }
    })
    .to_string();
    let body = {
        let mut ser = form_urlencoded::Serializer::new(String::new());
        ser.append_pair("doc_id", DOC_REELS_TAB);
        ser.append_pair("variables", &vars);
        ser.finish()
    };

    let Ok(res) = http
        .fetch_json(
            "https://www.instagram.com/graphql/query",
            RequestConfig {
                method: Method::POST,
                body: Some(body),
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("instagram.com"),
                headers: vec![
                    ("Content-Type", "application/x-www-form-urlencoded"),
                    ("X-IG-App-ID", IG_APP_ID),
                    (
                        "X-FB-Friendly-Name",
                        "PolarisProfileReelsTabContentQuery_connection",
                    ),
                    ("Referer", "https://www.instagram.com/"),
                ],
                ..Default::default()
            },
            ctx.cancel,
        )
        .await
    else {
        return PageResult::default();
    };

    let Some(reels_data) = res.get("data").and_then(|d| d.get("fetch__XDTUserDict")) else {
        return PageResult::default();
    };
    let conn = reels_data.get("reels").or_else(|| {
        reels_data
            .as_object()
            .and_then(|m| m.values().find(|v| v.get("edges").is_some()))
    });
    if let Some(c) = conn {
        if let Some(edges) = c.get("edges").and_then(|e| e.as_array()) {
            if !edges.is_empty() {
                return PageResult {
                    edges: edges.clone(),
                    has_next_page: c
                        .get("page_info")
                        .and_then(|p| p.get("has_next_page"))
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    next_cursor: c
                        .get("page_info")
                        .and_then(|p| p.get("end_cursor"))
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string),
                    user_id: None,
                };
            }
        }
    }
    PageResult::default()
}

async fn fetch_highlights_tray(
    http: &NamiHttpClient,
    user_id: &str,
    tokens: &WebTokens,
    ctx: &ExtractContext<'_>,
) -> Result<Vec<serde_json::Value>> {
    let mut auth_err: Option<anyhow::Error> = None;
    let vars = serde_json::json!({ "user_id": user_id }).to_string();
    let (body, headers) = relay_graphql_body_and_headers(
        "ProfileStoryHighlightsTrayContentQuery_connection",
        DOC_HIGHLIGHTS_TRAY,
        &vars,
        "https://www.instagram.com/",
        tokens,
    );

    match http
        .fetch_json(
            "https://www.instagram.com/api/graphql",
            RequestConfig {
                method: Method::POST,
                body: Some(body),
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("instagram.com"),
                retries: 0,
                timeout_ms: 5000,
                dyn_headers: headers,
                ..Default::default()
            },
            ctx.cancel,
        )
        .await
    {
        Ok(res) => {
            if let Some(edges) = res
                .get("data")
                .and_then(|d| d.get("highlights"))
                .and_then(|h| h.get("edges"))
                .and_then(|e| e.as_array())
            {
                return Ok(edges
                    .iter()
                    .filter_map(|e| e.get("node").cloned())
                    .collect());
            }
            if let Some(errors) = res.get("errors").and_then(|e| e.as_array()) {
                let joined = errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; ");
                if is_explicit_auth_error(&joined) {
                    auth_err = Some(anyhow!(ig_auth_error_msg("Highlights")));
                }
            }
        }
        Err(e) => {
            if ctx.cancel.is_cancelled() {
                return Err(anyhow!("Aborted"));
            }
            if is_explicit_auth_error(&e.to_string()) {
                auth_err = Some(anyhow!(ig_auth_error_msg("Highlights")));
            }
        }
    }
    if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }

    let url = format!("https://www.instagram.com/api/v1/highlights/{user_id}/highlights_tray/");
    match http
        .fetch_json(
            &url,
            RequestConfig {
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("instagram.com"),
                headers: vec![
                    ("X-IG-App-ID", IG_APP_ID),
                    ("Referer", "https://www.instagram.com/"),
                ],
                ..Default::default()
            },
            ctx.cancel,
        )
        .await
    {
        Ok(res) => {
            if matches!(
                res.get("message").and_then(|m| m.as_str()),
                Some("login_required" | "checkpoint_required")
            ) {
                return Err(anyhow!(ig_auth_error_msg("Highlights")));
            }
            Ok(res
                .get("tray")
                .and_then(|t| t.as_array())
                .cloned()
                .unwrap_or_default())
        }
        Err(e) => {
            if is_explicit_auth_error(&e.to_string()) {
                return Err(anyhow!(ig_auth_error_msg("Highlights")));
            }
            if let Some(ae) = auth_err {
                return Err(ae);
            }
            Ok(Vec::new())
        }
    }
}

async fn fetch_reels_media(
    http: &NamiHttpClient,
    reel_ids: &[String],
    tokens: &WebTokens,
    ctx: &ExtractContext<'_>,
) -> Result<Vec<serde_json::Value>> {
    if reel_ids.is_empty() {
        return Ok(Vec::new());
    }
    let vars = serde_json::json!({
        "initial_reel_id": reel_ids[0],
        "reel_ids": reel_ids,
        "first": 3,
        "last": 2,
        "__relay_internal__pv__PolarisCommunityNoteStoriesLabelEnabledrelayprovider": true,
    })
    .to_string();
    let (body, headers) = relay_graphql_body_and_headers(
        "PolarisStoriesV3ReelPageGalleryQuery",
        DOC_STORIES_GALLERY,
        &vars,
        "https://www.instagram.com/",
        tokens,
    );

    if let Ok(res) = http
        .fetch_json(
            "https://www.instagram.com/api/graphql",
            RequestConfig {
                method: Method::POST,
                body: Some(body),
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("instagram.com"),
                retries: 0,
                timeout_ms: 5000,
                dyn_headers: headers,
                ..Default::default()
            },
            ctx.cancel,
        )
        .await
    {
        if let Some(edges) = res
            .get("data")
            .and_then(|d| d.get("xdt_api__v1__feed__reels_media__connection"))
            .and_then(|c| c.get("edges"))
            .and_then(|e| e.as_array())
        {
            let nodes: Vec<serde_json::Value> = edges
                .iter()
                .filter_map(|e| e.get("node").cloned())
                .collect();
            if !nodes.is_empty() {
                return Ok(nodes);
            }
        }
    }
    if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }

    let url = Url::parse_with_params(
        "https://www.instagram.com/api/v1/feed/reels_media/",
        &[("reel_ids", &reel_ids.join(","))],
    )?;
    match http
        .fetch_json(
            url.as_str(),
            RequestConfig {
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("instagram.com"),
                headers: vec![
                    ("X-IG-App-ID", IG_APP_ID),
                    ("Referer", "https://www.instagram.com/"),
                ],
                ..Default::default()
            },
            ctx.cancel,
        )
        .await
    {
        Ok(res) => {
            if matches!(
                res.get("message").and_then(|m| m.as_str()),
                Some("login_required" | "checkpoint_required")
            ) {
                return Err(anyhow!(ig_auth_error_msg("Stories")));
            }
            if let Some(rm) = res.get("reels_media").and_then(|r| r.as_array()) {
                return Ok(rm.clone());
            }
            if let Some(map) = res.get("reels").and_then(|r| r.as_object()) {
                return Ok(map.values().cloned().collect());
            }
            Ok(Vec::new())
        }
        Err(e) => {
            if ctx.cancel.is_cancelled() {
                return Err(anyhow!("Aborted"));
            }
            if is_explicit_auth_error(&e.to_string()) {
                return Err(anyhow!(ig_auth_error_msg("Stories")));
            }
            Ok(Vec::new())
        }
    }
}

pub async fn extract(client: reqwest::Client, ctx: &ExtractContext<'_>) -> Result<ExtractReport> {
    let username = ctx.profile.username.as_str();
    let http = NamiHttpClient::with_user_agent(
        client,
        effective_ig_web_user_agent(ctx.user_agent),
        vec![
            ("X-IG-App-ID", IG_APP_ID),
            ("Referer", "https://www.instagram.com/"),
        ],
    );
    let mut report = ExtractReport::default();

    ctx.progress(
        "Profile",
        0,
        format!("Fetching Instagram profile @{username}..."),
    );

    let mut profile_err: Option<String> = None;
    let user = match fetch_user_profile(&http, username, ctx).await {
        Ok(u) => Some(u),
        Err(e) => {
            if ctx.cancel.is_cancelled() {
                return Err(anyhow!("Aborted"));
            }
            let msg = e.to_string();
            if msg.contains("is private") {
                report.auth_error = Some(msg.clone());
                return Err(anyhow!(msg));
            }
            profile_err = Some(msg);
            None
        }
    };
    if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }

    let mut web_tokens = LazyWebTokens::new(&http, username, ctx);
    let mut user_id = user
        .as_ref()
        .and_then(|u| str_field(u, "id").map(ToString::to_string));

    if user_id.as_deref().is_none_or(|s| s == "[object Object]")
        && matches!(ctx.sub_dir, SubDir::Stories | SubDir::Highlights)
    {
        let tokens = web_tokens.get().await;
        user_id = tokens.user_id.clone();
        if user_id.as_deref().is_none_or(|s| s == "[object Object]") {
            if let Ok(probe) = fetch_posts_tab_graphql(&http, username, None, tokens, ctx).await {
                if let Some(uid) = probe.user_id {
                    user_id = Some(uid);
                }
            }
        }
        if ctx.cancel.is_cancelled() {
            return Err(anyhow!("Aborted"));
        }
    }

    if ctx.sub_dir == SubDir::Stories {
        let Some(ref uid) = user_id else {
            return Err(anyhow!(
                "Could not resolve user ID for @{username}. Profile may be private or unavailable."
            ));
        };
        ctx.progress("Stories", 0, format!("Fetching stories for @{username}..."));
        let tokens = web_tokens.get().await;
        let reels = match fetch_reels_media(&http, std::slice::from_ref(uid), tokens, ctx).await {
            Ok(r) => r,
            Err(e) => {
                report.auth_error = Some(e.to_string());
                return Err(e);
            }
        };
        for reel in reels {
            if let Some(items) = reel.get("items").and_then(|i| i.as_array()) {
                for raw in items {
                    if let Some(item) = parse_reel_item_to_media_item(raw, username) {
                        report.items_emitted += 1;
                        if !ctx.emit(item).await {
                            report.completed_cleanly = true;
                            return Ok(report);
                        }
                        if let Some(lim) = ctx.limit {
                            if report.items_emitted >= lim {
                                report.completed_cleanly = true;
                                return Ok(report);
                            }
                        }
                    }
                }
            }
        }
        report.completed_cleanly = true;
        return Ok(report);
    }

    if ctx.sub_dir == SubDir::Highlights {
        let Some(ref uid) = user_id else {
            return Err(anyhow!(
                "Could not resolve user ID for @{username}. Profile may be private or unavailable."
            ));
        };
        ctx.progress(
            "Highlights",
            0,
            format!("Fetching highlights tray for @{username}..."),
        );
        let tokens = web_tokens.get().await.clone();
        let tray = match fetch_highlights_tray(&http, uid, &tokens, ctx).await {
            Ok(t) => t,
            Err(e) => {
                report.auth_error = Some(e.to_string());
                return Err(e);
            }
        };
        let highlight_ids: Vec<String> = tray
            .iter()
            .filter_map(|t| str_field(t, "id").map(ToString::to_string))
            .collect();
        if highlight_ids.is_empty() {
            report.completed_cleanly = true;
            return Ok(report);
        }
        for chunk in highlight_ids.chunks(5) {
            if ctx.cancel.is_cancelled() {
                break;
            }
            let reels = match fetch_reels_media(&http, chunk, &tokens, ctx).await {
                Ok(r) => r,
                Err(e) => {
                    report.auth_error = Some(e.to_string());
                    return Err(e);
                }
            };
            for reel in reels {
                if let Some(items) = reel.get("items").and_then(|i| i.as_array()) {
                    for raw in items {
                        if let Some(item) = parse_reel_item_to_media_item(raw, username) {
                            report.items_emitted += 1;
                            if !ctx.emit(item).await {
                                report.completed_cleanly = true;
                                return Ok(report);
                            }
                            if let Some(lim) = ctx.limit {
                                if report.items_emitted >= lim {
                                    report.completed_cleanly = true;
                                    return Ok(report);
                                }
                            }
                        }
                    }
                }
            }
            if !ctx.skip_sleep {
                sleep_jitter(1000, Some(1500), ctx.cancel).await?;
            }
        }
        report.completed_cleanly = true;
        return Ok(report);
    }

    let mut emitted_ids = HashSet::new();
    let timeline = user
        .as_ref()
        .and_then(|u| u.get("edge_owner_to_timeline_media"));
    let mut current_edges: Vec<serde_json::Value> = timeline
        .and_then(|t| t.get("edges"))
        .and_then(|e| e.as_array())
        .cloned()
        .unwrap_or_default();
    let mut has_next_page = timeline
        .and_then(|t| t.get("page_info"))
        .and_then(|p| p.get("has_next_page"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mut end_cursor = timeline
        .and_then(|t| t.get("page_info"))
        .and_then(|p| p.get("end_cursor"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);

    if let Some(resume_cursor) = ctx.initial_cursor("timeline") {
        let tokens = web_tokens.get().await;
        let resumed = fetch_next_posts_page(
            &http,
            user_id.as_deref().unwrap_or(""),
            username,
            resume_cursor,
            tokens,
            ctx,
        )
        .await;
        current_edges = resumed.edges;
        has_next_page = resumed.has_next_page;
        end_cursor = resumed.next_cursor;
    } else if user.is_none() {
        ctx.progress(
            ctx.sub_dir.stage_label(),
            report.items_emitted,
            format!("Loading Instagram posts feed for @{username}..."),
        );
        let tokens = web_tokens.get().await;
        if user_id.is_none() {
            user_id = tokens.user_id.clone();
        }
        match fetch_posts_tab_graphql(&http, username, None, tokens, ctx).await {
            Ok(first_page) => {
                current_edges = first_page.edges;
                has_next_page = first_page.has_next_page;
                end_cursor = first_page.next_cursor;
                if user_id.is_none() {
                    user_id = first_page.user_id;
                }
            }
            Err(e) => {
                if ctx.cancel.is_cancelled() {
                    return Err(anyhow!("Aborted"));
                }
                if profile_err.is_none() {
                    profile_err = Some(e.to_string());
                }
            }
        }
    }
    if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }

    loop {
        let mut reached_since = false;
        for edge in &current_edges {
            let Some(node) = edge.get("node") else {
                continue;
            };
            for item in parse_ig_node_to_media_items(node, username) {
                if !ctx.sub_dir.allows(item.media_type) {
                    continue;
                }
                if let (Some(until), Some(d)) = (ctx.until, item.date) {
                    if d > until {
                        continue;
                    }
                }
                if let (Some(since), Some(d)) = (ctx.since, item.date) {
                    if d < since {
                        reached_since = true;
                        break;
                    }
                }
                if !emitted_ids.insert(item.id.clone()) {
                    continue;
                }
                report.items_emitted += 1;
                ctx.progress(
                    ctx.sub_dir.stage_label(),
                    report.items_emitted,
                    format!("Found item: {}", item.filename),
                );
                if !ctx.emit(item).await {
                    report.completed_cleanly = true;
                    return Ok(report);
                }
                if let Some(lim) = ctx.limit {
                    if report.items_emitted >= lim {
                        report.completed_cleanly = true;
                        return Ok(report);
                    }
                }
            }
            if reached_since {
                break;
            }
        }

        if reached_since || !has_next_page || end_cursor.is_none() || ctx.cancel.is_cancelled() {
            ctx.set_checkpoint("timeline", None).await;
            break;
        }

        if let Some(ref cur) = end_cursor {
            ctx.set_checkpoint("timeline", Some(cur)).await;
        }
        if !ctx.skip_sleep {
            sleep_jitter(1500, Some(2500), ctx.cancel).await?;
        }
        let tokens = web_tokens.get().await;
        let next_page = fetch_next_posts_page(
            &http,
            user_id.as_deref().unwrap_or(""),
            username,
            end_cursor.as_deref().unwrap_or(""),
            tokens,
            ctx,
        )
        .await;
        if next_page.edges.is_empty() {
            ctx.set_checkpoint("timeline", None).await;
            break;
        }
        current_edges = next_page.edges;
        has_next_page = next_page.has_next_page;
        end_cursor = next_page.next_cursor;
    }

    if matches!(ctx.sub_dir, SubDir::Videos | SubDir::All) {
        if let Some(ref uid) = user_id {
            if let Some(felix_edges) = user
                .as_ref()
                .and_then(|u| u.get("edge_felix_video_timeline"))
                .and_then(|t| t.get("edges"))
                .and_then(|e| e.as_array())
            {
                for edge in felix_edges {
                    if let Some(node) = edge.get("node") {
                        for item in parse_ig_node_to_media_items(node, username) {
                            if item.media_type != MediaType::Video {
                                continue;
                            }
                            if let (Some(until), Some(d)) = (ctx.until, item.date) {
                                if d > until {
                                    continue;
                                }
                            }
                            if let (Some(since), Some(d)) = (ctx.since, item.date) {
                                if d < since {
                                    break;
                                }
                            }
                            if !emitted_ids.insert(item.id.clone()) {
                                continue;
                            }
                            report.items_emitted += 1;
                            if !ctx.emit(item).await {
                                report.completed_cleanly = true;
                                return Ok(report);
                            }
                            if let Some(lim) = ctx.limit {
                                if report.items_emitted >= lim {
                                    report.completed_cleanly = true;
                                    return Ok(report);
                                }
                            }
                        }
                    }
                }
            }

            let mut reels_cursor = String::new();
            let mut emitted_reels_header = false;
            while !ctx.cancel.is_cancelled() {
                if let Some(lim) = ctx.limit {
                    if report.items_emitted >= lim {
                        break;
                    }
                }
                if !emitted_reels_header {
                    emitted_reels_header = true;
                    ctx.progress(
                        "Videos",
                        report.items_emitted,
                        format!("Fetching Instagram reels for @{username}..."),
                    );
                }
                let reels_page = fetch_next_reels_page(&http, uid, &reels_cursor, ctx).await;
                if ctx.cancel.is_cancelled() {
                    return Err(anyhow!("Aborted"));
                }
                if reels_page.edges.is_empty() {
                    break;
                }
                let mut reached_since = false;
                for edge in &reels_page.edges {
                    let Some(node) = edge.get("node") else {
                        continue;
                    };
                    for item in parse_ig_node_to_media_items(node, username) {
                        if item.media_type != MediaType::Video {
                            continue;
                        }
                        if let (Some(until), Some(d)) = (ctx.until, item.date) {
                            if d > until {
                                continue;
                            }
                        }
                        if let (Some(since), Some(d)) = (ctx.since, item.date) {
                            if d < since {
                                reached_since = true;
                                break;
                            }
                        }
                        if !emitted_ids.insert(item.id.clone()) {
                            continue;
                        }
                        report.items_emitted += 1;
                        ctx.progress(
                            "Videos",
                            report.items_emitted,
                            format!("Found reel: {}", item.filename),
                        );
                        if !ctx.emit(item).await {
                            report.completed_cleanly = true;
                            return Ok(report);
                        }
                        if let Some(lim) = ctx.limit {
                            if report.items_emitted >= lim {
                                report.completed_cleanly = true;
                                return Ok(report);
                            }
                        }
                    }
                    if reached_since {
                        break;
                    }
                }
                if reached_since || !reels_page.has_next_page {
                    break;
                }
                match reels_page.next_cursor {
                    Some(c) if !c.is_empty() && c != reels_cursor => reels_cursor = c,
                    _ => break,
                }
                if !ctx.skip_sleep {
                    sleep_jitter(1500, Some(2500), ctx.cancel).await?;
                }
            }
        }
    }

    if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }
    if report.items_emitted == 0 && user.is_none() {
        if let Some(err) = profile_err {
            return Err(anyhow!("Instagram Tier-1 failed for @{username}: {err}"));
        }
    }
    report.completed_cleanly = report.items_emitted > 0;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_carousel_and_static_video_recovery() {
        let carousel = serde_json::json!({
            "shortcode": "CxABC",
            "taken_at_timestamp": 1700000000,
            "edge_media_to_caption": {"edges": [{"node": {"text": "Trip #travel"}}]},
            "edge_sidecar_to_children": {
                "edges": [
                    {"node": {"id": "c1", "is_video": false, "display_url": "https://cdn/p1.jpg"}},
                    {"node": {"id": "c2", "is_video": true, "video_url": "https://cdn/v2.mp4"}}
                ]
            }
        });
        let items = parse_ig_node_to_media_items(&carousel, "natgeo");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "CxABC_1");
        assert_eq!(items[0].carousel_total, Some(2));
        assert_eq!(items[1].media_type, MediaType::Video);

        let static_vid = serde_json::json!({
            "shortcode": "CxSTAT",
            "is_video": true,
            "display_url": "https://cdn/cover.jpg"
        });
        let recovered = parse_ig_node_to_media_items(&static_vid, "natgeo");
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].media_type, MediaType::Photo);
    }

    #[test]
    fn ig_web_ua_strips_mobile_webview_but_keeps_desktop() {
        let android_wv = "Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/AP1A; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.0.0 Mobile Safari/537.36";
        assert_eq!(effective_ig_web_user_agent(Some(android_wv)), None);
        let desktop = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
        assert_eq!(effective_ig_web_user_agent(Some(desktop)), Some(desktop));
        assert_eq!(effective_ig_web_user_agent(Some("   ")), None);
    }
}
