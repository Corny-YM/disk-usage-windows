//! Drives the whole window with the keyboard, over temporary folders.

use std::fs::{self, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use diskusage_core::cleanup::RecycleError;
use diskusage_core::platform::{self, BinContents};
use diskusage_core::settings::{self, Schedule, Settings};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    App, AppContext, Bounds, Entity, TestAppContext, Window, WindowHandle, point, px, size,
};
use tempfile::TempDir;

use crate::app::{DiskUsage, Registrar, Screen};
use crate::cleaning::{Ability, Stage};
use crate::dev::folders_of;
use crate::emptying::{Bin, Emptying};
use crate::ui::HEARD;
use crate::{is_reachable, shell, theme};

struct Bench<'a> {
    /// Every schedule Windows was asked to follow.
    told: Arc<Mutex<Vec<Schedule>>>,
    /// `data` is the app's own folder, `place` the one it scans.
    tmp: TempDir,
    window: WindowHandle<Root>,
    app: Entity<DiskUsage>,
    cx: &'a mut TestAppContext,
}

const MIB: usize = 1024 * 1024;

/// A place with `big/deep/two.bin` (2 MiB), `big/three.bin` (3) and
/// `small/four.bin` (1).
fn files() -> TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let place = tmp.path().join("place");
    fs::create_dir_all(place.join("big/deep")).unwrap();
    fs::create_dir_all(place.join("small")).unwrap();
    fs::write(place.join("big/deep/two.bin"), vec![1; 2 * MIB]).unwrap();
    fs::write(place.join("big/three.bin"), vec![1; 3 * MIB]).unwrap();
    fs::write(place.join("small/four.bin"), vec![1; MIB]).unwrap();
    tmp
}

fn root_of(path: &Path) -> String {
    let path = platform::canonical(path).unwrap();
    platform::plain(&path).to_str().unwrap().to_owned()
}

fn open(tmp: TempDir, places: Vec<String>, cx: &mut TestAppContext) -> Bench<'_> {
    // The user is made up too: their profile is the place. Spelled as Windows
    // spells profiles: the Temp folder may come as `C:\Users\RUNNER~1\…`.
    let folders = folders_of(&PathBuf::from(root_of(tmp.path())).join("place"));
    let data = tmp.path().join("data");
    if !places.is_empty() {
        let settings = Settings {
            places,
            ..Settings::default()
        };
        settings::save(&data, &settings).unwrap();
    }
    cx.update(|cx| {
        gpui_kit::init(cx);
        theme::follow_system(None, cx);
        shell::bind_keys(cx);
    });
    // Remembers what it is told instead of telling Windows.
    let told = Arc::new(Mutex::new(Vec::new()));
    let teller = told.clone();
    let scheduler: Registrar = Arc::new(move |schedule: &Schedule| {
        teller.lock().unwrap().push(schedule.clone());
        if schedule.hours.contains(&23) {
            anyhow::bail!("không nhận 23 giờ");
        }
        Ok(())
    });
    let mut app = None;
    let window = cx.open_window(size(px(1120.), px(720.)), |window, cx| {
        let view = cx.new(|cx| DiskUsage::new(data, Some(folders), Some(scheduler), window, cx));
        app = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let mut bench = Bench {
        told,
        tmp,
        window,
        app: app.unwrap(),
        cx,
    };
    bench.with(|window, cx| window.render_frame(cx));
    bench
}

/// Already scanned once in this session.
fn scanned(cx: &mut TestAppContext) -> Bench<'_> {
    let tmp = files();
    let place = root_of(&tmp.path().join("place"));
    let mut bench = open(tmp, vec![place], cx);
    bench.press("ctrl-r");
    bench
}

impl Bench<'_> {
    fn with<R>(&mut self, f: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        let window = self.window.into();
        let result = self.cx.update_window(window, |_, window, cx| f(window, cx));
        result.unwrap()
    }

    fn press(&mut self, keys: &str) {
        for key in keys.split(' ') {
            self.with(|window, cx| window.press(key, cx));
            self.cx.run_until_parked();
            self.with(|window, cx| window.render_frame(cx));
        }
    }

    fn read<R>(&mut self, f: impl FnOnce(&DiskUsage) -> R) -> R {
        self.app.read_with(self.cx, |app, _| f(app))
    }

    fn screen(&mut self) -> Screen {
        self.read(|app| app.screen)
    }

    fn selected(&mut self) -> Vec<String> {
        self.read(|app| {
            app.selected_nodes()
                .iter()
                .map(|n| n.name.clone())
                .collect()
        })
    }

    fn path(&mut self) -> String {
        self.read(|app| app.browse.path.join("/"))
    }

    fn shows(&mut self, id: &'static str) -> bool {
        self.with(|window, _| window.try_find(id).is_some())
    }

    fn focused(&mut self, id: &'static str) -> bool {
        HEARD.set(None);
        // Bound to nothing.
        self.press("f12");
        HEARD.take().is_some_and(|heard| heard == id)
    }

    /// Press Tab until `id` has the focus, as a user without a mouse would.
    fn tab_to(&mut self, id: &'static str) {
        for _ in 0..40 {
            if self.focused(id) {
                return;
            }
            self.press("tab");
        }
        panic!("Tab never reaches {id}");
    }
}

#[gpui_kit::test]
fn everything_works_without_a_mouse(cx: &mut TestAppContext) {
    let mut b = scanned(cx);
    assert_eq!(b.screen(), Screen::Drive);
    assert_eq!(
        b.read(|app| app.place().unwrap().overview.as_ref().unwrap().tree.files),
        3
    );

    // Straight into the list, without any Tab.
    b.press("ctrl-2 down");
    assert_eq!(b.selected(), ["big"]);
    b.press("shift-down");
    assert_eq!(b.selected(), ["big", "small"]);
    b.press("up enter down");
    assert_eq!(
        (b.path(), b.selected()),
        ("big".into(), vec!["three.bin".into()])
    );
    b.press("end enter");
    assert_eq!(b.path(), "big/deep");
    // Up lands on the folder just left.
    b.press("alt-up");
    assert_eq!(
        (b.path(), b.selected()),
        ("big".into(), vec!["deep".into()])
    );
    b.press("backspace backspace");
    assert_eq!(b.path(), "");
    b.press("ctrl-a");
    assert_eq!(b.selected().len(), 2);
    b.press("escape");
    assert!(b.selected().is_empty());
    assert!(!b.shows("clear"));

    // Buttons, and back to the list when one disappears with its bar.
    b.press("down");
    b.tab_to("clear");
    b.press("enter down");
    assert_eq!(b.selected(), ["big"]);

    // Crumbs and the up button.
    b.press("enter");
    b.tab_to("up");
    b.press("space");
    assert_eq!(b.path(), "");

    b.press("ctrl-3");
    assert_eq!(b.screen(), Screen::Changes);
    b.tab_to("scan-here");
    b.press("enter");
    // The second scan gives something to compare with.
    assert_eq!(b.screen(), Screen::Changes);
    b.tab_to("since-Month");
    b.press("enter");
    assert_eq!(
        b.read(|app| app.since),
        diskusage_core::history::Since::Month
    );

    for (id, screen) in [("nav-browse", Screen::Browse), ("nav-drive", Screen::Drive)] {
        b.tab_to(id);
        b.press("enter");
        assert_eq!(b.screen(), screen);
    }
    b.tab_to("legend-0");
    b.press("enter");
    assert_eq!((b.screen(), b.path()), (Screen::Browse, "big".into()));

    b.tab_to("add-place");
    b.press("enter");
    assert_eq!(b.screen(), Screen::Pick);
    b.tab_to("back");
    b.press("enter");
    assert_eq!(b.screen(), Screen::Browse);
    b.press("ctrl-1");
    assert_eq!(b.screen(), Screen::Drive);
}

/// A user with crash dumps and a cache to clean, and a browser to leave alone.
fn user() -> TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let local = tmp.path().join(r"place\AppData\Local");
    for (folder, mib) in [
        ("CrashDumps", 11),
        ("npm-cache", 13),
        (r"Google\Chrome\User Data", 12),
        (r"..\..\source", 2),
    ] {
        let folder = local.join(folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("file.bin"), vec![1; mib * MIB]).unwrap();
    }
    tmp
}

fn scanned_user(cx: &mut TestAppContext) -> (Bench<'_>, PathBuf, Tidy) {
    let tmp = user();
    let place = root_of(&tmp.path().join("place"));
    let tidy = Tidy(place.clone().into());
    let mut bench = open(tmp, vec![place.clone()], cx);
    bench.press("ctrl-r");
    (bench, Path::new(&place).join(r"AppData\Local"), tidy)
}

/// Takes what a test moved out of the Recycle Bin again, and nothing else.
struct Tidy(PathBuf);

impl Drop for Tidy {
    fn drop(&mut self) {
        let mut items = trash::os_limited::list().unwrap_or_default();
        items.retain(|item| item.original_parent.starts_with(&self.0));
        let _ = trash::os_limited::purge_all(items);
    }
}

#[gpui_kit::test]
fn cleaning_without_a_mouse(cx: &mut TestAppContext) {
    let (mut b, local, _tidy) = scanned_user(cx);
    let titles = |app: &DiskUsage| -> Vec<String> {
        let ticked = app.ticked();
        ticked.iter().map(|s| s.title.clone()).collect()
    };
    b.tab_to("invite");
    b.press("enter");
    assert_eq!(b.screen(), Screen::Clean);
    // The safe ones are ticked from the start, nothing else is.
    assert_eq!(b.read(titles), ["Bản ghi lỗi ứng dụng"]);
    b.press("down space");
    assert!(b.read(titles).is_empty() && !b.shows("recycle"));
    b.press("space");
    b.tab_to("tab-rebuildable");
    b.press("enter");
    b.tab_to("tick-all");
    b.press("enter");
    assert_eq!(b.read(titles), ["Bản ghi lỗi ứng dụng", "Cache npm"]);

    b.tab_to("recycle");
    b.press("enter");
    let stage = |app: &DiskUsage| app.dialog.as_ref().map(|d| d.stage.clone());
    assert_eq!(b.read(stage), Some(Stage::Ready));
    // On the harmless button, and Tab stays in the dialog.
    assert!(b.focused("cancel"));
    b.press("tab");
    assert!(b.focused("confirm"));
    b.press("tab");
    assert!(b.focused("cancel"));
    b.press("shift-tab");
    assert!(b.focused("confirm"));
    b.press("ctrl-1");
    assert_eq!(b.screen(), Screen::Clean);
    b.press("escape");
    assert_eq!(b.read(stage), None);
    assert!(local.join("CrashDumps").exists() && local.join("npm-cache").exists());

    b.press("delete tab enter");
    assert_eq!(b.read(stage), Some(Stage::Done));
    b.read(|app| {
        let dialog = app.dialog.as_ref().unwrap();
        assert!(dialog.kept.is_empty(), "{:?}", dialog.kept);
        assert_eq!(dialog.moving().count(), 2);
        let tree = &app.place().unwrap().overview.as_ref().unwrap().tree;
        assert_eq!(tree.size, 14 * MIB as u64);
        assert!(app.ticked().is_empty());
    });
    assert!(!local.join("CrashDumps").exists() && !local.join("npm-cache").exists());
    assert!(local.join(r"Google\Chrome\User Data\file.bin").exists());
    assert!(b.focused("done"));
    b.press("enter");
    assert_eq!(b.read(stage), None);
    // The protected ones are still there to look at, without a box to tick.
    b.tab_to("tab-kept");
    b.press("enter");
    assert_eq!(b.read(|app| app.kept().len()), 1);
    assert!(!b.shows("tick-all"));
}

#[gpui_kit::test]
fn what_is_in_use_can_be_tried_again(cx: &mut TestAppContext) {
    let (mut b, local, _tidy) = scanned_user(cx);
    let dumps = local.join("CrashDumps");
    let open = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(dumps.join("file.bin"))
        .unwrap();
    b.press("ctrl-4 delete tab enter");
    let kept = |app: &DiskUsage| app.dialog.as_ref().unwrap().kept.clone();
    assert!(matches!(b.read(kept)[..], [(0, RecycleError::InUse(_))]));
    assert!(dumps.join("file.bin").exists());
    drop(open);
    b.tab_to("retry-moving");
    b.press("enter");
    assert!(b.read(kept).is_empty());
    assert!(!dumps.exists());
}

#[gpui_kit::test]
fn the_path_opens_and_the_row_ticks(cx: &mut TestAppContext) {
    let (mut b, local, _tidy) = scanned_user(cx);
    b.press("ctrl-4");
    let ticked = |app: &DiskUsage| app.ticked().len();
    assert_eq!(b.read(ticked), 1);
    assert!(b.read(|app| app.ticked()[0].changed.is_some()));
    let click = |b: &mut Bench, id: &'static str, x: f32, y: f32| {
        b.with(|window, cx| {
            let options = gpui_kit::test::ClickOptions::new().with_offset(point(px(x), px(y)));
            window.click_with_options(id, options, cx);
            window.render_frame(cx);
        });
    };
    click(&mut b, "path-0", 10., 8.);
    assert_eq!(b.read(|app| app.opened.clone()), [local.join("CrashDumps")]);
    assert_eq!(b.read(ticked), 1);
    // Right of the text is still the row.
    click(&mut b, "ticks", 420., 36.);
    assert_eq!(b.read(|app| app.opened.len()), 1);
    assert_eq!(b.read(ticked), 0);
}

/// What the made-up Recycle Bin holds. Tests run on threads of their own, and
/// the app reads it from others.
static BIN: Mutex<BinContents> = Mutex::new(BinContents { items: 0, size: 0 });

#[gpui_kit::test]
fn the_bin_is_emptied_only_after_a_yes(cx: &mut TestAppContext) {
    let (mut b, _, _tidy) = scanned_user(cx);
    let holds = || *BIN.lock().unwrap();
    *BIN.lock().unwrap() = BinContents { items: 3, size: 9 };
    b.press("ctrl-4");
    assert!(!b.shows("empty-bin"));
    let app = b.app.clone();
    app.update(b.cx, |app, _| {
        app.bin = Bin {
            read: || Some(*BIN.lock().unwrap()),
            empty: || {
                *BIN.lock().unwrap() = BinContents::default();
                Ok(())
            },
            free: || 0,
        };
    });
    b.press("ctrl-1 ctrl-4");
    b.tab_to("empty-bin");
    b.press("enter");
    let stage = |app: &DiskUsage| app.dialog.as_ref().map(|d| d.stage.clone());
    let ready = Stage::Emptying(Emptying::Ready(holds()));
    assert_eq!(b.read(stage), Some(ready.clone()));
    // The harmless button has the focus.
    assert!(b.focused("cancel"));
    b.press("enter");
    assert_eq!((b.read(stage), holds().items), (None, 3));

    b.tab_to("empty-bin");
    b.press("enter");
    assert_eq!(b.read(stage), Some(ready));
    b.tab_to("empty");
    b.press("enter");
    let Some(Stage::Emptying(Emptying::Done { freed: 9, .. })) = b.read(stage) else {
        panic!("{:?}", b.read(stage));
    };
    assert_eq!(holds().items, 0);
    b.press("escape");
    assert!(b.read(stage).is_none() && !b.shows("empty-bin"));
}

#[gpui_kit::test]
fn what_does_not_fit_is_erased_after_a_second_yes(cx: &mut TestAppContext) {
    let (mut b, local, _tidy) = scanned_user(cx);
    let dumps = local.join("CrashDumps");
    let stage = |app: &DiskUsage| app.dialog.as_ref().map(|d| d.stage.clone());
    // As if the bin were too small.
    let ask = |b: &mut Bench| {
        b.press("ctrl-4 delete");
        assert_eq!(b.read(stage), Some(Stage::Ready));
        assert!(!b.shows("ask-erase"));
        let app = b.app.clone();
        app.update(b.cx, |app, cx| {
            let dialog = app.dialog.as_mut().unwrap();
            dialog.kept.push((0, RecycleError::TooLarge));
            cx.notify();
        });
        b.press("");
        b.tab_to("ask-erase");
        b.press("enter");
        assert_eq!(b.read(stage), Some(Stage::AskErase));
        // Enter twice in a hurry must not delete.
        assert!(b.focused("cancel"));
    };
    ask(&mut b);
    b.press("enter");
    assert!(b.read(stage).is_none() && dumps.exists());

    ask(&mut b);
    b.tab_to("erase");
    b.press("enter");
    assert_eq!(b.read(stage), Some(Stage::Done));
    b.read(|app| {
        let dialog = app.dialog.as_ref().unwrap();
        assert!(dialog.erase && dialog.kept.is_empty(), "{:?}", dialog.kept);
        assert!(app.ticked().is_empty());
    });
    assert!(!dumps.exists() && local.exists());
    assert!(!b.shows("empty-bin"));
}

#[gpui_kit::test]
fn a_cache_in_use_goes_in_part(cx: &mut TestAppContext) {
    let tmp = user();
    let cache = tmp.path().join(r"place\AppData\Local\NVIDIA\DXCache");
    fs::create_dir_all(&cache).unwrap();
    fs::write(cache.join("open.bin"), vec![1; 2 * MIB]).unwrap();
    fs::write(cache.join("closed.bin"), vec![1; 20 * MIB]).unwrap();
    let place = root_of(&tmp.path().join("place"));
    let _tidy = Tidy(place.clone().into());
    let mut b = open(tmp, vec![place], cx);
    b.press("ctrl-r");
    let before = b.read(|app| app.place().unwrap().overview.as_ref().unwrap().tree.size);
    let held = OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(cache.join("open.bin"))
        .unwrap();
    b.press("ctrl-4 delete tab enter");
    b.read(|app| {
        let dialog = app.dialog.as_ref().unwrap();
        assert_eq!(dialog.stage, Stage::Done);
        assert!(dialog.kept.is_empty() && !dialog.can_retry());
        assert_eq!(dialog.partly.len(), 1);
        assert_eq!(dialog.partly[0].1.left, 2 * MIB as u64);
        // The crash dumps went too.
        assert_eq!(dialog.moved_size(), 31 * MIB as u64);
        let tree = &app.place().unwrap().overview.as_ref().unwrap().tree;
        assert_eq!(tree.size, before - 31 * MIB as u64);
        // Too small to offer again.
        assert!(app.ticked().is_empty());
    });
    assert!(cache.join("open.bin").exists() && !cache.join("closed.bin").exists());
    drop(held);
}

#[gpui_kit::test]
fn browsing_respects_protection(cx: &mut TestAppContext) {
    let (mut b, local, _tidy) = scanned_user(cx);
    b.press("ctrl-2 down");
    assert_eq!(b.selected(), ["AppData"]);
    assert!(matches!(
        b.read(DiskUsage::can_recycle_selected),
        Ability::No(why) if why.contains("bảo vệ")
    ));
    b.press("delete");
    assert!(b.read(|app| app.dialog.is_none() && app.notice.is_some()));
    b.press("escape down");
    assert_eq!(b.selected(), ["source"]);
    assert_eq!(b.read(DiskUsage::can_recycle_selected), Ability::Yes);
    b.press("delete tab enter enter");
    assert!(b.read(|app| app.dialog.is_none()));
    assert!(!local.join(r"..\..\source").exists());
    assert_eq!(b.read(|app| app.folder().unwrap().children.len()), 1);

    // An older scan is only to look at.
    let app = b.app.clone();
    app.update(b.cx, |app, _| app.places[0].live = false);
    b.press("down");
    assert!(matches!(
        b.read(DiskUsage::can_recycle_selected),
        Ability::No(why) if why.contains("Quét lại")
    ));
    b.press("ctrl-4 delete");
    assert!(b.read(|app| app.dialog.is_none()));
    b.tab_to("scan-here");
}

#[gpui_kit::test]
fn the_mouse_selects_like_explorer(cx: &mut TestAppContext) {
    let mut b = scanned(cx);
    b.press("ctrl-2");
    let click = |b: &mut Bench, row: f32, count: usize| {
        b.with(|window, cx| {
            let options = gpui_kit::test::ClickOptions::new()
                .with_offset(point(px(60.), px(row * 40. + 20.)))
                .with_count(count);
            window.click_with_options("list", options, cx);
            window.render_frame(cx);
        });
    };
    click(&mut b, 1., 1);
    assert_eq!(b.selected(), ["small"]);
    click(&mut b, 0., 2);
    assert_eq!(b.path(), "big");
    // The keyboard goes on from there.
    b.press("down");
    assert_eq!(b.selected(), ["three.bin"]);
}

#[gpui_kit::test]
fn a_schedule_is_saved_once_it_makes_sense(cx: &mut TestAppContext) {
    let mut b = scanned(cx);
    let place = b.read(|app| app.places[0].root.clone());
    // Told once at the start, about no schedule.
    assert_eq!(*b.told.lock().unwrap(), [Schedule::default()]);
    b.tab_to("nav-schedule");
    b.press("enter");
    assert_eq!(b.screen(), Screen::Schedule);
    assert!(!b.read(DiskUsage::can_save_schedule));
    b.tab_to("schedule-on");
    b.press("space");
    assert_eq!(b.read(|app| app.plan.draft.hours.clone()), [9, 21]);
    b.tab_to("hour-9");
    b.press("enter");
    b.tab_to("hour-21");
    b.press("enter");
    // On, but never: not to be saved.
    assert!(!b.read(DiskUsage::can_save_schedule));
    b.tab_to("hour-23");
    b.press("enter");
    b.tab_to("save-schedule");
    b.press("enter");
    // Windows would not have it: everything stays as chosen.
    b.read(|app| {
        assert!(app.plan.error.as_ref().unwrap().contains("23 giờ"));
        assert_eq!(app.plan.draft.hours, [23]);
        assert!(!app.settings.schedule.enabled && app.can_save_schedule());
    });
    b.tab_to("hour-23");
    b.press("enter");
    b.tab_to("hour-7");
    b.press("enter");
    b.tab_to("battery");
    b.press("space");
    b.tab_to("save-schedule");
    b.press("enter");
    let expected = Schedule {
        enabled: true,
        hours: vec![7],
        places: vec![place],
        skip_on_battery: false,
        ..Schedule::default()
    };
    assert_eq!(b.told.lock().unwrap().last(), Some(&expected));
    let data = b.tmp.path().join("data");
    assert_eq!(settings::load(&data).unwrap().settings.schedule, expected);
    assert!(!b.read(DiskUsage::can_save_schedule));
    b.tab_to("auto-0");
    b.press("space");
    assert!(b.read(|app| app.schedule_changed() && !app.can_save_schedule()));
}

#[gpui_kit::test]
fn first_run(cx: &mut TestAppContext) {
    let tmp = files();
    let place = root_of(&tmp.path().join("place"));
    let mut b = open(tmp, Vec::new(), cx);
    assert_eq!(b.screen(), Screen::Pick);
    assert!(!b.shows("back") && !b.shows("scan"));
    // The profile is ticked. Untick it: this test must not scan it.
    b.tab_to("offer-0");
    b.press("space");
    assert!(!b.read(DiskUsage::has_choice));
    let app = b.app.clone();
    b.with(|window, cx| {
        window.click("start", cx);
        assert_eq!(app.read(cx).screen, Screen::Pick);
    });
    // Shortcuts have nothing to act on yet.
    b.press("ctrl-2 ctrl-r escape");
    assert_eq!(b.screen(), Screen::Pick);

    app.update(b.cx, |app, cx| {
        app.offer_folder(place.clone());
        cx.notify();
    });
    b.with(|window, cx| window.render_frame(cx));
    b.tab_to("start");
    b.press("enter");
    assert_eq!(b.screen(), Screen::Drive);
    let data = b.tmp.path().join("data");
    assert_eq!(settings::load(&data).unwrap().settings.places, [place]);
}

#[gpui_kit::test]
fn stopping_keeps_what_was_there(cx: &mut TestAppContext) {
    let mut b = scanned(cx);
    b.press("ctrl-3");
    let app = b.app.clone();
    b.with(|window, cx| {
        app.update(cx, |app, cx| app.scan_current(window, cx));
        window.render_frame(cx);
        assert_eq!(app.read(cx).screen, Screen::Scanning);
        window.click("stop", cx);
        assert_eq!(app.read(cx).screen, Screen::Changes);
    });
    b.cx.run_until_parked();
    assert!(b.read(|app| app.scan.is_none() && app.failed.is_none()));
    assert!(b.read(|app| app.place().unwrap().overview.is_some()));
}

#[gpui_kit::test]
fn a_failed_scan_can_be_tried_again(cx: &mut TestAppContext) {
    let mut b = scanned(cx);
    let place = b.tmp.path().join("place");
    let aside = b.tmp.path().join("aside");
    fs::rename(&place, &aside).unwrap();
    b.press("ctrl-r");
    assert_eq!(b.screen(), Screen::Scanning);
    assert!(b.read(|app| app.failed.is_some()));
    fs::rename(&aside, &place).unwrap();
    b.tab_to("retry");
    b.press("enter");
    assert_eq!(b.screen(), Screen::Drive);
    assert!(b.read(|app| app.failed.is_none()));
}

#[gpui_kit::test]
fn a_missing_place_and_damaged_settings(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().unwrap();
    let gone = tmp.path().join("gone").to_str().unwrap().to_owned();
    let mut b = open(tmp, vec![gone], cx);
    assert!(b.read(|app| app.place().unwrap().volume.is_none()));
    assert!(!b.shows("scan-here"));
    for key in ["ctrl-1", "ctrl-2", "ctrl-3"] {
        b.press(key);
    }

    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("settings.json"), "{").unwrap();
    let mut b = open(tmp, Vec::new(), b.cx);
    b.tab_to("close-notice");
    b.press("enter");
    assert!(b.read(|app| app.notice.is_none()));
}

#[test]
fn a_window_off_every_screen_comes_back() {
    let at = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), size(px(w), px(h)));
    let displays = [at(0., 0., 1920., 1040.), at(1920., 0., 1280., 1024.)];
    assert!(is_reachable(at(100., 100., 1120., 720.), &displays));
    assert!(is_reachable(at(-900., 50., 1120., 720.), &displays));
    assert!(!is_reachable(at(-1100., 50., 1120., 720.), &displays));
    assert!(!is_reachable(at(100., -60., 1120., 720.), &displays));
    assert!(!is_reachable(at(4000., 100., 1120., 720.), &displays));
}
