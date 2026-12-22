//! TuneUnseal core library: domain models, decryption, library, queue, sources and updates.

pub mod crypto;
pub mod library;
pub mod lyrics;
pub mod m3u;
pub mod model;
pub mod playlist;
pub mod queue;
pub mod sources;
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
    }

    pub fn resp(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> MockResponse {
        MockResponse {
            status,
            content_type: content_type.to_string(),
            body: body.into(),
        }
    }

    pub struct MockServer {
        base: String,
        routes: Arc<Mutex<HashMap<String, MockResponse>>>,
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
            let requests: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
            let shutdown = Arc::new(AtomicBool::new(false));
            let routes_c = routes.clone();
            let requests_c = requests.clone();
            let shutdown_c = shutdown.clone();
            thread::spawn(move || {
                while !shutdown_c.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                            handle(&mut stream, &routes_c, &requests_c);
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

        pub fn add(&self, path: &str, response: MockResponse) {
            self.routes
                .lock()
                .unwrap()
                .insert(path.to_string(), response);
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
        requests: &Arc<Mutex<Vec<String>>>,
    ) {
        let mut buf = Vec::new();
        let mut tmp = [0u8; 2048];
        loop {
            match stream.read(&mut tmp) {
                Ok(0) => break,
                Ok(n) => {
                    buf.extend_from_slice(&tmp[..n]);
                    if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() > 64 * 1024 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        let text = String::from_utf8_lossy(&buf).to_string();
        let request_line = text.lines().next().unwrap_or("").to_string();
        requests.lock().unwrap().push(request_line.clone());
        let target = request_line
            .split_whitespace()
            .nth(1)
            .unwrap_or("/")
            .to_string();
        let path = target.split('?').next().unwrap_or("/").to_string();
        let route = routes.lock().unwrap().get(&path).cloned();
        let resp = route.unwrap_or(MockResponse {
            status: 404,
            content_type: "text/plain".into(),
            body: b"not found".to_vec(),
        });
        let reason = match resp.status {
            200 => "OK",
            404 => "Not Found",
            500 => "Internal Server Error",
            _ => "Status",
        };
        let head = format!(
            "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            resp.status,
            reason,
            resp.content_type,
            resp.body.len()
        );
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&resp.body);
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
