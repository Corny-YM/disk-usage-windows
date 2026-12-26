//! Disk Usage for Windows.

// Without this a release build opens a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;
use std::sync::Arc;

use diskusage_core::platform::{self, Running, Scheduler};
use diskusage_core::settings::WindowPlace;
use diskusage_core::{background, paths, uninstall};
use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Pixels, Size, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};

mod app;
mod browse;
mod changes;
mod cleaning;
mod cleanup;
#[cfg(debug_assertions)]
mod dev;
mod dialog;
mod drive;
mod emptying;
mod first_run;
mod model;
mod scanning;
mod schedule;
mod selection;
mod shell;
#[cfg(test)]
mod tests;
mod theme;
mod ui;

const WINDOW: Size<Pixels> = size(px(1120.), px(720.));
const WINDOW_MIN: Size<Pixels> = size(px(880.), px(600.));

/// How Task Scheduler starts the app. Nothing of the interface may load then.
const BACKGROUND: &str = "--background-scan";
const DATA_DIR: &str = "--data-dir";

/// How the installer starts the app before it removes it, with
/// [`FORGET`] when the history and the settings are to go too.
const UNINSTALL: &str = "--uninstall";
const FORGET: &str = "--forget";
/// And after it has replaced an older version, which took the schedule along.
const RESTORE_SCHEDULE: &str = "--restore-schedule";

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let first = arguments.next();
    if first.as_ref().is_some_and(|a| a == UNINSTALL) {
        let forget = arguments.next().is_some_and(|a| a == FORGET);
        std::process::exit(if clean_up(forget) { 0 } else { 1 });
    }
    if first.as_ref().is_some_and(|a| a == RESTORE_SCHEDULE) {
        std::process::exit(if restore_schedule() { 0 } else { 1 });
    }
    // Until the end of the program. Without it the installer only finds out
    // later that the file is in use.
    let _running = Running::announce();
    if first.is_some_and(|a| a == BACKGROUND) {
        // Set by a task that was made while trying things out.
        let apart = arguments.next().filter(|a| a == DATA_DIR);
        let data_dir = match apart.and_then(|_| arguments.next()) {
            Some(dir) => Ok(dir.into()),
            None => paths::data_dir(),
        };
        if let Ok(data_dir) = data_dir {
            background::run(&data_dir);
        }
        return;
    }
    let data_dir = match paths::data_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
    };
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::follow_system(None, cx);
            shell::bind_keys(cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();

            let saved = diskusage_core::settings::load(&data_dir)
                .ok()
                .and_then(|loaded| loaded.settings.window);
            let options = WindowOptions {
                window_bounds: Some(window_bounds(saved, cx)),
                window_min_size: Some(WINDOW_MIN),
                titlebar: Some(TitlebarOptions {
                    title: Some("Disk Usage".into()),
                    ..TitleBar::title_bar_options()
                }),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                let scheduler = registrar(&data_dir);
                let folders = platform::known_folders().ok();
                #[cfg(debug_assertions)]
                let folders = dev::folders().or(folders);
                let view =
                    cx.new(|cx| app::DiskUsage::new(data_dir, folders, scheduler, window, cx));
                #[cfg(debug_assertions)]
                dev::screen(&view, window, cx);
                let closing = view.downgrade();
                window.on_window_should_close(cx, move |window, cx| {
                    closing
                        .update(cx, |app, _| app.remember_window(window))
                        .ok();
                    true
                });
                view
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

fn scheduler(data_dir: &Path) -> Option<Scheduler> {
    let exe = std::env::current_exe().ok()?;
    let apart = std::env::var_os(paths::DATA_DIR_VAR).is_some();
    Scheduler::new(exe, data_dir.to_path_buf(), apart).ok()
}

/// Whether everything asked for is gone.
fn clean_up(forget: bool) -> bool {
    let Ok(data_dir) = paths::data_dir() else {
        return false;
    };
    let unscheduled = scheduler(&data_dir).is_some_and(|s| s.remove().is_ok());
    let forgotten = !forget || !data_dir.exists() || uninstall::forget(&data_dir).is_ok();
    unscheduled && forgotten
}

/// Whether Windows now runs the scans that the settings ask for.
fn restore_schedule() -> bool {
    let Ok(data_dir) = paths::data_dir() else {
        return false;
    };
    // Without settings there never was a schedule.
    if !data_dir.exists() {
        return true;
    }
    let Ok(loaded) = diskusage_core::settings::load(&data_dir) else {
        return false;
    };
    scheduler(&data_dir).is_some_and(|s| s.apply(&loaded.settings.schedule).is_ok())
}

fn registrar(data_dir: &Path) -> Option<app::Registrar> {
    let scheduler = scheduler(data_dir)?;
    Some(Arc::new(move |schedule| scheduler.apply(schedule)))
}

/// Where the window was, unless that is off every screen by now.
fn window_bounds(saved: Option<WindowPlace>, cx: &App) -> WindowBounds {
    let displays: Vec<Bounds<Pixels>> = cx.displays().iter().map(|d| d.bounds()).collect();
    let Some(place) = saved else {
        return WindowBounds::Windowed(Bounds::centered(None, WINDOW, cx));
    };
    let bounds = Bounds::new(
        point(px(place.x), px(place.y)),
        size(px(place.width), px(place.height)).max(&WINDOW_MIN),
    );
    let bounds = if is_reachable(bounds, &displays) {
        bounds
    } else {
        Bounds::centered(None, bounds.size, cx)
    };
    if place.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

/// Enough of the title bar is on some screen to drag the window by.
fn is_reachable(window: Bounds<Pixels>, displays: &[Bounds<Pixels>]) -> bool {
    let bar = Bounds::new(window.origin, size(window.size.width, px(40.)));
    displays.iter().any(|display| {
        let seen = display.intersect(&bar).size;
        seen.width >= px(120.) && seen.height >= px(24.)
    })
}
