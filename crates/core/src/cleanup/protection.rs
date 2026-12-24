//! What may never go to the Recycle Bin. See `docs/specs/04-don-dep.md`.
//!
//! Every path is checked here right before it is moved, whoever chose it. When
//! something cannot be decided, the answer is "protected".

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::ops::ControlFlow;
use std::path::{Component, Path, PathBuf};

use super::rules::{Kept, MIN_SIZE};
use crate::platform::{self, EntryKind, KnownFolders};
use crate::scan::Lister;
use crate::tree::{Node, NodeKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Browser,
    /// Cookies and logins of an app built on Chromium.
    WebData,
    Wsl,
    Secrets,
    WindowsProfile,
    System,
    /// A folder everything else lives in: the profile, Documents, a drive.
    Root,
    OtherUser,
    OwnData,
    /// Moving a link says nothing about what it points at.
    Link,
    /// Cannot be looked into without downloading it.
    CloudOnly,
    Unreadable,
}

/// A protected path, or one that holds something protected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shield {
    pub why: Why,
    /// The path itself is ordinary but something inside is not.
    pub inside: bool,
}

impl fmt::Display for Shield {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match (self.why, self.inside) {
            (Why::Browser, false) => "Dữ liệu trình duyệt",
            (Why::Browser, true) => "Có dữ liệu trình duyệt",
            (Why::WebData, false) => "Dữ liệu đăng nhập của ứng dụng",
            (Why::WebData, true) => "Có dữ liệu đăng nhập của ứng dụng",
            (Why::Wsl, false) => "Ổ ảo WSL",
            (Why::Wsl, true) => "Có ổ ảo WSL",
            (Why::Secrets, false) => "Khoá và đăng nhập",
            (Why::Secrets, true) => "Có khoá và đăng nhập",
            (Why::WindowsProfile, false) => "Dữ liệu của Windows",
            (Why::WindowsProfile, true) => "Có dữ liệu của Windows",
            (Why::System, false) => "Thư mục hệ thống",
            (Why::System, true) => "Có thư mục hệ thống",
            (Why::Root, false) => "Thư mục gốc",
            (Why::Root, true) => "Chứa thư mục gốc",
            (Why::OtherUser, _) => "Của người dùng khác",
            (Why::OwnData, false) => "Dữ liệu của app này",
            (Why::OwnData, true) => "Có dữ liệu của app này",
            (Why::Link, _) => "Liên kết tới nơi khác",
            (Why::CloudOnly, _) => "Có thư mục chỉ nằm trên đám mây",
            (Why::Unreadable, _) => "Không đọc được bên trong",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Gone,
    Protected(Shield),
}

/// Lower-case path components, the drive first. Comparing these instead of text
/// keeps `Local\Googled` apart from `Local\Google`.
type Names = Vec<String>;

struct Guard {
    names: Names,
    why: Why,
    /// Everything below is protected too.
    whole: bool,
    exists: bool,
}

pub struct Protection {
    guards: Vec<Guard>,
    profiles: Names,
    profile: Names,
    docker: Names,
}

/// Directly under the root of any drive.
const SYSTEM: [&str; 16] = [
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "system volume information",
    "$recycle.bin",
    "pagefile.sys",
    "hiberfil.sys",
    "swapfile.sys",
    "recovery",
    "$winreagent",
    "$sysreset",
    "boot",
    "efi",
    "bootmgr",
    "config.msi",
];

impl Protection {
    pub fn new(folders: &KnownFolders, data_dir: &Path) -> Self {
        let mut guards = Vec::new();
        let mut add = |path: PathBuf, why: Why, whole: bool| {
            let mut push = |names: Names, exists: bool| {
                guards.push(Guard {
                    names,
                    why,
                    whole,
                    exists,
                });
            };
            match std::fs::canonicalize(&path) {
                // Moved elsewhere by a junction: guard both ends.
                Ok(real) => {
                    let real = names(&platform::plain(&real));
                    let given = names(&path);
                    if real != given {
                        push(given, true);
                    }
                    push(real, true);
                }
                // Doubt counts as being there.
                Err(e) => push(names(&path), e.kind() != io::ErrorKind::NotFound),
            }
        };
        let KnownFolders {
            profile,
            local,
            roaming,
            ..
        } = folders;

        for name in [
            r"Google\Chrome",
            r"Microsoft\Edge",
            "BraveSoftware",
            "Vivaldi",
            "Chromium",
            "CocCoc",
            "Opera Software",
            "Mozilla",
        ] {
            add(local.join(name), Why::Browser, true);
        }
        for name in ["Opera Software", "Mozilla"] {
            add(roaming.join(name), Why::Browser, true);
        }
        for name in [
            ".ssh",
            ".gnupg",
            ".aws",
            ".azure",
            ".kube",
            ".docker",
            ".config\\gcloud",
        ] {
            add(profile.join(name), Why::Secrets, true);
        }
        for name in ["Credentials", "Protect", "Vault"] {
            add(local.join("Microsoft").join(name), Why::Secrets, true);
            add(roaming.join("Microsoft").join(name), Why::Secrets, true);
        }
        add(local.join(r"Microsoft\Windows"), Why::WindowsProfile, true);
        for path in &folders.system {
            add(path.clone(), Why::System, true);
        }
        add(local.join("DiskUsage"), Why::OwnData, true);
        add(data_dir.to_path_buf(), Why::OwnData, true);

        let roots = [profile, local, roaming, &folders.downloads];
        for path in roots.into_iter().chain(&folders.personal) {
            add(path.clone(), Why::Root, false);
        }
        if let Some(app_data) = local.parent() {
            add(app_data.to_path_buf(), Why::Root, false);
        }
        Self {
            guards,
            profiles: real_names(&folders.profiles),
            profile: real_names(profile),
            docker: real_names(&local.join("Docker")),
        }
    }

    /// The full check, on disk. Returns the real path, which is the one to act
    /// on: the path given may lead somewhere else a moment later.
    ///
    /// Reads every folder below `path`, so not for the UI thread.
    pub fn check(&self, path: &Path) -> Result<PathBuf, Refusal> {
        let blocked = |why, inside| Err(Refusal::Protected(Shield { why, inside }));
        let gone_or = |e: &io::Error| match e.kind() {
            io::ErrorKind::NotFound => Refusal::Gone,
            _ => Refusal::Protected(Shield {
                why: Why::Unreadable,
                inside: false,
            }),
        };
        let meta = std::fs::symlink_metadata(path).map_err(|e| gone_or(&e))?;
        if meta.is_symlink() {
            return blocked(Why::Link, false);
        }
        let real = std::fs::canonicalize(path).map_err(|e| gone_or(&e))?;
        let shown = platform::plain(&real);
        let names = names(&shown);
        if let Some(shield) = self.by_name(&names) {
            return Err(Refusal::Protected(shield));
        }
        // Inside a Chromium profile, however deep.
        for above in shown.ancestors() {
            if self.is_root(&self::names(above)) {
                break;
            }
            match holds_web_data(above) {
                Ok(false) => {}
                Ok(true) => return blocked(Why::WebData, above == shown),
                Err(_) => return blocked(Why::Unreadable, false),
            }
        }
        if meta.is_dir()
            && let Some(why) = self.search(&real, &names)
        {
            return blocked(why, true);
        }
        Ok(shown)
    }

    /// What the name alone tells. Touches no disk.
    fn by_name(&self, path: &[String]) -> Option<Shield> {
        let shield = |why, inside| Some(Shield { why, inside });
        if path.len() <= 1 {
            return shield(Why::Root, false);
        }
        if SYSTEM.contains(&path[1].as_str()) {
            return shield(Why::System, false);
        }
        for guard in &self.guards {
            if path == guard.names || (guard.whole && path.starts_with(&guard.names)) {
                return shield(guard.why, false);
            }
        }
        if path.starts_with(&self.profiles) && !path.starts_with(&self.profile) {
            // The folder of all profiles is the parent of ours.
            let why = if path == self.profiles {
                Why::Root
            } else {
                Why::OtherUser
            };
            return shield(why, false);
        }
        if path.iter().any(|name| name == "ebwebview") {
            return shield(Why::WebData, false);
        }
        if let Some(why) = path.last().and_then(|name| self.marked_file(name, path)) {
            return shield(why, false);
        }
        let below = |guard: &&Guard| guard.exists && guard.names.starts_with(path);
        // Name the reason people can act on before "contains a root".
        let mut inside = self.guards.iter().filter(below);
        let found = inside.clone().find(|g| g.why != Why::Root);
        found
            .or_else(|| inside.next())
            .and_then(|guard| shield(guard.why, true))
    }

    /// Files that make every folder above them untouchable.
    fn marked_file(&self, name: &str, path: &[String]) -> Option<Why> {
        if name.starts_with("ntuser.dat") {
            Some(Why::WindowsProfile)
        } else if name == "ext4.vhdx" && !path.starts_with(&self.docker) {
            // Docker's own disk has a rule that warns instead.
            Some(Why::Wsl)
        } else if name == "cookies.sqlite" || name == "key4.db" {
            Some(Why::Browser)
        } else {
            None
        }
    }

    /// The folders everything lives in, and those above them. One stray folder
    /// in there must not lock the whole profile.
    fn is_root(&self, path: &[String]) -> bool {
        path.len() <= 1
            || self
                .guards
                .iter()
                .any(|g| !g.whole && g.names.starts_with(path))
    }

    /// Look for something protected below `folder`.
    fn search(&self, folder: &Path, names: &[String]) -> Option<Why> {
        let lister = Lister::for_path(folder);
        let mut waiting = vec![folder.to_path_buf()];
        while let Some(dir) = waiting.pop() {
            let mut found = None;
            let network = dir
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("Network"));
            let listed = lister.list(&dir, |entry| {
                let name = entry.name.to_string_lossy().to_lowercase();
                found = match entry.kind {
                    EntryKind::Dir if is_web_folder(&name) => Some(Why::WebData),
                    EntryKind::Dir => {
                        waiting.push(dir.join(&entry.name));
                        None
                    }
                    EntryKind::CloudOnlyDir => Some(Why::CloudOnly),
                    // Goes along as a link; what it points at stays.
                    EntryKind::Link => None,
                    EntryKind::File if network && name == "cookies" => Some(Why::WebData),
                    EntryKind::File => self.marked_file(&name, names),
                };
                match found {
                    Some(_) => ControlFlow::Break(()),
                    None => ControlFlow::Continue(()),
                }
            });
            if found.is_some() {
                return found;
            }
            if listed.is_err() {
                return Some(Why::Unreadable);
            }
        }
        None
    }

    /// Everything protected in a scanned tree, to show and to skip. It misses
    /// what the tree does not hold, so [`Self::check`] still has the last word.
    pub fn survey(&self, root: &str, tree: &Node) -> Survey {
        let mut survey = Survey {
            root: names(Path::new(root)),
            ..Survey::default()
        };
        let mut path = survey.root.clone();
        self.visit(tree, &mut path, &mut survey);
        survey
    }

    fn visit(&self, node: &Node, path: &mut Names, survey: &mut Survey) {
        if !self.is_root(path)
            && node
                .children
                .iter()
                .any(|c| c.kind == NodeKind::Dir && c.name.eq_ignore_ascii_case("Local Storage"))
        {
            survey.mark(path, Why::WebData);
            return;
        }
        for child in &node.children {
            if child.kind == NodeKind::Other {
                continue;
            }
            path.push(child.name.to_lowercase());
            match self.by_name(path) {
                Some(shield) if !shield.inside && shield.why != Why::Root => {
                    survey.mark(path, shield.why);
                }
                shield => {
                    if let Some(shield) = shield {
                        survey.note(path, shield);
                    }
                    if child.kind == NodeKind::Dir {
                        self.visit(child, path, survey);
                    }
                }
            }
            path.pop();
        }
    }

    /// The protected things in the tree worth showing, largest first.
    pub(super) fn kept(&self, survey: &Survey, tree: &Node) -> Vec<Kept> {
        let mut kept = Vec::new();
        let mut path = survey.root.clone();
        collect(tree, &mut path, &mut Vec::new(), survey, &mut kept);
        kept.sort_by_key(|k| std::cmp::Reverse(k.size));
        kept
    }

    /// For a path from the tree, given its parts below the scanned root.
    pub fn shield(&self, survey: &Survey, below: &[impl AsRef<str>]) -> Option<Shield> {
        let mut path = survey.root.clone();
        path.extend(below.iter().map(|name| name.as_ref().to_lowercase()));
        if let Some(shield) = self.by_name(&path) {
            return Some(shield);
        }
        for end in survey.root.len()..path.len() {
            if let Some(shield) = survey.found.get(&path[..end])
                && !shield.inside
                && shield.why != Why::Root
            {
                return Some(*shield);
            }
        }
        survey.found.get(path.as_slice()).copied()
    }
}

/// See [`Protection::survey`].
#[derive(Default)]
pub struct Survey {
    root: Names,
    found: HashMap<Names, Shield>,
}

impl Survey {
    fn mark(&mut self, path: &[String], why: Why) {
        self.note(path, Shield { why, inside: false });
        for end in 1..path.len() {
            self.note(&path[..end], Shield { why, inside: true });
        }
    }

    fn note(&mut self, path: &[String], shield: Shield) {
        let known = self.found.entry(path.to_vec()).or_insert(shield);
        if known.inside && !shield.inside {
            *known = shield;
        }
    }
}

fn collect(
    node: &Node,
    path: &mut Names,
    names: &mut Vec<String>,
    survey: &Survey,
    kept: &mut Vec<Kept>,
) {
    let folders = node.children.iter().filter(|c| c.size >= MIN_SIZE);
    for child in folders.filter(|c| c.kind != NodeKind::Other) {
        path.push(child.name.to_lowercase());
        names.push(child.name.clone());
        match survey.found.get(path.as_slice()) {
            Some(shield) if !shield.inside && shield.why != Why::Root => kept.push(Kept {
                names: names.clone(),
                size: child.size,
                changed: child.changed,
                why: shield.why,
            }),
            Some(_) => collect(child, path, names, survey, kept),
            None => {}
        }
        names.pop();
        path.pop();
    }
}

fn is_web_folder(name: &str) -> bool {
    name == "ebwebview" || name == "local storage"
}

fn holds_web_data(folder: &Path) -> io::Result<bool> {
    for inside in ["Local Storage", r"Network\Cookies"] {
        match std::fs::symlink_metadata(folder.join(inside)) {
            Ok(_) => return Ok(true),
            Err(e) => match e.kind() {
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => {}
                _ => return Err(e),
            },
        }
    }
    Ok(false)
}

fn real_names(path: &Path) -> Names {
    match std::fs::canonicalize(path) {
        Ok(real) => names(&platform::plain(&real)),
        Err(_) => names(path),
    }
}

fn names(path: &Path) -> Names {
    let lower = |text: &std::ffi::OsStr| text.to_string_lossy().to_lowercase();
    path.components()
        .filter_map(|part| match part {
            Component::Prefix(prefix) => Some(lower(prefix.as_os_str())),
            Component::Normal(name) => Some(lower(name)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests;
