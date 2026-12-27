//! A scan in progress, or the reason it failed.

use std::f32::consts::TAU;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use diskusage_core::format;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Bounds, Context, Div, FontWeight, Hsla, PathBuilder, Pixels, Window, canvas, div,
    fill, point, px, size,
};

use crate::app::{CARDS, DiskUsage, RunningScan};
use crate::model;
use crate::theme::Palette;
use crate::ui::{self, Look};

const RING: f32 = 236.;
const RING_WIDTH: f32 = 14.;
/// Everything above the cards, title bar included.
const ABOVE_CARDS: f32 = 476.;
const CARD_STEP: f32 = 46.;
const RISE: Duration = Duration::from_millis(380);

pub fn render(
    app: &DiskUsage,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> AnyElement {
    if let Some(scan) = &app.scan {
        return running(app, scan, p, window, cx).into_any_element();
    }
    let Some((root, reason)) = &app.failed else {
        return div().into_any_element();
    };
    let name = model::short_name(root);
    ui::empty(format!("Không quét được {name}"), reason.clone(), p)
        .px(px(32.))
        .child(
            div()
                .flex()
                .gap(px(10.))
                .child(
                    ui::button("leave", "Quay lại", Look::Soft, p)
                        .on_click(cx.listener(|this, _, w, cx| this.leave(w, cx))),
                )
                .child(
                    ui::button("retry", "Thử lại", Look::Solid, p)
                        .on_click(cx.listener(|this, _, w, cx| this.retry(w, cx))),
                ),
        )
        .into_any_element()
}

fn running(
    app: &DiskUsage,
    scan: &RunningScan,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> Div {
    let progress = &scan.progress;
    let percent = scan.pace.percent();
    let bytes = format::bytes(progress.bytes.load(Relaxed));
    let errors = progress.errors.load(Relaxed);
    let line = if progress.is_waiting() {
        "Đang chờ một lần quét khác xong".to_owned()
    } else {
        format!(
            "{} tệp, {} thư mục",
            format::count(progress.files.load(Relaxed)),
            format::count(progress.dirs.load(Relaxed)),
        )
    };
    let left = if progress.is_waiting() {
        "Quét ngay khi tới lượt".to_owned()
    } else if scan.first_time {
        "Lần đầu quét nơi này nên chưa ước tính được thời gian".to_owned()
    } else {
        ui::time_left(&scan.pace)
    };
    let time = format!("{}. {left}", ui::time_spent(scan.started.elapsed()));
    let quiet = || div().text_color(p.muted);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .items_center()
        .px(px(32.))
        .pt(px(40.))
        .gap(px(14.))
        .child(
            div()
                .relative()
                .flex()
                .flex_none()
                .flex_col()
                .items_center()
                .justify_center()
                .size(px(RING))
                .child(ring(f32::from(percent) / 100., p))
                .child(
                    div()
                        .text_size(px(50.))
                        .line_height(px(56.))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{percent}%")),
                )
                .child(quiet().child(bytes)),
        )
        .child(
            quiet()
                .flex()
                .flex_none()
                .flex_col()
                .items_center()
                .child(div().h(px(20.)).child(line))
                .child(div().h(px(20.)).child(time)),
        )
        // Keeps its line when empty, so the button never jumps away.
        .child(
            quiet()
                .flex_none()
                .h(px(20.))
                .text_size(px(13.))
                .when(errors > 0, |this| {
                    this.child(format!(
                        "Bỏ qua {} thư mục không có quyền đọc",
                        format::count(errors)
                    ))
                }),
        )
        .child(
            ui::button("stop", "Dừng quét", Look::Solid, p)
                .px(px(24.))
                .on_click(cx.listener(|this, _, w, cx| this.stop_scan(w, cx))),
        )
        .child(cards(app, scan, p, window))
}

fn ring(done: f32, p: &Palette) -> Div {
    let color = p.accent;
    // gpui paints a border over the children, so the arc must be a sibling.
    let track = div()
        .absolute()
        .size_full()
        .rounded(px(RING / 2.))
        .border(px(RING_WIDTH))
        .border_color(p.well);
    let arc = canvas(
        |_, _, _| (),
        move |bounds, (), window, _| paint_arc(bounds, done, color, window),
    );
    div()
        .absolute()
        .inset_0()
        .child(track)
        .child(arc.absolute().size_full())
}

fn paint_arc(bounds: Bounds<Pixels>, done: f32, color: Hsla, window: &mut Window) {
    if done <= 0. {
        return;
    }
    let radius = (bounds.size.width.as_f32() - RING_WIDTH) / 2.;
    let at = |part: f32| {
        let angle = part * TAU;
        bounds.center() + point(px(radius * angle.sin()), px(-radius * angle.cos()))
    };
    let radii = point(px(radius), px(radius));
    let mut arc = PathBuilder::stroke(px(RING_WIDTH));
    arc.move_to(at(0.));
    // Two arcs: one alone is ambiguous near the full circle.
    arc.arc_to(radii, px(0.), false, true, at(done / 2.));
    arc.arc_to(radii, px(0.), false, true, at(done));
    if let Ok(path) = arc.build() {
        window.paint_path(path, color);
    }
    let half = px(RING_WIDTH / 2.);
    for end in [at(0.), at(done)] {
        let dot = Bounds::centered_at(end, size(px(RING_WIDTH), px(RING_WIDTH)));
        window.paint_quad(fill(dot, color).corner_radii(half));
    }
}

fn cards(app: &DiskUsage, scan: &RunningScan, p: &Palette, window: &Window) -> Div {
    let room = window.viewport_size().height.as_f32() - ABOVE_CARDS;
    let shown = ((room / CARD_STEP) as usize).clamp(1, CARDS);
    // Where the newest one is on its way up.
    let rest = match scan.cards.back() {
        Some(card) if app.animate => {
            let t = (card.since.elapsed().as_secs_f32() / RISE.as_secs_f32()).min(1.);
            (1. - t).powi(3)
        }
        _ => 0.,
    };
    let stack = scan.cards.iter().rev().enumerate().map(|(age, card)| {
        let slot = (shown - 1) as f32 - age as f32 + rest;
        let color = p.cards[card.number % p.cards.len()];
        let inset = ((shown - 1) as f32 - slot).max(0.) * 14.;
        let element = div()
            .absolute()
            .top(px(slot * CARD_STEP))
            .left(px(inset))
            .right(px(inset))
            .h(px(110.))
            .when(slot < 0., |this| this.opacity((1. + slot).max(0.)))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| {
                        if let Some(path) = ui::tabbed_sheet(bounds, 170., 14., 18.) {
                            window.paint_path(path, color);
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .child(
                ui::one_line(card.name.clone())
                    .absolute()
                    .left(px(20.))
                    .top(px(11.))
                    .max_w(px(150.))
                    .font_weight(FontWeight::MEDIUM),
            );
        (slot, element)
    });
    let mut stack: Vec<Div> = stack
        .filter(|(slot, _)| *slot > -1.)
        .map(|(_, element)| element)
        .collect();
    // The newest lies on top.
    stack.reverse();
    div()
        .relative()
        .flex_none()
        .w_full()
        .max_w(px(560.))
        .h(px(shown as f32 * CARD_STEP + 6.))
        .mt_auto()
        .overflow_hidden()
        .children(stack)
}
