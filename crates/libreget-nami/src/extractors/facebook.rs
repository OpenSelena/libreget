use super::{ExtractContext, ExtractReport};
use crate::http::{sleep_jitter, NamiHttpClient, RequestConfig};
use crate::{MediaItem, MediaType, Platform, SubDir};
use anyhow::{anyhow, Result};
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::OnceLock;
use url::Url;

pub fn decode_escaped_url(raw: &str) -> String {
    let sanitized: String = raw
        .chars()
        .filter(|c| !matches!(c, '\r' | '\n' | '\t'))
        .collect();
    let trimmed = sanitized.trim();
    let quoted = format!("\"{}\"", trimmed.replace('"', "\\\""));
    if let Ok(decoded) = serde_json::from_str::<String>(&quoted) {
        return decoded;
    }
    trimmed.replace("\\/", "/").replace("\\\"", "\"")
}

pub fn derive_facebook_media_id(url: &str, media_kind: &str) -> (String, String) {
    let mut hash_input = url.split('?').next().unwrap_or(url).to_string();
    if let Ok(parsed) = Url::parse(url) {
        if let Some((_, fbid)) = parsed.query_pairs().find(|(k, _)| k == "fbid") {
            let fbid = fbid.into_owned();
            return (
                format!("fb_{media_kind}_{fbid}"),
                format!("{media_kind}_{fbid}"),
            );
        }
        let pathname = parsed.path().to_string();
        let file_part = pathname.rsplit('/').next().unwrap_or("");
        let stem = match file_part.rfind('.') {
            Some(dot) if dot > 0 => &file_part[..dot],
            _ => file_part,
        };
        if !stem.is_empty()
            && !matches!(
                stem.to_ascii_lowercase().as_str(),
                "image" | "photo" | "video" | "media"
            )
        {
            let clean: String = stem
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            if clean.len() >= 3 {
                return (
                    format!("fb_{media_kind}_{clean}"),
                    format!("{media_kind}_{clean}"),
                );
            }
        }
        if let Some((_, id_val)) = parsed.query_pairs().find(|(k, _)| k == "id") {
            hash_input = format!("{pathname}?id={id_val}");
        } else {
            hash_input = pathname;
        }
    }

    let digest = Sha256::digest(hash_input.as_bytes());
    let hex_hash = hex::encode(digest);
    let short = &hex_hash[..16];
    (
        format!("fb_{media_kind}_{short}"),
        format!("{media_kind}_{short}"),
    )
}

fn video_patterns() -> &'static [Regex] {
    static PATS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATS.get_or_init(|| {
        vec![
            Regex::new(r#""browser_native_hd_url":"([^"]+)""#).unwrap(),
            Regex::new(r#""browser_native_sd_url":"([^"]+)""#).unwrap(),
            Regex::new(r#""playable_url_quality_hd":"([^"]+)""#).unwrap(),
            Regex::new(r#""playable_url":"([^"]+)""#).unwrap(),
            Regex::new(r#"(?i)<video[^>]+src=["'](https?:[^"']+)["']"#).unwrap(),
        ]
    })
}

fn json_photo_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#","(?:image|viewer_image|full_size_image|display_image)":\{"uri":"([^"]+)""#)
            .unwrap()
    })
}

fn mbasic_img_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)<img[^>]+src=["'](https://[^"'\s]*scontent[^"'\s]*\.(?:jpg|png|webp)[^"'\s]*)["']"#)
            .unwrap()
    })
}

fn scontent_fallback_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)https://[^"'\s<>]*scontent[^"'\s<>]*\.(?:jpg|png|webp)[^"'\s<>]*"#)
            .unwrap()
    })
}

pub fn extract_facebook_media_from_html(html: &str, username: &str) -> Vec<MediaItem> {
    let mut items = Vec::new();
    let mut seen_urls = HashSet::new();

    for re in video_patterns() {
        for caps in re.captures_iter(html) {
            if let Some(m) = caps.get(1) {
                let video_url = decode_escaped_url(m.as_str()).replace("&amp;", "&");
                if video_url.starts_with("http") && seen_urls.insert(video_url.clone()) {
                    let (id, suffix) = derive_facebook_media_id(&video_url, "video");
                    items.push(MediaItem {
                        id,
                        url: video_url,
                        filename: format!("{username}_{suffix}"),
                        extension: "mp4".to_string(),
                        media_type: MediaType::Video,
                        caption: None,
                        date: None,
                        width: None,
                        height: None,
                        thumbnail_url: None,
                        author: Some(username.to_string()),
                        platform: Some(Platform::Facebook),
                        carousel_id: None,
                        carousel_index: None,
                        carousel_total: None,
                        metadata: None,
                    });
                }
            }
        }
    }

    for re in [json_photo_re(), mbasic_img_re()] {
        for caps in re.captures_iter(html) {
            if let Some(m) = caps.get(1) {
                let photo_url = decode_escaped_url(m.as_str()).replace("&amp;", "&");
                if seen_urls.insert(photo_url.clone()) {
                    let (id, suffix) = derive_facebook_media_id(&photo_url, "photo");
                    items.push(MediaItem {
                        id,
                        url: photo_url,
                        filename: format!("{username}_{suffix}"),
                        extension: "jpg".to_string(),
                        media_type: MediaType::Photo,
                        caption: None,
                        date: None,
                        width: None,
                        height: None,
                        thumbnail_url: None,
                        author: Some(username.to_string()),
                        platform: Some(Platform::Facebook),
                        carousel_id: None,
                        carousel_index: None,
                        carousel_total: None,
                        metadata: None,
                    });
                }
            }
        }
    }

    let has_photos = items.iter().any(|i| i.media_type == MediaType::Photo);
    if !has_photos {
        for m in scontent_fallback_re().find_iter(html) {
            let clean = m.as_str().replace('\\', "").replace("&amp;", "&");
            if seen_urls.insert(clean.clone()) {
                let (id, suffix) = derive_facebook_media_id(&clean, "photo");
                items.push(MediaItem {
                    id,
                    url: clean,
                    filename: format!("{username}_{suffix}"),
                    extension: "jpg".to_string(),
                    media_type: MediaType::Photo,
                    caption: None,
                    date: None,
                    width: None,
                    height: None,
                    thumbnail_url: None,
                    author: Some(username.to_string()),
                    platform: Some(Platform::Facebook),
                    carousel_id: None,
                    carousel_index: None,
                    carousel_total: None,
                    metadata: None,
                });
            }
        }
    }

    items
}

fn end_cursor_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""end_cursor":"([^"]+)""#).unwrap())
}

fn generic_cursor_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""cursor":"([^"]+)""#).unwrap())
}

fn link_cursor_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(?i)[?&](?:cursor|after)=([^"'\s&<>]+)"#).unwrap())
}

fn m_more_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)<div[^>]*id=["'](?:m_more_item|m_more_posts)["'][^>]*>\s*<a[^>]+href=["']([^"']+)["']"#)
            .unwrap()
    })
}

fn cursor_label_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?is)<a[^>]+href=["']([^"']*(?:cursor=|after=)[^"']+)["'][^>]*>[\s\S]*?(?:See [Mm]ore|More [Pp]hotos|More|Next|Older [Pp]osts)[\s\S]*?</a>"#)
            .unwrap()
    })
}

fn anchor_cursor_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)<a[^>]+href=["']([^"']*(?:\?|&|&amp;)(?:cursor|after)=[^"']+)["']"#)
            .unwrap()
    })
}

pub fn extract_facebook_pagination_cursor(html: &str) -> Option<String> {
    if let Some(c) = end_cursor_re()
        .captures(html)
        .or_else(|| generic_cursor_re().captures(html))
    {
        if let Some(m) = c.get(1) {
            return Some(m.as_str().to_string());
        }
    }
    if let Some(c) = link_cursor_re().captures(html) {
        if let Some(m) = c.get(1) {
            return Some(m.as_str().to_string());
        }
    }
    None
}

fn resolve_fb_url(href: &str, current_url: &str) -> String {
    let clean = href.replace('\\', "").replace("&amp;", "&");
    Url::parse(current_url)
        .and_then(|base| base.join(&clean))
        .map(|u| u.to_string())
        .unwrap_or(clean)
}

pub fn extract_facebook_next_page_url(html: &str, current_url: &str) -> Option<String> {
    if let Some(m) = m_more_re().captures(html).and_then(|c| c.get(1)) {
        return Some(resolve_fb_url(m.as_str(), current_url));
    }
    if let Some(m) = cursor_label_re().captures(html).and_then(|c| c.get(1)) {
        return Some(resolve_fb_url(m.as_str(), current_url));
    }
    if let Some(m) = anchor_cursor_re().captures(html).and_then(|c| c.get(1)) {
        return Some(resolve_fb_url(m.as_str(), current_url));
    }
    if let Some(cursor) = extract_facebook_pagination_cursor(html) {
        if let Ok(mut u) = Url::parse(current_url) {
            let existing = u
                .query_pairs()
                .find(|(k, _)| k == "cursor")
                .map(|(_, v)| v.into_owned());
            if existing.as_deref() != Some(cursor.as_str()) {
                let pairs: Vec<(String, String)> = u
                    .query_pairs()
                    .filter(|(k, _)| k != "cursor")
                    .map(|(k, v)| (k.into_owned(), v.into_owned()))
                    .collect();
                {
                    let mut qp = u.query_pairs_mut();
                    qp.clear();
                    for (k, v) in pairs {
                        qp.append_pair(&k, &v);
                    }
                    qp.append_pair("cursor", &cursor);
                }
                return Some(u.to_string());
            }
        }
    }
    None
}

pub fn rewrite_facebook_host(raw_url: &str, target_host: &str) -> String {
    if let Ok(mut parsed) = Url::parse(raw_url) {
        if let Some(host) = parsed.host_str().map(str::to_ascii_lowercase) {
            if host == "facebook.com" || host.ends_with(".facebook.com") {
                let _ = parsed.set_host(Some(target_host));
                return parsed.to_string();
            }
        }
    }
    raw_url.to_string()
}

pub async fn extract(client: reqwest::Client, ctx: &ExtractContext<'_>) -> Result<ExtractReport> {
    let username = ctx.profile.username.as_str();
    let http = NamiHttpClient::with_user_agent(
        client,
        ctx.user_agent,
        vec![("Referer", "https://www.facebook.com/")],
    );
    let mut report = ExtractReport::default();

    ctx.progress(
        "Profile",
        0,
        format!("Fetching Facebook profile @{username}..."),
    );

    let is_reel =
        ctx.profile.clean_url.contains("/reel/") || ctx.profile.clean_url.contains("fb.watch");
    let paths_to_scrape: Vec<&str> = if is_reel {
        vec!["reel"]
    } else {
        match ctx.sub_dir {
            SubDir::Photos => vec!["photos"],
            SubDir::Videos => vec!["videos"],
            _ => vec!["photos", "videos"],
        }
    };

    let mut seen_urls = HashSet::new();
    let max_pages = ctx.limit.map(|l| (l / 5 + 5).max(10)).unwrap_or(500);

    for target_path in paths_to_scrape {
        if ctx.cancel.is_cancelled() {
            break;
        }
        let desktop_url = if is_reel {
            ctx.profile.clean_url.clone()
        } else {
            format!("https://www.facebook.com/{username}/{target_path}")
        };
        let mobile_url = if is_reel {
            rewrite_facebook_host(&ctx.profile.clean_url, "m.facebook.com")
        } else {
            format!("https://m.facebook.com/{username}/{target_path}")
        };

        let mut current_url = desktop_url.clone();
        let desktop_res = http
            .fetch_text(
                &desktop_url,
                RequestConfig {
                    cookie_path: ctx.cookie_path,
                    cookie_domain: Some("facebook.com"),
                    retries: 0,
                    timeout_ms: 4000,
                    ..Default::default()
                },
                ctx.cancel,
            )
            .await;
        if ctx.cancel.is_cancelled() {
            return Err(anyhow!("Aborted"));
        }
        let mut first_err: Option<String> = desktop_res.as_ref().err().map(ToString::to_string);
        let mut html = desktop_res.unwrap_or_default();

        let initial_items = extract_facebook_media_from_html(&html, username);

        if initial_items.is_empty() {
            ctx.progress(
                "Profile",
                report.items_emitted,
                format!("Trying mobile Facebook feed for @{username}/{target_path}..."),
            );
            match http
                .fetch_text(
                    &mobile_url,
                    RequestConfig {
                        cookie_path: ctx.cookie_path,
                        cookie_domain: Some("facebook.com"),
                        retries: 0,
                        timeout_ms: 5000,
                        headers: vec![
                            ("User-Agent", "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36"),
                            ("sec-ch-ua-mobile", "?1"),
                            ("sec-ch-ua-platform", "\"Android\""),
                            ("Referer", "https://m.facebook.com/"),
                        ],
                        ..Default::default()
                    },
                    ctx.cancel,
                )
                .await
            {
                Ok(mobile_html) => {
                    let mobile_items = extract_facebook_media_from_html(&mobile_html, username);
                    if !mobile_items.is_empty() {
                        html = mobile_html;
                        current_url = mobile_url;
                    }
                }
                Err(e) => {
                    if ctx.cancel.is_cancelled() {
                        return Err(anyhow!("Aborted"));
                    }
                    if first_err.is_none() {
                        first_err = Some(e.to_string());
                    }
                }
            }
            if ctx.cancel.is_cancelled() {
                return Err(anyhow!("Aborted"));
            }
        }
        if html.is_empty() && report.items_emitted == 0 {
            if let Some(err) = first_err {
                return Err(anyhow!("Facebook Tier-1 failed for @{username}: {err}"));
            }
        }

        let mut page = 1u32;
        loop {
            let items = extract_facebook_media_from_html(&html, username);
            let mut page_new = 0u32;
            for item in items {
                if !ctx.sub_dir.allows(item.media_type) {
                    continue;
                }
                if !seen_urls.insert(item.url.clone()) {
                    continue;
                }
                report.items_emitted += 1;
                page_new += 1;
                let stage = if ctx.sub_dir == SubDir::All {
                    if target_path == "photos" {
                        "Photos"
                    } else {
                        "Videos"
                    }
                } else {
                    ctx.sub_dir.stage_label()
                };
                ctx.progress(
                    stage,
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

            if page >= max_pages || ctx.cancel.is_cancelled() {
                break;
            }
            let Some(next_url) = extract_facebook_next_page_url(&html, &current_url) else {
                break;
            };
            if next_url == current_url || (page_new == 0 && page > 1) {
                break;
            }
            if !ctx.skip_sleep {
                sleep_jitter(1000, Some(2000), ctx.cancel).await?;
            }
            let referer = if next_url.contains("mbasic") {
                "https://mbasic.facebook.com/"
            } else {
                "https://www.facebook.com/"
            };
            let Ok(next_html) = http
                .fetch_text(
                    &next_url,
                    RequestConfig {
                        cookie_path: ctx.cookie_path,
                        cookie_domain: Some("facebook.com"),
                        retries: 1,
                        timeout_ms: 5000,
                        headers: vec![("Referer", referer)],
                        ..Default::default()
                    },
                    ctx.cancel,
                )
                .await
            else {
                if ctx.cancel.is_cancelled() {
                    return Err(anyhow!("Aborted"));
                }
                break;
            };
            if ctx.cancel.is_cancelled() {
                return Err(anyhow!("Aborted"));
            }
            current_url = next_url;
            html = next_html;
            page += 1;
        }
    }

    if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }
    report.completed_cleanly = report.items_emitted > 0;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_hd_video_and_scontent_photos_and_cursor() {
        let html = r#"
            {"browser_native_hd_url":"https:\/\/video.xx.fbcdn.net\/v\/t42\/reel_987654.mp4?efg=1&amp;oh=abc"}
            <div id="m_more_item"><a href="/nasa/photos/?cursor=abc_next">See More</a></div>
            <img src="https://scontent.xx.fbcdn.net/v/t1/pic_112233.jpg?oh=1" />
        "#;
        let items = extract_facebook_media_from_html(html, "nasa");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].media_type, MediaType::Video);
        assert_eq!(items[0].id, "fb_video_reel_987654");
        assert_eq!(items[1].media_type, MediaType::Photo);
        assert_eq!(items[1].id, "fb_photo_pic_112233");
        let next = extract_facebook_next_page_url(html, "https://mbasic.facebook.com/nasa/photos")
            .unwrap();
        assert_eq!(
            next,
            "https://mbasic.facebook.com/nasa/photos/?cursor=abc_next"
        );
    }
}
