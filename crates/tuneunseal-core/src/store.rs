//! JSON persistence, app data/cache directories and corrupt-file recovery.

use crate::lyrics::clamp_lyric_offset;
use crate::model::{LibraryData, Playlist, SessionState, Settings, DEFAULT_UPDATE_URL};
use crate::CoreError;
use serde::{de::DeserializeOwned, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Application data/cache directories with injectable roots for tests.
#[derive(Clone, Debug)]
pub struct Store {
    data_dir: PathBuf,
    cache_dir: PathBuf,
}

impl Store {
    pub fn new(data_dir: impl Into<PathBuf>, cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: data_dir.into(),
            cache_dir: cache_dir.into(),
        }
    }

    pub fn app_defaults() -> Result<Self, CoreError> {
        if let Some(dir) = std::env::var_os("TUNEUNSEAL_DATA_DIR") {
            if !dir.is_empty() {
                let data_dir = PathBuf::from(dir);
                let cache_dir = data_dir.join("cache");
                return Ok(Self::new(data_dir, cache_dir));
            }
        }
        let dirs = directories::ProjectDirs::from("com", "TuneUnseal", "TuneUnseal")
            .ok_or_else(|| CoreError::Other("无法确定应用数据目录".into()))?;
        Ok(Self::new(
            dirs.data_local_dir().to_path_buf(),
            dirs.cache_dir().to_path_buf(),
        ))
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn cache_dir(&self) -> &Path {
        &self.cache_dir
    }

    pub fn covers_dir(&self) -> PathBuf {
        self.cache_dir.join("covers")
    }

    /// Active cache directory for host-downloaded online audio, laid out as
    /// `remote/<source_id>/<hash>.<ext>`.
    pub fn remote_dir(&self) -> PathBuf {
        self.cache_dir.join("remote")
    }

    pub fn updates_dir(&self) -> PathBuf {
        self.cache_dir.join("updates")
    }

    /// Legacy directory written by versions before 0.6.0 (`decrypted/`). It is
    /// no longer created or read; [`Store::ensure_dirs`] removes it on startup
    /// and [`Store::clear_cache`] reports/removes it on demand.
    pub fn legacy_decrypted_dir(&self) -> PathBuf {
        self.cache_dir.join("decrypted")
    }

    pub fn ensure_dirs(&self) -> Result<(), CoreError> {
        fs::create_dir_all(&self.data_dir)?;
        for dir in [
            self.remote_dir(),
            self.covers_dir(),
            self.updates_dir(),
        ] {
            fs::create_dir_all(dir)?;
        }
        // Historical cache cleanup: remove decrypted audio left by older
        // versions so no decrypted media lingers on disk. Downloaded online
        // audio under `remote/` is an active cache and is preserved.
        let legacy = self.legacy_decrypted_dir();
        if legacy.exists() {
            match fs::remove_dir_all(&legacy) {
                Ok(()) => {}
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                Err(err) => return Err(err.into()),
            }
        }
        Ok(())
    }

    fn backup_corrupt(&self, path: &Path) {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            return;
        };
        let dir = path.parent().unwrap_or(Path::new("."));
        let mut target = dir.join(format!("{name}.corrupt"));
        let mut serial = 2u32;
        while target.exists() && serial < 10_000 {
            target = dir.join(format!("{name}.corrupt.{serial}"));
            serial += 1;
        }
        let _ = fs::rename(path, target);
    }

    fn read_json<T: DeserializeOwned + Default>(&self, file_name: &str) -> T {
        let path = self.data_dir.join(file_name);
        match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<T>(&text) {
                Ok(value) => value,
                Err(_) => {
                    self.backup_corrupt(&path);
                    T::default()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => T::default(),
            Err(_) => {
                self.backup_corrupt(&path);
                T::default()
            }
        }
    }

    pub fn write_json<T: Serialize>(&self, file_name: &str, value: &T) -> Result<(), CoreError> {
        fs::create_dir_all(&self.data_dir)?;
        let json = serde_json::to_string_pretty(value)?;
        let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = self.data_dir.join(format!(
            ".{file_name}.tmp-{}-{}-{seq}",
            std::process::id(),
            crate::model::now_ms()
        ));
        if let Err(err) = fs::write(&tmp, json.as_bytes()) {
            let _ = fs::remove_file(&tmp);
            return Err(err.into());
        }
        let target = self.data_dir.join(file_name);
        if let Err(err) = fs::rename(&tmp, &target) {
            let _ = fs::remove_file(&tmp);
            return Err(err.into());
        }
        Ok(())
    }

    pub fn load_settings(&self) -> Settings {
        let mut settings: Settings = self.read_json("settings.json");
        settings.sanitize();
        settings
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<(), CoreError> {
        let mut settings = settings.clone();
        settings.sanitize();
        self.write_json("settings.json", &settings)
    }

    pub fn load_library(&self) -> LibraryData {
        self.read_json("library.json")
    }

    pub fn save_library(&self, library: &LibraryData) -> Result<(), CoreError> {
        self.write_json("library.json", library)
    }

    pub fn load_playlists(&self) -> Vec<Playlist> {
        self.read_json("playlists.json")
    }

    pub fn save_playlists(&self, playlists: &[Playlist]) -> Result<(), CoreError> {
        self.write_json("playlists.json", &playlists)
    }

    pub fn load_favorites(&self) -> Vec<String> {
        self.read_json("favorites.json")
    }

    pub fn save_favorites(&self, favorites: &[String]) -> Result<(), CoreError> {
        self.write_json("favorites.json", &favorites)
    }

    pub fn load_history(&self) -> Vec<String> {
        self.read_json("history.json")
    }

    pub fn save_history(&self, history: &[String]) -> Result<(), CoreError> {
        self.write_json("history.json", &history)
    }

    pub fn load_session(&self) -> SessionState {
        let mut session: SessionState = self.read_json("session.json");
        if session
            .current_index
            .is_some_and(|index| index >= session.queue.len())
        {
            session.current_index = None;
            session.position_ms = 0;
        }
        session
    }

    pub fn save_session(&self, session: &SessionState) -> Result<(), CoreError> {
        self.write_json("session.json", session)
    }

    pub fn load_lyric_offsets(&self) -> BTreeMap<String, i64> {
        let path = self.data_dir.join("lyric_offsets.json");
        match fs::read_to_string(&path) {
            Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
                Ok(serde_json::Value::Object(map)) => map
                    .into_iter()
                    .filter_map(|(track_id, value)| {
                        let offset = clamp_lyric_offset(value.as_i64()?);
                        if offset == 0 {
                            None
                        } else {
                            Some((track_id, offset))
                        }
                    })
                    .collect(),
                Ok(_) => {
                    self.backup_corrupt(&path);
                    BTreeMap::new()
                }
                Err(_) => {
                    self.backup_corrupt(&path);
                    BTreeMap::new()
                }
            },
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(_) => {
                self.backup_corrupt(&path);
                BTreeMap::new()
            }
        }
    }

    pub fn save_lyric_offsets(&self, offsets: &BTreeMap<String, i64>) -> Result<(), CoreError> {
        let sanitized: BTreeMap<String, i64> = offsets
            .iter()
            .filter_map(|(track_id, offset)| {
                let offset = clamp_lyric_offset(*offset);
                if offset == 0 {
                    None
                } else {
                    Some((track_id.clone(), offset))
                }
            })
            .collect();
        self.write_json("lyric_offsets.json", &sanitized)
    }

    /// Delete legacy decrypted audio, remote audio caches and update-package
    /// caches. Covers and all user data remain untouched. Returns the number
    /// of removed files.
    pub fn clear_cache(&self) -> Result<usize, CoreError> {
        let mut removed = 0usize;
        for dir in [
            self.legacy_decrypted_dir(),
            self.remote_dir(),
            self.updates_dir(),
        ] {
            if dir.exists() {
                removed += count_files(&dir);
                match fs::remove_dir_all(&dir) {
                    Ok(()) => {}
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => return Err(err.into()),
                }
            }
        }
        Ok(removed)
    }

    /// Delete all local user data and caches managed by the app: settings,
    /// library, playlists, favorites, history, session, lyric offsets, plugins
    /// data and cache (covers, remote audio, update packages). The fallback
    /// download folder `<data_dir>/downloads` is preserved because it holds
    /// user-downloaded audio files. Source audio files on disk are never
    /// touched. Returns the number of removed files. Directories are
    /// recreated so the app keeps running cleanly.
    pub fn clear_all_data(&self) -> Result<usize, CoreError> {
        let mut removed = remove_dir_contents_except(
            &self.data_dir,
            &[crate::download::FALLBACK_DOWNLOAD_DIR_NAME],
        )?;
        if self.cache_dir != self.data_dir {
            removed += remove_dir_contents_except(&self.cache_dir, &[])?;
        }
        fs::create_dir_all(&self.data_dir)?;
        fs::create_dir_all(&self.cache_dir)?;
        Ok(removed)
    }
}

/// Remove every entry in `dir` except direct children whose file name is in
/// `preserve`. Returns the number of removed files.
fn remove_dir_contents_except(dir: &Path, preserve: &[&str]) -> Result<usize, CoreError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(err) => return Err(err.into()),
    };
    let mut removed = 0usize;
    for entry in entries {
        let entry = entry?;
        if preserve
            .iter()
            .any(|name| entry.file_name() == std::ffi::OsStr::new(name))
        {
            continue;
        }
        let path = entry.path();
        match entry.file_type() {
            Ok(file_type) if file_type.is_dir() => {
                removed += count_files(&path);
                match fs::remove_dir_all(&path) {
                    Ok(()) => {}
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => return Err(err.into()),
                }
            }
            Ok(_) => {
                removed += 1;
                match fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
                    Err(err) => return Err(err.into()),
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        }
    }
    Ok(removed)
}

fn count_files(dir: &Path) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut count = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            count += count_files(&path);
        } else {
            count += 1;
        }
    }
    count
}

/// Default update endpoint used when the settings URL is empty.
pub fn default_update_url() -> &'static str {
    DEFAULT_UPDATE_URL
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PlayMode, ThemeMode};

    fn store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("data"), dir.path().join("cache"));
        store.ensure_dirs().unwrap();
        (dir, store)
    }

    #[test]
    fn settings_roundtrip_and_sanitize() {
        let (_dir, store) = store();
        let mut settings = Settings::default();
        assert_eq!(settings.theme, ThemeMode::Dark);
        assert_eq!(settings.play_mode, PlayMode::RepeatAll);
        assert!(settings.eq_enabled);
        assert_eq!(settings.eq_preset, "flat");
        assert_eq!(settings.eq_gains_db, [0.0; 10]);
        assert!(!settings.loudness_enabled);
        // Auto-check defaults to off and no built-in update endpoint is shipped.
        assert!(!settings.auto_check_updates);
        assert_eq!(settings.update_url, DEFAULT_UPDATE_URL);
        assert_eq!(DEFAULT_UPDATE_URL, "");
        assert!(!settings.legal_notice_accepted);
        assert!(settings.close_to_tray);
        assert_eq!(settings.playback_speed, 1.0);

        settings.theme = ThemeMode::Light;
        settings.volume = 0.35;
        settings.play_mode = PlayMode::Shuffle;
        settings.eq_preset = "rock".into();
        settings.eq_gains_db[0] = 4.5;
        settings.loudness_enabled = true;
        settings.auto_check_updates = true;
        settings.update_url = "not a url".into();
        settings.playback_speed = 1.5;
        settings.legal_notice_accepted = true;
        store.save_settings(&settings).unwrap();

        let loaded = store.load_settings();
        assert_eq!(loaded.theme, ThemeMode::Light);
        assert_eq!(loaded.volume, 0.35);
        assert_eq!(loaded.play_mode, PlayMode::Shuffle);
        assert_eq!(loaded.eq_preset, "rock");
        assert_eq!(loaded.eq_gains_db[0], 4.5);
        assert!(loaded.loudness_enabled);
        assert_eq!(loaded.playback_speed, 1.5);
        assert!(loaded.legal_notice_accepted);
        // Invalid URL is cleared (fail closed) and automatic checks are disabled.
        assert_eq!(loaded.update_url, DEFAULT_UPDATE_URL);
        assert!(!loaded.auto_check_updates);

        // Plaintext and the removed legacy host are rejected; explicit HTTPS is kept.
        settings.auto_check_updates = true;
        settings.update_url = "http://updates.example.com/latest.json".into();
        store.save_settings(&settings).unwrap();
        let loaded = store.load_settings();
        assert_eq!(loaded.update_url, "");
        assert!(!loaded.auto_check_updates);
        settings.update_url = "https://updates.tuneunseal.app/latest.json".into();
        store.save_settings(&settings).unwrap();
        let loaded = store.load_settings();
        assert_eq!(loaded.update_url, "");
        assert!(!loaded.auto_check_updates);
        settings.update_url = "https://updates.example.com/latest.json".into();
        store.save_settings(&settings).unwrap();
        let loaded = store.load_settings();
        assert_eq!(loaded.update_url, "https://updates.example.com/latest.json");
        assert!(loaded.auto_check_updates);

        // Invalid speed values fall back to 1.0; legacy settings without the field load 1.0.
        settings.playback_speed = 3.0;
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().playback_speed, 1.0);
        fs::write(
            store.data_dir().join("settings.json"),
            "{\"theme\":\"dark\"}",
        )
        .unwrap();
        assert_eq!(store.load_settings().playback_speed, 1.0);
    }

    #[test]
    fn clear_all_data_removes_app_files_but_not_user_audio() {
        let (dir, store) = store();
        let source_audio = dir.path().join("music").join("track.flac");
        fs::create_dir_all(source_audio.parent().unwrap()).unwrap();
        fs::write(&source_audio, b"audio").unwrap();

        store.save_settings(&Settings::default()).unwrap();
        store.save_playlists(&[]).unwrap();
        fs::create_dir_all(store.data_dir().join("plugins")).unwrap();
        fs::write(store.data_dir().join("plugins").join("p.wasm"), b"wasm").unwrap();
        fs::create_dir_all(store.updates_dir()).unwrap();
        fs::write(store.updates_dir().join("setup.exe"), b"installer").unwrap();
        fs::write(store.covers_dir().join("cover.png"), b"png").unwrap();
        let downloads = store
            .data_dir()
            .join(crate::download::FALLBACK_DOWNLOAD_DIR_NAME);
        fs::create_dir_all(downloads.join("nested")).unwrap();
        let downloaded_song = downloads.join("song.mp3");
        fs::write(&downloaded_song, b"downloaded audio").unwrap();
        fs::write(downloads.join("nested").join("cover.txt"), b"keep").unwrap();
        assert!(store.data_dir().join("settings.json").exists());

        // The fallback download folder is user data and must survive the reset.
        let removed = store.clear_all_data().unwrap();
        assert_eq!(removed, 5, "removed {removed}");
        assert!(store.data_dir().exists());
        assert!(store.cache_dir().exists());
        let remaining: Vec<_> = fs::read_dir(store.data_dir())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(remaining, vec!["downloads".to_string()]);
        assert_eq!(fs::read(&downloaded_song).unwrap(), b"downloaded audio");
        assert_eq!(
            fs::read(downloads.join("nested").join("cover.txt")).unwrap(),
            b"keep"
        );
        assert_eq!(fs::read_dir(store.cache_dir()).unwrap().count(), 0);
        assert_eq!(store.load_settings(), Settings::default());
        // User-owned audio outside the app data/cache directories is untouched.
        assert_eq!(fs::read(&source_audio).unwrap(), b"audio");
    }

    #[test]
    fn clear_all_data_keeps_fallback_downloads_while_removing_siblings() {
        let (dir, store) = store();
        let downloads = store
            .data_dir()
            .join(crate::download::FALLBACK_DOWNLOAD_DIR_NAME);
        fs::create_dir_all(&downloads).unwrap();
        fs::write(downloads.join("track.flac"), b"audio").unwrap();
        fs::write(store.data_dir().join("notes.txt"), b"remove").unwrap();
        // A similarly named sibling is not the fallback download folder.
        fs::create_dir_all(store.data_dir().join("downloads-old")).unwrap();
        fs::write(store.data_dir().join("downloads-old").join("x.bin"), b"x").unwrap();
        store.save_settings(&Settings::default()).unwrap();

        let removed = store.clear_all_data().unwrap();
        assert_eq!(removed, 3, "removed {removed}");
        assert!(downloads.join("track.flac").exists());
        assert!(!store.data_dir().join("downloads-old").exists());
        assert!(!store.data_dir().join("notes.txt").exists());
        assert!(!store.data_dir().join("settings.json").exists());
        assert_eq!(store.load_settings(), Settings::default());
        assert_eq!(store.data_dir().join("downloads"), dir.path().join("data").join("downloads"));
    }

    #[test]
    fn online_settings_persist_selection_limit_and_legacy_defaults() {
        let (_dir, store) = store();
        let available: Vec<String> = ["alpha", "beta", "gamma", "delta", "epsilon"]
            .iter()
            .map(|id| id.to_string())
            .collect();
        let defaults = Settings::default();
        assert!(!defaults.online_sources_set);
        assert!(defaults.online_sources.is_empty());
        assert_eq!(defaults.online_limit, crate::online::ONLINE_LIMIT_DEFAULT);
        assert_eq!(defaults.online_selected_sources_for(&available), available);

        // Legacy settings.json without the new fields loads defaults.
        fs::write(
            store.data_dir().join("settings.json"),
            "{\"theme\":\"dark\",\"volume\":0.5}",
        )
        .unwrap();
        let legacy = store.load_settings();
        assert_eq!(legacy.volume, 0.5);
        assert!(!legacy.online_sources_set);
        assert_eq!(legacy.online_limit, 20);
        assert_eq!(legacy.online_selected_sources_for(&available).len(), 5);

        // Selecting a subset marks it as explicitly set; normalization trims,
        // drops empties and deduplicates while keeping unknown IDs stored.
        let mut settings = Settings::default();
        settings.set_online_selected_sources(&[
            " delta ".into(),
            "alpha".into(),
            "".into(),
            "unknown".into(),
            "alpha".into(),
        ]);
        assert!(settings.online_sources_set);
        assert_eq!(
            settings.online_sources,
            vec!["delta".to_string(), "alpha".to_string(), "unknown".to_string()]
        );
        // Effective selection filters to available plugins in available order.
        assert_eq!(
            settings.online_selected_sources_for(&available),
            vec!["alpha".to_string(), "delta".to_string()]
        );
        settings.set_online_limit(33);
        store.save_settings(&settings).unwrap();
        let loaded = store.load_settings();
        assert!(loaded.online_sources_set);
        assert_eq!(
            loaded.online_selected_sources_for(&available),
            vec!["alpha".to_string(), "delta".to_string()]
        );
        assert_eq!(loaded.online_sources, settings.online_sources);
        assert_eq!(loaded.online_limit, 33);

        // Toggling everything off must persist as an explicit empty selection.
        settings.toggle_online_source("alpha", false, &available);
        settings.toggle_online_source("delta", false, &available);
        // Unknown IDs never become selectable and unknown toggles are ignored.
        settings.toggle_online_source("unknown", true, &available);
        assert!(settings.online_sources_set);
        assert!(settings.online_selected_sources_for(&available).is_empty());
        store.save_settings(&settings).unwrap();
        let loaded = store.load_settings();
        assert!(loaded.online_sources_set, "all-unchecked must not fall back to defaults");
        assert!(loaded.online_selected_sources_for(&available).is_empty());

        // Re-checking one source after an explicit empty selection works and
        // keeps deterministic available order.
        let mut empty = loaded.clone();
        empty.toggle_online_source("delta", true, &available);
        empty.toggle_online_source("beta", true, &available);
        assert_eq!(
            empty.online_selected_sources_for(&available),
            vec!["beta".to_string(), "delta".to_string()]
        );
        // Unavailable/legacy ID stored explicitly still resolves when matching
        // plugin becomes installed.
        let mut legacy_selected = Settings::default();
        legacy_selected.set_online_selected_sources(&["epsilon".into()]);
        let without_legacy = available[..4].to_vec();
        assert!(legacy_selected
            .online_selected_sources_for(&without_legacy)
            .is_empty());
        assert_eq!(
            legacy_selected.online_selected_sources_for(&["epsilon".to_string()]),
            vec!["epsilon".to_string()]
        );

        // Limit is clamped on save and load.
        settings.set_online_limit(999);
        assert_eq!(settings.online_limit, 50);
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().online_limit, 50);
        settings.set_online_limit(1);
        assert_eq!(settings.online_limit, 5);
        fs::write(
            store.data_dir().join("settings.json"),
            "{\"online_limit\":1,\"online_sources_set\":true,\"online_sources\":[\"gamma\"]}",
        )
        .unwrap();
        let clamped = store.load_settings();
        assert_eq!(clamped.online_limit, 5);
        assert_eq!(
            clamped.online_selected_sources_for(&available),
            vec!["gamma".to_string()]
        );
    }

    #[test]
    fn corrupt_settings_are_backed_up_and_reset() {
        let (_dir, store) = store();
        fs::write(store.data_dir().join("settings.json"), "{ not valid json").unwrap();
        let loaded = store.load_settings();
        assert_eq!(loaded, Settings::default());
        let corrupt = store.data_dir().join("settings.json.corrupt");
        assert!(corrupt.exists(), "corrupt file should be preserved");
        assert!(store.data_dir().join("settings.json").exists() == false);
        // A second corrupt file gets a numbered backup.
        fs::write(store.data_dir().join("settings.json"), "bad again").unwrap();
        let _ = store.load_settings();
        assert!(store.data_dir().join("settings.json.corrupt.2").exists());
    }

    #[test]
    fn library_playlists_sources_roundtrip() {
        let (_dir, store) = store();
        let mut library = LibraryData::default();
        library.roots.push(PathBuf::from("C:/music"));
        store.save_library(&library).unwrap();
        assert_eq!(store.load_library(), library);

        let playlists = vec![Playlist {
            id: "pl-1".into(),
            name: "测试".into(),
            track_ids: vec!["a".into()],
            created_at_ms: 5,
        }];
        store.save_playlists(&playlists).unwrap();
        assert_eq!(store.load_playlists(), playlists);

        store.save_favorites(&["a".into()]).unwrap();
        assert_eq!(store.load_favorites(), vec!["a".to_string()]);
        store.save_history(&["b".into()]).unwrap();
        assert_eq!(store.load_history(), vec!["b".to_string()]);
    }

    #[test]
    fn corrupt_playlists_reset() {
        let (_dir, store) = store();
        fs::write(store.data_dir().join("playlists.json"), "[{\"bad\": ").unwrap();
        assert!(store.load_playlists().is_empty());
        assert!(store.data_dir().join("playlists.json.corrupt").exists());
    }

    #[test]
    fn clear_cache_removes_remote_updates_and_legacy_decrypted_only() {
        let (_dir, store) = store();
        let legacy_decrypted = store.legacy_decrypted_dir();
        let remote = store.remote_dir();
        fs::create_dir_all(legacy_decrypted.join("nested")).unwrap();
        fs::write(legacy_decrypted.join("nested/a.mp3"), b"x").unwrap();
        fs::create_dir_all(&remote).unwrap();
        fs::write(remote.join("b.mp3"), b"x").unwrap();
        fs::write(store.updates_dir().join("c.exe"), b"x").unwrap();
        fs::write(store.covers_dir().join("cover.jpg"), b"x").unwrap();
        store.save_favorites(&["a".into()]).unwrap();
        let removed = store.clear_cache().unwrap();
        assert_eq!(removed, 3);
        assert!(!legacy_decrypted.exists());
        assert!(!remote.exists());
        assert!(!store.updates_dir().exists());
        assert!(store.covers_dir().join("cover.jpg").exists());
        assert_eq!(store.load_favorites(), vec!["a".to_string()]);
    }

    #[test]
    fn ensure_dirs_cleans_legacy_decrypted_and_keeps_remote_cache() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().join("data"), dir.path().join("cache"));
        let legacy_decrypted = store.legacy_decrypted_dir();
        let remote = store.remote_dir();
        fs::create_dir_all(&legacy_decrypted).unwrap();
        fs::write(legacy_decrypted.join("old.mp3"), b"x").unwrap();
        fs::create_dir_all(&remote).unwrap();
        fs::write(remote.join("cached.mp3"), b"x").unwrap();
        store.ensure_dirs().unwrap();
        assert!(!legacy_decrypted.exists());
        assert!(remote.join("cached.mp3").exists());
        assert!(store.covers_dir().exists());
        assert!(store.updates_dir().exists());
    }

    #[test]
    fn session_roundtrip_and_corrupt_recovery() {
        let (_dir, store) = store();
        assert_eq!(store.load_session(), SessionState::default());
        let session = SessionState {
            queue: vec![crate::model::QueueItem {
                id: "t1".into(),
                title: "Track".into(),
                artist: "Artist".into(),
                album: "Album".into(),
                path: PathBuf::from("C:/music/a.mp3"),
                duration_ms: 5_000,
                source_label: None,
            }],
            current_index: Some(0),
            position_ms: 1_200,
        };
        store.save_session(&session).unwrap();
        assert_eq!(store.load_session(), session);

        fs::write(store.data_dir().join("session.json"), "{ broken").unwrap();
        assert_eq!(store.load_session(), SessionState::default());
        assert!(store.data_dir().join("session.json.corrupt").exists());
        // Fallback keeps working after a corrupt backup.
        store.save_session(&session).unwrap();
        assert_eq!(store.load_session(), session);
    }

    #[test]
    fn lyric_offsets_roundtrip_clamp_and_ignore_illegal_entries() {
        let (_dir, store) = store();
        assert!(store.load_lyric_offsets().is_empty());
        let mut offsets = BTreeMap::new();
        offsets.insert("t1".to_string(), 500);
        offsets.insert("t2".to_string(), -32_000);
        offsets.insert("t3".to_string(), 0);
        store.save_lyric_offsets(&offsets).unwrap();
        let raw: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(store.data_dir().join("lyric_offsets.json")).unwrap(),
        )
        .unwrap();
        assert!(raw.get("t3").is_none(), "zero offsets are not saved");
        let loaded = store.load_lyric_offsets();
        assert_eq!(loaded.get("t1"), Some(&500));
        assert_eq!(loaded.get("t2"), Some(&-10_000));

        fs::write(
            store.data_dir().join("lyric_offsets.json"),
            "{\"good\": 1000, \"bad\": \"oops\", \"zero\": 0}",
        )
        .unwrap();
        let loaded = store.load_lyric_offsets();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded.get("good"), Some(&1_000));

        fs::write(store.data_dir().join("lyric_offsets.json"), "[1, 2]").unwrap();
        assert!(store.load_lyric_offsets().is_empty());
        assert!(store.data_dir().join("lyric_offsets.json.corrupt").exists());
    }
}
