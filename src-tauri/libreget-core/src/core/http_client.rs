use std::sync::LazyLock;
use std::sync::RwLock;

use crate::models::settings::ProxySettings;

static GLOBAL_PROXY: LazyLock<RwLock<ProxySettings>> =
    LazyLock::new(|| RwLock::new(ProxySettings::default()));

static CLIENT_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub fn client_epoch() -> u64 {
    CLIENT_EPOCH.load(std::sync::atomic::Ordering::Acquire)
}

pub fn init_proxy(proxy: ProxySettings) {
    if let Ok(mut guard) = GLOBAL_PROXY.write() {
        *guard = proxy;
        CLIENT_EPOCH.fetch_add(1, std::sync::atomic::Ordering::Release);
    }
}

pub fn get_proxy_snapshot() -> ProxySettings {
    GLOBAL_PROXY.read().map(|g| g.clone()).unwrap_or_default()
}

fn build_proxy_url(proxy: &ProxySettings) -> Option<String> {
    if !proxy.enabled || proxy.host.is_empty() {
        return None;
    }
    let scheme = match proxy.proxy_type.as_str() {
        "socks5" => "socks5",
        "https" => "https",
        _ => "http",
    };
    let host_fmt = if proxy.host.parse::<std::net::Ipv6Addr>().is_ok() {
        format!("[{}]", proxy.host)
    } else {
        proxy.host.clone()
    };
    let base = format!("{scheme}://{host_fmt}:{}", proxy.port);
    let mut url = url::Url::parse(&base).ok()?;
    if !proxy.username.is_empty() {
        url.set_username(&proxy.username).ok()?;
        if !proxy.password.is_empty() {
            url.set_password(Some(&proxy.password)).ok()?;
        }
    }
    Some(url.to_string())
}

pub fn proxy_url() -> Option<String> {
    let proxy = get_proxy_snapshot();
    build_proxy_url(&proxy)
}

pub fn apply_proxy(
    builder: reqwest::ClientBuilder,
    proxy: &ProxySettings,
) -> reqwest::ClientBuilder {
    if !proxy.enabled || proxy.host.is_empty() {
        if proxy.bypass_system_proxy {
            return builder.no_proxy();
        }
        return builder;
    }
    match build_proxy_url(proxy).and_then(|u| reqwest::Proxy::all(&u).ok()) {
        Some(p) => builder.proxy(p),
        None => {
            tracing::warn!("invalid proxy configuration; ignoring proxy");
            builder
        }
    }
}

pub fn has_active_proxy() -> bool {
    let p = get_proxy_snapshot();
    p.enabled && !p.host.is_empty()
}

pub(crate) struct PublicResolver;

impl reqwest::dns::Resolve for PublicResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_string();
        Box::pin(async move {
            let public: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), 0))
                .await?
                .filter(|a| crate::core::egress::is_public(a.ip()))
                .collect();
            if public.is_empty() {
                return Err("the host resolves only to private addresses".into());
            }
            Ok(Box::new(public.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

pub fn apply_global_proxy(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    let builder = builder
        .use_rustls_tls()
        .tcp_nodelay(true)
        .tcp_keepalive(Some(std::time::Duration::from_secs(30)));
    let proxy = get_proxy_snapshot();
    apply_proxy(builder, &proxy)
}

/// Like [`apply_global_proxy`], but also attaches [`PublicResolver`] when no
/// proxy is configured, so user-supplied URLs cannot resolve to private
/// addresses. When a proxy is active the resolver is left alone so a local
/// proxy at `127.0.0.1:7890` still connects.
pub fn apply_global_proxy_public(builder: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    let builder = apply_global_proxy(builder);
    if !has_active_proxy() {
        builder.dns_resolver(std::sync::Arc::new(PublicResolver))
    } else {
        builder
    }
}

pub fn inject_ua_header(headers: &mut reqwest::header::HeaderMap, opts_ua: Option<&str>) {
    if let Some(ua) = opts_ua {
        if let Ok(v) = reqwest::header::HeaderValue::from_str(ua) {
            headers.insert(reqwest::header::USER_AGENT, v);
        }
    }
}

pub fn ua_header_map(opts_ua: Option<&str>) -> Option<reqwest::header::HeaderMap> {
    let ua = opts_ua?;
    let value = reqwest::header::HeaderValue::from_str(ua).ok()?;
    let mut headers = reqwest::header::HeaderMap::new();
    headers.insert(reqwest::header::USER_AGENT, value);
    Some(headers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(host: &str, port: u16, username: &str, password: &str) -> ProxySettings {
        ProxySettings {
            enabled: true,
            proxy_type: "http".to_string(),
            host: host.to_string(),
            port,
            username: username.to_string(),
            password: password.to_string(),
            bypass_system_proxy: false,
        }
    }

    #[test]
    fn client_epoch_bumps_on_init_proxy() {
        let before = client_epoch();
        init_proxy(ProxySettings::default());
        assert!(client_epoch() > before);
    }

    #[test]
    fn proxy_url_percent_encodes_userinfo() {
        let proxy = settings("proxy.example.com", 7890, "user@name", "p@ss:w/rd#1");
        let url_str = build_proxy_url(&proxy).expect("proxy url builds");
        let parsed = url::Url::parse(&url_str).expect("proxy url parses");
        assert_eq!(parsed.host_str(), Some("proxy.example.com"));
        assert_eq!(parsed.port(), Some(7890));
        assert!(!url_str.contains("p@ss"), "{url_str}");
        assert!(url_str.contains("%40"), "{url_str}");
        assert!(url_str.contains("%3A"), "{url_str}");
        assert!(url_str.contains("%2F"), "{url_str}");
        assert!(url_str.contains("%23"), "{url_str}");
        assert_eq!(parsed.username(), "user%40name");
        assert_eq!(parsed.password(), Some("p%40ss%3Aw%2Frd%231"));
    }

    #[test]
    fn proxy_url_brackets_bare_ipv6_host() {
        let proxy = settings("::1", 7890, "", "");
        let url_str = build_proxy_url(&proxy).expect("proxy url builds");
        let parsed = url::Url::parse(&url_str).expect("proxy url parses");
        assert_eq!(parsed.port(), Some(7890));
        assert!(url_str.contains("[::1]:7890"), "{url_str}");
    }

    #[test]
    fn bypass_system_proxy_builds_without_proxy_url() {
        let proxy = ProxySettings {
            bypass_system_proxy: true,
            ..ProxySettings::default()
        };
        assert!(build_proxy_url(&proxy).is_none());
        let client = apply_proxy(reqwest::Client::builder(), &proxy)
            .build()
            .expect("client builds with no_proxy");
        let _ = client;
        let mut enabled = settings("proxy.example.com", 7890, "", "");
        enabled.bypass_system_proxy = true;
        assert!(build_proxy_url(&enabled).is_some());
    }

    #[tokio::test]
    async fn public_resolver_rejects_loopback() {
        let client = reqwest::Client::builder()
            .no_proxy()
            .dns_resolver(std::sync::Arc::new(PublicResolver))
            .timeout(std::time::Duration::from_secs(5))
            .build()
            .unwrap();
        let err = client.get("http://localhost:9/").send().await.unwrap_err();
        let mut chain = err.to_string();
        let mut source = std::error::Error::source(&err);
        while let Some(e) = source {
            chain.push_str(&format!(" | {e}"));
            source = e.source();
        }
        assert!(chain.contains("private"), "{chain}");
    }
}
