//! What changed between two scans of the same place.

use std::collections::{HashMap, HashSet};

use chrono::{Datelike, Local, TimeZone};

use crate::store::{ALWAYS_DEPTH, Dirs, Snapshot, parent};

/// Changes below this are noise.
pub const MIN_CHANGE: u64 = 10 * 1024 * 1024;
/// Shown per direction.
const MAX_SHOWN: usize = 5;
/// Above this many scans the chart keeps one per day.
const MAX_POINTS: usize = 60;

const DAY: i64 = 24 * 60 * 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    Previous,
    Day,
    Week,
    Month,
}

impl Since {
    pub const ALL: [Self; 4] = [Self::Previous, Self::Day, Self::Week, Self::Month];

    fn seconds(self) -> Option<i64> {
        match self {
            Self::Previous => None,
            Self::Day => Some(DAY),
            Self::Week => Some(7 * DAY),
            Self::Month => Some(30 * DAY),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Baseline<'a> {
    pub snapshot: &'a Snapshot,
    /// False when no scan is old enough and this is merely the oldest one.
    pub reaches_back: bool,
}

/// The scan to compare the newest one with. `snapshots` are of one place,
/// newest first. `None` when there is nothing to compare yet.
pub fn baseline(snapshots: &[Snapshot], since: Since) -> Option<Baseline<'_>> {
    let (latest, older) = snapshots.split_first()?;
    let Some(seconds) = since.seconds() else {
        return older.first().map(|snapshot| Baseline {
            snapshot,
            reaches_back: true,
        });
    };
    let target = latest.started_at - seconds;
    match older.iter().find(|s| s.started_at <= target) {
        Some(snapshot) => Some(Baseline {
            snapshot,
            reaches_back: true,
        }),
        None => older.last().map(|snapshot| Baseline {
            snapshot,
            reaches_back: false,
        }),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub delta: i64,
    /// False when one of the two scans did not keep this folder because it was
    /// under [`crate::store::KEEP_BYTES`]. `delta` then counts from zero and
    /// must not be shown as an exact number.
    pub exact: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub total: i64,
    /// Largest change first in both.
    pub grown: Vec<Change>,
    pub shrunk: Vec<Change>,
}

/// The folders behind the difference between two scans. A folder whose children
/// already explain its change is left out.
pub fn compare(old: &Dirs, new: &Dirs) -> Changes {
    let size = |dirs: &Dirs, path: &str| dirs.get(path).map_or(0, |d| d.bytes);
    let delta = |path: &str| {
        let (a, b) = (size(old, path), size(new, path));
        b.wrapping_sub(a) as i64
    };
    let paths: HashSet<&str> = old.keys().chain(new.keys()).map(String::as_str).collect();
    let changed: HashMap<&str, i64> = paths
        .into_iter()
        .map(|path| (path, delta(path)))
        .filter(|(_, delta)| delta.unsigned_abs() >= MIN_CHANGE)
        .collect();

    // Per folder and direction: how much its children account for.
    let mut explained: HashMap<(&str, bool), u64> = HashMap::new();
    for (path, delta) in changed.iter().filter(|(path, _)| !path.is_empty()) {
        *explained.entry((parent(path), *delta > 0)).or_default() += delta.unsigned_abs();
    }
    let (mut grown, mut shrunk) = (Vec::new(), Vec::new());
    for (&path, &delta) in &changed {
        let by_children = explained.get(&(path, delta > 0)).copied().unwrap_or(0);
        if u128::from(by_children) * 100 >= u128::from(delta.unsigned_abs()) * 80 {
            continue;
        }
        let change = Change {
            path: path.to_owned(),
            delta,
            exact: is_exact(path, old) && is_exact(path, new),
        };
        if delta > 0 {
            grown.push(change);
        } else {
            shrunk.push(change);
        }
    }
    for list in [&mut grown, &mut shrunk] {
        list.sort_unstable_by(|a, b| {
            let size = |c: &Change| c.delta.unsigned_abs();
            size(b).cmp(&size(a)).then_with(|| a.path.cmp(&b.path))
        });
        list.truncate(MAX_SHOWN);
    }
    Changes {
        total: delta(""),
        grown,
        shrunk,
    }
}

/// Whether `dirs` knows the size of `path`, zero included. A missing folder is
/// known to be zero if it, or one above it, would always have been kept.
fn is_exact(path: &str, dirs: &Dirs) -> bool {
    if dirs.contains_key(path) {
        return true;
    }
    let top = path
        .match_indices('/')
        .nth(ALWAYS_DEPTH - 1)
        .map_or(path, |(end, _)| &path[..end]);
    !dirs.contains_key(top)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    /// Unix seconds.
    pub at: i64,
    pub bytes: u64,
    pub snapshot_id: i64,
}

/// Points for the chart, oldest first, from the baseline up to the newest scan.
pub fn chart(snapshots: &[Snapshot], from: &Snapshot) -> Vec<Point> {
    chart_by(snapshots, from, local_day)
}

fn chart_by(snapshots: &[Snapshot], from: &Snapshot, day: impl Fn(i64) -> i64) -> Vec<Point> {
    let mut points: Vec<Point> = snapshots
        .iter()
        .filter(|s| s.started_at >= from.started_at)
        .map(|s| Point {
            at: s.started_at,
            bytes: s.total_bytes,
            snapshot_id: s.id,
        })
        .collect();
    if points.len() > MAX_POINTS {
        // Newest first here, so the first of each day is its last scan.
        points.dedup_by_key(|p| day(p.at));
    }
    points.reverse();
    points
}

fn local_day(at: i64) -> i64 {
    Local
        .timestamp_opt(at, 0)
        .earliest()
        .map_or(at / DAY, |t| i64::from(t.num_days_from_ce()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{DirSize, Trigger};

    const MIB: i64 = 1024 * 1024;

    fn at(started_at: i64) -> Snapshot {
        Snapshot {
            id: started_at,
            root: "D:\\".into(),
            started_at,
            finished_at: started_at + 9,
            total_bytes: started_at.unsigned_abs(),
            file_count: 0,
            error_count: 0,
            trigger: Trigger::Manual,
        }
    }

    fn dirs(sizes: &[(&str, i64)]) -> Dirs {
        sizes
            .iter()
            .map(|&(path, mib)| {
                let size = DirSize {
                    bytes: (mib * MIB) as u64,
                    files: 1,
                };
                (path.to_owned(), size)
            })
            .collect()
    }

    fn list(changes: &[Change]) -> Vec<(&str, i64, bool)> {
        changes
            .iter()
            .map(|c| (c.path.as_str(), c.delta / MIB, c.exact))
            .collect()
    }

    #[test]
    fn picks_the_scan_just_before_the_mark() {
        // Newest first: now, 2 hours, 6 days, 7 days, 8 days, 40 days ago.
        let now = 100 * DAY;
        let ages = [0, DAY / 12, 6 * DAY, 7 * DAY, 8 * DAY, 40 * DAY];
        let all = ages.map(|age| at(now - age));
        let pick = |since| {
            let b = baseline(&all, since).unwrap();
            assert!(b.reaches_back);
            now - b.snapshot.started_at
        };
        assert_eq!(pick(Since::Previous), DAY / 12);
        assert_eq!(pick(Since::Day), 6 * DAY);
        assert_eq!(pick(Since::Week), 7 * DAY);
        assert_eq!(pick(Since::Month), 40 * DAY);
    }

    #[test]
    fn falls_back_to_the_oldest_scan() {
        let all = [at(100 * DAY), at(98 * DAY), at(97 * DAY)];
        let b = baseline(&all, Since::Week).unwrap();
        assert_eq!(b.snapshot.started_at, 97 * DAY);
        assert!(!b.reaches_back);
        assert_eq!(baseline(&all[..1], Since::Week), None);
        assert_eq!(baseline(&all[..1], Since::Previous), None);
        assert_eq!(baseline(&[], Since::Day), None);
    }

    #[test]
    fn one_child_explains_everything() {
        let old = dirs(&[("", 9000), ("a", 5000), ("a/b", 4000), ("a/b/target", 1000)]);
        let new = dirs(&[
            ("", 12_000),
            ("a", 8000),
            ("a/b", 7000),
            ("a/b/target", 4000),
        ]);
        let changes = compare(&old, &new);
        assert_eq!(changes.total, 3000 * MIB);
        assert_eq!(list(&changes.grown), [("a/b/target", 3000, true)]);
        assert!(changes.shrunk.is_empty());
    }

    #[test]
    fn many_children_share_the_change() {
        // Each is under 10 MB, so the parent has to speak for them.
        let names: Vec<String> = (0..8).map(|i| format!("a/{i}")).collect();
        let mut old = vec![("", 1000), ("a", 900)];
        let mut new = vec![("", 1064), ("a", 964)];
        for name in &names {
            old.push((name, 100));
            new.push((name, 108));
        }
        let changes = compare(&dirs(&old), &dirs(&new));
        assert_eq!(list(&changes.grown), [("a", 64, true)]);

        // Large enough on their own: the parent is not repeated.
        let old = dirs(&[("", 200), ("a", 200), ("a/x", 100), ("a/y", 100)]);
        let new = dirs(&[("", 300), ("a", 300), ("a/x", 150), ("a/y", 150)]);
        let changes = compare(&old, &new);
        assert_eq!(list(&changes.grown), [("a/x", 50, true), ("a/y", 50, true)]);
    }

    #[test]
    fn a_child_explaining_too_little_keeps_the_parent() {
        let old = dirs(&[("", 1000), ("a", 1000), ("a/x", 100)]);
        let new = dirs(&[("", 1100), ("a", 1100), ("a/x", 170)]);
        let changes = compare(&old, &new);
        assert_eq!(list(&changes.grown), [("a", 100, true), ("a/x", 70, true)]);
    }

    #[test]
    fn folders_that_come_and_go() {
        let old = dirs(&[("", 1000), ("a", 500), ("b", 500), ("b/c", 500)]);
        let new = dirs(&[
            ("", 660),
            ("a", 560),
            ("a/x", 60),
            ("a/x/new", 60),
            ("b", 100),
        ]);
        let changes = compare(&old, &new);
        // `a/x` is always kept, so its absence before means it was not there.
        assert_eq!(list(&changes.grown), [("a/x/new", 60, true)]);
        assert_eq!(list(&changes.shrunk), [("b/c", -500, true)]);

        // Below an old folder, 0 only means "under 50 MB".
        let old = dirs(&[("", 500), ("a", 500), ("a/x", 500)]);
        let new = dirs(&[("", 520), ("a", 520), ("a/x", 520), ("a/x/y", 60)]);
        let changes = compare(&old, &new);
        assert_eq!(list(&changes.grown), [("a/x/y", 60, false)]);
    }

    #[test]
    fn both_directions_are_kept_apart() {
        let old = dirs(&[("", 1000), ("a", 500), ("b", 500)]);
        let new = dirs(&[("", 1100), ("a", 800), ("b", 300)]);
        let changes = compare(&old, &new);
        assert_eq!(list(&changes.grown), [("a", 300, true)]);
        assert_eq!(list(&changes.shrunk), [("b", -200, true)]);
    }

    #[test]
    fn small_changes_are_dropped_and_long_lists_cut() {
        let names: Vec<String> = (0..9).map(|i| format!("d{i}")).collect();
        let mut old = vec![("", 1000), ("tiny", 10)];
        let mut new = vec![("", 1000), ("tiny", 19)];
        for (i, name) in names.iter().enumerate() {
            old.push((name, 100));
            new.push((name, 120 + i as i64));
        }
        let changes = compare(&dirs(&old), &dirs(&new));
        let names: Vec<_> = changes.grown.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(names, ["d8", "d7", "d6", "d5", "d4"]);
    }

    #[test]
    fn the_chart_keeps_the_last_scan_of_each_day_when_crowded() {
        let utc_day = |at: i64| at.div_euclid(DAY);
        let few: Vec<_> = (0..5).rev().map(at).collect();
        assert_eq!(chart_by(&few, &few[3], utc_day).len(), 4);
        // Four scans a day for 20 days.
        let many: Vec<_> = (0..80).rev().map(|i| at(i * DAY / 4)).collect();
        let points = chart_by(&many, many.last().unwrap(), utc_day);
        assert_eq!(points.len(), 20);
        assert_eq!(points[0].at, 3 * DAY / 4);
        assert!(points.windows(2).all(|w| w[0].at < w[1].at));
        assert_eq!(points.last().unwrap().at, many[0].started_at);
    }
}
