use crate::filters::format_iso_utc;
use crate::{MediaItem, MediaType};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CarouselInfo {
    pub id: String,
    pub index: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaMetadataSidecar {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub url: String,
    pub filename: String,
    #[serde(rename = "type")]
    pub media_type: MediaType,
    pub extension: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iso_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    pub hashtags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carousel: Option<CarouselInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<serde_json::Value>,
    pub extracted_at: String,
}

fn hashtag_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"#([\p{L}\p{N}_]+)").unwrap())
}

pub fn extract_hashtags(caption: Option<&str>) -> Vec<String> {
    let Some(text) = caption else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut tags = Vec::new();
    for caps in hashtag_regex().captures_iter(text) {
        if let Some(m) = caps.get(1) {
            let tag = m.as_str().to_string();
            if seen.insert(tag.clone()) {
                tags.push(tag);
            }
        }
    }
    tags
}

pub fn build_metadata_sidecar(
    item: &MediaItem,
    final_filename: &str,
    fallback_platform: Option<&str>,
    fallback_author: Option<&str>,
) -> MediaMetadataSidecar {
    let hashtags = extract_hashtags(item.caption.as_deref());
    let clean_ext = item.extension.trim_start_matches('.');
    let extension = if clean_ext.is_empty() {
        match item.media_type {
            MediaType::Video => "mp4".to_string(),
            MediaType::Photo => "jpg".to_string(),
        }
    } else {
        clean_ext.to_string()
    };
    let iso_date = item.date.map(format_iso_utc);
    let now_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let carousel = match (&item.carousel_id, item.carousel_index, item.carousel_total) {
        (Some(id), Some(index), Some(total)) => Some(CarouselInfo {
            id: id.clone(),
            index,
            total,
        }),
        _ => None,
    };

    MediaMetadataSidecar {
        id: item.id.clone(),
        platform: item
            .platform
            .map(|p| p.as_str().to_string())
            .or_else(|| fallback_platform.map(ToString::to_string)),
        author: item
            .author
            .clone()
            .or_else(|| fallback_author.map(ToString::to_string)),
        url: item.url.clone(),
        filename: final_filename.to_string(),
        media_type: item.media_type,
        extension,
        caption: item.caption.clone().filter(|s| !s.is_empty()),
        date: item.date,
        iso_date,
        width: item.width,
        height: item.height,
        thumbnail_url: item.thumbnail_url.clone(),
        hashtags,
        carousel,
        metadata: item.metadata.clone(),
        extracted_at: format_iso_utc(now_secs),
    }
}

pub async fn write_metadata_sidecar(sidecar_path: &Path, sidecar: &MediaMetadataSidecar) {
    let Ok(json) = serde_json::to_string_pretty(sidecar) else {
        return;
    };
    let tmp = sidecar_path.with_extension("json.tmp");
    if tokio::fs::write(&tmp, json).await.is_ok() {
        let _ = tokio::fs::rename(&tmp, sidecar_path).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_unicode_distinct_hashtags() {
        let tags = extract_hashtags(Some("Hello #world #rust_lang #world #日本語 #2026"));
        assert_eq!(tags, vec!["world", "rust_lang", "日本語", "2026"]);
    }
}
