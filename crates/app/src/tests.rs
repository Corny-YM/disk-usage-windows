//! Drives the whole window with the keyboard, over temporary folders.

use std::fs;
use std::path::Path;

use diskusage_core::platform;
use diskusage_core::settings::{self, Settings};
use gpui_kit::base::Root;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    App, AppContext, Bounds, Entity, TestAppContext, Window, WindowHandle, point, px, size,
};
use tempfile::TempDir;

use crate::app::{DiskUsage, Screen};
use crate::ui::HEARD;
use crate::{is_reachable, shell, theme};

struct Bench<'a> {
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
    let mut app = None;
    let window = cx.open_window(size(px(1120.), px(720.)), |window, cx| {
        let view = cx.new(|cx| DiskUsage::new(data, window, cx));
        app = Some(view.clone());
        Root::new(view, window, cx)
    });
    cx.run_until_parked();
    let mut bench = Bench {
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
