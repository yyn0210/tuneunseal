//! Durable online-track downloads into a user-configured download directory.
//!
//! Filename sanitising, unique path allocation, default download directory
//! resolution and the streaming download/save pipeline live here so they can be
//! tested without GPUI or Rodio.

use crate::model::Settings;
use crate::net_guard::GuardedGetOptions;
use crate::online::{self, OnlineConfig, OnlineTrack, AUDIO_MAX_BYTES};
use crate::CoreError;
use reqwest::header::{HeaderMap, CONTENT_LENGTH, CONTENT_TYPE};
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

/// Maximum number of characters kept in the sanitized filename stem.
pub const MAX_FILENAME_STEM_CHARS: usize = 120;
/// Maximum UTF-8 bytes kept in the sanitized filename stem; keeps the final
/// component comfortably under common 255-byte filesystem limits.
pub const MAX_FILENAME_STEM_BYTES: usize = 200;

const TEMP_PREFIX: &str = ".tuneunseal-";
const TEMP_SUFFIX: &str = ".part";

static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

// ------------------------------------------------------------------ default & effective directory

/// System user download root (e.g. `%USERPROFILE%\Downloads`), if available.
pub fn system_download_root() -> Option<PathBuf> {
    directories::UserDirs::new()
        .and_then(|dirs| dirs.download_dir().map(Path::to_path_buf))
}

/// Whether `value` is an acceptable custom download directory (absolute, no NUL).
pub fn is_absolute_download_dir(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && !trimmed.contains('\0')
        && Path::new(trimmed).is_absolute()
}

/// Directory name of the fallback download folder inside the data directory.
/// [`crate::store::Store::clear_all_data`] preserves this folder because it
/// contains user-downloaded audio files.
pub const FALLBACK_DOWNLOAD_DIR_NAME: &str = "downloads";

/// Default download directory given an injectable system download root.
/// Falls back to `<data_dir>/downloads` when the system root is unavailable.
pub fn default_download_dir_with_root(
    download_root: Option<&Path>,
    data_dir: &Path,
) -> PathBuf {
    match download_root {
        Some(root) => root.join("TuneUnseal"),
        None => data_dir.join(FALLBACK_DOWNLOAD_DIR_NAME),
    }
}

/// Default download directory using the real system download root.
pub fn default_download_dir(data_dir: &Path) -> PathBuf {
    default_download_dir_with_root(system_download_root().as_deref(), data_dir)
}

/// Effective download directory with an injectable default root.
/// Invalid or relative custom values fall back to the default directory.
pub fn effective_download_dir_with_root(
    settings: &Settings,
    data_dir: &Path,
    download_root: Option<&Path>,
) -> PathBuf {
    let custom = settings.download_dir.trim();
    if !custom.is_empty() && is_absolute_download_dir(custom) {
        PathBuf::from(custom)
    } else {
        default_download_dir_with_root(download_root, data_dir)
    }
}

/// Effective download directory for runtime use.
pub fn effective_download_dir(settings: &Settings, data_dir: &Path) -> PathBuf {
    effective_download_dir_with_root(
        settings,
        data_dir,
        system_download_root().as_deref(),
    )
}

// ------------------------------------------------------------------ filename sanitising

fn trim_filename_edges(text: &str) -> String {
    text.trim_matches(|ch: char| ch == '.' || ch.is_whitespace())
        .to_string()
}

fn sanitize_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for ch in text.chars() {
        if ch.is_control() || matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            pending_space = !out.is_empty();
            continue;
        }
        if ch.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(ch);
    }
    trim_filename_edges(&out)
}

fn is_windows_reserved_name(stem: &str) -> bool {
    let base = stem
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = base.as_bytes();
    if bytes.len() == 4 && bytes[3].is_ascii_digit() {
        let prefix = &base[..3];
        let digit_ok = (b'1'..=b'9').contains(&bytes[3]);
        return digit_ok && (prefix == "COM" || prefix == "LPT");
    }
    false
}

fn truncate_stem(stem: &str) -> String {
    let mut out = String::new();
    for ch in stem.chars().take(MAX_FILENAME_STEM_CHARS) {
        if out.len() + ch.len_utf8() > MAX_FILENAME_STEM_BYTES {
            break;
        }
        out.push(ch);
    }
    trim_filename_edges(&out)
}

fn finalize_stem(raw: &str) -> String {
    let mut stem = truncate_stem(&sanitize_component(raw));
    if stem.is_empty() {
        return String::new();
    }
    if is_windows_reserved_name(&stem) {
        stem = truncate_stem(&format!("_{stem}"));
    }
    stem
}

/// Build the sanitized filename stem `<title> - <artist>` (or `<title>` when
/// artist is empty). Falls back to `<source_id>-<id>` when both are empty and
/// guards against illegal characters, control chars, Windows reserved names,
/// leading/trailing spaces and dots, and excessive length.
pub fn sanitize_file_stem(title: &str, artist: &str, source_id: &str, id: &str) -> String {
    let title = finalize_stem(&sanitize_component(title));
    let artist = finalize_stem(&sanitize_component(artist));
    let raw = match (title.is_empty(), artist.is_empty()) {
        (false, false) => format!("{title} - {artist}"),
        (false, true) => title,
        (true, false) => artist,
        (true, true) => format!("{source_id}-{id}"),
    };
    let stem = finalize_stem(&raw);
    if !stem.is_empty() {
        return stem;
    }
    let fallback = finalize_stem(&format!("{source_id}-{id}"));
    if !fallback.is_empty() {
        fallback
    } else {
        "tuneunseal-track".to_string()
    }
}

/// Full filename for a track given the resolved audio extension.
pub fn download_file_name(track: &OnlineTrack, ext: &str) -> String {
    format!(
        "{}.{}",
        sanitize_file_stem(&track.title, &track.artist, &track.source_id, &track.id),
        ext
    )
}

// ------------------------------------------------------------------ extension inference

fn normalize_audio_ext(ext: &str) -> Option<&'static str> {
    let lower = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    match lower.as_str() {
        "mp3" => Some("mp3"),
        "flac" => Some("flac"),
        "m4a" | "mp4" => Some("m4a"),
        "ogg" | "oga" => Some("ogg"),
        "wav" => Some("wav"),
        "ape" => Some("ape"),
        "aac" => Some("aac"),
        "aiff" | "aif" => Some("aiff"),
        _ => None,
    }
}

/// Map a `Content-Type` header to a known audio extension, if it describes audio.
pub fn ext_from_content_type(content_type: &str) -> Option<&'static str> {
    let mime = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match mime.as_str() {
        "audio/mpeg" | "audio/mp3" | "audio/mpeg3" | "audio/x-mpeg" | "audio/x-mp3" => {
            Some("mp3")
        }
        "audio/flac" | "audio/x-flac" => Some("flac"),
        "audio/ogg" | "application/ogg" | "audio/vorbis" => Some("ogg"),
        "audio/wav" | "audio/x-wav" | "audio/wave" | "audio/vnd.wave" => Some("wav"),
        "audio/mp4" | "audio/m4a" | "audio/x-m4a" => Some("m4a"),
        "audio/aac" | "audio/x-aac" | "audio/aacp" => Some("aac"),
        "audio/aiff" | "audio/x-aiff" => Some("aiff"),
        "audio/ape" | "audio/x-ape" => Some("ape"),
        _ => None,
    }
}

fn is_non_audio_content_type(content_type: &str) -> bool {
    let mime = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    mime.starts_with("text/")
        || mime.starts_with("image/")
        || matches!(
            mime.as_str(),
            "application/json" | "application/xml" | "application/javascript"
        )
}

/// Resolve the final extension: content type / actual link first, then
/// `track.format`; returns `None` when nothing usable is known.
pub fn resolve_download_extension(
    final_url: &str,
    original_url: &str,
    content_type: Option<&str>,
    track_format: &str,
) -> Option<String> {
    if let Some(ct) = content_type {
        if let Some(ext) = ext_from_content_type(ct) {
            return Some(ext.to_string());
        }
    }
    if let Some(ext) = online::ext_from_url(final_url) {
        return Some(ext.to_string());
    }
    if let Some(ext) = online::ext_from_url(original_url) {
        return Some(ext.to_string());
    }
    if let Some(ext) = normalize_audio_ext(track_format) {
        return Some(ext.to_string());
    }
    None
}

// ------------------------------------------------------------------ atomic unique paths

fn reserved_paths() -> &'static Mutex<HashSet<PathBuf>> {
    static RESERVED: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    RESERVED.get_or_init(|| Mutex::new(HashSet::new()))
}

struct PathReservation {
    path: PathBuf,
}

impl PathReservation {
    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PathReservation {
    fn drop(&mut self) {
        if let Ok(mut guard) = reserved_paths().lock() {
            guard.remove(&self.path);
        }
    }
}

fn reserve_unique_path(dir: &Path, stem: &str, ext: &str) -> Result<PathReservation, CoreError> {
    let mut guard = reserved_paths()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    for index in 0..10_000u32 {
        let name = if index == 0 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({index}).{ext}")
        };
        let candidate = dir.join(name);
        if candidate.exists() || guard.contains(&candidate) {
            continue;
        }
        guard.insert(candidate.clone());
        return Ok(PathReservation { path: candidate });
    }
    Err(CoreError::Other("无法分配唯一的下载文件名".into()))
}

fn create_temp_file(dir: &Path) -> Result<(PathBuf, File, TempFileGuard), CoreError> {
    for _ in 0..128 {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let token = crate::online::fnv1a64(&[
            &std::process::id().to_string(),
            &seq.to_string(),
            &crate::model::now_ms().to_string(),
        ]);
        let path = dir.join(format!("{TEMP_PREFIX}{token:016x}{TEMP_SUFFIX}"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => {
                let guard = TempFileGuard {
                    path: Some(path.clone()),
                };
                return Ok((path, file, guard));
            }
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => {
                return Err(CoreError::Other(format!(
                    "无法在下载目录创建临时文件（{}）：{err}",
                    dir.display()
                )));
            }
        }
    }
    Err(CoreError::Other(format!(
        "无法在下载目录创建临时文件（{}）：无法分配唯一临时文件名",
        dir.display()
    )))
}

struct TempFileGuard {
    path: Option<PathBuf>,
}

impl TempFileGuard {
    fn disarm(&mut self) {
        self.path = None;
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = fs::remove_file(path);
        }
    }
}

/// Atomically publish `from` under `to` only when `to` does not already exist.
///
/// A hard link is attempted first on every platform: both Unix `link(2)` and
/// Windows `CreateHardLinkW` fail when the destination exists instead of
/// replacing it, so the final name appears atomically with complete content.
/// Filesystems without hard-link support (exFAT/FAT32 removable volumes, some
/// network shares) return an error other than `AlreadyExists`; in that case
/// publication falls back to exclusively creating `to` (`create_new`) and
/// copying the already validated bytes into it. The exclusive create still
/// guarantees existing files are never overwritten and concurrent publishers
/// have exactly one winner, and a failed copy removes the partially written
/// destination it created. Removing the temporary source afterwards is
/// best-effort in both modes: once the download is published, cleanup failure
/// must not turn it into an error. Returns whether the temporary source was
/// removed.
fn publish_no_overwrite_with(
    from: &Path,
    to: &Path,
    remove_source: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<bool> {
    publish_no_overwrite_with_ops(
        from,
        to,
        |from, to| fs::hard_link(from, to),
        |from, to| publish_via_exclusive_create(from, to),
        remove_source,
    )
}

fn publish_no_overwrite_with_ops(
    from: &Path,
    to: &Path,
    hard_link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
    fallback: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
    remove_source: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<bool> {
    match hard_link(from, to) {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => return Err(err),
        Err(_) => fallback(from, to)?,
    }
    Ok(remove_source(from).is_ok())
}

fn publish_no_overwrite(from: &Path, to: &Path) -> std::io::Result<bool> {
    publish_no_overwrite_with(from, to, |path| fs::remove_file(path))
}

fn publish_via_exclusive_create(from: &Path, to: &Path) -> std::io::Result<()> {
    publish_via_exclusive_create_with(from, to, |source, dest| {
        std::io::copy(source, dest).map(|_| ())
    })
}

fn publish_via_exclusive_create_with(
    from: &Path,
    to: &Path,
    copy: impl FnOnce(&mut File, &mut File) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut source = File::open(from)?;
    let mut dest = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let result = (|| {
        copy(&mut source, &mut dest)?;
        dest.flush()
    })();
    drop(dest);
    drop(source);
    if result.is_err() {
        let _ = fs::remove_file(to);
    }
    result
}

fn commit_temp_file_with(
    part: &Path,
    dir: &Path,
    stem: &str,
    ext: &str,
    publish: impl Fn(&Path, &Path) -> std::io::Result<bool>,
) -> Result<(PathBuf, bool), CoreError> {
    let mut last_err: Option<String> = None;
    for attempt in 0..8 {
        let reservation = reserve_unique_path(dir, stem, ext)?;
        let final_path = reservation.path().to_path_buf();
        match publish(part, &final_path) {
            Ok(temp_removed) => return Ok((final_path, temp_removed)),
            Err(err) => {
                let target_exists = final_path.exists();
                last_err = Some(err.to_string());
                drop(reservation);
                if !target_exists || attempt == 7 {
                    break;
                }
            }
        }
    }
    Err(CoreError::Other(format!(
        "保存下载文件失败：{}",
        last_err.unwrap_or_else(|| "目标文件已存在".into())
    )))
}

// ------------------------------------------------------------------ download API

/// Result of a completed online download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadOutcome {
    /// Final path of the published audio file.
    pub path: PathBuf,
    /// Non-fatal cover fetch/embed failure; the audio file is still valid.
    pub cover_warning: Option<String>,
}

/// Download a playable online-search plugin track into `download_dir` and return
/// the final file path.
///
/// The stream is written to a temporary `.part` file (never using the final
/// audio extension) and published only after complete validation (hard link
/// where supported, exclusive-create copy fallback otherwise). Existing files
/// are never overwritten: colliding names get ` (1)`, ` (2)`... suffixes,
/// reserved atomically for concurrent downloads.
pub fn download_online_track(
    track: &OnlineTrack,
    download_dir: &Path,
    config: &OnlineConfig,
) -> Result<PathBuf, CoreError> {
    download_online_track_with_publisher(track, download_dir, config, |from, to| {
        publish_no_overwrite(from, to)
    })
}

/// Like [`download_online_track`], but also reports a non-fatal cover
/// fetch/embedding warning so callers can surface it to the user.
pub fn download_online_track_with_report(
    track: &OnlineTrack,
    download_dir: &Path,
    config: &OnlineConfig,
) -> Result<DownloadOutcome, CoreError> {
    download_online_track_outcome(track, download_dir, config, |from, to| {
        publish_no_overwrite(from, to)
    })
}

fn download_online_track_with_publisher(
    track: &OnlineTrack,
    download_dir: &Path,
    config: &OnlineConfig,
    publish: impl Fn(&Path, &Path) -> std::io::Result<bool>,
) -> Result<PathBuf, CoreError> {
    download_online_track_outcome(track, download_dir, config, publish).map(|outcome| outcome.path)
}

fn download_online_track_outcome(
    track: &OnlineTrack,
    download_dir: &Path,
    config: &OnlineConfig,
    publish: impl Fn(&Path, &Path) -> std::io::Result<bool>,
) -> Result<DownloadOutcome, CoreError> {
    download_online_track_inner(track, download_dir, config, publish)
        .map_err(|err| CoreError::Other(format!("下载失败：{}", err.detail())))
}

fn download_online_track_inner(
    track: &OnlineTrack,
    download_dir: &Path,
    config: &OnlineConfig,
    publish: impl Fn(&Path, &Path) -> std::io::Result<bool>,
) -> Result<DownloadOutcome, CoreError> {
    let source_id = track.source_id.as_str();
    if !online::is_plugin_source_available(source_id, config) {
        return Err(CoreError::InvalidInput(format!(
            "在线搜索插件未安装或已停用：{source_id}"
        )));
    }
    if !track.playable {
        return Err(CoreError::InvalidInput(
            "该歌曲不可下载：未找到完整直链或仅试听片段".into(),
        ));
    }
    if download_dir.as_os_str().is_empty() {
        return Err(CoreError::InvalidInput("下载目录不能为空".into()));
    }
    fs::create_dir_all(download_dir).map_err(|err| {
        CoreError::Other(format!(
            "无法创建下载目录（{}）：{err}",
            download_dir.display()
        ))
    })?;

    let (link, resolved_track) = online::resolve_online_track_stream(source_id, track, config)?;
    let mut response = crate::net_guard::get(
        &link,
        HeaderMap::new(),
        GuardedGetOptions {
            connect_timeout: config.timeouts.connect,
            total_timeout: config.timeouts.download,
            allow_private_network: config.allow_private_network,
        },
    )?;
    let status = response.status();
    if !status.is_success() {
        return Err(CoreError::Other(format!("HTTP {}", status.as_u16())));
    }
    let declared_length = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.trim().parse::<u64>().ok());
    if let Some(declared) = declared_length {
        if declared > AUDIO_MAX_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "音频超过大小上限（{} 字节）",
                AUDIO_MAX_BYTES
            )));
        }
    }
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(|text| text.to_string());
    if let Some(ct) = content_type.as_deref() {
        if is_non_audio_content_type(ct) {
            let mime = ct.split(';').next().unwrap_or(ct).trim();
            return Err(CoreError::Other(format!(
                "服务器返回的不是音频（Content-Type: {mime}）"
            )));
        }
    }
    let final_url = response.url().to_string();
    let ext = resolve_download_extension(
        &final_url,
        &link,
        content_type.as_deref(),
        &resolved_track.format,
    )
    .ok_or_else(|| CoreError::InvalidInput("无法确定音频格式扩展名".into()))?;
    let stem = sanitize_file_stem(&track.title, &track.artist, &track.source_id, &track.id);

    let (part_path, mut file, mut temp_guard) = create_temp_file(download_dir)?;
    let mut total: u64 = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = match response.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) => {
                return Err(CoreError::Network(format!("读取响应失败：{err}")));
            }
        };
        total = total.saturating_add(read as u64);
        if total > AUDIO_MAX_BYTES {
            return Err(CoreError::InvalidInput(format!(
                "音频超过大小上限（{} 字节）",
                AUDIO_MAX_BYTES
            )));
        }
        if let Err(err) = file.write_all(&buffer[..read]) {
            return Err(CoreError::Other(format!(
                "写入下载文件失败（{}）：{err}",
                download_dir.display()
            )));
        }
    }
    if let Err(err) = file.flush() {
        return Err(CoreError::Other(format!(
            "写入下载文件失败（{}）：{err}",
            download_dir.display()
        )));
    }
    drop(file);
    if let Some(declared) = declared_length {
        if total != declared {
            return Err(CoreError::Other(format!(
                "文件不完整（已接收 {total} 字节，应为 {declared} 字节）"
            )));
        }
    }
    if total < online::MIN_DOWNLOADED_BYTES {
        return Err(CoreError::Other(
            "音频过短，可能是提示音或试听片段".into(),
        ));
    }
    // Cover fetching/embedding is best-effort: any failure leaves the fully
    // downloaded `.part` bytes untouched and still publishes the audio.
    let mut cover_warning = None;
    if let Some(cover_url) = resolved_track
        .cover_url
        .as_deref()
        .map(str::trim)
        .filter(|url| !url.is_empty())
    {
        let connect_timeout = config.timeouts.connect.min(crate::cover::COVER_CONNECT_TIMEOUT);
        let total_timeout = config
            .timeouts
            .audio_probe
            .min(crate::cover::COVER_TOTAL_TIMEOUT);
        match crate::cover::fetch_cover_with_options(
            cover_url,
            connect_timeout,
            total_timeout,
            config.allow_private_network,
        )
        .and_then(|cover| crate::cover::embed_cover_in_file(&part_path, &ext, &cover))
        {
            Ok(()) => {}
            Err(err) => cover_warning = Some(err.to_string()),
        }
    }
    let (final_path, temp_removed) =
        commit_temp_file_with(&part_path, download_dir, &stem, &ext, publish)?;
    if temp_removed {
        temp_guard.disarm();
    }
    Ok(DownloadOutcome {
        path: final_path,
        cover_warning,
    })
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{resp, MockServer};
    use lofty::file::TaggedFileExt;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    fn track(title: &str, artist: &str, format: &str, stream_url: Option<String>) -> OnlineTrack {
        OnlineTrack {
            source_id: "demo".into(),
            id: "12345".into(),
            title: title.into(),
            artist: artist.into(),
            album: "专辑".into(),
            duration_ms: 240_000,
            format: format.into(),
            size_bytes: 4_000_000,
            cover_url: None,
            stream_url,
            playable: true,
            hidden_reason: None,
            plugin_data: None,
        }
    }

    fn test_config() -> OnlineConfig {
        let data_dir = shared_test_plugin_data_dir();
        let mut config = OnlineConfig::with_data_dir(data_dir);
        config.timeouts.connect = Duration::from_millis(800);
        config.timeouts.download = Duration::from_secs(3);
        // Local MockServer endpoints use loopback addresses.
        config.allow_private_network = true;
        config
    }

    fn shared_test_plugin_data_dir() -> &'static Path {
        use std::sync::OnceLock;
        static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
        let dir = DIR.get_or_init(|| {
            let temp = tempfile::tempdir().unwrap();
            let plugin_dir = temp.path().join("plugins").join("demo");
            fs::create_dir_all(&plugin_dir).unwrap();
            let manifest = serde_json::json!({
                "schema": crate::plugins::PLUGIN_SCHEMA,
                "id": "demo",
                "name": "测试音源",
                "version": "1.0.0",
                "api_version": crate::plugins::PLUGIN_API_VERSION,
                "min_app_version": "0.6.0",
                "capabilities": ["online-search"]
            });
            fs::write(plugin_dir.join("plugin.json"), manifest.to_string()).unwrap();
            let wasm = wat::parse_str(r#"(module (memory (export "memory") 1))"#).unwrap();
            fs::write(plugin_dir.join("plugin.wasm"), wasm).unwrap();
            temp
        });
        dir.path()
    }

    fn audio_body(seed: u8, len: usize) -> Vec<u8> {
        (0..len)
            .map(|index| seed.wrapping_add((index % 251) as u8))
            .collect()
    }

    fn assert_no_part_files(dir: &Path) {
        if !dir.exists() {
            return;
        }
        let leftovers: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
            .filter(|name| name.ends_with(".part") || name.starts_with(".tuneunseal-"))
            .collect();
        assert!(leftovers.is_empty(), "temporary files left behind: {leftovers:?}");
    }

    // ---- filename sanitising & extension inference

    #[test]
    fn sanitizes_illegal_chars_control_chars_and_reserved_names() {
        assert_eq!(
            sanitize_file_stem("  合成曲目 / 示例曲目:remix?*\"<>|  ", "示例歌手", "demo", "1"),
            "合成曲目 示例曲目 remix - 示例歌手"
        );
        assert_eq!(
            sanitize_file_stem("a\u{0001}b\nc\td", "", "demo", "1"),
            "a b c d"
        );
        assert_eq!(sanitize_file_stem("...name...", "...artist...", "demo", "1"), "name - artist");
        assert_eq!(sanitize_file_stem("CON", "", "demo", "1"), "_CON");
        assert_eq!(sanitize_file_stem("con.txt", "x", "demo", "1"), "_con.txt - x");
        assert_eq!(sanitize_file_stem("LPT9", "PRN", "demo", "1"), "_LPT9 - _PRN");
        assert_eq!(sanitize_file_stem("COM0", "", "demo", "1"), "COM0");
        assert_eq!(sanitize_file_stem("", "", "demo", "42"), "demo-42");
        assert_eq!(sanitize_file_stem("///", "::*?", "demo2", "7"), "demo2-7");
        assert_eq!(sanitize_file_stem("只歌名", "   ", "demo", "1"), "只歌名");

        let long = "长".repeat(300);
        let stem = sanitize_file_stem(&long, "歌手", "demo", "1");
        assert!(stem.chars().count() <= MAX_FILENAME_STEM_CHARS);
        assert!(stem.len() <= MAX_FILENAME_STEM_BYTES);
        assert!(!stem.is_empty());
        let ascii_long = "a".repeat(300);
        let stem = sanitize_file_stem(&ascii_long, "b", "demo", "1");
        assert_eq!(stem.chars().count(), MAX_FILENAME_STEM_CHARS);

        let t = track("你好:世界", "歌手?", "mp3", None);
        assert_eq!(download_file_name(&t, "flac"), "你好 世界 - 歌手.flac");
    }

    #[test]
    fn extension_priority_content_type_then_link_then_format_then_error() {
        assert_eq!(
            resolve_download_extension(
                "https://cdn.example.com/audio.mp3",
                "https://cdn.example.com/audio.mp3",
                Some("audio/flac"), // Content-Type wins over the URL
                "mp3",
            ),
            Some("flac".into())
        );
        assert_eq!(
            resolve_download_extension(
                "https://cdn.example.com/final.m4a?token=1",
                "https://cdn.example.com/start",
                Some("application/octet-stream"),
                "mp3",
            ),
            Some("m4a".into())
        );
        assert_eq!(
            resolve_download_extension(
                "https://cdn.example.com/stream",
                "https://cdn.example.com/stream",
                None,
                "FLAC",
            ),
            Some("flac".into())
        );
        assert_eq!(
            resolve_download_extension(
                "https://cdn.example.com/stream",
                "https://cdn.example.com/stream",
                Some("application/octet-stream"),
                "",
            ),
            None
        );
        assert_eq!(ext_from_content_type("audio/mpeg; charset=binary"), Some("mp3"));
        assert_eq!(ext_from_content_type("audio/x-flac"), Some("flac"));
        assert_eq!(ext_from_content_type("audio/ogg"), Some("ogg"));
    }

    // ---- default/custom directory resolution

    #[test]
    fn default_and_effective_download_directory_resolution() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data");
        let system_root = tmp.path().join("system-downloads");
        assert_eq!(
            default_download_dir_with_root(Some(&system_root), &data_dir),
            system_root.join("TuneUnseal")
        );
        assert_eq!(
            default_download_dir_with_root(None, &data_dir),
            data_dir.join("downloads")
        );

        let mut settings = Settings::default();
        assert_eq!(
            effective_download_dir_with_root(&settings, &data_dir, Some(&system_root)),
            system_root.join("TuneUnseal")
        );

        let custom = tmp.path().join("music").join("downloads");
        settings.download_dir = format!("  {}  ", custom.display());
        assert_eq!(
            effective_download_dir_with_root(&settings, &data_dir, Some(&system_root)),
            custom
        );

        // Relative or illegal values fall back to the default directory.
        settings.download_dir = "relative/downloads".into();
        assert_eq!(
            effective_download_dir_with_root(&settings, &data_dir, Some(&system_root)),
            system_root.join("TuneUnseal")
        );
        settings.download_dir = "bad\0path".into();
        assert_eq!(
            effective_download_dir_with_root(&settings, &data_dir, Some(&system_root)),
            system_root.join("TuneUnseal")
        );
    }

    // ---- download pipeline

    #[test]
    fn downloads_successfully_with_readable_name_extension_and_cleanup() {
        let server = MockServer::start();
        let body = audio_body(7, online::MIN_DOWNLOADED_BYTES as usize + 512);
        server.add(
            "/audio",
            resp(200, "audio/flac", body.clone()),
        );
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("nested").join("downloads");
        let track = track(
            "合成曲目",
            "示例歌手",
            "mp3",
            Some(server.url("/audio")),
        );
        let path = download_online_track(&track, &target, &test_config()).unwrap();
        assert_eq!(path, target.join("合成曲目 - 示例歌手.flac"));
        assert_eq!(fs::read(&path).unwrap(), body);
        assert_no_part_files(&target);
        assert_eq!(fs::read_dir(&target).unwrap().count(), 1);
    }

    fn fixture_audio(name: &str) -> Vec<u8> {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../tuneunseal-player/tests/fixtures/audio")
                .join(name),
        )
        .unwrap()
    }

    #[test]
    fn download_embeds_cover_in_mp3_and_flac_and_library_scan_reads_it() {
        let server = MockServer::start();
        server.add(
            "/cover.png",
            resp(200, "image/png", crate::cover::TEST_PNG_1X1.to_vec()),
        );
        for (name, content_type, ext) in [
            ("music.mp3", "audio/mpeg", "mp3"),
            ("music.flac", "audio/flac", "flac"),
        ] {
            let body = fixture_audio(name);
            let route = format!("/song-{ext}");
            server.add(&route, resp(200, content_type, body.clone()));
            let dir = tempfile::tempdir().unwrap();
            let cache = tempfile::tempdir().unwrap();
            let mut track = track("带封面", "歌手", ext, Some(server.url(&route)));
            track.id = format!("cover-{ext}");
            track.cover_url = Some(server.url("/cover.png"));

            let outcome =
                download_online_track_with_report(&track, dir.path(), &test_config()).unwrap();
            assert_eq!(outcome.cover_warning, None, "{ext}");
            assert_eq!(outcome.path.extension().and_then(|e| e.to_str()), Some(ext));
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "{ext}");
            assert_no_part_files(dir.path());

            let tagged = lofty::read_from_path(&outcome.path).unwrap();
            let tag = tagged.primary_tag().or_else(|| tagged.first_tag()).unwrap();
            assert_eq!(tag.pictures().len(), 1, "{ext}");
            assert_eq!(tag.pictures()[0].data(), crate::cover::TEST_PNG_1X1, "{ext}");
            assert_eq!(
                tag.pictures()[0].pic_type(),
                lofty::picture::PictureType::CoverFront,
                "{ext}"
            );

            let scanned = crate::library::scan_file(&outcome.path, cache.path()).unwrap();
            let cover_path = scanned
                .cover_path
                .as_ref()
                .unwrap_or_else(|| panic!("{ext}: embedded cover not extracted"));
            assert_eq!(
                fs::read(cover_path).unwrap(),
                crate::cover::TEST_PNG_1X1,
                "{ext}"
            );
            assert!(scanned.duration_ms > 0, "{ext}: audio metadata missing");
        }
    }

    #[test]
    fn cover_failures_still_publish_original_audio_with_warning() {
        let server = MockServer::start();
        let mp3 = fixture_audio("music.mp3");
        server.add("/song.mp3", resp(200, "audio/mpeg", mp3.clone()));
        server.add(
            "/cover-404.jpg",
            resp(404, "text/plain", b"not found".to_vec()),
        );
        server.add(
            "/cover-html.jpg",
            resp(
                200,
                "text/html; charset=utf-8",
                b"<html>blocked</html>".to_vec(),
            ),
        );
        server.add(
            "/cover-fake.jpg",
            resp(
                200,
                "application/octet-stream",
                b"<html>not an image</html>".to_vec(),
            ),
        );
        server.add(
            "/cover-huge.jpg",
            resp(
                200,
                "image/jpeg",
                crate::cover::TEST_PNG_1X1.to_vec(),
            )
            .with_content_length(crate::cover::COVER_MAX_BYTES as usize + 1),
        );
        server.add(
            "/cover-slow.jpg",
            resp(
                200,
                "image/png",
                crate::cover::TEST_PNG_1X1.to_vec(),
            )
            .with_delay(Duration::from_millis(700)),
        );

        let cases = [
            ("/cover-404.jpg", "HTTP 404"),
            ("/cover-html.jpg", "图片"),
            ("/cover-fake.jpg", "图片"),
            ("/cover-huge.jpg", "大小上限"),
            ("/cover-slow.jpg", "超时"),
        ];
        for (index, (cover_route, expected)) in cases.into_iter().enumerate() {
            let dir = tempfile::tempdir().unwrap();
            let cache = tempfile::tempdir().unwrap();
            let mut track = track(
                &format!("封面失败{index}"),
                "歌手",
                "mp3",
                Some(server.url("/song.mp3")),
            );
            track.id = format!("cover-fail-{index}");
            track.cover_url = Some(server.url(cover_route));
            let mut config = test_config();
            config.timeouts.audio_probe = Duration::from_millis(250);

            let outcome = download_online_track_with_report(&track, dir.path(), &config)
                .unwrap_or_else(|err| panic!("{cover_route}: {err}"));
            let warning = outcome
                .cover_warning
                .as_deref()
                .unwrap_or_else(|| panic!("{cover_route}: missing cover warning"));
            assert!(
                warning.contains(expected),
                "{cover_route}: warning {warning:?} lacks {expected:?}"
            );
            assert_eq!(fs::read(&outcome.path).unwrap(), mp3, "{cover_route}");
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1, "{cover_route}");
            assert_no_part_files(dir.path());

            // The published file is still a readable, playable audio file.
            let scanned = crate::library::scan_file(&outcome.path, cache.path()).unwrap();
            assert!(scanned.duration_ms > 0, "{cover_route}");
        }
    }

    #[test]
    fn unique_numbering_never_overwrites_existing_files() {
        let server = MockServer::start();
        let first = audio_body(1, online::MIN_DOWNLOADED_BYTES as usize + 64);
        let second = audio_body(2, online::MIN_DOWNLOADED_BYTES as usize + 64);
        server.add_sequence(
            "/audio.mp3",
            vec![
                resp(200, "audio/mpeg", first.clone()),
                resp(200, "audio/mpeg", second.clone()),
                resp(200, "audio/mpeg", second.clone()),
            ],
        );
        let dir = tempfile::tempdir().unwrap();
        let track = track("歌曲", "歌手", "mp3", Some(server.url("/audio.mp3")));
        let existing = dir.path().join("歌曲 - 歌手.mp3");
        fs::write(&existing, b"original").unwrap();

        let p1 = download_online_track(&track, dir.path(), &test_config()).unwrap();
        let p2 = download_online_track(&track, dir.path(), &test_config()).unwrap();
        assert_eq!(p1, dir.path().join("歌曲 - 歌手 (1).mp3"));
        assert_eq!(p2, dir.path().join("歌曲 - 歌手 (2).mp3"));
        assert_eq!(fs::read(&existing).unwrap(), b"original");
        assert_eq!(fs::read(&p1).unwrap(), first);
        assert_eq!(fs::read(&p2).unwrap(), second);
        assert_no_part_files(dir.path());
    }

    #[test]
    fn publish_never_overwrites_existing_target() {
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join(".tuneunseal-test.part");
        let target = dir.path().join("歌曲 - 歌手.mp3");
        fs::write(&temp, b"new-audio").unwrap();
        fs::write(&target, b"original").unwrap();

        let err = publish_no_overwrite(&temp, &target).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&target).unwrap(), b"original");
        // The temp source survives a failed publish so the caller can retry.
        assert_eq!(fs::read(&temp).unwrap(), b"new-audio");

        let free = dir.path().join("歌曲 - 歌手 (1).mp3");
        let temp_removed = publish_no_overwrite(&temp, &free).unwrap();
        assert!(temp_removed);
        assert_eq!(fs::read(&free).unwrap(), b"new-audio");
        assert!(!temp.exists());
    }

    #[test]
    fn publish_succeeds_when_temp_cleanup_fails() {
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join(".tuneunseal-keep.part");
        let target = dir.path().join("cleanup-failed.flac");
        fs::write(&temp, b"payload").unwrap();

        let temp_removed = publish_no_overwrite_with(&temp, &target, |_| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "simulated cleanup failure",
            ))
        })
        .unwrap();
        assert!(!temp_removed);
        assert_eq!(fs::read(&target).unwrap(), b"payload");
        assert_eq!(fs::read(&temp).unwrap(), b"payload");
    }

    fn unsupported_hard_link(_from: &Path, _to: &Path) -> std::io::Result<()> {
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "simulated filesystem without hard links",
        ))
    }

    fn fallback_publish(from: &Path, to: &Path) -> std::io::Result<bool> {
        publish_no_overwrite_with_ops(
            from,
            to,
            |from, to| unsupported_hard_link(from, to),
            |from, to| publish_via_exclusive_create(from, to),
            |path| fs::remove_file(path),
        )
    }

    #[test]
    fn fallback_publish_without_hard_links_never_overwrites_and_cleans_temp() {
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join(".tuneunseal-fallback.part");
        let target = dir.path().join("fallback.mp3");
        fs::write(&temp, b"new-audio").unwrap();

        let temp_removed = fallback_publish(&temp, &target).unwrap();
        assert!(temp_removed);
        assert_eq!(fs::read(&target).unwrap(), b"new-audio");
        assert!(!temp.exists());

        // Existing destination is preserved and the temp source survives for retry.
        fs::write(&temp, b"replacement").unwrap();
        let err = fallback_publish(&temp, &target).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&target).unwrap(), b"new-audio");
        assert_eq!(fs::read(&temp).unwrap(), b"replacement");
    }

    #[test]
    fn fallback_copy_failure_removes_partially_created_target() {
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join(".tuneunseal-fail.part");
        let target = dir.path().join("partial.mp3");
        fs::write(&temp, b"payload").unwrap();

        let err = publish_via_exclusive_create_with(&temp, &target, |source, dest| {
            let mut buffer = [0u8; 3];
            let read = source.read(&mut buffer)?;
            dest.write_all(&buffer[..read])?;
            Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "simulated copy failure",
            ))
        })
        .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Other);
        assert!(!target.exists());
        assert_eq!(fs::read(&temp).unwrap(), b"payload");
    }

    #[test]
    fn concurrent_fallback_publish_to_same_target_keeps_exactly_one_winner() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("fallback-race.mp3");
        let sources = [
            dir.path().join(".tuneunseal-a.part"),
            dir.path().join(".tuneunseal-b.part"),
        ];
        fs::write(&sources[0], b"aaaa").unwrap();
        fs::write(&sources[1], b"bbbb").unwrap();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let handles = sources.clone().map(|source| {
            let target = target.clone();
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                fallback_publish(&source, &target)
            })
        });

        let mut successes = 0;
        let mut exists_failures = 0;
        for handle in handles {
            match handle.join().unwrap() {
                Ok(_) => successes += 1,
                Err(err) => {
                    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
                    exists_failures += 1;
                }
            }
        }
        assert_eq!(successes, 1);
        assert_eq!(exists_failures, 1);
        let content = fs::read(&target).unwrap();
        assert!(content == b"aaaa" || content == b"bbbb");
        let remaining = sources.iter().filter(|path| path.exists()).count();
        assert_eq!(remaining, 1);
    }

    #[test]
    fn fallback_download_pipeline_preserves_existing_and_cleans_temp_on_failure() {
        let server = MockServer::start();
        let body = audio_body(11, online::MIN_DOWNLOADED_BYTES as usize + 256);
        server.add("/fallback.mp3", resp(200, "audio/mpeg", body.clone()));
        let dir = tempfile::tempdir().unwrap();
        let track = track("兼容盘", "歌手", "mp3", Some(server.url("/fallback.mp3")));
        let existing = dir.path().join("兼容盘 - 歌手.mp3");
        fs::write(&existing, b"original").unwrap();

        let path = download_online_track_with_publisher(
            &track,
            dir.path(),
            &test_config(),
            |from, to| fallback_publish(from, to),
        )
        .unwrap();
        assert_eq!(path, dir.path().join("兼容盘 - 歌手 (1).mp3"));
        assert_eq!(fs::read(&existing).unwrap(), b"original");
        assert_eq!(fs::read(&path).unwrap(), body);
        assert_no_part_files(dir.path());

        // When fallback publication fails, the temp .part file is cleaned up.
        let fail_dir = tempfile::tempdir().unwrap();
        let fail_publish = |_: &Path, _: &Path| {
            Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "simulated publish failure",
            ))
        };
        let err = download_online_track_with_publisher(
            &track,
            fail_dir.path(),
            &test_config(),
            fail_publish,
        )
        .unwrap_err();
        assert!(err.to_string().contains("保存下载文件失败"), "{err}");
        assert_no_part_files(fail_dir.path());
        assert_eq!(fs::read_dir(fail_dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn concurrent_publish_to_same_target_keeps_exactly_one_winner() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("race.mp3");
        let sources = [
            dir.path().join(".tuneunseal-a.part"),
            dir.path().join(".tuneunseal-b.part"),
        ];
        fs::write(&sources[0], b"aaaa").unwrap();
        fs::write(&sources[1], b"bbbb").unwrap();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let handles = sources.clone().map(|source| {
            let target = target.clone();
            let barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                barrier.wait();
                publish_no_overwrite(&source, &target)
            })
        });

        let mut successes = 0;
        let mut exists_failures = 0;
        for handle in handles {
            match handle.join().unwrap() {
                Ok(_) => successes += 1,
                Err(err) => {
                    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
                    exists_failures += 1;
                }
            }
        }
        assert_eq!(successes, 1);
        assert_eq!(exists_failures, 1);
        let content = fs::read(&target).unwrap();
        assert!(content == b"aaaa" || content == b"bbbb");
        // The winner's temp name is removed; the loser's temp file remains.
        let remaining = sources.iter().filter(|path| path.exists()).count();
        assert_eq!(remaining, 1);
    }

    #[cfg(windows)]
    #[test]
    fn windows_publish_succeeds_when_temp_delete_is_blocked() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join(".tuneunseal-open.part");
        let target = dir.path().join("open-blocked.mp3");
        fs::write(&temp, b"payload").unwrap();
        // Keep a handle without FILE_SHARE_DELETE so publishing can link the
        // file while removing the temp name fails; the published copy must
        // still be reported as success.
        const FILE_SHARE_READ: u32 = 0x1;
        const FILE_SHARE_WRITE: u32 = 0x2;
        let held = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .open(&temp)
            .unwrap();
        let temp_removed = publish_no_overwrite(&temp, &target).unwrap();
        drop(held);
        assert!(!temp_removed, "temp delete should be blocked by the open handle");
        assert_eq!(fs::read(&target).unwrap(), b"payload");
        assert_eq!(fs::read(&temp).unwrap(), b"payload");
    }

    #[test]
    fn concurrent_downloads_of_same_track_get_distinct_files() {
        let server = MockServer::start();
        let body = audio_body(9, online::MIN_DOWNLOADED_BYTES as usize + 128);
        server.add("/same.flac", resp(200, "audio/flac", body.clone()));
        let dir = Arc::new(tempfile::tempdir().unwrap());
        let url = server.url("/same.flac");
        let config = test_config();

        let mut handles = Vec::new();
        for _ in 0..4 {
            let dir = dir.clone();
            let url = url.clone();
            let config = config.clone();
            handles.push(thread::spawn(move || {
                let track = track("并发", "测试", "flac", Some(url));
                download_online_track(&track, dir.path(), &config).unwrap()
            }));
        }
        let mut paths: Vec<PathBuf> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), 4);
        for path in &paths {
            assert_eq!(fs::read(path).unwrap(), body);
        }
        assert_no_part_files(dir.path());
    }

    #[test]
    fn short_audio_http_error_oversize_and_network_failure_clean_up_temp_files() {
        let server = MockServer::start();
        server.add(
            "/short.mp3",
            resp(200, "audio/mpeg", audio_body(3, 1024)),
        );
        server.add("/missing.mp3", resp(500, "text/plain", b"boom".to_vec()));
        server.add(
            "/huge.mp3",
            resp(200, "audio/mpeg", audio_body(4, 64))
                .with_content_length(AUDIO_MAX_BYTES as usize + 1),
        );
        server.add(
            "/html.mp3",
            resp(
                200,
                "text/html; charset=utf-8",
                audio_body(5, online::MIN_DOWNLOADED_BYTES as usize + 128),
            ),
        );
        let dir = tempfile::tempdir().unwrap();

        let short = track("短", "", "mp3", Some(server.url("/short.mp3")));
        let err = download_online_track(&short, dir.path(), &test_config()).unwrap_err();
        assert_single_prefix(&err, "下载失败：");
        assert!(err.to_string().contains("音频过短"), "{err}");
        assert_no_part_files(dir.path());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);

        let missing = track("错", "", "mp3", Some(server.url("/missing.mp3")));
        let err = download_online_track(&missing, dir.path(), &test_config()).unwrap_err();
        assert_single_prefix(&err, "下载失败：");
        assert!(err.to_string().contains("HTTP 500"), "{err}");
        assert_no_part_files(dir.path());

        let huge = track("大", "", "mp3", Some(server.url("/huge.mp3")));
        let err = download_online_track(&huge, dir.path(), &test_config()).unwrap_err();
        assert_single_prefix(&err, "下载失败：");
        assert!(err.to_string().contains("大小上限"), "{err}");
        assert_no_part_files(dir.path());

        let html = track("假", "", "mp3", Some(server.url("/html.mp3")));
        let err = download_online_track(&html, dir.path(), &test_config()).unwrap_err();
        assert_single_prefix(&err, "下载失败：");
        assert!(err.to_string().contains("不是音频"), "{err}");
        assert_no_part_files(dir.path());

        // Unknown extension must fail before writing any final file.
        let unknown = track(
            "未知格式",
            "",
            "",
            Some(server.url("/noext")),
        );
        server.add(
            "/noext",
            resp(
                200,
                "application/octet-stream",
                audio_body(6, online::MIN_DOWNLOADED_BYTES as usize + 128),
            ),
        );
        let err = download_online_track(&unknown, dir.path(), &test_config()).unwrap_err();
        assert_single_prefix(&err, "下载失败：");
        assert!(err.to_string().contains("扩展名"), "{err}");
        assert_no_part_files(dir.path());

        // Network failure: connect to a closed local port.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let offline = track("断网", "", "mp3", Some(format!("http://{addr}/x.mp3")));
        let mut config = test_config();
        config.timeouts.connect = Duration::from_millis(400);
        config.timeouts.download = Duration::from_secs(1);
        let err = download_online_track(&offline, dir.path(), &config).unwrap_err();
        assert_single_prefix(&err, "下载失败：");
        let text = err.to_string();
        assert!(
            text.contains("网络") || text.contains("超时"),
            "{text}"
        );
        assert_no_part_files(dir.path());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    fn assert_single_prefix(err: &CoreError, prefix: &str) {
        let text = err.to_string();
        assert!(text.starts_with(prefix), "{text}");
        assert_eq!(text.matches(prefix).count(), 1, "{text}");
    }

    #[test]
    fn rejects_unplayable_tracks_and_unusable_download_paths() {
        let dir = tempfile::tempdir().unwrap();
        let mut hidden = track("隐藏", "", "mp3", Some("https://example.com/a.mp3".into()));
        hidden.playable = false;
        hidden.hidden_reason = Some(online::HiddenReason::TrialClip);
        let err = download_online_track(&hidden, dir.path(), &test_config()).unwrap_err();
        assert_single_prefix(&err, "下载失败：");
        assert!(err.to_string().contains("不可下载"), "{err}");

        let ok = track("可播", "", "mp3", Some("https://example.com/a.mp3".into()));
        // A file where the directory should be makes creation fail with a readable error.
        let blocked = dir.path().join("not-a-dir");
        fs::write(&blocked, b"x").unwrap();
        let err = download_online_track(&ok, &blocked, &test_config()).unwrap_err();
        assert_single_prefix(&err, "下载失败：");
        assert!(err.to_string().contains("无法创建下载目录"), "{err}");
        assert_no_part_files(dir.path());
    }

    #[test]
    fn clearing_cache_keeps_files_in_custom_download_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let store = crate::store::Store::new(
            tmp.path().join("data"),
            tmp.path().join("cache"),
        );
        store.ensure_dirs().unwrap();
        let downloads = tmp.path().join("custom-downloads");
        fs::create_dir_all(&downloads).unwrap();
        let kept = downloads.join("song.mp3");
        fs::write(&kept, b"downloaded").unwrap();
        let cached = store.remote_dir().join("demo").join("hash.mp3");
        fs::create_dir_all(cached.parent().unwrap()).unwrap();
        fs::write(&cached, b"cached").unwrap();

        let mut settings = Settings::default();
        settings.download_dir = downloads.to_string_lossy().to_string();
        store.save_settings(&settings).unwrap();
        let removed = store.clear_cache().unwrap();
        assert!(removed >= 1);
        assert!(!cached.exists());
        assert!(kept.exists());
        assert_eq!(fs::read(&kept).unwrap(), b"downloaded");
        assert_eq!(store.load_settings().download_dir, settings.download_dir);
    }
}
