//! TuneUnseal core library: domain models, local library, queue, plugin host and updates.

pub mod cover;
pub mod download;
pub mod library;
pub mod lyrics;
pub mod m3u;
pub mod model;
mod net_guard;
pub mod online;
pub mod playlist;
pub mod plugins;
pub mod queue;
pub mod store;
pub mod tags;
pub mod update;

pub use model::*;
pub use queue::PlayQueue;

use std::io::Read;
use std::sync::Once;
use std::time::Duration;

/// Errors produced by core operations.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("I/O 错误：{0}")]
    Io(#[from] std::io::Error),
    #[error("JSON 错误：{0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    InvalidInput(String),
    #[error("未找到：{0}")]
    NotFound(String),
    #[error("网络错误：{0}")]
    Network(String),
    #[error("HTTP 错误：{0}")]
    Http(String),
    #[error("{0}")]
    Other(String),
}

impl CoreError {
    /// Error text without the variant label (`网络错误：`, `HTTP 错误：`, ...),
    /// for callers that wrap the failure under one operation-specific prefix.
    pub(crate) fn detail(&self) -> String {
        match self {
            CoreError::Io(err) => err.to_string(),
            CoreError::Json(err) => err.to_string(),
            CoreError::InvalidInput(message)
            | CoreError::NotFound(message)
            | CoreError::Network(message)
            | CoreError::Http(message)
            | CoreError::Other(message) => message.clone(),
        }
    }
}

/// Write `bytes` to `path` atomically via a temporary file in the same directory.
pub fn write_file_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<(), CoreError> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| std::path::Path::new("."));
    std::fs::create_dir_all(parent)?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("output");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = parent.join(format!(
        ".{name}.tmp-{}-{}-{seq}",
        std::process::id(),
        model::now_ms()
    ));
    if let Err(err) = std::fs::write(&tmp, bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err.into());
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err.into());
    }
    Ok(())
}

/// Install the rustls ring crypto provider once (required by reqwest rustls-no-provider).
pub fn ensure_rustls_provider() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

/// Build a blocking HTTP client with explicit connect/total timeouts.
pub fn http_client(connect_timeout: Duration, total_timeout: Duration) -> Result<reqwest::blocking::Client, CoreError> {
    ensure_rustls_provider();
    reqwest::blocking::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(total_timeout)
        .user_agent(model::APP_USER_AGENT)
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| CoreError::Network(format!("创建 HTTP 客户端失败：{e}")))
}

/// Build a blocking HTTP client that does not follow redirects (used to read
/// `Location` from aggregate APIs without downloading the media body).
pub fn http_client_no_redirect(
    connect_timeout: Duration,
    total_timeout: Duration,
) -> Result<reqwest::blocking::Client, CoreError> {
    ensure_rustls_provider();
    reqwest::blocking::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(total_timeout)
        .user_agent(model::APP_USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| CoreError::Network(format!("创建 HTTP 客户端失败：{e}")))
}

/// Read a response body while enforcing a maximum size.
pub fn read_limited<R: Read + ?Sized>(reader: &mut R, limit: u64) -> Result<Vec<u8>, CoreError> {
    let mut out = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        let read = reader
            .read(&mut chunk)
            .map_err(|e| CoreError::Network(format!("读取响应失败：{e}")))?;
        if read == 0 {
            break;
        }
        if out.len() as u64 + read as u64 > limit {
            return Err(CoreError::InvalidInput(format!(
                "响应超过大小上限（{limit} 字节）"
            )));
        }
        out.extend_from_slice(&chunk[..read]);
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    #[derive(Clone, Debug)]
    pub struct MockResponse {
        pub status: u16,
        pub content_type: String,
        pub body: Vec<u8>,
        pub headers: Vec<(String, String)>,
        pub delay: Option<Duration>,
        pub content_length: Option<usize>,
    }

    impl MockResponse {
        pub fn with_header(mut self, name: &str, value: &str) -> Self {
            self.headers.push((name.to_string(), value.to_string()));
            self
        }

        pub fn with_delay(mut self, delay: Duration) -> Self {
            self.delay = Some(delay);
            self
        }

        /// Override the `Content-Length` response header without allocating a
        /// body of that size (useful for HEAD probes of large media links).
        pub fn with_content_length(mut self, len: usize) -> Self {
            self.content_length = Some(len);
            self
        }
    }

    pub fn resp(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> MockResponse {
        MockResponse {
            status,
            content_type: content_type.to_string(),
            body: body.into(),
            headers: Vec::new(),
            delay: None,
            content_length: None,
        }
    }

    pub struct MockServer {
        base: String,
        routes: Arc<Mutex<HashMap<String, MockResponse>>>,
        sequences: Arc<Mutex<HashMap<String, (Vec<MockResponse>, usize)>>>,
        body_routes: Arc<Mutex<Vec<(String, String, MockResponse)>>>,
        requests: Arc<Mutex<Vec<String>>>,
        shutdown: Arc<AtomicBool>,
    }

    impl MockServer {
        pub fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
            listener.set_nonblocking(true).expect("nonblocking listener");
            let base = format!("http://{}", listener.local_addr().unwrap());
            let routes: Arc<Mutex<HashMap<String, MockResponse>>> =
                Arc::new(Mutex::new(HashMap::new()));
            let sequences: Arc<Mutex<HashMap<String, (Vec<MockResponse>, usize)>>> =
                Arc::new(Mutex::new(HashMap::new()));
            let body_routes: Arc<Mutex<Vec<(String, String, MockResponse)>>> =
                Arc::new(Mutex::new(Vec::new()));
            let requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let shutdown = Arc::new(AtomicBool::new(false));
            let routes_c = routes.clone();
            let sequences_c = sequences.clone();
            let body_routes_c = body_routes.clone();
            let requests_c = requests.clone();
            let shutdown_c = shutdown.clone();
            thread::spawn(move || {
                while !shutdown_c.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let routes = routes_c.clone();
                            let sequences = sequences_c.clone();
                            let body_routes = body_routes_c.clone();
                            let requests = requests_c.clone();
                            thread::spawn(move || {
                                let _ = stream.set_nonblocking(false);
                                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                                handle(&mut stream, &routes, &sequences, &body_routes, &requests);
                            });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                base,
                routes,
                sequences,
                body_routes,
                requests,
                shutdown,
            }
        }

        pub fn base_url(&self) -> &str {
            &self.base
        }

        pub fn url(&self, path: &str) -> String {
            format!("{}{}", self.base, path)
        }

        /// Register a response for a request path (query string ignored).
        pub fn add(&self, path: &str, response: MockResponse) {
            self.routes
                .lock()
                .unwrap()
                .insert(path.to_string(), response);
        }

        /// Register a response for an exact target (`/path?query`); takes
        /// precedence over path-only routes.
        pub fn add_target(&self, target: &str, response: MockResponse) {
            self.routes
                .lock()
                .unwrap()
                .insert(target.to_string(), response);
        }

        /// Register responses for consecutive requests to a request path; the
        /// last response is reused once the sequence runs out.
        pub fn add_sequence(&self, path: &str, responses: Vec<MockResponse>) {
            self.sequences
                .lock()
                .unwrap()
                .insert(path.to_string(), (responses, 0));
        }

        /// Register a response for requests whose path matches and whose request
        /// body contains `needle` (useful for form/JSON POST endpoints that share
        /// one URL for different operations).
        pub fn add_body_route(&self, path: &str, needle: &str, response: MockResponse) {
            self.body_routes.lock().unwrap().push((
                path.to_string(),
                needle.to_string(),
                response,
            ));
        }

        pub fn requests(&self) -> Vec<String> {
            self.requests.lock().unwrap().clone()
        }
    }

    impl Drop for MockServer {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::Relaxed);
        }
    }

    fn handle(
        stream: &mut TcpStream,
        routes: &Arc<Mutex<HashMap<String, MockResponse>>>,
        sequences: &Arc<Mutex<HashMap<String, (Vec<MockResponse>, usize)>>>,
        body_routes: &Arc<Mutex<Vec<(String, String, MockResponse)>>>,
        requests: &Arc<Mutex<Vec<String>>>,
    ) {
        let mut buf = Vec::new();
        let mut tmp = [0u8; 2048];
        let mut header_end: Option<usize> = None;
        let mut need: usize = 0;
        loop {
            match stream.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => {
                    buf.extend_from_slice(&tmp[..n]);
                    if header_end.is_none() {
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            let end = pos + 4;
                            header_end = Some(end);
                            let headers_text = String::from_utf8_lossy(&buf[..pos]);
                            let content_length = headers_text
                                .lines()
                                .find_map(|line| {
                                    let (name, value) = line.split_once(':')?;
                                    if name.eq_ignore_ascii_case("content-length") {
                                        value.trim().parse::<usize>().ok()
                                    } else {
                                        None
                                    }
                                })
                                .unwrap_or(0);
                            need = end + content_length;
                        }
                    }
                    if buf.len() > 512 * 1024 {
                        break;
                    }
                    if header_end.is_some() && buf.len() >= need {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let split = buf
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .map(|pos| pos + 4)
            .unwrap_or(buf.len());
        let head_bytes = &buf[..split.saturating_sub(4).min(buf.len())];
        let head_text = String::from_utf8_lossy(head_bytes).to_string();
        let body_text = String::from_utf8_lossy(&buf[split.min(buf.len())..]).to_string();
        let request_line = head_text.lines().next().unwrap_or("").to_string();
        requests.lock().unwrap().push(request_line.clone());
        let method = request_line.split_whitespace().next().unwrap_or("GET");
        let target = request_line
            .split_whitespace()
            .nth(1)
            .unwrap_or("/")
            .to_string();
        let path = target.split('?').next().unwrap_or("/").to_string();
        let direct = {
            let map = routes.lock().unwrap();
            map.get(&target).or_else(|| map.get(&path)).cloned()
        };
        let sequenced = if direct.is_none() {
            let mut seqs = sequences.lock().unwrap();
            let entry = if seqs.contains_key(&path) {
                seqs.get_mut(&path)
            } else {
                seqs.get_mut(&target)
            };
            entry.and_then(|(responses, index)| {
                if responses.is_empty() {
                    return None;
                }
                let at = (*index).min(responses.len() - 1);
                *index = index.saturating_add(1);
                Some(responses[at].clone())
            })
        } else {
            None
        };
        let route = match direct.or(sequenced) {
            Some(response) => Some(response),
            None => body_routes
                .lock()
                .unwrap()
                .iter()
                .find(|(route_path, needle, _)| {
                    (path == *route_path || target == *route_path)
                        && body_text.contains(needle.as_str())
                })
                .map(|(_, _, response)| response.clone()),
        };
        let mut resp = route.unwrap_or(MockResponse {
            status: 404,
            content_type: "text/plain".into(),
            body: b"not found".to_vec(),
            headers: Vec::new(),
            delay: None,
            content_length: None,
        });
        if let Some(delay) = resp.delay.take() {
            thread::sleep(delay);
        }
        let reason = match resp.status {
            200 => "OK",
            206 => "Partial Content",
            301 => "Moved Permanently",
            302 => "Found",
            304 => "Not Modified",
            404 => "Not Found",
            500 => "Internal Server Error",
            _ => "Status",
        };
        let declared_length = resp.content_length.unwrap_or(resp.body.len());
        let mut head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
            resp.status,
            reason,
            resp.content_type,
            declared_length
        );
        for (name, value) in &resp.headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        let _ = stream.write_all(head.as_bytes());
        if method != "HEAD" {
            let _ = stream.write_all(&resp.body);
        }
        let _ = stream.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn read_limited_enforces_limit() {
        let mut ok = Cursor::new(vec![7u8; 10]);
        assert_eq!(read_limited(&mut ok, 10).unwrap().len(), 10);
        let mut too_big = Cursor::new(vec![7u8; 11]);
        let err = read_limited(&mut too_big, 10).unwrap_err();
        assert!(err.to_string().contains("大小上限"), "{err}");
    }
}
