//! Local library scanning, metadata extraction and merging.

use crate::model::{now_ms, track_id_for_path, LibraryData, Track};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, ItemKey};
use std::fs;
use std::path::{Path, PathBuf};

/// Audio extensions that Rodio can decode locally.
pub const PLAIN_AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "ogg", "oga", "m4a", "mp4", "aac", "aiff", "aif", "alac",
];

/// Extensions of encrypted containers that this public build does not support.
/// They are explicitly skipped/rejected and never decrypted by the host.
pub const ENCRYPTED_AUDIO_EXTENSIONS: &[&str] = &[
    "ncm", "qmc0", "qmc3", "qmc6", "qmcflac", "qmcogg", "mflac", "mflac0", "mflac512",
    "mflac256", "mgg", "mgg0", "mgg1", "mggl", "kgm", "kgma", "vpr", "kwm", "mg3d",
];

pub fn is_plain_audio_extension(ext: &str) -> bool {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    PLAIN_AUDIO_EXTENSIONS.contains(&ext.as_str())
}

/// True when the extension is a recognized encrypted container.
pub fn is_encrypted_audio_extension(ext: &str) -> bool {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    if ENCRYPTED_AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        return true;
    }
    // Prefix-matched families (e.g. `.mflac<N>`, `.mgg<N>`, `.qmc*`).
    let prefix = ext.trim_end_matches(|c: char| c.is_ascii_digit());
    ["mflac", "mgg", "qmc"].contains(&prefix)
}

/// Only plain, directly playable audio files are supported.
pub fn is_supported_extension(ext: &str) -> bool {
    is_plain_audio_extension(ext)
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

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        ('\u{3400}'..='\u{4DBF}').contains(&c) || ('\u{4E00}'..='\u{9FFF}').contains(&c)
    })
}

/// GBK/GB2312 Chinese text uses two bytes that are both >= 0x80 for the common
/// CJK range. Requiring that keeps short Latin-1 words with accents (e.g.
/// "Ångström") from being reinterpreted as GBK pairs.
fn is_wide_gbk(bytes: &[u8]) -> bool {
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        if byte < 0x80 {
            i += 1;
            continue;
        }
        let Some(&next) = bytes.get(i + 1) else {
            return false;
        };
        if byte < 0x81 || next < 0x80 {
            return false;
        }
        i += 2;
    }
    true
}

/// Repair tag text that lofty decoded as ISO-8859-1 while the original frame
/// bytes were actually UTF-8 or GBK. Some ID3v2.3 writers (notably Windows
/// media tools) set the ISO-8859-1 encoding byte for Chinese text, which lofty
/// faithfully decodes as mojibake such as "³å¿ªÒ»ÇÐ".
fn repair_tag_text(text: &str) -> String {
    if !text.chars().any(|c| ('\u{80}'..='\u{FF}').contains(&c)) {
        return text.to_owned();
    }
    let mut bytes = Vec::with_capacity(text.len());
    for c in text.chars() {
        let code = c as u32;
        if code > 0xFF {
            return text.to_owned();
        }
        bytes.push(code as u8);
    }
    if bytes.iter().filter(|b| **b >= 0x80).count() < 2 {
        return text.to_owned();
    }
    if let Ok(decoded) = std::str::from_utf8(&bytes) {
        if contains_cjk(decoded) {
            return decoded.to_owned();
        }
    }
    if is_wide_gbk(&bytes) {
        if let Some(decoded) =
            encoding_rs::GBK.decode_without_bom_handling_and_without_replacement(&bytes)
        {
            if contains_cjk(&decoded) {
                return decoded.into_owned();
            }
        }
    }
    text.to_owned()
}

/// Build a [`Track`] from local file metadata, falling back to the file name
/// when tags are missing.
fn build_track(source_path: &Path, fallback_ext: &str, covers_dir: &Path) -> Track {
    let id = track_id_for_path(source_path);
    let tagged = lofty::read_from_path(source_path).ok();

    let mut title: Option<String> = None;
    let mut artist = String::new();
    let mut album = String::new();
    let mut duration_ms = 0u64;
    let format = fallback_ext.to_ascii_lowercase();
    let mut cover_path: Option<PathBuf> = None;
    let mut inline_lyrics: Option<String> = None;

    if let Some(tagged) = &tagged {
        duration_ms = tagged.properties().duration().as_millis() as u64;
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title() {
                let t = repair_tag_text(&t);
                let t = t.trim().to_string();
                if !t.is_empty() {
                    title = Some(t);
                }
            }
            if let Some(a) = tag.artist() {
                artist = repair_tag_text(&a).trim().to_string();
            }
            if let Some(a) = tag.album() {
                album = repair_tag_text(&a).trim().to_string();
            }
            if let Some(text) = tag
                .get_string(ItemKey::Lyrics)
                .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
            {
                let text = repair_tag_text(text);
                if !text.trim().is_empty() {
                    inline_lyrics = Some(text);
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
        cover_path,
        lyrics,
        added_at_ms: now_ms(),
    }
}

/// Recursively scan a single root folder. Hidden directories (leading `.`) are skipped.
pub fn scan_root(root: &Path, cache_dir: &Path) -> ScanReport {
    let covers_dir = cache_dir.join("covers");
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
            if is_encrypted_audio_extension(&ext) {
                // Encrypted containers are not supported by the public build.
                report.skipped += 1;
                report.errors.push(format!(
                    "不支持的加密音频格式（已跳过）：{}",
                    path.display()
                ));
            } else if is_plain_audio_extension(&ext) {
                let canonical = fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                let track = build_track(&canonical, &ext, &covers_dir);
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

/// Scan a single local plain audio file into a [`Track`].
pub fn scan_file(path: &Path, cache_dir: &Path) -> Result<Track, String> {
    let covers_dir = cache_dir.join("covers");
    let _ = fs::create_dir_all(&covers_dir);
    if !path.is_file() {
        return Err(format!("文件不存在：{}", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if is_encrypted_audio_extension(&ext) {
        Err(format!("不支持加密音频格式：{}", path.display()))
    } else if is_plain_audio_extension(&ext) {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        Ok(build_track(&canonical, &ext, &covers_dir))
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
    fn scan_file_and_rescan_extract_embedded_mp3_and_flac_covers() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("music");
        fs::create_dir_all(&root).unwrap();
        let cache = dir.path().join("cache");
        let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tuneunseal-player/tests/fixtures/audio");
        let cover_bytes = crate::cover::TEST_PNG_1X1.to_vec();
        for name in ["music.mp3", "music.flac"] {
            let path = root.join(name);
            fs::copy(fixture_dir.join(name), &path).unwrap();
            // Test fixtures are prepared directly with lofty (the public build
            // has no cover-embedding feature).
            let mut tagged = lofty::read_from_path(&path).unwrap();
            let tag_type = tagged.primary_tag_type();
            if tagged.primary_tag_mut().is_none() {
                tagged.insert_tag({
                    let mut tag = lofty::tag::Tag::new(tag_type);
                    tag.set_title("cover-test".into());
                    tag
                });
            }
            let picture = lofty::picture::Picture::unchecked(cover_bytes.clone())
                .pic_type(lofty::picture::PictureType::CoverFront)
                .mime_type(lofty::picture::MimeType::Png)
                .build();
            tagged.primary_tag_mut().unwrap().push_picture(picture);
            tagged
                .save_to_path(
                    &path,
                    lofty::config::WriteOptions::default(),
                )
                .unwrap();
        }

        let mut library = LibraryData::default();
        let initial = add_root_to_library(&mut library, &root, &cache);
        assert_eq!(initial.tracks.len(), 2);

        // Rescan rebuilds tracks from files and extracts the embedded covers.
        let rescan = rescan_roots(&mut library, &cache);
        assert_eq!(rescan.tracks.len(), 2);
        for track in &library.tracks {
            let cover_path = track
                .cover_path
                .as_ref()
                .unwrap_or_else(|| panic!("missing cover for {}", track.path.display()));
            assert_eq!(
                fs::read(cover_path).unwrap(),
                crate::cover::TEST_PNG_1X1,
                "{}",
                track.path.display()
            );
        }

        // Direct single-file scan returns the same extracted cover bytes.
        for name in ["music.mp3", "music.flac"] {
            let path = root.join(name);
            let track = scan_file(&path, &cache).unwrap();
            let cover_path = track
                .cover_path
                .as_ref()
                .unwrap_or_else(|| panic!("{name}: missing cover"));
            assert_eq!(fs::read(cover_path).unwrap(), crate::cover::TEST_PNG_1X1);
        }
    }

    #[test]
    fn encrypted_extensions_are_skipped_and_rejected_without_disk_writes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("music");
        fs::create_dir_all(&root).unwrap();
        let encrypted = root.join("sample.ncm");
        fs::write(&encrypted, b"not supported").unwrap();
        let cache = dir.path().join("cache");
        let report = scan_root(&root, &cache);
        assert!(report.tracks.is_empty());
        assert!(report.skipped >= 1);
        assert!(report.errors.iter().any(|e| e.contains("sample.ncm")));
        assert!(scan_file(&encrypted, &cache).is_err());
        assert!(!cache.join("decrypted").exists());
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

    fn latin1_text(bytes: &[u8]) -> String {
        bytes.iter().map(|b| char::from(*b)).collect()
    }

    #[test]
    fn repair_tag_text_decodes_mislabeled_gbk_and_utf8() {
        let gbk_title = [0xb3, 0xe5, 0xbf, 0xaa, 0xd2, 0xbb, 0xc7, 0xd0];
        assert_eq!(repair_tag_text(&latin1_text(&gbk_title)), "冲开一切");
        let gbk_album = [0xc3, 0xd8, 0xc3, 0xdc, 0xbe, 0xaf, 0xb2, 0xec];
        assert_eq!(repair_tag_text(&latin1_text(&gbk_album)), "秘密警察");
        let mixed = [b'B', b'e', b'y', b'o', b'n', b'd', b' ', 0xb3, 0xe5, 0xbf, 0xaa];
        assert_eq!(repair_tag_text(&latin1_text(&mixed)), "Beyond 冲开");

        let utf8 = latin1_text("冲开一切".as_bytes());
        assert_eq!(repair_tag_text(&utf8), "冲开一切");

        for unchanged in ["Beyond", "café", "Über", "Ångström", "冲开一切", "秘密警察"] {
            assert_eq!(repair_tag_text(unchanged), unchanged);
        }
    }

    fn id3v23_tag(frames: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        for (id, payload) in frames {
            body.extend_from_slice(*id);
            body.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            body.extend_from_slice(&[0, 0]);
            body.extend_from_slice(payload);
        }
        let size = body.len();
        let mut tag = Vec::with_capacity(10 + body.len());
        tag.extend_from_slice(b"ID3");
        tag.extend_from_slice(&[3, 0, 0]);
        tag.extend_from_slice(&[
            ((size >> 21) & 0x7F) as u8,
            ((size >> 14) & 0x7F) as u8,
            ((size >> 7) & 0x7F) as u8,
            (size & 0x7F) as u8,
        ]);
        tag.extend_from_slice(&body);
        tag
    }

    #[test]
    fn scans_mp3_with_gbk_tags_mislabeled_as_iso_8859_1() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("music");
        fs::create_dir_all(&root).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tuneunseal-player/tests/fixtures/audio/music.mp3");
        let original = fs::read(fixture).unwrap();
        assert!(original.starts_with(b"ID3"));
        let tag_size = ((original[6] as usize & 0x7F) << 21)
            | ((original[7] as usize & 0x7F) << 14)
            | ((original[8] as usize & 0x7F) << 7)
            | (original[9] as usize & 0x7F);
        let audio = &original[10 + tag_size..];

        let title = [0u8, 0xb3, 0xe5, 0xbf, 0xaa, 0xd2, 0xbb, 0xc7, 0xd0];
        let album = [0u8, 0xc3, 0xd8, 0xc3, 0xdc, 0xbe, 0xaf, 0xb2, 0xec];
        let artist = b"\x00Beyond";
        let frames: &[(&[u8; 4], &[u8])] =
            &[(b"TIT2", &title), (b"TALB", &album), (b"TPE1", artist)];
        let mut bytes = id3v23_tag(frames);
        bytes.extend_from_slice(audio);
        fs::write(root.join("01_冲开一切.mp3"), bytes).unwrap();

        let report = scan_root(&root, &dir.path().join("cache"));
        assert_eq!(report.tracks.len(), 1, "errors: {:?}", report.errors);
        let track = &report.tracks[0];
        assert_eq!(track.title, "冲开一切");
        assert_eq!(track.artist, "Beyond");
        assert_eq!(track.album, "秘密警察");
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
