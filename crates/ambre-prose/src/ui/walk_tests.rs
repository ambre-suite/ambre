use super::{Ground, PAPER, PagePalette, ThemeInks};
use crate::ui::print::PRINT_PALETTE;
use ambre_draw::Color;

/// The relative luminance of an opaque colour (WCAG 2.2).
fn luminance(colour: Color) -> f64 {
    let [r, g, b, _] = colour.to_rgba8().to_u8_array();
    let linear = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// The contrast ratio of two opaque colours (WCAG 2.2).
fn contrast(a: Color, b: Color) -> f64 {
    let (hi, lo) = {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb), la.min(lb))
    };
    (hi + 0.05) / (lo + 0.05)
}

/// `PROSE-UI-255`: the sheet, its ink and its rules are the paper, on a
/// screen in either theme and in a print. Whatever a theme lends a page,
/// the paper stays, and the print reads the same one. The ink on that
/// paper passes the AA ratio for body text.
#[test]
fn the_paper_is_the_same_on_screen_in_either_theme_and_in_print() {
    let lent = |shade: u8| ThemeInks {
        shadow: Color::from_rgba8(shade, shade, shade, 255),
        accent: Color::from_rgba8(shade, 0, 0, 255),
        warning: Color::from_rgba8(0, shade, 0, 255),
        success: Color::from_rgba8(0, 0, shade, 255),
        error: Color::from_rgba8(shade, shade, 0, 255),
        muted: Color::from_rgba8(shade, 0, 0, 255),
    };
    for page in [
        PagePalette::on_paper(lent(0)),
        PagePalette::on_paper(lent(255)),
        PRINT_PALETTE,
    ] {
        assert_eq!(page.sheet, PAPER.sheet);
        assert_eq!(page.text, PAPER.ink);
        assert_eq!(page.sheet_border, PAPER.rule);
    }
    assert_ne!(PAPER.sheet, Color::WHITE, "the paper is cream");
    let ratio = contrast(PAPER.ink, PAPER.sheet);
    assert!(ratio >= 4.5, "ink on paper reads at {ratio:.2}:1");
    let rule = contrast(PAPER.rule, PAPER.sheet);
    assert!(rule >= 2.0, "a rule reads on the paper at {rule:.2}:1");
}

/// `PROSE-UI-302`: on the dark ground the sheet shows the cream of the
/// mockup, `#fbf8f2`, with the ink and the rules of the paper. The light
/// ground and the print keep the paper, whatever the theme lent.
#[test]
fn the_dark_ground_shows_the_cream_of_the_mockup_and_no_print_reads_it() {
    let inks = ThemeInks {
        shadow: Color::from_rgba8(1, 2, 3, 255),
        accent: Color::from_rgba8(4, 5, 6, 255),
        warning: Color::from_rgba8(7, 8, 9, 255),
        success: Color::from_rgba8(10, 11, 12, 255),
        error: Color::from_rgba8(13, 14, 15, 255),
        muted: Color::from_rgba8(16, 17, 18, 255),
    };
    let dark = PagePalette::on_screen(inks, Ground::Dark);
    assert_eq!(dark.sheet, Color::from_rgba8(0xfb, 0xf8, 0xf2, 0xff));
    assert_eq!(dark.text, PAPER.ink);
    assert_eq!(dark.sheet_border, PAPER.rule);
    assert_eq!(dark.accent, inks.accent);
    assert_eq!(
        PagePalette::on_screen(inks, Ground::Light),
        PagePalette::on_paper(inks)
    );
    assert_eq!(PRINT_PALETTE.sheet, PAPER.sheet);
    let ratio = contrast(PAPER.ink, dark.sheet);
    assert!(
        ratio >= 14.0,
        "ink on the dark-ground sheet reads at {ratio:.2}:1"
    );
}

/// The page is the cream paper `#fffdf9` in black ink, `#000000`
/// (`PROSE-UI-289`).
#[test]
fn the_page_takes_the_cream_paper_and_the_black_ink() {
    assert_eq!(PAPER.sheet, Color::from_rgba8(0xff, 0xfd, 0xf9, 0xff));
    assert_eq!(PAPER.ink, Color::from_rgba8(0x00, 0x00, 0x00, 0xff));
    let ratio = contrast(PAPER.ink, PAPER.sheet);
    assert!(ratio >= 19.0, "ink on paper reads at {ratio:.2}:1");
}
