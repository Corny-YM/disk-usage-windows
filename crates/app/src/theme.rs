//! Colours of the design (`docs/design/tokens.md`), light and dark.
//!
//! Screens take every colour from here; none are written inline.

use gpui_kit::component::theme::Theme;
#[cfg(debug_assertions)]
use gpui_kit::component::theme::ThemeMode;
use gpui_kit::{App, Hsla, Window, px, rgb};

/// Ships with Windows 10 and 11 and has all Vietnamese letters.
pub const FONT: &str = "Segoe UI";

#[derive(Clone, Copy)]
pub struct Palette {
    /// Window background, top and bottom of the gradient.
    pub window_top: Hsla,
    pub window_bottom: Hsla,
    pub ink: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    /// Raised surfaces: active navigation item, selection bar, dialogs.
    pub card: Hsla,
    /// Sunken surfaces: bar tracks, segmented controls, hour buttons.
    pub well: Hsla,
    /// Quiet buttons and list rows.
    pub soft: Hsla,
    /// The main button and its label.
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub accent: Hsla,
    pub link: Hsla,
    /// Selected rows and the current place.
    pub selected: Hsla,
    pub hover: Hsla,
    pub shadow: Hsla,

    pub rise_bg: Hsla,
    pub rise: Hsla,
    pub rise_bar: Hsla,
    pub fall_bg: Hsla,
    pub fall: Hsla,
    pub fall_bar: Hsla,
    pub warn_bg: Hsla,
    pub warn: Hsla,
    pub danger: Hsla,
    pub on_danger: Hsla,
    /// The smaller line on `fall_bg`.
    pub invite: Hsla,
    pub dialog: Hsla,
    /// Over everything behind a dialog.
    pub scrim: Hsla,
    pub switch_on: Hsla,
    pub switch_off: Hsla,
    pub knob: Hsla,
    /// Folders of the cleanup screen: safe, rebuildable, review, protected.
    pub groups: [Hsla; 4],
    pub group_sub: Hsla,
    pub close_bg: Hsla,
    pub on_close: Hsla,

    /// How full a drive is: fine, from 80%, from 95%.
    pub full_ok: Hsla,
    pub full_high: Hsla,
    pub full_critical: Hsla,

    pub folder: Hsla,
    /// Four largest folders, the other folders, the rest of the drive.
    pub parts: [Hsla; 6],
    pub part_free: Hsla,

    pub art: Art,
    /// Folders sliding by during a scan.
    pub cards: [Hsla; 5],
}

/// The folder drawn on the drive screen.
#[derive(Clone, Copy)]
pub struct Art {
    pub back: Hsla,
    pub paper_top: Hsla,
    pub paper_bottom: Hsla,
    pub glass_top: Hsla,
    pub glass_bottom: Hsla,
    pub glass_edge: Hsla,
    pub glow: Hsla,
    pub text: Hsla,
    pub small_back: Hsla,
    pub small_front: Hsla,
}

pub fn palette(cx: &App) -> Palette {
    let c = |hex: u32| Hsla::from(rgb(hex));
    let a = |hex: u32, alpha: f32| Hsla::from(rgb(hex)).opacity(alpha);
    if Theme::global(cx).mode.is_dark() {
        Palette {
            window_top: c(0x25272c),
            window_bottom: c(0x17181b),
            ink: c(0xf1f2f5),
            muted: c(0xa0a4ad),
            line: c(0x363941),
            card: c(0x34373f),
            well: c(0x3a3d46),
            soft: c(0x2e3138),
            solid: c(0xf4f5f7),
            on_solid: c(0x121316),
            accent: c(0x3f8fe0),
            link: c(0x8fc0f8),
            selected: c(0x2a3f5a),
            hover: a(0xffffff, 0.06),
            shadow: a(0x000000, 0.35),
            rise_bg: c(0x43262a),
            rise: c(0xff9ba1),
            rise_bar: c(0xd96a78),
            fall_bg: c(0x1f3b3a),
            fall: c(0x7fd6c0),
            fall_bar: c(0x2ba189),
            warn_bg: c(0x43361f),
            warn: c(0xf0c27a),
            danger: c(0xc8323e),
            on_danger: c(0xffffff),
            invite: c(0xbfe0d8),
            dialog: c(0x2a2c32),
            scrim: a(0x000000, 0.55),
            switch_on: c(0x3f8fe0),
            switch_off: c(0x6a7180),
            knob: c(0xffffff),
            groups: [c(0x1f443b), c(0x26405f), c(0x4d3d20), c(0x34373f)],
            group_sub: c(0xc3c7cf),
            close_bg: c(0xc42b1c),
            on_close: c(0xffffff),
            full_ok: c(0x3f8fe0),
            full_high: c(0xd29a45),
            full_critical: c(0xe0525d),
            folder: c(0x4a9fea),
            parts: [
                c(0x3f8fe0),
                c(0xd9628f),
                c(0x8576e6),
                c(0x2ba189),
                c(0x59606e),
                c(0x7b8392),
            ],
            part_free: c(0x383b43),
            art: Art {
                back: c(0x2a364c),
                paper_top: c(0xf4c37c),
                paper_bottom: c(0xfcebcb),
                glass_top: a(0x485872, 0.96),
                glass_bottom: a(0x33425a, 0.94),
                glass_edge: a(0xffffff, 0.35),
                glow: a(0xd29a45, 0.4),
                text: c(0xc4daf5),
                small_back: c(0x4d7fae),
                small_front: c(0x86b3da),
            },
            cards: [
                c(0x2f3239),
                c(0x43361f),
                c(0x26405f),
                c(0x3a3359),
                c(0x1f443b),
            ],
        }
    } else {
        Palette {
            window_top: c(0xffffff),
            window_bottom: c(0xecedf0),
            ink: c(0x121316),
            muted: c(0x5c6068),
            line: c(0xe2e4e9),
            card: c(0xffffff),
            well: c(0xdfe1e6),
            soft: c(0xeceef2),
            solid: c(0x121316),
            on_solid: c(0xffffff),
            accent: c(0x3f8fe0),
            link: c(0x1f56ab),
            selected: c(0xdbe9f9),
            hover: a(0x141824, 0.05),
            shadow: a(0x141824, 0.09),
            rise_bg: c(0xfbe6e8),
            rise: c(0xa3242f),
            rise_bar: c(0xde6b7e),
            fall_bg: c(0xe0f4ee),
            fall: c(0x17604f),
            fall_bar: c(0x2fa98f),
            warn_bg: c(0xfdf0d9),
            warn: c(0x8a5208),
            danger: c(0xc8323e),
            on_danger: c(0xffffff),
            invite: c(0x33564e),
            dialog: c(0xffffff),
            scrim: a(0x141824, 0.45),
            switch_on: c(0x2a66c4),
            switch_off: c(0x8b93a3),
            knob: c(0xffffff),
            groups: [c(0xcdebe2), c(0xcfe2fa), c(0xfae3ba), c(0xe1e4ea)],
            group_sub: c(0x3f4550),
            close_bg: c(0xc42b1c),
            on_close: c(0xffffff),
            full_ok: c(0x3f8fe0),
            full_high: c(0xd98a1f),
            full_critical: c(0xc8323e),
            folder: c(0x4a9fea),
            parts: [
                c(0x3f8fe0),
                c(0xe8739f),
                c(0x7c6be0),
                c(0x2fa98f),
                c(0xb9c2d0),
                c(0x8b93a3),
            ],
            part_free: c(0xdfe1e6),
            art: Art {
                back: c(0xd3e1f0),
                paper_top: c(0xf4c37c),
                paper_bottom: c(0xfcebcb),
                glass_top: a(0xffffff, 0.95),
                glass_bottom: a(0xd6e5f4, 0.93),
                glass_edge: c(0xffffff),
                glow: a(0xd29a45, 0.5),
                text: c(0x3f5f86),
                small_back: c(0x8fbfe6),
                small_front: c(0xc4ddf2),
            },
            cards: [
                c(0xebedf1),
                c(0xfdf0d9),
                c(0xcfe2fa),
                c(0xd9d4f9),
                c(0xc6e8de),
            ],
        }
    }
}

/// Light or dark as Windows is now.
pub fn follow_system(window: Option<&mut Window>, cx: &mut App) {
    Theme::sync_system_appearance(window, cx);
    // Lets a script photograph the other look.
    #[cfg(debug_assertions)]
    match std::env::var("DISKUSAGE_DEV_THEME").as_deref() {
        Ok("dark") => Theme::change(ThemeMode::Dark, None, cx),
        Ok("light") => Theme::change(ThemeMode::Light, None, cx),
        _ => {}
    }
    apply(cx);
}

/// Carry our colours and font over to the component library.
fn apply(cx: &mut App) {
    let p = palette(cx);
    // `Theme::update` keeps derived tokens in sync; `global_mut` would not.
    Theme::update(cx, |theme| {
        theme.font_family = FONT.into();
        theme.background = p.window_top;
        theme.foreground = p.ink;
        theme.muted_foreground = p.muted;
        theme.border = p.line;
        theme.primary = p.solid;
        theme.primary_foreground = p.on_solid;
        theme.popover = p.card;
        theme.popover_foreground = p.ink;
        theme.secondary = p.well;
        theme.secondary_foreground = p.ink;
        theme.accent = p.selected;
        theme.accent_foreground = p.ink;
        theme.ring = p.accent;
        theme.radius = px(12.);
    });
}
