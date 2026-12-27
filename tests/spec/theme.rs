//! The colours of SPEC.md 3.10 and their contrast (R65).

use keycutter::ui::theme::{self, Rgb, contrast_ratio};

fn hex(value: u32) -> Rgb {
    let [_, red, green, blue] = value.to_be_bytes();
    Rgb(red, green, blue)
}

#[test]
fn rule_65_the_colours_equal_the_table() {
    for (colour, expected) in [
        (theme::LABEL_TEXT, Rgb(92, 77, 41)),
        (theme::LABEL_BACKGROUND, Rgb(255, 191, 46)),
        (theme::TEXT, hex(0xF2F2F5)),
        (theme::MAIN, hex(0x565662)),
        (theme::SIDEBAR, hex(0x26262D)),
        (theme::SELECTED, hex(0x4A4A56)),
        (theme::STRIP, hex(0x4C4C57)),
        (theme::BUTTON, hex(0x3A3A44)),
        (theme::HOVER, hex(0x2D2D35)),
        (theme::CLOSE_HOVER, hex(0xC42B1C)),
        (theme::SECONDARY, hex(0xD6D6DD)),
        (theme::MUTED, hex(0xB4B4BE)),
        (theme::COMBO, hex(0xA9DCF8)),
        (theme::ACTIVE, hex(0xA9DCF8)),
        (theme::WARNING, hex(0xFFD277)),
        (theme::FORM_ERROR, hex(0xFFC2C2)),
        (theme::WORKS, hex(0x8FD0F5)),
        (theme::ROW_LINE, hex(0x7B7B87)),
        (theme::BADGE_OUTLINE, hex(0x6B6B78)),
    ] {
        assert_eq!(colour, expected);
    }
}

#[test]
fn rule_65_every_text_pair_has_the_contrast_of_the_table() {
    use theme::{
        ACTIVE, BUTTON, CLOSE_HOVER, COMBO, FORM_ERROR, HOVER, LABEL_BACKGROUND, LABEL_TEXT, MAIN,
        MUTED, SECONDARY, SELECTED, SIDEBAR, STRIP, TEXT, WARNING, WORKS,
    };
    for (text, background, contrast) in [
        (LABEL_TEXT, LABEL_BACKGROUND, 5.00),
        (TEXT, MAIN, 6.47),
        (TEXT, SIDEBAR, 13.45),
        (TEXT, SELECTED, 7.81),
        (TEXT, STRIP, 7.58),
        (TEXT, BUTTON, 10.06),
        (TEXT, HOVER, 12.22),
        (TEXT, CLOSE_HOVER, 5.07),
        (SECONDARY, MAIN, 5.00),
        (MUTED, SIDEBAR, 7.31),
        (MUTED, BUTTON, 5.47),
        (COMBO, MAIN, 4.92),
        (COMBO, BUTTON, 7.64),
        (WARNING, MAIN, 5.08),
        (WARNING, BUTTON, 7.89),
        (FORM_ERROR, MAIN, 4.74),
        (ACTIVE, MAIN, 4.92),
        (WORKS, MAIN, 4.31),
    ] {
        let found = contrast_ratio(text, background);
        assert!((found - contrast).abs() < 0.011, "{text:?}: {found}");
        let least = if text == WORKS { 3.0 } else { 4.5 };
        assert!(found >= least, "{text:?} on {background:?}: {found}");
    }
}

#[test]
fn rule_65_contrast_of_known_pairs() {
    let (black, white) = (Rgb(0, 0, 0), Rgb(255, 255, 255));
    assert!((contrast_ratio(black, white) - 21.0).abs() < 1e-9);
    assert!((contrast_ratio(white, black) - 21.0).abs() < 1e-9);
    assert!((contrast_ratio(white, white) - 1.0).abs() < 1e-9);
}
