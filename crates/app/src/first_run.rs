//! Choosing what to scan: the first run, and "Thêm nơi quét".

use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FontWeight, SharedString, Window, div, px, relative};

use crate::app::DiskUsage;
use crate::model::Offer;
use crate::shell::scrolling;
use crate::theme::Palette;
use crate::ui::{self, Look, glyph};

pub fn render(
    app: &DiskUsage,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> AnyElement {
    let first = app.places.is_empty();
    let offers = app.picker.offers.as_deref();
    let rows: Vec<_> = offers
        .unwrap_or_default()
        .iter()
        .enumerate()
        .map(|(i, offer)| {
            row(i, offer, p).on_click(cx.listener(move |this, _, _, cx| this.toggle_offer(i, cx)))
        })
        .collect();
    let nothing = offers.is_some_and(<[Offer]>::is_empty);
    let start = ui::button("start", "Bắt đầu quét", Look::Solid, p)
        .h(px(48.))
        .px(px(40.))
        .rounded(px(24.));
    let start = if app.has_choice() {
        start.on_click(cx.listener(|this, _, w, cx| this.accept_choice(w, cx)))
    } else {
        ui::disabled(start)
    };
    let form =
        div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(640.))
            .px(px(24.))
            .pt(px(16.))
            .pb(px(32.))
            .gap(px(24.))
            // The picture gives way before the button does.
            .child(heading(first, window.viewport_size().height >= px(700.), p))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(rows)
                    .when(nothing, |this| {
                        this.child(div().text_center().text_color(p.muted).child(
                            "Mọi ổ đĩa đã có trong danh sách. Bạn vẫn thêm được từng thư mục.",
                        ))
                    })
                    .child(
                        div().flex().child(
                            ui::button("other-folder", "Chọn thư mục khác…", Look::Ghost, p)
                                .px(px(12.))
                                .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx))),
                        ),
                    ),
            )
            .child(div().flex().justify_center().child(start));
    let page = div()
        .relative()
        .flex()
        .flex_col()
        .min_h(relative(1.))
        .items_center()
        .justify_center()
        .child(form)
        .when(!first, |this| {
            this.child(
                ui::pressable("back", "Quay lại", p)
                    .absolute()
                    .top(px(12.))
                    .left(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(44.))
                    .rounded(px(22.))
                    .bg(p.card)
                    .shadow(ui::lift(p))
                    .tooltip(ui::tooltip("Quay lại"))
                    .child(ui::line_icon(glyph::BACK, 18., 2., p.ink))
                    .on_click(cx.listener(|this, _, w, cx| this.leave(w, cx))),
            )
        });
    scrolling("pick", page)
}

fn heading(first: bool, picture: bool, p: &Palette) -> Div {
    const BACK: &str =
        "M12 28q0-14 14-14h34q7 0 12 6l5 6h48q14 0 14 14v66q0 15-15 15H27q-15 0-15-15Z";
    const FRONT: &str = "M12 54q0-12 12-12h103q12 0 12 12v52q0 15-15 15H27q-15 0-15-15Z";
    let layer = |d: &str, color| {
        let body = format!(r#"<g transform="rotate(-6 75 65)"><path d="{d}"/></g>"#);
        ui::picture(&body, (150., 132.), color)
            .absolute()
            .size_full()
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .when(picture, |this| {
            this.child(
                div()
                    .relative()
                    .w(px(132.))
                    .h(px(116.))
                    .child(layer(BACK, p.art.small_back))
                    .child(layer(FRONT, p.art.small_front)),
            )
        })
        .child(
            div()
                .mt(px(8.))
                .mb(px(6.))
                .text_size(px(30.))
                .line_height(px(38.))
                .font_weight(FontWeight::BOLD)
                .child(if first {
                    "Bạn muốn xem nơi nào?"
                } else {
                    "Bạn muốn thêm nơi nào?"
                }),
        )
        .child(
            div()
                .text_center()
                .text_color(p.muted)
                .child("Quét chỉ đọc tên và dung lượng tệp. Không cần quyền quản trị."),
        )
}

fn row(index: usize, offer: &Offer, p: &Palette) -> ui::Press {
    let id = SharedString::from(format!("offer-{index}"));
    ui::pressable(id, format!("{}, {}", offer.title, offer.detail), p)
        .role(gpui_kit::Role::CheckBox)
        .aria_toggled(offer.on.into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.))
        .min_h(px(64.))
        .px(px(18.))
        .py(px(10.))
        .rounded(px(16.))
        .bg(if offer.on { p.selected } else { p.soft })
        .child(ui::check_box(offer.on, p))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(ui::one_line(offer.title.clone()).font_weight(FontWeight::SEMIBOLD))
                .child(
                    ui::one_line(offer.detail.clone())
                        .text_size(px(13.))
                        .text_color(p.muted),
                ),
        )
        .child(
            div()
                .flex_none()
                .text_color(p.muted)
                .child(offer.side.clone()),
        )
}
