//! What the screens show, worked out without a window so it can be tested.

use std::path::Path;

use diskusage_core::cleanup::{Kept, Level, Shield, Why};
use diskusage_core::platform::{DriveKind, Volume};
use diskusage_core::tree::{Node, NodeKind};

/// `Some('C')` for `C:\`.
pub fn drive_letter(root: &str) -> Option<char> {
    match root.as_bytes() {
        [letter, b':', b'\\'] => Some(char::from(*letter)),
        _ => None,
    }
}

/// "Windows (C:)", or "Ổ đĩa (C:)" when it has no name.
pub fn volume_name(volume: &Volume) -> String {
    let root = volume.root.to_string_lossy();
    let root = root.trim_end_matches('\\');
    match volume.label.trim() {
        "" => format!("Ổ đĩa ({root})"),
        label => format!("{label} ({root})"),
    }
}

/// The name of a scanned place in the side bar.
pub fn place_name(root: &str, volume: Option<&Volume>) -> String {
    match (drive_letter(root), volume) {
        (Some(_), Some(volume)) => volume_name(volume),
        (Some(letter), None) => format!("Ổ đĩa ({letter}:)"),
        (None, _) => short_name(root),
    }
}

/// "C:" or the folder's own name: what the scan button says.
pub fn short_name(root: &str) -> String {
    if let Some(letter) = drive_letter(root) {
        return format!("{letter}:");
    }
    Path::new(root)
        .file_name()
        .map_or_else(|| root.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// Used space in whole percent, rounded. Says 100 only when really full.
pub fn used_percent(volume: &Volume) -> u8 {
    if volume.total == 0 {
        return 0;
    }
    let (used, total) = (u128::from(volume.used()), u128::from(volume.total));
    let most = if used >= total { 100 } else { 99 };
    ((used * 200 + total) / (total * 2)).min(most) as u8
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fullness {
    Fine,
    High,
    Critical,
}

pub fn fullness(percent: u8) -> Fullness {
    match percent {
        95.. => Fullness::Critical,
        80.. => Fullness::High,
        _ => Fullness::Fine,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PartKind {
    /// A folder directly inside the place.
    Folder,
    /// Everything else inside the place.
    Others,
    /// Used, but outside the place.
    Outside,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: PartKind,
    pub name: String,
    pub size: u64,
    /// Index into `Palette::parts`.
    pub color: usize,
}

const LARGEST: usize = 4;

/// The bar on the drive screen, without the free part.
pub fn parts(tree: &Node, volume: Option<&Volume>, is_drive: bool) -> Vec<Part> {
    let mut parts: Vec<Part> = tree
        .children
        .iter()
        .filter(|c| c.kind == NodeKind::Dir && c.size > 0)
        .take(LARGEST)
        .enumerate()
        .map(|(color, c)| Part {
            kind: PartKind::Folder,
            name: c.name.clone(),
            size: c.size,
            color,
        })
        .collect();
    let shown: u64 = parts.iter().map(|p| p.size).sum();
    if tree.size > shown {
        parts.push(Part {
            kind: PartKind::Others,
            name: if is_drive {
                "Thư mục khác"
            } else {
                "Thư mục người dùng khác"
            }
            .into(),
            size: tree.size - shown,
            color: 4,
        });
    }
    // The scan can exceed the drive's own number when files changed since.
    if let Some(outside) = volume.and_then(|v| v.used().checked_sub(tree.size))
        && outside > 0
    {
        parts.push(Part {
            kind: PartKind::Outside,
            name: "Phần còn lại của ổ".into(),
            size: outside,
            color: 5,
        });
    }
    parts
}

/// One piece of the path above the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crumb {
    pub text: String,
    /// How many names to keep of the current path; `None` cannot be clicked.
    pub keep: Option<usize>,
}

/// Everything above the current folder, shortened in the middle when long.
pub fn crumbs(root: &str, path: &[String]) -> Vec<Crumb> {
    const MOST: usize = 5;
    let plain = |text: &str| Crumb {
        text: text.to_owned(),
        keep: None,
    };
    let mut all: Vec<Crumb> = root
        .trim_end_matches('\\')
        .split('\\')
        .filter(|s| !s.is_empty())
        .map(plain)
        .collect();
    // The place itself is the first one that leads anywhere.
    if let Some(last) = all.last_mut() {
        last.keep = Some(0);
    }
    all.extend(path.iter().enumerate().map(|(i, name)| Crumb {
        text: name.clone(),
        keep: Some(i + 1),
    }));
    all.pop();
    if all.len() > MOST {
        let tail = all.split_off(all.len() - (MOST - 2));
        all.truncate(1);
        all.push(plain("…"));
        all.extend(tail);
    }
    all
}

/// `C:\Users\minh\a\b` for a place and the names below it.
pub fn full_path(root: &str, names: &[impl AsRef<str>]) -> String {
    let mut path = root.trim_end_matches('\\').to_owned();
    for name in names {
        path.push('\\');
        path.push_str(name.as_ref());
    }
    if names.is_empty() {
        root.to_owned()
    } else {
        path
    }
}

pub fn level_name(level: Level) -> &'static str {
    match level {
        Level::Safe => "An toàn",
        Level::Rebuildable => "Tái tạo được",
        Level::Review => "Cần xem lại",
    }
}

/// Whose data a protected folder is, as far as its path tells. Many are called
/// just "Default" or "EBWebView".
pub fn kept_name(kept: &Kept) -> String {
    let last = kept.names.last().map_or("", String::as_str);
    if kept.why == Why::Wsl {
        return "Ổ ảo WSL".into();
    }
    let [app_data, _, below @ ..] = kept.names.as_slice() else {
        return last.to_owned();
    };
    if !app_data.eq_ignore_ascii_case("AppData") {
        return last.to_owned();
    }
    match (kept.why, below) {
        (_, [folder, package, ..]) if folder.eq_ignore_ascii_case("Packages") => {
            package.split('_').next().unwrap_or(package).to_owned()
        }
        (_, [vendor, product, ..]) if vendor.eq_ignore_ascii_case("Microsoft") => {
            format!("Microsoft {product}")
        }
        (Why::Browser, [vendor, product, ..]) => format!("{vendor} {product}"),
        (_, [folder, name, ..]) if folder.eq_ignore_ascii_case("Temp") => name.clone(),
        (_, [name, ..]) => name.clone(),
        (_, []) => last.to_owned(),
    }
}

pub fn kept_reason(why: Why) -> String {
    match why {
        Why::Browser => "Hồ sơ, cookie, lịch sử",
        Why::WebData => "Đăng nhập và dữ liệu của ứng dụng",
        Why::Wsl => "Toàn bộ hệ thống Linux của bạn",
        Why::Secrets => "Khoá và đăng nhập",
        Why::WindowsProfile => "Windows cần để chạy tài khoản của bạn",
        Why::System => "Windows và chương trình đã cài",
        Why::OwnData => "Lịch sử quét và cài đặt của app này",
        Why::Root | Why::OtherUser | Why::Link | Why::CloudOnly | Why::Unreadable => {
            let shield = Shield { why, inside: false };
            return shield.to_string();
        }
    }
    .into()
}

/// Evenly spaced values around `low..=high` for the chart's axis: four lines at
/// round numbers, the lowest first.
pub fn axis(low: u64, high: u64) -> [u64; 4] {
    const MIB: u64 = 1024 * 1024;
    let span = (high - low).max(3 * MIB);
    // 1, 2, 5, 10… in the unit the labels will use.
    let mut unit = MIB;
    while unit * 1000 < span {
        unit *= 1024;
    }
    let mut step = unit;
    'grow: loop {
        for factor in [1, 2, 5] {
            let candidate = step * factor;
            let start = low / candidate * candidate;
            if start + 3 * candidate >= high {
                return std::array::from_fn(|i| start + i as u64 * candidate);
            }
        }
        step = step.saturating_mul(10);
        if step > u64::MAX / 100 {
            break 'grow;
        }
    }
    [low, low, high, high]
}

/// What the first screen offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub root: String,
    pub title: String,
    pub detail: String,
    pub side: String,
    pub on: bool,
}

/// The profile, then other fixed drives, then all of the profile's own drive.
/// Places already added are left out.
pub fn offers(profile: &str, volumes: &[Volume], have: &[String], first_run: bool) -> Vec<Offer> {
    let used = |v: &Volume| {
        let used = diskusage_core::format::bytes_short(v.used());
        format!("{used} đã dùng")
    };
    let mut list = vec![Offer {
        root: profile.to_owned(),
        title: "Thư mục của bạn".into(),
        detail: format!("{profile}, nơi hay phình ra nhất"),
        side: "Nên chọn".into(),
        on: first_run,
    }];
    let system = profile.get(..3).unwrap_or_default();
    let is_system = |v: &&Volume| v.root.to_string_lossy().eq_ignore_ascii_case(system);
    let fixed: Vec<&Volume> = volumes
        .iter()
        .filter(|v| v.kind == DriveKind::Fixed)
        .collect();
    for v in fixed.iter().filter(|v| !is_system(v)) {
        let root = v.root.to_string_lossy().into_owned();
        list.push(Offer {
            title: volume_name(v),
            detail: format!("Toàn bộ ổ {}", root.trim_end_matches('\\')),
            side: used(v),
            on: false,
            root,
        });
    }
    for v in fixed.iter().filter(|v| is_system(v)) {
        let root = v.root.to_string_lossy().into_owned();
        list.push(Offer {
            title: format!("Toàn bộ ổ {}", root.trim_end_matches('\\')),
            detail: "Gồm Windows và Program Files, chỉ để xem".into(),
            side: used(v),
            on: false,
            root,
        });
    }
    list.retain(|offer| !have.contains(&offer.root));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn volume(root: &str, label: &str, total: u64, free: u64) -> Volume {
        Volume {
            root: root.into(),
            label: label.into(),
            file_system: "NTFS".into(),
            kind: DriveKind::Fixed,
            total: total * GIB,
            free: free * GIB,
            cluster: 4096,
        }
    }

    fn dir(name: &str, gib: u64) -> Node {
        Node::dir(name.into(), vec![Node::other(1, gib * GIB)])
    }

    #[test]
    fn names() {
        let c = volume(r"C:\", "Windows", 476, 78);
        let e = volume(r"E:\", " ", 10, 1);
        assert_eq!(place_name(r"C:\", Some(&c)), "Windows (C:)");
        assert_eq!(place_name(r"E:\", Some(&e)), "Ổ đĩa (E:)");
        assert_eq!(place_name(r"E:\", None), "Ổ đĩa (E:)");
        assert_eq!(place_name(r"C:\Users\minh", Some(&c)), "minh");
        assert_eq!(short_name(r"C:\"), "C:");
        assert_eq!(short_name(r"\\server\share\x"), "x");
    }

    #[test]
    fn names_of_protected_things() {
        let name = |path: &str, why| {
            kept_name(&Kept {
                names: path.split('\\').map(str::to_owned).collect(),
                size: 1,
                changed: None,
                why,
            })
        };
        let web = Why::WebData;
        for (path, why, expected) in [
            (
                r"AppData\Local\Google\Chrome",
                Why::Browser,
                "Google Chrome",
            ),
            (r"AppData\Local\Mozilla", Why::Browser, "Mozilla"),
            (
                r"AppData\Local\Microsoft\Olk\EBWebView",
                web,
                "Microsoft Olk",
            ),
            (
                r"AppData\Local\Packages\MSTeams_8we\x\EBWebView",
                web,
                "MSTeams",
            ),
            (r"AppData\Roaming\discord", web, "discord"),
            (r"AppData\Local\Steam\htmlcache\Default", web, "Steam"),
            (r"AppData\Local\wsl\{1}\ext4.vhdx", Why::Wsl, "Ổ ảo WSL"),
            (r"NTUSER.DAT", Why::WindowsProfile, "NTUSER.DAT"),
            (r"Windows", Why::System, "Windows"),
        ] {
            assert_eq!(name(path, why), expected);
        }
    }

    #[test]
    fn how_full() {
        assert_eq!(used_percent(&volume("", "", 476, 78)), 84);
        assert_eq!(used_percent(&volume("", "", 1000, 1)), 99);
        assert_eq!(used_percent(&volume("", "", 0, 0)), 0);
        assert_eq!(used_percent(&volume("", "", 100, 0)), 100);
        assert_eq!(fullness(79), Fullness::Fine);
        assert_eq!(fullness(80), Fullness::High);
        assert_eq!(fullness(95), Fullness::Critical);
    }

    #[test]
    fn the_bar_adds_up_to_what_is_used() {
        let tree = Node::dir(
            r"C:\Users\minh".into(),
            (1..=6).map(|i| dir(&format!("d{i}"), i)).collect(),
        );
        let c = volume(r"C:\", "", 100, 40);
        let list = parts(&tree, Some(&c), false);
        let sizes: Vec<_> = list.iter().map(|p| p.size / GIB).collect();
        assert_eq!(sizes, [6, 5, 4, 3, 3, 39]);
        assert_eq!(list[4].name, "Thư mục người dùng khác");
        assert_eq!(sizes.iter().sum::<u64>(), 60);
        // More scanned than used, or the drive is away: no such part.
        for v in [Some(volume(r"C:\", "", 100, 90)), None] {
            let list = parts(&tree, v.as_ref(), true);
            assert_eq!(list.last().unwrap().name, "Thư mục khác");
        }
    }

    fn text(crumbs: &[Crumb]) -> Vec<(&str, Option<usize>)> {
        crumbs.iter().map(|c| (c.text.as_str(), c.keep)).collect()
    }

    #[test]
    fn paths_above_the_list() {
        let names = |s: &str| s.split('/').map(str::to_owned).collect::<Vec<_>>();
        let list = crumbs(r"C:\Users\minh", &names("AppData/Local"));
        assert_eq!(
            text(&list),
            [
                ("C:", None),
                ("Users", None),
                ("minh", Some(0)),
                ("AppData", Some(1))
            ]
        );
        assert_eq!(text(&crumbs(r"D:\", &names("a"))), [("D:", Some(0))]);
        assert!(crumbs(r"D:\", &[]).is_empty());
        let long = crumbs(r"C:\Users\minh", &names("a/b/c/d/e"));
        assert_eq!(
            text(&long),
            [
                ("C:", None),
                ("…", None),
                ("b", Some(2)),
                ("c", Some(3)),
                ("d", Some(4))
            ]
        );
        assert_eq!(full_path(r"D:\", &["a", "b"]), r"D:\a\b");
        assert_eq!(full_path(r"D:\", &[] as &[&str]), r"D:\");
        assert_eq!(full_path(r"C:\x", &["y"]), r"C:\x\y");
    }

    #[test]
    fn axis_covers_the_values_with_round_steps() {
        let gib = |x: f64| (x * GIB as f64) as u64;
        assert_eq!(
            axis(gib(273.6), gib(292.)).map(|v| v / GIB),
            [270, 280, 290, 300]
        );
        for (low, high) in [(0, 0), (5, 9), (gib(1.), gib(900.)), (gib(76.6), gib(76.7))] {
            let lines = axis(low, high);
            assert!(
                lines[0] <= low && lines[3] >= high,
                "{low} {high} {lines:?}"
            );
            assert!(lines.windows(2).all(|w| w[0] < w[1]));
        }
    }

    #[test]
    fn first_run_offers() {
        let volumes = [
            volume(r"C:\", "Windows", 476, 78),
            volume(r"D:\", "Data", 931, 419),
            Volume {
                kind: DriveKind::Removable,
                ..volume(r"F:\", "USB", 8, 1)
            },
        ];
        let list = offers(r"C:\Users\minh", &volumes, &[], true);
        let titles: Vec<_> = list.iter().map(|o| o.title.as_str()).collect();
        assert_eq!(titles, ["Thư mục của bạn", "Data (D:)", "Toàn bộ ổ C:"]);
        assert_eq!(list.iter().filter(|o| o.on).count(), 1);
        let list = offers(
            r"C:\Users\minh",
            &volumes,
            &[r"C:\Users\minh".into()],
            false,
        );
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|o| !o.on));
    }
}
