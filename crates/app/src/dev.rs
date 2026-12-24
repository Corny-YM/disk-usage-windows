//! Lets a script open a given screen to photograph it, and tests use a made-up
//! user. Not in release builds.

use std::path::{Path, PathBuf};

use diskusage_core::history::Since;
use diskusage_core::platform::KnownFolders;
use gpui_kit::{App, Entity, Window};

use crate::app::{DiskUsage, Screen};
use crate::cleaning::Tab;

pub fn screen(view: &Entity<DiskUsage>, window: &mut Window, cx: &mut App) {
    let Ok(name) = std::env::var("DISKUSAGE_DEV_SCREEN") else {
        return;
    };
    view.update(cx, |app, cx| match name.split_once(':') {
        Some(("browse", path)) => {
            app.go(Screen::Browse, window, cx);
            // "AppData/Local#0#2" also selects two rows.
            let mut parts = path.split('#');
            let folder = parts.next().unwrap_or_default();
            app.browse.path = folder.split('/').map(str::to_owned).collect();
            app.browse.selection.rows = parts.filter_map(|r| r.parse().ok()).collect();
        }
        Some(("changes", since)) => {
            app.since = match since {
                "previous" => Since::Previous,
                "day" => Since::Day,
                "month" => Since::Month,
                _ => Since::Week,
            };
            app.go(Screen::Changes, window, cx);
        }
        // Scans first, as nothing can be cleaned otherwise.
        Some(("clean", tab)) => {
            app.go(Screen::Clean, window, cx);
            app.scan_current(window, cx);
            app.clean.tab = match tab {
                "rebuildable" => Tab::Rebuildable,
                "review" => Tab::Review,
                "kept" => Tab::Kept,
                _ => Tab::Safe,
            };
        }
        _ => match name.as_str() {
            "browse" => app.go(Screen::Browse, window, cx),
            "clean" => app.go(Screen::Clean, window, cx),
            "schedule" => app.open_schedule(window, cx),
            "add" => app.open_picker(window, cx),
            "scan" => app.scan_current(window, cx),
            _ => {}
        },
    });
}

/// The folders of a made-up user whose profile is `DISKUSAGE_DEV_PROFILE`.
pub fn folders() -> Option<KnownFolders> {
    let profile = std::env::var_os("DISKUSAGE_DEV_PROFILE")?;
    Some(folders_of(&PathBuf::from(profile)))
}

pub fn folders_of(profile: &Path) -> KnownFolders {
    let top = profile.parent().unwrap_or(profile);
    let below = |names: &[&str]| names.iter().map(|name| profile.join(name)).collect();
    KnownFolders {
        local: profile.join(r"AppData\Local"),
        roaming: profile.join(r"AppData\Roaming"),
        downloads: profile.join("Downloads"),
        personal: below(&["Desktop", "Documents", "Pictures"]),
        system: vec![top.join("Windows"), top.join("Program Files")],
        profiles: top.to_path_buf(),
        windows: top.join("Windows"),
        profile: profile.to_path_buf(),
    }
}
