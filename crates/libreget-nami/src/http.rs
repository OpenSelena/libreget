use crate::next_random_u64;
use anyhow::{anyhow, Context, Result};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::Method;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn default_chrome_headers() -> Vec<(&'static str, &'static str)> {
    vec![
        ("User-Agent", DEFAULT_USER_AGENT),
        (
            "sec-ch-ua",
            "\"Google Chrome\";v=\"131\", \"Chromium\";v=\"131\", \"Not_A Brand\";v=\"24\"",
        ),
        ("sec-ch-ua-mobile", "?0"),
        ("sec-ch-ua-platform", "\"Windows\""),
        ("Accept", "*/*"),
        ("Accept-Language", "en-US,en;q=0.9"),
    ]
}

/// Builds coherent default headers for an arbitrary browser UA without leaking mismatched Windows hints.
pub fn headers_for_user_agent(ua: &str) -> Vec<(String, String)> {
    let trimmed = ua.trim();
    if trimmed.is_empty() || trimmed == DEFAULT_USER_AGENT {
        return default_chrome_headers()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
    }
    let mut out = vec![
        ("User-Agent".to_string(), trimmed.to_string()),
        ("Accept".to_string(), "*/*".to_string()),
        ("Accept-Language".to_string(), "en-US,en;q=0.9".to_string()),
    ];
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("chrome/") && !lower.contains("edg/") {
        if lower.contains("android") {
            out.push(("sec-ch-ua-mobile".to_string(), "?1".to_string()));
            out.push(("sec-ch-ua-platform".to_string(), "\"Android\"".to_string()));
        } else if lower.contains("windows") {
            out.push(("sec-ch-ua-mobile".to_string(), "?0".to_string()));
            out.push(("sec-ch-ua-platform".to_string(), "\"Windows\"".to_string()));
        }
    }
    out
}

pub fn domain_matches(line_domain: &str, filter_domain: &str) -> bool {
    let clean_domain = filter_domain
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let line_clean = line_domain
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    if clean_domain.is_empty() || line_clean.is_empty() {
        return false;
    }
    line_clean == clean_domain
        || line_clean.ends_with(&format!(".{clean_domain}"))
        || (clean_domain.ends_with(&format!(".{line_clean}")) && line_clean.contains('.'))
}

pub fn parse_netscape_cookies(
    content: &str,
    filter_domain: Option<&str>,
) -> BTreeMap<String, String> {
    let mut cookies = BTreeMap::new();
    for raw_line in content.lines() {
        let mut line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(stripped) = line.strip_prefix("#HttpOnly_") {
            line = stripped;
        } else if line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 7 {
            if let Some(domain) = filter_domain {
                if !domain_matches(parts[0], domain) {
                    continue;
                }
            }
            let name = parts[5].trim();
            if !name.is_empty() {
                cookies.insert(name.to_string(), parts[6].to_string());
            }
        }
    }
    cookies
}

pub async fn load_cookies_from_path(
    path: &Path,
    filter_domain: Option<&str>,
) -> BTreeMap<String, String> {
    let Ok(content) = tokio::fs::read_to_string(path).await else {
        return BTreeMap::new();
    };
    parse_netscape_cookies(&content, filter_domain)
}

pub fn format_cookie_header(cookies: &BTreeMap<String, String>) -> String {
    cookies
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn strip_xssi_prefix(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix(")]}',") {
        return rest.trim_start();
    }
    let after_for = trimmed.trim_start_matches(|c: char| c.is_whitespace());
    if let Some(rest) = after_for.strip_prefix("for") {
        let rest = rest.trim_start();
        if let Some(rest) = rest.strip_prefix('(') {
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix(";;") {
                let rest = rest.trim_start();
                if let Some(rest) = rest.strip_prefix(')') {
                    let rest = rest.trim_start();
                    if let Some(rest) = rest.strip_prefix(';') {
                        return rest.trim_start();
                    }
                }
            }
        }
    }
    trimmed
}

pub async fn sleep_jitter(
    min_ms: u64,
    max_ms: Option<u64>,
    cancel: &CancellationToken,
) -> Result<()> {
    let ms = match max_ms {
        Some(max) if max > min_ms => min_ms + (next_random_u64() % (max - min_ms)),
        _ => min_ms,
    };
    if ms == 0 {
        return Ok(());
    }
    if cancel.is_cancelled() {
        return Err(anyhow!("Aborted"));
    }
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err(anyhow!("Aborted")),
        _ = tokio::time::sleep(Duration::from_millis(ms)) => Ok(()),
    }
}

#[derive(Debug, Clone)]
pub struct RequestConfig<'a> {
    pub method: Method,
    pub body: Option<String>,
    pub headers: Vec<(&'a str, &'a str)>,
    pub dyn_headers: Vec<(String, String)>,
    pub cookie_path: Option<&'a Path>,
    pub cookie_domain: Option<&'a str>,
    pub retries: u32,
    pub retry_delay_ms: u64,
    pub timeout_ms: u64,
}

impl Default for RequestConfig<'_> {
    fn default() -> Self {
        Self {
            method: Method::GET,
            body: None,
            headers: Vec::new(),
            dyn_headers: Vec::new(),
            cookie_path: None,
            cookie_domain: None,
            retries: 1,
            retry_delay_ms: 1000,
            timeout_ms: 10_000,
        }
    }
}

#[derive(Clone)]
pub struct NamiHttpClient {
    client: reqwest::Client,
    default_headers: Arc<Mutex<BTreeMap<String, String>>>,
    default_cookies: Arc<Mutex<BTreeMap<String, String>>>,
    cookie_cache: Arc<Mutex<BTreeMap<String, BTreeMap<String, String>>>>,
}

impl NamiHttpClient {
    pub fn new(client: reqwest::Client, headers: Vec<(&str, &str)>) -> Self {
        Self::with_user_agent(client, None, headers)
    }

    pub fn with_user_agent(
        client: reqwest::Client,
        user_agent: Option<&str>,
        headers: Vec<(&str, &str)>,
    ) -> Self {
        let mut hdr_map = BTreeMap::new();
        let base = match user_agent.map(str::trim).filter(|u| !u.is_empty()) {
            Some(ua) => headers_for_user_agent(ua),
            None => default_chrome_headers()
                .into_iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
        };
        for (k, v) in base {
            hdr_map.insert(k, v);
        }
        for (k, v) in headers {
            hdr_map.insert(k.to_string(), v.to_string());
        }
        Self {
            client,
            default_headers: Arc::new(Mutex::new(hdr_map)),
            default_cookies: Arc::new(Mutex::new(BTreeMap::new())),
            cookie_cache: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    pub fn raw(&self) -> &reqwest::Client {
        &self.client
    }

    pub fn set_cookie(&self, name: &str, value: &str) {
        if let Ok(mut g) = self.default_cookies.lock() {
            g.insert(name.to_string(), value.to_string());
        }
    }

    pub fn set_header(&self, name: &str, value: &str) {
        if let Ok(mut g) = self.default_headers.lock() {
            g.insert(name.to_string(), value.to_string());
        }
    }

    pub async fn get_cached_cookies(
        &self,
        path: &Path,
        domain: Option<&str>,
    ) -> BTreeMap<String, String> {
        let cache_key = format!("{}::{}", path.display(), domain.unwrap_or(""));
        if let Ok(g) = self.cookie_cache.lock() {
            if let Some(found) = g.get(&cache_key) {
                return found.clone();
            }
        }
        let loaded = load_cookies_from_path(path, domain).await;
        if let Ok(mut g) = self.cookie_cache.lock() {
            g.insert(cache_key, loaded.clone());
        }
        loaded
    }

    pub async fn send(
        &self,
        url: &str,
        cfg: RequestConfig<'_>,
        cancel: &CancellationToken,
    ) -> Result<reqwest::Response> {
        let mut merged_cookies = self
            .default_cookies
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        if let Some(cp) = cfg.cookie_path {
            let from_file = self.get_cached_cookies(cp, cfg.cookie_domain).await;
            for (k, v) in from_file {
                merged_cookies.insert(k, v);
            }
        }

        let mut header_map = HeaderMap::new();
        if let Ok(defaults) = self.default_headers.lock() {
            for (k, v) in defaults.iter() {
                if let (Ok(hn), Ok(hv)) = (
                    HeaderName::from_bytes(k.as_bytes()),
                    HeaderValue::from_str(v),
                ) {
                    header_map.insert(hn, hv);
                }
            }
        }
        for (k, v) in &cfg.headers {
            if let (Ok(hn), Ok(hv)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                header_map.insert(hn, hv);
            }
        }
        for (k, v) in &cfg.dyn_headers {
            if let (Ok(hn), Ok(hv)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                header_map.insert(hn, hv);
            }
        }
        if !merged_cookies.is_empty() {
            let cookie_str = format_cookie_header(&merged_cookies);
            if let Ok(hv) = HeaderValue::from_str(&cookie_str) {
                header_map.insert(reqwest::header::COOKIE, hv);
            }
        }

        let mut last_err: Option<anyhow::Error> = None;
        for attempt in 0..=cfg.retries {
            if cancel.is_cancelled() {
                return Err(anyhow!("Aborted"));
            }

            let mut builder = self
                .client
                .request(cfg.method.clone(), url)
                .headers(header_map.clone())
                .timeout(Duration::from_millis(cfg.timeout_ms));
            if let Some(ref body) = cfg.body {
                builder = builder.body(body.clone());
            }

            let send_res = tokio::select! {
                biased;
                _ = cancel.cancelled() => return Err(anyhow!("Aborted")),
                r = builder.send() => r,
            };

            match send_res {
                Ok(resp) => {
                    let status = resp.status();
                    if status.as_u16() == 429 && attempt < cfg.retries {
                        drop(resp);
                        let backoff = cfg
                            .retry_delay_ms
                            .saturating_mul(attempt as u64 + 1)
                            .min(2500);
                        sleep_jitter(backoff, None, cancel).await?;
                        continue;
                    }
                    if status.is_server_error() && attempt < cfg.retries {
                        drop(resp);
                        let backoff = cfg
                            .retry_delay_ms
                            .saturating_mul(attempt as u64 + 1)
                            .min(2000);
                        sleep_jitter(backoff, None, cancel).await?;
                        continue;
                    }
                    return Ok(resp);
                }
                Err(e) => {
                    last_err = Some(anyhow!(e));
                    if cancel.is_cancelled() {
                        return Err(anyhow!("Aborted"));
                    }
                    if attempt < cfg.retries {
                        let backoff = cfg.retry_delay_ms.saturating_mul(attempt as u64 + 1);
                        sleep_jitter(backoff, None, cancel).await?;
                    }
                }
            }
        }

        Err(last_err.unwrap_or_else(|| anyhow!("Request failed for {url}")))
    }

    pub async fn fetch_text(
        &self,
        url: &str,
        cfg: RequestConfig<'_>,
        cancel: &CancellationToken,
    ) -> Result<String> {
        let resp = self.send(url, cfg, cancel).await?;
        let status = resp.status();
        if !status.is_success() {
            return Err(anyhow!(
                "HTTP {} ({}) for {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or(""),
                url
            ));
        }
        tokio::select! {
            biased;
            _ = cancel.cancelled() => Err(anyhow!("Aborted")),
            res = resp.text() => res.context("read HTTP response text"),
        }
    }

    pub async fn fetch_json(
        &self,
        url: &str,
        mut cfg: RequestConfig<'_>,
        cancel: &CancellationToken,
    ) -> Result<serde_json::Value> {
        if !cfg
            .headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("accept"))
        {
            cfg.headers
                .push(("Accept", "application/json, text/plain, */*"));
        }
        let text = self.fetch_text(url, cfg, cancel).await?;
        let cleaned = strip_xssi_prefix(&text);
        serde_json::from_str(cleaned).with_context(|| format!("parse JSON from {url}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_user_agent_avoids_windows_client_hints() {
        let android_ua = "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36";
        let headers = headers_for_user_agent(android_ua);
        assert!(headers
            .iter()
            .any(|(k, v)| k == "sec-ch-ua-platform" && v == "\"Android\""));
        assert!(headers
            .iter()
            .any(|(k, v)| k == "sec-ch-ua-mobile" && v == "?1"));
        assert!(!headers.iter().any(|(_, v)| v.contains("Windows")));
    }

    #[test]
    fn parses_netscape_cookies_with_domain_and_httponly() {
        let raw = "\
# Netscape HTTP Cookie File
.instagram.com\tTRUE\t/\tTRUE\t1999999999\tcsrftoken\tabc123
#HttpOnly_.instagram.com\tTRUE\t/\tTRUE\t1999999999\tsessionid\tsess_val
.tiktok.com\tTRUE\t/\tTRUE\t1999999999\tttwid\txyz
";
        let ig = parse_netscape_cookies(raw, Some("instagram.com"));
        assert_eq!(ig.get("csrftoken").map(String::as_str), Some("abc123"));
        assert_eq!(ig.get("sessionid").map(String::as_str), Some("sess_val"));
        assert!(!ig.contains_key("ttwid"));
    }

    #[test]
    fn strips_xssi_prefixes_cleanly() {
        assert_eq!(strip_xssi_prefix("for (;;);{\"ok\":true}"), "{\"ok\":true}");
        assert_eq!(strip_xssi_prefix(")]}',\n{\"ok\":1}"), "{\"ok\":1}");
    }
}
