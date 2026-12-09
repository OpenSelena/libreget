use super::{ExtractContext, ExtractReport};
use crate::http::{sleep_jitter, NamiHttpClient, RequestConfig};
use crate::{next_random_u64, MediaItem, MediaType, Platform, SubDir};
use anyhow::{anyhow, Result};
use base64::Engine as _;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};
use url::Url;

fn cs_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"id=["']cs["']\s+class=["']([^"']+)["']"#).unwrap())
}

fn wci_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"id=["']wci["']\s+class=["']([^"']+)["']"#).unwrap())
}

fn rci_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"id=["']rci["']\s+class=["']([^"']+)["']"#).unwrap())
}

fn rs_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"id=["']rs["']\s+class=["']([^"']+)["']"#).unwrap())
}

fn decode_b64_unpadded(raw: &str) -> Option<Vec<u8>> {
    let trimmed = raw.trim();
    let pad = (4 - (trimmed.len() % 4)) % 4;
    let padded = format!("{trimmed}{}", "=".repeat(pad));
    base64::engine::general_purpose::STANDARD
        .decode(padded)
        .ok()
}

/// Solves TikTok's Slardar SHA-256 WAF challenge embedded in initial HTML pages.
pub fn solve_waf_challenge(html: &str) -> Option<Vec<(String, String)>> {
    let cs = cs_re().captures(html)?.get(1)?.as_str();
    let wci = wci_re()
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .unwrap_or("_wafchallengeid");
    let rci = rci_re()
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .unwrap_or("");
    let rs = rs_re()
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .unwrap_or("");

    let decoded = decode_b64_unpadded(cs)?;
    let mut challenge_json: serde_json::Value = serde_json::from_slice(&decoded).ok()?;
    let a_str = challenge_json.get("v")?.get("a")?.as_str()?;
    let c_str = challenge_json.get("v")?.get("c")?.as_str()?;

    let base_buf = decode_b64_unpadded(a_str)?;
    let expected = decode_b64_unpadded(c_str)?;

    let mut found_idx: Option<u32> = None;
    for idx in 0..1_000_000u32 {
        let mut hasher = Sha256::new();
        hasher.update(&base_buf);
        hasher.update(idx.to_string().as_bytes());
        let digest = hasher.finalize();
        if digest.as_slice() == expected.as_slice() {
            found_idx = Some(idx);
            break;
        }
    }
    let idx = found_idx?;

    let d_encoded = base64::engine::general_purpose::STANDARD.encode(idx.to_string().as_bytes());
    if let Some(obj) = challenge_json.as_object_mut() {
        obj.insert("d".to_string(), serde_json::Value::String(d_encoded));
    }
    let encoded_cookie =
        base64::engine::general_purpose::STANDARD.encode(challenge_json.to_string().as_bytes());

    let mut cookies = vec![(wci.to_string(), encoded_cookie)];
    if !rs.is_empty() && !rci.is_empty() {
        cookies.push((rci.to_string(), rs.to_string()));
    }
    Some(cookies)
}

fn universal_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?s)<script id="__UNIVERSAL_DATA_FOR_REHYDRATION__"[^>]*>(.*?)</script>"#)
            .unwrap()
    })
}

fn sigi_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(?s)<script id="SIGI_STATE"[^>]*>(.*?)</script>"#).unwrap())
}

fn sigi_win_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?si)(?:window\[['"]SIGI_STATE['"]\]|SIGI_STATE)\s*=\s*(\{.*?\})\s*;"#)
            .unwrap()
    })
}

fn next_data_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"(?s)<script id="__NEXT_DATA__"[^>]*>(.*?)</script>"#).unwrap())
}

fn secuid_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"(?i)(?:secUid|sec_uid)["':=\s]+(MS4wLjABAAAA[\w-]{32,64})"#).unwrap()
    })
}

pub fn parse_rehydration_json(html: &str) -> Option<serde_json::Value> {
    if let Some(caps) = universal_re().captures(html) {
        if let Ok(raw) = serde_json::from_str::<serde_json::Value>(caps.get(1)?.as_str()) {
            let scope = raw.get("__DEFAULT_SCOPE__").cloned().unwrap_or(raw);
            return Some(scope);
        }
    }

    for re in [sigi_tag_re(), sigi_win_re()] {
        if let Some(caps) = re.captures(html) {
            if let Ok(raw) = serde_json::from_str::<serde_json::Value>(caps.get(1)?.as_str()) {
                let user = raw
                    .get("UserModule")
                    .and_then(|u| u.get("users"))
                    .and_then(|u| u.as_object())
                    .and_then(|m| m.values().next())
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);
                let items: Vec<serde_json::Value> = raw
                    .get("ItemModule")
                    .and_then(|m| m.as_object())
                    .map(|m| m.values().cloned().collect())
                    .unwrap_or_default();
                return Some(serde_json::json!({
                    "webapp.user-detail": {
                        "userInfo": { "user": user },
                        "itemList": items,
                    },
                    "SIGI_STATE": raw,
                }));
            }
        }
    }

    if let Some(caps) = next_data_re().captures(html) {
        if let Ok(raw) = serde_json::from_str::<serde_json::Value>(caps.get(1)?.as_str()) {
            if let Some(page_props) = raw.get("props").and_then(|p| p.get("pageProps")) {
                let items = page_props
                    .get("items")
                    .or_else(|| page_props.get("itemList"))
                    .cloned()
                    .unwrap_or_else(|| serde_json::json!([]));
                return Some(serde_json::json!({
                    "webapp.user-detail": {
                        "userInfo": page_props.get("userInfo").cloned().unwrap_or(serde_json::Value::Null),
                        "itemList": items,
                    },
                    "__NEXT_DATA__": raw,
                }));
            }
        }
    }

    if let Some(caps) = secuid_re().captures(html) {
        let sec_uid = caps.get(1)?.as_str();
        return Some(serde_json::json!({
            "webapp.user-detail": {
                "userInfo": {
                    "user": { "secUid": sec_uid }
                },
                "itemList": [],
            }
        }));
    }

    None
}

fn json_i64(val: Option<&serde_json::Value>) -> Option<i64> {
    let v = val?;
    v.as_i64()
        .or_else(|| v.as_u64().and_then(|u| i64::try_from(u).ok()))
        .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
}

fn json_u32(val: Option<&serde_json::Value>) -> Option<u32> {
    let v = val?;
    v.as_u64().and_then(|u| u32::try_from(u).ok())
}

pub fn parse_tiktok_item(item: &serde_json::Value, username: &str) -> Vec<MediaItem> {
    let mut items = Vec::new();
    let id = item
        .get("id")
        .or_else(|| item.get("itemId"))
        .and_then(|v| {
            v.as_str()
                .map(ToString::to_string)
                .or_else(|| v.as_i64().map(|n| n.to_string()))
        })
        .unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis().to_string())
                .unwrap_or_else(|_| "0".to_string())
        });
    let date = json_i64(item.get("createTime"));
    let caption = item
        .get("desc")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let date_prefix = date.map(|d| format!("{d}_")).unwrap_or_default();

    if let Some(image_list) = item
        .get("imagePost")
        .and_then(|p| p.get("images"))
        .and_then(|v| v.as_array())
    {
        if !image_list.is_empty() {
            let total = image_list.len() as u32;
            for (idx, img) in image_list.iter().enumerate() {
                let img_url = img
                    .get("imageURL")
                    .or_else(|| img.get("displayImage"))
                    .and_then(|u| u.get("urlList"))
                    .and_then(|l| l.as_array())
                    .and_then(|l| l.first())
                    .and_then(|v| v.as_str());
                if let Some(url) = img_url {
                    let index_1 = (idx + 1) as u32;
                    items.push(MediaItem {
                        id: format!("{id}_{index_1}"),
                        url: url.to_string(),
                        filename: format!("{username}_{date_prefix}{id}_{index_1}"),
                        extension: "jpg".to_string(),
                        media_type: MediaType::Photo,
                        caption: caption.clone(),
                        date,
                        width: None,
                        height: None,
                        thumbnail_url: None,
                        author: Some(username.to_string()),
                        platform: Some(Platform::Tiktok),
                        carousel_id: Some(id.clone()),
                        carousel_index: Some(index_1),
                        carousel_total: Some(total),
                        metadata: None,
                    });
                }
            }
            return items;
        }
    }

    if let Some(video) = item.get("video") {
        let video_url = video
            .get("playAddr")
            .or_else(|| video.get("downloadAddr"))
            .and_then(|v| v.as_str());
        if let Some(url) = video_url {
            items.push(MediaItem {
                id,
                url: url.to_string(),
                filename: format!(
                    "{username}_{date_prefix}{}",
                    item.get("id").and_then(|v| v.as_str()).unwrap_or("")
                ),
                extension: "mp4".to_string(),
                media_type: MediaType::Video,
                caption,
                date,
                width: json_u32(video.get("width")),
                height: json_u32(video.get("height")),
                thumbnail_url: video
                    .get("cover")
                    .or_else(|| video.get("originCover"))
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string),
                author: Some(username.to_string()),
                platform: Some(Platform::Tiktok),
                carousel_id: None,
                carousel_index: None,
                carousel_total: None,
                metadata: None,
            });
            if let Some(last) = items.last_mut() {
                last.filename = format!("{username}_{date_prefix}{}", last.id);
            }
        }
    }

    items
}

pub async fn extract(client: reqwest::Client, ctx: &ExtractContext<'_>) -> Result<ExtractReport> {
    let clean_username = ctx.profile.username.trim_start_matches('@');
    let http = NamiHttpClient::with_user_agent(
        client,
        ctx.user_agent,
        vec![("Referer", "https://www.tiktok.com/")],
    );
    let mut report = ExtractReport::default();

    ctx.progress(
        "Profile",
        0,
        format!("Fetching TikTok profile @{clean_username}..."),
    );

    let profile_url = format!("https://www.tiktok.com/@{clean_username}");
    let mut html = http
        .fetch_text(
            &profile_url,
            RequestConfig {
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("tiktok.com"),
                retries: 0,
                timeout_ms: 4000,
                ..Default::default()
            },
            ctx.cancel,
        )
        .await?;

    if let Some(cookies) = solve_waf_challenge(&html) {
        for (k, v) in cookies {
            http.set_cookie(&k, &v);
        }
        if let Ok(re_html) = http
            .fetch_text(
                &profile_url,
                RequestConfig {
                    cookie_path: ctx.cookie_path,
                    cookie_domain: Some("tiktok.com"),
                    retries: 0,
                    timeout_ms: 4000,
                    ..Default::default()
                },
                ctx.cancel,
            )
            .await
        {
            html = re_html;
        }
        if ctx.cancel.is_cancelled() {
            return Err(anyhow!("Aborted"));
        }
    }

    let Some(scope) = parse_rehydration_json(&html) else {
        if ctx.cancel.is_cancelled() {
            return Err(anyhow!("Aborted"));
        }
        return Err(anyhow!(
            "TikTok profile data unavailable in HTML response (possible CAPTCHA or region block)"
        ));
    };
    let user_detail = scope.get("webapp.user-detail");
    let sec_uid = user_detail
        .and_then(|d| d.get("userInfo"))
        .and_then(|u| u.get("user"))
        .and_then(|u| u.get("secUid"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);

    let mut emitted_ids = HashSet::new();

    if let Some(initial_items) = user_detail
        .and_then(|d| d.get("itemList"))
        .and_then(|v| v.as_array())
    {
        for raw_item in initial_items {
            for item in parse_tiktok_item(raw_item, clean_username) {
                if !ctx.sub_dir.allows(item.media_type) {
                    continue;
                }
                if !emitted_ids.insert(item.id.clone()) {
                    continue;
                }
                if let (Some(until), Some(d)) = (ctx.until, item.date) {
                    if d > until {
                        continue;
                    }
                }
                if let (Some(since), Some(d)) = (ctx.since, item.date) {
                    if d < since {
                        continue;
                    }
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
        }
    }

    let Some(sec_uid) = sec_uid else {
        if report.items_emitted > 0 {
            report.completed_cleanly = true;
        }
        return Ok(report);
    };

    let mut cursor = ctx.initial_cursor("timeline").unwrap_or("0").to_string();
    let mut visited_cursors = HashSet::new();
    let mut has_more = true;
    let mut api_err: Option<String> = None;
    ctx.progress(
        ctx.sub_dir.stage_label(),
        report.items_emitted,
        format!("Fetching TikTok feed for @{clean_username}..."),
    );

    while has_more && !ctx.cancel.is_cancelled() {
        if !visited_cursors.insert(cursor.clone()) {
            break;
        }

        let device_id = format!(
            "{}",
            7_250_000_000_000_000_000u64 + (next_random_u64() % 75_000_000_000_000_000)
        );
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis().to_string())
            .unwrap_or_else(|_| "0".to_string());
        let cursor_param = if cursor == "0" { &now_ms } else { &cursor };

        let creator_url = Url::parse_with_params(
            "https://www.tiktok.com/api/creator/item_list/",
            &[
                ("aid", "1988"),
                ("app_language", "en"),
                ("app_name", "tiktok_web"),
                ("browser_language", "en-US"),
                ("browser_name", "Mozilla"),
                ("browser_online", "true"),
                ("browser_platform", "Win32"),
                ("browser_version", "5.0 (Windows)"),
                ("channel", "tiktok_web"),
                ("cookie_enabled", "true"),
                ("device_id", &device_id),
                ("device_platform", "web_pc"),
                ("focus_state", "true"),
                ("from_page", "user"),
                ("history_len", "2"),
                ("is_fullscreen", "false"),
                ("is_page_visible", "true"),
                ("language", "en"),
                ("os", "windows"),
                ("region", "US"),
                ("screen_height", "1080"),
                ("screen_width", "1920"),
                ("tz_name", "UTC"),
                ("secUid", &sec_uid),
                ("type", "1"),
                ("count", "15"),
                ("cursor", cursor_param),
            ],
        )?;

        let res = match http
            .fetch_json(
                creator_url.as_str(),
                RequestConfig {
                    cookie_path: ctx.cookie_path,
                    cookie_domain: Some("tiktok.com"),
                    headers: vec![("Referer", &profile_url)],
                    ..Default::default()
                },
                ctx.cancel,
            )
            .await
        {
            Ok(v) => Some(v),
            Err(e) => {
                if ctx.cancel.is_cancelled() {
                    return Err(anyhow!("Aborted"));
                }
                if api_err.is_none() {
                    api_err = Some(e.to_string());
                }
                None
            }
        };

        let mut items: Vec<serde_json::Value> = res
            .as_ref()
            .and_then(|v| v.get("itemList"))
            .and_then(|l| l.as_array())
            .cloned()
            .unwrap_or_default();
        let mut next_cursor = String::new();

        if !items.is_empty() {
            if let Some(ct) = items.last().and_then(|i| json_i64(i.get("createTime"))) {
                next_cursor = (ct * 1000).to_string();
            }
            let more_flag = res
                .as_ref()
                .and_then(|v| {
                    v.get("hasMorePrevious")
                        .or_else(|| v.get("hasMore"))
                        .and_then(|b| b.as_bool())
                })
                .unwrap_or(false);
            has_more = more_flag && !next_cursor.is_empty() && next_cursor != cursor;
        } else {
            let post_url = Url::parse_with_params(
                "https://www.tiktok.com/api/post/item_list/",
                &[
                    ("aid", "1988"),
                    ("app_name", "tiktok_web"),
                    ("device_platform", "web_pc"),
                    ("channel", "tiktok_web"),
                    ("device_id", &device_id),
                    ("secUid", &sec_uid),
                    ("count", "30"),
                    ("cursor", &cursor),
                    ("post_item_list_request_type", "0"),
                ],
            )?;
            let post_res = match http
                .fetch_json(
                    post_url.as_str(),
                    RequestConfig {
                        cookie_path: ctx.cookie_path,
                        cookie_domain: Some("tiktok.com"),
                        headers: vec![("Referer", &profile_url)],
                        ..Default::default()
                    },
                    ctx.cancel,
                )
                .await
            {
                Ok(v) => v,
                Err(e) => {
                    if ctx.cancel.is_cancelled() {
                        return Err(anyhow!("Aborted"));
                    }
                    if api_err.is_none() {
                        api_err = Some(e.to_string());
                    }
                    break;
                }
            };
            items = post_res
                .get("itemList")
                .and_then(|l| l.as_array())
                .cloned()
                .unwrap_or_default();
            has_more = post_res
                .get("hasMore")
                .and_then(|b| b.as_bool())
                .unwrap_or(false);
            next_cursor = post_res
                .get("cursor")
                .and_then(|v| {
                    v.as_str()
                        .map(ToString::to_string)
                        .or_else(|| v.as_i64().map(|n| n.to_string()))
                })
                .unwrap_or_else(|| "0".to_string());
        }

        if items.is_empty() {
            break;
        }

        let mut reached_since = false;
        for raw_item in &items {
            for item in parse_tiktok_item(raw_item, clean_username) {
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

        if reached_since {
            ctx.set_checkpoint("timeline", None).await;
            break;
        }

        cursor = if next_cursor.is_empty() {
            "0".to_string()
        } else {
            next_cursor
        };
        if has_more && cursor != "0" {
            ctx.set_checkpoint("timeline", Some(&cursor)).await;
        } else {
            ctx.set_checkpoint("timeline", None).await;
        }

        if has_more && !ctx.skip_sleep {
            sleep_jitter(1000, Some(2000), ctx.cancel).await?;
        }
    }

    if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }
    if report.items_emitted == 0 {
        if let Some(err) = api_err {
            return Err(anyhow!("TikTok Tier-1 failed for @{clean_username}: {err}"));
        }
    }
    if report.items_emitted > 0
        || matches!(ctx.sub_dir, SubDir::All | SubDir::Photos | SubDir::Videos)
    {
        report.completed_cleanly = report.items_emitted > 0;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_slardar_waf_challenge() {
        let base_bytes = b"salt-prefix";
        let nonce = "42";
        let mut hasher = Sha256::new();
        hasher.update(base_bytes);
        hasher.update(nonce.as_bytes());
        let expected = hasher.finalize();

        let b64 = &base64::engine::general_purpose::STANDARD;
        let payload = serde_json::json!({
            "v": {
                "a": b64.encode(base_bytes),
                "c": b64.encode(expected),
            }
        });
        let cs_val = b64.encode(payload.to_string().as_bytes());
        let html = format!(
            r#"<div id="cs" class="{cs_val}"></div><div id="wci" class="_wafchallengeid"></div><div id="rci" class="tt_rci"></div><div id="rs" class="rs_tok"></div>"#
        );

        let solved = solve_waf_challenge(&html).expect("WAF solved");
        assert_eq!(solved[0].0, "_wafchallengeid");
        assert_eq!(solved[1], ("tt_rci".to_string(), "rs_tok".to_string()));
        let decoded: serde_json::Value =
            serde_json::from_slice(&decode_b64_unpadded(&solved[0].1).unwrap()).unwrap();
        let solved_nonce =
            String::from_utf8(decode_b64_unpadded(decoded["d"].as_str().unwrap()).unwrap())
                .unwrap();
        assert_eq!(solved_nonce, "42");
    }

    #[test]
    fn parses_rehydration_carousel_and_video_items() {
        let html = r#"<html><script id="__UNIVERSAL_DATA_FOR_REHYDRATION__" type="application/json">{"__DEFAULT_SCOPE__":{"webapp.user-detail":{"userInfo":{"user":{"secUid":"MS4wLjABAAAA_test_secuid_0000000000000000000000"}},"itemList":[{"id":"7001","createTime":1700000000,"desc":"Slide #fun","imagePost":{"images":[{"imageURL":{"urlList":["https://cdn.example/p1.jpg"]}},{"displayImage":{"urlList":["https://cdn.example/p2.jpg"]}}]}},{"id":"7002","createTime":1700000100,"desc":"Clip","video":{"playAddr":"https://cdn.example/v.mp4","width":1080,"height":1920}}]}}}</script></html>"#;
        let scope = parse_rehydration_json(html).unwrap();
        let list = scope["webapp.user-detail"]["itemList"].as_array().unwrap();
        let first = parse_tiktok_item(&list[0], "alice");
        assert_eq!(first.len(), 2);
        assert_eq!(first[0].id, "7001_1");
        assert_eq!(first[0].media_type, MediaType::Photo);
        assert_eq!(first[1].carousel_total, Some(2));
        let second = parse_tiktok_item(&list[1], "alice");
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].media_type, MediaType::Video);
        assert_eq!(second[0].width, Some(1080));
    }
}
