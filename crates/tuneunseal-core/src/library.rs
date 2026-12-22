//! Local library scanning, metadata extraction and merging.

use crate::crypto::{self, CryptoMeta, DecryptOutcome};
use crate::model::{now_ms, track_id_for_path, LibraryData, Track};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, ItemKey};
use std::fs;
use std::path::{Path, PathBuf};

/// Audio extensions that Rodio can decode without decryption.
pub const PLAIN_AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "ogg", "oga", "m4a", "mp4", "aac", "aiff", "aif", "alac",
];

pub fn is_plain_audio_extension(ext: &str) -> bool {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    PLAIN_AUDIO_EXTENSIONS.contains(&ext.as_str())
}

pub fn is_supported_extension(ext: &str) -> bool {
    is_plain_audio_extension(ext) || crypto::is_encrypted_extension(&ext.trim_start_matches('.'))
}

/// Result of scanning one or more folders.
#[derive(Clone, Debug, Default)]
pub struct ScanReport {
    pub tracks: Vec<Track>,
    pub skipped: usize,
    pub errors: Vec<String>,
}

fn cover_extension(mime: Option<&str>, bytes: &[u8]) -> &'static str {
    if let Some(mime) = mime {
        let mime = mime.to_ascii_lowercase();
        if mime.contains("png") {
            return "png";
        }
        if mime.contains("webp") {
            return "webp";
        }
        if mime.contains("gif") {
            return "gif";
        }
        if mime.contains("jpeg") || mime.contains("jpg") {
            return "jpg";
        }
    }
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        "jpg"
    }
}

fn save_cover(dir: &Path, track_id: &str, bytes: &[u8], mime: Option<&str>) -> Option<PathBuf> {
    if bytes.is_empty() {
        return None;
    }
    let _ = fs::create_dir_all(dir);
    let path = dir.join(format!("{track_id}.{}", cover_extension(mime, bytes)));
    match fs::write(&path, bytes) {
        Ok(()) => Some(path),
        Err(_) => None,
    }
}

fn read_sidecar_lyrics(path: &Path) -> Option<String> {
    let lrc = path.with_extension("lrc");
    if !lrc.is_file() {
        return None;
    }
    match fs::read_to_string(&lrc) {
        Ok(text) if !text.trim().is_empty() => Some(text),
        _ => None,
    }
}

/// Build a [`Track`] from metadata. Uses `decrypted_path` for tag reading when the source is
/// encrypted, and falls back to `crypto_meta` / the file name when tags are missing.
fn build_track(
    source_path: &Path,
    decrypted_path: Option<&Path>,
    crypto_meta: Option<&CryptoMeta>,
    encrypted: bool,
    fallback_ext: &str,
    covers_dir: &Path,
) -> Track {
    let id = track_id_for_path(source_path);
    let tag_path = decrypted_path.unwrap_or(source_path);
    let tagged = lofty::read_from_path(tag_path).ok();

    let mut title: Option<String> = None;
    let mut artist = String::new();
    let mut album = String::new();
    let mut duration_ms = 0u64;
    let mut format = fallback_ext.to_ascii_lowercase();
    let mut cover_path: Option<PathBuf> = None;
    let mut inline_lyrics: Option<String> = None;

    if let Some(tagged) = &tagged {
        duration_ms = tagged.properties().duration().as_millis() as u64;
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title() {
                let t = t.trim().to_string();
                if !t.is_empty() {
                    title = Some(t);
                }
            }
            if let Some(a) = tag.artist() {
                artist = a.trim().to_string();
            }
            if let Some(a) = tag.album() {
                album = a.trim().to_string();
            }
            if let Some(text) = tag
                .get_string(ItemKey::Lyrics)
                .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
            {
                if !text.trim().is_empty() {
                    inline_lyrics = Some(text.to_string());
                }
            }
            if let Some(picture) = tag.pictures().first() {
                cover_path = save_cover(
                    covers_dir,
                    &id,
                    picture.data(),
                    picture.mime_type().map(|m| m.as_str()),
                );
            }
        }
    }

    if let Some(meta) = crypto_meta {
        if title.is_none() {
            if let Some(t) = meta.title.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                title = Some(t.to_string());
            }
        }
        if artist.is_empty() {
            if let Some(a) = meta.artist.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                artist = a.to_string();
            }
        }
        if album.is_empty() {
            if let Some(a) = meta.album.as_ref().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                album = a.to_string();
            }
        }
        if cover_path.is_none() {
            if let Some(bytes) = meta.cover.as_ref() {
                cover_path = save_cover(covers_dir, &id, bytes, None);
            }
        }
        if encrypted {
            if let Some(ext) = decrypted_path
                .and_then(|p| p.extension())
                .and_then(|e| e.to_str())
            {
                if !ext.is_empty() {
                    format = ext.to_ascii_lowercase();
                }
            }
        }
    }

    let title = title.unwrap_or_else(|| {
        source_path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "未知曲目".into())
    });
    let lyrics = read_sidecar_lyrics(source_path).or(inline_lyrics);

    Track {
        id,
        path: source_path.to_path_buf(),
        title,
        artist,
        album,
        duration_ms,
        format,
        encrypted,
        cover_path,
        lyrics,
        added_at_ms: now_ms(),
    }
}

/// Recursively scan a single root folder. Hidden directories (leading `.`) are skipped.
pub fn scan_root(root: &Path, cache_dir: &Path) -> ScanReport {
    let decrypted_dir = cache_dir.join("decrypted");
    let covers_dir = cache_dir.join("covers");
    let _ = fs::create_dir_all(&decrypted_dir);
    let _ = fs::create_dir_all(&covers_dir);

    let mut report = ScanReport::default();
    if !root.is_dir() {
        report.errors.push(format!("文件夹不存在：{}", root.display()));
        return report;
    }

    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) => {
                report.errors.push(format!("读取目录失败 {}：{err}", dir.display()));
                continue;
            }
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                let hidden = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with('.'));
                if !hidden {
                    stack.push(path);
                }
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            let Some(ext) = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
            else {
                report.skipped += 1;
                continue;
            };
            if crypto::is_encrypted_extension(&ext) {
                match crypto::decrypt_cached(&path, &decrypted_dir) {
                    Ok((decrypted_path, outcome)) => {
                        let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                        let track = build_track(
                            &canonical,
                            Some(&decrypted_path),
                            Some(&outcome.meta),
                            true,
                            &outcome.format,
                            &covers_dir,
                        );
                        report.tracks.push(track);
                    }
                    Err(err) => {
                        report.skipped += 1;
                        report
                            .errors
                            .push(format!("解密失败 {}：{err}", path.display()));
                    }
                }
            } else if is_plain_audio_extension(&ext) {
                let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                let track = build_track(&canonical, None, None, false, &ext, &covers_dir);
                report.tracks.push(track);
            } else {
                report.skipped += 1;
            }
        }
    }
    report.tracks.sort_by(|a, b| a.path.cmp(&b.path));
    report
}

/// Add a folder (recursively) to the library and merge its tracks (replacing existing entries
/// with the same stable id). Adding the same root twice does not duplicate roots or tracks.
pub fn add_root_to_library(library: &mut LibraryData, root: &Path, cache_dir: &Path) -> ScanReport {
    let canonical_root = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let report = scan_root(&canonical_root, cache_dir);
    if !library.roots.iter().any(|r| r == &canonical_root) {
        library.roots.push(canonical_root);
    }
    merge_tracks(&mut library.tracks, &report.tracks);
    report
}

/// Scan a single local audio file (plain or supported encrypted) into a [`Track`].
pub fn scan_file(path: &Path, cache_dir: &Path) -> Result<Track, String> {
    let decrypted_dir = cache_dir.join("decrypted");
    let covers_dir = cache_dir.join("covers");
    let _ = fs::create_dir_all(&decrypted_dir);
    let _ = fs::create_dir_all(&covers_dir);
    if !path.is_file() {
        return Err(format!("文件不存在：{}", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if crypto::is_encrypted_extension(&ext) {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let (decrypted_path, outcome) = crypto::decrypt_cached(&canonical, &decrypted_dir)
            .map_err(|err| format!("解密失败 {}：{err}", path.display()))?;
        Ok(build_track(
            &canonical,
            Some(&decrypted_path),
            Some(&outcome.meta),
            true,
            &outcome.format,
            &covers_dir,
        ))
    } else if is_plain_audio_extension(&ext) {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        Ok(build_track(&canonical, None, None, false, &ext, &covers_dir))
    } else {
        Err(format!("不支持的音频格式：{}", path.display()))
    }
}

/// Add individual local files to the library without registering a root folder.
/// Unsupported, missing or undecodable entries are counted as skipped.
pub fn add_files_to_library(
    library: &mut LibraryData,
    paths: &[PathBuf],
    cache_dir: &Path,
) -> ScanReport {
    let mut report = ScanReport::default();
    let mut accepted_ids: Vec<String> = Vec::new();
    for path in paths {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        if !is_supported_extension(&ext) {
            report.skipped += 1;
            continue;
        }
        if !path.is_file() {
            report.skipped += 1;
            report
                .errors
                .push(format!("文件不存在：{}", path.display()));
            continue;
        }
        match scan_file(path, cache_dir) {
            Ok(track) => {
                if !accepted_ids.iter().any(|id| id == &track.id) {
                    accepted_ids.push(track.id.clone());
                    report.tracks.push(track);
                }
            }
            Err(err) => {
                report.skipped += 1;
                report.errors.push(err);
            }
        }
    }
    merge_tracks(&mut library.tracks, &report.tracks);
    report
}

/// Rebuild the track list from all stored roots (drops tracks whose files are gone).
///
/// Single-file imports outside every stored root are preserved while their
/// file still exists; tracks inside roots or missing from disk are removed.
pub fn rescan_roots(library: &mut LibraryData, cache_dir: &Path) -> ScanReport {
    let roots = library.roots.clone();
    let previous_tracks = library.tracks.clone();
    let mut merged = ScanReport::default();
    for root in &roots {
        let report = scan_root(root, cache_dir);
        merged.tracks.extend(report.tracks);
        merged.skipped += report.skipped;
        merged.errors.extend(report.errors);
    }
    merged.tracks.sort_by(|a, b| a.path.cmp(&b.path));
    merged.tracks.dedup_by(|a, b| a.id == b.id);

    for existing in &previous_tracks {
        if merged.tracks.iter().any(|track| track.id == existing.id) {
            continue;
        }
        if roots.iter().any(|root| existing.path.starts_with(root)) {
            continue;
        }
        let supported = existing
            .path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(is_supported_extension);
        if supported && existing.path.is_file() {
            merged.tracks.push(existing.clone());
        }
    }
    merged.tracks.sort_by(|a, b| a.path.cmp(&b.path));
    merged.tracks.dedup_by(|a, b| a.id == b.id);
    library.tracks = merged.tracks.clone();
    merged
}

pub fn merge_tracks(existing: &mut Vec<Track>, incoming: &[Track]) {
    for track in incoming {
        if let Some(pos) = existing.iter().position(|t| t.id == track.id) {
            existing[pos] = track.clone();
        } else {
            existing.push(track.clone());
        }
    }
}

/// Convenience helper for decrypting an encrypted local file to a cached playable path.
pub fn decrypt_for_playback(path: &Path, cache_dir: &Path) -> Result<PathBuf, crate::crypto::CryptoError> {
    crypto::decrypt_cached(path, &cache_dir.join("decrypted")).map(|(p, _outcome)| p)
}

/// Extract cover bytes and metadata from a decrypted result (used by tests and UI helpers).
pub fn cover_from_outcome(outcome: &DecryptOutcome) -> Option<&[u8]> {
    outcome.meta.cover.as_deref()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_test_wav(path: &Path, secs: f32) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let sample_rate = 8_000u32;
        let frames = (sample_rate as f32 * secs) as u32;
        let data_len = frames * 2;
        let mut buf = Vec::with_capacity(44 + data_len as usize);
        buf.extend_from_slice(b"RIFF");
        buf.extend_from_slice(&(36 + data_len).to_le_bytes());
        buf.extend_from_slice(b"WAVEfmt ");
        buf.extend_from_slice(&16u32.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        buf.extend_from_slice(&2u16.to_le_bytes());
        buf.extend_from_slice(&16u16.to_le_bytes());
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&data_len.to_le_bytes());
        for i in 0..frames {
            let v = ((i as f32 / sample_rate as f32 * 440.0 * std::f32::consts::TAU).sin() * 8000.0) as i16;
            buf.extend_from_slice(&v.to_le_bytes());
        }
        fs::write(path, buf).unwrap();
    }

    #[test]
    fn scans_nested_audio_and_ignores_unrelated_and_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("music");
        write_test_wav(&root.join("a.wav"), 0.5);
        write_test_wav(&root.join("sub/b.wav"), 0.25);
        fs::write(root.join("notes.txt"), "hello").unwrap();
        write_test_wav(&root.join(".hidden/c.wav"), 0.25);
        fs::write(root.join("broken.ncm"), b"not an ncm file").unwrap();

        let cache = dir.path().join("cache");
        let report = scan_root(&root, &cache);
        let names: Vec<&str> = report.tracks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(names.len(), 2, "errors: {:?}", report.errors);
        assert!(names.contains(&"a"));
        assert!(names.contains(&"b"));
        assert!(report.skipped >= 2);
        assert!(report.errors.iter().any(|e| e.contains("broken.ncm")));
        for track in &report.tracks {
            assert!(track.duration_ms >= 200, "duration {} for {}", track.duration_ms, track.title);
            assert_eq!(track.format, "wav");
            assert!(!track.encrypted);
            assert_eq!(track.artist, "");
            assert_eq!(track.album, "");
        }
    }

    #[test]
    fn add_root_dedupes_and_persists_snapshot_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("music");
        write_test_wav(&root.join("a.wav"), 0.25);
        write_test_wav(&root.join("b.wav"), 0.25);
        let cache = dir.path().join("cache");
        let store = crate::store::Store::new(dir.path().join("data"), cache.clone());
        store.ensure_dirs().unwrap();

        let mut library = LibraryData::default();
        let r1 = add_root_to_library(&mut library, &root, &cache);
        assert_eq!(r1.tracks.len(), 2);
        let r2 = add_root_to_library(&mut library, &root, &cache);
        assert_eq!(r2.tracks.len(), 2);
        assert_eq!(library.tracks.len(), 2);
        assert_eq!(library.roots.len(), 1);

        store.save_library(&library).unwrap();
        let loaded = store.load_library();
        assert_eq!(loaded.tracks.len(), 2);
        assert_eq!(loaded.roots.len(), 1);

        // Removing a file and rescanning drops it.
        fs::remove_file(root.join("b.wav")).unwrap();
        let r3 = rescan_roots(&mut library, &cache);
        assert_eq!(r3.tracks.len(), 1);
        assert_eq!(library.tracks.len(), 1);
    }

    #[test]
    fn sidecar_lyrics_take_priority() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("music");
        write_test_wav(&root.join("song.wav"), 0.25);
        fs::write(root.join("song.lrc"), "[00:00.00]你好\n[00:01.00]世界").unwrap();
        let cache = dir.path().join("cache");
        let report = scan_root(&root, &cache);
        assert_eq!(report.tracks.len(), 1);
        let lyrics = report.tracks[0].lyrics.as_deref().unwrap();
        assert!(lyrics.contains("你好"));
    }

    #[test]
    fn missing_root_reports_error() {
        let dir = tempfile::tempdir().unwrap();
        let report = scan_root(&dir.path().join("nope"), &dir.path().join("cache"));
        assert!(report.tracks.is_empty());
        assert!(!report.errors.is_empty());
    }

    #[test]
    fn single_file_import_dedupes_and_counts_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.wav");
        let b = dir.path().join("nested/b.wav");
        write_test_wav(&a, 0.25);
        write_test_wav(&b, 0.25);
        let txt = dir.path().join("note.txt");
        fs::write(&txt, "not audio").unwrap();
        let missing = dir.path().join("missing.wav");
        let cache = dir.path().join("cache");
        let mut library = LibraryData::default();
        let report = add_files_to_library(
            &mut library,
            &[a.clone(), b.clone(), txt, missing],
            &cache,
        );
        assert_eq!(report.tracks.len(), 2);
        assert_eq!(report.skipped, 2);
        assert!(library.roots.is_empty());
        assert_eq!(library.tracks.len(), 2);
        // Importing the same files again does not duplicate tracks.
        add_files_to_library(&mut library, &[a, b], &cache);
        assert_eq!(library.tracks.len(), 2);
    }

    #[test]
    fn rescan_preserves_single_file_tracks_and_drops_missing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("root");
        let manual_dir = dir.path().join("manual");
        let root_song = root.join("root.wav");
        let manual_song = manual_dir.join("manual.wav");
        write_test_wav(&root_song, 0.25);
        write_test_wav(&manual_song, 0.25);
        let cache = dir.path().join("cache");
        let mut library = LibraryData::default();
        add_root_to_library(&mut library, &root, &cache);
        let manual_report = add_files_to_library(&mut library, &[manual_song.clone()], &cache);
        assert_eq!(manual_report.tracks.len(), 1);
        assert_eq!(library.tracks.len(), 2);

        // Rescan keeps the manual track outside roots.
        let rescan = rescan_roots(&mut library, &cache);
        assert_eq!(rescan.tracks.len(), 2);
        assert!(library.tracks.iter().any(|t| t.title == "manual"));

        // Deleting the manual file drops it on the next rescan.
        fs::remove_file(&manual_song).unwrap();
        let rescan = rescan_roots(&mut library, &cache);
        assert_eq!(rescan.tracks.len(), 1);
        assert_eq!(library.tracks.len(), 1);
        assert_eq!(library.tracks[0].title, "root");

        // Deleting a root file drops it too.
        fs::remove_file(&root_song).unwrap();
        let rescan = rescan_roots(&mut library, &cache);
        assert!(rescan.tracks.is_empty());
        assert!(library.tracks.is_empty());
    }
}
