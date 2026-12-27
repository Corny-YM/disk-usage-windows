//! Pieces every screen uses: icons, buttons, shapes, focus rings.

use std::time::Duration;

use diskusage_core::format;
use diskusage_core::pace::Pace;
use gpui_kit::base::ObservedElement;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, BoxShadow, Div, FontWeight, Hsla, Path, PathBuilder, Pixels, Role, SharedString,
    Stateful, Svg, TestSupportExt, Window, div, point, px, relative, svg,
};

use crate::theme::Palette;

/// Outlines drawn in a 24 by 24 box.
pub mod glyph {
    pub const DRIVE: &str = "M5.5 5.5A2 2 0 0 1 7.3 4.3h9.4a2 2 0 0 1 1.8 1.2L21.5 13v4.5a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2V13ZM2.5 13h19M17 16.3h.1";
    pub const BROWSE: &str = "M3 7a2.5 2.5 0 0 1 2.5-2.5h3.7a2 2 0 0 1 1.5.7l1.2 1.4h6.6A2.5 2.5 0 0 1 21 9.1V17a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17Z";
    pub const CHANGES: &str = "M5 20v-6M12 20V4M19 20V10";
    pub const CLEAN: &str = "M11 4.5 12.7 9a3 3 0 0 0 1.8 1.8l4.5 1.7-4.5 1.7a3 3 0 0 0-1.8 1.8L11 20.5 9.3 16a3 3 0 0 0-1.8-1.8L3 12.5l4.5-1.7A3 3 0 0 0 9.3 9ZM19 3.5v4M21 5.5h-4";
    pub const CLOCK: &str = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18ZM12 7.5V12l3 2";
    pub const PLUS: &str = "M12 5v14M5 12h14";
    pub const UP: &str = "M12 19V5M6 11l6-6 6 6";
    pub const BACK: &str = "M19 12H5M11 6l-6 6 6 6";
    pub const RISE: &str = "M7 17 17 7M9 7h8v8";
    pub const FALL: &str = "M7 7l10 10M17 9v8H9";
    pub const CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
    pub const CLOSE: &str = "M6 6l12 12M18 6L6 18";
    pub const FILE: &str =
        "M6.5 3h7L19 8.5V19a2 2 0 0 1-2 2H6.5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM13.5 3v5.5H19";
    pub const STACK: &str = "M8 6.5V4a1.5 1.5 0 0 1 1.5-1.5h9A1.5 1.5 0 0 1 20 4v12a1.5 1.5 0 0 1-1.5 1.5H16M5.5 6.5h9A1.5 1.5 0 0 1 16 8v12a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 4 20V8a1.5 1.5 0 0 1 1.5-1.5Z";
    pub const MINIMIZE: &str = "M6.5 12h11";
    pub const MAXIMIZE: &str =
        "M7.5 6.5h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1Z";
    pub const RESTORE: &str = "M7 9h7a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1ZM9.5 6.5h6a2 2 0 0 1 2 2v6";

    pub const CLOSE_WINDOW: &str = "M7 7l10 10M17 7L7 17";

    pub const PLAY: &str =
        "M7 4.5v15a1 1 0 0 0 1.5.86l12-7.5a1 1 0 0 0 0-1.72l-12-7.5A1 1 0 0 0 7 4.5Z";
    pub const FOLDER: &str = "M2 6.3A2.3 2.3 0 0 1 4.3 4h4.5c.6 0 1.1.2 1.5.6L12 6.2h7.7A2.3 2.3 0 0 1 22 8.5V18a2.5 2.5 0 0 1-2.5 2.5h-15A2.5 2.5 0 0 1 2 18Z";
    pub const FOLDER_FRONT: &str = "M2 11A1.8 1.8 0 0 1 3.8 9.2h16.4A1.8 1.8 0 0 1 22 11v7a2.5 2.5 0 0 1-2.5 2.5h-15A2.5 2.5 0 0 1 2 18Z";
}

pub fn line_icon(d: &str, size: f32, stroke: f32, color: Hsla) -> Svg {
    let data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>"#
    );
    svg()
        .data(data.as_bytes())
        .flex_none()
        .size(px(size))
        .text_color(color)
}

pub fn solid_icon(d: &str, size: f32, color: Hsla) -> Svg {
    picture(&format!(r#"<path d="{d}"/>"#), (24., 24.), color)
        .flex_none()
        .size(px(size))
}

/// One colour of a picture; stack several for more.
pub fn picture(body: &str, view: (f32, f32), color: Hsla) -> Svg {
    let data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {} {}">{body}</svg>"#,
        view.0, view.1
    );
    svg().data(data.as_bytes()).text_color(color)
}

/// The app's own mark, in the title bar.
pub fn app_mark(p: &Palette) -> Div {
    div()
        .relative()
        .size(px(18.))
        .child(solid_icon(glyph::FOLDER, 18., p.accent).absolute())
        .child(solid_icon(glyph::FOLDER_FRONT, 18., p.art.small_front).absolute())
}

/// Drawn inside the button: outside, it would shine through see-through ones.
pub fn ring(p: &Palette) -> Vec<BoxShadow> {
    vec![
        shadow(p.window_top, 0., 0., 3.).inset(),
        shadow(p.accent, 0., 0., 2.).inset(),
    ]
}

/// The gentle shadow under raised things.
pub fn lift(p: &Palette) -> Vec<BoxShadow> {
    vec![shadow(p.shadow, 1., 2., 0.), shadow(p.shadow, 5., 14., 0.)]
}

/// The stronger one under things floating above the page.
pub fn float(p: &Palette) -> Vec<BoxShadow> {
    vec![
        shadow(p.shadow, 2., 6., 0.),
        shadow(p.shadow.opacity(0.9), 14., 36., 0.),
    ]
}

pub fn shadow(color: Hsla, down: f32, blur: f32, spread: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(down)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}

/// Something to press. In tests it also records what the user would meet.
pub type Press = ObservedElement<Stateful<Div>>;

/// Reachable with Tab, pressed with Enter or Space, and read out by its label.
pub fn pressable(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    p: &Palette,
) -> Press {
    let ring = ring(p);
    let id = id.into();
    #[cfg(test)]
    let heard = id.clone();
    let press = div()
        .id(id)
        .test_support()
        .role(Role::Button)
        .aria_label(label)
        .tab_index(0)
        .cursor_pointer()
        .focus_visible(move |s| s.shadow(ring));
    // Keys reach only what has the focus, which tests cannot ask for directly.
    #[cfg(test)]
    let press = press.on_key_down(move |_, _, _| HEARD.set(Some(heard.clone())));
    press
}

#[cfg(test)]
thread_local! {
    /// The button that got the last key.
    pub static HEARD: std::cell::Cell<Option<SharedString>> = const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Solid,
    Soft,
    Ghost,
    /// Moves something to the Recycle Bin.
    Danger,
}

pub fn button(id: &'static str, label: impl Into<SharedString>, look: Look, p: &Palette) -> Press {
    let label = label.into();
    let (bg, fg) = match look {
        Look::Solid => (p.solid, p.on_solid),
        // See-through, to stand out on cards as well.
        Look::Soft => (p.ink.opacity(0.08), p.ink),
        Look::Ghost => (p.ink.opacity(0.), p.link),
        Look::Danger => (p.danger, p.on_danger),
    };
    let hover = match look {
        Look::Ghost => p.hover,
        Look::Soft => p.ink.opacity(0.14),
        Look::Solid | Look::Danger => bg.opacity(0.88),
    };
    pressable(id, label.clone(), p)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .h(px(44.))
        .px(px(20.))
        .rounded(px(22.))
        .bg(bg)
        .text_color(fg)
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .hover(move |s| s.bg(hover))
        .child(label)
}

/// Looks off and does nothing. Add no click handler to it.
pub fn disabled(button: Press) -> Press {
    button.tab_stop(false).cursor_not_allowed().opacity(0.4)
}

pub fn check_box(on: bool, p: &Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(20.))
        .rounded(px(4.))
        .border_1()
        .border_color(if on { p.solid } else { p.muted })
        .when(on, |this| {
            this.bg(p.solid)
                .child(line_icon(glyph::CHECK, 16., 3., p.on_solid))
        })
}

/// Floats at the bottom of a list with what is selected in it.
pub fn floating_bar(p: &Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(10.))
        .h(px(64.))
        .pl(px(24.))
        .pr(px(10.))
        .rounded(px(32.))
        .bg(p.card)
        .shadow(float(p))
}

pub fn tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
    let text = text.into();
    move |window, cx| Tooltip::new(text.clone()).build(window, cx)
}

/// `part` from 0 to 1, or `None` when nobody knows how much there is: then
/// something moves, to show that the work goes on.
pub fn progress_bar(part: Option<f64>, ran: Duration, p: &Palette) -> Div {
    /// Of the bar's width.
    const SLIDER: f32 = 0.3;
    let (from, width) = match part {
        Some(part) => (0., part as f32),
        None => {
            let turn = ran.as_secs_f32() % 1.6 / 1.6;
            let from = turn * (1. + SLIDER) - SLIDER;
            (from.max(0.), (from + SLIDER).min(1.) - from.max(0.))
        }
    };
    div()
        .relative()
        .flex_none()
        .w_full()
        .h(px(8.))
        .rounded(px(4.))
        .bg(p.well)
        .child(
            div()
                .absolute()
                .top_0()
                .left(relative(from))
                .h_full()
                .w(relative(width))
                .rounded(px(4.))
                .bg(p.accent),
        )
}

/// How long it has run, and how long it will still take.
pub fn time_spent(ran: Duration) -> String {
    format!("Đã chạy {}", format::clock(ran.as_secs()))
}

pub fn time_left(pace: &Pace) -> String {
    match pace.left() {
        // Always up: "0 seconds" would be wrong for up to a second.
        Some(left) => format::left(left.as_secs() + 1),
        None => "Đang ước tính thời gian còn lại".into(),
    }
}

/// For a wait whose end nobody knows. Empty at first: most are over by then.
pub fn waiting(ran: Duration, p: &Palette) -> Option<Div> {
    (ran >= Duration::from_millis(500)).then(|| {
        div()
            .flex()
            .flex_none()
            .flex_col()
            .w_full()
            .gap(px(8.))
            .child(progress_bar(None, ran, p))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(p.muted)
                    .child(time_spent(ran)),
            )
    })
}

/// A single line that ends in "…" when there is no room.
pub fn one_line(text: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(text.into())
}

/// Shows the whole name on hover when it is likely cut off.
pub fn long_name<E: StatefulInteractiveElement + FluentBuilder>(element: E, name: &str) -> E {
    element.when(name.chars().count() > 24, |this| {
        this.tooltip(tooltip(name.to_owned()))
    })
}

pub fn title(text: impl Into<SharedString>) -> Div {
    one_line(text)
        .text_size(px(26.))
        .line_height(px(34.))
        .font_weight(FontWeight::BOLD)
}

/// What a screen says when it has nothing to show, with room for a button.
pub fn empty(
    heading: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .pb(px(40.))
        .text_center()
        .child(
            div()
                .text_size(px(20.))
                .line_height(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(heading.into()),
        )
        .child(
            div()
                .max_w(px(440.))
                .pb(px(12.))
                .text_color(p.muted)
                .child(detail.into()),
        )
}

/// Draw an SVG outline made of absolute `M L H V Q C Z`, scaled into `bounds`.
/// Unlike [`picture`] the result can be painted with a gradient.
pub fn outline(
    d: &str,
    view: (f32, f32),
    bounds: Bounds<Pixels>,
    stroke: Option<f32>,
) -> Option<Path> {
    let (sx, sy) = (bounds.size.width / view.0, bounds.size.height / view.1);
    let mut builder = match stroke {
        Some(width) => PathBuilder::stroke(px(width)),
        None => PathBuilder::fill(),
    };
    trace(d, &mut |step| {
        let at = |(x, y): (f32, f32)| bounds.origin + point(sx * x, sy * y);
        match step {
            Step::Move(to) => builder.move_to(at(to)),
            Step::Line(to) => builder.line_to(at(to)),
            Step::Quad(c, to) => builder.curve_to(at(to), at(c)),
            Step::Cubic(a, b, to) => builder.cubic_bezier_to(at(to), at(a), at(b)),
            Step::Close => builder.close(),
        }
    });
    builder.build().ok()
}

type Xy = (f32, f32);

#[derive(Debug, PartialEq)]
enum Step {
    Move(Xy),
    Line(Xy),
    Quad(Xy, Xy),
    Cubic(Xy, Xy, Xy),
    Close,
}

fn trace(d: &str, each: &mut impl FnMut(Step)) {
    let mut at = (0., 0.);
    let mut rest = d.trim_start();
    while let Some(command) = rest.chars().next() {
        rest = &rest[command.len_utf8()..];
        let end = rest
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let numbers: Vec<f32> = rest[..end]
            .split([' ', ','])
            .filter_map(|n| n.parse().ok())
            .collect();
        rest = &rest[end..];
        let step = match (command, numbers.as_slice()) {
            ('M', &[x, y]) => Step::Move((x, y)),
            ('L', &[x, y]) => Step::Line((x, y)),
            ('H', &[x]) => Step::Line((x, at.1)),
            ('V', &[y]) => Step::Line((at.0, y)),
            ('Q', &[a, b, x, y]) => Step::Quad((a, b), (x, y)),
            ('C', &[a, b, c, d, x, y]) => Step::Cubic((a, b), (c, d), (x, y)),
            _ => Step::Close,
        };
        if let Step::Move(to) | Step::Line(to) | Step::Quad(_, to) | Step::Cubic(_, _, to) = step {
            at = to;
        }
        each(step);
    }
}

/// A sheet with a folder's tab on its left. The tab keeps its size whatever the
/// width, so this is drawn rather than scaled.
pub fn tabbed_sheet(bounds: Bounds<Pixels>, tab: f32, step: f32, radius: f32) -> Option<Path> {
    let (w, h) = (bounds.size.width.as_f32(), bounds.size.height.as_f32());
    let tab = tab.min(w - 60.);
    let r = radius;
    let d = format!(
        "M0 {r}Q0 0 {r} 0H{a}C{b} 0 {b} {step} {c} {step}H{e}Q{w} {step} {w} {f}V{h}H0Z",
        a = tab,
        b = tab + 14.,
        c = tab + 29.,
        e = w - r,
        f = step + r,
    );
    outline(&d, (w, h), bounds, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traces_outlines() {
        let mut steps = Vec::new();
        trace("M1 2H5V6Q1 2 3 4C1 2 3 4 5 6L0 0Z", &mut |s| steps.push(s));
        assert_eq!(
            steps,
            [
                Step::Move((1., 2.)),
                Step::Line((5., 2.)),
                Step::Line((5., 6.)),
                Step::Quad((1., 2.), (3., 4.)),
                Step::Cubic((1., 2.), (3., 4.), (5., 6.)),
                Step::Line((0., 0.)),
                Step::Close,
            ]
        );
    }
}
