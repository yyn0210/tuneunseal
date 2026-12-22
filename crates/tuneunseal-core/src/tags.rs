//! Write title/artist/album/lyrics tags back to plain audio files.

use crate::crypto;
use crate::model::now_ms;
use crate::CoreError;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, ItemKey, Tag, TagType};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

/// Editable metadata fields for an audio file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrackTagEdit {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub lyrics: String,
}

fn temp_sibling(path: &Path, suffix: &str) -> PathBuf {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("audio");
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let base = format!(
        ".{stem}.{suffix}-{}-{}-{seq}",
        std::process::id(),
        now_ms()
    );
    match path.extension().and_then(|e| e.to_str()) {
        Some(ext) if !ext.is_empty() => parent.join(format!("{base}.{ext}")),
        _ => parent.join(base),
    }
}

fn apply_to_file(path: &Path, edit: &TrackTagEdit) -> Result<(), String> {
    let mut tagged = lofty::read_from_path(path).map_err(|err| format!("读取音频标签失败：{err}"))?;
    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag_mut().is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let lyrics_key = if tag_type == TagType::Id3v2 {
        ItemKey::UnsyncLyrics
    } else {
        ItemKey::Lyrics
    };
    let tag = tagged
        .primary_tag_mut()
        .ok_or_else(|| "该音频格式不支持写入标签".to_string())?;
    tag.set_title(edit.title.clone());
    if edit.artist.is_empty() {
        tag.remove_artist();
    } else {
        tag.set_artist(edit.artist.clone());
    }
    if edit.album.is_empty() {
        tag.remove_album();
    } else {
        tag.set_album(edit.album.clone());
    }
    tag.remove_key(ItemKey::Lyrics);
    tag.remove_key(ItemKey::UnsyncLyrics);
    if !edit.lyrics.is_empty() {
        tag.insert_text(lyrics_key, edit.lyrics.clone());
    }
    tagged
        .save_to_path(path, WriteOptions::default())
        .map_err(|err| format!("写入音频标签失败：{err}"))?;

    // Re-read the written file to confirm the values survived encoding.
    let check = lofty::read_from_path(path).map_err(|err| format!("校验音频标签失败：{err}"))?;
    let tag = check
        .primary_tag()
        .or_else(|| check.first_tag())
        .ok_or_else(|| "校验音频标签失败：未找到标签".to_string())?;
    if tag.title().as_deref() != Some(edit.title.as_str()) {
        return Err("校验音频标签失败：标题未正确写入".to_string());
    }
    let artist = tag.artist().map(|value| value.to_string()).unwrap_or_default();
    if artist != edit.artist {
        return Err("校验音频标签失败：歌手未正确写入".to_string());
    }
    let album = tag.album().map(|value| value.to_string()).unwrap_or_default();
    if album != edit.album {
        return Err("校验音频标签失败：专辑未正确写入".to_string());
    }
    let lyrics = tag
        .get_string(ItemKey::Lyrics)
        .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
        .map(|value| value.to_string())
        .unwrap_or_default();
    if lyrics != edit.lyrics {
        return Err("校验音频标签失败：歌词未正确写入".to_string());
    }
    Ok(())
}

/// Validate and normalize tag edit fields.
pub fn normalize_tag_edit(edit: &TrackTagEdit) -> Result<TrackTagEdit, CoreError> {
    let title = edit.title.trim().to_string();
    if title.is_empty() {
        return Err(CoreError::InvalidInput("标题不能为空".to_string()));
    }
    Ok(TrackTagEdit {
        title,
        artist: edit.artist.trim().to_string(),
        album: edit.album.trim().to_string(),
        lyrics: edit.lyrics.clone(),
    })
}

/// Validate and write tag edits back to a plain audio file.
///
/// The original file is only replaced after a temporary copy has been written
/// and verified; any failure removes temporary files and leaves the original
/// bytes untouched. Encrypted files are rejected. When a same-name `.lrc`
/// sidecar exists it is updated atomically with the same lyrics text.
pub fn edit_track_tags(path: &Path, edit: &TrackTagEdit) -> Result<TrackTagEdit, CoreError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    if crypto::is_encrypted_extension(&ext) {
        return Err(CoreError::InvalidInput(
            "加密音频不支持编辑标签".to_string(),
        ));
    }
    if !path.is_file() {
        return Err(CoreError::NotFound(format!(
            "音频文件不存在：{}",
            path.display()
        )));
    }
    let normalized = normalize_tag_edit(edit)?;

    // Fail early for formats that cannot be tagged at all.
    let _ = lofty::read_from_path(path)
        .map_err(|err| CoreError::Other(format!("读取音频标签失败：{err}")))?;

    let audio_tmp = temp_sibling(path, "tagtmp");
    if let Err(err) = fs::copy(path, &audio_tmp) {
        let _ = fs::remove_file(&audio_tmp);
        return Err(err.into());
    }
    if let Err(err) = apply_to_file(&audio_tmp, &normalized) {
        let _ = fs::remove_file(&audio_tmp);
        return Err(CoreError::Other(err));
    }

    let lrc_path = path.with_extension("lrc");
    let sidecar_tmp = if lrc_path.is_file() {
        let tmp = temp_sibling(&lrc_path, "lrctmp");
        if let Err(err) = fs::write(&tmp, normalized.lyrics.as_bytes()) {
            let _ = fs::write(&tmp, b"").ok();
            let _ = fs::remove_file(&tmp);
            let _ = fs::remove_file(&audio_tmp);
            return Err(err.into());
        }
        Some(tmp)
    } else {
        None
    };

    let backup = temp_sibling(path, "tagbak");
    if let Err(err) = fs::rename(path, &backup) {
        let _ = fs::remove_file(&audio_tmp);
        if let Some(tmp) = sidecar_tmp.as_ref() {
            let _ = fs::remove_file(tmp);
        }
        return Err(err.into());
    }
    if let Err(err) = fs::rename(&audio_tmp, path) {
        let _ = fs::rename(&backup, path);
        let _ = fs::remove_file(&audio_tmp);
        if let Some(tmp) = sidecar_tmp.as_ref() {
            let _ = fs::remove_file(tmp);
        }
        return Err(err.into());
    }
    if let Some(tmp) = sidecar_tmp.as_ref() {
        if let Err(err) = fs::rename(tmp, &lrc_path) {
            // Restore the original audio file if the sidecar swap failed.
            let _ = fs::remove_file(path);
            let _ = fs::rename(&backup, path);
            let _ = fs::remove_file(tmp);
            return Err(err.into());
        }
    }
    let _ = fs::remove_file(&backup);
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tuneunseal-player/tests/fixtures/audio")
            .join(name)
    }

    fn temp_file(name: &str) -> (PathBuf, PathBuf) {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "tuneunseal-tags-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join(name);
        fs::copy(fixture(name), &target).unwrap();
        (dir, target)
    }

    fn read_fields(path: &Path) -> (String, String, String, String) {
        let tagged = lofty::read_from_path(path).unwrap();
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag()).unwrap();
        (
            tag.title().map(|v| v.to_string()).unwrap_or_default(),
            tag.artist().map(|v| v.to_string()).unwrap_or_default(),
            tag.album().map(|v| v.to_string()).unwrap_or_default(),
            tag.get_string(ItemKey::Lyrics)
                .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))
                .map(|v| v.to_string())
                .unwrap_or_default(),
        )
    }

    #[test]
    fn writes_tags_to_mp3_copy_and_rejects_blank_title() {
        let (dir, path) = temp_file("music.mp3");
        let original = fs::read(&path).unwrap();
        let err = edit_track_tags(
            &path,
            &TrackTagEdit {
                title: "   ".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("标题不能为空"));
        assert_eq!(fs::read(&path).unwrap(), original);

        let saved = edit_track_tags(
            &path,
            &TrackTagEdit {
                title: "  新标题  ".into(),
                artist: "新歌手".into(),
                album: "新专辑".into(),
                lyrics: "[00:01.00]第一句\n[00:02.00]第二句".into(),
            },
        )
        .unwrap();
        assert_eq!(saved.title, "新标题");
        let (title, artist, album, lyrics) = read_fields(&path);
        assert_eq!(title, "新标题");
        assert_eq!(artist, "新歌手");
        assert_eq!(album, "新专辑");
        assert_eq!(lyrics, "[00:01.00]第一句\n[00:02.00]第二句");
        let leftovers: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                name.contains(".tagtmp-") || name.contains(".tagbak-") || name.contains(".lrctmp-")
            })
            .collect();
        assert!(leftovers.is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn syncs_existing_lrc_sidecar_and_clears_it() {
        let (dir, path) = temp_file("music.flac");
        let lrc = path.with_extension("lrc");
        fs::write(&lrc, "[00:01.00]旧歌词").unwrap();
        edit_track_tags(
            &path,
            &TrackTagEdit {
                title: "标题".into(),
                artist: String::new(),
                album: String::new(),
                lyrics: "[00:03.00]新歌词".into(),
            },
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&lrc).unwrap(), "[00:03.00]新歌词");
        let (_, artist, album, _) = read_fields(&path);
        assert!(artist.is_empty());
        assert!(album.is_empty());

        edit_track_tags(
            &path,
            &TrackTagEdit {
                title: "标题".into(),
                artist: String::new(),
                album: String::new(),
                lyrics: String::new(),
            },
        )
        .unwrap();
        assert_eq!(fs::read_to_string(&lrc).unwrap(), "");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_encrypted_missing_and_unsupported_files() {
        let dir = std::env::temp_dir().join(format!(
            "tuneunseal-tags-err-{}-{}",
            std::process::id(),
            crate::model::now_ms()
        ));
        fs::create_dir_all(&dir).unwrap();
        let ncm = dir.join("fake.ncm");
        fs::write(&ncm, b"not real").unwrap();
        let err = edit_track_tags(
            &ncm,
            &TrackTagEdit {
                title: "x".into(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.to_string().contains("加密"));
        assert_eq!(fs::read(&ncm).unwrap(), b"not real");

        let missing = dir.join("none.mp3");
        assert!(edit_track_tags(
            &missing,
            &TrackTagEdit {
                title: "x".into(),
                ..Default::default()
            }
        )
        .is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
