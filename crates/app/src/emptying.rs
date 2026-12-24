//! Emptying the Recycle Bin, the one thing in this app that cannot be undone.
//! Only ever after the user has seen what is in it and said yes.

use std::io;

use diskusage_core::format;
use diskusage_core::platform::BinContents;
use gpui_kit::prelude::*;
use gpui_kit::{Context, FontWeight, Window, div, px};

use crate::app::{DiskUsage, present_volume};
use crate::cleaning::{Dialog, Stage};
use crate::dialog::{Parts, paragraph};
use crate::theme::Palette;
use crate::ui::{self, Look};

/// The Recycle Bins of this computer; tests put something else here.
#[derive(Clone, Copy)]
pub struct Bin {
    pub read: fn() -> Option<BinContents>,
    pub empty: fn() -> io::Result<()>,
}

impl Bin {
    #[cfg(not(test))]
    pub const REAL: Self = Self {
        read: diskusage_core::platform::bin_contents,
        empty: diskusage_core::platform::empty_recycle_bin,
    };
    /// No test may ever get at the real one.
    #[cfg(test)]
    pub const REAL: Self = Self {
        read: || None,
        empty: || Err(io::ErrorKind::Unsupported.into()),
    };
}

/// Where emptying stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Emptying {
    Looking,
    /// Waiting for a yes to deleting this.
    Ready(BinContents),
    /// Could not find out what is in there, so nothing is offered.
    Unknown,
    Working,
    Done {
        freed: u64,
        /// What is in there now, if known.
        left: Option<BinContents>,
        error: Option<String>,
    },
}

impl DiskUsage {
    /// Look how full the bins are, for the button on the cleanup screen.
    pub fn look_in_bin(&mut self, cx: &mut Context<Self>) {
        let read = self.bin.read;
        let work = on_own_thread(read, cx);
        cx.spawn(async move |this, cx| {
            let contents = work.await.flatten();
            this.update(cx, |this, cx| {
                this.in_bin = contents;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Open the question, also in place of a finished dialog.
    pub fn ask_to_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialog.as_ref().is_some_and(|d| d.stage != Stage::Done) {
            return;
        }
        let stage = Stage::Emptying(Emptying::Looking);
        let number = self.open_dialog(String::new(), stage, Vec::new(), window, cx);
        // Seen now, not when the screen was opened: this is what gets deleted.
        let work = on_own_thread(self.bin.read, cx);
        cx.spawn(async move |this, cx| {
            let contents = work.await.flatten();
            this.update(cx, |this, cx| {
                this.in_bin = contents;
                if let Some(dialog) = this.dialog_numbered(number) {
                    dialog.stage =
                        Stage::Emptying(contents.map_or(Emptying::Unknown, Emptying::Ready));
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The red button.
    pub fn empty_bin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        let Stage::Emptying(Emptying::Ready(before)) = dialog.stage else {
            return;
        };
        dialog.stage = Stage::Emptying(Emptying::Working);
        let number = dialog.number;
        window.focus(&dialog.panel, cx);
        cx.notify();
        let Bin { read, empty } = self.bin;
        let work = on_own_thread(move || (empty(), read()), cx);
        let roots: Vec<String> = self.places.iter().map(|p| p.root.clone()).collect();
        cx.spawn_in(window, async move |this, cx| {
            let (result, left) = match work.await {
                Some((result, left)) => (result.map_err(|e| e.to_string()), left),
                None => (Err("Lỗi bên trong app".to_owned()), None),
            };
            // Free space has changed, perhaps on every drive.
            let volumes = cx.background_spawn(async move {
                let with_volume = |root: String| (present_volume(&root), root);
                roots.into_iter().map(with_volume).collect::<Vec<_>>()
            });
            let volumes = volumes.await;
            this.update_in(cx, |this, window, cx| {
                for (volume, root) in volumes {
                    if let Some(place) = this.places.iter_mut().find(|p| p.root == root) {
                        place.set_volume(volume);
                    }
                }
                this.in_bin = left;
                if let Some(dialog) = this.dialog_numbered(number) {
                    let after = match (&result, left) {
                        (_, Some(left)) => left.size,
                        (Ok(()), None) => 0,
                        (Err(_), None) => before.size,
                    };
                    dialog.stage = Stage::Emptying(Emptying::Done {
                        freed: before.size.saturating_sub(after),
                        left,
                        error: result.err(),
                    });
                    let first = dialog.first.clone();
                    window.focus(&first, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// `None` when it crashed. A thread of its own: COM's settings stay with one.
fn on_own_thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    cx: &Context<DiskUsage>,
) -> gpui_kit::Task<Option<T>> {
    cx.background_spawn(async move { std::thread::spawn(work).join().ok() })
}

pub fn parts(state: &Emptying, dialog: &Dialog, p: &Palette, cx: &mut Context<DiskUsage>) -> Parts {
    let close = |label: &'static str, look, cx: &mut Context<DiskUsage>| {
        ui::button("cancel", label, look, p)
            .track_focus(&dialog.first)
            .flex_1()
            .h(px(46.))
            .on_click(cx.listener(|this, _, w, cx| this.close_dialog(w, cx)))
            .into_any_element()
    };
    let look_inside = |cx: &mut Context<DiskUsage>| {
        let link = ui::pressable("open-bin", "Mở Thùng rác xem trước", p)
            .rounded(px(4.))
            .text_color(p.link)
            .font_weight(FontWeight::SEMIBOLD)
            .child("Mở Thùng rác xem trước")
            .on_click(cx.listener(|this, _, _, cx| this.show_recycle_bin(cx)));
        div().flex().flex_none().child(link).into_any_element()
    };
    let ask = || "Dọn sạch Thùng rác?".to_owned();
    match state {
        Emptying::Looking => (
            ask(),
            vec![paragraph("Đang xem trong Thùng rác có gì…".into(), p)],
            vec![close("Huỷ", Look::Soft, cx)],
        ),
        Emptying::Unknown => (
            ask(),
            vec![
                paragraph(
                    "App không xem được trong Thùng rác có gì nên không dám xoá. Bạn mở Thùng rác để tự dọn nhé."
                        .into(),
                    p,
                ),
                look_inside(cx),
            ],
            vec![close("Đóng", Look::Soft, cx)],
        ),
        Emptying::Ready(contents) if contents.items == 0 => (
            "Thùng rác đang trống".into(),
            vec![paragraph("Không có gì để dọn.".into(), p)],
            vec![close("Đóng", Look::Solid, cx)],
        ),
        Emptying::Ready(contents) => {
            let size = format::bytes(contents.size);
            let text = format!(
                "Xoá hẳn {} mục, {size}, trong Thùng rác của mọi ổ đĩa, gồm cả những thứ bạn xoá từ trước hoặc xoá ngoài app này. Không khôi phục lại được.",
                format::count(contents.items),
            );
            let go = ui::button("empty", format!("Xoá hẳn {size}"), Look::Danger, p)
                .flex_basis(px(0.))
                .flex_grow(2.)
                .h(px(46.))
                .on_click(cx.listener(|this, _, w, cx| this.empty_bin(w, cx)));
            (
                ask(),
                vec![paragraph(text, p), look_inside(cx)],
                vec![close("Huỷ", Look::Soft, cx), go.into_any_element()],
            )
        }
        Emptying::Working => (
            "Đang dọn sạch Thùng rác…".into(),
            vec![paragraph("Nhiều file thì có thể mất vài phút.".into(), p)],
            Vec::new(),
        ),
        Emptying::Done { freed, left, error } => {
            let (heading, text) = outcome(*freed, *left, error.as_deref());
            (
                heading,
                vec![paragraph(text, p)],
                vec![close("Xong", Look::Solid, cx)],
            )
        }
    }
}

fn outcome(freed: u64, left: Option<BinContents>, error: Option<&str>) -> (String, String) {
    let freed_text = format!("Đã giải phóng {}.", format::bytes(freed));
    match (left.filter(|left| left.items > 0), error) {
        (Some(left), _) => {
            let rest = format!(
                "Còn {} mục, {}, Windows chưa xoá được, thường là vì đang được dùng.",
                format::count(left.items),
                format::bytes(left.size)
            );
            if freed == 0 {
                ("Chưa dọn được Thùng rác".into(), rest)
            } else {
                (
                    "Đã dọn một phần Thùng rác".into(),
                    format!("{freed_text} {rest}"),
                )
            }
        }
        // Windows also complains when there was nothing left to do.
        (None, Some(error)) if left.is_none() => (
            "Chưa dọn được Thùng rác".into(),
            format!("Windows báo lỗi: {error}"),
        ),
        _ => ("Đã dọn sạch Thùng rác".into(), freed_text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_became_of_it() {
        let holds = |items, size| Some(BinContents { items, size });
        let heading = |freed, left, error| outcome(freed, left, error).0;
        assert_eq!(heading(9, holds(0, 0), None), "Đã dọn sạch Thùng rác");
        assert_eq!(heading(9, holds(0, 0), Some("x")), "Đã dọn sạch Thùng rác");
        assert_eq!(heading(9, holds(1, 5), None), "Đã dọn một phần Thùng rác");
        assert_eq!(heading(0, holds(1, 5), None), "Chưa dọn được Thùng rác");
        assert_eq!(heading(0, None, Some("x")), "Chưa dọn được Thùng rác");
    }
}
