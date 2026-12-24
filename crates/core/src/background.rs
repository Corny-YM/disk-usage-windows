//! The scan that the schedule starts, without any window.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::format;
use crate::job::{self, JobError};
use crate::scan::Progress;
use crate::settings::{self, Schedule};
use crate::store::Trigger;

const LOG: &str = "scan.log";
const OLD_LOG: &str = "scan.old.log";
/// Years of daily lines.
const LOG_LIMIT: u64 = 512 * 1024;

/// Scan every scheduled place, one after another. What happened goes to
/// `scan.log`, as nobody is there to read an error.
pub fn run(data_dir: &Path) {
    let schedule = match settings::load(data_dir) {
        Ok(loaded) => loaded.settings.schedule,
        Err(e) => return log(data_dir, &format!("{e:#}")),
    };
    // The task may outlive the switch, when Windows would not remove it.
    if !schedule.is_on() {
        return log(data_dir, "Lịch đang tắt, không quét");
    }
    scan_places(data_dir, &schedule);
}

fn scan_places(data_dir: &Path, schedule: &Schedule) {
    for root in &schedule.places {
        let path = Path::new(root);
        if fs::metadata(path).is_err() {
            log(data_dir, &format!("{root}: không có mặt, bỏ qua"));
            continue;
        }
        let result = job::run(
            data_dir,
            path,
            Trigger::Schedule,
            false,
            &Progress::default(),
        );
        match result {
            Ok((_, saved)) => {
                let took = (saved.finished_at - saved.started_at).max(0) as u64;
                let line = format!(
                    "{root}: {}, {} tệp, {} thư mục không đọc được, mất {}",
                    format::bytes(saved.total_bytes),
                    format::count(saved.file_count),
                    format::count(saved.error_count),
                    format::duration(took),
                );
                log(data_dir, &line);
            }
            // The other scan does the job.
            Err(JobError::Busy) => {
                return log(data_dir, "Đang có một lần quét khác, không quét thêm");
            }
            Err(e) => log(data_dir, &format!("{root}: {e}")),
        }
    }
}

fn log(data_dir: &Path, line: &str) {
    let path = data_dir.join(LOG);
    if fs::metadata(&path).is_ok_and(|meta| meta.len() > LOG_LIMIT) {
        // Replaces the one before.
        let _ = fs::rename(&path, data_dir.join(OLD_LOG));
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let file = OpenOptions::new().create(true).append(true).open(&path);
    if let Ok(mut file) = file {
        let _ = writeln!(file, "{}  {line}", format::date_time(now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform;
    use crate::settings::Settings;
    use crate::store::Store;

    #[test]
    fn scans_what_is_there_and_writes_it_down() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let place = tmp.path().join("nơi quét");
        fs::create_dir(&place).unwrap();
        fs::write(place.join("a.bin"), vec![1; 100_000]).unwrap();
        let root = platform::plain(&platform::canonical(&place).unwrap());
        let root = root.to_str().unwrap().to_owned();
        let gone = tmp.path().join("gone").to_str().unwrap().to_owned();
        let mut settings = Settings::default();
        settings.schedule.places = vec![gone, root.clone()];
        settings.schedule.hours = vec![9];
        settings::save(&data, &settings).unwrap();
        run(&data);
        assert!(!data.join("history.db").exists());

        settings.schedule.enabled = true;
        settings::save(&data, &settings).unwrap();
        run(&data);
        let saved = Store::open(&data).unwrap().snapshots(&root).unwrap();
        // Unless another test holds the lock of all scans just now.
        let text = fs::read_to_string(data.join(LOG)).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(lines[0].contains("đang tắt") && lines[1].contains("bỏ qua"));
        if lines[2].contains("khác") {
            assert!(saved.is_empty());
        } else {
            assert!(lines[2].contains("1 tệp"), "{text}");
            assert_eq!(saved.len(), 1);
            assert_eq!(saved[0].trigger, Trigger::Schedule);
        }
    }

    #[test]
    fn the_log_does_not_grow_forever() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join(LOG), vec![b'x'; LOG_LIMIT as usize + 1]).unwrap();
        log(tmp.path(), "mới");
        let text = fs::read_to_string(tmp.path().join(LOG)).unwrap();
        assert!(text.ends_with("  mới\n") && text.lines().count() == 1);
        assert!(tmp.path().join(OLD_LOG).exists());
    }
}
