//! What to suggest. The catalogue with its reasons is in
//! `docs/specs/04-don-dep.md`; sources are next to each rule.
//!
//! A missing suggestion costs nothing. A wrong one costs somebody's data.

use std::collections::HashMap;
use std::ffi::OsString;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use super::protection::{Protection, Shield, Survey, Why};
use super::{Item, is_old, newest_change};
use crate::platform::{self, EntryKind, KnownFolders};
use crate::scan::Lister;
use crate::tree::{Node, NodeKind};

/// Smaller things are not worth anyone's attention.
pub const MIN_SIZE: u64 = 10 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Its owner makes it again, nothing is lost.
    Safe,
    /// Can be had again, but it takes time.
    Rebuildable,
    /// May hold something to keep.
    Review,
}

impl Level {
    pub const ALL: [Self; 3] = [Self::Safe, Self::Rebuildable, Self::Review];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub level: Level,
    pub title: String,
    pub reason: &'static str,
    /// Names from the scanned place down to it, as in the tree.
    pub names: Vec<String>,
    /// A command of the tool itself that cleans up better.
    pub command: Option<&'static str>,
    /// The last change of a file in it, in Unix time, if known.
    pub changed: Option<i64>,
    pub item: Item,
}

/// Something protected, to show that the app knows about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub names: Vec<String>,
    pub size: u64,
    /// As in [`Suggestion::changed`].
    pub changed: Option<i64>,
    pub why: Why,
}

/// Everything the app knows about cleaning one scanned place.
pub struct Advice {
    /// Largest first within a level, levels in order.
    pub suggestions: Vec<Suggestion>,
    /// Largest first, without the small ones.
    pub kept: Vec<Kept>,
    guard: Arc<Protection>,
    survey: Survey,
}

impl Advice {
    pub fn total(&self, level: Level) -> u64 {
        let of_level = self.suggestions.iter().filter(|s| s.level == level);
        of_level.map(|s| s.item.size).sum()
    }

    /// Why something in the tree is protected, if it is. Only from what the
    /// scan saw; [`super::check`] has the last word.
    pub fn shield(&self, names: &[impl AsRef<str>]) -> Option<Shield> {
        self.guard.shield(&self.survey, names)
    }

    /// `names`, of the given size, went to the Recycle Bin.
    pub fn forget(&mut self, names: &[String], size: u64) {
        self.suggestions.retain_mut(|s| {
            if s.names.starts_with(names) {
                return false;
            }
            if names.starts_with(&s.names) {
                s.item.size = s.item.size.saturating_sub(size);
            }
            s.item.size >= MIN_SIZE
        });
    }

    /// The suggestion for exactly this path of the tree.
    pub fn suggestion(&self, names: &[impl AsRef<str>]) -> Option<&Suggestion> {
        let same = |s: &&Suggestion| {
            s.names.len() == names.len() && s.names.iter().zip(names).all(|(a, b)| a == b.as_ref())
        };
        self.suggestions.iter().find(same)
    }
}

/// Reads environment variables; a parameter so that tests need not set any.
pub type Env<'a> = &'a dyn Fn(&str) -> Option<OsString>;

/// Look through a scanned tree. Touches the disk to look for project files and
/// ages, so not for the UI thread.
pub fn advise(
    guard: Arc<Protection>,
    folders: &KnownFolders,
    env: Env<'_>,
    root: &str,
    tree: &Node,
    now: SystemTime,
) -> Advice {
    let survey = guard.survey(root, tree);
    let mut finder = Finder {
        root: Path::new(root),
        tree,
        now,
        folders,
        found: HashMap::new(),
    };
    finder.temp();
    for rule in fixed_rules(folders, env) {
        finder.fixed(&rule);
    }
    finder.playwright(env);
    finder.downloads();
    finder.projects();
    let mut suggestions: Vec<Suggestion> = finder.found.into_values().collect();
    // Protection beats every rule.
    suggestions.retain(|s| {
        let shield: Option<Shield> = guard.shield(&survey, &s.names);
        shield.is_none()
    });
    // Nothing twice: what lies inside another suggestion goes with it.
    let all: Vec<Vec<String>> = suggestions.iter().map(|s| s.names.clone()).collect();
    suggestions.retain(|s| {
        !all.iter()
            .any(|outer| outer.len() < s.names.len() && s.names.starts_with(outer))
    });
    suggestions.sort_by(|a, b| {
        a.level
            .cmp(&b.level)
            .then(b.item.size.cmp(&a.item.size))
            .then_with(|| a.names.cmp(&b.names))
    });
    Advice {
        kept: guard.kept(&survey, tree),
        suggestions,
        guard,
        survey,
    }
}

/// One folder at a known place.
struct Fixed {
    path: PathBuf,
    level: Level,
    title: &'static str,
    reason: &'static str,
    command: Option<&'static str>,
    /// See [`Item::piecemeal`].
    piecemeal: bool,
}

fn fixed_rules(folders: &KnownFolders, env: Env<'_>) -> Vec<Fixed> {
    use Level::{Rebuildable, Review, Safe};
    let KnownFolders {
        profile,
        local,
        roaming,
        ..
    } = folders;
    let from = |name: &str| {
        env(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    // Seen on a real computer; Disk Cleanup lists the first as "DirectX Shader
    // Cache", NVIDIA support says to empty the others when they misbehave. The
    // graphics driver keeps a few of the files open for every program that
    // draws, this app included, so the folder as a whole can never be moved.
    let nvidia = local.join("NVIDIA");
    let shaders = [
        (local.join("D3DSCache"), "Cache đổ bóng DirectX"),
        (nvidia.join("DXCache"), "Cache đổ bóng NVIDIA"),
        (nvidia.join("GLCache"), "Cache đổ bóng NVIDIA"),
    ];
    let mut rules: Vec<Fixed> = shaders
        .into_iter()
        .map(|(path, title)| Fixed {
            path,
            level: Safe,
            title,
            reason: "Ứng dụng và game tự tạo lại",
            command: None,
            piecemeal: true,
        })
        .collect();
    let mut add = |path: PathBuf, level, title, reason| {
        rules.push(Fixed {
            path,
            level,
            title,
            reason,
            command: None,
            piecemeal: false,
        });
    };

    // Windows Error Reporting's local dumps, `LocalDumps` in the registry:
    // learn.microsoft.com/windows/win32/wer/collecting-user-mode-dumps
    add(
        local.join("CrashDumps"),
        Safe,
        "Bản ghi lỗi ứng dụng",
        "Chỉ dùng để chẩn đoán lỗi",
    );

    // Caches that a variable may have moved. The variable names the folder
    // itself, and nothing stops people from keeping other things in there, so
    // a moved one is only offered for review.
    let mut cache = |vars: &[&str], usual: Vec<PathBuf>, title, reason| {
        for moved in vars.iter().filter_map(|name| from(name)) {
            if !usual.contains(&moved) {
                add(
                    moved,
                    Review,
                    title,
                    "Nơi này do biến môi trường đặt, xem kỹ trước",
                );
            }
        }
        for path in usual {
            add(path, Rebuildable, title, reason);
        }
    };
    // learn.microsoft.com/nuget/consume-packages/managing-the-global-packages-and-cache-folders
    cache(
        &["NUGET_PACKAGES"],
        vec![profile.join(r".nuget\packages")],
        "Gói NuGet",
        "dotnet restore tải lại",
    );
    // docs.npmjs.com/cli/configuring-npm/folders
    cache(
        &["npm_config_cache"],
        vec![local.join("npm-cache")],
        "Cache npm",
        "npm tải lại khi cần",
    );
    // classic.yarnpkg.com/docs/cli/cache, and `yarn cache dir` on a computer
    cache(
        &["YARN_CACHE_FOLDER"],
        vec![local.join(r"Yarn\Cache")],
        "Cache Yarn",
        "yarn install tải lại",
    );
    // pip.pypa.io/en/stable/topics/caching
    cache(
        &["PIP_CACHE_DIR"],
        vec![local.join(r"pip\Cache")],
        "Cache pip",
        "pip tải lại khi cần",
    );
    // docs.astral.sh/uv/concepts/cache
    cache(
        &["UV_CACHE_DIR"],
        vec![local.join(r"uv\cache")],
        "Cache uv",
        "uv tải lại khi cần",
    );
    // pkg.go.dev/cmd/go: GOCACHE, GOMODCACHE, GOPATH
    cache(
        &["GOCACHE"],
        vec![local.join("go-build")],
        "Cache build của Go",
        "go build tạo lại",
    );
    cache(
        &["GOMODCACHE"],
        vec![profile.join(r"go\pkg\mod")],
        "Gói Go",
        "go tải lại khi cần",
    );
    let go = from("GOPATH").map(|path| path.join(r"pkg\mod"));

    // These variables name the tool's home; the folder below it is only cache.
    let home = |var: &str, usual: PathBuf| from(var).unwrap_or(usual);
    let below = [
        (go, "Gói Go", "go tải lại khi cần"),
        // doc.rust-lang.org/cargo/guide/cargo-home.html: any part of the
        // cache may be removed.
        (
            Some(home("CARGO_HOME", profile.join(".cargo")).join("registry")),
            "Gói Cargo",
            "cargo tải lại khi cần",
        ),
        // docs.gradle.org/current/userguide/directory_layout.html
        (
            Some(home("GRADLE_USER_HOME", profile.join(".gradle")).join("caches")),
            "Cache Gradle",
            "Gradle tải lại khi build",
        ),
        // maven.apache.org/settings.html#simple-values
        (
            Some(profile.join(r".m2\repository")),
            "Kho Maven",
            "Maven tải lại; gói tự cài bằng mvn install sẽ mất",
        ),
        // pnpm.io/settings/store: `storeDir`, `cacheDir`
        (
            Some(home("PNPM_HOME", local.join("pnpm")).join("store")),
            "Kho pnpm",
            "pnpm install tải lại",
        ),
        (
            Some(local.join(r"pnpm\store")),
            "Kho pnpm",
            "pnpm install tải lại",
        ),
        (
            Some(local.join("pnpm-cache")),
            "Cache pnpm",
            "pnpm install tải lại",
        ),
    ];
    for (path, title, reason) in below {
        if let Some(path) = path {
            add(path, Rebuildable, title, reason);
        }
    }

    // docs.ollama.com/windows
    let models = home("OLLAMA_MODELS", profile.join(r".ollama\models"));
    add(models, Review, "Mô hình Ollama", "Tải lại rất lâu");
    // lmstudio.ai/docs; the second is where older versions kept them
    for name in [r".lmstudio\models", r".cache\lm-studio\models"] {
        add(
            profile.join(name),
            Review,
            "Mô hình LM Studio",
            "Tải lại rất lâu",
        );
    }
    // huggingface.co/docs/huggingface_hub: only `hub`, as the login token lies
    // right next to it.
    let hugging = home("HF_HOME", profile.join(r".cache\huggingface")).join("hub");
    let hugging = from("HF_HUB_CACHE").unwrap_or(hugging);
    add(hugging, Review, "Mô hình Hugging Face", "Tải lại rất lâu");
    // developer.android.com/tools/variables
    let android = home("ANDROID_USER_HOME", profile.join(".android")).join("avd");
    let android = from("ANDROID_AVD_HOME").unwrap_or(android);
    add(
        android,
        Review,
        "Máy ảo Android",
        "Mất app và dữ liệu trong máy ảo",
    );
    // support.apple.com/108809
    for path in [
        roaming.join(r"Apple Computer\MobileSync\Backup"),
        profile.join(r"Apple\MobileSync\Backup"),
    ] {
        add(
            path,
            Review,
            "Bản sao lưu iPhone, iPad",
            "Kiểm tra đã có bản sao lưu khác chưa",
        );
    }
    // docs.docker.com/desktop/features/wsl
    rules.push(Fixed {
        path: local.join(r"Docker\wsl"),
        level: Review,
        title: "Ổ đĩa ảo Docker",
        reason: "Mất mọi image và container, nên dùng lệnh dọn của Docker",
        command: Some("docker system prune"),
        piecemeal: false,
    });
    rules
}

struct Finder<'a> {
    root: &'a Path,
    tree: &'a Node,
    now: SystemTime,
    folders: &'a KnownFolders,
    /// By path, so that two rules never offer the same folder twice. The first
    /// rule wins, unless a later one is more careful.
    found: HashMap<Vec<String>, Suggestion>,
}

impl<'a> Finder<'a> {
    /// The tree's node for a real path, with the names as the tree spells them.
    fn locate(&self, path: &Path) -> Option<(Vec<String>, &'a Node)> {
        let mut parts = path.components();
        for part in self.root.components() {
            let same = parts.next()?.as_os_str().to_string_lossy().to_lowercase()
                == part.as_os_str().to_string_lossy().to_lowercase();
            if !same {
                return None;
            }
        }
        let mut node = self.tree;
        let mut names = Vec::new();
        for part in parts {
            let wanted = part.as_os_str().to_string_lossy().to_lowercase();
            node = node
                .children
                .iter()
                .find(|c| c.kind != NodeKind::Other && c.name.to_lowercase() == wanted)?;
            names.push(node.name.clone());
        }
        Some((names, node))
    }

    fn real(&self, names: &[String]) -> PathBuf {
        let mut path = self.root.to_path_buf();
        path.extend(names);
        path
    }

    fn offer(
        &mut self,
        names: Vec<String>,
        node: &Node,
        level: Level,
        title: String,
        reason: &'static str,
    ) -> Option<&mut Suggestion> {
        // The place itself is never offered, nor a name that leads elsewhere.
        if node.size < MIN_SIZE || names.is_empty() || !node.has_exact_name() {
            return None;
        }
        let suggestion = Suggestion {
            level,
            title,
            reason,
            command: None,
            changed: node.changed,
            item: Item {
                path: self.real(&names),
                is_dir: node.kind == NodeKind::Dir,
                size: node.size,
                temp: false,
                piecemeal: false,
            },
            names: names.clone(),
        };
        let known = self
            .found
            .entry(names)
            .or_insert_with(|| suggestion.clone());
        if known.level < level {
            *known = suggestion;
        }
        Some(known)
    }

    fn fixed(&mut self, rule: &Fixed) {
        let Some((names, node)) = self.locate(&rule.path) else {
            return;
        };
        if node.kind != NodeKind::Dir {
            return;
        }
        let offered = self.offer(names, node, rule.level, rule.title.into(), rule.reason);
        if let Some(offered) = offered {
            offered.command = rule.command;
            offered.item.piecemeal = rule.piecemeal;
        }
    }

    /// Each thing in the Temp folder that nobody has touched for a day.
    fn temp(&mut self) {
        let Some((names, temp)) = self.locate(&self.folders.local.join("Temp")) else {
            return;
        };
        for child in &temp.children {
            if child.size < MIN_SIZE || !child.has_exact_name() {
                continue;
            }
            let mut names = names.clone();
            names.push(child.name.clone());
            let changed = newest_change(&self.real(&names)).ok().flatten();
            if !is_old(changed, self.now) {
                continue;
            }
            let title = format!("Tệp tạm {}", child.name);
            let reason = "Không đổi trong 24 giờ qua";
            if let Some(offered) = self.offer(names, child, Level::Safe, title, reason) {
                offered.item.temp = true;
            }
        }
    }

    /// playwright.dev/docs/browsers. Only the downloaded browsers, one folder
    /// per revision: its `daemon` folder keeps logins.
    fn playwright(&mut self, env: Env<'_>) {
        let moved = env("PLAYWRIGHT_BROWSERS_PATH").map(PathBuf::from);
        let moved = moved.filter(|path| path.is_absolute());
        let place = moved.unwrap_or_else(|| self.folders.local.join("ms-playwright"));
        let Some((names, folder)) = self.locate(&place) else {
            return;
        };
        for child in &folder.children {
            let revision = child.name.rsplit_once('-').is_some_and(|(name, number)| {
                !name.is_empty() && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
            });
            if child.kind == NodeKind::Dir && revision {
                let mut names = names.clone();
                names.push(child.name.clone());
                let title = format!("Trình duyệt của Playwright {}", child.name);
                let reason = "playwright install tải lại";
                self.offer(names, child, Level::Rebuildable, title, reason);
            }
        }
    }

    fn downloads(&mut self) {
        const KINDS: [&str; 7] = ["exe", "msi", "msix", "iso", "zip", "7z", "rar"];
        let Some((names, folder)) = self.locate(&self.folders.downloads) else {
            return;
        };
        for child in &folder.children {
            let known = child
                .name
                .rsplit_once('.')
                .is_some_and(|(_, ext)| KINDS.iter().any(|kind| ext.eq_ignore_ascii_case(kind)));
            if child.kind == NodeKind::File && known {
                let mut names = names.clone();
                names.push(child.name.clone());
                let reason = "Thường không cần nữa sau khi đã cài hoặc giải nén";
                self.offer(names, child, Level::Review, child.name.clone(), reason);
            }
        }
    }

    /// What builds leave behind, next to the project that made it.
    fn projects(&mut self) {
        // Installed programs carry the same folders, and break without them.
        let mut skip = vec![self.folders.local.clone(), self.folders.roaming.clone()];
        skip.extend(self.folders.system.iter().cloned());
        let skip: Vec<Vec<String>> = skip
            .iter()
            .filter_map(|path| Some(self.locate(path)?.0))
            .collect();
        // The scanned place itself may be inside one of them.
        let inside = [&self.folders.local, &self.folders.roaming]
            .into_iter()
            .chain(&self.folders.system)
            .any(|path| starts_with(self.root, path));
        if inside {
            return;
        }
        let locked = self
            .root
            .ancestors()
            .any(|above| !self.is_base(above) && Files::of(above).is_locked_project());
        self.visit(self.tree, &mut Vec::new(), locked, &skip);
    }

    /// A lock file dropped in here by accident says nothing about all below.
    fn is_base(&self, path: &Path) -> bool {
        path.parent().is_none() || starts_with(&self.folders.profile, path)
    }

    /// `locked`: a folder above is a project under development, see
    /// [`Files::is_locked_project`].
    fn visit(
        &mut self,
        node: &'a Node,
        names: &mut Vec<String>,
        locked: bool,
        skip: &[Vec<String>],
    ) {
        // Below this size nothing in it can be offered.
        if node.size < MIN_SIZE || skip.contains(names) || self.found.contains_key(names) {
            return;
        }
        let dirs = || node.children.iter().filter(|c| c.kind == NodeKind::Dir);
        let candidate =
            dirs().any(|c| c.size >= MIN_SIZE && KINDS.iter().any(|k| k.named(&c.name)));
        // Marker files are small, so the tree does not know them by name.
        let files = if candidate || dirs().any(|c| c.name.eq_ignore_ascii_case(".git")) {
            Files::of(&self.real(names))
        } else {
            Files::default()
        };
        let locked = locked || (files.is_locked_project() && !self.is_base(&self.real(names)));
        for child in dirs() {
            names.push(child.name.clone());
            let kind = KINDS
                .iter()
                .find(|k| k.named(&child.name) && (k.marked)(&files));
            match kind {
                Some(kind) if !kind.needs_lock || locked => {
                    let inner = Files::of(&self.real(names));
                    if (kind.looks_right)(&inner) {
                        let project = names.iter().rev().nth(1);
                        let title = match project {
                            Some(project) => format!("{}, {project}", kind.title),
                            None => kind.title.to_owned(),
                        };
                        self.offer(names.clone(), child, Level::Rebuildable, title, kind.reason);
                    }
                }
                // Tools and extensions live in folders with a leading dot.
                _ if child.name.starts_with('.') => {}
                _ if child.name.eq_ignore_ascii_case("node_modules") => {}
                _ => self.visit(child, names, locked, skip),
            }
            names.pop();
        }
    }
}

struct Kind {
    names: &'static [&'static str],
    marked: fn(&Files) -> bool,
    /// Also ask for a lock file or a repository, because published packages
    /// and installed programs have the marker as well.
    needs_lock: bool,
    /// A last look into the folder itself.
    looks_right: fn(&Files) -> bool,
    title: &'static str,
    reason: &'static str,
}

impl Kind {
    fn named(&self, name: &str) -> bool {
        self.names.iter().any(|n| name.eq_ignore_ascii_case(n))
    }
}

const KINDS: [Kind; 7] = [
    Kind {
        names: &["bin", "obj"],
        marked: |f| f.any_ends_with(&[".csproj", ".fsproj", ".vbproj"]),
        needs_lock: false,
        looks_right: |_| true,
        title: "bin và obj của .NET",
        reason: "dotnet build tạo lại",
    },
    Kind {
        names: &["node_modules"],
        marked: |f| f.has(&["package.json"]),
        needs_lock: true,
        looks_right: |_| true,
        title: "node_modules",
        reason: "npm, yarn hoặc pnpm install tải lại",
    },
    Kind {
        names: &["target"],
        marked: |f| f.has(&["cargo.toml"]),
        needs_lock: false,
        looks_right: |_| true,
        title: "target của Rust",
        reason: "cargo build tạo lại, có thể mất nhiều phút",
    },
    Kind {
        names: &["target"],
        marked: |f| f.has(&["pom.xml"]),
        needs_lock: false,
        looks_right: |_| true,
        title: "target của Maven",
        reason: "mvn package tạo lại",
    },
    Kind {
        names: &["build", ".gradle"],
        marked: |f| f.has(&["build.gradle", "build.gradle.kts"]),
        needs_lock: false,
        looks_right: |_| true,
        title: "Thư mục build của Gradle",
        reason: "Gradle tạo lại khi build",
    },
    Kind {
        names: &[".venv", "venv"],
        marked: |f| f.has(&["pyproject.toml", "requirements.txt"]),
        needs_lock: false,
        // docs.python.org/3/library/venv.html
        looks_right: |f| f.has(&["pyvenv.cfg"]),
        title: "Môi trường ảo Python",
        reason: "Tạo lại rồi cài lại các gói",
    },
    Kind {
        names: &[".next", ".turbo", ".nuxt"],
        marked: |f| f.has(&["package.json"]),
        needs_lock: false,
        looks_right: |_| true,
        title: "Cache build web",
        reason: "Lần build sau tạo lại",
    },
];

/// Names directly inside one folder, in lower case.
#[derive(Default)]
struct Files {
    names: Vec<String>,
    repository: bool,
}

impl Files {
    /// Empty when the folder cannot be read: then nothing is offered.
    fn of(folder: &Path) -> Self {
        let mut files = Self::default();
        let Ok(folder) = platform::canonical(folder) else {
            return files;
        };
        let listed = Lister::for_path(&folder).list(&folder, |entry| {
            let name = entry.name.to_string_lossy().to_lowercase();
            if name == ".git" {
                files.repository = true;
            }
            if entry.kind == EntryKind::File {
                files.names.push(name);
            }
            ControlFlow::Continue(())
        });
        if listed.is_err() {
            return Self::default();
        }
        files
    }

    fn has(&self, wanted: &[&str]) -> bool {
        self.names
            .iter()
            .any(|name| wanted.contains(&name.as_str()))
    }

    fn any_ends_with(&self, wanted: &[&str]) -> bool {
        self.names
            .iter()
            .any(|name| wanted.iter().any(|end| name.ends_with(end)))
    }

    /// Someone works here: a repository, or the lock file of a package manager.
    /// Neither comes with a published package.
    fn is_locked_project(&self) -> bool {
        self.repository
            || self.has(&[
                "package-lock.json",
                "yarn.lock",
                "pnpm-lock.yaml",
                "bun.lock",
                "bun.lockb",
            ])
    }
}

pub(super) fn starts_with(path: &Path, base: &Path) -> bool {
    let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    lower(path).starts_with(lower(base))
}

#[cfg(test)]
mod tests;
