//! When to scan by itself, and what.

use diskusage_core::format;
use diskusage_core::settings::Schedule;
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FontWeight, Role, SharedString, div, px, relative};

use crate::app::{DiskUsage, now};
use crate::shell::scrolling;
use crate::theme::Palette;
use crate::ui::{self, Look};

/// What the screen shows until it is saved.
#[derive(Default)]
pub struct Plan {
    pub draft: Schedule,
    pub saving: bool,
    pub error: Option<String>,
    /// When each scheduled place was last scanned by itself, by its path.
    pub last: Vec<(String, i64)>,
}

/// Why this cannot be saved, if it cannot.
pub fn missing(schedule: &Schedule) -> Option<&'static str> {
    if !schedule.enabled {
        None
    } else if schedule.hours.is_empty() {
        Some("Chọn ít nhất một giờ để tự quét.")
    } else if schedule.places.is_empty() {
        Some("Chọn ít nhất một nơi để tự quét.")
    } else {
        None
    }
}

fn summary(schedule: &Schedule) -> String {
    if !schedule.enabled {
        return "Chỉ quét khi bạn bấm nút Quét.".into();
    }
    if let Some(missing) = missing(schedule) {
        return missing.into();
    }
    if schedule.hours.len() == 24 {
        return "Quét mỗi giờ một lần.".into();
    }
    let hours: Vec<String> = schedule.hours.iter().map(|&h| hour_name(h)).collect();
    format!("Quét mỗi ngày lúc {}.", hours.join(", "))
}

fn hour_name(hour: u8) -> String {
    format!("{hour:02}:00")
}

pub fn render(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> AnyElement {
    let draft = &app.plan.draft;
    let on = draft.enabled;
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
                .items_center()
                .gap(px(20.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(ui::title("Lịch tự quét"))
                        .child(
                            div()
                                .text_color(p.muted)
                                .child("Chạy nền kể cả khi app đang đóng"),
                        ),
                )
                .child(
                    switch(on, p).on_click(cx.listener(|this, _, _, cx| this.toggle_schedule(cx))),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(22.))
                .when(!on, |this| this.opacity(0.45))
                .child(hours(draft, p, cx))
                .child(places(app, p, cx)),
        )
        .child(footer(app, p, cx));
    scrolling("schedule", page)
}

fn switch(on: bool, p: &Palette) -> ui::Press {
    ui::pressable("schedule-on", "Lịch tự quét", p)
        .role(Role::Switch)
        .aria_toggled(on.into())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(44.))
        .w(px(66.))
        .rounded(px(22.))
        .child(
            div()
                .flex()
                .when(on, |this| this.justify_end())
                .w(px(48.))
                .h(px(26.))
                .p(px(3.))
                .rounded(px(13.))
                .bg(if on { p.switch_on } else { p.switch_off })
                .child(div().size(px(20.)).rounded(px(10.)).bg(p.knob)),
        )
}

fn heading(text: &'static str) -> Div {
    div()
        .text_size(px(15.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// Off means there is nothing to choose: such buttons are only a picture.
fn press_when(on: bool, press: ui::Press) -> ui::Press {
    if on {
        press
    } else {
        press.tab_stop(false).cursor_default()
    }
}

fn hours(draft: &Schedule, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let buttons = (0..24_u8).map(|hour| {
        let on = draft.hours.contains(&hour);
        let name = hour_name(hour);
        let hover = p.ink.opacity(0.16);
        let button = ui::pressable(format!("hour-{hour}"), name.clone(), p)
            .aria_toggled(on.into())
            .flex()
            .items_center()
            .justify_center()
            .h(px(44.))
            .rounded(px(13.))
            .map(|this| {
                if on {
                    this.bg(p.solid)
                        .text_color(p.on_solid)
                        .font_weight(FontWeight::SEMIBOLD)
                } else {
                    this.bg(p.ink.opacity(0.08))
                        .when(draft.enabled, |this| this.hover(move |s| s.bg(hover)))
                }
            })
            .child(name);
        press_when(draft.enabled, button).when(draft.enabled, |this| {
            this.on_click(cx.listener(move |this, _, _, cx| this.toggle_hour(hour, cx)))
        })
    });
    let buttons: Vec<_> = buttons.collect();
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(heading("Giờ quét mỗi ngày"))
        .child(div().grid().grid_cols(8).gap(px(8.)).children(buttons))
}

fn places(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let draft = &app.plan.draft;
    let line = |id: SharedString, label: String, side: String, on: bool| {
        let row = ui::pressable(id, format!("{label}. {side}"), p)
            .role(Role::CheckBox)
            .aria_toggled(on.into())
            .flex()
            .items_center()
            .gap(px(14.))
            .h(px(48.))
            .px(px(6.))
            .rounded(px(8.))
            .child(ui::check_box(on, p))
            .child(ui::one_line(label).flex_1())
            .child(
                div()
                    .flex_none()
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .child(side),
            );
        press_when(draft.enabled, row)
    };
    let rows = app.places.iter().enumerate().map(|(i, place)| {
        let root = place.root.clone();
        let last = app.plan.last.iter().find(|(r, _)| *r == root);
        let side = match last {
            Some(&(_, at)) => {
                let text = format::date_time(at);
                let time = text.rsplit(' ').next().unwrap_or_default();
                format!("Lần gần nhất: {time} {}", format::day(at, now()))
            }
            None => "Chưa tự quét lần nào".to_owned(),
        };
        let on = draft.places.contains(&root);
        let id = SharedString::from(format!("auto-{i}"));
        let row = line(id, root.clone(), side, on).when(draft.enabled, |this| {
            this.on_click(cx.listener(move |this, _, _, cx| this.toggle_auto(&root, cx)))
        });
        div().border_b_1().border_color(p.line).child(row)
    });
    let rows: Vec<_> = rows.collect();
    let battery = line(
        "battery".into(),
        "Không quét khi laptop đang chạy bằng pin".into(),
        String::new(),
        draft.skip_on_battery,
    )
    .when(draft.enabled, |this| {
        this.on_click(cx.listener(|this, _, _, cx| this.toggle_battery(cx)))
    });
    div()
        .flex()
        .flex_col()
        .child(heading("Nơi quét").mb(px(4.)))
        .children(rows)
        .child(battery)
}

fn footer(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let plan = &app.plan;
    let (note, color) = match &plan.error {
        Some(error) => (error.clone(), p.rise),
        None if app.schedule_changed() => ("Chưa lưu.".into(), p.muted),
        None => (
            "Máy tắt hoặc ngủ đúng giờ đó thì quét bù khi bật lại.".into(),
            p.muted,
        ),
    };
    let label = if plan.saving {
        "Đang lưu…"
    } else {
        "Lưu lịch"
    };
    let save = ui::button("save-schedule", label, Look::Solid, p)
        .h(px(46.))
        .rounded(px(23.))
        .px(px(32.));
    let save = if app.can_save_schedule() {
        save.on_click(cx.listener(|this, _, w, cx| this.save_schedule(w, cx)))
    } else {
        ui::disabled(save)
    };
    div().flex().flex_1().items_end().child(
        div()
            .flex()
            .w_full()
            .items_center()
            .gap(px(20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(summary(&plan.draft)),
                    )
                    .child(div().text_size(px(13.)).text_color(color).child(note)),
            )
            .child(save),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_will_happen() {
        let mut s = Schedule::default();
        assert_eq!(summary(&s), "Chỉ quét khi bạn bấm nút Quét.");
        assert!(missing(&s).is_none());
        s.enabled = true;
        assert!(summary(&s).contains("một giờ"));
        s.hours = vec![9, 21];
        assert!(summary(&s).contains("một nơi"));
        s.places = vec!["D:\\".into()];
        assert_eq!(summary(&s), "Quét mỗi ngày lúc 09:00, 21:00.");
        s.hours = (0..24).collect();
        assert_eq!(summary(&s), "Quét mỗi giờ một lần.");
    }
}
