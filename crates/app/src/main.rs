//! Disk Usage for Windows.

// Without this a release build opens a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use diskusage_core::paths;
use diskusage_core::settings::WindowPlace;
use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Pixels, Size, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};

mod app;
mod browse;
mod changes;
mod drive;
mod first_run;
mod model;
mod scanning;
mod selection;
mod shell;
#[cfg(test)]
mod tests;
mod theme;
mod ui;

const WINDOW: Size<Pixels> = size(px(1120.), px(720.));
const WINDOW_MIN: Size<Pixels> = size(px(880.), px(600.));

fn main() {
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
                let view = cx.new(|cx| app::DiskUsage::new(data_dir, window, cx));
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

/// Lets a script open a given screen to photograph it. Not in release builds.
#[cfg(debug_assertions)]
mod dev {
    use diskusage_core::history::Since;
    use gpui_kit::{App, Entity, Window};

    use crate::app::{DiskUsage, Screen};

    pub fn screen(view: &Entity<DiskUsage>, window: &mut Window, cx: &mut App) {
        let Ok(name) = std::env::var("DISKUSAGE_DEV_SCREEN") else {
            return;
        };
        view.update(cx, |app, cx| match name.split_once(':') {
            Some(("browse", path)) => {
                app.go(Screen::Browse, window, cx);
                // "AppData/Local#0#2" also selects two rows.
                let mut parts = path.split('#');
                let folder = parts.next().unwrap_or_default();
                app.browse.path = folder.split('/').map(str::to_owned).collect();
                app.browse.selection.rows = parts.filter_map(|r| r.parse().ok()).collect();
            }
            Some(("changes", since)) => {
                app.since = match since {
                    "previous" => Since::Previous,
                    "day" => Since::Day,
                    "month" => Since::Month,
                    _ => Since::Week,
                };
                app.go(Screen::Changes, window, cx);
            }
            _ => match name.as_str() {
                "browse" => app.go(Screen::Browse, window, cx),
                "add" => app.open_picker(window, cx),
                "scan" => app.scan_current(window, cx),
                _ => {}
            },
        });
    }
}
