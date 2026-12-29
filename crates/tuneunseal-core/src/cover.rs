//! Album cover fetching and validation.
//!
//! Covers fetched from remote URLs are validated by HTTP status, content type
//! and image magic bytes. The host only reads images into memory for display;
//! it never embeds them into audio files or writes online media to disk.

use crate::CoreError;
use reqwest::header::{CONTENT_LENGTH, CONTENT_TYPE};
use std::time::Duration;

/// Maximum accepted cover image size.
pub const COVER_MAX_BYTES: u64 = 8 * 1024 * 1024;
/// Default connect timeout for cover downloads.
pub const COVER_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Default total timeout for cover downloads.
pub const COVER_TOTAL_TIMEOUT: Duration = Duration::from_secs(8);
/// Smallest accepted image payload; rejects empty/error bodies and satisfies
/// lofty's picture parsing lower bound.
const COVER_MIN_BYTES: usize = 12;

#[cfg(test)]
pub(crate) const TEST_PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

/// Image formats accepted for cover art.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverFormat {
    Jpeg,
    Png,
    Gif,
    WebP,
}

impl CoverFormat {
    /// MIME type of the image format.
    pub fn mime(self) -> &'static str {
        match self {
            CoverFormat::Jpeg => "image/jpeg",
            CoverFormat::Png => "image/png",
            CoverFormat::Gif => "image/gif",
            CoverFormat::WebP => "image/webp",
        }
    }

    /// Detect the image format from magic bytes only; never trust headers.
    pub fn from_magic(bytes: &[u8]) -> Option<Self> {
        if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
            Some(CoverFormat::Jpeg)
        } else if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
        {
            Some(CoverFormat::Png)
        } else if bytes.len() >= 6 && (&bytes[..6] == b"GIF87a" || &bytes[..6] == b"GIF89a") {
            Some(CoverFormat::Gif)
        } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(CoverFormat::WebP)
        } else {
            None
        }
    }
}

/// A validated cover image held in memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverImage {
    pub bytes: Vec<u8>,
    pub format: CoverFormat,
}

impl CoverImage {
    /// Validate image bytes by size and magic-byte format detection.
    pub fn validate(bytes: Vec<u8>) -> Result<Self, CoreError> {
        if bytes.len() < COVER_MIN_BYTES {
            return Err(CoreError::InvalidInput(
                "封面图片无效：内容过短".to_string(),
            ));
        }
        let format = CoverFormat::from_magic(&bytes).ok_or_else(|| {
            CoreError::InvalidInput("封面图片无效：不是受支持的图片格式".to_string())
        })?;
        Ok(Self { bytes, format })
    }

    pub fn mime(&self) -> &'static str {
        self.format.mime()
    }
}

fn is_acceptable_cover_content_type(content_type: &str) -> bool {
    let mime = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    mime.is_empty()
        || mime == "application/octet-stream"
        || (mime.starts_with("image/") && mime != "image/svg+xml")
}

/// Fetch and validate a remote cover image with bounded time and size.
pub fn fetch_cover(
    url: &str,
    connect_timeout: Duration,
    total_timeout: Duration,
) -> Result<CoverImage, CoreError> {
    let url = url.trim();
    if !crate::model::is_valid_http_url(url) {
        return Err(CoreError::InvalidInput(
            "封面地址不是有效的 http/https URL".to_string(),
        ));
    }
    let client = crate::http_client(connect_timeout, total_timeout)?;
    let mut response = client.get(url).send().map_err(|err| {
        if err.is_timeout() {
            CoreError::Network("下载封面超时".to_string())
        } else {
            CoreError::Network(format!("下载封面失败：{err}"))
        }
    })?;
    let status = response.status();
    if !status.is_success() {
        return Err(CoreError::Http(format!(
            "下载封面失败：HTTP {}",
            status.as_u16()
        )));
    }
    if let Some(declared) = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.trim().parse::<u64>().ok())
    {
        if declared > COVER_MAX_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "封面图片超过大小上限（{COVER_MAX_BYTES} 字节）"
            )));
        }
    }
    if let Some(content_type) = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    {
        if !is_acceptable_cover_content_type(content_type) {
            let mime = content_type
                .split(';')
                .next()
                .unwrap_or(content_type)
                .trim();
            return Err(CoreError::Other(format!(
                "下载封面失败：服务器返回的不是图片（Content-Type: {mime}）"
            )));
        }
    }
    let bytes = crate::read_limited(&mut response, COVER_MAX_BYTES).map_err(|err| match err {
        CoreError::InvalidInput(_) => {
            CoreError::InvalidInput(format!("封面图片超过大小上限（{COVER_MAX_BYTES} 字节）"))
        }
        CoreError::Network(message) => CoreError::Network(format!("下载封面失败：{message}")),
        other => other,
    })?;
    CoverImage::validate(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{resp, MockServer};

    /// A minimal 1x1 PNG image (valid PNG signature, IHDR and IDAT chunks).
    const PNG_1X1: &[u8] = TEST_PNG_1X1;

    pub(crate) fn jpeg_cover() -> Vec<u8> {
        let mut bytes = vec![
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0x00,
        ];
        bytes.extend_from_slice(&[
            0x01, 0x01, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0xFF, 0xD9,
        ]);
        bytes
    }

    #[test]
    fn validates_format_magic_bytes_and_rejects_non_images() {
        assert_eq!(
            CoverFormat::from_magic(&jpeg_cover()),
            Some(CoverFormat::Jpeg)
        );
        assert_eq!(CoverFormat::from_magic(PNG_1X1), Some(CoverFormat::Png));
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&[0; 16]);
        assert_eq!(CoverFormat::from_magic(&gif), Some(CoverFormat::Gif));
        let mut webp = b"RIFF".to_vec();
        webp.extend_from_slice(&[0; 4]);
        webp.extend_from_slice(b"WEBP");
        webp.extend_from_slice(&[0; 8]);
        assert_eq!(CoverFormat::from_magic(&webp), Some(CoverFormat::WebP));

        for bad in [
            b"<html><body>404 not found</body></html>".as_slice(),
            b"{\"error\":\"not found\"}",
            b"",
            b"GIF8",
            b"\x89PNG\r\n\x1a",
        ] {
            assert!(CoverFormat::from_magic(bad).is_none());
            assert!(CoverImage::validate(bad.to_vec()).is_err());
        }
        // Magic alone is not enough: a truncated PNG signature is rejected by size.
        assert_eq!(
            CoverFormat::from_magic(b"\x89PNG\r\n\x1a\n"),
            Some(CoverFormat::Png)
        );
        assert!(CoverImage::validate(b"\x89PNG\r\n\x1a\n".to_vec()).is_err());
        let image = CoverImage::validate(PNG_1X1.to_vec()).unwrap();
        assert_eq!(image.format, CoverFormat::Png);
        assert_eq!(image.mime(), "image/png");
        assert_eq!(CoverFormat::Jpeg.mime(), "image/jpeg");
        assert_eq!(CoverFormat::Gif.mime(), "image/gif");
        assert_eq!(CoverFormat::WebP.mime(), "image/webp");
    }

    #[test]
    fn fetches_valid_cover_and_rejects_http_errors_wrong_type_oversize_and_timeout() {
        let server = MockServer::start();
        server.add("/cover.png", resp(200, "image/png", PNG_1X1.to_vec()));
        server.add(
            "/cover.jpg",
            resp(200, "application/octet-stream", jpeg_cover()),
        );
        server.add(
            "/html.jpg",
            resp(
                200,
                "text/html; charset=utf-8",
                b"<html>blocked</html>".to_vec(),
            ),
        );
        server.add(
            "/fake.jpg",
            resp(
                200,
                "application/octet-stream",
                b"<html><body>error page</body></html>".to_vec(),
            ),
        );
        server.add(
            "/missing.jpg",
            resp(404, "text/plain", b"not found".to_vec()),
        );
        server.add(
            "/huge.jpg",
            resp(200, "image/jpeg", jpeg_cover()).with_content_length(COVER_MAX_BYTES as usize + 1),
        );
        server.add(
            "/slow.jpg",
            resp(200, "image/jpeg", jpeg_cover()).with_delay(Duration::from_millis(600)),
        );
        let fast =
            |url: String| fetch_cover(&url, Duration::from_millis(300), Duration::from_millis(300));

        let ok = fast(server.url("/cover.png")).unwrap();
        assert_eq!(ok.bytes, PNG_1X1);
        assert_eq!(ok.format, CoverFormat::Png);
        let jpeg = fast(server.url("/cover.jpg")).unwrap();
        assert_eq!(jpeg.bytes, jpeg_cover());
        assert_eq!(jpeg.format, CoverFormat::Jpeg);

        let err = fast(server.url("/html.jpg")).unwrap_err().to_string();
        assert!(err.contains("不是图片"), "{err}");
        let err = fast(server.url("/fake.jpg")).unwrap_err().to_string();
        assert!(err.contains("图片"), "{err}");
        let err = fast(server.url("/missing.jpg")).unwrap_err().to_string();
        assert!(err.contains("HTTP 404"), "{err}");
        let err = fast(server.url("/huge.jpg")).unwrap_err().to_string();
        assert!(err.contains("大小上限"), "{err}");
        let err = fast(server.url("/slow.jpg")).unwrap_err().to_string();
        assert!(err.contains("超时") || err.contains("封面"), "{err}");
        let err = fetch_cover(
            "not a url",
            Duration::from_millis(200),
            Duration::from_millis(200),
        )
        .unwrap_err()
        .to_string();
        assert!(err.contains("http"), "{err}");
    }
}
