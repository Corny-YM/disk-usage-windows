use std::fs;
use std::process::Command;

use super::*;
use crate::cleanup::tests::Home;

const LOCAL: &str = r"Users\minh\AppData\Local";
const ROAMING: &str = r"Users\minh\AppData\Roaming";

#[track_caller]
fn assert_guarded(home: &Home, folder: &str, why: Why) {
    home.file(&format!(r"{folder}\deep\file.bin"));
    for path in [
        folder,
        &format!(r"{folder}\deep"),
        &format!(r"{folder}\deep\file.bin"),
    ] {
        let expected = Shield { why, inside: false };
        assert_eq!(home.why(path), Some(expected), "{path}");
    }
}

#[test]
fn itself_what_is_inside_and_what_holds_it() {
    let cases = [
        (format!(r"{LOCAL}\Google\Chrome"), Why::Browser),
        (format!(r"{LOCAL}\Microsoft\Edge"), Why::Browser),
        (format!(r"{LOCAL}\BraveSoftware"), Why::Browser),
        (format!(r"{LOCAL}\Vivaldi"), Why::Browser),
        (format!(r"{LOCAL}\Chromium"), Why::Browser),
        (format!(r"{LOCAL}\CocCoc"), Why::Browser),
        (format!(r"{LOCAL}\Opera Software"), Why::Browser),
        (format!(r"{LOCAL}\Mozilla"), Why::Browser),
        (format!(r"{ROAMING}\Opera Software"), Why::Browser),
        (format!(r"{ROAMING}\Mozilla"), Why::Browser),
        (r"Users\minh\.ssh".into(), Why::Secrets),
        (r"Users\minh\.gnupg".into(), Why::Secrets),
        (r"Users\minh\.aws".into(), Why::Secrets),
        (r"Users\minh\.azure".into(), Why::Secrets),
        (r"Users\minh\.kube".into(), Why::Secrets),
        (r"Users\minh\.docker".into(), Why::Secrets),
        (r"Users\minh\.config\gcloud".into(), Why::Secrets),
        (format!(r"{ROAMING}\Microsoft\Credentials"), Why::Secrets),
        (format!(r"{ROAMING}\Microsoft\Protect"), Why::Secrets),
        (format!(r"{LOCAL}\Microsoft\Credentials"), Why::Secrets),
        (format!(r"{LOCAL}\Microsoft\Vault"), Why::Secrets),
        (format!(r"{LOCAL}\Microsoft\Windows"), Why::WindowsProfile),
        (format!(r"{LOCAL}\DiskUsage"), Why::OwnData),
        ("own-data".into(), Why::OwnData),
        ("Windows".into(), Why::System),
        ("Program Files".into(), Why::System),
        (r"Users\lan".into(), Why::OtherUser),
        (
            format!(r"{LOCAL}\Packages\Some.App\LocalState\EBWebView"),
            Why::WebData,
        ),
    ];
    for (folder, why) in cases {
        // Alone each time, so that the reason above is the one expected.
        let home = Home::new();
        assert_guarded(&home, &folder, why);
        let above = Path::new(&folder).parent().unwrap().to_str().unwrap();
        let is_root = home.guard().is_root(&names(&home.top.join(above)));
        if !is_root {
            let expected = Shield { why, inside: true };
            assert_eq!(home.why(above), Some(expected), "above {folder}");
        }
        // A name that only starts the same is something else.
        if why != Why::OtherUser {
            home.file(&format!("{folder}d\\file.bin"));
            assert_eq!(home.why(&format!("{folder}d")), None, "{folder}d");
        }
    }
}

#[test]
fn roots_are_kept_but_what_is_in_them_is_not() {
    let home = Home::new();
    let root = Some(Shield {
        why: Why::Root,
        inside: false,
    });
    for path in [
        r"Users\minh",
        r"Users\minh\AppData",
        LOCAL,
        ROAMING,
        r"Users\minh\AppData\LocalLow",
        r"Users\minh\Downloads",
        r"Users\minh\Desktop",
        r"Users\minh\Documents",
        r"Users\minh\Pictures",
        "Users",
    ] {
        let shield = home.why(path);
        // AppData and above also hold LocalLow and the rest.
        assert!(
            shield == root || shield.is_some_and(|s| s.inside),
            "{path} {shield:?}"
        );
    }
    home.file(r"Users\minh\Downloads\setup.exe");
    assert_eq!(home.why(r"Users\minh\Downloads\setup.exe"), None);
    home.file(r"Users\minh\AppData\Local\Some App\cache.bin");
    assert_eq!(home.why(r"Users\minh\AppData\Local\Some App"), None);
}

#[test]
fn files_that_lock_the_folders_above_them() {
    for (path, why) in [
        (r"Packages\Ubuntu\LocalState\ext4.vhdx", Why::Wsl),
        (r"wsl\{1234}\ext4.vhdx", Why::Wsl),
        (r"Zen\Profiles\ab.default\cookies.sqlite", Why::Browser),
        (r"Zen\Profiles\ab.default\key4.db", Why::Browser),
        (r"Copy\NTUSER.DAT", Why::WindowsProfile),
        (r"Copy\ntuser.dat.LOG1", Why::WindowsProfile),
    ] {
        let home = Home::new();
        let file = format!(r"{LOCAL}\{path}");
        home.file(&file);
        let itself = Shield { why, inside: false };
        assert_eq!(home.why(&file), Some(itself), "{path}");
        let top = Path::new(path).components().next().unwrap().as_os_str();
        let top = format!(r"{LOCAL}\{}", top.to_str().unwrap());
        let holds = Shield { why, inside: true };
        assert_eq!(home.why(&top), Some(holds), "{top}");
    }
    // Docker's own disk is offered with a warning instead.
    let home = Home::new();
    home.file(&format!(r"{LOCAL}\Docker\wsl\data\ext4.vhdx"));
    assert_eq!(home.why(&format!(r"{LOCAL}\Docker\wsl")), None);
}

#[test]
fn chromium_profiles_wherever_they_are() {
    for mark in [r"Local Storage\leveldb\1.ldb", r"Network\Cookies"] {
        let home = Home::new();
        home.file(&format!(r"{ROAMING}\Chat\{mark}"));
        home.file(&format!(r"{ROAMING}\Chat\Cache\deep\1.bin"));
        let web = |inside| {
            Some(Shield {
                why: Why::WebData,
                inside,
            })
        };
        let chat = format!(r"{ROAMING}\Chat");
        assert!(home.why(&chat).is_some_and(|s| s.why == Why::WebData));
        assert_eq!(
            home.why(&format!(r"{chat}\Cache\deep\1.bin")),
            web(false),
            "{mark}"
        );
        home.file(r"backup\old\readme.txt");
        assert_eq!(home.why("backup"), None);
        home.file(&format!(r"backup\old\{mark}"));
        assert_eq!(home.why("backup"), web(true), "{mark}");
    }
    // Stray, right in the folder of all apps: it must not lock everything.
    let home = Home::new();
    home.file(&format!(r"{LOCAL}\Local Storage\1.ldb"));
    home.file(&format!(r"{LOCAL}\Some App\1.bin"));
    assert_eq!(home.why(&format!(r"{LOCAL}\Some App")), None);
}

#[test]
fn other_spellings_and_detours() {
    let home = Home::new();
    let chrome = format!(r"{LOCAL}\Google\Chrome");
    home.file(&format!(r"{chrome}\User Data\1.bin"));
    let browser = Some(Shield {
        why: Why::Browser,
        inside: false,
    });
    assert_eq!(home.why(&chrome.to_uppercase()), browser);
    assert_eq!(
        home.why(&format!(r"{LOCAL}\Google\.\Chrome\..\Chrome")),
        browser
    );
    assert_eq!(home.why(&chrome.replace('\\', "/")), browser);

    // Through a junction, and the junction itself.
    let link = home.top.join("link");
    let status = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([&link, &home.folders.local.join("Google")])
        .output()
        .unwrap();
    assert!(status.status.success());
    assert_eq!(home.why(r"link\Chrome"), browser);
    assert_eq!(home.why("link").unwrap().why, Why::Link);
    // A folder that only holds a link is fine: the target stays.
    let holder = home.top.join("holder");
    fs::create_dir(&holder).unwrap();
    fs::rename(&link, holder.join("link")).unwrap();
    assert_eq!(home.why("holder"), None);

    // The 8.3 name, when this drive makes them.
    let long = home.folders.local.join(r"Microsoft\Windows");
    fs::create_dir_all(&long).unwrap();
    let line = format!(
        "for %I in (\"{}\") do @echo %~sI",
        home.folders.local.join("Microsoft").display()
    );
    let out = Command::new("cmd").args(["/c", &line]).output().unwrap();
    let short = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if short.contains('~') {
        let guard = home.guard();
        assert!(guard.check(&Path::new(&short).join("Windows")).is_err());
    }
}

#[test]
fn a_protected_folder_moved_by_a_junction_is_guarded_at_both_ends() {
    let home = Home::new();
    home.file(r"elsewhere\Mozilla\Firefox\1.bin");
    let status = Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([
            &home.folders.roaming.join("Mozilla"),
            &home.top.join(r"elsewhere\Mozilla"),
        ])
        .output()
        .unwrap();
    assert!(status.status.success());
    assert_eq!(
        home.why(r"elsewhere\Mozilla\Firefox").unwrap().why,
        Why::Browser
    );
    assert_eq!(home.why("elsewhere").unwrap().why, Why::Browser);
    assert!(home.why(&format!(r"{ROAMING}\Mozilla")).is_some());
}

#[test]
fn drives_and_system_folders_of_this_computer() {
    let home = Home::new();
    let guard = home.guard();
    let blocked = |path: &str| match guard.check(Path::new(path)) {
        Err(Refusal::Protected(shield)) => shield.why,
        other => panic!("{path}: {other:?}"),
    };
    let system = std::env::var("SystemDrive").unwrap();
    assert_eq!(blocked(&format!(r"{system}\")), Why::Root);
    assert_eq!(blocked(&format!(r"{system}\Windows")), Why::System);
    assert_eq!(blocked(&format!(r"{system}\Windows\System32")), Why::System);
    assert_eq!(blocked(&format!(r"{system}\Program Files")), Why::System);
    for name in SYSTEM {
        let shield = guard.by_name(&["d:".into(), name.into(), "x".into()]);
        assert_eq!(shield.unwrap().why, Why::System);
        assert!(
            guard
                .by_name(&["d:".into(), "x".into(), name.into()])
                .is_none()
        );
    }
}

#[test]
fn what_is_gone_or_unreadable() {
    let home = Home::new();
    let guard = home.guard();
    assert_eq!(guard.check(&home.top.join("nothing")), Err(Refusal::Gone));
    // Nobody may list this one; whatever is in there stays.
    let locked = home.top.join(r"mine\locked");
    fs::create_dir_all(&locked).unwrap();
    let user = std::env::var("USERNAME").unwrap();
    let icacls = |rule: &[&str]| {
        let out = Command::new("icacls")
            .arg(&locked)
            .args(rule)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
    };
    icacls(&["/deny", &format!("{user}:(RD)")]);
    let answer = home.why("mine");
    icacls(&["/remove:d", &user]);
    assert_eq!(answer.unwrap().why, Why::Unreadable);
}

#[test]
fn the_tree_tells_the_same_without_the_disk() {
    let home = Home::new();
    home.file(&format!(r"{LOCAL}\Packages\Ubuntu\LocalState\big.bin"));
    fs::create_dir_all(home.folders.local.join(r"Google\Chrome")).unwrap();
    let guard = home.guard();
    let dir = |name: &str, children| Node::dir(name.into(), children);
    let file = |name: &str| Node::file(name.into(), 5 << 20);
    let root = home.folders.profile.to_str().unwrap();
    let packages = dir(
        "Packages",
        vec![dir(
            "Ubuntu",
            vec![dir("LocalState", vec![file("ext4.vhdx"), file("a")])],
        )],
    );
    let chat = dir(
        "Chat",
        vec![dir("Local Storage", vec![]), dir("Cache", vec![file("b")])],
    );
    let google = dir("Google", vec![dir("Chrome", vec![file("c")])]);
    let tree = dir(
        root,
        vec![dir(
            "AppData",
            vec![
                dir("Local", vec![packages, google, dir("npm-cache", vec![])]),
                dir("Roaming", vec![chat]),
            ],
        )],
    );
    let survey = guard.survey(root, &tree);
    let text = |path: &str| {
        let names: Vec<&str> = path.split('/').collect();
        guard.shield(&survey, &names).map(|s| s.to_string())
    };
    let text = |path: &str| text(path).unwrap_or_default();
    assert_eq!(text("AppData/Local/Packages"), "Có ổ ảo WSL");
    assert_eq!(
        text("AppData/Local/Packages/Ubuntu/LocalState/ext4.vhdx"),
        "Ổ ảo WSL"
    );
    assert_eq!(text("AppData/Local/Packages/Ubuntu/LocalState/a"), "");
    assert_eq!(text("AppData/Local/Google"), "Có dữ liệu trình duyệt");
    assert_eq!(text("AppData/Local/GOOGLE/Chrome"), "Dữ liệu trình duyệt");
    assert_eq!(
        text("AppData/Roaming/Chat"),
        "Dữ liệu đăng nhập của ứng dụng"
    );
    assert_eq!(
        text("AppData/Roaming/Chat/Cache/b"),
        "Dữ liệu đăng nhập của ứng dụng"
    );
    assert_eq!(text("AppData/Local/npm-cache"), "");
    assert_eq!(text("AppData/Local"), "Thư mục gốc");
}
