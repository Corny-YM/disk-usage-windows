//! What can be cleaned, in four folders by how safe it is.

use std::ops::Range;
use std::path::PathBuf;

use diskusage_core::cleanup::{Advice, Level};
use diskusage_core::format;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Hsla, SharedString, Stateful, TestSupportExt, Window,
    canvas, div, px, uniform_list,
};

use crate::app::{
    DiskUsage, OpenRow, Place, RowDown, RowFirst, RowLast, RowUp, SelectAll, ToggleRow, now,
};
use crate::cleaning::Tab;
use crate::drive::not_scanned;
use crate::model;
use crate::shell::TICKS;
use crate::theme::{Palette, palette};
use crate::ui::{self, Look};

const ROW: f32 = 52.;

pub fn render(
    app: &DiskUsage,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> AnyElement {
    let Some(place) = app.place() else {
        return div().into_any_element();
    };
    let has_list = place.can_clean()
        && place
            .offers
            .advice
            .as_ref()
            .is_some_and(|a| !a.suggestions.is_empty() || !a.kept.is_empty());
    let page =
        div()
            // In the focus path even without a list, for the shortcuts.
            .when(!has_list, |this| this.track_focus(&app.list_focus))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(32.))
            .pt(px(12.))
            .pb(px(20.))
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(16.))
                    .child(div().flex_1().min_w_0().child(ui::title("Dọn dẹp")).child(
                        div().mt(px(2.)).text_color(p.muted).child(
                            "App chỉ gợi ý. Bạn chọn, xác nhận, rồi mục đó mới vào Thùng rác.",
                        ),
                    ))
                    .children(empty_button(app, p, cx)),
            );
    let page = if place.overview.is_none() {
        if place.loading {
            page
        } else {
            page.child(not_scanned(app, place, p, cx))
        }
    } else if !place.live {
        page.child(rescan(app, place, p, cx))
    } else if !place.has_bin {
        page.child(ui::empty(
            "Ổ này không có Thùng rác",
            "App chỉ chuyển vào Thùng rác, không xoá hẳn, nên không dọn được ở đây. Bạn vẫn xem được ở màn Duyệt.",
            p,
        ))
    } else if app.folders.is_none() {
        page.child(ui::empty(
            "Không tìm được thư mục người dùng",
            "Windows không cho biết các thư mục của bạn nằm ở đâu, nên app không dám gợi ý.",
            p,
        ))
    } else if let Some(advice) = &place.offers.advice {
        if !has_list {
            page.child(ui::empty(
                "Không có gì cần dọn",
                "App không thấy thứ gì trên 10 MB mà chắc chắn dọn được.",
                p,
            ))
        } else {
            page.child(tabs(app, place, advice, p, window, cx))
                .child(list(app, p, cx))
                .child(total_bar(app, p, cx))
        }
    } else {
        let ran = place.offers.since.map(|since| since.elapsed());
        page.child(
            ui::empty("Đang tìm thứ dọn được…", "Thường chỉ mất vài giây.", p).children(
                ran.and_then(|ran| ui::waiting(ran, p))
                    .map(|wait| wait.w(px(320.))),
            ),
        )
    };
    page.into_any_element()
}

/// Only there while the Recycle Bin has something in it.
fn empty_button(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> Option<ui::Press> {
    let contents = app.in_bin.filter(|contents| contents.items > 0)?;
    let label = format!("Dọn sạch Thùng rác, {}", format::bytes(contents.size));
    Some(
        ui::button("empty-bin", label, Look::Soft, p)
            .on_click(cx.listener(|this, _, w, cx| this.ask_to_empty(w, cx))),
    )
}

fn rescan(app: &DiskUsage, place: &Place, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let away = place.volume.is_none();
    let detail = if away {
        "Nơi này đang không có mặt. Cắm lại ổ đĩa rồi quét để dọn."
    } else {
        "Kết quả đang hiện là của lần quét trước, có thể đã khác. App chỉ dọn theo lần quét mới."
    };
    let label = format!("Quét {}", model::short_name(&place.root));
    ui::empty("Quét lại trước khi dọn", detail, p).when(!away && app.scan.is_none(), |this| {
        this.child(
            ui::button("scan-here", label, Look::Solid, p)
                .on_click(cx.listener(|this, _, w, cx| this.scan_current(w, cx))),
        )
    })
}

fn tabs(
    app: &DiskUsage,
    place: &Place,
    advice: &Advice,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> Div {
    let roomy = window.viewport_size().width >= px(1020.);
    let cards = Tab::ALL.into_iter().enumerate().map(|(i, tab)| {
        let (size, note) = match tab.level() {
            Some(level) => {
                let of_level = || advice.suggestions.iter().filter(|s| s.level == level);
                let count = of_level().count();
                let picked = of_level()
                    .filter(|s| place.offers.picked.contains(&s.names))
                    .count();
                let note = match (picked, roomy) {
                    (0, _) => format!("{count} mục"),
                    (_, true) => format!("Đã chọn {picked} trong {count} mục"),
                    (_, false) => format!("Chọn {picked}/{count}"),
                };
                (advice.total(level), note)
            }
            None => (
                advice.kept.iter().map(|k| k.size).sum(),
                "Chỉ để xem".to_owned(),
            ),
        };
        let on = app.clean.tab == tab;
        let (name, size) = (tab_name(tab), format::bytes(size));
        let (fill, edge) = (p.groups[i], p.ink);
        ui::pressable(tab_id(tab), format!("{name}, {size}, {note}"), p)
            .aria_selected(on)
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(4.))
            .h(px(116.))
            .pt(px(20.))
            .px(px(if roomy { 16. } else { 12. }))
            .rounded(px(16.))
            .child(folder(fill, on.then_some(edge)))
            .child(
                ui::one_line(name)
                    .relative()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                ui::one_line(size)
                    .relative()
                    .text_size(px(if roomy { 24. } else { 21. }))
                    .line_height(px(30.))
                    .font_weight(FontWeight::BOLD),
            )
            .child(
                ui::one_line(note)
                    .relative()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(p.group_sub),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.open_tab(tab, cx)))
    });
    let cards: Vec<_> = cards.collect();
    div().flex().flex_none().gap(px(14.)).children(cards)
}

fn tab_id(tab: Tab) -> &'static str {
    match tab {
        Tab::Safe => "tab-safe",
        Tab::Rebuildable => "tab-rebuildable",
        Tab::Review => "tab-review",
        Tab::Kept => "tab-kept",
    }
}

fn tab_name(tab: Tab) -> &'static str {
    tab.level().map_or("Được bảo vệ", model::level_name)
}

/// A folder's outline behind a card, as wide as the card is.
fn folder(fill: Hsla, edge: Option<Hsla>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
            // Drawn one pixel in, for the line around it.
            let (r, b) = (w - 1., h - 1.);
            let d = format!(
                "M1 16Q1 1 16 1H76C90 1 91 14 105 14H{}Q{r} 14 {r} 29V{}Q{r} {b} {} {b}H16Q1 {b} 1 {}Z",
                r - 15.,
                b - 15.,
                r - 15.,
                b - 15.,
            );
            if let Some(shape) = ui::outline(&d, (w, h), bounds, None) {
                window.paint_path(shape, fill);
            }
            if let Some(edge) = edge
                && let Some(line) = ui::outline(&d, (w, h), bounds, Some(2.))
            {
                window.paint_path(line, edge);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn list(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let tab = app.clean.tab;
    let count = match tab {
        Tab::Kept => app.kept().len(),
        _ => app.offered().len(),
    };
    let note = match tab.level() {
        Some(Level::Safe) => "Tự tạo lại khi cần, không mất dữ liệu",
        Some(Level::Rebuildable) => "Lấy lại được, nhưng mất thời gian build hoặc tải lại",
        Some(Level::Review) => "Có thể còn thứ bạn cần, xem kỹ trước khi xoá",
        None => "App không cho chuyển những mục này vào Thùng rác",
    };
    let label = if app.all_ticked() {
        "Bỏ chọn nhóm này"
    } else {
        "Chọn cả nhóm"
    };
    let accent = p.accent;
    let head = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(16.))
        .h(px(44.))
        .child(
            ui::one_line(note)
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD),
        )
        .when(tab != Tab::Kept && count > 0, |this| {
            this.child(
                ui::button("tick-all", label, Look::Ghost, p)
                    .px(px(12.))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_all(cx))),
            )
        });
    let body = if count == 0 {
        // In the focus path even without a list, for the shortcuts.
        div()
            .flex()
            .flex_col()
            .flex_1()
            .track_focus(&app.list_focus)
            .child(ui::empty("Không có mục nào trong nhóm này", "", p))
            .into_any_element()
    } else {
        div()
            .id("ticks")
            .test_support()
            .role(gpui_kit::Role::List)
            .aria_label(note)
            .key_context(TICKS)
            .track_focus(&app.list_focus)
            .on_action(cx.listener(|this, _: &RowUp, _, cx| this.move_tick(-1, cx)))
            .on_action(cx.listener(|this, _: &RowDown, _, cx| this.move_tick(1, cx)))
            .on_action(cx.listener(|this, _: &RowFirst, _, cx| this.move_tick(isize::MIN, cx)))
            .on_action(cx.listener(|this, _: &RowLast, _, cx| this.move_tick(isize::MAX, cx)))
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                if !this.all_ticked() {
                    this.toggle_all(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleRow, _, cx| {
                if let Some(row) = this.clean.cursor {
                    this.toggle_row(row, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenRow, w, cx| {
                if let Some(row) = this.clean.cursor {
                    this.show_row(row, w, cx);
                }
            }))
            .relative()
            .flex_1()
            .min_h_0()
            .rounded(px(10.))
            .border_1()
            .border_color(accent.opacity(0.))
            .focus_visible(move |s| s.border_color(accent))
            .child(
                uniform_list("tick-rows", count, cx.processor(rows))
                    .track_scroll(&app.clean.scroll)
                    .size_full(),
            )
            .vertical_scrollbar(&app.clean.scroll)
            .into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(head)
        .child(body)
}

fn rows(
    app: &mut DiskUsage,
    range: Range<usize>,
    _: &mut Window,
    cx: &mut Context<DiskUsage>,
) -> Vec<Stateful<Div>> {
    let p = palette(cx);
    let Some(place) = app.place() else {
        return Vec::new();
    };
    if app.clean.tab == Tab::Kept {
        let kept = app.kept();
        return range
            .filter_map(|i| Some((i, kept.get(i)?)))
            .map(|(i, kept)| {
                let row = Row {
                    title: model::kept_name(kept),
                    path: kept.names.join("\\"),
                    target: model::full_path(&place.root, &kept.names).into(),
                    reason: model::kept_reason(kept.why),
                    size: kept.size,
                    changed: kept.changed,
                    on: None,
                };
                row.render(i, app.clean.cursor == Some(i), &p, cx)
            })
            .collect();
    }
    let offered = app.offered();
    range
        .filter_map(|i| Some((i, offered.get(i)?)))
        .map(|(i, s)| {
            let row = Row {
                title: s.title.clone(),
                path: s.names.join("\\"),
                target: s.item.path.clone(),
                reason: s.reason.to_owned(),
                size: s.item.size,
                changed: s.changed,
                on: Some(place.offers.picked.contains(&s.names)),
            };
            row.render(i, app.clean.cursor == Some(i), &p, cx)
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_row(i, cx)))
        })
        .collect()
}

struct Row {
    title: String,
    path: String,
    /// What the path opens in Explorer.
    target: PathBuf,
    reason: String,
    size: u64,
    /// The last change in it, if known.
    changed: Option<i64>,
    /// `None` for what cannot be ticked.
    on: Option<bool>,
}

impl Row {
    fn render(
        self,
        index: usize,
        current: bool,
        p: &Palette,
        cx: &mut Context<DiskUsage>,
    ) -> Stateful<Div> {
        let size = format::bytes(self.size);
        let now = now();
        let mut label = format!("{}, {size}, {}", self.title, self.reason);
        let mut tip = format!("{}\n{}", self.path, self.reason);
        let changed = self.changed.map(|at| {
            let day = format!("Đổi {}", format::day(at, now));
            label.push_str(&format!(", {day}"));
            let (time, ago) = (format::date_time(at), format::ago(at, now));
            tip.push_str(&format!("\nThay đổi lần cuối: {time} ({ago})"));
            day
        });
        let hover = p.hover;
        let target = self.target;
        // For the mouse. The keyboard has Enter, which opens the row in the app.
        let link = div()
            .id(SharedString::from(format!("path-{index}")))
            .test_support()
            .role(gpui_kit::Role::Link)
            .aria_label(SharedString::from(format!(
                "Mở {} trong Explorer",
                self.path
            )))
            .min_w_0()
            .cursor_pointer()
            .hover(|s| s.underline())
            .on_click(cx.listener(move |this, _, _, cx| {
                // The row below would take it as a tick.
                cx.stop_propagation();
                this.open_in_explorer(target.clone(), cx);
            }))
            .child(
                ui::one_line(self.path)
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(p.link),
            );
        div()
            .id(("tick", index))
            .role(if self.on.is_some() {
                gpui_kit::Role::CheckBox
            } else {
                gpui_kit::Role::ListItem
            })
            .aria_label(SharedString::from(label))
            .when_some(self.on, |this, on| this.aria_toggled(on.into()))
            .flex()
            .items_center()
            .gap(px(14.))
            .h(px(ROW))
            .w_full()
            .px(px(8.))
            .border_t_1()
            .border_color(p.line)
            .when(current, |this| this.bg(p.selected))
            .when(!current, |this| this.hover(move |s| s.bg(hover)))
            .children(self.on.map(|on| ui::check_box(on, p)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(ui::one_line(self.title).font_weight(FontWeight::MEDIUM))
                    // Only as wide as its text: next to it the row is ticked.
                    .child(div().flex().child(link)),
            )
            .child(
                div()
                    .flex_basis(px(250.))
                    .flex_shrink(1.)
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(17.))
                    .line_clamp(2)
                    .text_color(p.muted)
                    .child(self.reason),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(120.))
                    .text_right()
                    .whitespace_nowrap()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(size))
                    .children(changed.map(|day| {
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(p.muted)
                            .child(day)
                    })),
            )
            .tooltip(ui::tooltip(tip))
    }
}

fn total_bar(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let ticked = app.ticked();
    let total: u64 = ticked.iter().map(|s| s.item.size).sum();
    let text = if ticked.is_empty() {
        "Chưa chọn mục nào".to_owned()
    } else {
        let count = format::count(ticked.len() as u64);
        format!("{count} mục đã chọn, {}", format::bytes(total))
    };
    ui::floating_bar(p)
        .child(ui::one_line(text).flex_1().font_weight(FontWeight::BOLD))
        .when(!ticked.is_empty(), |this| {
            this.child(
                ui::button("recycle", "Chuyển vào Thùng rác", Look::Danger, p)
                    .on_click(cx.listener(|this, _, w, cx| this.ask_for_ticked(w, cx))),
            )
        })
}
