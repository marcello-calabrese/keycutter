//! The colours and fonts of SPEC.md 3.10, and the contrast calculation.

use gpui_kit::{
    App, Hsla, Rgba,
    component::{Theme, ThemeMode, scroll::ScrollbarMode},
    rgb,
};

/// A colour as red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// The colour as GPUI wants it.
    pub fn color(self) -> Rgba {
        rgb(u32::from_be_bytes([0, self.0, self.1, self.2]))
    }

    fn hsla(self) -> Hsla {
        self.color().into()
    }
}

/// The `Key Cutter` label's text.
pub const LABEL_TEXT: Rgb = Rgb(92, 77, 41);
/// The `Key Cutter` label's background.
pub const LABEL_BACKGROUND: Rgb = Rgb(255, 191, 46);
/// Main text and headings.
pub const TEXT: Rgb = Rgb(0xF2, 0xF2, 0xF5);
/// Background of the main area.
pub const MAIN: Rgb = Rgb(0x56, 0x56, 0x62);
/// Background of the sidebar.
pub const SIDEBAR: Rgb = Rgb(0x26, 0x26, 0x2D);
/// Selected sidebar item and highlighted choice.
pub const SELECTED: Rgb = Rgb(0x4A, 0x4A, 0x56);
/// Title strip and delete box.
pub const STRIP: Rgb = Rgb(0x4C, 0x4C, 0x57);
/// Buttons, fields, banners and the dropdown.
pub const BUTTON: Rgb = Rgb(0x3A, 0x3A, 0x44);
/// A button under the mouse.
pub const HOVER: Rgb = Rgb(0x2D, 0x2D, 0x35);
/// The close button under the mouse.
pub const CLOSE_HOVER: Rgb = Rgb(0xC4, 0x2B, 0x1C);
/// Secondary text.
pub const SECONDARY: Rgb = Rgb(0xD6, 0xD6, 0xDD);
/// `App` heading, disabled text and outlines.
pub const MUTED: Rgb = Rgb(0xB4, 0xB4, 0xBE);
/// Combinations.
pub const COMBO: Rgb = Rgb(0xA9, 0xDC, 0xF8);
/// The `Active` status.
pub const ACTIVE: Rgb = Rgb(0xA9, 0xDC, 0xF8);
/// Problems and warnings.
pub const WARNING: Rgb = Rgb(0xFF, 0xD2, 0x77);
/// Errors in the form.
pub const FORM_ERROR: Rgb = Rgb(0xFF, 0xC2, 0xC2);
/// The very large `Works`, the switch when on and the focus outline.
pub const WORKS: Rgb = Rgb(0x8F, 0xD0, 0xF5);
/// Lines between rows.
pub const ROW_LINE: Rgb = Rgb(0x7B, 0x7B, 0x87);
/// Outline of a sidebar badge.
pub const BADGE_OUTLINE: Rgb = Rgb(0x6B, 0x6B, 0x78);

/// The font of headings and text.
pub const FONT: &str = "Segoe UI";
/// The font of combinations.
pub const MONO_FONT: &str = "Consolas";

fn luminance(colour: Rgb) -> f64 {
    let channel = |value: u8| {
        let value = f64::from(value) / 255.0;
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(colour.0) + 0.7152 * channel(colour.1) + 0.0722 * channel(colour.2)
}

/// The contrast between two colours, from 1 to 21 (the WCAG definition).
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Switches `gpui-kit` to dark and then sets the colours, in two steps (6.6).
pub fn apply(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.font_family = FONT.into();
        theme.mono_font_family = MONO_FONT.into();
        // The wide soft ring is off; focus is a thin solid line (3.10).
        theme.focus_ring = false;
        // Always shown when the content does not fit, whatever Windows says (3.10).
        theme.scrollbar_mode = ScrollbarMode::Always;
        let c = &mut theme.colors;
        c.background = MAIN.hsla();
        c.foreground = TEXT.hsla();
        c.muted_foreground = MUTED.hsla();
        c.button = BUTTON.hsla();
        c.button_hover = HOVER.hsla();
        c.button_active = HOVER.hsla();
        c.button_foreground = TEXT.hsla();
        // Outline of buttons, text fields and the dropdown.
        c.input = MUTED.hsla();
        c.ring = WORKS.hsla();
        c.caret = TEXT.hsla();
        c.selection = SELECTED.hsla();
        c.border = ROW_LINE.hsla();
        c.popover = BUTTON.hsla();
        c.popover_foreground = TEXT.hsla();
        c.accent = SELECTED.hsla();
        c.accent_foreground = TEXT.hsla();
        c.title_bar = STRIP.hsla();
        c.title_bar_border = STRIP.hsla();
        c.secondary_foreground = TEXT.hsla();
        c.secondary_hover = HOVER.hsla();
        c.secondary_active = HOVER.hsla();
        c.danger = CLOSE_HOVER.hsla();
        c.danger_active = CLOSE_HOVER.hsla();
        c.danger_foreground = TEXT.hsla();
        c.switch = BUTTON.hsla();
        c.switch_thumb = TEXT.hsla();
        c.scrollbar = MAIN.hsla();
        c.scrollbar_thumb = MUTED.hsla();
        // Also the colour while the bar is dragged.
        c.scrollbar_thumb_hover = TEXT.hsla();
    });
}

/// Sets the switch's knob, which is one theme colour for both states.
pub fn set_switch_knob(on: bool, cx: &mut App) {
    let knob = if on { SIDEBAR } else { TEXT };
    Theme::update(cx, |theme| theme.colors.switch_thumb = knob.hsla());
}
