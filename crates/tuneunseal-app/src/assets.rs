//! Embedded SVG icon assets for the GPUI application.

use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

pub struct Assets;

const ICONS: &[(&str, &str)] = &[
    ("home", include_str!("../assets/icons/home.svg")),
    ("search", include_str!("../assets/icons/search.svg")),
    ("disc", include_str!("../assets/icons/disc.svg")),
    ("clock", include_str!("../assets/icons/clock.svg")),
    ("heart", include_str!("../assets/icons/heart.svg")),
    ("heart-filled", include_str!("../assets/icons/heart-filled.svg")),
    ("playlist", include_str!("../assets/icons/playlist.svg")),
    ("cloud", include_str!("../assets/icons/cloud.svg")),
    ("settings", include_str!("../assets/icons/settings.svg")),
    ("chevron-left", include_str!("../assets/icons/chevron-left.svg")),
    ("chevron-right", include_str!("../assets/icons/chevron-right.svg")),
    ("chevron-down", include_str!("../assets/icons/chevron-down.svg")),
    ("chevron-up", include_str!("../assets/icons/chevron-up.svg")),
    ("play", include_str!("../assets/icons/play.svg")),
    ("pause", include_str!("../assets/icons/pause.svg")),
    ("prev", include_str!("../assets/icons/prev.svg")),
    ("next", include_str!("../assets/icons/next.svg")),
    ("shuffle", include_str!("../assets/icons/shuffle.svg")),
    ("repeat", include_str!("../assets/icons/repeat.svg")),
    ("repeat-one", include_str!("../assets/icons/repeat-one.svg")),
    ("volume", include_str!("../assets/icons/volume.svg")),
    ("volume-x", include_str!("../assets/icons/volume-x.svg")),
    ("lyrics", include_str!("../assets/icons/lyrics.svg")),
    ("queue", include_str!("../assets/icons/queue.svg")),
    ("spectrum", include_str!("../assets/icons/spectrum.svg")),
    ("sliders", include_str!("../assets/icons/sliders.svg")),
    ("download", include_str!("../assets/icons/download.svg")),
    ("trash", include_str!("../assets/icons/trash.svg")),
    ("close", include_str!("../assets/icons/close.svg")),
    ("check", include_str!("../assets/icons/check.svg")),
    ("sun", include_str!("../assets/icons/sun.svg")),
    ("moon", include_str!("../assets/icons/moon.svg")),
    ("music", include_str!("../assets/icons/music.svg")),
    ("folder", include_str!("../assets/icons/folder.svg")),
    ("refresh", include_str!("../assets/icons/refresh.svg")),
    ("plus", include_str!("../assets/icons/plus.svg")),
    ("shield", include_str!("../assets/icons/shield.svg")),
    ("play-next", include_str!("../assets/icons/play-next.svg")),
    ("edit", include_str!("../assets/icons/edit.svg")),
    ("window-minimize", include_str!("../assets/icons/window-minimize.svg")),
    ("window-maximize", include_str!("../assets/icons/window-maximize.svg")),
    ("window-restore", include_str!("../assets/icons/window-restore.svg")),
    ("mini-player", include_str!("../assets/icons/mini-player.svg")),
    ("online-search", include_str!("../assets/icons/online-search.svg")),
    ("plugin", include_str!("../assets/icons/plugin.svg")),
    ("sidebar", include_str!("../assets/icons/sidebar.svg")),
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let name = path.strip_prefix("icons/").unwrap_or(path);
        let name = name.strip_suffix(".svg").unwrap_or(name);
        Ok(ICONS
            .iter()
            .find(|(id, _)| *id == name)
            .map(|(_, data)| Cow::Borrowed(data.as_bytes())))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        if path == "icons" || path == "icons/" || path.is_empty() {
            Ok(ICONS
                .iter()
                .map(|(id, _)| SharedString::from(format!("{id}.svg")))
                .collect())
        } else {
            Ok(Vec::new())
        }
    }
}
