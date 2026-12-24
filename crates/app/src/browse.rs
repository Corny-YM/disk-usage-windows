//! One folder at a time, largest first.

use std::ops::Range;

use diskusage_core::cleanup::Level;
use diskusage_core::format;
use diskusage_core::tree::{Node, NodeKind};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenuItem};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, MouseButton, SharedString, Stateful, TestSupportExt,
    Window, div, px, relative, uniform_list,
};

use crate::app::{
    DiskUsage, OpenRow, Place, RowDown, RowDownExtend, RowFirst, RowLast, RowUp, RowUpExtend,
    SelectAll,
};
use crate::cleaning::Ability;
use crate::drive::not_scanned;
use crate::model;
use crate::shell::LIST;
use crate::theme::{Palette, palette};
use crate::ui::{self, Look, glyph};

const ROW: f32 = 40.;
const SIZE_WIDTH: f32 = 108.;
const COUNT_WIDTH: f32 = 100.;

pub fn render(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> AnyElement {
    let Some(place) = app.place() else {
        return div().into_any_element();
    };
    let page = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .px(px(32.))
        .pt(px(12.))
        .pb(px(20.))
        .gap(px(12.));
    let Some(folder) = app.folder() else {
        let page = page.child(ui::title(place.name()));
        return if place.loading {
            page.into_any_element()
        } else {
            page.child(not_scanned(app, place, p, cx))
                .into_any_element()
        };
    };
    // Older scans keep large folders only, so the list ends early.
    let shallow = !place.live && folder.children.iter().all(|c| c.kind != NodeKind::Dir);
    let body = if shallow {
        rescan(app, place, p, cx).into_any_element()
    } else if folder.children.is_empty() {
        ui::empty("Thư mục trống", "Không có tệp nào chiếm chỗ ở đây.", p).into_any_element()
    } else {
        list(app, folder, p, cx)
    };
    page.child(header(app, place, folder, p, cx))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                // In the focus path even without a list, for the shortcuts.
                .when(shallow || folder.children.is_empty(), |this| {
                    this.track_focus(&app.list_focus)
                })
                .child(body),
        )
        .when(!app.browse.selection.rows.is_empty(), |this| {
            this.child(selection_bar(app, p, cx))
        })
        .into_any_element()
}

fn rescan(app: &DiskUsage, place: &Place, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let away = place.volume.is_none();
    let busy = app.scan.is_some();
    let detail = if away {
        "Lần quét trước chỉ giữ lại các thư mục lớn. Nơi này đang không có mặt nên chưa quét lại được."
    } else {
        "Lần quét trước chỉ giữ lại các thư mục lớn."
    };
    let label = format!("Quét {}", model::short_name(&place.root));
    ui::empty("Quét lại để xem chi tiết", detail, p).when(!away && !busy, |this| {
        this.child(
            ui::button("scan-here", label, Look::Solid, p)
                .on_click(cx.listener(|this, _, w, cx| this.scan_current(w, cx))),
        )
    })
}

fn header(
    app: &DiskUsage,
    place: &Place,
    folder: &Node,
    p: &Palette,
    cx: &mut Context<DiskUsage>,
) -> Div {
    let path = &app.browse.path;
    let up = ui::pressable("up", "Lên thư mục cha", p)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(44.))
        .rounded(px(22.))
        .bg(p.card)
        .shadow(ui::lift(p))
        .child(ui::line_icon(glyph::UP, 18., 2., p.ink));
    let up = if path.is_empty() {
        ui::disabled(up)
    } else {
        up.tooltip(ui::tooltip("Lên thư mục cha (Alt+↑)"))
            .on_click(cx.listener(|this, _, w, cx| this.folder_up(w, cx)))
    };
    let mut trail: Vec<AnyElement> = Vec::new();
    for (i, crumb) in model::crumbs(&place.root, path).into_iter().enumerate() {
        if i > 0 {
            trail.push(div().flex_none().child("›").into_any_element());
        }
        let text = crumb.text.clone();
        trail.push(match crumb.keep {
            Some(keep) => {
                let ink = p.ink;
                ui::pressable(format!("crumb-{i}"), format!("Mở {text}"), p)
                    .min_w_0()
                    .rounded(px(4.))
                    .hover(move |s| s.text_color(ink))
                    .child(ui::one_line(text))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        let path = this.browse.path[..keep.min(this.browse.path.len())].to_vec();
                        this.open_folder(path, w, cx);
                    }))
                    .into_any_element()
            }
            None => ui::one_line(text).into_any_element(),
        });
    }
    let name = path.last().cloned().unwrap_or_else(|| place.name());
    let heading = div().id("folder-name").child(
        ui::one_line(name.clone())
            .text_size(px(22.))
            .line_height(px(28.))
            .font_weight(FontWeight::BOLD),
    );
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(14.))
        .child(up)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .when(!trail.is_empty(), |this| {
                    this.child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .text_size(px(13.))
                            .text_color(p.muted)
                            .children(trail),
                    )
                })
                .child(ui::long_name(heading, &name)),
        )
        .child(
            div()
                .flex_none()
                .text_size(px(22.))
                .line_height(px(28.))
                .font_weight(FontWeight::BOLD)
                .child(format::bytes(folder.size)),
        )
}

/// The four columns, shared by the head and the rows.
fn columns(cells: [AnyElement; 4]) -> Div {
    let [name, share, size, count] = cells;
    let cell = || div().px(px(12.)).min_w_0();
    div()
        .flex()
        .items_center()
        .child(cell().flex_basis(relative(0.)).flex_grow(46.).child(name))
        .child(cell().flex_basis(relative(0.)).flex_grow(26.).child(share))
        .child(
            cell()
                .flex_none()
                .w(px(SIZE_WIDTH))
                .text_right()
                .child(size),
        )
        .child(
            cell()
                .flex_none()
                .w(px(COUNT_WIDTH))
                .text_right()
                .child(count),
        )
}

fn list(app: &DiskUsage, folder: &Node, p: &Palette, cx: &mut Context<DiskUsage>) -> AnyElement {
    let head = ["Tên", "Tỉ lệ trong thư mục", "Dung lượng", "Số tệp"]
        .map(|text| ui::one_line(text).into_any_element());
    let view = cx.entity();
    let accent = p.accent;
    let rows = uniform_list("rows", folder.children.len(), cx.processor(rows))
        .track_scroll(&app.browse.scroll)
        .size_full();
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .child(
            columns(head)
                .flex_none()
                .h(px(33.))
                .text_size(px(12.))
                .text_color(p.muted)
                .border_b_1()
                .border_color(p.line),
        )
        .child(
            div()
                .id("list")
                .test_support()
                .role(gpui_kit::Role::Grid)
                .aria_label("Thư mục và tệp")
                .key_context(LIST)
                .track_focus(&app.list_focus)
                .on_action(cx.listener(|this, _: &OpenRow, w, cx| {
                    if let Some(row) = this.browse.selection.cursor {
                        this.open_row(row, w, cx);
                    }
                }))
                .on_action(cx.listener(|this, _: &RowUp, _, cx| this.move_cursor(-1, false, cx)))
                .on_action(cx.listener(|this, _: &RowDown, _, cx| this.move_cursor(1, false, cx)))
                .on_action(cx.listener(|this, _: &RowUpExtend, _, cx| {
                    this.move_cursor(-1, true, cx);
                }))
                .on_action(cx.listener(|this, _: &RowDownExtend, _, cx| {
                    this.move_cursor(1, true, cx);
                }))
                .on_action(cx.listener(|this, _: &RowFirst, _, cx| {
                    this.move_cursor(isize::MIN, false, cx);
                }))
                .on_action(cx.listener(|this, _: &RowLast, _, cx| {
                    this.move_cursor(isize::MAX, false, cx);
                }))
                .on_action(cx.listener(|this, _: &SelectAll, _, cx| this.select_all(cx)))
                .relative()
                .flex_1()
                .min_h_0()
                .rounded(px(10.))
                .border_1()
                .border_color(accent.opacity(0.))
                .focus_visible(move |s| s.border_color(accent))
                .child(rows)
                .vertical_scrollbar(&app.browse.scroll)
                .context_menu(move |menu, _, cx| {
                    let (show, copy, recycle) = (view.clone(), view.clone(), view.clone());
                    let ability = view.read(cx).can_recycle_selected();
                    menu.item(
                        PopupMenuItem::new("Mở trong Explorer")
                            .on_click(move |_, _, cx| show.update(cx, DiskUsage::reveal_selected)),
                    )
                    .item(
                        PopupMenuItem::new("Sao chép đường dẫn")
                            .on_click(move |_, _, cx| copy.update(cx, DiskUsage::copy_paths)),
                    )
                    .when(ability != Ability::Hidden, |menu| {
                        menu.item(
                            PopupMenuItem::new("Chuyển vào Thùng rác")
                                .disabled(ability != Ability::Yes)
                                .on_click(move |_, window, cx| {
                                    recycle.update(cx, |app, cx| app.ask_for_selected(window, cx));
                                }),
                        )
                    })
                }),
        )
        .into_any_element()
}

fn rows(
    app: &mut DiskUsage,
    range: Range<usize>,
    _: &mut Window,
    cx: &mut Context<DiskUsage>,
) -> Vec<Stateful<Div>> {
    let p = palette(cx);
    let Some(folder) = app.folder() else {
        return Vec::new();
    };
    let largest = folder.children.first().map_or(1, |c| c.size).max(1);
    let shown = range.filter_map(|i| Some((i, folder.children.get(i)?)));
    shown
        .map(|(i, node)| row(app, i, node, largest, &p, cx))
        .collect()
}

fn row(
    app: &DiskUsage,
    index: usize,
    node: &Node,
    largest: u64,
    p: &Palette,
    cx: &Context<DiskUsage>,
) -> Stateful<Div> {
    let selected = app.browse.selection.contains(index);
    let current = app.browse.selection.cursor == Some(index);
    let (icon, name, bar) = match node.kind {
        NodeKind::Dir => (
            ui::solid_icon(glyph::FOLDER, 20., p.folder),
            node.name.clone(),
            p.accent,
        ),
        NodeKind::File => (
            ui::line_icon(glyph::FILE, 20., 1.5, p.muted),
            node.name.clone(),
            p.accent,
        ),
        NodeKind::Other => (
            ui::line_icon(glyph::STACK, 20., 1.5, p.muted),
            "Các mục nhỏ hơn".into(),
            p.parts[4],
        ),
    };
    let grouped = node.kind == NodeKind::Other;
    let count = match node.kind {
        NodeKind::File => String::new(),
        _ => format::count(node.files),
    };
    let share = (node.size as f64 / largest as f64) as f32;
    let cells = [
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(icon)
            .child(ui::one_line(name.clone()).when(grouped, |this| this.text_color(p.muted)))
            .children(label(app, node, p))
            .into_any_element(),
        div()
            .h(px(8.))
            .w(relative(share))
            .min_w(px(4.))
            .rounded(px(4.))
            .bg(bar)
            .into_any_element(),
        ui::one_line(format::bytes(node.size)).into_any_element(),
        ui::one_line(count).text_color(p.muted).into_any_element(),
    ];
    let hover = p.hover;
    let label = SharedString::from(format!("{name}, {}", format::bytes(node.size)));
    let element = columns(cells)
        .id(("row", index))
        .role(gpui_kit::Role::Row)
        .aria_label(label)
        .aria_selected(selected)
        .h(px(ROW))
        .w_full()
        .rounded(px(10.))
        .border_1()
        .border_color(if current {
            p.accent.opacity(0.6)
        } else {
            p.accent.opacity(0.)
        })
        .map(|this| {
            if selected {
                this.bg(p.selected)
            } else {
                this.hover(move |s| s.bg(hover))
            }
        })
        .on_click(
            cx.listener(move |this, event: &gpui_kit::ClickEvent, w, cx| {
                let keys = event.modifiers();
                if event.click_count() == 2 {
                    this.open_row(index, w, cx);
                } else {
                    this.click_row(index, keys.shift, keys.control, cx);
                }
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, _, cx| {
                // The menu acts on the selection, so it must hold this row.
                if !this.browse.selection.contains(index) {
                    this.click_row(index, false, false, cx);
                }
            }),
        );
    ui::long_name(element, &name)
}

/// How safe a row is to clean, or why it may not be touched.
fn label(app: &DiskUsage, node: &Node, p: &Palette) -> Option<Div> {
    let advice = app.place()?.offers.advice.as_ref()?;
    if node.kind == NodeKind::Other {
        return None;
    }
    let mut names: Vec<&str> = app.browse.path.iter().map(String::as_str).collect();
    names.push(&node.name);
    let (text, color) = if let Some(shield) = advice.shield(&names) {
        (format!("{shield}, được bảo vệ"), p.muted)
    } else {
        let level = advice.suggestion(&names)?.level;
        let color = match level {
            Level::Safe => p.fall,
            Level::Rebuildable => p.link,
            Level::Review => p.warn,
        };
        (model::level_name(level).to_owned(), color)
    };
    Some(
        ui::one_line(text)
            .flex_shrink(3.)
            .text_size(px(12.))
            .text_color(color),
    )
}

fn selection_bar(app: &DiskUsage, p: &Palette, cx: &mut Context<DiskUsage>) -> Div {
    let nodes = app.selected_nodes();
    let total: u64 = nodes.iter().map(|n| n.size).sum();
    let text = format!(
        "{} mục đã chọn, {}",
        format::count(nodes.len() as u64),
        format::bytes(total)
    );
    let ability = app.can_recycle_selected();
    let why = match &ability {
        Ability::No(why) => Some(why.clone()),
        _ => None,
    };
    let words = div()
        .flex_1()
        .min_w_0()
        .child(ui::one_line(text).font_weight(FontWeight::BOLD))
        .children(why.map(|why| {
            ui::one_line(why)
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(p.muted)
        }));
    let recycle = ui::button("recycle", "Chuyển vào Thùng rác", Look::Danger, p).px(px(18.));
    let recycle = match ability {
        Ability::Hidden => None,
        Ability::No(_) => Some(ui::disabled(recycle)),
        Ability::Yes => {
            Some(recycle.on_click(cx.listener(|this, _, w, cx| this.ask_for_selected(w, cx))))
        }
    };
    ui::floating_bar(p)
        .child(words)
        .child(
            ui::button("clear", "Bỏ chọn", Look::Ghost, p)
                .px(px(16.))
                .text_color(p.muted)
                .on_click(cx.listener(|this, _, w, cx| this.clear_selection(w, cx))),
        )
        .child(
            ui::button("reveal", "Mở trong Explorer", Look::Soft, p)
                .px(px(18.))
                .on_click(cx.listener(|this, _, _, cx| this.reveal_selected(cx))),
        )
        .children(recycle)
}
