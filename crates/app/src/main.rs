//! Disk Usage for Windows.
//!
//! For now this opens the platform check of milestone M0: Vietnamese text, a
//! text field for the input method, and the window buttons. Milestone M3
//! replaces it with the real screens.

// Without this a release build opens a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::theme::Theme;
use gpui_kit::component::{TitleBar, v_flex};
use gpui_kit::*;

mod theme;

actions!(disk_usage, [Quit]);

const WINDOW: Size<Pixels> = size(px(1120.), px(720.));
const WINDOW_MIN: Size<Pixels> = size(px(880.), px(600.));

struct PlatformCheck {
    input: Entity<InputState>,
}

impl PlatformCheck {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Gõ thử tiếng Việt bằng Unikey"));
        Self { input }
    }
}

impl Render for PlatformCheck {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        let scale = format!("Tỉ lệ màn hình: {:.0}%", window.scale_factor() * 100.);
        let typed = self.input.read(cx).value();
        v_flex()
            .size_full()
            .font_family(theme::FONT)
            .bg(linear_gradient(
                180.,
                linear_color_stop(p.window_top, 0.25),
                linear_color_stop(p.window_bottom, 1.),
            ))
            .text_color(p.ink)
            .child(TitleBar::new().child("Disk Usage"))
            .child(
                v_flex()
                    .p(px(32.))
                    .gap(px(16.))
                    .max_w(px(560.))
                    .child(
                        div()
                            .text_size(px(26.))
                            .font_weight(FontWeight::BOLD)
                            .child("Kiểm tra nền tảng"),
                    )
                    .child("Ổ đĩa, Duyệt, Thay đổi, Dọn dẹp. Ắ Ằ Ẵ Ặ Ế Ề Ễ Ệ Ố Ộ Ớ Ợ Ứ Ự ỹ ỵ đ")
                    .child(div().text_color(p.muted).child(scale))
                    .child(Input::new(&self.input))
                    .child(
                        div()
                            .text_color(p.muted)
                            .child(format!("App nhận được: {typed}")),
                    ),
            )
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::sync_system_appearance(None, cx);
            theme::apply(cx);
            cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.on_window_closed(|cx, _| cx.quit()).detach();

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, WINDOW, cx))),
                window_min_size: Some(WINDOW_MIN),
                titlebar: Some(TitlebarOptions {
                    title: Some("Disk Usage".into()),
                    ..TitleBar::title_bar_options()
                }),
                ..TitleBar::window_options()
            };
            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| PlatformCheck::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
