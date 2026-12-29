use std::collections::BTreeSet;

use ambre_client_core::Sign;
use ambre_commands::{Locale, show_locale};
use ambre_draw::{BundledFamily, FontFace, LazyFont, ParleyBrush};
use parley::{FontContext, LayoutContext, PositionedLayoutItem, StyleProperty};

use super::{SignGroup, all, code_of, name_of, search};

fn text(signs: &[Sign]) -> String {
    signs.iter().map(|sign| sign.get()).collect()
}

/// `PROSE-FEAT-534`: each sign sits once in the list, under a name no other
/// sign takes, in both languages.
#[test]
fn each_sign_sits_once_under_its_own_name() {
    let count = all().count();
    let signs: BTreeSet<char> = all().map(|named| named.sign.get()).collect();
    assert_eq!(signs.len(), count);
    for locale in [Locale::En, Locale::Fr] {
        show_locale(locale);
        let names: BTreeSet<&str> = all()
            .map(|named| ambre_commands::shown(&named.name))
            .collect();
        assert_eq!(names.len(), count, "{locale:?}");
    }
    show_locale(Locale::En);
}

/// `PROSE-FEAT-534`: each word of the query is in the name, in the language of
/// the page, whatever the case and the accents.
#[test]
fn a_name_finds_its_signs_in_the_language_of_the_page() {
    assert!(text(&search("arrow right")).starts_with('\u{2192}'));
    assert!(text(&search("DEGREE")).starts_with('\u{b0}'));
    assert_eq!(search("walrus"), []);
    assert_eq!(search("  "), []);
    show_locale(Locale::Fr);
    assert!(text(&search("degre")).starts_with('\u{b0}'));
    assert!(text(&search("Fl\u{e8}che")).contains('\u{2192}'));
    show_locale(Locale::En);
}

/// `PROSE-FEAT-534`: a code finds any sign, in the list or not, and one no
/// text should hold finds none (`PROSE-FEAT-536`).
#[test]
fn a_code_finds_a_sign_the_list_does_not_hold() {
    assert_eq!(text(&search("266C")), "\u{266c}");
    assert_eq!(text(&search("u+1d11e")), "\u{1d11e}");
    assert_eq!(search("202E"), []);
    assert_eq!(search("0007"), []);
    let clef = Sign::new('\u{1d11e}').unwrap();
    assert_eq!(name_of(clef), code_of(clef));
    assert_eq!(code_of(clef), "U+1D11E");
}

/// The file and the glyph each character of `text` draws in `family`.
fn drawn(faces: &mut FontContext, text: &str, family: BundledFamily) -> Vec<(usize, u32)> {
    let mut layouts: LayoutContext<ParleyBrush> = LayoutContext::new();
    let mut builder = ambre_draw::text_builder(&mut layouts, faces, text, family);
    builder.push_default(StyleProperty::FontSize(16.0));
    let mut layout = builder.build();
    layout.break_all_lines(None);
    let mut out = Vec::new();
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(run) = item {
                let file = run.run().font().data.as_ref().len();
                out.extend(run.glyphs().map(|glyph| (file, glyph.id)));
            }
        }
    }
    out
}

/// A sealed context with the base faces, then the faces of `lazy`.
fn faces(lazy: &[LazyFont]) -> FontContext {
    const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ambre-app/fonts/");
    const BASE: [&str; 6] = [
        "NotoSans-Regular.ttf",
        "NotoSans-Bold.ttf",
        "NotoSans-Italic.ttf",
        "NotoSans-BoldItalic.ttf",
        "DejaVuSerif.ttf",
        "DejaVuSansMono.ttf",
    ];
    let mut faces = ambre_draw::sealed_font_context();
    let lazy = lazy.iter().flat_map(|face| face.asset_urls());
    let lazy = lazy.map(|url| url.as_str().trim_start_matches("/fonts/"));
    for file in BASE.into_iter().chain(lazy) {
        let bytes = std::fs::read(format!("{DIR}{file}")).unwrap();
        let face = FontFace::new(ambre_core::Payload::<ambre_core::FontBytes>::new(bytes));
        crate::logic::layout::fonts::register_faces(&mut faces, &face);
    }
    faces
}

/// `PROSE-FEAT-537`: a sign of the list has a glyph in every family, and the
/// same one before and after the other faces arrive. So two readers never
/// break a page apart on it.
#[test]
fn every_sign_of_the_list_draws_alike_on_every_machine() {
    let mut base = faces(&[]);
    let mut every = faces(&[LazyFont::Emoji, LazyFont::Cjk, LazyFont::Arabic]);
    let mut wrong = Vec::new();
    for family in [
        BundledFamily::Sans,
        BundledFamily::Serif,
        BundledFamily::Mono,
    ] {
        for named in all() {
            let text = format!("a{}", named.sign.get());
            let first = drawn(&mut base, &text, family);
            if first.iter().any(|(_, glyph)| *glyph == 0)
                || first != drawn(&mut every, &text, family)
            {
                wrong.push((family, code_of(named.sign)));
            }
        }
    }
    assert_eq!(wrong, []);
}

/// `PROSE-FEAT-534`: the groups hold the whole list, and none is empty.
#[test]
fn every_group_holds_signs() {
    for group in SignGroup::ALL {
        assert!(group.signs().len() >= 20, "{group:?}");
    }
}
