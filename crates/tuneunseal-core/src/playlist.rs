//! Pure playlist, favorites, history and library search operations.

use crate::model::{now_ms, Playlist, Track};
use crate::CoreError;

pub const MAX_PLAYLIST_NAME_CHARS: usize = 60;
pub const MAX_HISTORY_ITEMS: usize = 100;

fn next_playlist_id(playlists: &[Playlist]) -> String {
    let max = playlists
        .iter()
        .filter_map(|p| p.id.strip_prefix("pl-"))
        .filter_map(|n| n.parse::<u64>().ok())
        .max()
        .unwrap_or(0);
    format!("pl-{}", max + 1)
}

/// Create a new playlist with a validated name.
pub fn create_playlist(playlists: &mut Vec<Playlist>, name: &str) -> Result<Playlist, CoreError> {
    create_playlist_at(playlists, name, now_ms())
}

pub fn create_playlist_at(
    playlists: &mut Vec<Playlist>,
    name: &str,
    created_at_ms: u64,
) -> Result<Playlist, CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput("歌单名称不能为空".into()));
    }
    if trimmed.chars().count() > MAX_PLAYLIST_NAME_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "歌单名称不能超过 {MAX_PLAYLIST_NAME_CHARS} 个字符"
        )));
    }
    let lower = trimmed.to_lowercase();
    if playlists.iter().any(|p| p.name.trim().to_lowercase() == lower) {
        return Err(CoreError::InvalidInput("已存在同名歌单".into()));
    }
    let playlist = Playlist {
        id: next_playlist_id(playlists),
        name: trimmed.to_string(),
        track_ids: Vec::new(),
        created_at_ms,
    };
    playlists.push(playlist.clone());
    Ok(playlist)
}

/// Delete a playlist by id. Returns true if it was removed.
pub fn delete_playlist(playlists: &mut Vec<Playlist>, id: &str) -> bool {
    let before = playlists.len();
    playlists.retain(|p| p.id != id);
    playlists.len() != before
}

/// Rename a playlist in place using the same validation rules as creation.
pub fn rename_playlist(
    playlists: &mut [Playlist],
    playlist_id: &str,
    new_name: &str,
) -> Result<Playlist, CoreError> {
    if !playlists.iter().any(|p| p.id == playlist_id) {
        return Err(CoreError::NotFound(format!("歌单不存在：{playlist_id}")));
    }
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::InvalidInput("歌单名称不能为空".into()));
    }
    if trimmed.chars().count() > MAX_PLAYLIST_NAME_CHARS {
        return Err(CoreError::InvalidInput(format!(
            "歌单名称不能超过 {MAX_PLAYLIST_NAME_CHARS} 个字符"
        )));
    }
    let lower = trimmed.to_lowercase();
    if playlists
        .iter()
        .any(|p| p.id != playlist_id && p.name.trim().to_lowercase() == lower)
    {
        return Err(CoreError::InvalidInput("已存在同名歌单".into()));
    }
    let playlist = playlists
        .iter_mut()
        .find(|p| p.id == playlist_id)
        .expect("playlist existence checked above");
    playlist.name = trimmed.to_string();
    Ok(playlist.clone())
}

/// Return `base` if unused, otherwise append ` (2)`, ` (3)`... while keeping
/// the result within [`MAX_PLAYLIST_NAME_CHARS`] characters.
pub fn unique_playlist_name(playlists: &[Playlist], base: &str) -> String {
    let base: String = base.trim().chars().take(MAX_PLAYLIST_NAME_CHARS).collect();
    let base = if base.is_empty() {
        "导入的歌单".to_string()
    } else {
        base
    };
    let taken = |name: &str| {
        let lower = name.to_lowercase();
        playlists
            .iter()
            .any(|p| p.name.trim().to_lowercase() == lower)
    };
    if !taken(&base) {
        return base;
    }
    let mut serial = 2u32;
    loop {
        let suffix = format!(" ({serial})");
        let keep = MAX_PLAYLIST_NAME_CHARS.saturating_sub(suffix.chars().count());
        let stem: String = base.chars().take(keep).collect();
        let candidate = format!("{stem}{suffix}");
        if !taken(&candidate) {
            return candidate;
        }
        serial += 1;
    }
}

/// Add a track to a playlist. Returns Ok(false) if it was already present.
pub fn add_track_to_playlist(
    playlists: &mut [Playlist],
    playlist_id: &str,
    track_id: &str,
) -> Result<bool, CoreError> {
    let playlist = playlists
        .iter_mut()
        .find(|p| p.id == playlist_id)
        .ok_or_else(|| CoreError::NotFound(format!("歌单不存在：{playlist_id}")))?;
    if playlist.track_ids.iter().any(|id| id == track_id) {
        return Ok(false);
    }
    playlist.track_ids.push(track_id.to_string());
    Ok(true)
}

/// Remove a track from a playlist. Returns Ok(false) if it was not present.
pub fn remove_track_from_playlist(
    playlists: &mut [Playlist],
    playlist_id: &str,
    track_id: &str,
) -> Result<bool, CoreError> {
    let playlist = playlists
        .iter_mut()
        .find(|p| p.id == playlist_id)
        .ok_or_else(|| CoreError::NotFound(format!("歌单不存在：{playlist_id}")))?;
    let before = playlist.track_ids.len();
    playlist.track_ids.retain(|id| id != track_id);
    Ok(playlist.track_ids.len() != before)
}

/// Toggle a track's favorite state; returns the new state (true = favorite).
pub fn toggle_favorite(favorites: &mut Vec<String>, track_id: &str) -> bool {
    if let Some(pos) = favorites.iter().position(|id| id == track_id) {
        favorites.remove(pos);
        false
    } else {
        favorites.push(track_id.to_string());
        true
    }
}

/// Record a play: newest first, deduplicated, capped at 100 entries.
pub fn record_history(history: &mut Vec<String>, track_id: &str) {
    history.retain(|id| id != track_id);
    history.insert(0, track_id.to_string());
    history.truncate(MAX_HISTORY_ITEMS);
}

/// Case-insensitive substring search over title, artist and album.
/// An empty or whitespace-only query returns no results.
pub fn search_tracks(tracks: &[Track], query: &str) -> Vec<Track> {
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    tracks
        .iter()
        .filter(|t| {
            t.title.to_lowercase().contains(&needle)
                || t.artist.to_lowercase().contains(&needle)
                || t.album.to_lowercase().contains(&needle)
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn track(id: &str, title: &str, artist: &str, album: &str) -> Track {
        Track {
            id: id.into(),
            path: PathBuf::from(format!("C:/music/{id}.mp3")),
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            duration_ms: 1000,
            format: "mp3".into(),
            encrypted: false,
            cover_path: None,
            lyrics: None,
            added_at_ms: 0,
        }
    }

    #[test]
    fn playlist_lifecycle_and_validation() {
        let mut playlists = Vec::new();
        let p = create_playlist_at(&mut playlists, "  我的最爱  ", 1).unwrap();
        assert_eq!(p.name, "我的最爱");
        assert_eq!(p.id, "pl-1");
        assert!(create_playlist_at(&mut playlists, "   ", 2).is_err());
        assert!(create_playlist_at(&mut playlists, "我的最爱", 2).is_err());
        assert!(create_playlist_at(&mut playlists, &"a".repeat(61), 2).is_err());
        let p2 = create_playlist_at(&mut playlists, "Road Trip", 3).unwrap();
        assert_eq!(p2.id, "pl-2");

        assert!(add_track_to_playlist(&mut playlists, &p.id, "t1").unwrap());
        assert!(!add_track_to_playlist(&mut playlists, &p.id, "t1").unwrap());
        assert!(add_track_to_playlist(&mut playlists, &p.id, "t2").unwrap());
        assert_eq!(playlists[0].track_ids, vec!["t1", "t2"]);
        assert!(remove_track_from_playlist(&mut playlists, &p.id, "t1").unwrap());
        assert!(!remove_track_from_playlist(&mut playlists, &p.id, "t1").unwrap());
        assert_eq!(playlists[0].track_ids, vec!["t2"]);
        assert!(add_track_to_playlist(&mut playlists, "pl-999", "t1").is_err());
        assert!(delete_playlist(&mut playlists, &p.id));
        assert!(!delete_playlist(&mut playlists, &p.id));
        assert_eq!(playlists.len(), 1);
    }

    #[test]
    fn favorites_toggle() {
        let mut favorites = Vec::new();
        assert!(toggle_favorite(&mut favorites, "a"));
        assert_eq!(favorites, vec!["a"]);
        assert!(!toggle_favorite(&mut favorites, "a"));
        assert!(favorites.is_empty());
    }

    #[test]
    fn history_dedupe_order_and_cap() {
        let mut history = Vec::new();
        for i in 0..150 {
            record_history(&mut history, &format!("t{i}"));
        }
        assert_eq!(history.len(), 100);
        assert_eq!(history[0], "t149");
        record_history(&mut history, "t100");
        assert_eq!(history.len(), 100);
        assert_eq!(history[0], "t100");
        assert_eq!(history.iter().filter(|id| *id == "t100").count(), 1);
    }

    #[test]
    fn search_is_case_insensitive_and_takes_all_fields() {
        let tracks = vec![
            track("1", "Hello World", "Adele", "25"),
            track("2", "夜曲", "周杰伦", "十一月的萧邦"),
            track("3", "Moonlight", "Artist", "GREATEST"),
            track("4", "Good Night", "Singer", "Album"),
        ];
        assert_eq!(search_tracks(&tracks, "hello").len(), 1);
        assert_eq!(search_tracks(&tracks, "周杰伦").len(), 1);
        assert_eq!(search_tracks(&tracks, "greatest").len(), 1);
        assert_eq!(search_tracks(&tracks, "night").len(), 1);
        assert_eq!(search_tracks(&tracks, "Moon").len(), 1);
        assert!(search_tracks(&tracks, "  ").is_empty());
    }

    #[test]
    fn rename_validates_and_preserves_order_and_tracks() {
        let mut playlists = Vec::new();
        let a = create_playlist_at(&mut playlists, "歌单一", 1).unwrap();
        let _b = create_playlist_at(&mut playlists, "歌单二", 2).unwrap();
        add_track_to_playlist(&mut playlists, &a.id, "t1").unwrap();
        assert!(rename_playlist(&mut playlists, &a.id, "   ").is_err());
        assert!(rename_playlist(&mut playlists, &a.id, &"a".repeat(61)).is_err());
        assert!(rename_playlist(&mut playlists, &a.id, "歌单二").is_err());
        assert!(rename_playlist(&mut playlists, "pl-99", "新名字").is_err());
        let renamed = rename_playlist(&mut playlists, &a.id, "  新歌单  ").unwrap();
        assert_eq!(renamed.name, "新歌单");
        assert_eq!(renamed.id, a.id);
        assert_eq!(renamed.created_at_ms, 1);
        assert_eq!(playlists[0].track_ids, vec!["t1"]);
        assert_eq!(playlists[1].name, "歌单二");
    }

    #[test]
    fn unique_playlist_name_appends_serial_and_caps_length() {
        let mut playlists = Vec::new();
        create_playlist_at(&mut playlists, "导入的歌单", 1).unwrap();
        create_playlist_at(&mut playlists, "导入的歌单 (2)", 2).unwrap();
        assert_eq!(unique_playlist_name(&playlists, "导入的歌单"), "导入的歌单 (3)");
        let long = "长".repeat(60);
        create_playlist_at(&mut playlists, &long, 3).unwrap();
        let next = unique_playlist_name(&playlists, &long);
        assert!(next.chars().count() <= MAX_PLAYLIST_NAME_CHARS);
        assert!(next.ends_with(" (2)"));
    }
}
