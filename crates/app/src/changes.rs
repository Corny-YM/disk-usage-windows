//! What grew and what shrank since an earlier scan.

use diskusage_core::format;
use diskusage_core::history::{Change, Since};
use diskusage_core::overview::Comparison;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Bounds, Context, Div, FontWeight, Hsla, PathBuilder, SharedString, Window, canvas,
    div, fill, point, px, relative, size,
};

use crate::app::{DiskUsage, now};
use crate::drive::not_scanned;
use crate::model;
use crate::shell::{scrolling, since_name};
use crate::theme::Palette;
use crate::ui::{self, Look};

const LISTED: usize = 8;

pub fn render(
    app: &DiskUsage,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> AnyElement {
    let Some(place) = app.place() else {
        return div().into_any_element();
    };
    let page = div()
        .flex()
        .flex_col()
        .min_h(relative(1.))
        .px(px(32.))
        .pt(px(12.))
        .pb(px(24.))
        .gap(px(18.));
    let Some(overview) = &place.overview else {
        let page = page.child(ui::title("Thay đổi"));
        let page = if place.loading {
            page
        } else {
            page.child(not_scanned(app, place, p, cx))
        };
        return scrolling("changes", page);
    };
    let Some(comparison) = app.comparison(app.since) else {
        let label = format!("Quét {}", model::short_name(&place.root));
        let can_scan = place.volume.is_some() && app.scan.is_none();
        let empty = ui::empty(
            "Quét thêm một lần nữa để so sánh",
            "Mới có một lần quét. Từ lần thứ hai, bạn sẽ thấy thư mục nào phình ra.",
            p,
        )
        .when(can_scan, |this| {
            this.child(
                ui::button("scan-here", label, Look::Solid, p)
                    .on_click(cx.listener(|this, _, w, cx| this.scan_current(w, cx))),
            )
        })
        .when(!app.settings.schedule.is_on(), |this| {
            this.child(
                ui::button("plan", "Bật lịch tự quét", Look::Ghost, p)
                    .on_click(cx.listener(|this, _, w, cx| this.open_schedule(w, cx))),
            )
        });
        return scrolling("changes", page.child(ui::title("Thay đổi")).child(empty));
    };
    let wide = window.viewport_size().width >= px(1000.);
    let changes = &comparison.changes;
    let lists = if changes.grown.is_empty() && changes.shrunk.is_empty() {
        ui::empty("Không có thay đổi nào trên 10 MB", "", p).pb(px(0.))
    } else {
        // One scale for both sides, or a small loss would look like a big gain.
        let most = [&changes.grown, &changes.shrunk]
            .iter()
            .filter_map(|list| list.first())
            .map(|c| c.delta.unsigned_abs())
            .max()
            .unwrap_or(1);
        div()
            .flex()
            .when(!wide, |this| this.flex_col())
            .gap_x(px(40.))
            .gap_y(px(20.))
            .child(side("Tăng nhiều nhất", &changes.grown, most, true, p, cx))
            .child(side("Giảm nhiều nhất", &changes.shrunk, most, false, p, cx))
    };
    let page = page
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(20.))
                .child(ui::title("Thay đổi"))
                .child(spans(app, p, cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(32.))
                .child(figures(
                    comparison,
                    overview.latest.finished_at,
                    app.since,
                    p,
                ))
                .child(chart(comparison, p)),
        )
        .child(lists);
    scrolling("changes", page)
}

fn spans(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let buttons = Since::ALL.map(|since| {
        let on = app.since == since;
        let name = since_name(since);
        ui::pressable(format!("since-{since:?}"), format!("So với {name}"), p)
            .aria_selected(on)
            .flex()
            .items_center()
            .h(px(40.))
            .px(px(16.))
            .rounded(px(13.))
            .map(|this| {
                if on {
                    this.bg(p.card)
                        .shadow(ui::lift(p))
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    this.text_color(p.muted)
                }
            })
            .child(name)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.since = since;
                cx.notify();
            }))
    });
    div()
        .flex()
        .flex_none()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(16.))
        .bg(p.soft)
        .children(buttons)
}

/// "14:05" of a time.
fn time(at: i64) -> String {
    let text = format::date_time(at);
    text.rsplit(' ').next().unwrap_or_default().to_owned()
}

fn figures(comparison: &Comparison, latest: i64, since: Since, p: &Palette) -> Div {
    let base = &comparison.baseline;
    let now = now();
    let same_day = format::day(base.finished_at, latest) == "hôm nay";
    let when = |at: i64| {
        if same_day {
            format!("lúc {}", time(at))
        } else {
            format::day(at, now)
        }
    };
    let last_bytes = comparison.points.last().map_or(0, |point| point.bytes);
    let short = !comparison.reaches_back && since != Since::Previous;
    div()
        .flex_none()
        .w(px(210.))
        .child(
            div()
                .text_size(px(if comparison.changes.total.unsigned_abs() < 100 << 30 {
                    44.
                } else {
                    38.
                }))
                .line_height(px(52.))
                .font_weight(FontWeight::BOLD)
                .whitespace_nowrap()
                .child(if comparison.changes.total == 0 {
                    "Không đổi".to_owned()
                } else {
                    format::delta(comparison.changes.total)
                }),
        )
        .child(
            div()
                .text_color(p.muted)
                .child(format!(
                    "{} {}",
                    format::bytes(base.total_bytes),
                    when(base.finished_at)
                ))
                .child(div().child(format!("{} {}", format::bytes(last_bytes), when(latest))))
                .when(short, |this| {
                    this.child(
                        div()
                            .mt(px(6.))
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .child(format!(
                                "Chưa có lần quét nào cũ tới {}, đang so với lần cũ nhất.",
                                since_name(since)
                            )),
                    )
                }),
        )
}

const CHART: f32 = 210.;
const TOP: f32 = 20.;
const BOTTOM: f32 = 25.;
const LEFT: f32 = 66.;
const RIGHT: f32 = 18.;

fn chart(comparison: &Comparison, p: &Palette) -> Div {
    let points = &comparison.points;
    let low = points.iter().map(|x| x.bytes).min().unwrap_or(0);
    let high = points.iter().map(|x| x.bytes).max().unwrap_or(0);
    let lines = model::axis(low, high);
    let first = points.first().map_or(0, |x| x.at);
    let last = points.last().map_or(0, |x| x.at);
    let across = |at: i64| (at - first) as f32 / (last - first).max(1) as f32;
    let span = (lines[3] - lines[0]).max(1) as f64;
    // From the top of the plot, 0 to 1.
    let down = move |bytes: u64| 1. - ((bytes - lines[0]) as f64 / span) as f32;
    let spots: Vec<(f32, f32)> = points
        .iter()
        .map(|x| (across(x.at), down(x.bytes)))
        .collect();
    let plot_height = CHART - TOP - BOTTOM;

    let small = |color: Hsla| {
        div()
            .absolute()
            .text_size(px(12.))
            .line_height(px(16.))
            .text_color(color)
            .whitespace_nowrap()
    };
    let scale = lines.map(|value| {
        small(p.muted)
            .left_0()
            .w(px(LEFT - 14.))
            .text_right()
            .top(px(TOP + plot_height * down(value) - 8.))
            .child(axis_label(value, lines[3] - lines[0]))
    });
    let same_day = format::day_month(first) == format::day_month(last);
    let date = |at: i64| {
        if same_day {
            time(at)
        } else {
            format::day_month(at)
        }
    };
    // A label centred on a spot of the plot.
    let centred = |x: f32, color: Hsla| {
        small(color)
            .left(relative(x))
            .w(px(0.))
            .flex()
            .justify_center()
    };
    let under = px(CHART - TOP - 17.);
    let peak = comparison.peak.as_ref().and_then(|peak| {
        let &(x, y) = spots.get(peak.point)?;
        let name = peak.path.rsplit('/').next().unwrap_or_default();
        let text = format!("{name} {}", format::delta(peak.delta));
        Some((x, y * plot_height, text, points[peak.point].at))
    });
    let stalk = p.parts[5];
    let mut overlay = div()
        .absolute()
        .top(px(TOP))
        .bottom_0()
        .left(px(LEFT))
        .right(px(RIGHT))
        .child(small(p.muted).left_0().top(under).child(date(first)));
    if last > first {
        overlay = overlay.child(small(p.muted).right_0().top(under).child(date(last)));
    }
    if let Some((x, y, text, at)) = peak.clone() {
        // Beside an end the date would run into the end's own.
        if (0.12..0.88).contains(&x) {
            overlay = overlay.child(centred(x, p.muted).top(under).child(date(at)));
        }
        overlay = overlay.child(
            centred(x.clamp(0.16, 0.84), p.ink)
                .top(px((y - 48.).max(-TOP)))
                .child(text),
        );
    }
    let (accent, grid, halo) = (p.accent, p.line, p.window_top);
    let peak_at = peak.map(|(x, y, ..)| (x, y));
    div()
        .relative()
        .flex_1()
        .min_w_0()
        .h(px(CHART))
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    let origin = bounds.origin + point(px(LEFT), px(TOP));
                    let width = bounds.size.width.as_f32() - LEFT - RIGHT;
                    let spot =
                        |(x, y): (f32, f32)| origin + point(px(x * width), px(y * plot_height));
                    for value in lines {
                        let left = spot((0., down(value))) - point(px(8.), px(0.));
                        let line = Bounds::new(left, size(px(width + 16.), px(1.)));
                        window.paint_quad(fill(line, grid));
                    }
                    let (Some(&start), Some(&end)) = (spots.first(), spots.last()) else {
                        return;
                    };
                    if spots.len() > 1 {
                        let mut area = PathBuilder::fill();
                        let mut line = PathBuilder::stroke(px(2.5));
                        area.move_to(spot((start.0, 1.)));
                        for (i, &s) in spots.iter().enumerate() {
                            area.line_to(spot(s));
                            if i == 0 {
                                line.move_to(spot(s));
                            } else {
                                line.line_to(spot(s));
                            }
                        }
                        area.line_to(spot((end.0, 1.)));
                        area.close();
                        if let Ok(area) = area.build() {
                            window.paint_path(area, accent.opacity(0.12));
                        }
                        if let Ok(line) = line.build() {
                            window.paint_path(line, accent);
                        }
                    }
                    if let Some((x, y)) = peak_at {
                        let foot = origin + point(px(x * width), px(y));
                        let height = (y - 2.).clamp(0., 30.);
                        let line =
                            Bounds::new(foot - point(px(0.), px(height)), size(px(1.), px(height)));
                        window.paint_quad(fill(line, stalk));
                    }
                    for end in [start, end] {
                        for (d, color) in [(12., halo), (9., accent)] {
                            let dot = Bounds::centered_at(spot(end), size(px(d), px(d)));
                            window.paint_quad(fill(dot, color).corner_radii(px(d / 2.)));
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        )
        .children(scale)
        .child(overlay)
}

/// Whole units when the steps are whole, one decimal otherwise.
fn axis_label(value: u64, span: u64) -> String {
    let short = format::bytes_short(value);
    // Steps under one unit of the label would repeat it.
    let step = span / 3;
    let coarse = [1_u64 << 40, 1 << 30, 1 << 20]
        .into_iter()
        .find(|unit| value >= *unit)
        .is_none_or(|unit| step >= unit);
    if coarse { short } else { format::bytes(value) }
}

fn side(
    title: &'static str,
    list: &[Change],
    most: u64,
    grown: bool,
    p: &Palette,
    cx: &mut Context<DiskUsage>,
) -> Div {
    let (ink, fill) = if grown {
        (p.rise, p.rise_bar)
    } else {
        (p.fall, p.fall_bar)
    };
    let rows: Vec<_> = list
        .iter()
        .take(LISTED)
        .enumerate()
        .map(|(i, change)| {
            let (parent, name) = match change.path.rsplit_once('/') {
                Some((parent, name)) => (parent.replace('/', "\\"), name),
                None => (String::new(), change.path.as_str()),
            };
            let name = if name.is_empty() {
                "Tệp nằm ngay ở đây"
            } else {
                name
            };
            let amount = match (change.exact, grown) {
                (true, _) => format::delta(change.delta),
                // The other scan only knew it was under the limit.
                (false, true) => "mới vượt 50 MB".into(),
                (false, false) => "còn dưới 50 MB".into(),
            };
            let part = (change.delta.unsigned_abs() as f64 / most.max(1) as f64) as f32;
            let id = SharedString::from(format!("{}-{i}", if grown { "grown" } else { "shrunk" }));
            let path = change.path.clone();
            let hover = p.hover;
            let row = ui::pressable(id, format!("{name}, {amount}"), p)
                .pt(px(7.))
                .pb(px(8.))
                .rounded(px(4.))
                .hover(move |s| s.bg(hover))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(10.))
                        .child(ui::one_line(name.to_owned()).font_weight(FontWeight::MEDIUM))
                        .child(
                            ui::one_line(parent.clone())
                                .flex_1()
                                .flex_basis(px(40.))
                                .text_size(px(13.))
                                .text_color(p.muted),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_color(ink)
                                .font_weight(FontWeight::BOLD)
                                .child(amount),
                        ),
                )
                .child(
                    div()
                        .mt(px(6.))
                        .h(px(6.))
                        .w(relative(part))
                        .min_w(px(6.))
                        .rounded(px(3.))
                        .bg(fill),
                )
                .tooltip(ui::tooltip(if parent.is_empty() {
                    name.to_owned()
                } else {
                    format!("{parent}\\{name}")
                }))
                .on_click(cx.listener(move |this, _, w, cx| this.show_in_browse(&path, w, cx)));
            div().border_t_1().border_color(p.line).child(row)
        })
        .collect();
    let none = rows.is_empty();
    div()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .mb(px(8.))
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(rows)
        .when(none, |this| {
            this.child(
                div()
                    .pt(px(7.))
                    .border_t_1()
                    .border_color(p.line)
                    .text_color(p.muted)
                    .child("Không có thư mục nào"),
            )
        })
}
