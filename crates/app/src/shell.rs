//! The window around the screens: title bar, side bar, shortcuts, notices.

use diskusage_core::format;
use diskusage_core::history::Since;
use gpui_kit::component::TitleBar;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Context, Div, FontWeight, KeyBinding, SharedString, Window, WindowControlArea,
    div, linear_color_stop, linear_gradient, px, relative,
};

use crate::app::{
    DiskUsage, Dismiss, FolderUp, GoBrowse, GoChanges, GoClean, GoDrive, NextButton, OpenRow,
    Place, PreviousButton, Quit, RecycleSelected, RowDown, RowDownExtend, RowFirst, RowLast, RowUp,
    RowUpExtend, Screen, SelectAll, StartScan, ToggleRow,
};
use crate::model::{self, Fullness};
use crate::theme::{self, Palette};
use crate::ui::{self, glyph};
use crate::{browse, changes, cleanup, dialog, drive, first_run, scanning, schedule};

pub const LIST: &str = "FileList";
/// The list of the cleanup screen.
pub const TICKS: &str = "TickList";
pub const DIALOG: &str = "RecycleDialog";
const SIDE: f32 = 232.;
const TITLE: f32 = 40.;

pub fn bind_keys(cx: &mut App) {
    let list = Some(LIST);
    let ticks = Some(TICKS);
    let dialog = Some(DIALOG);
    cx.bind_keys([
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new("ctrl-r", StartScan, None),
        KeyBinding::new("f5", StartScan, None),
        KeyBinding::new("ctrl-1", GoDrive, None),
        KeyBinding::new("ctrl-2", GoBrowse, None),
        KeyBinding::new("ctrl-3", GoChanges, None),
        KeyBinding::new("ctrl-4", GoClean, None),
        KeyBinding::new("alt-up", FolderUp, None),
        KeyBinding::new("backspace", FolderUp, None),
        KeyBinding::new("escape", Dismiss, None),
        KeyBinding::new("enter", OpenRow, list),
        KeyBinding::new("up", RowUp, list),
        KeyBinding::new("down", RowDown, list),
        KeyBinding::new("shift-up", RowUpExtend, list),
        KeyBinding::new("shift-down", RowDownExtend, list),
        KeyBinding::new("home", RowFirst, list),
        KeyBinding::new("end", RowLast, list),
        KeyBinding::new("ctrl-a", SelectAll, list),
        KeyBinding::new("delete", RecycleSelected, list),
        KeyBinding::new("delete", RecycleSelected, ticks),
        KeyBinding::new("space", ToggleRow, ticks),
        KeyBinding::new("enter", OpenRow, ticks),
        KeyBinding::new("up", RowUp, ticks),
        KeyBinding::new("down", RowDown, ticks),
        KeyBinding::new("home", RowFirst, ticks),
        KeyBinding::new("end", RowLast, ticks),
        KeyBinding::new("ctrl-a", SelectAll, ticks),
        KeyBinding::new("tab", NextButton, dialog),
        KeyBinding::new("shift-tab", PreviousButton, dialog),
    ]);
}

impl Render for DiskUsage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx);
        let screen = match self.screen {
            Screen::Pick => first_run::render(self, &p, window, cx),
            Screen::Drive => drive::render(self, &p, window, cx),
            Screen::Browse => browse::render(self, &p, cx),
            Screen::Changes => changes::render(self, &p, window, cx),
            Screen::Clean => cleanup::render(self, &p, window, cx),
            Screen::Schedule => schedule::render(self, &p, cx),
            Screen::Scanning => scanning::render(self, &p, window, cx),
        };
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .children(self.notice.clone().map(|text| notice(text, &p, cx)))
            .child(screen);
        let dialog = self
            .dialog
            .as_ref()
            .map(|dialog| dialog::render(dialog, &p, window, cx));
        // Shortcuts would change things behind an open dialog.
        let keys =
            |this: Div| {
                this.on_action(cx.listener(|this, _: &StartScan, w, cx| this.scan_current(w, cx)))
                    .on_action(cx.listener(|this, _: &GoDrive, w, cx| {
                        this.go_if_ready(Screen::Drive, w, cx)
                    }))
                    .on_action(cx.listener(|this, _: &GoBrowse, w, cx| {
                        this.go_if_ready(Screen::Browse, w, cx)
                    }))
                    .on_action(cx.listener(|this, _: &GoChanges, w, cx| {
                        this.go_if_ready(Screen::Changes, w, cx)
                    }))
                    .on_action(cx.listener(|this, _: &GoClean, w, cx| {
                        this.go_if_ready(Screen::Clean, w, cx)
                    }))
                    .on_action(
                        cx.listener(|this, _: &RecycleSelected, w, cx| match this.screen {
                            Screen::Browse => this.ask_for_selected(w, cx),
                            Screen::Clean => this.ask_for_ticked(w, cx),
                            _ => {}
                        }),
                    )
                    .on_action(cx.listener(|this, _: &FolderUp, w, cx| {
                        if this.screen == Screen::Browse {
                            this.folder_up(w, cx);
                        }
                    }))
            };
        div()
            .key_context("DiskUsage")
            .track_focus(&self.focus)
            .when(dialog.is_none(), keys)
            .on_action(cx.listener(|this, _: &Dismiss, w, cx| this.dismiss(w, cx)))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(linear_gradient(
                180.,
                linear_color_stop(p.window_top, 0.25),
                linear_color_stop(p.window_bottom, 1.),
            ))
            .font_family(theme::FONT)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(p.ink)
            .pt(px(TITLE))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .when(self.screen != Screen::Pick, |this| {
                        this.child(side_bar(self, &p, cx))
                    })
                    .child(content),
            )
            .children(dialog)
            // Last, so that the window can be moved and closed over a dialog.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .child(title_bar(&p, window)),
            )
    }
}

fn title_bar(p: &Palette, window: &Window) -> impl IntoElement {
    let zoom = if window.is_maximized() {
        glyph::RESTORE
    } else {
        glyph::MAXIMIZE
    };
    let control = |id: &'static str, d: &str, area: WindowControlArea| {
        let close = matches!(area, WindowControlArea::Close);
        let (bg, fg) = if close {
            (p.close_bg, p.on_close)
        } else {
            (p.hover, p.ink)
        };
        div()
            .id(id)
            .group(id)
            .flex()
            .items_center()
            .justify_center()
            .flex_none()
            .w(px(46.))
            .h_full()
            .window_control_area(area)
            .hover(move |s| s.bg(bg))
            .child(ui::line_icon(d, 24., 1., p.ink).group_hover(id, move |s| s.text_color(fg)))
    };
    let bar = TitleBar::new()
        .window_controls(false)
        .h(px(TITLE))
        .pl(px(18.))
        .pr(px(0.))
        .bg(p.window_top.opacity(0.))
        .border_b_0()
        .child(
            div()
                .flex()
                .size_full()
                .items_center()
                .gap(px(10.))
                .text_size(px(12.))
                .child(ui::app_mark(p))
                .child("Disk Usage"),
        );
    // The buttons sit beside the bar, not in it: all of the bar is for moving
    // the window, and gpui takes the first area it finds under the mouse.
    div()
        .flex()
        .h(px(TITLE))
        .child(div().flex_1().min_w_0().child(bar))
        .child(control("minimize", glyph::MINIMIZE, WindowControlArea::Min))
        .child(control("maximize", zoom, WindowControlArea::Max))
        .child(control(
            "close",
            glyph::CLOSE_WINDOW,
            WindowControlArea::Close,
        ))
}

fn notice(text: String, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .mx(px(32.))
        .mt(px(8.))
        .py(px(4.))
        .pl(px(18.))
        .pr(px(6.))
        .rounded(px(16.))
        .bg(p.warn_bg)
        .text_color(p.warn)
        .text_size(px(13.))
        .child(div().flex_1().min_w_0().child(SharedString::from(text)))
        .child(
            ui::pressable("close-notice", "Đóng thông báo", p)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(40.))
                .rounded(px(20.))
                .child(ui::line_icon(glyph::CLOSE, 16., 2., p.warn))
                .on_click(cx.listener(|this, _, w, cx| this.close_notice(w, cx))),
        )
}

fn side_bar(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let nav = [
        ("nav-drive", "Ổ đĩa", glyph::DRIVE, Screen::Drive),
        ("nav-browse", "Duyệt", glyph::BROWSE, Screen::Browse),
        ("nav-changes", "Thay đổi", glyph::CHANGES, Screen::Changes),
        ("nav-clean", "Dọn dẹp", glyph::CLEAN, Screen::Clean),
    ];
    let items = nav.map(|(id, name, icon, screen)| {
        nav_item(id, name, icon, app.screen == screen, p)
            .on_click(cx.listener(move |this, _, w, cx| this.go(screen, w, cx)))
    });
    let places: Vec<AnyElement> = app
        .places
        .iter()
        .enumerate()
        .map(|(i, place)| {
            place_item(i, place, i == app.current, p)
                .on_click(cx.listener(move |this, _, w, cx| this.select_place(i, w, cx)))
                .into_any_element()
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(SIDE))
        .min_h_0()
        .pt(px(12.))
        .pb(px(20.))
        .pl(px(16.))
        .gap(px(20.))
        .child(scan_button(app, p, cx))
        .child(div().flex().flex_col().gap(px(2.)).children(items))
        .child(
            // Room for the focus ring, which scrolling would cut off.
            div()
                .id("places")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .m(px(-4.))
                .p(px(4.))
                .gap(px(6.))
                .overflow_y_scroll()
                .child(
                    div()
                        .px(px(14.))
                        .text_size(px(12.))
                        .text_color(p.muted)
                        .child("Ổ đĩa và thư mục"),
                )
                .children(places)
                .child(
                    ui::pressable("add-place", "Thêm nơi quét", p)
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(10.))
                        .h(px(44.))
                        .px(px(14.))
                        .rounded(px(12.))
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .hover(|s| s.bg(p.hover))
                        .child(ui::line_icon(glyph::PLUS, 16., 2., p.muted))
                        .child("Thêm nơi quét")
                        .on_click(cx.listener(|this, _, w, cx| this.open_picker(w, cx))),
                ),
        )
        .child(
            nav_item(
                "nav-schedule",
                "Lịch tự quét",
                glyph::CLOCK,
                app.screen == Screen::Schedule,
                p,
            )
            .flex_none()
            .on_click(cx.listener(|this, _, w, cx| this.open_schedule(w, cx))),
        )
}

fn scan_button(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> ui::Press {
    let (label, bg, fg) = match (&app.scan, app.place()) {
        (Some(scan), _) => (
            format!(
                "Đang quét {}, {}%",
                model::short_name(&scan.root),
                scan.pace.percent()
            ),
            p.well,
            p.ink,
        ),
        (None, Some(place)) => (
            format!("Quét {}", model::short_name(&place.root)),
            p.solid,
            p.on_solid,
        ),
        (None, None) => ("Quét".into(), p.solid, p.on_solid),
    };
    let button = ui::pressable("scan", label.clone(), p)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .h(px(46.))
        .px(px(16.))
        .rounded(px(23.))
        .bg(bg)
        .text_color(fg)
        .font_weight(FontWeight::SEMIBOLD)
        .hover(move |s| s.bg(bg.opacity(0.88)))
        .child(ui::solid_icon(glyph::PLAY, 16., fg))
        .child(ui::one_line(label.clone()));
    ui::long_name(button, &label).on_click(cx.listener(|this, _, w, cx| {
        // A running scan is only looked at, never doubled.
        if this.scan.is_some() {
            this.show_scan(w, cx);
        } else {
            this.scan_current(w, cx);
        }
    }))
}

fn nav_item(id: &'static str, name: &'static str, icon: &str, on: bool, p: &Palette) -> ui::Press {
    let color = if on { p.ink } else { p.muted };
    let hover = p.hover;
    ui::pressable(id, name, p)
        .aria_selected(on)
        .flex()
        .items_center()
        .gap(px(12.))
        .h(px(44.))
        .px(px(14.))
        .rounded(px(12.))
        .text_color(color)
        .map(|this| {
            if on {
                this.bg(p.card)
                    .shadow(ui::lift(p))
                    .font_weight(FontWeight::SEMIBOLD)
            } else {
                this.hover(move |s| s.bg(hover))
            }
        })
        .child(ui::line_icon(icon, 20., 1.8, color))
        .child(name)
}

fn place_item(index: usize, place: &Place, on: bool, p: &Palette) -> ui::Press {
    let name = place.name();
    let side = match &place.volume {
        Some(volume) => format!("{} trống", format::bytes_short(volume.free)),
        None if place.loading => String::new(),
        None => "Không có mặt".into(),
    };
    let percent = place.volume.as_ref().map_or(0, model::used_percent);
    let fill = match model::fullness(percent) {
        Fullness::Fine => p.full_ok,
        Fullness::High => p.full_high,
        Fullness::Critical => p.full_critical,
    };
    let hover = p.hover;
    let item = ui::pressable(format!("place-{index}"), format!("{name}, {side}"), p)
        .aria_selected(on)
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(7.))
        .pt(px(10.))
        .pb(px(12.))
        .px(px(14.))
        .rounded(px(12.))
        .text_size(px(13.))
        .map(|this| {
            if on {
                this.bg(p.selected)
            } else {
                this.hover(move |s| s.bg(hover))
            }
        })
        .child(
            div()
                .flex()
                .justify_between()
                .gap(px(8.))
                .child(
                    ui::one_line(name.clone())
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(place.volume.is_none(), |this| this.text_color(p.muted)),
                )
                .child(div().flex_none().text_color(p.muted).child(side)),
        )
        .child(
            div().h(px(6.)).w_full().rounded(px(3.)).bg(p.well).child(
                div()
                    .h_full()
                    .w(relative(f32::from(percent) / 100.))
                    .rounded(px(3.))
                    .bg(fill),
            ),
        );
    if place.is_drive() {
        ui::long_name(item, &name)
    } else {
        // Two folders can share a name.
        item.tooltip(ui::tooltip(place.root.clone()))
    }
}

/// How "Tăng 18,4 GB trong 7 ngày" names each span.
pub fn since_name(since: Since) -> &'static str {
    match since {
        Since::Previous => "Lần trước",
        Since::Day => "24 giờ",
        Since::Week => "7 ngày",
        Since::Month => "30 ngày",
    }
}

/// Wrap a page's content so that it scrolls on its own.
pub fn scrolling(id: &'static str, content: Div) -> AnyElement {
    div()
        .id(id)
        .flex_1()
        .min_h_0()
        .child(content)
        .overflow_y_scrollbar()
        .into_any_element()
}
