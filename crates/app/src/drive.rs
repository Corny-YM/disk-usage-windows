//! How full the drive is, and which folders fill it.

use diskusage_core::cleanup::Level;
use diskusage_core::format;
use diskusage_core::history::{MIN_CHANGE, Since};
use diskusage_core::platform::Volume;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Background, Context, Div, FontWeight, Hsla, SharedString, Window, canvas, div,
    linear_color_stop, linear_gradient, px, relative,
};

use crate::app::{DiskUsage, Place, Screen, now};
use crate::model::{self, Part, PartKind};
use crate::shell::scrolling;
use crate::theme::Palette;
use crate::ui::{self, Look, glyph};

pub fn render(
    app: &DiskUsage,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> AnyElement {
    let Some(place) = app.place() else {
        return div().into_any_element();
    };
    let latest = place.overview.as_ref().map(|o| &o.latest);
    let when = latest.map(|scan| {
        let took = (scan.finished_at - scan.started_at).max(0) as u64;
        format!(
            "Quét {}, mất {}",
            format::ago(scan.finished_at, now()),
            format::duration(took)
        )
    });
    let page = div()
        .flex()
        .flex_col()
        .min_h(relative(1.))
        .px(px(32.))
        .pt(px(12.))
        .pb(px(28.))
        .gap(px(22.))
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .gap(px(16.))
                .child(ui::title(place.name()))
                .children(when.map(|when| {
                    div()
                        .flex_none()
                        .text_size(px(13.))
                        .text_color(p.muted)
                        .child(when)
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(36.))
                .child(art(place.volume.as_ref(), p))
                .child(figures(app, place, p, window, cx)),
        );
    let page = match &place.overview {
        Some(overview) => {
            let list = model::parts(&overview.tree, place.volume.as_ref(), place.is_drive());
            let columns = if window.viewport_size().width < px(1020.) {
                2
            } else {
                3
            };
            page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(bar(&list, place.volume.as_ref(), p, cx))
                    .child(legend(&list, columns, p, cx)),
            )
        }
        None if place.loading => page,
        None => page.child(not_scanned(app, place, p, cx)),
    };
    let page = page.children(invite(place, p, cx));
    scrolling("drive", page)
}

/// The way into the cleanup screen, once there is something to gain.
fn invite(place: &Place, p: &Palette, cx: &mut Context<DiskUsage>) -> Option<Div> {
    let advice = place.offers.advice.as_ref()?;
    let [safe, rebuildable, review] = Level::ALL.map(|level| advice.total(level));
    if safe + rebuildable + review == 0 || !place.has_bin {
        return None;
    }
    let heading = if safe > 0 {
        format!("Dọn ngay được {} an toàn", format::bytes(safe))
    } else {
        "Có vài thứ dọn được".to_owned()
    };
    let detail = if place.live {
        let part = |size, name| (size > 0).then(|| format!("{} {name}", format::bytes(size)));
        let rest = [
            part(rebuildable, "tái tạo được"),
            part(review, "cần xem lại"),
        ];
        let rest: Vec<String> = rest.into_iter().flatten().collect();
        match (safe > 0, rest.is_empty()) {
            (true, true) => String::new(),
            (true, false) => format!("Thêm {}", rest.join(" và ")),
            (false, _) => rest.join(" và "),
        }
    } else {
        "Tính theo lần quét trước, quét lại để có số đúng".to_owned()
    };
    Some(
        div().flex().flex_1().items_end().child(
            div()
                .flex()
                .w_full()
                .items_center()
                .gap(px(16.))
                .py(px(16.))
                .px(px(22.))
                .rounded(px(18.))
                .bg(p.fall_bg)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            ui::one_line(heading)
                                .text_size(px(17.))
                                .line_height(px(24.))
                                .font_weight(FontWeight::BOLD),
                        )
                        .when(!detail.is_empty(), |this| {
                            this.child(ui::one_line(detail).text_size(px(13.)).text_color(p.invite))
                        }),
                )
                .child(
                    ui::button("invite", "Xem gợi ý dọn dẹp", Look::Solid, p)
                        .on_click(cx.listener(|this, _, w, cx| this.open_cleanup(w, cx))),
                ),
        ),
    )
}

/// What Drive, Browse and Changes say about a place without any data.
pub fn not_scanned(
    app: &DiskUsage,
    place: &Place,
    p: &Palette,
    cx: &mut Context<DiskUsage>,
) -> Div {
    let away = place.volume.is_none();
    let busy = app.scan.as_ref().is_some_and(|s| s.root == place.root);
    let (heading, detail) = if busy {
        ("Đang quét nơi này", "Kết quả sẽ hiện khi quét xong.")
    } else if away {
        (
            "Không thấy nơi này",
            "Ổ đĩa chưa được cắm, hoặc thư mục đã bị xoá hay đổi tên.",
        )
    } else {
        (
            "Chưa quét nơi này",
            "Quét để biết thư mục nào đang chiếm chỗ.",
        )
    };
    let label = format!("Quét {}", model::short_name(&place.root));
    ui::empty(heading, detail, p).when(!busy && !away, |this| {
        this.child(
            ui::button("scan-here", label, Look::Solid, p)
                .on_click(cx.listener(|this, _, w, cx| this.scan_current(w, cx))),
        )
    })
}

fn figures(
    app: &DiskUsage,
    place: &Place,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> Div {
    let roomy = window.viewport_size().width >= px(1020.);
    let (big, small) = match (&place.volume, &place.overview) {
        (Some(v), _) => (
            format!("Còn trống {}", format::bytes_short(v.free)),
            format!(
                "Đã dùng {} trên {}",
                format::bytes_short(v.used()),
                format::bytes_short(v.total)
            ),
        ),
        (None, _) if place.loading => (String::new(), String::new()),
        (None, Some(overview)) => (
            format::bytes(overview.latest.total_bytes),
            "Nơi này không có mặt. Đây là số của lần quét gần nhất.".to_owned(),
        ),
        (None, None) => ("Không có mặt".into(), String::new()),
    };
    // Only a real week may be called one.
    let week = app
        .comparison(Since::Week)
        .filter(|c| c.reaches_back && c.changes.total.unsigned_abs() >= MIN_CHANGE)
        .map(|c| c.changes.total);
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(if roomy { 44. } else { 34. }))
                .line_height(px(52.))
                .font_weight(FontWeight::BOLD)
                .child(big),
        )
        .child(div().text_color(p.muted).child(small))
        .children(week.map(|total| {
            let (word, bg, fg, icon) = if total > 0 {
                ("Tăng", p.rise_bg, p.rise, glyph::RISE)
            } else {
                ("Giảm", p.fall_bg, p.fall, glyph::FALL)
            };
            let text = format!(
                "{word} {} trong 7 ngày",
                format::bytes(total.unsigned_abs())
            );
            div().flex().mt(px(12.)).child(
                ui::pressable("week", text.clone(), p)
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .h(px(44.))
                    .px(px(16.))
                    .rounded(px(22.))
                    .bg(bg)
                    .text_color(fg)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(ui::line_icon(icon, 16., 2.4, fg))
                    .child(text)
                    .on_click(cx.listener(|this, _, w, cx| {
                        this.since = Since::Week;
                        this.go(Screen::Changes, w, cx);
                    })),
            )
        }))
}

const VIEW: (f32, f32) = (242., 214.);

fn art(volume: Option<&Volume>, p: &Palette) -> Div {
    const BACK: &str =
        "M16 62Q14 50 27 50H214Q228 50 227 64L219 174Q218 186 206 186H36Q24 186 23 174Z";
    const PAPER: &str =
        "M44 14H198Q214 14 214 30V148Q214 164 198 164H44Q28 164 28 148V30Q28 14 44 14Z";
    const GLASS: &str = "M10 56Q8 42 22 42H96C112 42 114 50 121 59C128 68 132 71 144 71H219Q233 71 232 85L224 176Q223 190 209 190H33Q19 190 18 176Z";
    const LINES: &str = "M34 166H209M36 177H207";
    let a = p.art;
    let down = |top: Hsla, bottom: Hsla| {
        linear_gradient(
            180.,
            linear_color_stop(top, 0.),
            linear_color_stop(bottom, 1.),
        )
    };
    let layers: [(&str, Option<f32>, Background); 5] = [
        (BACK, None, a.back.into()),
        (PAPER, None, down(a.paper_top, a.paper_bottom)),
        (GLASS, None, down(a.glass_top, a.glass_bottom)),
        (GLASS, Some(1.2), a.glass_edge.into()),
        (LINES, Some(1.), a.glow.opacity(0.35).into()),
    ];
    let percent = volume.map(model::used_percent);
    div()
        .relative()
        .flex_none()
        .w(px(260.))
        .h(px(230.))
        .child(
            div()
                .absolute()
                .left(px(50.))
                .right(px(50.))
                .top(px(202.))
                .h(px(4.))
                .rounded(px(2.))
                .shadow(vec![ui::shadow(a.glow, 0., 18., 5.)]),
        )
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| {
                    for (d, stroke, color) in layers {
                        if let Some(path) = ui::outline(d, VIEW, bounds, stroke) {
                            window.paint_path(path, color);
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        )
        .children(percent.map(|percent| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(100.))
                .text_center()
                .text_color(a.text)
                .child(
                    div()
                        .text_size(px(46.))
                        .line_height(px(50.))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{percent}%")),
                )
                .child(div().text_size(px(13.)).child("đã dùng"))
        }))
}

/// Where a click on a part leads: folders from here, the rest nowhere.
fn target(part: &Part) -> Option<Vec<String>> {
    match part.kind {
        PartKind::Folder => Some(vec![part.name.clone()]),
        PartKind::Others => Some(Vec::new()),
        PartKind::Outside => None,
    }
}

fn bar(list: &[Part], volume: Option<&Volume>, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let free = volume.map_or(0, |v| v.free);
    let total = (list.iter().map(|part| part.size).sum::<u64>() + free).max(1);
    let count = list.len() + usize::from(free > 0);
    let piece = |index: usize, size: u64, color: Hsla| {
        let end = |outer: bool| if outer { px(9.) } else { px(3.) };
        div()
            .id(("part", index))
            .h_full()
            .w(relative((size as f64 / total as f64) as f32))
            .min_w(px(4.))
            .rounded_l(end(index == 0))
            .rounded_r(end(index + 1 == count))
            .bg(color)
    };
    // The same parts are buttons in the legend, so Tab stops only there.
    let parts = list.iter().enumerate().map(|(i, part)| {
        let tip = format!("{}, {}", part.name, format::bytes(part.size));
        piece(i, part.size, p.parts[part.color])
            .tooltip(ui::tooltip(tip))
            .when_some(target(part), |this, path| {
                this.cursor_pointer()
                    .hover(|s| s.opacity(0.85))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.open_folder(path.clone(), w, cx);
                    }))
            })
    });
    let parts: Vec<_> = parts.collect();
    div()
        .flex()
        .gap(px(2.))
        .h(px(18.))
        .children(parts)
        .when(free > 0, |this| {
            let tip = format!("Trống, {}", format::bytes(free));
            this.child(piece(list.len(), free, p.part_free).tooltip(ui::tooltip(tip)))
        })
}

fn legend(list: &[Part], columns: u16, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let rows: Vec<AnyElement> =
        list.iter()
            .enumerate()
            .map(|(i, part)| {
                let size = format::bytes(part.size);
                let content = |row: Div| {
                    row.flex()
                        .size_full()
                        .items_center()
                        .gap(px(10.))
                        .child(ui::solid_icon(glyph::FOLDER, 18., p.parts[part.color]))
                        .child(ui::one_line(part.name.clone()).flex_1())
                        .child(div().flex_none().text_color(p.muted).child(size.clone()))
                };
                let shell = || div().h(px(45.)).min_w_0().border_b_1().border_color(p.line);
                match target(part) {
                    Some(path) => {
                        let id = SharedString::from(format!("legend-{i}"));
                        let hover = p.hover;
                        let press = ui::pressable(id, format!("{}, {size}", part.name), p)
                            .size_full()
                            .rounded(px(8.))
                            .hover(move |s| s.bg(hover))
                            .child(content(div()));
                        shell()
                            .child(ui::long_name(press, &part.name).on_click(cx.listener(
                                move |this, _, w, cx| this.open_folder(path.clone(), w, cx),
                            )))
                            .into_any_element()
                    }
                    None => shell().child(content(div())).into_any_element(),
                }
            })
            .collect();
    div()
        .grid()
        .grid_cols(columns)
        .gap_x(px(20.))
        .children(rows)
}
