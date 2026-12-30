//! Shared host-side network guard for external URLs.
//!
//! Plugin HTTP requests (`plugins::http`) and host-side audio/cover downloads
//! use the same policy: only http/https, loopback/private/link-local/unspecified
//! and other non-public addresses are blocked after DNS resolution, resolved
//! public addresses are pinned to prevent DNS rebinding, and every redirect
//! hop is re-validated.

use crate::CoreError;
use reqwest::blocking::Response;
use reqwest::header::HeaderMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

pub(crate) const MAX_REDIRECTS: usize = 5;

/// True when an IP address is loopback, private, link-local, unspecified,
/// multicast, broadcast or CGNAT. Plugins and host downloads may never reach
/// these.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_ipv4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_blocked_ipv4(mapped);
            }
            let segments = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (segments[0] & 0xfe00) == 0xfc00 // unique local fc00::/7
                || (segments[0] & 0xffc0) == 0xfe80 // link-local fe80::/10
                || (segments[0] & 0xffc0) == 0xfec0 // site-local fec0::/10 (deprecated)
                || (segments[0] == 0x2001 && segments[1] == 0x0db8) // documentation
        }
    }
}

fn is_blocked_ipv4(ip: Ipv4Addr) -> bool {
    let octets = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || (octets[0] == 100 && (octets[1] & 0xc0) == 64) // CGNAT 100.64.0.0/10
        || octets[0] == 0 // "this network" 0.0.0.0/8
}

/// True when `host` is `localhost` (or a `.localhost` subdomain) or a literal
/// loopback/private/link-local IP address. Does not perform DNS resolution.
pub(crate) fn host_is_blocked_name(host: &str) -> bool {
    let lower = host.trim().trim_end_matches('.').to_ascii_lowercase();
    let unbracketed = lower
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&lower);
    if unbracketed == "localhost" || unbracketed.ends_with(".localhost") {
        return true;
    }
    if let Ok(ip) = unbracketed.parse::<IpAddr>() {
        return is_blocked_ip(ip);
    }
    false
}

/// Why a host could not be resolved to a safe connection target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HostResolveError {
    /// The host is (or resolves to) a loopback/private/link-local address.
    Blocked(String),
    /// DNS lookup failed or returned no addresses.
    Resolve(String),
}

/// Validate the host address and resolve it when needed. Returns `None` when
/// no pinning is needed (literal IP or test escape hatch), otherwise the
/// first resolved address to pin in the HTTP client.
pub(crate) fn resolve_safe_host(
    host: &str,
    port: u16,
    allow_private_network: bool,
) -> Result<Option<SocketAddr>, HostResolveError> {
    if allow_private_network {
        return Ok(None);
    }
    if host_is_blocked_name(host) {
        return Err(HostResolveError::Blocked(format!(
            "禁止访问本机、内网或链路本地地址：{host}"
        )));
    }
    let unbracketed = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if unbracketed.parse::<IpAddr>().is_ok() {
        return Ok(None);
    }
    let addrs: Vec<SocketAddr> = (unbracketed.as_str(), port)
        .to_socket_addrs()
        .map_err(|e| {
            HostResolveError::Resolve(format!("解析主机地址失败（{host}）：{e}"))
        })?
        .collect();
    if addrs.is_empty() {
        return Err(HostResolveError::Resolve(format!(
            "无法解析主机地址：{host}"
        )));
    }
    if addrs.iter().any(|addr| is_blocked_ip(addr.ip())) {
        return Err(HostResolveError::Blocked(format!(
            "禁止访问本机、内网或链路本地地址：{host}"
        )));
    }
    Ok(addrs.first().copied())
}

/// Options for a guarded GET request.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GuardedGetOptions {
    pub connect_timeout: Duration,
    pub total_timeout: Duration,
    /// Escape hatch for local mock servers in tests. Production code keeps
    /// this `false`.
    pub allow_private_network: bool,
}

fn parse_http_url(url: &str) -> Result<reqwest::Url, CoreError> {
    let parsed = reqwest::Url::parse(url.trim())
        .map_err(|_| CoreError::InvalidInput("地址不是有效的 http/https URL".into()))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(CoreError::InvalidInput(
            "地址不是有效的 http/https URL".into(),
        ));
    }
    Ok(parsed)
}

fn validate_request_url(
    url: &reqwest::Url,
    allow_private_network: bool,
) -> Result<Option<SocketAddr>, CoreError> {
    let host = url
        .host_str()
        .ok_or_else(|| CoreError::InvalidInput("地址缺少主机名".into()))?;
    let port = url.port_or_known_default().unwrap_or_else(|| {
        if url.scheme() == "https" {
            443
        } else {
            80
        }
    });
    resolve_safe_host(host, port, allow_private_network).map_err(|err| match err {
        HostResolveError::Blocked(message) => CoreError::InvalidInput(message),
        HostResolveError::Resolve(message) => CoreError::Network(message),
    })
}

fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Perform a guarded HTTP GET, following up to [`MAX_REDIRECTS`] redirects
/// manually so every hop is re-validated against the private-network policy.
pub(crate) fn get(
    url: &str,
    headers: HeaderMap,
    options: GuardedGetOptions,
) -> Result<Response, CoreError> {
    let mut url = parse_http_url(url)?;
    let deadline = Instant::now() + options.total_timeout;
    let mut redirects = 0usize;
    loop {
        let pinned = validate_request_url(&url, options.allow_private_network)?;
        let host = url.host_str().unwrap_or_default().to_string();
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|duration| !duration.is_zero())
            .ok_or_else(|| CoreError::Network("请求超时".into()))?;
        let connect_timeout = options.connect_timeout.min(remaining);
        crate::ensure_rustls_provider();
        let mut client_builder = reqwest::blocking::Client::builder()
            .connect_timeout(connect_timeout)
            .timeout(remaining)
            .user_agent(crate::model::APP_USER_AGENT)
            .redirect(reqwest::redirect::Policy::none());
        if let Some(addr) = pinned {
            client_builder = client_builder.resolve(&host, addr);
        }
        let client = client_builder
            .build()
            .map_err(|e| CoreError::Network(format!("创建 HTTP 客户端失败：{e}")))?;
        let response = client
            .get(url.clone())
            .headers(headers.clone())
            .send()
            .map_err(|e| {
                if e.is_timeout() || Instant::now() >= deadline {
                    CoreError::Network("请求超时".into())
                } else {
                    CoreError::Network(format!("网络请求失败：{e}"))
                }
            })?;
        let status = response.status().as_u16();
        if is_redirect(status) {
            if let Some(location) = response.headers().get(reqwest::header::LOCATION) {
                if redirects >= MAX_REDIRECTS {
                    return Err(CoreError::Network(format!(
                        "重定向次数超过上限（{MAX_REDIRECTS} 次）"
                    )));
                }
                let location = location
                    .to_str()
                    .map_err(|_| CoreError::Network("重定向 Location 头无效".into()))?;
                let next = url
                    .join(location)
                    .map_err(|e| CoreError::Network(format!("重定向地址无效：{e}")))?;
                if !matches!(next.scheme(), "http" | "https") || next.host_str().is_none() {
                    return Err(CoreError::InvalidInput(
                        "重定向地址不是有效的 http/https URL".into(),
                    ));
                }
                url = next;
                redirects += 1;
                continue;
            }
        }
        return Ok(response);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{resp, MockServer};
    use std::io::Read;

    #[test]
    fn blocks_loopback_private_and_literal_addresses() {
        for host in [
            "127.0.0.1",
            "localhost",
            "sub.localhost",
            "[::1]",
            "::1",
            "10.0.0.1",
            "192.168.1.1",
            "169.254.169.254",
            "0.0.0.0",
            "100.64.0.1",
            "fe80::1",
            "fd00::1",
        ] {
            assert!(host_is_blocked_name(host), "host {host}");
            let err = resolve_safe_host(host, 80, false).unwrap_err();
            match err {
                HostResolveError::Blocked(message) => {
                    assert!(message.contains("禁止访问"), "{host}: {message}");
                }
                other => panic!("host {host}: expected Blocked, got {other:?}"),
            }
        }
        // Public literal IPs and IPv6 addresses pass without pinning.
        for host in ["93.184.216.34", "2606:2800:220:1:248:1893:25c8:1946"] {
            assert!(!host_is_blocked_name(host), "host {host}");
            assert_eq!(resolve_safe_host(host, 80, false).unwrap(), None);
        }
        // Escape hatch allows local mock servers in tests only.
        assert_eq!(resolve_safe_host("127.0.0.1", 80, true).unwrap(), None);
        assert_eq!(resolve_safe_host("localhost", 80, true).unwrap(), None);
    }

    #[test]
    fn get_rejects_unsafe_urls_before_connecting() {
        let options = GuardedGetOptions {
            connect_timeout: Duration::from_millis(200),
            total_timeout: Duration::from_millis(500),
            allow_private_network: false,
        };
        for url in [
            "http://127.0.0.1:9/x",
            "http://localhost:9/x",
            "http://[::1]:9/x",
            "http://10.0.0.1/x",
            "http://192.168.1.1/x",
            "http://169.254.169.254/latest/meta-data",
            "http://0.0.0.0/x",
            "http://sub.localhost/x",
        ] {
            let err = get(url, HeaderMap::new(), options).unwrap_err();
            assert!(
                err.to_string().contains("禁止访问"),
                "url {url}: {err}"
            );
        }
        for url in ["file:///etc/passwd", "ftp://example.com/a.mp3", "not a url"] {
            let err = get(url, HeaderMap::new(), options).unwrap_err();
            assert!(
                err.to_string().contains("http"),
                "url {url}: {err}"
            );
        }
        // Redirect hops are validated with the same policy.
        let blocked_redirect = parse_http_url("http://127.0.0.1/x").unwrap();
        let err = validate_request_url(&blocked_redirect, false).unwrap_err();
        assert!(err.to_string().contains("禁止访问"), "{err}");
        let local_name = parse_http_url("http://localhost/x").unwrap();
        assert!(validate_request_url(&local_name, false).is_err());
    }

    #[test]
    fn escape_hatch_allows_local_mock_server_and_follows_redirects() {
        let server = MockServer::start();
        server.add("/hello", resp(200, "text/plain", "hello"));
        server.add(
            "/redirect",
            resp(302, "text/plain", "").with_header("Location", "/hello"),
        );
        let options = GuardedGetOptions {
            connect_timeout: Duration::from_millis(500),
            total_timeout: Duration::from_secs(2),
            allow_private_network: true,
        };
        let mut response = get(&server.url("/hello"), HeaderMap::new(), options).unwrap();
        assert_eq!(response.status().as_u16(), 200);
        let mut body = String::new();
        response.read_to_string(&mut body).unwrap();
        assert_eq!(body, "hello");

        let response = get(&server.url("/redirect"), HeaderMap::new(), options).unwrap();
        assert_eq!(response.status().as_u16(), 200);
        assert_eq!(response.url().path(), "/hello");

        let strict = GuardedGetOptions {
            allow_private_network: false,
            ..options
        };
        let err = get(&server.url("/hello"), HeaderMap::new(), strict).unwrap_err();
        assert!(err.to_string().contains("禁止访问"), "{err}");
    }
}
