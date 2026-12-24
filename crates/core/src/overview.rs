//! Everything the app shows about one place, read from the history at once.

use anyhow::Result;

use crate::history::{self, Changes, MIN_CHANGE, Point, Since};
use crate::store::{Snapshot, Store, rebuild_tree};
use crate::tree::Node;

pub struct Overview {
    pub latest: Snapshot,
    /// In the order of [`Since::ALL`]. All `None` after a single scan.
    pub comparisons: [Option<Comparison>; 4],
    /// The kept folders of the latest scan.
    pub tree: Node,
}

#[derive(Clone, Debug)]
pub struct Comparison {
    pub baseline: Snapshot,
    /// See [`history::Baseline::reaches_back`].
    pub reaches_back: bool,
    pub changes: Changes,
    pub points: Vec<Point>,
    pub peak: Option<Peak>,
}

/// The steepest rise in the chart and the folder behind most of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peak {
    /// Index into [`Comparison::points`], where the rise ends.
    pub point: usize,
    pub path: String,
    pub delta: i64,
}

/// `None` when the place was never scanned.
pub fn load(store: &Store, root: &str) -> Result<Option<Overview>> {
    let snapshots = store.snapshots(root)?;
    let Some(latest) = snapshots.first() else {
        return Ok(None);
    };
    let newest = store.dirs(latest.id)?;
    let Some(tree) = rebuild_tree(root, &newest) else {
        return Ok(None);
    };
    let mut comparisons = [const { None }; 4];
    for (slot, since) in comparisons.iter_mut().zip(Since::ALL) {
        let Some(base) = history::baseline(&snapshots, since) else {
            continue;
        };
        let points = history::chart(&snapshots, base.snapshot);
        *slot = Some(Comparison {
            changes: history::compare(&store.dirs(base.snapshot.id)?, &newest),
            reaches_back: base.reaches_back,
            peak: peak(store, &points)?,
            points,
            baseline: base.snapshot.clone(),
        });
    }
    Ok(Some(Overview {
        latest: latest.clone(),
        comparisons,
        tree,
    }))
}

fn peak(store: &Store, points: &[Point]) -> Result<Option<Peak>> {
    // With two points the whole chart is the rise; the lists say it already.
    if points.len() < 3 {
        return Ok(None);
    }
    let rise = |i: usize| points[i].bytes.saturating_sub(points[i - 1].bytes);
    let Some(point) = (1..points.len()).max_by_key(|&i| rise(i)) else {
        return Ok(None);
    };
    if rise(point) < MIN_CHANGE {
        return Ok(None);
    }
    let before = store.dirs(points[point - 1].snapshot_id)?;
    let after = store.dirs(points[point].snapshot_id)?;
    let grown = history::compare(&before, &after).grown;
    Ok(grown
        .into_iter()
        .find(|c| c.exact && !c.path.is_empty())
        .map(|change| Peak {
            point,
            path: change.path,
            delta: change.delta,
        }))
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;
    use crate::scan::Scan;
    use crate::store::Trigger;

    const MIB: u64 = 1024 * 1024;
    const DAY: u64 = 24 * 60 * 60;

    fn save(store: &mut Store, day: u64, sizes: [u64; 2]) {
        let [docker, videos] = sizes;
        let dir = |name: &str, mib| Node::dir(name.into(), vec![Node::other(1, mib * MIB)]);
        let at = UNIX_EPOCH + Duration::from_secs((1000 + day) * DAY);
        let scan = Scan {
            root: "D:\\".into(),
            tree: Node::dir(
                "D:\\".into(),
                vec![dir("Docker", docker), dir("Videos", videos)],
            ),
            dirs: 3,
            errors: 0,
            started: at,
            finished: at,
        };
        store.save(&scan, Trigger::Manual).unwrap();
    }

    #[test]
    fn puts_a_place_together() {
        let tmp = tempfile::tempdir().unwrap();
        let mut store = Store::open(tmp.path()).unwrap();
        assert!(load(&store, "D:\\").unwrap().is_none());

        save(&mut store, 0, [100, 500]);
        let first = load(&store, "D:\\").unwrap().unwrap();
        assert!(first.comparisons.iter().all(Option::is_none));
        assert_eq!(first.tree.size, 600 * MIB);

        save(&mut store, 5, [900, 480]);
        save(&mut store, 8, [950, 500]);
        let all = load(&store, "D:\\").unwrap().unwrap();
        let [previous, day, week, month] = all.comparisons.map(Option::unwrap);
        assert_eq!(previous.changes.total, 70 * MIB as i64);
        assert_eq!(day.baseline, previous.baseline);
        assert!(week.reaches_back && !month.reaches_back);
        assert_eq!(week.changes.total, 850 * MIB as i64);
        assert_eq!(week.points.len(), 3);
        let expected = Peak {
            point: 1,
            path: "Docker".into(),
            delta: 800 * MIB as i64,
        };
        assert_eq!(week.peak, Some(expected));
        assert_eq!(previous.peak, None);
    }
}
