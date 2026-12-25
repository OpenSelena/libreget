use anyhow::anyhow;
use reqwest::header::HeaderMap;
use url::Url;

pub async fn resolve_redirect(client: &reqwest::Client, url: &str) -> anyhow::Result<String> {
    let response = client.get(url).send().await?;

    let final_url = response.url().to_string();

    if final_url == url {
        return Err(anyhow!("Nenhum redirect encontrado para {}", url));
    }

    Ok(final_url)
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RedirectError {
    #[error("bad redirect url: {0}")]
    BadUrl(String),
    #[error("https downgrade rejected: {0}")]
    Downgrade(String),
    #[error("redirect target disallowed: {0}")]
    DisallowedHost(String),
    #[error("exceeded max redirect hops ({0})")]
    TooManyHops(usize),
    #[error("{0}")]
    Http(String),
}

const CROSS_ORIGIN_ALLOWLIST: &[&str] = &[
    "referer",
    "origin",
    "user-agent",
    "accept",
    "accept-language",
    "range",
];

pub fn is_private_host(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Ipv4(ip)) => !crate::core::egress::is_public(ip.into()),
        Some(url::Host::Ipv6(ip)) => !crate::core::egress::is_public(ip.into()),
        Some(url::Host::Domain(host)) => {
            let host = host.trim_end_matches('.');
            host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local")
        }
        None => true,
    }
}

pub fn same_origin(a: &Url, b: &Url) -> bool {
    a.scheme().eq_ignore_ascii_case(b.scheme())
        && a.host_str()
            .zip(b.host_str())
            .is_some_and(|(x, y)| x.eq_ignore_ascii_case(y))
        && a.port_or_known_default() == b.port_or_known_default()
}

pub fn filter_cross_origin_headers(headers: &HeaderMap) -> HeaderMap {
    let mut out = HeaderMap::new();
    for (name, value) in headers {
        if CROSS_ORIGIN_ALLOWLIST.contains(&name.as_str()) {
            out.append(name.clone(), value.clone());
        }
    }
    out
}

pub fn has_sensitive_headers(headers: &HeaderMap) -> bool {
    headers
        .keys()
        .any(|name| !CROSS_ORIGIN_ALLOWLIST.contains(&name.as_str()))
}

fn is_downgrade(current: &Url, next: &Url) -> bool {
    current.scheme() == "https" && next.scheme() == "http"
}

/// Sends a request following redirects manually, confined by `validate_hop`.
///
/// The `client` must be built with `redirect::Policy::none()`: reqwest's own
/// redirect following is disabled so every hop passes through the checks
/// here (scheme, userinfo, downgrade, `validate_hop`, cross-origin header
/// filtering and method rewriting for 301/302/303).
pub async fn send_confined<F>(
    client: &reqwest::Client,
    mut method: reqwest::Method,
    start_url: &str,
    mut headers: HeaderMap,
    mut body: Option<Vec<u8>>,
    max_hops: usize,
    validate_hop: F,
) -> Result<reqwest::Response, RedirectError>
where
    F: Fn(&Url) -> Result<(), String>,
{
    let mut current = Url::parse(start_url).map_err(|e| RedirectError::BadUrl(e.to_string()))?;
    if !matches!(current.scheme(), "http" | "https")
        || !current.username().is_empty()
        || current.password().is_some()
    {
        return Err(RedirectError::DisallowedHost(format!(
            "unsupported scheme: {}",
            current.scheme()
        )));
    }
    validate_hop(&current).map_err(RedirectError::DisallowedHost)?;

    for hop in 0..=max_hops {
        let mut req = client.request(method.clone(), current.clone());
        req = req.headers(headers.clone());
        if let Some(ref payload) = body {
            req = req.body(payload.clone());
        }
        let resp = req
            .send()
            .await
            .map_err(|e| RedirectError::Http(e.without_url().to_string()))?;
        let status = resp.status();
        if !matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
            return Ok(resp);
        }
        let Some(loc) = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
        else {
            return Ok(resp);
        };
        if hop == max_hops {
            return Err(RedirectError::TooManyHops(max_hops));
        }
        let next = current
            .join(loc)
            .map_err(|e| RedirectError::BadUrl(e.to_string()))?;
        if !matches!(next.scheme(), "http" | "https")
            || !next.username().is_empty()
            || next.password().is_some()
        {
            return Err(RedirectError::DisallowedHost(format!(
                "unsupported redirect scheme: {}",
                next.scheme()
            )));
        }
        if is_downgrade(&current, &next) {
            return Err(RedirectError::Downgrade(
                next.origin().ascii_serialization(),
            ));
        }
        validate_hop(&next).map_err(RedirectError::DisallowedHost)?;
        if (status.as_u16() == 303 && method != reqwest::Method::HEAD)
            || (matches!(status.as_u16(), 301 | 302) && method == reqwest::Method::POST)
        {
            method = reqwest::Method::GET;
            body = None;
            headers.remove(reqwest::header::CONTENT_LENGTH);
            headers.remove(reqwest::header::CONTENT_TYPE);
            headers.remove(reqwest::header::TRANSFER_ENCODING);
        }
        if !same_origin(&current, &next) {
            if body.is_some() || !matches!(method, reqwest::Method::GET | reqwest::Method::HEAD) {
                return Err(RedirectError::DisallowedHost(
                    "cannot replay a request across origins".into(),
                ));
            }
            headers = filter_cross_origin_headers(&headers);
        }
        current = next;
    }
    Err(RedirectError::TooManyHops(max_hops))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::header::{HeaderName, HeaderValue};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};

    fn client() -> reqwest::Client {
        reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap()
    }

    #[derive(Debug, Clone)]
    struct Recorded {
        method: String,
        path: String,
        headers: Vec<(String, String)>,
    }

    impl Recorded {
        fn header(&self, name: &str) -> Option<&str> {
            self.headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.as_str())
        }
    }

    struct Reply {
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    }

    impl Reply {
        fn new(status: u16) -> Self {
            Reply {
                status,
                headers: Vec::new(),
                body: Vec::new(),
            }
        }

        fn header(mut self, name: &str, value: &str) -> Self {
            self.headers.push((name.to_string(), value.to_string()));
            self
        }
    }

    async fn spawn_server<F>(handler: F) -> (String, Arc<Mutex<Vec<Recorded>>>)
    where
        F: Fn(&Recorded) -> Reply + Send + Sync + 'static,
    {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let log: Arc<Mutex<Vec<Recorded>>> = Arc::new(Mutex::new(Vec::new()));
        let handler = Arc::new(handler);
        let server_log = log.clone();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    break;
                };
                let handler = handler.clone();
                let server_log = server_log.clone();
                tokio::spawn(async move {
                    let mut reader = tokio::io::BufReader::new(stream);
                    let mut first = String::new();
                    if reader.read_line(&mut first).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let mut parts = first.split_whitespace();
                    let method = parts.next().unwrap_or("").to_string();
                    let path = parts.next().unwrap_or("").to_string();
                    let mut headers: Vec<(String, String)> = Vec::new();
                    let mut content_length: usize = 0;
                    loop {
                        let mut line = String::new();
                        let n = reader.read_line(&mut line).await.unwrap_or(0);
                        if n == 0 || line == "\r\n" || line == "\n" {
                            break;
                        }
                        if let Some((k, v)) = line.split_once(':') {
                            let name = k.trim().to_string();
                            let value = v.trim().to_string();
                            if name.eq_ignore_ascii_case("content-length") {
                                content_length = value.parse().unwrap_or(0);
                            }
                            headers.push((name, value));
                        }
                    }
                    if content_length > 0 {
                        let mut body = vec![0u8; content_length];
                        let _ = reader.read_exact(&mut body).await;
                    }
                    let recorded = Recorded {
                        method,
                        path,
                        headers,
                    };
                    let reply = handler(&recorded);
                    server_log.lock().unwrap().push(recorded);
                    let reason = match reply.status {
                        200 => "OK",
                        302 => "Found",
                        303 => "See Other",
                        307 => "Temporary Redirect",
                        308 => "Permanent Redirect",
                        _ => "",
                    };
                    let mut response = format!(
                        "HTTP/1.1 {} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
                        reply.status,
                        reason,
                        reply.body.len()
                    );
                    for (k, v) in &reply.headers {
                        response.push_str(&format!("{k}: {v}\r\n"));
                    }
                    response.push_str("\r\n");
                    let mut stream = reader.into_inner();
                    let _ = stream.write_all(response.as_bytes()).await;
                    let _ = stream.write_all(&reply.body).await;
                });
            }
        });
        (format!("http://{addr}/"), log)
    }

    #[test]
    fn is_private_host_rejects_mapped_link_local_cgnat_and_local() {
        for raw in [
            "http://[::ffff:127.0.0.1]:47720/mcp",
            "http://[::ffff:169.254.169.254]/latest",
            "http://[fe80::1]/admin",
            "http://100.64.0.1/internal",
            "http://printer.local/",
            "http://127.0.0.1:47720/",
            "http://localhost:8080/",
            "http://app.localhost/",
        ] {
            let u = Url::parse(raw).unwrap();
            assert!(is_private_host(&u), "expected private: {raw}");
        }
        assert!(!is_private_host(
            &Url::parse("https://example.com/").unwrap()
        ));
        assert!(!is_private_host(&Url::parse("https://1.1.1.1/").unwrap()));
    }

    #[test]
    fn same_origin_compares_scheme_host_and_port() {
        let a = Url::parse("https://Example.com/path").unwrap();
        let same = Url::parse("https://example.com:443/other").unwrap();
        assert!(same_origin(&a, &same));
        let downgrade = Url::parse("http://example.com/path").unwrap();
        assert!(!same_origin(&a, &downgrade));
        let other_port = Url::parse("https://example.com:8443/path").unwrap();
        assert!(!same_origin(&a, &other_port));
        let other_host = Url::parse("https://other.example.com/path").unwrap();
        assert!(!same_origin(&a, &other_host));
    }

    #[test]
    fn https_to_http_is_a_downgrade() {
        let https = Url::parse("https://example.com/a").unwrap();
        let http = Url::parse("http://example.com/a").unwrap();
        assert!(is_downgrade(&https, &http));
        assert!(!is_downgrade(&http, &https));
        assert!(!is_downgrade(&https, &https));
    }

    #[test]
    fn cross_origin_filter_strips_custom_auth_and_cookie_but_keeps_range() {
        let mut h = HeaderMap::new();
        h.insert(
            HeaderName::from_static("x-udemy-authorization"),
            HeaderValue::from_static("Bearer secret"),
        );
        h.insert(
            HeaderName::from_static("authorization"),
            HeaderValue::from_static("Bearer secret"),
        );
        h.insert(
            HeaderName::from_static("cookie"),
            HeaderValue::from_static("sid=1"),
        );
        h.insert(
            HeaderName::from_static("if-range"),
            HeaderValue::from_static("\"etag-1\""),
        );
        h.insert(
            HeaderName::from_static("range"),
            HeaderValue::from_static("bytes=0-1023"),
        );
        h.insert(
            HeaderName::from_static("user-agent"),
            HeaderValue::from_static("LibreGet"),
        );
        assert!(has_sensitive_headers(&h));
        let filtered = filter_cross_origin_headers(&h);
        assert!(!filtered.contains_key("x-udemy-authorization"));
        assert!(!filtered.contains_key("authorization"));
        assert!(!filtered.contains_key("cookie"));
        assert!(!filtered.contains_key("if-range"));
        assert_eq!(filtered.get("range").unwrap(), "bytes=0-1023");
        assert_eq!(filtered.get("user-agent").unwrap(), "LibreGet");
        assert!(!has_sensitive_headers(&filtered));
    }

    #[tokio::test]
    async fn sensitive_headers_never_cross_origins() {
        let (target, log) = spawn_server(|_| Reply::new(200)).await;
        let (source, _) = spawn_server(move |_| Reply::new(302).header("Location", &target)).await;
        let mut h = HeaderMap::new();
        h.insert("x-udemy-authorization", HeaderValue::from_static("private"));
        h.insert("range", HeaderValue::from_static("bytes=0-1"));
        let resp = send_confined(&client(), reqwest::Method::GET, &source, h, None, 3, |_| {
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(resp.status().as_u16(), 200);
        let log = log.lock().unwrap();
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].header("range"), Some("bytes=0-1"));
        assert!(log[0].header("x-udemy-authorization").is_none());
    }

    #[tokio::test]
    async fn private_redirect_hop_is_rejected_before_sending() {
        let (source, log) = spawn_server(|_| {
            Reply::new(302).header("Location", "http://169.254.169.254/latest/meta-data")
        })
        .await;
        let start = Url::parse(&source).unwrap();
        let err = send_confined(
            &client(),
            reqwest::Method::GET,
            &source,
            HeaderMap::new(),
            None,
            5,
            move |url| {
                if url != &start && is_private_host(url) {
                    return Err("private host".to_string());
                }
                Ok(())
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, RedirectError::DisallowedHost(_)), "{err:?}");
        assert_eq!(log.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn see_other_drops_post_body_and_preserves_head() {
        let (source, log) = spawn_server(|req| {
            if req.path == "/after" {
                Reply::new(200)
            } else {
                Reply::new(303).header("Location", "/after")
            }
        })
        .await;
        let mut h = HeaderMap::new();
        h.insert(
            reqwest::header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        send_confined(
            &client(),
            reqwest::Method::POST,
            &source,
            h,
            Some(b"{}".to_vec()),
            3,
            |_| Ok(()),
        )
        .await
        .unwrap();
        send_confined(
            &client(),
            reqwest::Method::HEAD,
            &source,
            HeaderMap::new(),
            None,
            3,
            |_| Ok(()),
        )
        .await
        .unwrap();
        let log = log.lock().unwrap();
        assert_eq!(log[0].method, "POST");
        assert_eq!(log[1].method, "GET");
        assert!(log[1].header("content-type").is_none());
        assert!(log[1].header("content-length").is_none());
        assert_eq!(log[2].method, "HEAD");
        assert_eq!(log[3].method, "HEAD");
    }

    #[tokio::test]
    async fn bad_start_scheme_and_userinfo_fail() {
        let err = send_confined(
            &client(),
            reqwest::Method::GET,
            "file:///invalid",
            HeaderMap::new(),
            None,
            2,
            |_| Ok(()),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, RedirectError::DisallowedHost(_)));
        let err = send_confined(
            &client(),
            reqwest::Method::GET,
            "https://user:pass@example.com/",
            HeaderMap::new(),
            None,
            2,
            |_| Ok(()),
        )
        .await
        .unwrap_err();
        assert!(matches!(err, RedirectError::DisallowedHost(_)));
    }
}
