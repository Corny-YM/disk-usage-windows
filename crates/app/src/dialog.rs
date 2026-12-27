//! Asking before anything goes to the Recycle Bin, and what came of it.

use diskusage_core::cleanup::{Level, RecycleError};
use diskusage_core::format;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Role, SharedString, TestSupportExt, Window, div, px,
};

use crate::app::{DiskUsage, NextButton, PreviousButton};
use crate::cleaning::{Dialog, Stage, Wanted, drive_of};
use crate::emptying;
use crate::model;
use crate::shell::DIALOG;
use crate::theme::Palette;
use crate::ui::{self, Look};

/// Kept items named one by one; the rest are only counted.
const NAMED: usize = 20;

pub fn render(
    dialog: &Dialog,
    p: &Palette,
    window: &Window,
    cx: &mut Context<DiskUsage>,
) -> AnyElement {
    let (heading, body, buttons) = match &dialog.stage {
        Stage::Checking | Stage::Ready => confirmation(dialog, p, cx),
        Stage::Moving(done) => moving(dialog, *done, p),
        Stage::Done => result(dialog, p, cx),
        Stage::Emptying(state) => emptying::parts(state, dialog, p, cx),
    };
    let tallest = window.viewport_size().height - px(100.);
    let sheet = div()
        .id("dialog")
        .test_support()
        .role(Role::AlertDialog)
        .aria_label(SharedString::from(heading.clone()))
        .key_context(DIALOG)
        .track_focus(&dialog.panel)
        .on_action(cx.listener(|this, _: &NextButton, w, cx| this.step_focus(true, w, cx)))
        .on_action(cx.listener(|this, _: &PreviousButton, w, cx| this.step_focus(false, w, cx)))
        .flex()
        .flex_col()
        .gap(px(16.))
        .w(px(480.))
        .max_h(tallest)
        .p(px(28.))
        .rounded(px(20.))
        .bg(p.dialog)
        .shadow(vec![
            ui::shadow(p.shadow, 2., 6., 0.),
            ui::shadow(p.shadow, 24., 60., 0.),
        ])
        .child(
            div()
                .flex_none()
                .text_size(px(22.))
                .line_height(px(28.))
                .font_weight(FontWeight::BOLD)
                .child(heading),
        )
        .children(body)
        .when(!buttons.is_empty(), |this| {
            this.child(div().flex().flex_none().gap(px(10.)).children(buttons))
        });
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .pt(px(40.))
        .flex()
        .items_center()
        .justify_center()
        // Nothing behind it can be pressed.
        .occlude()
        .bg(p.scrim)
        .child(sheet)
        .into_any_element()
}

/// Heading, body, buttons.
pub type Parts = (String, Vec<AnyElement>, Vec<AnyElement>);

fn confirmation(dialog: &Dialog, p: &Palette, cx: &mut Context<DiskUsage>) -> Parts {
    let drive = drive_of(&dialog.root);
    let ready = dialog.stage == Stage::Ready;
    let all = dialog.wanted.len();
    let going: Vec<&Wanted> = dialog.moving().collect();
    let total = sum(&going);
    let cancel = |label: &'static str, cx: &mut Context<DiskUsage>| {
        ui::button("cancel", label, Look::Soft, p)
            .track_focus(&dialog.first)
            .flex_1()
            .h(px(46.))
            .on_click(cx.listener(|this, _, w, cx| this.close_dialog(w, cx)))
            .into_any_element()
    };
    if ready && going.is_empty() {
        let mut body = vec![paragraph("Không có gì bị thay đổi.".into(), p)];
        body.extend(kept(dialog, &drive, false, p, cx));
        let heading = "Không chuyển được mục nào".to_owned();
        return (heading, body, vec![cancel("Đóng", cx)]);
    }

    let mut body = vec![paragraph(
        format!(
            "Bạn có thể khôi phục lại từ Thùng rác. {} chỉ được giải phóng khi bạn dọn sạch Thùng rác của {drive}.",
            format::bytes(total)
        ),
        p,
    )];
    let levels = Level::ALL.map(Some).into_iter().chain([None]);
    let mut lines: Vec<AnyElement> = Vec::new();
    for level in levels {
        let of_level: Vec<&Wanted> = going.iter().copied().filter(|w| w.level == level).collect();
        if !of_level.is_empty() {
            let name = level.map_or("Bạn tự chọn", model::level_name);
            let text = format!("{name}, {} mục", of_level.len());
            lines.push(line(text, sum(&of_level), false, p));
        }
    }
    if !dialog.kept.is_empty() {
        let staying: Vec<&Wanted> = dialog
            .kept
            .iter()
            .filter_map(|(i, _)| dialog.wanted.get(*i))
            .collect();
        let too_large = |(_, e): &(usize, RecycleError)| *e == RecycleError::TooLarge;
        let name = if dialog.kept.iter().all(too_large) {
            "Quá lớn cho Thùng rác"
        } else {
            "Giữ nguyên"
        };
        let text = format!("{name}, {} mục", staying.len());
        lines.push(line(text, sum(&staying), true, p));
    }
    body.push(
        div()
            .flex_none()
            .border_t_1()
            .border_color(p.line)
            .children(lines)
            .into_any_element(),
    );
    body.extend(kept(dialog, &drive, false, p, cx));
    if !ready {
        body.extend(ui::waiting(dialog.since.elapsed(), p).map(IntoElement::into_any_element));
    }

    let label = if ready {
        format!("Chuyển {} mục, {}", going.len(), format::bytes(total))
    } else {
        "Đang kiểm tra…".to_owned()
    };
    let go = ui::button("confirm", label, Look::Danger, p)
        .flex_basis(px(0.))
        .flex_grow(2.)
        .h(px(46.));
    let go = if ready {
        go.on_click(cx.listener(|this, _, w, cx| this.confirm(w, cx)))
    } else {
        ui::disabled(go)
    };
    (
        format!("Chuyển {all} mục vào Thùng rác?"),
        body,
        vec![cancel("Huỷ", cx), go.into_any_element()],
    )
}

fn moving(dialog: &Dialog, done: usize, p: &Palette) -> Parts {
    let all = dialog.wanted.len();
    let title = dialog.wanted.get(done).map_or("", |w| w.title.as_str());
    let line = if all > 1 {
        format!("Mục {} trên {all}: {title}", (done + 1).min(all))
    } else {
        title.to_owned()
    };
    (
        "Đang chuyển vào Thùng rác…".into(),
        vec![
            ui::one_line(line).text_color(p.muted).into_any_element(),
            progress(dialog, p),
        ],
        Vec::new(),
    )
}

/// How far the work of a dialog is, since when, and for how much longer.
pub fn progress(dialog: &Dialog, p: &Palette) -> AnyElement {
    let ran = dialog.since.elapsed();
    let ends = |left: String, right: String| {
        div()
            .flex()
            .justify_between()
            .gap(px(12.))
            .text_size(px(13.))
            .text_color(p.muted)
            .child(left)
            .child(right)
    };
    let Some((done, all)) = dialog.amount() else {
        return div().children(ui::waiting(ran, p)).into_any_element();
    };
    let amount = format!("{} trên {}", format::bytes(done), format::bytes(all));
    div()
        .flex()
        .flex_none()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .child(
                    div()
                        .text_size(px(28.))
                        .line_height(px(34.))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{}%", dialog.pace.percent())),
                )
                .child(amount),
        )
        .child(ui::progress_bar(Some(dialog.pace.part()), ran, p))
        .child(ends(ui::time_spent(ran), ui::time_left(&dialog.pace)))
        .into_any_element()
}

fn result(dialog: &Dialog, p: &Palette, cx: &mut Context<DiskUsage>) -> Parts {
    let drive = drive_of(&dialog.root);
    let all = dialog.wanted.len();
    let moved: Vec<&Wanted> = dialog.moving().collect();
    let heading = match moved.len() {
        0 => "Chưa chuyển được mục nào".to_owned(),
        n if n == all => format!("Đã chuyển {all} mục"),
        n => format!("Đã chuyển {n} trên {all} mục"),
    };
    let mut text = if moved.is_empty() {
        String::new()
    } else {
        format!(
            "{} đang nằm trong Thùng rác. Dọn sạch Thùng rác thì {drive} mới trống thêm.",
            format::bytes(dialog.moved_size())
        )
    };
    match dialog.kept.len() {
        0 => {}
        1 => text.push_str(" Một mục vẫn ở chỗ cũ."),
        n => text.push_str(&format!(" {n} mục vẫn ở chỗ cũ.")),
    }
    let mut body = vec![paragraph(text.trim_start().to_owned(), p)];
    body.extend(partly(dialog, p));
    body.extend(kept(dialog, &drive, true, p, cx));

    let mut buttons = Vec::new();
    if dialog.can_retry() {
        buttons.push(
            ui::button("retry-moving", "Thử lại", Look::Soft, p)
                .flex_1()
                .h(px(46.))
                .on_click(cx.listener(|this, _, w, cx| this.retry_moving(w, cx)))
                .into_any_element(),
        );
    }
    if !moved.is_empty() {
        buttons.push(
            ui::button("empty-bin", "Dọn sạch Thùng rác", Look::Soft, p)
                .flex_1()
                .h(px(46.))
                .on_click(cx.listener(|this, _, w, cx| this.ask_to_empty(w, cx)))
                .into_any_element(),
        );
    }
    buttons.push(
        ui::button("done", "Xong", Look::Solid, p)
            .track_focus(&dialog.first)
            .flex_1()
            .h(px(46.))
            .on_click(cx.listener(|this, _, w, cx| this.close_dialog(w, cx)))
            .into_any_element(),
    );
    (heading, body, buttons)
}

/// One box per cache that kept some files. Not a failure, so not in red.
fn partly(dialog: &Dialog, p: &Palette) -> Vec<AnyElement> {
    let boxes = dialog.partly.iter().filter_map(|(i, moved)| {
        let title = &dialog.wanted.get(*i)?.title;
        let (went, left) = (format::bytes(moved.size), format::bytes(moved.left));
        Some(
            div()
                .flex()
                .flex_none()
                .flex_col()
                .gap(px(2.))
                .px(px(16.))
                .py(px(12.))
                .rounded(px(14.))
                .bg(p.warn_bg)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{title}, đã chuyển {went}")),
                )
                .child(div().text_color(p.warn).child(format!(
                    "Còn {left} được giữ lại vì đang được dùng. Loại cache này luôn như vậy, bạn không cần làm gì."
                )))
                .into_any_element(),
        )
    });
    boxes.collect()
}

fn sum(items: &[&Wanted]) -> u64 {
    items.iter().map(|w| w.item.size).sum()
}

pub fn paragraph(text: String, p: &Palette) -> AnyElement {
    div()
        .flex_none()
        .text_color(p.muted)
        .child(text)
        .into_any_element()
}

fn line(text: String, size: u64, staying: bool, p: &Palette) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(16.))
        .h(px(41.))
        .border_b_1()
        .border_color(p.line)
        .when(staying, |this| this.text_color(p.warn))
        .child(ui::one_line(text).flex_1())
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::BOLD)
                .child(format::bytes(size)),
        )
        .into_any_element()
}

/// One box per item that stays, saying why and what to do about it.
fn kept(
    dialog: &Dialog,
    drive: &str,
    failed: bool,
    p: &Palette,
    cx: &mut Context<DiskUsage>,
) -> Option<AnyElement> {
    if dialog.kept.is_empty() {
        return None;
    }
    let (bg, ink) = if failed {
        (p.rise_bg, p.rise)
    } else {
        (p.warn_bg, p.warn)
    };
    let boxes = dialog.kept.iter().take(NAMED).filter_map(|(i, error)| {
        let wanted = dialog.wanted.get(*i)?;
        let size = format::bytes(wanted.item.size);
        let command = wanted
            .command
            .filter(|_| matches!(error, RecycleError::TooLarge | RecycleError::BinFull));
        let look = *error == RecycleError::TooLarge && command.is_none();
        let path = wanted.item.path.clone();
        let explorer = look.then(|| {
            div().flex().child(
                ui::pressable(format!("show-{i}"), "Mở trong Explorer", p)
                    .mt(px(4.))
                    .rounded(px(4.))
                    .text_color(p.link)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Mở trong Explorer")
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.reveal(vec![path.clone()], cx)),
                    ),
            )
        });
        let note = if failed {
            format!("{}, {size}", wanted.title)
        } else {
            format!("{} sẽ được giữ nguyên.", wanted.title)
        };
        Some(
            div()
                .flex()
                .flex_none()
                .flex_col()
                .gap(px(2.))
                .px(px(16.))
                .py(px(12.))
                .rounded(px(14.))
                .bg(bg)
                .child(div().font_weight(FontWeight::SEMIBOLD).child(note))
                .child(div().text_color(ink).child(explain(
                    error,
                    &size,
                    drive,
                    wanted.item.piecemeal,
                )))
                .children(command.map(|command| command_line(command, p)))
                .children(explorer),
        )
    });
    let boxes: Vec<_> = boxes.collect();
    let more = dialog.kept.len().saturating_sub(NAMED);
    Some(
        div()
            .id("kept")
            .flex()
            .flex_col()
            .flex_shrink(1.)
            .min_h(px(0.))
            .gap(px(8.))
            .overflow_y_scroll()
            .children(boxes)
            .when(more > 0, |this| {
                this.child(
                    div()
                        .flex_none()
                        .text_color(p.muted)
                        .child(format!("và {more} mục khác")),
                )
            })
            .into_any_element(),
    )
}

fn command_line(command: &'static str, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .child("Hãy chạy")
        .child(
            div()
                .px(px(6.))
                .rounded(px(5.))
                .bg(p.dialog)
                .font_family("Consolas")
                .text_size(px(13.))
                .child(command),
        )
}

/// Programs named in one sentence; more would only bury the point.
const PROGRAMS: usize = 3;

fn explain(error: &RecycleError, size: &str, drive: &str, piecemeal: bool) -> String {
    match error {
        RecycleError::TooLarge => {
            format!("Thùng rác của {drive} không chứa nổi {size} và app không xoá vĩnh viễn.")
        }
        RecycleError::BinFull => format!(
            "Thùng rác của {drive} sắp đầy. Chuyển thêm thì Windows xoá hẳn đồ cũ trong đó. Hãy xem và dọn Thùng rác trước."
        ),
        RecycleError::InUse(_) if piecemeal => {
            "Mọi file trong này đang được dùng. Hãy dọn lại sau khi khởi động lại máy.".into()
        }
        RecycleError::InUse(names) if !names.is_empty() => {
            let mut who = names[..names.len().min(PROGRAMS)].join(", ");
            if names.len() > PROGRAMS {
                who.push_str(" và chương trình khác");
            }
            format!("{who} đang dùng mục này. Đóng chương trình đó rồi thử lại.")
        }
        RecycleError::InUse(_) => {
            "Windows hoặc một chương trình đang dùng mục này. Hãy thử lại sau.".into()
        }
        other => format!("{other}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_say_what_to_do() {
        let say = |e: RecycleError| explain(&e, "41,2 GB", "ổ C:", false);
        assert_eq!(
            say(RecycleError::TooLarge),
            "Thùng rác của ổ C: không chứa nổi 41,2 GB và app không xoá vĩnh viễn."
        );
        assert!(say(RecycleError::InUse(vec!["a.exe".into()])).starts_with("a.exe đang"));
        let many = ["a", "b", "c", "d"].map(str::to_owned).to_vec();
        assert!(say(RecycleError::InUse(many)).starts_with("a, b, c và chương trình khác đang"));
        assert!(!say(RecycleError::InUse(Vec::new())).contains("Đóng"));
        assert!(say(RecycleError::Fresh).ends_with("24 giờ qua."));
    }
}
