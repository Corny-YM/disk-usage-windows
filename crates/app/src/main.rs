//! Disk Usage for Windows.

// Without this a release build opens a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::Path;
use std::sync::Arc;

use diskusage_core::platform::{self, Scheduler};
use diskusage_core::settings::WindowPlace;
use diskusage_core::{background, paths};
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

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    if arguments.next().is_some_and(|a| a == BACKGROUND) {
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

fn registrar(data_dir: &Path) -> Option<app::Registrar> {
    let exe = std::env::current_exe().ok()?;
    let apart = std::env::var_os(paths::DATA_DIR_VAR).is_some();
    let scheduler = Scheduler::new(exe, data_dir.to_path_buf(), apart).ok()?;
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
