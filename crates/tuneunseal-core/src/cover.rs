//! Album cover fetching, validation and embedding into audio files.
//!
//! Covers fetched from remote URLs are validated by HTTP status, content type
//! and image magic bytes before being embedded into the primary tag of an audio
//! file (ID3v2 APIC for MP3, FLAC PICTURE, and lofty-supported MP4/OGG tags).
//! Embedding always works on a temporary copy so a failed write never damages
//! the original audio bytes.

use crate::CoreError;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::Tag;
use reqwest::header::{CONTENT_LENGTH, CONTENT_TYPE};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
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

static COVER_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Image formats accepted for embedded cover art.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverFormat {
    Jpeg,
    Png,
    Gif,
    WebP,
}

impl CoverFormat {
    /// MIME type stored in audio tags.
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

    fn lofty_mime(self) -> MimeType {
        match self {
            CoverFormat::Jpeg => MimeType::Jpeg,
            CoverFormat::Png => MimeType::Png,
            CoverFormat::Gif => MimeType::Gif,
            CoverFormat::WebP => MimeType::Unknown("image/webp".to_string()),
        }
    }
}

/// A validated cover image ready to embed into audio tags.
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
/// Private/loopback hosts are blocked; see [`fetch_cover_with_options`].
pub fn fetch_cover(
    url: &str,
    connect_timeout: Duration,
    total_timeout: Duration,
) -> Result<CoverImage, CoreError> {
    fetch_cover_with_options(url, connect_timeout, total_timeout, false)
}

/// Like [`fetch_cover`], with an escape hatch for local mock servers in tests.
pub(crate) fn fetch_cover_with_options(
    url: &str,
    connect_timeout: Duration,
    total_timeout: Duration,
    allow_private_network: bool,
) -> Result<CoverImage, CoreError> {
    let url = url.trim();
    if !crate::model::is_valid_http_url(url) {
        return Err(CoreError::InvalidInput(
            "封面地址不是有效的 http/https URL".to_string(),
        ));
    }
    let mut response = crate::net_guard::get(
        url,
        reqwest::header::HeaderMap::new(),
        crate::net_guard::GuardedGetOptions {
            connect_timeout,
            total_timeout,
            allow_private_network,
        },
    )
    .map_err(|err| match err {
        CoreError::Network(_) if err.detail() == "请求超时" => {
            CoreError::Network("下载封面超时".to_string())
        }
        other => other,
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

fn cover_temp_path(path: &Path, ext: &str) -> PathBuf {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let seq = COVER_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let ext = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    let ext = if ext.is_empty() {
        "audio".to_string()
    } else {
        ext
    };
    parent.join(format!(
        ".tuneunseal-cover-{}-{}-{seq}.{ext}",
        std::process::id(),
        crate::model::now_ms()
    ))
}

fn read_tagged(path: &Path) -> Result<lofty::file::TaggedFile, CoreError> {
    let probe = Probe::open(path)
        .map_err(|err| CoreError::Other(format!("读取音频标签失败：{err}")))?
        .guess_file_type()
        .map_err(|err| CoreError::Other(format!("识别音频格式失败：{err}")))?;
    probe
        .read()
        .map_err(|err| CoreError::Other(format!("读取音频标签失败：{err}")))
}

/// Embed `cover` as the front cover picture in `path`.
///
/// The file identified by `ext` is modified on a temporary copy in the same
/// directory, re-read for verification, and only then atomically replaced. Any
/// failure removes the temporary file and leaves the original bytes untouched.
pub fn embed_cover_in_file(path: &Path, ext: &str, cover: &CoverImage) -> Result<(), CoreError> {
    if !path.is_file() {
        return Err(CoreError::NotFound(format!(
            "音频文件不存在：{}",
            path.display()
        )));
    }
    let tmp = cover_temp_path(path, ext);
    let write_result = (|| -> Result<(), CoreError> {
        fs::copy(path, &tmp)
            .map_err(|err| CoreError::Other(format!("准备封面嵌入副本失败：{err}")))?;
        let mut tagged = read_tagged(&tmp)?;
        let tag_type = tagged.primary_tag_type();
        if tagged.primary_tag_mut().is_none() {
            tagged.insert_tag(Tag::new(tag_type));
        }
        let tag = tagged
            .primary_tag_mut()
            .ok_or_else(|| CoreError::Other("该音频格式不支持写入封面".to_string()))?;
        while !tag.pictures().is_empty() {
            tag.remove_picture(0);
        }
        let picture = Picture::unchecked(cover.bytes.clone())
            .pic_type(PictureType::CoverFront)
            .mime_type(cover.format.lofty_mime())
            .build();
        tag.push_picture(picture);
        tagged
            .save_to_path(&tmp, WriteOptions::default())
            .map_err(|err| CoreError::Other(format!("写入封面失败：{err}")))?;

        // Re-read the written copy to confirm the picture survived encoding.
        let check = read_tagged(&tmp)?;
        let tag = check
            .primary_tag()
            .or_else(|| check.first_tag())
            .ok_or_else(|| CoreError::Other("校验封面失败：未找到音频标签".to_string()))?;
        let picture = tag
            .pictures()
            .first()
            .ok_or_else(|| CoreError::Other("校验封面失败：未找到已嵌入的封面".to_string()))?;
        if tag.pictures().len() != 1 || picture.data() != cover.bytes.as_slice() {
            return Err(CoreError::Other(
                "校验封面失败：嵌入的封面数据不一致".to_string(),
            ));
        }
        Ok(())
    })();
    match write_result {
        Ok(()) => {
            if let Err(err) = fs::rename(&tmp, path) {
                let _ = fs::remove_file(&tmp);
                return Err(CoreError::Other(format!("替换音频文件失败：{err}")));
            }
            Ok(())
        }
        Err(err) => {
            let _ = fs::remove_file(&tmp);
            Err(err)
        }
    }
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

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tuneunseal-player/tests/fixtures/audio")
            .join(name)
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
        let fast = |url: String| {
            fetch_cover_with_options(
                &url,
                Duration::from_millis(300),
                Duration::from_millis(300),
                true,
            )
        };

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

    fn cover() -> CoverImage {
        CoverImage::validate(PNG_1X1.to_vec()).unwrap()
    }

    #[test]
    fn embeds_cover_in_mp3_flac_m4a_and_ogg_and_replaces_existing_pictures() {
        for name in ["music.mp3", "music.flac", "music.m4a", "beep3.ogg"] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join(name);
            fs::copy(fixture(name), &path).unwrap();
            let ext = path.extension().unwrap().to_str().unwrap().to_string();

            embed_cover_in_file(&path, &ext, &cover())
                .unwrap_or_else(|err| panic!("{name}: {err}"));
            let tagged = lofty::read_from_path(&path).unwrap();
            let tag = tagged.primary_tag().or_else(|| tagged.first_tag()).unwrap();
            assert_eq!(tag.pictures().len(), 1, "{name}");
            assert_eq!(tag.pictures()[0].data(), PNG_1X1);
            if name != "music.m4a" {
                assert_eq!(
                    tag.pictures()[0].pic_type(),
                    PictureType::CoverFront,
                    "{name}"
                );
            }
            assert_eq!(
                tag.pictures()[0].mime_type().map(|mime| mime.as_str()),
                Some("image/png"),
                "{name}"
            );

            // Replacing with a different image must not duplicate the old cover.
            let replacement = CoverImage::validate(jpeg_cover()).unwrap();
            embed_cover_in_file(&path, &ext, &replacement)
                .unwrap_or_else(|err| panic!("{name} replace: {err}"));
            let tagged = lofty::read_from_path(&path).unwrap();
            let tag = tagged.primary_tag().or_else(|| tagged.first_tag()).unwrap();
            assert_eq!(tag.pictures().len(), 1, "{name}");
            assert_eq!(tag.pictures()[0].data(), jpeg_cover());
            if name != "music.m4a" {
                assert_eq!(
                    tag.pictures()[0].pic_type(),
                    PictureType::CoverFront,
                    "{name}"
                );
            }
            assert_eq!(
                tag.pictures()[0].mime_type().map(|mime| mime.as_str()),
                Some("image/jpeg"),
                "{name}"
            );

            let leftovers: Vec<_> = fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .filter(|entry| entry != name)
                .collect();
            assert!(leftovers.is_empty(), "{name}: {leftovers:?}");
        }
    }

    #[test]
    fn embed_failure_leaves_invalid_audio_bytes_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("not-audio.part");
        let original = vec![b'x'; 64 * 1024];
        fs::write(&path, &original).unwrap();
        let err = embed_cover_in_file(&path, "mp3", &cover()).unwrap_err();
        assert!(
            err.to_string().contains("封面") || err.to_string().contains("音频"),
            "{err}"
        );
        assert_eq!(fs::read(&path).unwrap(), original);
        let leftovers: Vec<_> = fs::read_dir(dir.path()).unwrap().flatten().collect();
        assert_eq!(leftovers.len(), 1);
    }
}
