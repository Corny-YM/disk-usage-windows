//! `settings.json`: the places to scan and the schedule.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const FILE: &str = "settings.json";
const BAD_FILE: &str = "settings.bad.json";
const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// Canonical paths, as [`crate::scan::Scan::root`] spells them.
    pub places: Vec<String>,
    pub schedule: Schedule,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<WindowPlace>,
    /// Written by a newer version of the app; kept so that saving loses nothing.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Schedule {
    pub enabled: bool,
    /// Hours of the day, 0 to 23, ascending.
    pub hours: Vec<u8>,
    pub places: Vec<String>,
    pub skip_on_battery: bool,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            places: Vec::new(),
            schedule: Schedule::default(),
            window: None,
            unknown: Map::new(),
        }
    }
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            enabled: false,
            hours: Vec::new(),
            places: Vec::new(),
            skip_on_battery: true,
            unknown: Map::new(),
        }
    }
}

/// Where the window was when it closed, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    /// The file was unreadable and now lies next to it as `settings.bad.json`.
    pub was_damaged: bool,
}

/// A missing file means defaults. An error means the file may be fine but
/// cannot be read now, so nothing should be written over it.
pub fn load(data_dir: &Path) -> Result<Loaded> {
    let path = data_dir.join(FILE);
    let text = match fs::read(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(Loaded {
                settings: Settings::default(),
                was_damaged: false,
            });
        }
        Err(e) => return Err(e).context("Không đọc được cài đặt"),
    };
    match serde_json::from_slice::<Settings>(&text) {
        Ok(mut settings) => {
            settings.schedule.tidy();
            Ok(Loaded {
                settings,
                was_damaged: false,
            })
        }
        Err(_) => {
            fs::rename(&path, data_dir.join(BAD_FILE))
                .context("Không giữ lại được file cài đặt hỏng")?;
            Ok(Loaded {
                settings: Settings::default(),
                was_damaged: true,
            })
        }
    }
}

/// Written beside the old file and swapped in, so a power cut leaves one of the
/// two whole.
pub fn save(data_dir: &Path, settings: &Settings) -> Result<()> {
    fs::create_dir_all(data_dir).context("Không tạo được thư mục dữ liệu")?;
    let mut settings = settings.clone();
    settings.version = settings.version.max(VERSION);
    settings.schedule.tidy();
    let temporary = data_dir.join(format!("{FILE}.{}.tmp", std::process::id()));
    let write = || -> io::Result<()> {
        let mut file = fs::File::create(&temporary)?;
        file.write_all(&serde_json::to_vec_pretty(&settings)?)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, data_dir.join(FILE))
    };
    write().context("Không lưu được cài đặt")
}

impl Schedule {
    /// Switched on, with everything a scan needs.
    pub fn is_on(&self) -> bool {
        self.enabled && !self.hours.is_empty() && !self.places.is_empty()
    }

    fn tidy(&mut self) {
        self.hours.retain(|&h| h < 24);
        self.hours.sort_unstable();
        self.hours.dedup();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Settings {
        Settings {
            places: vec![r"C:\Users\Ánh & Bình".into(), r"D:\".into()],
            schedule: Schedule {
                enabled: true,
                hours: vec![9, 21],
                places: vec![r"D:\".into()],
                ..Schedule::default()
            },
            ..Settings::default()
        }
    }

    #[test]
    fn missing_file_means_defaults() {
        let tmp = tempfile::tempdir().unwrap();
        let loaded = load(&tmp.path().join("not yet")).unwrap();
        assert_eq!(loaded.settings, Settings::default());
        assert!(!loaded.was_damaged);
    }

    #[test]
    fn saves_and_loads() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("new");
        save(&dir, &Settings::default()).unwrap();
        save(&dir, &sample()).unwrap();
        assert_eq!(load(&dir).unwrap().settings, sample());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }

    #[test]
    fn hours_are_tidied() {
        let tmp = tempfile::tempdir().unwrap();
        let mut settings = sample();
        settings.schedule.hours = vec![21, 9, 99, 9];
        save(tmp.path(), &settings).unwrap();
        assert_eq!(load(tmp.path()).unwrap().settings, sample());
    }

    #[test]
    fn a_damaged_file_is_set_aside() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join(FILE), "{\"version\": 1, \"pla").unwrap();
        let loaded = load(tmp.path()).unwrap();
        assert!(loaded.was_damaged);
        assert_eq!(loaded.settings, Settings::default());
        assert!(tmp.path().join(BAD_FILE).exists());
        assert!(!load(tmp.path()).unwrap().was_damaged);
    }

    #[test]
    fn a_newer_version_keeps_what_we_do_not_know() {
        let tmp = tempfile::tempdir().unwrap();
        let text = r#"{"version": 7, "places": ["D:\\"], "theme": "blue",
            "schedule": {"enabled": true, "hours": [3], "weekdays": [1, 2]}}"#;
        fs::write(tmp.path().join(FILE), text).unwrap();
        let settings = load(tmp.path()).unwrap().settings;
        assert_eq!(settings.places, [r"D:\"]);
        save(tmp.path(), &settings).unwrap();
        let saved: Value =
            serde_json::from_slice(&fs::read(tmp.path().join(FILE)).unwrap()).unwrap();
        assert_eq!(saved["version"], 7);
        assert_eq!(saved["theme"], "blue");
        assert_eq!(saved["schedule"]["weekdays"][1], 2);
    }
}
