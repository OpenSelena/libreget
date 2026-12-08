use crate::errors::{ErrorCode, Failure};
use crate::tools::{Tool, Toolbox};
use crate::tr;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashSet;
use std::time::Duration;

pub const MAX_RESULTS: u32 = 50;

#[derive(Debug, Clone, Default)]
pub struct SearchOptions {
    pub query: String,
    pub platform: String,
    pub max_results: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SearchHit {
    pub id: String,
    pub title: String,
    pub url: String,
    pub uploader: String,
    pub duration: Option<f64>,
    pub thumbnail_url: Option<String>,
    pub platform: String,
    pub query: String,
}

pub fn search_prefix(platform: &str) -> &'static str {
    match platform.trim().to_ascii_lowercase().as_str() {
        "soundcloud" => "scsearch",
        _ => "ytsearch",
    }
}

pub async fn search(tools: &Toolbox, opts: &SearchOptions) -> anyhow::Result<Vec<SearchHit>> {
    let query = opts.query.trim();
    if query.is_empty() {
        anyhow::bail!("search query is empty");
    }
    let n = opts.max_results.clamp(1, MAX_RESULTS);
    let prefix = search_prefix(&opts.platform);
    let mut cmd = tools.command(Tool::YtDlp)?;
    cmd.args([
        "--flat-playlist",
        "--dump-json",
        "--no-warnings",
        "--socket-timeout",
        "12",
    ]);
    cmd.arg(format!("{prefix}{n}:{query}"));

    let timeout_secs = if n > 20 { 30 } else { 20 };
    let out = tokio::time::timeout(
        Duration::from_secs(timeout_secs),
        crate::tools::output(&mut cmd),
    )
    .await
    .map_err(|_| {
        anyhow::Error::new(Failure::new(
            ErrorCode::Network,
            tr!("读取视频信息太久了，网络可能不稳定"),
            format!("search timed out: {query}"),
        ))
    })?
    .map_err(|e| anyhow::anyhow!("Failed to run yt-dlp search: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("Search failed: {}", stderr.trim());
    }
    Ok(parse_hits(&String::from_utf8_lossy(&out.stdout), opts))
}

fn str_field(json: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .filter_map(|k| json.get(*k).and_then(Value::as_str))
        .map(str::trim)
        .find(|s| !s.is_empty())
        .map(str::to_string)
}

fn normalize_url(raw: String) -> String {
    if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw
    }
}

fn thumbnail_of(json: &Value, id: &str, platform: &str) -> Option<String> {
    json.get("thumbnails")
        .and_then(Value::as_array)
        .and_then(|arr| {
            arr.iter()
                .rev()
                .filter_map(|t| t.get("url").and_then(Value::as_str))
                .map(str::trim)
                .find(|s| !s.is_empty())
                .map(str::to_string)
        })
        .or_else(|| str_field(json, &["thumbnail"]))
        .map(normalize_url)
        .or_else(|| {
            (platform != "soundcloud").then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
        })
}

fn hit_from(json: &Value, opts: &SearchOptions) -> Option<SearchHit> {
    let id = str_field(json, &["id"])?;
    let platform = opts.platform.trim();
    let platform = if platform.is_empty() {
        "youtube".to_string()
    } else {
        platform.to_ascii_lowercase()
    };
    let url = match str_field(json, &["webpage_url", "url"]) {
        Some(u) if u.starts_with("http://") || u.starts_with("https://") => u,
        _ => format!("https://www.youtube.com/watch?v={id}"),
    };
    Some(SearchHit {
        title: str_field(json, &["title"]).unwrap_or_else(|| "Untitled".into()),
        uploader: str_field(json, &["uploader", "channel", "uploader_id"]).unwrap_or_default(),
        duration: json.get("duration").and_then(Value::as_f64),
        thumbnail_url: thumbnail_of(json, &id, &platform),
        platform,
        query: opts.query.trim().to_string(),
        id,
        url,
    })
}

pub fn parse_hits(stdout: &str, opts: &SearchOptions) -> Vec<SearchHit> {
    let mut seen = HashSet::new();
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line.trim()).ok())
        .filter_map(|json| hit_from(&json, opts))
        .filter(|hit| seen.insert(hit.id.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_NDJSON: &str = r#"{"id":"bNKdlnoAqIs","title":"JENNIE - Mantra (Official Video)","url":"https://www.youtube.com/watch?v=bNKdlnoAqIs","channel":"JENNIE","duration":148.0,"thumbnails":[{"url":"https://i.ytimg.com/vi/bNKdlnoAqIs/hq720.jpg"}]}
not valid json
{"id":"x2","title":"Mantra Acoustic","url":"x2","uploader":"LiveStage","duration":205.0}
{"id":"bNKdlnoAqIs","title":"Duplicate","duration":148.0}
{"title":"missing id"}"#;

    #[test]
    fn parses_dedupes_and_falls_back_to_watch_and_ytimg_urls() {
        let opts = SearchOptions {
            query: " Mantra ".into(),
            platform: "youtube".into(),
            max_results: 6,
        };
        let hits = parse_hits(SAMPLE_NDJSON, &opts);
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].title, "JENNIE - Mantra (Official Video)");
        assert_eq!(hits[0].uploader, "JENNIE");
        assert_eq!(hits[0].duration, Some(148.0));
        assert_eq!(
            hits[0].thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/bNKdlnoAqIs/hq720.jpg")
        );
        assert_eq!(hits[0].query, "Mantra");
        assert_eq!(hits[1].url, "https://www.youtube.com/watch?v=x2");
        assert_eq!(
            hits[1].thumbnail_url.as_deref(),
            Some("https://i.ytimg.com/vi/x2/hqdefault.jpg")
        );
    }

    #[test]
    fn soundcloud_prefix_and_default_platform() {
        assert_eq!(search_prefix("soundcloud"), "scsearch");
        assert_eq!(search_prefix("SoundCloud"), "scsearch");
        assert_eq!(search_prefix(""), "ytsearch");
        assert_eq!(search_prefix("youtube"), "ytsearch");
    }
}
