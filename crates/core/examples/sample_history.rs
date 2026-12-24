//! Fills a data folder with an invented week of scans, to look at the screens:
//!
//! ```text
//! cargo run -p diskusage-core --example sample_history -- <data dir> <place>
//! ```
//!
//! Point `DISKUSAGE_DATA_DIR` at the same folder and start the app. Nothing is
//! scanned, and only the given folder is written to.

use std::path::Path;
use std::time::{Duration, SystemTime};

use diskusage_core::scan::Scan;
use diskusage_core::settings::{self, Settings};
use diskusage_core::store::{Store, Trigger};
use diskusage_core::tree::Node;

const GIB: f64 = 1024. * 1024. * 1024.;
const DAY: u64 = 24 * 60 * 60;

/// Path, then gigabytes on each of the scanned days.
const FOLDERS: [(&str, [f64; 8]); 14] = [
    (
        "AppData/Local/Docker",
        [31.4, 31.4, 31.4, 31.4, 31.4, 41.2, 41.2, 41.2],
    ),
    ("AppData/Local/Packages", [14.8; 8]),
    ("AppData/Local/Programs", [9.7; 8]),
    (
        "AppData/Local/Temp",
        [11.0, 11.0, 11.4, 11.6, 11.8, 9.0, 8.8, 8.6],
    ),
    (
        "AppData/Local/npm-cache",
        [4.3, 4.4, 4.6, 4.9, 5.0, 5.2, 5.6, 5.9],
    ),
    ("AppData/Local/Google", [5.1; 8]),
    (
        "AppData/Roaming/Thư mục có tên rất dài để xem app cắt chữ ra sao",
        [46.2; 8],
    ),
    ("source/web-shop/node_modules", [40.0; 8]),
    (
        "source/scanner/target",
        [17.9, 18.0, 19.0, 20.1, 19.6, 20.4, 20.9, 21.3],
    ),
    (
        "Downloads",
        [36.3, 36.3, 36.9, 37.2, 37.0, 37.6, 38.2, 38.4],
    ),
    ("Videos", [28.7, 28.7, 28.7, 28.7, 28.7, 28.7, 27.9, 27.9]),
    (".ollama/models", [6.1, 6.1, 6.1, 6.5, 6.5, 7.2, 9.0, 10.8]),
    ("Pictures/2026", [7.4; 8]),
    ("Documents", [3.6; 8]),
];

fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(dir), Some(place)) = (args.next(), args.next()) else {
        anyhow::bail!("cần hai tham số: thư mục dữ liệu và nơi quét");
    };
    let dir = Path::new(&dir);
    let mut store = Store::open(dir)?;
    let now = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
    for day in 0..8 {
        let mut root = Node::dir(place.clone(), Vec::new());
        for (path, sizes) in FOLDERS {
            insert(&mut root, path, sizes[day]);
        }
        let started = now - Duration::from_secs((7 - day as u64) * DAY);
        store.save(
            &Scan {
                root: place.clone().into(),
                tree: total(root),
                dirs: 61_244,
                errors: 14,
                started,
                finished: started + Duration::from_secs(41),
            },
            Trigger::Manual,
        )?;
    }
    let settings = Settings {
        places: vec![place],
        ..Settings::default()
    };
    settings::save(dir, &settings)
}

fn insert(node: &mut Node, path: &str, gib: f64) {
    let (name, rest) = path.split_once('/').unwrap_or((path, ""));
    let at = match node.children.iter().position(|c| c.name == name) {
        Some(at) => at,
        None => {
            node.children.push(Node::dir(name.into(), Vec::new()));
            node.children.len() - 1
        }
    };
    let child = &mut node.children[at];
    if rest.is_empty() {
        let files = (gib * 700.) as u64;
        child.children.push(Node::other(files, (gib * GIB) as u64));
    } else {
        insert(child, rest, gib);
    }
}

/// `Node::dir` adds up and sorts what it is given, so rebuild from the bottom.
fn total(node: Node) -> Node {
    if node.children.is_empty() {
        return node;
    }
    let children = node.children.into_iter().map(total).collect();
    Node::dir(node.name, children)
}
