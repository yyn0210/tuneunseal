//! Host-mediated HTTP requests for plugins (`tuneunseal.http_request`).
//!
//! Plugins never get direct network access: every request goes through the
//! host client, is limited to http/https, must match the manifest's
//! `permissions.network_hosts` on every redirect hop, and is bounded in
//! timeout, body size and redirect count.

use crate::plugins::audit::{AuditEntry, AuditLog};
use crate::plugins::manifest::{host_allowed, host_matches, PluginManifest};
use crate::plugins::permissions::{
    GrantMode, PermissionPrompter, PermissionRequest, PluginGrants,
};
use crate::plugins::PluginErrorInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs};
use std::time::{Duration, Instant};

pub const MAX_HTTP_HEADERS: usize = 32;
pub const MAX_HTTP_HEADER_NAME: usize = 64;
pub const MAX_HTTP_HEADER_VALUE: usize = 4096;
pub const MAX_HTTP_BODY_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_HTTP_REDIRECTS: usize = 5;

/// Limits applied to every plugin HTTP request.
#[derive(Clone, Debug)]
pub struct HttpPolicy {
    pub connect_timeout: Duration,
    pub timeout: Duration,
    /// Maximum response body size in bytes (capped at [`MAX_HTTP_BODY_BYTES`]).
    pub max_response_bytes: usize,
    pub max_redirects: usize,
    pub max_request_body_bytes: usize,
    /// Escape hatch for local mock servers in tests. Production code keeps
    /// this `false`, which blocks loopback, private, link-local, unspecified
    /// and multicast addresses before connecting and pins the resolved
    /// public address to prevent DNS rebinding.
    pub allow_private_network: bool,
}

impl Default for HttpPolicy {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(5),
            timeout: Duration::from_secs(15),
            max_response_bytes: MAX_HTTP_BODY_BYTES,
            max_redirects: MAX_HTTP_REDIRECTS,
            max_request_body_bytes: 1024 * 1024,
            allow_private_network: false,
        }
    }
}

/// True when an IP address is loopback, private, link-local, unspecified,
/// multicast, broadcast or CGNAT. Plugins may never reach these.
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

fn host_is_local_name(host: &str) -> bool {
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

/// Validate the host address and resolve it when needed. Returns `None` when
/// no pinning is needed (literal IP or test escape hatch), otherwise the
/// first resolved address to pin in the HTTP client.
fn resolve_safe_address(
    host: &str,
    port: u16,
    policy: &HttpPolicy,
) -> Result<Option<SocketAddr>, PluginErrorInfo> {
    if policy.allow_private_network {
        return Ok(None);
    }
    if host_is_local_name(host) {
        return Err(err(
            "blocked_address",
            format!("禁止访问本机、内网或链路本地地址：{host}"),
        ));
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
        .map_err(|e| err("http_error", format!("解析主机地址失败（{host}）：{e}")))?
        .collect();
    if addrs.is_empty() {
        return Err(err("http_error", format!("无法解析主机地址：{host}")));
    }
    if addrs.iter().any(|addr| is_blocked_ip(addr.ip())) {
        return Err(err(
            "blocked_address",
            format!("禁止访问本机、内网或链路本地地址：{host}"),
        ));
    }
    Ok(addrs.first().copied())
}

/// Determine the effective grant mode for `host` across all manifest host
/// patterns that match it. The most restrictive matching mode wins.
pub fn effective_network_mode(
    manifest: &PluginManifest,
    grants: &PluginGrants,
    host: &str,
) -> GrantMode {
    let mut mode = GrantMode::Allow;
    let mut matched = false;
    for pattern in &manifest.permissions.network_hosts {
        if host_matches(host, pattern) {
            matched = true;
            let grant = grants.network_mode(pattern);
            mode = match (mode, grant) {
                (_, GrantMode::Deny) => GrantMode::Deny,
                (GrantMode::Deny, _) => GrantMode::Deny,
                (GrantMode::Ask, _) | (_, GrantMode::Ask) => GrantMode::Ask,
                _ => GrantMode::Allow,
            };
        }
    }
    if matched {
        mode
    } else {
        GrantMode::Deny
    }
}

impl HttpPolicy {
    pub fn clamped(mut self) -> Self {
        self.max_response_bytes = self.max_response_bytes.min(MAX_HTTP_BODY_BYTES);
        self.max_redirects = self.max_redirects.min(MAX_HTTP_REDIRECTS);
        self.max_request_body_bytes = self.max_request_body_bytes.min(MAX_HTTP_BODY_BYTES);
        if self.timeout.is_zero() {
            self.timeout = Duration::from_millis(1);
        }
        if self.connect_timeout.is_zero() {
            self.connect_timeout = Duration::from_millis(1);
        }
        self
    }
}

/// Request object accepted by the host import:
/// `{"method":"GET","url":"https://...","headers":{"k":"v"},"body":"..."}`.
#[derive(Clone, Debug, Deserialize)]
struct RawHttpRequest {
    #[serde(default)]
    method: Option<String>,
    url: String,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    body: Option<String>,
}

/// Response payload placed in the `data` field of the host envelope:
/// `{"ok":true,"data":{"status":200,"headers":{...},"body":"...","final_url":"..."}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpResponseData {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: String,
    pub final_url: String,
}

impl HttpResponseData {
    pub fn to_envelope(&self) -> serde_json::Value {
        serde_json::json!({ "ok": true, "data": self })
    }
}

fn err(code: &str, message: impl Into<String>) -> PluginErrorInfo {
    PluginErrorInfo {
        code: code.to_string(),
        message: message.into(),
    }
}

fn forbidden_request_header(name: &str) -> bool {
    matches!(
        name,
        "host"
            | "content-length"
            | "connection"
            | "transfer-encoding"
            | "upgrade"
            | "proxy-connection"
            | "keep-alive"
            | "te"
            | "trailer"
    )
}

fn valid_header_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_HTTP_HEADER_NAME
        && name.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

fn validate_url_syntax(url: &reqwest::Url) -> Result<String, PluginErrorInfo> {
    let scheme = url.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(err(
            "unsupported_scheme",
            format!("仅允许 http/https 协议，不能请求 {scheme}"),
        ));
    }
    let host = url
        .host_str()
        .ok_or_else(|| err("invalid_request", "请求地址缺少主机名"))?
        .to_string();
    Ok(host)
}

fn parse_and_validate_request(
    request_json: &str,
    policy: &HttpPolicy,
) -> Result<(String, reqwest::Url, BTreeMap<String, String>, Option<String>), PluginErrorInfo> {
    let raw: RawHttpRequest = serde_json::from_str(request_json)
        .map_err(|e| err("invalid_request", format!("HTTP 请求格式无效：{e}")))?;

    let method = raw
        .method
        .as_deref()
        .unwrap_or("GET")
        .trim()
        .to_ascii_uppercase();
    if !matches!(method.as_str(), "GET" | "POST" | "HEAD") {
        return Err(err(
            "invalid_request",
            format!("不支持的 HTTP 方法：{method}（仅支持 GET/POST/HEAD）"),
        ));
    }

    if raw.headers.len() > MAX_HTTP_HEADERS {
        return Err(err(
            "invalid_request",
            format!("请求头过多（最多 {MAX_HTTP_HEADERS} 项）"),
        ));
    }
    let mut headers = BTreeMap::new();
    for (name, value) in raw.headers {
        let lower = name.trim().to_ascii_lowercase();
        if !valid_header_name(&lower) {
            return Err(err("invalid_request", format!("请求头名称无效：{name}")));
        }
        if forbidden_request_header(&lower) {
            return Err(err(
                "invalid_request",
                format!("不允许设置请求头：{lower}"),
            ));
        }
        if value.len() > MAX_HTTP_HEADER_VALUE
            || value.contains('\r')
            || value.contains('\n')
            || value.contains('\0')
        {
            return Err(err("invalid_request", format!("请求头 {lower} 的值无效或过长")));
        }
        headers.insert(lower, value);
    }

    if let Some(body) = &raw.body {
        if method == "GET" || method == "HEAD" {
            return Err(err(
                "invalid_request",
                format!("{method} 请求不能包含请求体"),
            ));
        }
        if body.len() > policy.max_request_body_bytes {
            return Err(err(
                "invalid_request",
                format!(
                    "请求体超过大小上限（{} 字节）",
                    policy.max_request_body_bytes
                ),
            ));
        }
    }

    let url = reqwest::Url::parse(raw.url.trim())
        .map_err(|e| err("invalid_request", format!("请求地址无效：{e}")))?;
    validate_url_syntax(&url)?;

    Ok((method, url, headers, raw.body))
}

fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn request_timeout_error(policy: &HttpPolicy) -> PluginErrorInfo {
    err(
        "timeout",
        format!("HTTP 请求超时（{} 毫秒）", policy.timeout.as_millis()),
    )
}

fn read_body_limited(
    mut response: reqwest::blocking::Response,
    max_bytes: usize,
    deadline: Instant,
    policy: &HttpPolicy,
) -> Result<Vec<u8>, PluginErrorInfo> {
    let mut out = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        match response.read(&mut chunk) {
            Ok(0) => return Ok(out),
            Ok(n) => {
                if out.len().saturating_add(n) > max_bytes {
                    return Err(err(
                        "response_too_large",
                        format!("响应体超过大小上限（{max_bytes} 字节）"),
                    ));
                }
                out.extend_from_slice(&chunk[..n]);
            }
            Err(e) => {
                if Instant::now() >= deadline
                    || matches!(
                        e.kind(),
                        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                    )
                {
                    return Err(request_timeout_error(policy));
                }
                return Err(err("http_error", format!("读取响应失败：{e}")));
            }
        }
    }
}

fn prefix_redirect_error(mut e: PluginErrorInfo) -> PluginErrorInfo {
    if e.code == "host_not_allowed" {
        e.message = format!(
            "重定向目标{}",
            e.message
                .strip_prefix("插件未获授权访问")
                .unwrap_or(&e.message)
        );
    } else {
        e.message = format!("重定向目标：{}", e.message);
    }
    e
}

fn record_http_audit(
    audit: Option<&AuditLog>,
    plugin_id: &str,
    host: &str,
    decision: &str,
    detail: Option<&str>,
) {
    if let Some(audit) = audit {
        let mut entry = AuditEntry::new(plugin_id, "http", host, decision);
        if let Some(detail) = detail {
            entry = entry.with_detail(detail);
        }
        audit.record(entry);
    }
}

fn execute_http_request_with<F>(
    policy: &HttpPolicy,
    request_json: &str,
    mut authorize: F,
) -> Result<HttpResponseData, PluginErrorInfo>
where
    F: FnMut(&str) -> Result<(), PluginErrorInfo>,
{
    let policy = policy.clone().clamped();
    let (mut method, mut url, mut headers, mut body) =
        parse_and_validate_request(request_json, &policy)?;
    let initial_host = validate_url_syntax(&url)?;
    authorize(&initial_host)?;

    let deadline = Instant::now() + policy.timeout;
    let mut redirects = 0usize;

    loop {
        let host = validate_url_syntax(&url)?;
        let port = url.port_or_known_default().unwrap_or_else(|| {
            if url.scheme() == "https" {
                443
            } else {
                80
            }
        });
        let pinned = resolve_safe_address(&host, port, &policy)?;

        let remaining = deadline
            .checked_duration_since(Instant::now())
            .filter(|d| !d.is_zero())
            .ok_or_else(|| request_timeout_error(&policy))?;
        let connect_timeout = policy.connect_timeout.min(remaining);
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
            .map_err(|e| err("http_error", format!("创建 HTTP 客户端失败：{e}")))?;

        let reqwest_method = reqwest::Method::from_bytes(method.as_bytes())
            .map_err(|e| err("invalid_request", format!("HTTP 方法无效：{e}")))?;
        let mut builder = client.request(reqwest_method, url.clone());
        for (name, value) in &headers {
            builder = builder.header(name, value);
        }
        if let Some(body) = &body {
            builder = builder.body(body.clone());
        }

        let response = builder.send().map_err(|e| {
            if e.is_timeout() || Instant::now() >= deadline {
                request_timeout_error(&policy)
            } else {
                err("http_error", format!("HTTP 请求失败：{e}"))
            }
        })?;

        let status = response.status().as_u16();
        if is_redirect(status) {
            if let Some(location) = response.headers().get(reqwest::header::LOCATION) {
                let location = location
                    .to_str()
                    .map_err(|_| err("invalid_response", "重定向 Location 头无效"))?;
                if redirects >= policy.max_redirects {
                    return Err(err(
                        "too_many_redirects",
                        format!("重定向次数超过上限（{} 次）", policy.max_redirects),
                    ));
                }
                let next = url
                    .join(location)
                    .map_err(|e| err("invalid_response", format!("重定向地址无效：{e}")))?;
                let next_host = validate_url_syntax(&next).map_err(prefix_redirect_error)?;
                authorize(&next_host).map_err(prefix_redirect_error)?;
                if !next_host.eq_ignore_ascii_case(&host) {
                    // Never forward caller-supplied credentials to a different host.
                    headers.retain(|name, _| {
                        !matches!(
                            name.as_str(),
                            "authorization" | "cookie" | "proxy-authorization"
                        )
                    });
                }
                match status {
                    303 => {
                        if method != "HEAD" {
                            method = "GET".to_string();
                            body = None;
                            headers.remove("content-type");
                        }
                    }
                    301 | 302 => {
                        if method == "POST" {
                            method = "GET".to_string();
                            body = None;
                            headers.remove("content-type");
                        }
                    }
                    _ => {}
                }
                redirects += 1;
                url = next;
                continue;
            }
        }

        if let Some(len) = response.content_length() {
            if len > policy.max_response_bytes as u64 {
                return Err(err(
                    "response_too_large",
                    format!("响应体超过大小上限（{} 字节）", policy.max_response_bytes),
                ));
            }
        }

        let mut response_headers: BTreeMap<String, String> = BTreeMap::new();
        for (name, value) in response.headers() {
            let name = name.as_str().to_ascii_lowercase();
            let value = String::from_utf8_lossy(value.as_bytes()).to_string();
            response_headers
                .entry(name)
                .and_modify(|existing| {
                    existing.push_str(", ");
                    existing.push_str(&value);
                })
                .or_insert(value);
        }

        let bytes = if method == "HEAD" {
            Vec::new()
        } else {
            read_body_limited(response, policy.max_response_bytes, deadline, &policy)?
        };

        return Ok(HttpResponseData {
            status,
            headers: response_headers,
            body: String::from_utf8_lossy(&bytes).to_string(),
            final_url: url.to_string(),
        });
    }
}

/// Execute a validated plugin HTTP request against a manifest host allow-list
/// (manifest hosts are treated as authorized; used by lower-level tests and
/// legacy callers). Production plugin calls use
/// [`execute_http_request_authorized`] so grants, prompts and audit apply.
pub fn execute_http_request(
    policy: &HttpPolicy,
    network_hosts: &[String],
    request_json: &str,
) -> Result<HttpResponseData, PluginErrorInfo> {
    let mut authorize = |host: &str| -> Result<(), PluginErrorInfo> {
        if host_allowed(host, network_hosts) {
            Ok(())
        } else {
            Err(err(
                "host_not_allowed",
                format!("插件未获授权访问主机：{host}"),
            ))
        }
    };
    execute_http_request_with(policy, request_json, &mut authorize)
}

/// Execute a plugin HTTP request enforcing manifest allow-list, persisted
/// grants, per-request prompting for `ask` grants, private/loopback blocking
/// and audit logging.
#[allow(clippy::too_many_arguments)]
pub fn execute_http_request_authorized(
    policy: &HttpPolicy,
    manifest: &PluginManifest,
    grants: &PluginGrants,
    prompt: Option<&PermissionPrompter>,
    audit: Option<&AuditLog>,
    request_json: &str,
) -> Result<HttpResponseData, PluginErrorInfo> {
    let plugin_id = manifest.id.clone();
    let mut authorize = |host: &str| -> Result<(), PluginErrorInfo> {
        if !host_allowed(host, &manifest.permissions.network_hosts) {
            record_http_audit(audit, &plugin_id, host, "deny", Some("host not in manifest"));
            return Err(err(
                "host_not_allowed",
                format!("插件未获授权访问主机：{host}"),
            ));
        }
        match effective_network_mode(manifest, grants, host) {
            GrantMode::Allow => {
                record_http_audit(audit, &plugin_id, host, "allow", None);
                Ok(())
            }
            GrantMode::Deny => {
                record_http_audit(audit, &plugin_id, host, "deny", Some("grant denied"));
                Err(err(
                    "permission_denied",
                    format!(
                        "插件 {plugin_id} 访问主机 {host} 的权限已被拒绝或撤销；请在 TuneUnseal 的「设置 → 插件管理」中调整该插件的网络权限"
                    ),
                ))
            }
            GrantMode::Ask => {
                let Some(prompter) = prompt else {
                    record_http_audit(
                        audit,
                        &plugin_id,
                        host,
                        "deny",
                        Some("permission_required"),
                    );
                    return Err(err(
                        "permission_required",
                        format!(
                            "插件 {plugin_id} 访问主机 {host} 需要授权；请在 TuneUnseal 的「设置 → 插件管理」中允许该主机后重试"
                        ),
                    ));
                };
                let request = PermissionRequest::Network {
                    plugin_id: plugin_id.clone(),
                    host: host.to_string(),
                };
                if prompter(&request) {
                    record_http_audit(audit, &plugin_id, host, "ask_allowed", None);
                    Ok(())
                } else {
                    record_http_audit(audit, &plugin_id, host, "deny", Some("user denied"));
                    Err(err(
                        "permission_denied",
                        format!("用户拒绝了插件 {plugin_id} 访问主机 {host} 的请求"),
                    ))
                }
            }
        }
    };
    execute_http_request_with(policy, request_json, &mut authorize)
}

/// Run a request and convert the outcome to the JSON envelope returned to the
/// guest by `tuneunseal.http_request`.
pub fn http_request_envelope(
    policy: &HttpPolicy,
    network_hosts: &[String],
    request_json: &str,
) -> serde_json::Value {
    match execute_http_request(policy, network_hosts, request_json) {
        Ok(data) => serde_json::json!({ "ok": true, "data": data }),
        Err(e) => serde_json::json!({ "ok": false, "error": e }),
    }
}

/// Authorized variant used by the guest `http_request` import.
pub fn http_request_envelope_authorized(
    policy: &HttpPolicy,
    manifest: &PluginManifest,
    grants: &PluginGrants,
    prompt: Option<&PermissionPrompter>,
    audit: Option<&AuditLog>,
    request_json: &str,
) -> serde_json::Value {
    match execute_http_request_authorized(policy, manifest, grants, prompt, audit, request_json) {
        Ok(data) => serde_json::json!({ "ok": true, "data": data }),
        Err(e) => serde_json::json!({ "ok": false, "error": e }),
    }
}
