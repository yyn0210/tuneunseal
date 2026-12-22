//! M3U/M3U8 playlist parsing, import preparation and export formatting.

use crate::library;
use crate::model::{track_id_for_path, Track};
use crate::CoreError;
use std::fs;
use std::path::{Path, PathBuf};

/// One meaningful entry parsed from an M3U file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct M3uEntry {
    pub title: Option<String>,
    pub duration_secs: Option<u64>,
    pub path: String,
}

/// Raw parse result before resolving entries against the filesystem.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedM3u {
    pub name: Option<String>,
    pub entries: Vec<M3uEntry>,
    /// Entries skipped during parsing (for example remote URLs).
    pub skipped: usize,
}

fn strip_prefix_ignore_ascii_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        text.get(prefix.len()..)
    } else {
        None
    }
}

fn is_remote_uri(path: &str) -> bool {
    path.contains("://")
}

fn parse_extinf(rest: &str) -> (Option<u64>, Option<String>) {
    let (duration_part, title) = match rest.split_once(',') {
        Some((duration, title)) => (duration.trim(), Some(title.trim().to_string())),
        None => (rest.trim(), None),
    };
    let duration_secs = duration_part
        .parse::<i64>()
        .ok()
        .filter(|value| *value >= 0)
        .map(|value| value as u64);
    let title = title.filter(|title| !title.is_empty());
    (duration_secs, title)
}

/// Parse M3U/M3U8 content into its playlist name, local entries and skipped count.
pub fn parse_m3u(content: &str) -> ParsedM3u {
    let mut parsed = ParsedM3u::default();
    let mut pending_title: Option<String> = None;
    let mut pending_duration: Option<u64> = None;

    for raw_line in content.trim_start_matches('\u{feff}').lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('#') {
            if let Some(rest) = strip_prefix_ignore_ascii_case(rest, "PLAYLIST:") {
                if parsed.name.is_none() {
                    let name = rest.trim();
                    if !name.is_empty() {
                        parsed.name = Some(name.to_string());
                    }
                }
            } else if let Some(rest) = strip_prefix_ignore_ascii_case(rest, "EXTINF:") {
                let (duration, title) = parse_extinf(rest);
                pending_duration = duration;
                pending_title = title;
            }
            // Other comments (including #EXTM3U) are ignored.
            continue;
        }
        let path = line.trim().trim_matches('"').trim();
        if path.is_empty() {
            pending_title = None;
            pending_duration = None;
            continue;
        }
        if is_remote_uri(path) {
            parsed.skipped += 1;
        } else {
            parsed.entries.push(M3uEntry {
                title: pending_title.take(),
                duration_secs: pending_duration.take(),
                path: path.to_string(),
            });
        }
        pending_title = None;
        pending_duration = None;
    }
    parsed
}

/// Resolve a raw M3U path entry relative to the playlist file's directory.
pub fn resolve_entry_path(entry: &str, base_dir: &Path) -> Option<PathBuf> {
    let trimmed = entry.trim().trim_matches('"').trim();
    if trimmed.is_empty() || is_remote_uri(trimmed) {
        return None;
    }
    let raw = PathBuf::from(trimmed);
    let candidate = if raw.is_absolute() {
        raw
    } else {
        base_dir.join(raw)
    };
    if candidate.is_file() {
        Some(fs::canonicalize(&candidate).unwrap_or(candidate))
    } else {
        None
    }
}

/// Fully prepared import data, ready to be applied to library/playlists on the UI thread.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct M3uImportPrepared {
    /// Base playlist name before de-duplication against existing playlists.
    pub playlist_name: String,
    /// Ordered track ids (existing or newly scanned), de-duplicated.
    pub track_ids: Vec<String>,
    /// Tracks scanned from local files that were not in the library yet.
    pub new_tracks: Vec<Track>,
    pub skipped: usize,
}

/// Parse an M3U file and prepare its import: match known library tracks, scan
/// supported local files outside the library, and count skipped entries.
///
/// This performs filesystem reads/decoding and should be called from a
/// background thread by the UI.
pub fn prepare_m3u_import(
    content: &str,
    file_stem: &str,
    base_dir: &Path,
    known_tracks: &[Track],
    cache_dir: &Path,
) -> Result<M3uImportPrepared, CoreError> {
    let parsed = parse_m3u(content);
    let playlist_name = parsed
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| name.to_string())
        .or_else(|| {
            let stem = file_stem.trim();
            if stem.is_empty() {
                None
            } else {
                Some(stem.to_string())
            }
        })
        .unwrap_or_else(|| "导入的歌单".to_string());

    let mut prepared = M3uImportPrepared {
        playlist_name,
        track_ids: Vec::new(),
        new_tracks: Vec::new(),
        skipped: parsed.skipped,
    };

    for entry in &parsed.entries {
        let Some(resolved) = resolve_entry_path(&entry.path, base_dir) else {
            prepared.skipped += 1;
            continue;
        };
        let id = track_id_for_path(&resolved);
        if let Some(track) = known_tracks
            .iter()
            .find(|track| track.id == id || track.path == resolved)
        {
            if !prepared.track_ids.iter().any(|existing| existing == &track.id) {
                prepared.track_ids.push(track.id.clone());
            }
            continue;
        }
        if prepared.new_tracks.iter().any(|track| track.id == id)
            || prepared.track_ids.iter().any(|existing| existing == &id)
        {
            if !prepared.track_ids.iter().any(|existing| existing == &id) {
                prepared.track_ids.push(id);
            }
            continue;
        }
        let ext = resolved
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !library::is_supported_extension(&ext) {
            prepared.skipped += 1;
            continue;
        }
        match library::scan_file(&resolved, cache_dir) {
            Ok(track) => {
                if !prepared.track_ids.iter().any(|existing| existing == &track.id) {
                    prepared.track_ids.push(track.id.clone());
                }
                prepared.new_tracks.push(track);
            }
            Err(_) => {
                prepared.skipped += 1;
            }
        }
    }
    Ok(prepared)
}

fn sanitize_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

fn printable_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        raw.to_string()
    }
}

/// Format a playlist as UTF-8 M3U text with absolute track paths.
pub fn format_m3u(playlist_name: &str, tracks: &[Track]) -> String {
    let mut out = String::from("#EXTM3U\n");
    out.push_str(&format!("#PLAYLIST:{}\n", sanitize_line(playlist_name.trim())));
    for track in tracks {
        let secs = track.duration_ms / 1000;
        let artist = sanitize_line(track.artist.trim());
        let title = sanitize_line(track.title.trim());
        let display = if artist.is_empty() {
            title
        } else {
            format!("{artist} - {title}")
        };
        out.push_str(&format!("#EXTINF:{secs},{display}\n"));
        out.push_str(&format!("{}\n", printable_path(&track.path)));
    }
    out
}

/// Atomically write formatted M3U text to `path`.
pub fn write_m3u_file(path: &Path, content: &str) -> Result<(), CoreError> {
    crate::write_file_atomic(path, content.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("tuneunseal-m3u-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, b"dummy audio bytes").unwrap();
    }

    fn track_for(path: &Path) -> Track {
        let canonical = fs::canonicalize(path).unwrap();
        Track {
            id: track_id_for_path(&canonical),
            path: canonical,
            title: "标题".into(),
            artist: "歌手".into(),
            album: "专辑".into(),
            duration_ms: 65_400,
            format: "mp3".into(),
            encrypted: false,
            cover_path: None,
            lyrics: None,
            added_at_ms: 1,
        }
    }

    #[test]
    fn parses_extinf_playlist_and_skips_urls() {
        let content = "\u{feff}#EXTM3U\r\n#PLAYLIST:我的歌单\r\n#EXTINF:123,歌手 - 标题\r\nC:\\Music\\a.mp3\r\n# comment\r\nhttps://example.com/b.mp3\r\nrelative/b.flac\r\n";
        let parsed = parse_m3u(content);
        assert_eq!(parsed.name.as_deref(), Some("我的歌单"));
        assert_eq!(parsed.skipped, 1);
        assert_eq!(parsed.entries.len(), 2);
        assert_eq!(parsed.entries[0].path, "C:\\Music\\a.mp3");
        assert_eq!(parsed.entries[0].title.as_deref(), Some("歌手 - 标题"));
        assert_eq!(parsed.entries[0].duration_secs, Some(123));
        assert_eq!(parsed.entries[1].path, "relative/b.flac");
    }

    #[test]
    fn non_ascii_comment_lines_are_ignored_without_panicking() {
        let content = "#EXTM3U\n# 播放列表\n# 创建时间: 2024\n#作者: 某人\n#我的收藏\n#EXTINF:1,标题\nC:\\Music\\a.mp3\n#注释最后一行";
        let parsed = parse_m3u(content);
        assert_eq!(parsed.entries.len(), 1);
        assert_eq!(parsed.entries[0].path, "C:\\Music\\a.mp3");
        assert_eq!(parsed.skipped, 0);
        // A non-ASCII comment that is shorter than the ASCII tag prefix.
        let short = parse_m3u("#音\n#主");
        assert!(short.entries.is_empty());
    }

    #[test]
    fn prepare_matches_known_scans_new_and_counts_skipped() {
        let dir = temp_dir("prepare");
        let playlist_dir = dir.join("list");
        let music_dir = dir.join("music");
        fs::create_dir_all(&playlist_dir).unwrap();
        fs::create_dir_all(&music_dir).unwrap();
        let existing = music_dir.join("known.mp3");
        let fresh = music_dir.join("fresh.mp3");
        let unsupported = music_dir.join("cover.jpg");
        touch(&existing);
        touch(&fresh);
        touch(&unsupported);
        let known_track = track_for(&existing);
        let content = format!(
            "#EXTM3U\n#EXTINF:1,Known\n{}\n#EXTINF:2,Fresh\n../music/fresh.mp3\n../music/missing.mp3\n../music/cover.jpg\nhttps://example.com/x.mp3\n../music/known.mp3\n",
            existing.display()
        );
        let cache_dir = dir.join("cache");
        let prepared = prepare_m3u_import(
            &content,
            "我的导入",
            &playlist_dir,
            std::slice::from_ref(&known_track),
            &cache_dir,
        )
        .unwrap();
        assert_eq!(prepared.playlist_name, "我的导入");
        assert_eq!(prepared.track_ids.len(), 2);
        assert_eq!(prepared.track_ids[0], known_track.id);
        assert_eq!(prepared.new_tracks.len(), 1);
        assert_eq!(prepared.new_tracks[0].title, "fresh");
        assert_eq!(prepared.new_tracks[0].id, track_id_for_path(&fs::canonicalize(&fresh).unwrap()));
        // missing + unsupported + url
        assert_eq!(prepared.skipped, 3);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn playlist_name_priority_and_fallback() {
        let dir = temp_dir("name");
        let known: Vec<Track> = Vec::new();
        let cache = dir.join("cache");
        let parsed = prepare_m3u_import("#EXTM3U\n", "文件歌单", &dir, &known, &cache).unwrap();
        assert_eq!(parsed.playlist_name, "文件歌单");
        let parsed = prepare_m3u_import("#PLAYLIST:显式名称\n", "文件歌单", &dir, &known, &cache).unwrap();
        assert_eq!(parsed.playlist_name, "显式名称");
        let parsed = prepare_m3u_import("", "  ", &dir, &known, &cache).unwrap();
        assert_eq!(parsed.playlist_name, "导入的歌单");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn formats_and_writes_utf8_m3u() {
        let dir = temp_dir("format");
        let file = dir.join("a.mp3");
        touch(&file);
        let mut track = track_for(&file);
        track.artist = "歌手".into();
        track.title = "歌\n曲".into();
        track.duration_ms = 199_999;
        let content = format_m3u("我的\n歌单", std::slice::from_ref(&track));
        assert!(content.starts_with("#EXTM3U\n#PLAYLIST:我的 歌单\n"));
        assert!(content.contains("#EXTINF:199,歌手 - 歌 曲\n"));
        assert!(content.contains(&format!("{}\n", printable_path(&track.path))));
        assert!(!content.contains(r"\\?\C:\"));
        let target = dir.join("out.m3u8");
        fs::write(&target, "old content").unwrap();
        write_m3u_file(&target, &content).unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), content);
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn export_strips_windows_verbatim_prefixes() {
        let mut verbatim = Track {
            id: "id".into(),
            path: PathBuf::from(r"\\?\C:\Music\a.mp3"),
            title: "标题".into(),
            artist: "歌手".into(),
            album: "专辑".into(),
            duration_ms: 1_000,
            format: "mp3".into(),
            encrypted: false,
            cover_path: None,
            lyrics: None,
            added_at_ms: 1,
        };
        let content = format_m3u("p", std::slice::from_ref(&verbatim));
        assert!(content.contains("\nC:\\Music\\a.mp3\n"), "{content}");
        verbatim.path = PathBuf::from(r"\\?\UNC\server\share\a.mp3");
        let content = format_m3u("p", std::slice::from_ref(&verbatim));
        assert!(
            content.contains("\n\\\\server\\share\\a.mp3\n"),
            "{content}"
        );
    }
}
