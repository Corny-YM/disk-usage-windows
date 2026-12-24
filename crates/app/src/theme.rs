//! Colours of the design (`docs/design/tokens.md`), light and dark.
//!
//! Screens take every colour from here; none are written inline.

use gpui_kit::component::theme::Theme;
use gpui_kit::{App, Hsla, px, rgb};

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
    /// The main button and its label.
    pub solid: Hsla,
    pub on_solid: Hsla,
    pub accent: Hsla,
}

pub fn palette(cx: &App) -> Palette {
    let c = |hex: u32| Hsla::from(rgb(hex));
    if Theme::global(cx).mode.is_dark() {
        Palette {
            window_top: c(0x25272c),
            window_bottom: c(0x17181b),
            ink: c(0xf1f2f5),
            muted: c(0xa0a4ad),
            line: c(0x363941),
            card: c(0x34373f),
            well: c(0x3a3d46),
            solid: c(0xf4f5f7),
            on_solid: c(0x121316),
            accent: c(0x3f8fe0),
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
            solid: c(0x121316),
            on_solid: c(0xffffff),
            accent: c(0x3f8fe0),
        }
    }
}

/// Carry our colours and font over to the component library.
pub fn apply(cx: &mut App) {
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
        theme.ring = p.accent;
        theme.radius = px(12.);
    });
}
