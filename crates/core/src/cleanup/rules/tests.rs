use super::*;
use crate::cleanup::tests::{Home, age};

const MIB: u64 = 1024 * 1024;

/// A tree of folders (or files, with a leading `=`) of the given size, under
/// the profile. Only the tree has them; put on disk what a rule looks for.
fn tree(home: &Home, entries: &[(&str, u64)]) -> Node {
    let mut root = Node::dir(String::new(), Vec::new());
    for &(path, mib) in entries {
        let (path, is_file) = match path.strip_prefix('=') {
            Some(path) => (path, true),
            None => (path, false),
        };
        insert(&mut root, path, is_file, mib * MIB);
    }
    root.name = home.folders.profile.to_str().unwrap().to_owned();
    total(root)
}

fn insert(node: &mut Node, path: &str, is_file: bool, size: u64) {
    let (name, rest) = path.split_once('\\').unwrap_or((path, ""));
    if rest.is_empty() && is_file {
        node.children.push(Node::file(name.into(), size));
        return;
    }
    let at = node.children.iter().position(|c| c.name == name);
    let at = at.unwrap_or_else(|| {
        node.children.push(Node::dir(name.into(), Vec::new()));
        node.children.len() - 1
    });
    if rest.is_empty() {
        node.children[at].children.push(Node::other(1, size));
    } else {
        insert(&mut node.children[at], rest, is_file, size);
    }
}

fn total(node: Node) -> Node {
    if node.kind != NodeKind::Dir {
        return node;
    }
    Node::dir(node.name, node.children.into_iter().map(total).collect())
}

fn no_env(_: &str) -> Option<OsString> {
    None
}

/// "level path" of everything offered.
fn offers_with(home: &Home, entries: &[(&str, u64)], env: Env<'_>) -> Vec<String> {
    let tree = tree(home, entries);
    let root = tree.name.clone();
    let now = SystemTime::now();
    let advice = advise(
        Arc::new(home.guard()),
        &home.folders,
        env,
        &root,
        &tree,
        now,
    );
    let mut list: Vec<String> = advice
        .suggestions
        .iter()
        .map(|s| {
            assert!(s.reason.chars().count() < 60, "{}", s.reason);
            assert_eq!(advice.suggestion(&s.names), Some(s));
            format!("{:?} {}", s.level, s.names.join("\\"))
        })
        .collect();
    list.sort();
    list
}

fn offers(home: &Home, entries: &[(&str, u64)]) -> Vec<String> {
    offers_with(home, entries, &no_env)
}

#[test]
fn every_fixed_folder_and_a_near_miss() {
    let cases = [
        ("Safe", r"AppData\Local\CrashDumps"),
        ("Safe", r"AppData\Local\D3DSCache"),
        ("Safe", r"AppData\Local\NVIDIA\DXCache"),
        ("Safe", r"AppData\Local\NVIDIA\GLCache"),
        ("Rebuildable", r".nuget\packages"),
        ("Rebuildable", r"AppData\Local\npm-cache"),
        ("Rebuildable", r"AppData\Local\pnpm\store"),
        ("Rebuildable", r"AppData\Local\pnpm-cache"),
        ("Rebuildable", r"AppData\Local\Yarn\Cache"),
        ("Rebuildable", r"AppData\Local\pip\Cache"),
        ("Rebuildable", r"AppData\Local\uv\cache"),
        ("Rebuildable", r".cargo\registry"),
        ("Rebuildable", r".gradle\caches"),
        ("Rebuildable", r".m2\repository"),
        ("Rebuildable", r"go\pkg\mod"),
        ("Rebuildable", r"AppData\Local\go-build"),
        ("Rebuildable", r"AppData\Local\ms-playwright\chromium-1255"),
        ("Review", r"AppData\Local\Docker\wsl"),
        ("Review", r".ollama\models"),
        ("Review", r".lmstudio\models"),
        ("Review", r".cache\lm-studio\models"),
        ("Review", r".cache\huggingface\hub"),
        ("Review", r".android\avd"),
        (
            "Review",
            r"AppData\Roaming\Apple Computer\MobileSync\Backup",
        ),
        ("Review", r"Apple\MobileSync\Backup"),
    ];
    let home = Home::new();
    for (level, path) in cases {
        assert_eq!(offers(&home, &[(path, 20)]), [format!("{level} {path}")]);
        assert!(offers(&home, &[(path, 9)]).is_empty(), "small {path}");
        // The spelling on disk may differ in case.
        let upper = path.to_uppercase();
        assert_eq!(offers(&home, &[(&upper, 20)]).len(), 1, "{upper}");
        for near in [format!("{path}x"), format!("other\\{path}")] {
            assert!(offers(&home, &[(&near, 20)]).is_empty(), "{near}");
        }
        // A file of that name is something else.
        assert!(offers(&home, &[(&format!("={path}"), 20)]).is_empty());
    }
}

#[test]
fn logins_next_to_a_cache_are_left_out() {
    let home = Home::new();
    let list = [
        (r"AppData\Local\ms-playwright\daemon", 50),
        (r"AppData\Local\ms-playwright\mcp-chrome-profile", 50),
        (r"=.cache\huggingface\token", 50),
        (r".cache\huggingface\xet", 50),
        (r".cargo\bin", 50),
        (r".gradle\wrapper", 50),
        (r".ollama\logs", 50),
    ];
    assert!(offers(&home, &list).is_empty());
}

#[test]
fn downloads_only_right_inside_and_only_some_kinds() {
    let home = Home::new();
    for kind in ["exe", "msi", "msix", "iso", "zip", "7z", "RAR"] {
        let path = format!(r"Downloads\tệp.{kind}");
        let entries = [(&*format!("={path}"), 20)];
        assert_eq!(offers(&home, &entries), [format!("Review {path}")]);
    }
    let others = [
        (r"=Downloads\luận văn.docx", 20),
        (r"=Downloads\zip", 20),
        (r"=Downloads\sub\a.zip", 20),
        (r"Downloads\folder.zip", 20),
        (r"=Documents\a.zip", 20),
    ];
    assert!(offers(&home, &others).is_empty());
}

#[test]
fn moved_caches() {
    let home = Home::new();
    let profile = home.folders.profile.clone();
    let env = |name: &str| match name {
        "CARGO_HOME" => Some(profile.join(r"tools\cargo").into()),
        "PNPM_HOME" => Some(profile.join(r"tools\pnpm").into()),
        "NUGET_PACKAGES" => Some(profile.join(r"tools\nuget").into()),
        // Set, but to where it is anyway.
        "GOCACHE" => Some(profile.join(r"AppData\Local\go-build").into()),
        "PIP_CACHE_DIR" => Some("relative".into()),
        "UV_CACHE_DIR" => Some("".into()),
        _ => None,
    };
    let entries = [
        (r"tools\cargo\registry", 20),
        (r"tools\cargo\bin", 20),
        (r"tools\pnpm\store", 20),
        (r"tools\nuget", 20),
        (r"AppData\Local\go-build", 20),
        (r"AppData\Local\pip\Cache", 20),
    ];
    let expected = [
        r"Rebuildable AppData\Local\go-build",
        r"Rebuildable AppData\Local\pip\Cache",
        r"Rebuildable tools\cargo\registry",
        r"Rebuildable tools\pnpm\store",
        // The variable names the whole folder, so be careful.
        r"Review tools\nuget",
    ];
    assert_eq!(offers_with(&home, &entries, &env), expected);
    // Pointed at something precious by mistake.
    let env = |name: &str| (name == "NUGET_PACKAGES").then(|| profile.join("Documents").into());
    assert!(offers_with(&home, &[("Documents", 20)], &env).is_empty());
}

#[test]
fn temp_by_age() {
    let home = Home::new();
    let temp = r"Users\minh\AppData\Local\Temp";
    for (name, hours) in [("old", 30), ("recent", 1), ("mixed", 30)] {
        let file = home.file(&format!(r"{temp}\{name}\1.bin"));
        if name == "mixed" {
            home.file(&format!(r"{temp}\{name}\2.bin"));
        }
        age(&file, hours);
        age(file.parent().unwrap(), hours);
    }
    let entries = [
        (r"AppData\Local\Temp\old", 20),
        (r"AppData\Local\Temp\recent", 20),
        (r"AppData\Local\Temp\mixed", 20),
        (r"AppData\Local\Temp\vanished", 20),
    ];
    assert_eq!(offers(&home, &entries), [r"Safe AppData\Local\Temp\old"]);
}

#[test]
fn projects_need_their_marker() {
    let cases = [
        ("bin", "web.csproj", None),
        ("obj", "web.fsproj", None),
        ("obj", "web.VBPROJ", None),
        ("node_modules", "package.json", Some("package-lock.json")),
        ("node_modules", "package.json", Some("pnpm-lock.yaml")),
        ("target", "Cargo.toml", None),
        ("target", "pom.xml", None),
        ("build", "build.gradle", None),
        ("build", "build.gradle.kts", None),
        (".gradle", "build.gradle", None),
        (".venv", "requirements.txt", Some(r".venv\pyvenv.cfg")),
        ("venv", "pyproject.toml", Some(r"venv\pyvenv.cfg")),
        (".next", "package.json", None),
        (".turbo", "package.json", None),
        (".nuxt", "package.json", None),
    ];
    for (folder, marker, second) in cases {
        let home = Home::new();
        let path = format!(r"source\web\{folder}");
        let entries = [(&*path, 20), (r"source\web\src", 20)];
        assert!(offers(&home, &entries).is_empty(), "{folder} alone");
        if let Some(second) = second {
            home.file(&format!(r"Users\minh\source\web\{second}"));
            assert!(offers(&home, &entries).is_empty(), "{folder} {second}");
        }
        home.file(&format!(r"Users\minh\source\web\{marker}"));
        assert_eq!(offers(&home, &entries), [format!("Rebuildable {path}")]);
    }
}

#[test]
fn installed_programs_keep_their_modules() {
    let home = Home::new();
    let modules = [
        r"AppData\Local\Programs\Editor\resources\app",
        r"AppData\Roaming\npm",
        r".vscode\extensions\some.thing",
        r"portable\Editor\resources\app",
    ];
    for path in modules {
        home.file(&format!(r"Users\minh\{path}\package.json"));
        let entries = [(&*format!(r"{path}\node_modules"), 90)];
        assert!(offers(&home, &entries).is_empty(), "{path}");
    }
    // Even after `npm install` was run in the profile by accident.
    home.file(r"Users\minh\package-lock.json");
    home.file(r"Users\minh\.git\HEAD");
    let entries = [(r"portable\Editor\resources\app\node_modules", 90)];
    assert!(offers(&home, &entries).is_empty());
}

#[test]
fn a_repository_covers_the_packages_in_it() {
    let home = Home::new();
    home.file(r"Users\minh\source\mono\.git\HEAD");
    home.file(r"Users\minh\source\mono\packages\ui\package.json");
    let entries = [
        (r"source\mono\.git", 1),
        (r"source\mono\packages\ui\node_modules", 50),
        // Nothing more is looked for in what is offered already.
        (r"source\mono\packages\ui\node_modules\x\node_modules", 50),
    ];
    let expected = [r"Rebuildable source\mono\packages\ui\node_modules"];
    assert_eq!(offers(&home, &entries), expected);
}

#[test]
fn protection_beats_rules() {
    let home = Home::new();
    home.file(r"Users\minh\source\web\package.json");
    home.file(r"Users\minh\source\web\yarn.lock");
    let entries = [
        (r"source\web\node_modules\x\EBWebView", 50),
        (r"AppData\Local\npm-cache\app\Local Storage", 50),
    ];
    assert!(offers(&home, &entries).is_empty());
}

#[test]
fn totals_per_level() {
    let home = Home::new();
    let entries = [
        (r"AppData\Local\CrashDumps", 20),
        (r"AppData\Local\D3DSCache", 30),
        (r".ollama\models", 40),
    ];
    let tree = tree(&home, &entries);
    let now = SystemTime::now();
    let guard = Arc::new(home.guard());
    let mut advice = advise(guard, &home.folders, &no_env, &tree.name, &tree, now);
    let totals = Level::ALL.map(|level| advice.total(level) / MIB);
    assert_eq!(totals, [50, 0, 40]);
    let first = &advice.suggestions[0];
    assert_eq!(first.names, ["AppData", "Local", "D3DSCache"]);
    assert_eq!(first.item.path, home.folders.local.join("D3DSCache"));
    // The graphics driver always has some of it open, but not of the dumps.
    assert!(first.item.piecemeal && !advice.suggestions[1].item.piecemeal);

    // What was moved is not offered again, and counts no more.
    let names = |path: &str| path.split('\\').map(str::to_owned).collect::<Vec<_>>();
    advice.forget(&names(r"AppData\Local\D3DSCache"), 30 * MIB);
    advice.forget(&names(r".ollama\models\blobs"), 15 * MIB);
    advice.forget(&names(r"AppData\Local\CrashDumps\x"), 15 * MIB);
    let totals = Level::ALL.map(|level| advice.total(level) / MIB);
    assert_eq!(totals, [0, 0, 25]);
}

#[test]
fn protected_things_are_listed() {
    let home = Home::new();
    home.file(r"Users\minh\AppData\Local\Google\Chrome\x");
    let entries = [
        (r"AppData\Local\Google\Chrome\User Data", 50),
        (r"AppData\Local\Google\Other", 50),
        (r"AppData\Roaming\Chat\Local Storage", 20),
        (r"=AppData\Local\wsl\{1}\ext4.vhdx", 90),
        (r".ssh", 1),
        (r"Documents\a", 30),
    ];
    let tree = tree(&home, &entries);
    let now = SystemTime::now();
    let guard = Arc::new(home.guard());
    let advice = advise(guard, &home.folders, &no_env, &tree.name, &tree, now);
    let kept: Vec<_> = advice
        .kept
        .iter()
        .map(|k| (k.names.join("\\"), k.why))
        .collect();
    let expected = [
        (r"AppData\Local\wsl\{1}\ext4.vhdx".to_owned(), Why::Wsl),
        (r"AppData\Local\Google\Chrome".to_owned(), Why::Browser),
        (r"AppData\Roaming\Chat".to_owned(), Why::WebData),
    ];
    assert_eq!(kept, expected);
    let google = advice.shield(&["AppData", "Local", "Google"]).unwrap();
    assert!(google.inside && google.why == Why::Browser);
    assert!(
        advice
            .shield(&["AppData", "Local", "Google", "Other"])
            .is_none()
    );
}
