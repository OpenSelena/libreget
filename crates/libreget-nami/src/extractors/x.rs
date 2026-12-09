use super::{ExtractContext, ExtractReport};
use crate::filters::days_from_civil;
use crate::http::{load_cookies_from_path, sleep_jitter, NamiHttpClient, RequestConfig};
use crate::{MediaItem, MediaType, Platform};
use anyhow::{anyhow, Result};
use regex::Regex;
use reqwest::Method;
use std::collections::HashSet;
use std::sync::OnceLock;
use url::Url;

pub const TWITTER_BEARER_TOKEN: &str =
    "AAAAAAAAAAAAAAAAAAAAANRILgAAAAAAnNwIzUejRCOuH5E6I8xnZz4puTs%3D1Zv7ttfk8LF81IUq16cHjhLTvJu4FA33AGWWjCpTnA";

pub fn twitter_features_json() -> serde_json::Value {
    serde_json::json!({
        "responsive_web_graphql_exclude_directive_enabled": true,
        "verified_phone_label_enabled": false,
        "responsive_web_graphql_timeline_navigation_enabled": true,
        "responsive_web_graphql_skip_user_profile_image_extensions_enabled": false,
        "tweetypie_unmention_optimization_enabled": true,
        "vibe_api_enabled": true,
        "responsive_web_edit_tweet_api_enabled": true,
        "graphql_is_translatable_rweb_tweet_is_translatable_enabled": true,
        "view_counts_everywhere_api_enabled": true,
        "longform_notetweets_consumption_enabled": true,
        "tweet_awards_web_tipping_enabled": false,
        "freedom_of_speech_not_reach_fetch_enabled": true,
        "standardized_nudges_misinfo": true,
        "tweet_with_visibility_results_prefer_gql_limited_actions_policy_enabled": true,
        "interactive_text_enabled": true,
        "responsive_web_text_conversations_enabled": false,
        "longform_notetweets_rich_text_read_enabled": true,
        "longform_notetweets_inline_media_enabled": true,
        "responsive_web_enhance_cards_enabled": false,
        "creator_subscriptions_tweet_preview_api_enabled": true,
        "communities_web_enable_tweet_community_results_fetch": true,
        "c9s_tweet_anatomy_moderator_badge_enabled": true,
        "articles_preview_enabled": true,
        "responsive_web_twitter_article_tweet_consumption_enabled": true,
        "responsive_web_grok_analyze_post_followups_enabled": true,
        "responsive_web_jetfuel_frame": true,
        "responsive_web_grok_share_attachment_enabled": true,
        "responsive_web_grok_analysis_button_from_backend": true,
        "responsive_web_grok_image_annotation_enabled": true,
        "responsive_web_grok_imagine_annotation_enabled": true,
        "profile_label_improvements_pcf_label_in_post_enabled": true,
        "rweb_tipjar_consumption_enabled": true
    })
}

pub fn should_skip_tweet_reply(
    tweet: &serde_json::Value,
    target_user_id: Option<&str>,
    likes_mode: bool,
) -> bool {
    let tweet_res = tweet.get("tweet").unwrap_or(tweet);
    let legacy = tweet_res.get("legacy").unwrap_or(tweet_res);
    let Some(reply_to_user_id) = legacy
        .get("in_reply_to_user_id_str")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    else {
        return false;
    };

    let author_id = legacy
        .get("user_id_str")
        .and_then(|v| v.as_str())
        .or_else(|| {
            tweet_res
                .get("core")
                .and_then(|c| c.get("user_results"))
                .and_then(|u| u.get("result"))
                .and_then(|r| r.get("rest_id"))
                .and_then(|v| v.as_str())
        });

    if !likes_mode {
        if let Some(target_id) = target_user_id {
            return reply_to_user_id != target_id || author_id.is_some_and(|aid| aid != target_id);
        }
        return author_id.is_some_and(|aid| reply_to_user_id != aid);
    }

    !author_id.is_some_and(|aid| reply_to_user_id == aid)
}

/// Parses X's `created_at` strings like `"Wed Oct 10 20:19:24 +0000 2018"` into UTC Unix seconds.
pub fn parse_twitter_created_at(raw: &str) -> Option<i64> {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    if parts.len() < 6 {
        return None;
    }
    let month = match parts[1] {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let day: u32 = parts[2].parse().ok()?;
    let hms: Vec<&str> = parts[3].split(':').collect();
    if hms.len() != 3 {
        return None;
    }
    let h: i64 = hms[0].parse().ok()?;
    let m: i64 = hms[1].parse().ok()?;
    let s: i64 = hms[2].parse().ok()?;
    let year: i64 = parts[5].parse().ok()?;
    let days = days_from_civil(year, month, day)?;
    Some(days * 86_400 + h * 3600 + m * 60 + s)
}

fn size_suffix_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r":[a-zA-Z]+$").unwrap())
}

fn ext_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\.([a-zA-Z0-9]+)(?:$|\?)").unwrap())
}

pub fn parse_tweet_media_entities(tweet: &serde_json::Value, username: &str) -> Vec<MediaItem> {
    let mut items = Vec::new();
    let tweet_res = tweet.get("tweet").unwrap_or(tweet);
    let legacy = tweet_res.get("legacy").unwrap_or(tweet_res);
    let entities = legacy
        .get("extended_entities")
        .and_then(|e| e.get("media"))
        .or_else(|| legacy.get("entities").and_then(|e| e.get("media")))
        .and_then(|m| m.as_array())
        .cloned()
        .unwrap_or_default();

    let tweet_id = tweet_res
        .get("rest_id")
        .or_else(|| legacy.get("id_str"))
        .and_then(|v| v.as_str())
        .unwrap_or("0")
        .to_string();
    let raw_date = legacy
        .get("created_at")
        .and_then(|v| v.as_str())
        .and_then(parse_twitter_created_at);
    let date_prefix = raw_date.map(|d| format!("{d}_")).unwrap_or_default();
    let caption = legacy
        .get("full_text")
        .or_else(|| legacy.get("text"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let total = entities.len() as u32;

    for (idx, media) in entities.iter().enumerate() {
        let sub_index = (idx + 1) as u32;
        let media_id = media.get("id_str").and_then(|v| v.as_str()).unwrap_or("0");
        let base_filename = format!("{username}_{date_prefix}{tweet_id}_{sub_index}");
        let m_type = media
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("photo");
        let carousel_id = if total > 1 {
            Some(tweet_id.clone())
        } else {
            None
        };
        let carousel_index = if total > 1 { Some(sub_index) } else { None };
        let carousel_total = if total > 1 { Some(total) } else { None };

        if m_type == "video" || m_type == "animated_gif" {
            let mut mp4s: Vec<(u64, &str)> = media
                .get("video_info")
                .and_then(|vi| vi.get("variants"))
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter(|v| {
                            v.get("content_type").and_then(|c| c.as_str()) == Some("video/mp4")
                        })
                        .filter_map(|v| {
                            let url = v.get("url").and_then(|u| u.as_str())?;
                            let br = v.get("bitrate").and_then(|b| b.as_u64()).unwrap_or(0);
                            Some((br, url))
                        })
                        .collect()
                })
                .unwrap_or_default();
            mp4s.sort_by(|a, b| b.0.cmp(&a.0));
            if let Some((_, best_url)) = mp4s.first() {
                items.push(MediaItem {
                    id: format!("{tweet_id}_{media_id}"),
                    url: (*best_url).to_string(),
                    filename: base_filename,
                    extension: "mp4".to_string(),
                    media_type: MediaType::Video,
                    caption: caption.clone(),
                    date: raw_date,
                    width: None,
                    height: None,
                    thumbnail_url: media
                        .get("media_url_https")
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string),
                    author: Some(username.to_string()),
                    platform: Some(Platform::X),
                    carousel_id,
                    carousel_index,
                    carousel_total,
                    metadata: None,
                });
            }
        } else if let Some(photo_url) = media.get("media_url_https").and_then(|v| v.as_str()) {
            let clean_url = size_suffix_re().replace(photo_url, "").into_owned();
            let url_with_orig = if clean_url.contains('?') {
                format!("{clean_url}&name=orig")
            } else {
                format!("{clean_url}?name=orig")
            };
            let ext = ext_re()
                .captures(photo_url)
                .and_then(|c| c.get(1))
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|| "jpg".to_string());
            let orig = media.get("original_info");
            items.push(MediaItem {
                id: format!("{tweet_id}_{media_id}"),
                url: url_with_orig,
                filename: base_filename,
                extension: ext,
                media_type: MediaType::Photo,
                caption: caption.clone(),
                date: raw_date,
                width: orig
                    .and_then(|o| o.get("width"))
                    .and_then(|w| w.as_u64())
                    .and_then(|n| u32::try_from(n).ok()),
                height: orig
                    .and_then(|o| o.get("height"))
                    .and_then(|h| h.as_u64())
                    .and_then(|n| u32::try_from(n).ok()),
                thumbnail_url: None,
                author: Some(username.to_string()),
                platform: Some(Platform::X),
                carousel_id,
                carousel_index,
                carousel_total,
                metadata: None,
            });
        }
    }

    items
}

async fn ensure_guest_token(http: &NamiHttpClient, ctx: &ExtractContext<'_>) -> Result<String> {
    let bearer = format!("Bearer {TWITTER_BEARER_TOKEN}");
    let res = http
        .fetch_json(
            "https://api.twitter.com/1.1/guest/activate.json",
            RequestConfig {
                method: Method::POST,
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("x.com"),
                retries: 0,
                timeout_ms: 3000,
                dyn_headers: vec![("Authorization".into(), bearer)],
                ..Default::default()
            },
            ctx.cancel,
        )
        .await?;
    let token = res
        .get("guest_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("Failed to activate X/Twitter guest session"))?
        .to_string();
    http.set_header("x-guest-token", &token);
    Ok(token)
}

async fn fetch_user_rest_id(
    http: &NamiHttpClient,
    username: &str,
    auth_headers: &[(String, String)],
    has_session_auth: bool,
    ctx: &ExtractContext<'_>,
) -> Result<String> {
    if let Some(id) = username.strip_prefix("id:") {
        return Ok(id.to_string());
    }

    if username == "i_history_likes" {
        if let Some(cp) = ctx.cookie_path {
            let mut cookies = load_cookies_from_path(cp, Some("x.com")).await;
            if !cookies.contains_key("twid") {
                cookies = load_cookies_from_path(cp, Some("twitter.com")).await;
            }
            if !cookies.contains_key("twid") {
                cookies = load_cookies_from_path(cp, None).await;
            }
            if let Some(twid) = cookies.get("twid") {
                let decoded = twid.replace("%3D", "=").replace("%22", "");
                let stripped = decoded.trim().trim_matches('"');
                let raw_id = if let Some(rest) = stripped.strip_prefix("u=") {
                    rest
                } else if let Some((_, tail)) = stripped.rsplit_once('=') {
                    tail.trim()
                } else {
                    stripped
                };
                if !raw_id.is_empty()
                    && raw_id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                {
                    return Ok(raw_id.to_string());
                }
            }
        }
        return Err(anyhow!(
            "Authentication required for X/Twitter likes history: missing 'twid' cookie"
        ));
    }

    if !has_session_auth {
        ensure_guest_token(http, ctx).await?;
    } else if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }

    let variables = serde_json::json!({
        "screen_name": username,
        "withSafetyModeUserFields": true,
    })
    .to_string();
    let features = twitter_features_json().to_string();
    let url = Url::parse_with_params(
        "https://x.com/i/api/graphql/ck5KkZ8t5cOmoLssopN99Q/UserByScreenName",
        &[("variables", &variables), ("features", &features)],
    )?;

    if let Ok(res) = http
        .fetch_json(
            url.as_str(),
            RequestConfig {
                cookie_path: ctx.cookie_path,
                cookie_domain: Some("x.com"),
                dyn_headers: auth_headers.to_vec(),
                retries: 0,
                timeout_ms: 4000,
                ..Default::default()
            },
            ctx.cancel,
        )
        .await
    {
        if let Some(rest_id) = res
            .get("data")
            .and_then(|d| d.get("user"))
            .and_then(|u| u.get("result"))
            .and_then(|r| r.get("rest_id"))
            .and_then(|v| v.as_str())
        {
            return Ok(rest_id.to_string());
        }
    }
    if ctx.cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }

    let syndi = Url::parse_with_params(
        "https://cdn.syndication.twimg.com/widgets/followbutton/info.json",
        &[("screen_names", username)],
    )?;
    if let Ok(res) = http
        .fetch_json(
            syndi.as_str(),
            RequestConfig {
                retries: 0,
                timeout_ms: 3000,
                ..Default::default()
            },
            ctx.cancel,
        )
        .await
    {
        if let Some(id_val) = res
            .as_array()
            .and_then(|a| a.first())
            .and_then(|o| o.get("id"))
        {
            if let Some(s) = id_val.as_str() {
                return Ok(s.to_string());
            }
            if let Some(n) = id_val.as_i64() {
                return Ok(n.to_string());
            }
        }
    }

    Err(anyhow!(
        "Failed to resolve X/Twitter user ID for @{username}"
    ))
}

pub async fn extract(client: reqwest::Client, ctx: &ExtractContext<'_>) -> Result<ExtractReport> {
    let username = ctx.profile.username.as_str();
    let is_likes = username == "i_history_likes" || ctx.profile.clean_url.ends_with("/likes");
    let bearer = format!("Bearer {TWITTER_BEARER_TOKEN}");
    let http = NamiHttpClient::with_user_agent(
        client,
        ctx.user_agent,
        vec![
            ("Authorization", &bearer),
            ("Referer", "https://x.com/"),
            ("x-twitter-active-user", "yes"),
            ("x-twitter-client-language", "en"),
        ],
    );

    let mut auth_headers: Vec<(String, String)> = Vec::new();
    let mut has_session_auth = false;
    if let Some(cp) = ctx.cookie_path {
        let mut cookies = load_cookies_from_path(cp, Some("x.com")).await;
        if !cookies.contains_key("ct0") && !cookies.contains_key("auth_token") {
            let tw = load_cookies_from_path(cp, Some("twitter.com")).await;
            for (k, v) in tw {
                cookies.entry(k).or_insert(v);
            }
        }
        if let Some(ct0) = cookies.get("ct0") {
            auth_headers.push(("x-csrf-token".into(), ct0.clone()));
        }
        if cookies.contains_key("auth_token") {
            has_session_auth = true;
            auth_headers.push(("x-twitter-auth-type".into(), "OAuth2Session".into()));
        }
    }

    ctx.progress(
        if is_likes { "Likes" } else { "Profile" },
        0,
        if is_likes {
            "Fetching liked posts from X...".to_string()
        } else {
            format!("Fetching X profile @{username}...")
        },
    );

    let user_id = fetch_user_rest_id(&http, username, &auth_headers, has_session_auth, ctx).await?;
    let endpoint = if is_likes {
        "https://x.com/i/api/graphql/TGEKkJG_meudeaFcqaxM-Q/Likes"
    } else {
        "https://x.com/i/api/graphql/jCRhbOzdgOHp6u9H4g2tEg/UserMedia"
    };

    let mut cursor = ctx.initial_cursor("timeline").map(ToString::to_string);
    let mut visited = HashSet::new();
    let mut report = ExtractReport::default();
    let features = twitter_features_json().to_string();

    loop {
        if ctx.cancel.is_cancelled() {
            break;
        }
        let mut vars = serde_json::json!({
            "userId": user_id,
            "count": 50,
            "includePromotedContent": false,
            "withClientEventToken": false,
            "withBirdwatchNotes": false,
            "withVoice": true,
        });
        if let Some(ref c) = cursor {
            if !visited.insert(c.clone()) {
                break;
            }
            vars["cursor"] = serde_json::Value::String(c.clone());
        }

        let url = Url::parse_with_params(
            endpoint,
            &[("variables", &vars.to_string()), ("features", &features)],
        )?;

        let res = match http
            .fetch_json(
                url.as_str(),
                RequestConfig {
                    cookie_path: ctx.cookie_path,
                    cookie_domain: Some("x.com"),
                    dyn_headers: auth_headers.clone(),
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
                if report.items_emitted == 0 {
                    return Err(e);
                }
                break;
            }
        };

        if let Some(errors) = res.get("errors").and_then(|e| e.as_array()) {
            if !errors.is_empty()
                && res
                    .get("data")
                    .and_then(|d| d.get("user"))
                    .and_then(|u| u.get("result"))
                    .is_none()
            {
                let msg = errors[0]
                    .get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("GraphQL query failed");
                return Err(anyhow!("X/Twitter API error: {msg}"));
            }
        }

        let instructions = res
            .get("data")
            .and_then(|d| d.get("user"))
            .and_then(|u| u.get("result"))
            .and_then(|r| r.get("timeline_v2"))
            .and_then(|t| t.get("timeline"))
            .and_then(|t| t.get("instructions"))
            .and_then(|i| i.as_array())
            .cloned()
            .unwrap_or_default();

        let mut new_cursor: Option<String> = None;
        let mut page_tweets = 0u32;
        let mut page_items = 0u32;
        let mut reached_since = false;

        for inst in &instructions {
            let entries: Vec<&serde_json::Value> = inst
                .get("entries")
                .and_then(|e| e.as_array())
                .map(|a| a.iter().collect())
                .unwrap_or_else(|| inst.get("entry").into_iter().collect());

            for entry in entries {
                if entry
                    .get("entryId")
                    .and_then(|v| v.as_str())
                    .is_some_and(|s| s.starts_with("cursor-bottom-"))
                {
                    new_cursor = entry
                        .get("content")
                        .and_then(|c| c.get("value"))
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string);
                    continue;
                }

                let Some(tweet_content) = entry
                    .get("content")
                    .and_then(|c| c.get("itemContent"))
                    .and_then(|i| i.get("tweet_results"))
                    .and_then(|t| t.get("result"))
                else {
                    continue;
                };
                page_tweets += 1;

                if ctx.skip_replies
                    && should_skip_tweet_reply(tweet_content, Some(&user_id), is_likes)
                {
                    continue;
                }

                for item in parse_tweet_media_entities(tweet_content, username) {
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
                    report.items_emitted += 1;
                    page_items += 1;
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
                break;
            }
        }

        if reached_since
            || new_cursor.is_none()
            || new_cursor.as_deref() == cursor.as_deref()
            || (page_tweets == 0 && page_items == 0)
        {
            ctx.set_checkpoint("timeline", None).await;
            break;
        }

        cursor = new_cursor;
        if let Some(ref c) = cursor {
            ctx.set_checkpoint("timeline", Some(c)).await;
        }
        if !ctx.skip_sleep {
            sleep_jitter(1500, Some(2500), ctx.cancel).await?;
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
    fn filters_third_party_replies_keeps_self_threads() {
        let top = serde_json::json!({"legacy": {"user_id_str": "10"}});
        let self_reply =
            serde_json::json!({"legacy": {"user_id_str": "10", "in_reply_to_user_id_str": "10"}});
        let other_reply =
            serde_json::json!({"legacy": {"user_id_str": "10", "in_reply_to_user_id_str": "99"}});

        assert!(!should_skip_tweet_reply(&top, Some("10"), false));
        assert!(!should_skip_tweet_reply(&self_reply, Some("10"), false));
        assert!(should_skip_tweet_reply(&other_reply, Some("10"), false));
        assert!(!should_skip_tweet_reply(&self_reply, Some("999"), true));
        assert!(should_skip_tweet_reply(&other_reply, Some("999"), true));
    }

    #[test]
    fn picks_highest_bitrate_mp4_and_orig_photo() {
        let tweet = serde_json::json!({
            "rest_id": "888",
            "legacy": {
                "created_at": "Wed Oct 10 20:19:24 +0000 2018",
                "full_text": "hello",
                "extended_entities": {
                    "media": [
                        {
                            "id_str": "m1",
                            "type": "video",
                            "media_url_https": "https://pbs.twimg.com/thumb.jpg",
                            "video_info": {
                                "variants": [
                                    {"content_type": "application/x-mpegURL", "url": "https://v.m3u8"},
                                    {"content_type": "video/mp4", "bitrate": 832000, "url": "https://v_low.mp4"},
                                    {"content_type": "video/mp4", "bitrate": 2176000, "url": "https://v_hd.mp4"}
                                ]
                            }
                        },
                        {
                            "id_str": "m2",
                            "type": "photo",
                            "media_url_https": "https://pbs.twimg.com/media/abc.png:large",
                            "original_info": {"width": 1200, "height": 800}
                        }
                    ]
                }
            }
        });
        let parsed = parse_tweet_media_entities(&tweet, "elon");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].url, "https://v_hd.mp4");
        assert_eq!(parsed[0].date, Some(1_539_202_764));
        assert_eq!(
            parsed[1].url,
            "https://pbs.twimg.com/media/abc.png?name=orig"
        );
        assert_eq!(parsed[1].carousel_total, Some(2));
    }
}
