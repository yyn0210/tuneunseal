//! JSON persistence, app data/cache directories and corrupt-file recovery.

use crate::model::{
    LibraryData, Playlist, Settings, StoredSource, DEFAULT_UPDATE_URL,
};
use crate::CoreError;
use serde::{de::DeserializeOwned, Serialize};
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

    pub fn decrypted_dir(&self) -> PathBuf {
        self.cache_dir.join("decrypted")
    }

    pub fn remote_dir(&self) -> PathBuf {
        self.cache_dir.join("remote")
    }

    pub fn covers_dir(&self) -> PathBuf {
        self.cache_dir.join("covers")
    }

    pub fn updates_dir(&self) -> PathBuf {
        self.cache_dir.join("updates")
    }

    pub fn ensure_dirs(&self) -> Result<(), CoreError> {
        fs::create_dir_all(&self.data_dir)?;
        for dir in [
            self.decrypted_dir(),
            self.remote_dir(),
            self.covers_dir(),
            self.updates_dir(),
        ] {
            fs::create_dir_all(dir)?;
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
        fs::write(&tmp, json.as_bytes())?;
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

    pub fn load_sources(&self) -> Vec<StoredSource> {
        self.read_json("sources.json")
    }

    pub fn save_sources(&self, sources: &[StoredSource]) -> Result<(), CoreError> {
        self.write_json("sources.json", &sources)
    }

    /// Delete decrypted audio, remote audio and update-package caches.
    /// Covers and all user data remain untouched. Returns the number of removed files.
    pub fn clear_cache(&self) -> Result<usize, CoreError> {
        let mut removed = 0usize;
        for dir in [
            self.decrypted_dir(),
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
        assert!(settings.auto_check_updates);
        assert_eq!(settings.update_url, DEFAULT_UPDATE_URL);
        assert!(settings.close_to_tray);

        settings.theme = ThemeMode::Light;
        settings.volume = 0.35;
        settings.play_mode = PlayMode::Shuffle;
        settings.eq_preset = "rock".into();
        settings.eq_gains_db[0] = 4.5;
        settings.loudness_enabled = true;
        settings.auto_check_updates = false;
        settings.update_url = "not a url".into();
        store.save_settings(&settings).unwrap();

        let loaded = store.load_settings();
        assert_eq!(loaded.theme, ThemeMode::Light);
        assert_eq!(loaded.volume, 0.35);
        assert_eq!(loaded.play_mode, PlayMode::Shuffle);
        assert_eq!(loaded.eq_preset, "rock");
        assert_eq!(loaded.eq_gains_db[0], 4.5);
        assert!(loaded.loudness_enabled);
        assert!(!loaded.auto_check_updates);
        // Invalid URL falls back to the built-in default.
        assert_eq!(loaded.update_url, DEFAULT_UPDATE_URL);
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

        let sources = vec![StoredSource {
            origin_url: "https://example.com/source.json".into(),
            manifest: crate::model::SourceManifest {
                schema: crate::model::SOURCE_SCHEMA.into(),
                id: "demo".into(),
                name: "Demo".into(),
                homepage: None,
                headers: Default::default(),
                search: crate::model::SourceSearch { url: "https://example.com/s?q={query}".into(), headers: Default::default() },
                stream: crate::model::SourceStream { url: "https://example.com/a/{id}".into(), headers: Default::default() },
                response: Default::default(),
            },
        }];
        store.save_sources(&sources).unwrap();
        assert_eq!(store.load_sources(), sources);
    }

    #[test]
    fn corrupt_playlists_reset() {
        let (_dir, store) = store();
        fs::write(store.data_dir().join("playlists.json"), "[{\"bad\": ").unwrap();
        assert!(store.load_playlists().is_empty());
        assert!(store.data_dir().join("playlists.json.corrupt").exists());
    }

    #[test]
    fn clear_cache_removes_decrypted_remote_and_updates_only() {
        let (_dir, store) = store();
        fs::create_dir_all(store.decrypted_dir().join("nested")).unwrap();
        fs::write(store.decrypted_dir().join("nested/a.mp3"), b"x").unwrap();
        fs::write(store.remote_dir().join("b.mp3"), b"x").unwrap();
        fs::write(store.updates_dir().join("c.exe"), b"x").unwrap();
        fs::write(store.covers_dir().join("cover.jpg"), b"x").unwrap();
        store.save_favorites(&["a".into()]).unwrap();
        let removed = store.clear_cache().unwrap();
        assert_eq!(removed, 3);
        assert!(!store.decrypted_dir().exists());
        assert!(!store.remote_dir().exists());
        assert!(!store.updates_dir().exists());
        assert!(store.covers_dir().join("cover.jpg").exists());
        assert_eq!(store.load_favorites(), vec!["a".to_string()]);
    }
}
